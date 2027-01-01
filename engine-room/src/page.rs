//! The page and its files, from the folder `web`. A deploy is seen at the next opening: every script and stylesheet carries
//! the hash of its content, so a browser keeps it for good and asks only for this page. The color and settings go inside
//! the page, so its first picture is already the owner's.
use crate::{Door, files, sha256_hex};
use axum::{body::{Body, Bytes}, http::{HeaderMap, Method, Response}};
use serde_json::Value;
use std::{collections::HashMap, path::Path, sync::{Arc, Mutex, atomic::{AtomicU64, Ordering}}, time::{Duration, Instant}};

type Stamp = Option<(std::time::SystemTime, u64)>;
struct Asset { stamp: Stamp, plain: Bytes, packed: Option<Bytes>, hash: String }
#[derive(Clone)]
struct Look { at: Instant, changes: u64, stamps: [Stamp; 3], ui: Arc<Value> }
#[derive(Default)]
pub struct Page { assets: Mutex<HashMap<String, Arc<Asset>>>, look: Mutex<Option<Look>>, pub changes: AtomicU64 }

/// /core.js, /base.css: a name in the web folder itself.
fn asset_name(path: &str) -> Option<&str> {
    let n = path.strip_prefix('/')?;
    let (stem, ext) = n.rsplit_once('.')?;
    (matches!(ext, "js" | "css") && !stem.is_empty() && stem.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')).then_some(n)
}
fn picture_name(path: &str) -> Option<&str> {
    let n = path.strip_prefix('/')?;
    let numbers = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let sized = n.strip_suffix(".png").is_some_and(|s| s.strip_prefix("icon-").is_some_and(numbers) || s.strip_prefix("startup-").and_then(|s| s.split_once('x')).is_some_and(|(w, h)| numbers(w) && numbers(h)));
    (sized || matches!(n, "apple-touch-icon.png" | "favicon.ico" | "icon.svg")).then_some(n)
}

/// Some when this address is a page file. None: it belongs to the old gateway.
pub async fn serve(door: &Door, method: &Method, path: &str, query: Option<&str>, h: &HeaderMap) -> Option<Response<Body>> {
    if method != Method::GET && method != Method::HEAD { return None; }
    let web = door.settings.root.join("web");
    if matches!(path, "/" | "/index.html") { return page(door, &web, h).await; }
    if path == "/manifest.webmanifest" { return manifest(door, &web, h).await; }
    if let Some(n) = picture_name(path) { let f = web.join(n); return if f.is_file() { Some(files::send(&f, method, h, "public, max-age=86400").await) } else { None }; }
    let n = asset_name(path)?;
    let a = asset(door, &web, n).await?;
    let current = query.is_some_and(|q| q.split('&').any(|p| p.strip_prefix("v=") == a.hash.get(..12)));
    Some(files::text(files::kind(Path::new(n)), a.plain.clone(), a.packed.clone(), a.hash.get(..16)?, if current { files::FOREVER } else { files::ASK_AGAIN }, h))
}
async fn asset(door: &Door, web: &Path, name: &str) -> Option<Arc<Asset>> {
    let path = web.join(name);
    let stamp = crate::settings::stamp(&path);
    stamp?;
    if let Some(a) = door.page.assets.lock().ok()?.get(name).filter(|a| a.stamp == stamp) { return Some(a.clone()); }
    let read = tokio::task::spawn_blocking(move || std::fs::read(&path).ok().map(|b| (sha256_hex(&b), files::worth_gzip(b.len()).then(|| Bytes::from(files::gzip(&b, true))), Bytes::from(b)))).await.ok()??;
    let a = Arc::new(Asset { stamp, plain: read.2, packed: read.1, hash: read.0 });
    door.page.assets.lock().ok()?.insert(name.to_string(), a.clone());
    Some(a)
}

/// The page's settings, from the old gateway's /gw/ui.js. Kept until something may have changed them: any change that went
/// through this door, or one of the files they are made from. While the welcome screen is due they are asked for each time.
/// A gateway that is busy or off doesn't hold the page up: the last known settings go out.
async fn look(door: &Door) -> Option<Arc<Value>> {
    let config = door.settings.root.join("config");
    let now = Look { at: Instant::now(), changes: door.page.changes.load(Ordering::SeqCst), stamps: ["models.json", "northstar.json", "chat-model.json"].map(|f| crate::settings::stamp(&config.join(f))), ui: Arc::new(Value::Null) };
    let last = door.page.look.lock().ok()?.clone();
    if let Some(l) = &last && l.changes == now.changes && l.stamps == now.stamps && l.ui.get("setup") != Some(&Value::Bool(true)) && l.at.elapsed() < Duration::from_secs(600) { return Some(l.ui.clone()); }
    let wait = Duration::from_millis(if last.is_some() { 1500 } else { 8000 });
    let fresh = tokio::time::timeout(wait, door.ask("/gw/ui.js")).await.ok().flatten().and_then(|b| {
        let t = std::str::from_utf8(&b).ok()?;
        serde_json::from_str::<Value>(t.trim().strip_prefix("window.NORTHSTAR_UI = ")?.trim_end_matches(';')).ok()
    });
    match fresh {
        Some(ui) => { let ui = Arc::new(ui); *door.page.look.lock().ok()? = Some(Look { ui: ui.clone(), ..now }); Some(ui) }
        None => last.map(|l| l.ui),
    }
}
async fn page(door: &Door, web: &Path, h: &HeaderMap) -> Option<Response<Body>> {
    let html = tokio::fs::read_to_string(web.join("index.html")).await.ok()?;
    let mut out = String::with_capacity(html.len() + 8192);
    // href="/base.css" and src="/core.js" get ?v=<hash>
    let mut rest = html.as_str();
    while let Some(i) = rest.find("=\"/") {
        let (before, after) = rest.split_at(i + 2);
        out.push_str(before);
        let name = after.split_once('"').map(|(n, _)| n).unwrap_or_default();
        rest = after;
        if (before.ends_with("href=\"") || before.ends_with("src=\"")) && let Some(n) = asset_name(name) && let Some(a) = asset(door, web, n).await {
            out.push_str(name); out.push_str("?v="); out.push_str(a.hash.get(..12)?);
            rest = after.get(name.len()..)?;
        }
    }
    out.push_str(rest);
    if let Some(ui) = look(door).await {
        out = out.replacen("<script src=\"/gw/ui.js\"></script>", &format!("<script>window.NORTHSTAR_UI = {};</script>", ui.to_string().replace('<', "\\u003c")), 1); // no "</script>" from a model's name
        let accent = ui.pointer("/brand/accent").and_then(Value::as_str).unwrap_or_default();
        if accent.len() == 7 && accent.strip_prefix('#').is_some_and(|c| c.bytes().all(|b| b.is_ascii_hexdigit())) { out = out.replacen("<html lang=\"en\">", &format!("<html lang=\"en\" data-accent style=\"--accent:{accent}\">"), 1); } // as setAccent does (core.js)
    } // without them the page asks /gw/ui.js itself
    if let Some(l) = crate::engines::parts::line(&door.settings.root) { // from the first picture on, before a script has run
        out = out.replacen("<p id=\"splashText\"></p>", &format!("<p id=\"splashText\">{}</p>", l.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")), 1);
    }
    let tag = sha256_hex(out.as_bytes());
    let packed = takes(h, &out);
    Some(files::text("text/html; charset=utf-8", Bytes::from(out), packed, tag.get(..16)?, files::ASK_AGAIN, h))
}
fn takes(h: &HeaderMap, t: &str) -> Option<Bytes> { (files::takes_gzip(h) && files::worth_gzip(t.len())).then(|| Bytes::from(files::gzip(t.as_bytes(), false))) }
/// The name it installs under follows the app's name.
async fn manifest(door: &Door, web: &Path, h: &HeaderMap) -> Option<Response<Body>> {
    let mut m: Value = serde_json::from_str(tokio::fs::read_to_string(web.join("manifest.webmanifest")).await.ok()?.trim_start_matches('\u{feff}')).ok()?;
    let ui = look(door).await?;
    let word = |k: &str| ui.pointer(&format!("/brand/{k}")).and_then(Value::as_str).unwrap_or("Northstar").to_string();
    let o = m.as_object_mut()?;
    o.insert("name".into(), format!("{} Studio", word("appName")).into());
    o.insert("short_name".into(), word("shortName").into());
    let t = m.to_string();
    let tag = sha256_hex(t.as_bytes());
    let packed = takes(h, &t);
    Some(files::text(files::kind(Path::new("m.webmanifest")), Bytes::from(t), packed, tag.get(..16)?, files::ASK_AGAIN, h))
}

/// /gw/file/<path>: the pictures, videos and songs. Deleted ones wait in .trash and are not shown.
pub async fn made(door: &Door, method: &Method, path: &str, h: &HeaderMap) -> Option<Response<Body>> {
    let asked = path.strip_prefix("/gw/file/").filter(|_| method == Method::GET || method == Method::HEAD)?;
    let base = door.settings.studio()?;
    let full = files::decode(asked).and_then(|a| files::inside(&base, &a)).filter(|f| !f.strip_prefix(&base).ok().and_then(|r| r.iter().next()).is_some_and(|d| d.eq_ignore_ascii_case(".trash")));
    Some(match full { Some(f) => files::send(&f, method, h, "private, max-age=31536000, immutable").await, None => files::problem(404, "not found") })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        for n in ["/core.js", "/clip-ai.js", "/fonts.css", "/occt2.js"] { assert!(asset_name(n).is_some(), "{n}"); }
        for n in ["/Core.js", "/../core.js", "/a/b.js", "/core.js.map", "/.js", "/gateway.ps1", "core.js", "/a_b.js", "/index.html"] { assert!(asset_name(n).is_none(), "{n}"); }
        for n in ["/icon-192.png", "/icon.svg", "/favicon.ico", "/apple-touch-icon.png", "/startup-1179x2556.png"] { assert!(picture_name(n).is_some(), "{n}"); }
        for n in ["/icon-.png", "/icon-1a.png", "/startup-1x.png", "/startup-1.png", "/other.png", "/icon-1/../x.png"] { assert!(picture_name(n).is_none(), "{n}"); }
    }
}
