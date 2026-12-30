//! Answers made of files: parts of a file (video players need them), "you have this already", and compression.
use axum::{body::{Body, Bytes}, http::{HeaderMap, HeaderName, HeaderValue, Method, Response, StatusCode, header}};
use std::{io::Write, path::{Path, PathBuf}};
use tokio::io::{AsyncReadExt, AsyncSeekExt};

pub const FOREVER: &str = "public, max-age=31536000, immutable";
pub const ASK_AGAIN: &str = "no-cache";
const SMALL: usize = 1024; // not worth compressing

pub fn kind(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase().as_str() {
        "html" => "text/html; charset=utf-8", "js" => "text/javascript", "css" => "text/css", "json" => "application/json", "webmanifest" => "application/manifest+json",
        "png" => "image/png", "jpg" | "jpeg" => "image/jpeg", "webp" => "image/webp", "svg" => "image/svg+xml", "ico" => "image/x-icon",
        "webm" => "video/webm", "mp4" => "video/mp4", "avi" => "video/x-msvideo", "mp3" => "audio/mpeg", "wav" => "audio/wav", "flac" => "audio/flac", "ogg" | "opus" => "audio/ogg",
        _ => "application/octet-stream",
    }
}
pub fn takes_gzip(h: &HeaderMap) -> bool {
    h.get_all(header::ACCEPT_ENCODING).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(',')).any(|p| {
        let mut q = p.split(';').map(str::trim);
        q.next().is_some_and(|n| n.eq_ignore_ascii_case("gzip")) && !q.any(|w| w.strip_prefix("q=").and_then(|n| n.trim().parse::<f32>().ok()) == Some(0.0))
    })
}
pub fn compressible(kind: &str) -> bool { kind.starts_with("text/") && !kind.starts_with("text/event-stream") || ["application/json", "application/javascript", "application/manifest+json", "image/svg+xml"].iter().any(|k| kind.starts_with(k)) }
pub fn gzip(b: &[u8], best: bool) -> Vec<u8> {
    let mut z = flate2::write::GzEncoder::new(Vec::with_capacity(b.len() / 3), if best { flate2::Compression::best() } else { flate2::Compression::fast() });
    if z.write_all(b).is_err() { return Vec::new(); }
    z.finish().unwrap_or_default()
}
pub fn worth_gzip(len: usize) -> bool { len >= SMALL }
/// Does the browser hold this version already?
pub fn has(h: &HeaderMap, tag: &str) -> bool { h.get_all(header::IF_NONE_MATCH).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(',')).any(|t| t.trim().trim_start_matches("W/") == tag) }

pub fn answer(code: StatusCode, headers: &[(HeaderName, &str)], body: impl Into<Body>) -> Response<Body> {
    let mut r = Response::new(body.into());
    *r.status_mut() = code;
    for (k, v) in headers { if let Ok(v) = HeaderValue::from_str(v) { r.headers_mut().insert(k, v); } }
    r
}
pub fn problem(code: u16, text: &str) -> Response<Body> {
    answer(StatusCode::from_u16(code).unwrap_or(StatusCode::FORBIDDEN), &[(header::CONTENT_TYPE, "application/json; charset=utf-8"), (header::CACHE_CONTROL, "no-store"), (header::X_CONTENT_TYPE_OPTIONS, "nosniff")], serde_json::json!({ "error": text }).to_string())
}

/// A file inside `base`, from a path a browser asked for. None for anything that could lead out of it: "..", a drive, a link.
pub fn inside(base: &Path, asked: &str) -> Option<PathBuf> {
    let mut at = base.to_path_buf();
    let mut any = false;
    for part in asked.split(['/', '\\']) {
        if part.is_empty() || part == "." || part == ".." || part.ends_with(['.', ' ']) || part.contains(|c: char| c.is_control() || "<>:\"|?*".contains(c)) { return None; }
        at.push(part);
        if std::fs::symlink_metadata(&at).is_ok_and(|m| crate::platform::is_link(&m)) { return None; }
        any = true;
    }
    any.then_some(at)
}
/// %20 and its like. None if it doesn't come out as text.
pub fn decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while let Some(&c) = b.get(i) {
        if c == b'%' { out.push(u8::from_str_radix(s.get(i + 1..i + 3)?, 16).ok()?); i += 3; } else { out.push(c); i += 1; }
    }
    String::from_utf8(out).ok()
}

/// bytes=a-b, bytes=a-, bytes=-n. Err: outside the file. Ok(None): no range, or a kind nobody uses (then the whole file goes out).
fn range(h: &HeaderMap, len: u64) -> Result<Option<(u64, u64)>, ()> {
    let Some((a, b)) = h.get(header::RANGE).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("bytes=")).and_then(|v| v.split_once('-')) else { return Ok(None) };
    let digits = |s: &str| s.bytes().all(|c| c.is_ascii_digit());
    if !digits(a) || !digits(b) || (a.is_empty() && b.is_empty()) { return Ok(None); }
    let (from, to) = if a.is_empty() { (len.saturating_sub(b.parse().unwrap_or(u64::MAX)), len.saturating_sub(1)) } else { (a.parse().unwrap_or(u64::MAX), b.parse().unwrap_or(u64::MAX).min(len.saturating_sub(1))) };
    if from > to || from >= len { Err(()) } else { Ok(Some((from, to))) }
}
/// A file as it is on disk. It is read while it is sent, so a slow device costs a small buffer and nobody else's time.
pub async fn send(path: &Path, method: &Method, h: &HeaderMap, cache: &str) -> Response<Body> {
    let gone = || problem(404, "not found");
    let Ok(mut f) = tokio::fs::File::open(path).await else { return gone() };
    let Ok(m) = f.metadata().await else { return gone() };
    if !m.is_file() { return gone(); }
    let len = m.len();
    let at = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or_default();
    let tag = format!("\"{:x}-{len:x}\"", at);
    let same = [(header::ETAG, tag.as_str()), (header::CACHE_CONTROL, cache), (header::X_CONTENT_TYPE_OPTIONS, "nosniff"), (header::ACCEPT_RANGES, "bytes"), (header::CONTENT_TYPE, kind(path))];
    if has(h, &tag) && !h.contains_key(header::RANGE) { return answer(StatusCode::NOT_MODIFIED, &same, Body::empty()); }
    // If-Range: the part only counts for the version the player started with.
    let part = if h.get(header::IF_RANGE).is_some_and(|v| v.to_str().ok() != Some(&tag)) { Ok(None) } else { range(h, len) };
    let (code, from, to) = match part {
        Err(()) => return answer(StatusCode::RANGE_NOT_SATISFIABLE, &[(header::CONTENT_RANGE, &format!("bytes */{len}"))], Body::empty()),
        Ok(None) => (StatusCode::OK, 0, len),
        Ok(Some((a, b))) => (StatusCode::PARTIAL_CONTENT, a, b + 1),
    };
    if from > 0 && f.seek(std::io::SeekFrom::Start(from)).await.is_err() { return gone(); }
    let body = if method == Method::HEAD { Body::empty() } else { Body::from_stream(tokio_util::io::ReaderStream::with_capacity(f.take(to - from), 64 * 1024)) };
    let mut r = answer(code, &same, body);
    r.headers_mut().insert(header::CONTENT_LENGTH, HeaderValue::from(to - from));
    if code == StatusCode::PARTIAL_CONTENT && let Ok(v) = HeaderValue::from_str(&format!("bytes {from}-{}/{len}", to - 1)) { r.headers_mut().insert(header::CONTENT_RANGE, v); }
    r
}
/// Text that is in memory: compressed when that helps and the browser takes it.
pub fn text(kind: &str, plain: Bytes, packed: Option<Bytes>, tag: &str, cache: &str, h: &HeaderMap) -> Response<Body> {
    let packed = packed.filter(|_| takes_gzip(h));
    let tag = if packed.is_some() { format!("\"{tag}-gz\"") } else { format!("\"{tag}\"") };
    let mut head = vec![(header::ETAG, tag.as_str()), (header::CACHE_CONTROL, cache), (header::X_CONTENT_TYPE_OPTIONS, "nosniff"), (header::CONTENT_TYPE, kind), (header::VARY, "Accept-Encoding")];
    if has(h, &tag) { return answer(StatusCode::NOT_MODIFIED, &head, Body::empty()); }
    if packed.is_some() { head.push((header::CONTENT_ENCODING, "gzip")); }
    answer(StatusCode::OK, &head, packed.unwrap_or(plain))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    fn h(k: HeaderName, v: &str) -> HeaderMap { let mut m = HeaderMap::new(); m.insert(k, HeaderValue::from_str(v).expect("header")); m }
    #[test]
    fn parts_of_a_file() {
        for (ask, want) in [("bytes=0-9", Ok(Some((0, 9)))), ("bytes=10-", Ok(Some((10, 99)))), ("bytes=-5", Ok(Some((95, 99)))), ("bytes=-500", Ok(Some((0, 99)))), ("bytes=90-500", Ok(Some((90, 99)))), ("bytes=100-", Err(())), ("bytes=5-4", Err(())), ("bytes=-0", Err(())), ("bytes=-", Ok(None)), ("bytes=0-1,3-4", Ok(None)), ("lines=1-2", Ok(None)), ("bytes=99999999999999999999-", Err(()))] { assert_eq!(range(&h(header::RANGE, ask), 100), want, "{ask}"); }
        assert_eq!(range(&h(header::RANGE, "bytes=0-"), 0), Err(()));
    }
    #[test]
    fn who_takes_gzip() {
        for (v, want) in [("gzip, deflate, br", true), ("br;q=1.0, gzip;q=0.8", true), ("GZIP", true), ("gzip;q=0", false), ("gzip; q=0.0", false), ("br", false), ("", false), ("xgzip", false)] { assert_eq!(takes_gzip(&h(header::ACCEPT_ENCODING, v)), want, "{v}"); }
    }
    #[test]
    fn nothing_leads_out_of_the_folder() {
        let base = std::env::temp_dir().join(format!("ns-inside-{}", std::process::id()));
        std::fs::create_dir_all(base.join("in/2026-12")).unwrap();
        std::fs::write(base.join("secret.txt"), "x").unwrap();
        let root = base.join("in");
        assert_eq!(inside(&root, "2026-12/a b.png"), Some(root.join("2026-12").join("a b.png")));
        for bad in ["", "/", "../secret.txt", "2026-12/../../secret.txt", "..\\secret.txt", "/etc/passwd", "C:/Windows/win.ini", "C:\\Windows\\win.ini", "a.png:stream", "a//b", "a/./b", "a.", "a ", "x\u{0}y", "nul?"] { assert_eq!(inside(&root, bad), None, "{bad}"); }
        #[cfg(unix)]
        { std::os::unix::fs::symlink(&base, root.join("link")).unwrap(); assert_eq!(inside(&root, "link/secret.txt"), None); }
        std::fs::remove_dir_all(base).unwrap();
    }
    #[test]
    fn decoding() { assert_eq!(decode("a%20b%C3%A9").as_deref(), Some("a bé")); for bad in ["%", "%2", "%zz", "%ff", "é%"] { assert_eq!(decode(bad), None, "{bad}"); } }
}
