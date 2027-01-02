//! The addresses for downloads (northstar/part-4/api.md), and those that the page of before uses for the same.
use super::{Act, Fetch};
use crate::{Door, data::{downloads::{Part, good_id}, json}, engines::routes::say, files, log, models::Order};
use axum::{body::Body, http::{Method, Request, Response}};
use http_body_util::{BodyExt, Limited};
use reqwest::Url;
use serde_json::{Map, Value, json};
use std::sync::Arc;

/// What a model file can be called.
pub const ENDS: [&str; 7] = ["gguf", "safetensors", "ckpt", "pt", "pth", "bin", "onnx"];
const HERE: &str = "/api/v1/downloads";

pub fn mine(door: &Door, path: &str) -> Option<Arc<Fetch>> {
    let path = path.to_ascii_lowercase();
    door.fetch.clone().filter(|_| path == HERE || path.starts_with("/api/v1/downloads/") || path == "/gw/models/download" || path == "/gw/models/cancel")
}
pub async fn serve(door: &Arc<Door>, f: Arc<Fetch>, own: bool, req: Request<Body>) -> Response<Body> {
    let path = req.uri().path().to_string();
    let low = path.to_ascii_lowercase();
    match *req.method() {
        // What the owner downloads, and from where, is nobody else's business.
        Method::GET if low == HERE && !own => return say(200, &json!({ "list": [], "free": null })),
        Method::GET if low == HERE => return match f.list().await { Ok(l) => say(200, &l), Err(e) => broken(&e) }, Method::POST => {}, _ => return files::problem(405, "method") }
    if let Some((id, what)) = path.get(HERE.len() + 1..).and_then(|r| r.split_once('/')) {
        let what = match what { "pause" => Act::Pause, "go-on" => Act::GoOn, "stop" => Act::Stop, "clear" => Act::Clear, _ => return files::problem(404, "not found") };
        return act(&f, id, what).await;
    }
    if low == "/api/v1/downloads/clear" { return match f.clear().await { Ok(()) => say(200, &json!({ "ok": true })), Err(e) => broken(&e) }; }
    let Ok(b) = Limited::new(req.into_body(), 1 << 20).collect().await else { return files::problem(413, "Request too large.") };
    let Some((Value::Object(a), _)) = json::read(&b.to_bytes()) else { return files::problem(400, "Invalid request.") };
    match low.as_str() {
        "/gw/models/cancel" => act(&f, json::text(a.get("task")), Act::Stop).await,
        HERE | "/gw/models/download" => {
            if f.offline() { return offline(); }
            f.net.allow_home(door.settings.config("northstar.json").get("downloadAllowLan") == Some(&Value::Bool(true)));
            if low == HERE && let (Some(id), Some(find)) = (a.get("pick"), &door.finder) {
                return match crate::models::routes::pick(find, &f, json::text(Some(id)), &Value::Object(a.clone())).await { Ok((id, _)) => say(202, &json!({ "id": id })), Err((c, e)) => files::problem(c, &e) };
            }
            let (mut o, set) = match linked(&a) { Ok(o) => o, Err(e) => return files::problem(400, e) };
            let rel = o.parts.first().map(|p| p.rel.clone()).unwrap_or_default();
            o.open = door.finder.as_ref().zip(o.parts.first()).and_then(|(f, p)| f.open_of(&p.url));
            match f.add(o, set).await { Ok(id) => say(202, &json!({ "id": id, "task": id, "path": rel })), Err((code, e)) => files::problem(code, &e) }
        }
        _ => files::problem(404, "not found"),
    }
}
fn broken(e: &crate::data::Fault) -> Response<Body> { log::line(&format!("downloads: {e}")); files::problem(500, "The data could not be saved or read. See front-door.log for details.") }
/// What Offline first answers wherever something would be fetched or searched.
pub fn offline() -> Response<Body> { say(409, &json!({ "error": crate::network::NO, "code": "offline" })) }
async fn act(f: &Arc<Fetch>, id: &str, what: Act) -> Response<Body> {
    if !good_id(id) { return files::problem(404, "Download not found."); }
    if what == Act::GoOn && f.offline() { return offline(); }
    match f.act(id, what).await { Ok(true) => say(200, &json!({ "ok": true })), Ok(false) => files::problem(404, "Download not found."), Err(e) => broken(&e) }
}
/// The last part of a name that a person or a link gave, without what Windows doesn't allow.
pub fn safe_name(n: &str) -> String { n.rsplit(['/', '\\']).next().unwrap_or_default().chars().filter(|c| !c.is_control() && !"<>:\"|?*".contains(*c)).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ").trim_matches(['.', ' ']).to_string() }
type Linked = (Order, Option<(String, u64)>);
/// A file by its link: {kind, url, folder?, name?, use?, main?, ctx?, group?, count?}.
fn linked(a: &Map<String, Value>) -> Result<Linked, &'static str> {
    const LINK: &str = "Enter the full https:// link to the file.";
    let kind = json::text(a.get("kind"));
    if !matches!(kind, "llm" | "image") { return Err("kind must be llm or image."); }
    let mut url = Url::parse(json::text(a.get("url")).trim()).ok().filter(|u| u.scheme() == "https" && u.host_str().is_some() && u.as_str().len() <= 4000).ok_or(LINK)?;
    url.set_fragment(None);
    // The page about a file on Hugging Face becomes the file.
    if url.host_str() == Some("huggingface.co") && url.path().contains("/blob/") { let p = url.path().replacen("/blob/", "/resolve/", 1); url.set_path(&p); }
    let named = json::text(a.get("name"));
    let name = safe_name(&if named.is_empty() { files::decode(url.path().rsplit('/').next().unwrap_or_default()).unwrap_or_default() } else { named.to_string() });
    let (stem, end) = name.rsplit_once('.').unwrap_or((&name, ""));
    if stem.is_empty() || !ENDS.contains(&end.to_ascii_lowercase().as_str()) { return Err("Enter a model file name ending in .gguf, .safetensors, .ckpt, .pt, .pth, .bin or .onnx."); }
    let folder = safe_name(json::text(a.get("folder")));
    let rel = if kind == "image" && !folder.is_empty() { format!("{folder}/{name}") } else { name.clone() };
    let roles: Vec<&str> = a.get("use").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).filter(|r| matches!(*r, "chat" | "code")).collect();
    let set = match (json::text(a.get("group")), a.get("count").and_then(Value::as_u64)) {
        ("", _) | (_, None) => None,
        (g, Some(n)) if g.len() <= 40 && g.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)) && (1..=400).contains(&n) => Some((g.to_string(), n)),
        _ => return Err("Invalid file set."),
    };
    let main = a.get("main") == Some(&Value::Bool(true)) || set.is_none();
    if !roles.is_empty() && kind != "llm" { return Err("Chat and Code require a language model."); }
    let mut then = Map::new();
    let mut put = |k: &str, v: Value| { then.insert(k.into(), v); };
    if !roles.is_empty() { put("do", "use".into()); put("roles", json!(roles)); }
    if main { put("main", rel.as_str().into()); }
    if let Some(n) = a.get("ctx").and_then(Value::as_u64).filter(|n| (512..=4_194_304).contains(n)) { put("ctx", n.into()); }
    let shown = stem.strip_suffix("-00001").unwrap_or(stem);
    let shown = shown.split_once("-00001-of-").map_or(shown, |(s, _)| s);
    let part = Part { url: url.to_string(), kind: kind.into(), rel, ..Part::default() };
    Ok((Order { name: shown.into(), feature: if kind == "llm" { "chat" } else { "" }.into(), parts: vec![part], then: Value::Object(then), open: None }, set))
}
