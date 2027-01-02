//! Connected or Offline first: what Northstar may ask the internet for by itself. GET and POST /api/v1/network; the table that it follows is
//! in northstar/deep-pass/builders-list-jan2.md. In Offline first the switches in ROWS go off and are remembered, downloads are held, and
//! models come as files only. Back in Connected everything is as it was, and nothing is turned on that nobody chose.
//! config\network.json: `mode`, and in `was` the switches that Offline first turned off.
use crate::{Door, chat::Chats, data::{json, read_file}, engines::routes::say, fetch::Fetch, files, log, models::{config, find::language}};
use axum::{body::Body, http::{Method, Request, Response}};
use http_body_util::{BodyExt, Limited};
use serde_json::{Map, Value, json};
use std::{path::Path, sync::{Arc, LazyLock}};

const FILE: &str = "network.json";
/// A switch that goes off with Offline first. Whoever owns one adds it to ROWS, and calls `touched` when a person turns it themselves. A part
/// that isn't there has no row.
struct Row { key: &'static str, name: &'static str, /// What it is in Offline first: "off", or "unavailable" when it can't be turned on there.
    gone: &'static str, on: fn(&Path) -> bool, set: fn(&Path, bool) -> Result<(), String> }
/// In the order of the notice: chat_search, code_web, updates, picks, phone.
const ROWS: [Row; 1] = [Row { key: "picks", name: "Weekly refresh of model recommendations", gone: "off", on: language::weekly, set: |root, on| language::set_weekly(root, on).map_err(|e| e.to_string()) }];
/// For a request that needs the internet, in Offline first.
pub const NO: &str = "Model search and links are unavailable in Offline first. Add a local model file, or change the network mode in Settings.";
static ONE: LazyLock<tokio::sync::Mutex<()>> = LazyLock::new(tokio::sync::Mutex::default);

fn saved(root: &Path) -> Map<String, Value> { match read_file(&root.join("config").join(FILE)).ok().flatten().and_then(|b| json::read(&b)) { Some((Value::Object(o), _)) => o, _ => Map::new() } }
pub fn offline(root: &Path) -> bool { saved(root).get("mode").and_then(Value::as_str) == Some("offline") }
fn was(root: &Path, key: &str) -> bool { saved(root).get("was").and_then(|w| w.get(key)) == Some(&Value::Bool(true)) }
/// A person turned this switch themselves: from then on that counts, also after the next change of the mode.
pub fn touched(root: &Path, key: &str) -> Result<(), String> { if !was(root, key) { return Ok(()); } config::change(root, FILE, |c| { if let Some(Value::Object(w)) = c.get_mut("was") { w.remove(key); } Ok(()) }) }

/// At the start: a change that was cut off in the middle is finished.
pub fn settle(root: &Path) { if offline(root) { for r in ROWS { if was(root, r.key) && (r.on)(root) && let Err(e) = (r.set)(root, false) { log::line(&format!("network mode, {}: {e}", r.key)); } } } }
/// All or nothing: Err(the name of what could not be changed), and everything is as it was.
fn switch(root: &Path, off: bool) -> Result<(), &'static str> {
    let rows: Vec<&Row> = ROWS.iter().filter(|r| if off { (r.on)(root) } else { was(root, r.key) }).collect();
    let on: Map<String, Value> = rows.iter().map(|r| (r.key.to_string(), true.into())).collect();
    let bad = |what: &'static str, e: String| { log::line(&format!("network mode, {what}: {e}")); what };
    let mode = |off: bool| config::change(root, FILE, |c| { c.insert("mode".into(), if off { "offline" } else { "connected" }.into()); if off { c.insert("was".into(), on.clone().into()); } else { c.remove("was"); } Ok(()) }).map_err(|e| bad("The mode setting", e));
    // Offline first is written down before the switches go off, Connected after they are on: a power cut in between loses nothing (settle).
    if off { mode(true)?; }
    let mut done = Vec::new();
    let mut r = Ok(());
    for x in rows { if let Err(e) = (x.set)(root, !off) { r = Err(bad(x.name, e)); break; } done.push(x); }
    if r.is_ok() && !off { r = mode(false); }
    if r.is_err() { for x in done { if let Err(e) = (x.set)(root, off) { bad(x.name, e); } } if off { let _ = mode(false); } }
    r
}
/// The mode, and exactly what the other one would change now. `models`: the names of the downloads that it holds or lets go on. `chat`: would Chat's
/// web search change? It is no row of ROWS: it lies in the store, and each chat has one of its own (Chats::offline).
fn now(root: &Path, models: Option<Vec<String>>, chat: bool) -> Value {
    let off = offline(root);
    let row = |key: &str, name: &str, on: &str, gone: &str| { let (from, to) = if off { (gone, on) } else { (on, gone) }; json!({ "key": key, "name": name, "from": from, "to": to }) };
    let mut l: Vec<Value> = ROWS.iter().filter(|r| if off { was(root, r.key) && !(r.on)(root) } else { (r.on)(root) }).map(|r| row(r.key, r.name, "on", r.gone)).collect();
    if chat { l.insert(0, row("chat_search", "Web search in Chat", "on", "off")); }
    if let Some(names) = models { l.push(row("links", "Model links", "available", "files")); l.extend(names.iter().map(|n| row("download", n, "running", "paused"))); }
    json!({ "mode": if off { "offline" } else { "connected" }, "remembered": off && (chat || ROWS.iter().any(|r| was(root, r.key))), "changes": l })
}
async fn state(root: &Path, f: Option<&Arc<Fetch>>, c: Option<Arc<Chats>>) -> Result<Value, String> {
    let n = match f { Some(f) => Some(f.would_change().await.map_err(|e| e.to_string())?), None => None };
    let root = root.to_path_buf();
    tokio::task::spawn_blocking(move || { let chat = match c.filter(|c| c.on()) { Some(c) => c.would_change().map_err(|e| e.to_string())?, None => false }; Ok(now(&root, n, chat)) }).await.map_err(|e| e.to_string())?
}
async fn change(root: &Path, f: Option<&Arc<Fetch>>, c: Option<Arc<Chats>>, first: bool, off: bool) -> Result<(), String> {
    let _one = ONE.lock().await;
    let (r, was) = (root.to_path_buf(), offline(root));
    let set = |off: bool| { let r = r.clone(); async move { tokio::task::spawn_blocking(move || switch(&r, off)).await.unwrap_or(Err("The mode setting")) } };
    let mut done = if was == off { Ok(()) } else { set(off).await };
    if done.is_ok() && let Some(f) = f && let Err(e) = f.hold(off).await {
        log::line(&format!("network mode, downloads: {e}"));
        let _ = f.hold(was).await;
        if was != off { let _ = set(was).await; }
        done = Err("Running downloads");
    }
    if done.is_ok() && let Some(c) = c && let Err(e) = tokio::task::spawn_blocking(move || c.offline(off, first).map_err(|e| e.to_string())).await.unwrap_or_else(|e| Err(e.to_string())) {
        log::line(&format!("network mode, web search in Chat: {e}"));
        if let Some(f) = f { let _ = f.hold(was).await; }
        if was != off { let _ = set(was).await; }
        done = Err("Web search in Chat");
    }
    if done.is_ok() && was != off { log::line(if off { "network mode: Offline first" } else { "network mode: Connected" }); }
    done.map_err(|what| format!("The network mode was not changed: {what} could not be switched. See front-door.log for details."))
}
/// What every open page hears at once.
pub fn tell(door: &Door) { door.live.say("network", &json!({ "mode": if offline(&door.settings.root) { "offline" } else { "connected" } })); }
pub async fn serve(door: &Arc<Door>, own: bool, req: Request<Body>) -> Response<Body> {
    let (root, f, c) = (door.settings.root.clone(), door.fetch.as_ref(), door.chats.clone());
    match *req.method() {
        // What the owner downloads is nobody else's business.
        Method::GET if !own => return say(200, &json!({ "mode": if offline(&root) { "offline" } else { "connected" } })),
        Method::GET => {}
        Method::POST => {
            let Ok(b) = Limited::new(req.into_body(), 4096).collect().await else { return files::problem(413, "Request too large.") };
            let off = match json::read(&b.to_bytes()).as_ref().and_then(|(v, _)| v.get("mode")).and_then(Value::as_str) { Some("offline") => true, Some("connected") => false, _ => return files::problem(400, "mode must be connected or offline.") };
            if let Err(e) = change(&root, f, c.clone(), !json::yes(door.settings.config("northstar.json").get("setupDone")), off).await { return files::problem(500, &e); }
            tell(door);
        }
        _ => return files::problem(405, "method"),
    }
    match state(&root, f, c).await { Ok(v) => say(200, &v), Err(e) => { log::line(&format!("network mode: {e}")); files::problem(500, "The network mode could not be read.") } }
}

#[cfg(test)]
#[path = "network_test.rs"]
mod tests;
