//! The sign-in page: one answer with everything in it, so nothing else has to be open to a device that hasn't signed in. It stands under
//! /login, and in the place of any page that is asked for without a sign-in: signing in loads that page again, and you are where you wanted
//! to be. What else goes out without a sign-in: the icons, the few words a phone needs to install the page, and that Northstar runs.
use crate::{files, page::picture_name, settings::Settings};
use axum::{body::Body, http::{HeaderMap, HeaderValue, Method, Response, StatusCode, header}};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use serde_json::{Value, json};
use std::path::Path;

/// `stale`: this browser brought a sign-in that is over, so what it kept of your pictures goes.
pub async fn page(s: &Settings, m: &Method, code: StatusCode, h: &HeaderMap, stale: bool) -> Response<Body> {
    if m != Method::GET && m != Method::HEAD { return files::problem(405, "method"); }
    let Some((html, rule)) = whole(s).await else { return files::problem(500, "The sign-in page is missing in Northstar's folder (web\\login.html). Install Northstar again.") };
    let mut r = files::answer(code, &[(header::CONTENT_TYPE, "text/html; charset=utf-8"), (header::CACHE_CONTROL, "no-store"), (header::X_CONTENT_TYPE_OPTIONS, "nosniff"), (header::CONTENT_SECURITY_POLICY, &rule), (header::VARY, "Accept-Encoding, Cookie")], Body::empty());
    if m == Method::GET { *r.body_mut() = if files::takes_gzip(h) { r.headers_mut().insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip")); Body::from(files::gzip(html.as_bytes(), false)) } else { Body::from(html) }; }
    if code == StatusCode::UNAUTHORIZED { r.headers_mut().insert(super::MARK, HeaderValue::from_static("1")); }
    if stale { r.headers_mut().insert("clear-site-data", HeaderValue::from_static("\"cache\"")); }
    r
}
/// The page with its style and its script inside, and the rule that no other script may run on it.
async fn whole(s: &Settings) -> Option<(String, String)> {
    let web = s.root.join("web");
    let read = async |n: &str| tokio::fs::read_to_string(web.join(n)).await;
    let (html, css, js) = (read("login.html").await.ok()?, read("login.css").await.ok()?, read("login.js").await.ok()?.replace("\r\n", "\n")); // the hash is of what a browser reads
    let look = read("look.css").await.unwrap_or_default(); // the colors and the star field that every page shares
    let mut html = html.replacen("<link rel=\"stylesheet\" href=\"/login.css\">", &format!("<style>{look}\n{css}</style>"), 1).replacen("<script src=\"/login.js\"></script>", &format!("<script>{js}</script>"), 1);
    let accent = s.config("northstar.json").pointer("/brand/accent").and_then(Value::as_str).unwrap_or_default().to_string();
    if accent.len() == 7 && accent.strip_prefix('#').is_some_and(|c| c.bytes().all(|b| b.is_ascii_hexdigit())) { html = html.replacen("<html lang=\"en\"", &format!("<html lang=\"en\" data-accent style=\"--accent:{accent}\""), 1); } // your color, as page.rs does
    let rule = format!("default-src 'none'; style-src 'unsafe-inline'; script-src 'sha256-{}'; connect-src 'self'; img-src 'self' data:; manifest-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'self'", B64.encode(openssl::sha::sha256(js.as_bytes())));
    Some((html, rule))
}
pub fn version() -> Response<Body> { files::answer(StatusCode::OK, &[(header::CONTENT_TYPE, "application/json; charset=utf-8"), (header::CACHE_CONTROL, "no-store")], json!({ "version": crate::VERSION, "commit": crate::COMMIT, "locked": true }).to_string()) }
/// For somebody who hasn't signed in.
pub async fn instead(s: &Settings, m: &Method, path: &str, h: &HeaderMap, stale: bool) -> Response<Body> {
    if m == Method::GET || m == Method::HEAD {
        if let Some(r) = open(s, m, path, h).await { return r; }
        let word = |n: &str| h.get(n).and_then(|v| v.to_str().ok()).unwrap_or_default();
        let wants = match word("sec-fetch-dest") { "" => word("accept").contains("text/html"), d => matches!(d, "document" | "iframe") };
        if wants { return page(s, m, StatusCode::UNAUTHORIZED, h, stale).await; }
    }
    super::first()
}
/// What everybody may have who may come in at all (access.rs). Nothing in it is about you.
async fn open(s: &Settings, m: &Method, path: &str, h: &HeaderMap) -> Option<Response<Body>> {
    let web = s.root.join("web");
    if let Some(n) = picture_name(path) { return Some(files::send(&web.join(n), m, h, "public, max-age=86400").await); }
    let json = |v: &Value, kind: &str| files::answer(StatusCode::OK, &[(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, "no-store"), (header::X_CONTENT_TYPE_OPTIONS, "nosniff")], if m == Method::HEAD { String::new() } else { v.to_string() });
    match path {
        "/api/v1/health" => Some(json(&json!({ "ok": true, "locked": true }), "application/json; charset=utf-8")), // that it runs, and no more
        // A browser asks for this one without its cookies.
        "/manifest.webmanifest" => {
            let mut v: Value = serde_json::from_str(tokio::fs::read_to_string(web.join("manifest.webmanifest")).await.ok()?.trim_start_matches('\u{feff}')).ok()?;
            let c = s.config("northstar.json");
            let word = |k: &str| c.pointer(&format!("/brand/{k}")).and_then(Value::as_str).filter(|t| !t.is_empty()).unwrap_or("Northstar").to_string();
            let o = v.as_object_mut()?;
            o.insert("name".into(), format!("{} Studio", word("appName")).into());
            o.insert("short_name".into(), word("shortName").into());
            Some(json(&v, files::kind(Path::new("m.webmanifest"))))
        }
        _ => None,
    }
}
