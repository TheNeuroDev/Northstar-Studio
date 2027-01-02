//! Manage: what is on this computer and what to do with it (GET and POST under /api/v1/manage). Every section of the page (web\manage*.js)
//! has a file of its own here. Off until config\engine-room.json says "manage": "new"; it needs the store, the engines, the downloads and
//! the new frame. While it is off, these addresses don't exist.
//! Two rules: nobody waits while a folder is counted (that goes on beside, and the last numbers are kept), and what changes this
//! computer is only for its owner, here or on a device of their own account.
pub mod clean;
pub mod health;
pub mod kept;
#[cfg(test)]
mod keys;
pub mod lockbox;
pub mod logs;
pub mod move_in;
pub mod move_out;
pub mod moving;
pub mod parts;
pub mod power;
pub mod projects;
pub mod push;
pub mod remote;
pub mod renew;
pub mod safe;
pub mod signed;
pub mod storage;
pub mod swap;
pub mod uninstall;
pub mod unzip;
pub mod updates;
pub mod zip;

use crate::{Caller, Door, engines::routes::say, files, page};
use axum::{body::Body, http::{Method, Request, Response}};
use http_body_util::{BodyExt, Limited};
use serde_json::{Map, Value, json};
use std::sync::{Arc, Mutex};

/// A plain sentence for the person, with the code of the answer.
pub type No = (u16, String);
pub type Said = Result<Value, No>;
pub fn no(code: u16, t: impl Into<String>) -> No { (code, t.into()) }

#[derive(Default)]
pub struct Manage {
    /// What goes on right now, by section. The open pages hear of it as "manage" (live.rs).
    works: Mutex<Map<String, Value>>,
    pub sizes: storage::Sizes,
    pub parts: parts::Parts,
    pub since: health::Since,
    pub updates: updates::Updates,
    /// Where Northstar answers (main.rs).
    pub port: std::sync::OnceLock<u16>,
    pub remote: remote::Remote,
    pub moving: moving::Moving,
    pub safe: safe::Safe,
    pub end: uninstall::End,
    pub push: push::Push,
}
impl Manage {
    /// What this section is doing. Null: nothing any more.
    pub fn works(&self, live: &crate::live::Live, section: &str, now: Value) {
        let Ok(mut w) = self.works.lock() else { return };
        if now.is_null() { w.remove(section); } else { w.insert(section.into(), now); }
        live.say("manage", &Value::Object(w.clone()));
    }
}

pub fn on(door: &Door) -> bool {
    door.data.is_some() && door.engines.is_some() && door.fetch.is_some() && page::frame_word(door) != "old" && door.settings.config("engine-room.json").get("manage").and_then(Value::as_str) == Some("new")
}
pub fn mine(door: &Door, path: &str) -> bool { (path == "/api/v1/manage" || path.starts_with("/api/v1/manage/")) && on(door) }
/// At this computer, in the account that runs Northstar.
pub fn here(who: &Caller) -> bool { who.here() }
/// Here, or on a device that is signed in to Tailscale with this computer's own account.
pub fn own(door: &Door, who: &Caller) -> bool { who.owns(&door.settings.rules()) }
/// Once, at the start of the program.
pub fn begin(door: &Arc<Door>) { if on(door) { parts::finish(door.settings.root.clone()); push::begin(door); } }
/// The words of a system or of a script are nothing for a person: then the sentence is `or`, and the words are the details.
pub fn plain(t: &str, or: &str) -> (String, String) {
    let low = t.to_lowercase();
    let raw = t.trim().is_empty() || t.chars().count() > 400 || t.trim().contains('\n') || ["exception", " at line", "hresult", " 0x", "(0x", "error:", "os error", "stack trace", "you cannot call", "null-valued", "cannot bind", "traceback", "database:"].iter().any(|w| low.contains(w));
    if raw { (or.into(), t.trim().into()) } else { (t.trim().into(), String::new()) }
}
/// Who asks, what for, and what they sent along.
pub struct Ask<'a> { pub who: &'a Caller, pub post: bool, /// Below /api/v1/manage/, in small letters.
    pub path: &'a str, pub body: Map<String, Value> }
impl Ask<'_> {
    pub fn text(&self, k: &str) -> &str { self.body.get(k).and_then(Value::as_str).unwrap_or_default() }
    pub fn yes(&self, k: &str) -> bool { self.body.get(k) == Some(&Value::Bool(true)) }
}

pub async fn serve(door: &Arc<Door>, who: &Caller, req: Request<Body>) -> Response<Body> {
    let post = match *req.method() { Method::GET => false, Method::POST => true, _ => return files::problem(405, "method") };
    let path = req.uri().path().to_ascii_lowercase();
    let path = path.strip_prefix("/api/v1/manage").unwrap_or_default().trim_start_matches('/');
    // What changes something. Which of it is for this computer alone, each section says itself.
    if post && !own(door, who) { return files::problem(403, "Only the owner of this PC can change this, on the PC or on a device with the same Tailscale account."); }
    // Many gigabytes in or out: these two don't fit in memory.
    if path == "move/upload" && post { return move_in::upload(door, who, req).await; }
    if path == "move/file" && !post { return moving::file(door, who, req.headers()).await; }
    let head = if post && matches!(path, "safe/code" | "safe/confirm") && here(who) { Some((req.headers().clone(), req.extensions().get::<crate::login::Browser>().cloned())) } else { None };
    let from = remote::address(req.headers());
    let body = if post {
        let Ok(b) = Limited::new(req.into_body(), 1 << 20).collect().await else { return files::problem(413, "That request is too big.") };
        let b = b.to_bytes();
        if b.is_empty() { Map::new() } else { match serde_json::from_slice(&b) { Ok(Value::Object(m)) => m, _ => return files::problem(400, "That request can't be read.") } }
    } else { Map::new() };
    let ask = Ask { who, post, path, body };
    if let Some((h, browser)) = head {
        let at = crate::login::At::new(who, &door.settings.rules(), &h, door.data.as_ref(), door.data.as_ref().map(|d| d.places.clone()));
        if let Err(n) = door.login.for_a_code(&at, browser.as_ref(), &Value::Object(ask.body.clone()), path == "safe/confirm").await { return crate::login::refused(n); }
    }
    let (section, _) = path.split_once('/').unwrap_or((path, ""));
    let r = match section {
        "" if !post => Ok(first(door, who)),
        "parts" => parts::answer(door, &ask).await,
        "storage" => storage::answer(door, &ask).await,
        "updates" => updates::answer(door, &ask).await,
        "move" => moving::answer(door, &ask).await,
        "health" => health::answer(door, &ask).await,
        "logs" => logs::answer(door, &ask).await,
        "power" => power::answer(door, &ask).await,
        "safe" => safe::answer(door, &ask).await,
        "remote" => remote::answer(door, &ask, from).await,
        "pings" => push::answer(door, &ask).await,
        "uninstall" => uninstall::answer(door, &ask).await,
        _ => Err(no(404, "not found")),
    };
    // Here for every section at once: somebody else who was let in learns of no folder of this computer. Whoever adds one need not think of it.
    let (code, mut v) = match r { Ok(v) => (200, v), Err((code, t)) => (code, t.into()) };
    if !own(door, who) { clean::bare(&mut v, &clean::tops(door)); }
    match &v { Value::String(t) if code != 200 => files::problem(code, t), v => say(200, v) }
}
/// What the page needs before anything else.
fn first(door: &Door, who: &Caller) -> Value {
    json!({ "version": crate::VERSION, "commit": crate::COMMIT, "name": if own(door, who) { crate::platform::name() } else { String::new() }, "here": here(who), "own": own(door, who), "news": door.manage.updates.news(&door.settings.root) })
}
