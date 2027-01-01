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
pub async fn serve(door: &Arc<Door>, f: Arc<Fetch>, req: Request<Body>) -> Response<Body> {
    let path = req.uri().path().to_string();
    let low = path.to_ascii_lowercase();
    match *req.method() { Method::GET if low == HERE => return match f.list().await { Ok(l) => say(200, &l), Err(e) => broken(&e) }, Method::POST => {}, _ => return files::problem(405, "method") }
    if let Some((id, what)) = path.get(HERE.len() + 1..).and_then(|r| r.split_once('/')) {
        let what = match what { "pause" => Act::Pause, "go-on" => Act::GoOn, "stop" => Act::Stop, "clear" => Act::Clear, _ => return files::problem(404, "not found") };
        return act(&f, id, what).await;
    }
    if low == "/api/v1/downloads/clear" { return match f.clear().await { Ok(()) => say(200, &json!({ "ok": true })), Err(e) => broken(&e) }; }
    let Ok(b) = Limited::new(req.into_body(), 1 << 20).collect().await else { return files::problem(413, "That request is too big.") };
    let Some((Value::Object(a), _)) = json::read(&b.to_bytes()) else { return files::problem(400, "That request can't be read.") };
    match low.as_str() {
        "/gw/models/cancel" => act(&f, json::text(a.get("task")), Act::Stop).await,
        HERE | "/gw/models/download" => {
            f.net.allow_home(door.settings.config("northstar.json").get("downloadAllowLan") == Some(&Value::Bool(true)));
            if low == HERE && let (Some(id), Some(find)) = (a.get("pick"), &door.finder) {
                return match crate::models::routes::pick(find, &f, json::text(Some(id)), &Value::Object(a.clone())).await { Ok((id, _)) => say(202, &json!({ "id": id })), Err((c, e)) => files::problem(c, &e) };
            }
            let (o, set) = match linked(&a) { Ok(o) => o, Err(e) => return files::problem(400, e) };
            let rel = o.parts.first().map(|p| p.rel.clone()).unwrap_or_default();
            match f.add(o, set).await { Ok(id) => say(202, &json!({ "id": id, "task": id, "path": rel })), Err((code, e)) => files::problem(code, &e) }
        }
        _ => files::problem(404, "not found"),
    }
}
fn broken(e: &crate::data::Fault) -> Response<Body> { log::line(&format!("downloads: {e}")); files::problem(500, "Northstar could not save or read this. The log (front-door.log) says more.") }
async fn act(f: &Arc<Fetch>, id: &str, what: Act) -> Response<Body> {
    if !good_id(id) { return files::problem(404, "There is no such download."); }
    match f.act(id, what).await { Ok(true) => say(200, &json!({ "ok": true })), Ok(false) => files::problem(404, "There is no such download."), Err(e) => broken(&e) }
}
/// The last part of a name that a person or a link gave, without what Windows doesn't allow.
pub fn safe_name(n: &str) -> String { n.rsplit(['/', '\\']).next().unwrap_or_default().chars().filter(|c| !c.is_control() && !"<>:\"|?*".contains(*c)).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ").trim_matches(['.', ' ']).to_string() }
type Linked = (Order, Option<(String, u64)>);
/// A file by its link: {kind, url, folder?, for?, about?, name?, use?, main?, ctx?, group?, count?}.
fn linked(a: &Map<String, Value>) -> Result<Linked, &'static str> {
    const LINK: &str = "Paste the full https:// link to the file.";
    let kind = json::text(a.get("kind"));
    if !matches!(kind, "llm" | "image") { return Err("kind must be llm or image."); }
    let mut url = Url::parse(json::text(a.get("url")).trim()).ok().filter(|u| u.scheme() == "https" && u.host_str().is_some() && u.as_str().len() <= 4000).ok_or(LINK)?;
    url.set_fragment(None);
    // The page about a file on Hugging Face becomes the file.
    if url.host_str() == Some("huggingface.co") && url.path().contains("/blob/") { let p = url.path().replacen("/blob/", "/resolve/", 1); url.set_path(&p); }
    let named = json::text(a.get("name"));
    let name = safe_name(&if named.is_empty() { files::decode(url.path().rsplit('/').next().unwrap_or_default()).unwrap_or_default() } else { named.to_string() });
    let (stem, end) = name.rsplit_once('.').unwrap_or((&name, ""));
    if stem.is_empty() || !ENDS.contains(&end.to_ascii_lowercase().as_str()) { return Err("Give it a model file name ending in .gguf, .safetensors, .ckpt, .pt, .pth, .bin or .onnx."); }
    let folder = safe_name(json::text(a.get("folder")));
    let rel = if kind == "image" && !folder.is_empty() { format!("{folder}/{name}") } else { name.clone() };
    let roles: Vec<&str> = a.get("use").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).filter(|r| matches!(*r, "chat" | "code")).collect();
    let set = match (json::text(a.get("group")), a.get("count").and_then(Value::as_u64)) {
        ("", _) | (_, None) => None,
        (g, Some(n)) if g.len() <= 40 && g.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)) && (1..=400).contains(&n) => Some((g.to_string(), n)),
        _ => return Err("That set of files has no good name or number."),
    };
    let main = a.get("main") == Some(&Value::Bool(true)) || set.is_none();
    if !roles.is_empty() && kind != "llm" { return Err("Only a language model can be used for Chat or Code."); }
    let mut then = Map::new();
    let mut put = |k: &str, v: Value| { then.insert(k.into(), v); };
    if !roles.is_empty() { put("do", "use".into()); put("roles", json!(roles)); }
    if main { put("main", rel.as_str().into()); }
    if let Some(n) = a.get("ctx").and_then(Value::as_u64).filter(|n| (512..=4_194_304).contains(n)) { put("ctx", n.into()); }
    // What it is meant for: the file itself is asked as soon as its first bytes are here (models\what.rs).
    let wants = if kind == "llm" { kind } else { Some(json::text(a.get("for"))).filter(|f| matches!(*f, "image" | "edit" | "video" | "upscale")).unwrap_or_default() };
    if !wants.is_empty() { put("for", wants.into()); put("folder", folder.as_str().into()); }
    let shown = stem.strip_suffix("-00001").unwrap_or(stem);
    let shown = shown.split_once("-00001-of-").map_or(shown, |(s, _)| s);
    // The page knows which model the file was made from ("about"); the link says who made the file.
    let from = [crate::models::good_repo(json::text(a.get("about"))), crate::models::repo_of(url.as_str())].into_iter().flatten().collect::<Vec<_>>().join(" ");
    let part = Part { url: url.to_string(), kind: kind.into(), rel, from, ..Part::default() };
    Ok((Order { name: shown.into(), feature: if kind == "llm" { "chat" } else { "" }.into(), parts: vec![part], then: Value::Object(then) }, set))
}
