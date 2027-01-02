//! The page and its files, from the folder `web`. A deploy is seen at the next opening: every script and stylesheet carries
//! the hash of its content, so a browser keeps it for good and asks only for this page. The color and settings go inside
//! the page, so its first picture is already the owner's.
use crate::{Door, files, sha256_hex};
use axum::{body::{Body, Bytes}, http::{HeaderMap, HeaderValue, Method, Response, StatusCode, header}};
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
pub fn picture_name(path: &str) -> Option<&str> {
    let n = path.strip_prefix('/')?;
    let numbers = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let sized = n.strip_suffix(".png").is_some_and(|s| s.strip_prefix("icon-").is_some_and(numbers) || s.strip_prefix("startup-").and_then(|s| s.split_once('x')).is_some_and(|(w, h)| numbers(w) && numbers(h)));
    (sized || matches!(n, "apple-touch-icon.png" | "favicon.ico" | "icon.svg")).then_some(n)
}

/// Some when this address is a page file. None: it belongs to the old gateway.
pub async fn serve(door: &Door, method: &Method, path: &str, query: Option<&str>, h: &HeaderMap) -> Option<Response<Body>> {
    if method != Method::GET && method != Method::HEAD { return None; }
    let web = door.settings.root.join("web");
    if matches!(path, "/" | "/index.html") { return page(door, &web, query.unwrap_or_default(), h).await; }
    if path == "/manifest.webmanifest" { return manifest(door, &web, h).await; }
    if let Some(n) = picture_name(path) { let f = web.join(n); return if f.is_file() { Some(files::send(&f, method, h, "public, max-age=86400").await) } else { None }; }
    if path == "/gw/ui.js" { return Some(settings(door).await); }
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
/// /gw/ui.js: the same settings as plain data. As the script that the old gateway makes of them, any site could have loaded it into its own page
/// and read your models' names, in a browser that doesn't say who asks. Also in it: what is being installed, for the line under the star.
async fn settings(door: &Door) -> Response<Body> {
    let Some(ui) = look(door).await else { return files::problem(503, "Northstar is still starting.") };
    let mut ui = (*ui).clone();
    if let (Some(o), Some(l)) = (ui.as_object_mut(), crate::engines::parts::line(&door.settings.root)) { o.insert("installing".into(), l.into()); }
    files::answer(StatusCode::OK, &[(header::CONTENT_TYPE, "application/json; charset=utf-8"), (header::CACHE_CONTROL, "no-store"), (header::X_CONTENT_TYPE_OPTIONS, "nosniff")], ui.to_string())
}
/// Where the settings stand in a page. Today's page has them in itself, so its first picture is the owner's. The frame and the page inside it
/// are kept on the device (sw.js) and open before the computer was asked, so nothing that says what you have may stand in them: the frame asks
/// for it while it opens (frame-kit.js) and hands it to the page inside.
const TAG: &str = "<script src=\"/gw/ui.js\"></script>";
const ASKS: &str = "<script>window.NORTHSTAR_UI = fetch('/gw/ui.js', { cache: 'no-store' }).then(r => r.ok ? r.json() : null).catch(() => null);</script>";
const HANDED: &str = "<script>window.NORTHSTAR_UI = parent.NorthstarFrame ? parent.NorthstarFrame.ui() : {};</script>";
/// When they aren't known yet: today's page waits for them, as it would for a script.
const WAITS: &str = "<script>try { const q = new XMLHttpRequest(); q.open('GET', '/gw/ui.js', false); q.send(); if (q.status === 200) window.NORTHSTAR_UI = JSON.parse(q.responseText); } catch {}</script>";

/// Which page "/" is: today's, or the new frame with today's page inside it. config\engine-room.json, read at every opening:
/// "frame": "old" (today's, for everyone), "try" (today's, and Manage offers the new one to each device), "new" (the other way round).
/// What a device chose is in a cookie from here: one that a script sets is gone from an iPhone after seven days.
pub fn frame_word(door: &Door) -> &'static str {
    match door.settings.config("engine-room.json").get("frame").and_then(Value::as_str) { Some("new") => "new", Some("try") => "try", _ => "old" }
}
const CHOICE: &str = "northstar-frame";
fn in_frame(word: &str, query: &str, h: &HeaderMap) -> bool {
    // inside: the page that the frame opens in itself. full: Studio or Code as a page of its own.
    if word == "old" || query.split('&').any(|q| matches!(q.split_once('=').map_or(q, |q| q.0), "inside" | "full")) { return false; }
    let chose = h.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';')).find_map(|c| c.trim().strip_prefix(CHOICE)?.strip_prefix('='));
    match chose { Some("new") => true, Some("old") => false, _ => word == "new" }
}
/// POST /api/v1/frame {"use": "new" | "old"}: what this device wants from now on.
pub fn choose(door: &Door, body: &[u8]) -> Response<Body> {
    let to = serde_json::from_slice::<Value>(body).ok().and_then(|v| match v.get("use").and_then(Value::as_str) { Some("new") => Some("new"), Some("old") => Some("old"), _ => None });
    let Some(to) = to else { return files::problem(400, "use: new or old") };
    if frame_word(door) == "old" { return files::problem(409, "The new look is switched off on this computer.") }
    files::answer(StatusCode::OK, &[(header::CONTENT_TYPE, "application/json; charset=utf-8"), (header::CACHE_CONTROL, "no-store"), (header::SET_COOKIE, &format!("{CHOICE}={to}; Path=/; Max-Age=31536000; SameSite=Lax; HttpOnly"))], "{\"ok\":true}")
}
/// Between the sign-in and here only: the word for this device's previews (login\mod.rs).
pub const RAW_WORD: &str = "x-northstar-raw";
/// What a page of Northstar may load and run: its own files, and the scripts that stand in it as it goes out. Each of those is named by what
/// it says (its hash), not by a word that is new each time: the page is kept by the browser and by sw.js, and its rule has to fit it then
/// too. So a name or a sentence that slips into the page as HTML runs nothing. tests\csp.js reads this line: the page tests have it as well.
const RULE: &str = "default-src 'self'; script-src 'self' {scripts}; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' data: blob:; font-src 'self' data:; connect-src 'self' {code}; frame-src 'self' {code}; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'self'";
/// For any other answer that a browser would open as a page: the old gateway's, an engine's, or a picture that can hold a script.
pub const NO_PAGE: &str = "sandbox; default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'self'";
pub fn is_page(kind: &str) -> bool { let k = kind.to_ascii_lowercase(); k.starts_with("text/html") || k.contains("xml") }
/// The scripts that stand in a page, each as the word that lets it run.
pub fn scripts(html: &str) -> String {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let (mut all, mut rest) = (Vec::new(), html);
    while let Some((_, r)) = rest.split_once("<script") {
        let Some((tag, r)) = r.split_once('>') else { break };
        let Some((text, r)) = r.split_once("</script>") else { break };
        rest = r;
        if !tag.contains(" src=") { all.push(format!("'sha256-{}'", STANDARD.encode(<sha2::Sha256 as sha2::Digest>::digest(text.as_bytes())))); }
    }
    all.join(" ")
}
/// `host`: the name and port the page was asked for under (access.rs knows it). Code's workspace has the same name and a port of its own
/// (wsUrl in code.js).
fn rule(html: &str, host: &str) -> String {
    let name = host.split(':').next().unwrap_or_default();
    let code = if name == "127.0.0.1" || name.eq_ignore_ascii_case("localhost") { format!("http://{name}:4097") } else { format!("https://{name}:8443") };
    RULE.replace("{scripts}", &scripts(html)).replace("{code}", &code)
}
/// The frame has the head of today's page, so there is one of it.
fn with_head(frame: &str, index: &str) -> Option<String> {
    let head = index.split_once("<head>")?.1.split_once("<!-- end of what frame.html takes over -->")?.0;
    let (before, rest) = frame.split_once("<!-- The head of index.html")?;
    Some([before, head, rest.split_once("-->")?.1].concat())
}
/// The new look's own color, until you choose one: the first in the list of frame-look.js. Today's page keeps its three.
const COLOR: &str = "#9a6bff";
/// The color on <html>, or nothing. Only a plain #rrggbb ever gets into the page.
fn color(set: &str, new: bool) -> Option<&str> {
    if set.len() == 7 && set.strip_prefix('#').is_some_and(|c| c.bytes().all(|b| b.is_ascii_hexdigit())) { Some(set) } else if new { Some(COLOR) } else { None }
}
async fn page(door: &Door, web: &Path, query: &str, h: &HeaderMap) -> Option<Response<Body>> {
    let word = frame_word(door);
    let mut html = tokio::fs::read_to_string(web.join("index.html")).await.ok()?;
    let (mut frame, inside) = (in_frame(word, query, h), word != "old" && query == "inside=1");
    if frame {
        match tokio::fs::read_to_string(web.join("frame.html")).await.ok().and_then(|f| with_head(&f, &html)) { Some(f) => html = f, None => { frame = false; crate::log::line("web\\frame.html can't be used, so today's page goes out") } }
    }
    let mut out = String::with_capacity(html.len() + 8192);
    // href="/base.css", src="/core.js" and "kit": "/frame-kit.js" get ?v=<hash>
    let mut rest = html.as_str();
    while let Some(i) = rest.find("\"/") {
        let (before, after) = rest.split_at(i + 1);
        out.push_str(before);
        let name = after.split_once('"').map(|(n, _)| n).unwrap_or_default();
        rest = after;
        if ["href=\"", "src=\"", "\": \""].iter().any(|w| before.ends_with(w)) && let Some(n) = asset_name(name) && let Some(a) = asset(door, web, n).await {
            out.push_str(name); out.push_str("?v="); out.push_str(a.hash.get(..12)?);
            rest = after.get(name.len()..)?;
        }
    }
    out.push_str(rest);
    if word != "old" { out = out.replacen("<html lang=\"en\"", &format!("<html lang=\"en\" data-frame=\"{word}\""), 1); }
    if word != "old" && crate::manage::on(door) { out = out.replacen("<html lang=\"en\"", "<html lang=\"en\" data-manage=\"new\"", 1); } // both pages: the one inside leaves Manage to the frame
    let locked = door.login.on();
    if locked { out = out.replacen("<html lang=\"en\"", &format!("<html lang=\"en\" data-login=\"{}\"", h.get(RAW_WORD).and_then(|v| v.to_str().ok()).unwrap_or_default()), 1); } // sign-in.js. Letters and digits only
    if frame && crate::manage::on(door) && door.settings.config("engine-room.json").get("setup").and_then(Value::as_str) == Some("new") { out = out.replacen("<html lang=\"en\"", "<html lang=\"en\" data-setup=\"new\"", 1); } // its screens are parts of the new Settings
    let ui = look(door).await;
    out = out.replacen(TAG, &match &ui { _ if frame => ASKS.to_string(), _ if inside => HANDED.to_string(), Some(ui) => format!("<script>window.NORTHSTAR_UI = {};</script>", ui.to_string().replace('<', "\\u003c")), None => WAITS.to_string() }, 1); // no "</script>" from a model's name
    let set = ui.as_ref().and_then(|u| u.pointer("/brand/accent")).and_then(Value::as_str).unwrap_or_default();
    if let Some(accent) = color(set, frame || inside || word != "old" && query == "full=1") { out = out.replacen("<html lang=\"en\"", &format!("<html lang=\"en\" data-accent style=\"--accent:{accent}\""), 1); } // as setAccent does (core.js)
    if !frame && let Some(l) = crate::engines::parts::line(&door.settings.root) { // from the first picture on, before a script has run
        out = out.replacen("<p id=\"splashText\"></p>", &format!("<p id=\"splashText\">{}</p>", l.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")), 1);
    }
    if out.contains('\r') { out = out.replace("\r\n", "\n"); } // as a browser reads it, before it works out the hash of a script
    let rule = rule(&out, h.get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or_default());
    let tag = sha256_hex(out.as_bytes());
    let packed = takes(h, &out);
    let mut r = files::text("text/html; charset=utf-8", Bytes::from(out), packed, tag.get(..16)?, files::ASK_AGAIN, h);
    r.headers_mut().insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_str(&rule).ok()?);
    // Your settings and the names of your models stand in it. With the sign-in on neither the browser nor sw.js keeps it.
    if locked { r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store")); r.headers_mut().remove(header::ETAG); }
    Some(r)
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

/// /gw/file/<path>: the pictures, videos and songs. Deleted ones wait in .trash and are not shown. Only those are shown by a browser, and
/// without a script: a page that lies in this folder (an engine or the model wrote it) is saved, never opened, or it could do all that you can.
pub async fn made(door: &Door, method: &Method, path: &str, h: &HeaderMap) -> Option<Response<Body>> {
    let asked = path.get(.."/gw/file/".len()).filter(|p| p.eq_ignore_ascii_case("/gw/file/")).and_then(|p| path.get(p.len()..)).filter(|_| method == Method::GET || method == Method::HEAD)?;
    let base = door.settings.studio()?;
    let full = files::decode(asked).and_then(|a| files::inside(&base, &a)).filter(|f| !f.strip_prefix(&base).ok().and_then(|r| r.iter().next()).is_some_and(|d| d.eq_ignore_ascii_case(".trash")));
    let Some(f) = full else { return Some(files::problem(404, "not found")) };
    let mut r = files::send(&f, method, h, "private, max-age=31536000, immutable").await;
    let kind = files::kind(&f);
    let shown = ["image/", "video/", "audio/"].iter().any(|k| kind.starts_with(k));
    if r.status().is_success() || r.status() == StatusCode::NOT_MODIFIED {
        // A video that is opened by itself asks for its own parts, so it stays one of this address. No script runs in either.
        r.headers_mut().insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(if shown && !is_page(kind) { "sandbox allow-same-origin; default-src 'none'; img-src 'self'; media-src 'self'; style-src 'unsafe-inline'; frame-ancestors 'self'" } else { NO_PAGE }));
        if !shown { r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/octet-stream")); r.headers_mut().insert(header::CONTENT_DISPOSITION, HeaderValue::from_static("attachment")); }
    }
    Some(r)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    #[test]
    fn your_color_and_else_the_new_look_is_purple() {
        assert_eq!((color("#a1b2c3", false), color("#a1b2c3", true)), (Some("#a1b2c3"), Some("#a1b2c3")));
        assert_eq!((color("", false), color("", true)), (None, Some("#9a6bff")));
        for bad in ["#fff", "red;}", "#12345g", "#1234567", "#\u{e9}1234"] { assert_eq!((color(bad, false), color(bad, true)), (None, Some(COLOR)), "{bad}"); }
    }
    #[test]
    fn who_gets_the_new_frame() {
        let c = |v: &str| { let mut h = HeaderMap::new(); if !v.is_empty() { h.insert(header::COOKIE, v.parse().unwrap()); } h };
        for (word, query, cookie, new) in [
            ("old", "", "", false), ("old", "", "northstar-frame=new", false), ("try", "", "", false), ("try", "", "a=b; northstar-frame=new", true), ("new", "", "", true), ("new", "", "northstar-frame=old", false), ("new", "", "northstar-frame=else", true),
            ("new", "inside=1", "", false), ("try", "full=1", "northstar-frame=new", false), ("new", "v=2&full", "", false), ("new", "insider=1", "", true), ("try", "", "x-northstar-frame=new", false),
        ] { assert_eq!(in_frame(word, query, &c(cookie)), new, "{word} {query} {cookie}"); }
    }
    #[test]
    fn the_frame_takes_the_head_of_todays_page() {
        let index = "<html><head><title>x</title><!-- end of what frame.html takes over --><link></head>";
        assert_eq!(with_head("<head>\n<!-- The head of index.html, here -->\n<script></script>", index).unwrap(), "<head>\n<title>x</title>\n<script></script>");
        assert!(with_head("<head></head>", index).is_none() && with_head("<!-- The head of index.html -->", "<head></head>").is_none());
        // the real ones
        let web = Path::new(env!("CARGO_MANIFEST_DIR")).join("../desktop/web");
        let read = |n: &str| std::fs::read_to_string(web.join(n)).unwrap();
        let t = with_head(&read("frame.html"), &read("index.html")).unwrap();
        for w in ["<title>", "manifest.webmanifest", "importmap", "/frame.js"] { assert_eq!(t.matches(w).count(), 1, "{w}"); }
        // Both are all right with the rule: no script in an attribute, and every script that stands in them has its hash.
        for (t, n) in [(read("index.html"), 1), (t, 4)] {
            assert_eq!(scripts(&t).matches("'sha256-").count(), n);
            assert!(!regex_lite::Regex::new(r#"(?i)\son[a-z]+\s*=\s*["']|javascript:|<base|<object|<embed|(src|href)="https?://[^"]*\.(js|css)"#).unwrap().is_match(&t));
        }
    }
    #[test]
    fn what_a_page_may_run() {
        // The words as others make them: printf 'let a = 1;' | openssl dgst -sha256 -binary | base64
        assert_eq!(scripts("<script src=\"/a.js\"></script><script>let a = 1;</script> <script type=\"importmap\">{}</script><script>cut off"), "'sha256-xY6QKfH9PRsQnLz56nj6MBwiK5oHg+im1Jkpdp1x/Ck=' 'sha256-RBNvo1WzZ4oRRq0W9+hknpT7T8If536DEMBg9hyq/4o='");
        let r = rule("<script>1</script>", "localhost:1240");
        assert!(r.contains("frame-src 'self' http://localhost:4097;") && r.contains("connect-src 'self' http://localhost:4097;") && !r.contains('{') && !r.split("script-src").nth(1).unwrap().split(';').next().unwrap().contains("unsafe"), "{r}");
        assert!(rule("", "studio.example.test").contains("frame-src 'self' https://studio.example.test:8443;") && rule("", "127.0.0.1:1240").contains("http://127.0.0.1:4097;"));
        assert!(["text/html; charset=utf-8", "TEXT/HTML", "application/xhtml+xml", "image/svg+xml", "text/xml"].iter().all(|k| is_page(k)) && !["application/json", "image/png", "text/plain"].iter().any(|k| is_page(k)));
    }
    #[test]
    fn names() {
        for n in ["/core.js", "/clip-ai.js", "/fonts.css", "/occt2.js"] { assert!(asset_name(n).is_some(), "{n}"); }
        for n in ["/Core.js", "/../core.js", "/a/b.js", "/core.js.map", "/.js", "/gateway.ps1", "core.js", "/a_b.js", "/index.html"] { assert!(asset_name(n).is_none(), "{n}"); }
        for n in ["/icon-192.png", "/icon.svg", "/favicon.ico", "/apple-touch-icon.png", "/startup-1179x2556.png"] { assert!(picture_name(n).is_some(), "{n}"); }
        for n in ["/icon-.png", "/icon-1a.png", "/startup-1x.png", "/startup-1.png", "/other.png", "/icon-1/../x.png"] { assert!(picture_name(n).is_none(), "{n}"); }
    }
}
