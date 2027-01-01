//! Features: which are here, what each takes, how it runs on this computer; and adding and removing them (GET and POST
//! /api/v1/manage/parts). What installs them is a PowerShell script that the old gateway starts (gw\install.ps1, tools\install-parts.ps1),
//! so the gateway is asked, and tells how far it is. Only Chat's program (and what an AMD card has) is taken away here: the gateway knows no
//! way for it.
//! Removing works at this computer only: whoever is away from it could not see what it breaks here (review problem 203).
use super::{Ask, Said, here, no, plain, storage};
use crate::{Caller, Door, data::{self, chats::write_whole, json}, engines::{Need, Stage, card::{Card, Vendor}, keeper::{FreeSay, Msg}}, log, models::fit::{self, GB, Room, Runs, Stages}, platform};
use serde_json::{Map, Value, json};
use std::{collections::BTreeMap, path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::SeqCst}}, time::{Duration, Instant}};

pub struct Feature {
    pub key: &'static str, pub name: &'static str, about: &'static str,
    /// Whose program does the work, and where it comes from.
    pub by: (&'static str, &'static str),
    /// What it downloads and what it then keeps on the disk, in bytes, without the models you pick. Measured on clean computers; the same
    /// numbers stand in tools\install-state.ps1 ($InstallSizes), and the gateway's own word comes first.
    get: u64, keep: u64,
    /// Its folders below Engine, the program that shows that it is here first.
    pub dirs: &'static [&'static str], shows: &'static str,
}
const MB: u64 = 1_000_000;
/// In the order of the page.
pub const ALL: [Feature; 7] = [
    Feature { key: "llm", name: "Chat", about: if MAKES_PARTS { "Answers you with a model that runs on your computer. Code and 3D models need it too." } else { "Answers you with a model that runs on your computer. Code needs it too." }, by: ("llama.cpp", "https://github.com/ggml-org/llama.cpp"), get: 795 * MB, keep: 1_500 * MB, dirs: &["llama.cpp", "llama.cpp-vulkan"], shows: "llama-server" },
    Feature { key: "code", name: "Code", about: "Lets your model write and run code in your projects.", by: ("OpenCode", "https://github.com/anomalyco/opencode"), get: 172 * MB, keep: 300 * MB, dirs: &["tools/opencode"], shows: "opencode" },
    Feature { key: "image", name: "Image and video", about: "Makes, changes and enlarges pictures, and makes short videos.", by: ("stable-diffusion.cpp", "https://github.com/leejet/stable-diffusion.cpp"), get: 983 * MB, keep: 1_300 * MB, dirs: &["sd", "sd-vulkan"], shows: "sd-server" },
    Feature { key: "voice", name: "Voice", about: "Reads text aloud in a voice you give it, and talks with you in Chat.", by: ("Chatterbox", "https://github.com/resemble-ai/chatterbox"), get: 3_708 * MB, keep: 6_700 * MB, dirs: &["audio/voice", "audio/speech", "audio/stt", "audio/tts"], shows: "" },
    Feature { key: "music", name: "Music", about: "Makes songs from a description.", by: ("ACE-Step 1.5", "https://github.com/ace-step/ACE-Step-1.5"), get: 4_190 * MB, keep: 7_000 * MB, dirs: &["audio/ace-step"], shows: "" },
    Feature { key: "clip", name: "Clip", about: "Cuts short clips with captions out of a long video.", by: ("AutoClip", "https://github.com/artbyjazi/autoclip"), get: 3_395 * MB, keep: 4_800 * MB, dirs: &["clip"], shows: "" },
    Feature { key: "cad", name: "3D models", about: "Designs parts that you can print.", by: ("CadQuery", "https://github.com/CadQuery/cadquery"), get: 350 * MB, keep: 1_200 * MB, dirs: &["cad"], shows: "" },
];
/// Is making 3D parts offered? Not in the public 1.0 (decided by the owner on 2026-12-31): a part is made by running a small program that the
/// model writes, and nobody has walled that in well enough for a computer we don't know. Who has it already keeps it, can use it and can remove
/// it; the 3D viewer, storage and uninstall don't ask here. Set it to true and the feature is back: list, add and words.
const MAKES_PARTS: bool = false;
const NO_PARTS: &str = "Making 3D parts is not in this version of Northstar. You can still open and look at 3D files.";
fn offered(key: &str) -> bool { MAKES_PARTS || key != "cad" }
fn feature(key: &str) -> Option<&'static Feature> { ALL.iter().find(|f| f.key == key) }
const CODE_STAYS: &str = "Code made a Windows account for its agent, so it goes only when you uninstall Northstar.";
const FROM_AFAR: &str = "A feature can only be removed at the computer that runs Northstar.";

/// What goes on with the features.
#[derive(Default)]
pub struct Parts {
    /// As the gateway told it last: what waits, is being installed or failed.
    told: Mutex<Vec<Value>>,
    /// What is being removed. With words: that went wrong after the page had its answer.
    going: Mutex<BTreeMap<&'static str, String>>,
}
impl Parts {
    fn now(&self) -> Vec<Value> {
        let going = self.going.lock().map(|g| g.clone()).unwrap_or_default();
        let mut l = self.told.lock().map(|t| t.clone()).unwrap_or_default();
        l.retain(|v| !going.contains_key(json::text(v.get("key"))));
        l.extend(going.into_iter().map(|(k, why)| json!({ "key": k, "state": if why.is_empty() { "running" } else { "failed" }, "text": if why.is_empty() { "removing it" } else { "" }, "done": 0, "total": 0, "error": why, "again": false, "line": false })));
        l
    }
    fn going(&self, key: &'static str, is: Option<String>) { if let Ok(mut g) = self.going.lock() { match is { Some(w) => { g.insert(key, w); } None => { g.remove(key); } } } }
    fn goes(&self, key: &str) -> bool { self.going.lock().is_ok_and(|g| g.get(key).is_some_and(String::is_empty)) }
}
fn say(door: &Door) { let l = door.manage.parts.now(); door.manage.works(&door.live, "parts", if l.is_empty() { Value::Null } else { l.into() }); }

/// The names of programs mean nothing to most people: what happens is enough.
fn step(t: &str) -> String {
    let low = t.to_lowercase();
    if !["llama", "stable-diffusion", "ace-step", "chatterbox", "cadquery", "autoclip", "opencode", "parakeet", "kokoro", "cuda"].iter().any(|n| low.contains(n)) { return t.into(); }
    if low.starts_with("looking") { "looking for the newest version" } else if low.starts_with("unpacking") { "unpacking it" } else { "downloading it" }.into()
}
/// What the gateway's status says of the installer (gw\install.ps1, Install-Brief), in the words of the page.
fn pending(status: &Value) -> Vec<Value> {
    status.pointer("/install/parts").and_then(Value::as_array).into_iter().flatten().filter_map(|p| {
        let (key, state) = (feature(json::text(p.get("key")))?.key, json::text(p.get("state")));
        if !matches!(state, "waiting" | "running" | "failed") { return None; }
        let failed = state == "failed";
        let line = json::text(p.get("again")) == "line";
        let (error, details) = if failed { plain(json::text(p.get("error")), "It could not be set up.") } else { Default::default() };
        let n = |k: &str| json::number(p.get(k)).unwrap_or(0.0).max(0.0) as u64;
        Some(json!({ "key": key, "state": state, "text": step(json::text(p.get("text"))), "done": n("done"), "total": n("total"), "error": error, "details": details, "again": failed && !line, "line": line }))
    }).collect()
}
/// Is something being installed? Then the page wants to see it move.
pub fn installs(status: &Value) -> bool { status.pointer("/install/parts").and_then(Value::as_array).is_some_and(|l| l.iter().any(|p| matches!(json::text(p.get("state")), "waiting" | "running"))) }
/// The gateway's status came by (told.rs asks for it while somebody looks).
pub fn heard(door: &Arc<Door>, status: &Value) {
    if !super::on(door) { return; }
    let now = pending(status);
    let Ok(was) = door.manage.parts.told.lock().map(|mut t| std::mem::replace(&mut *t, now.clone())) else { return };
    if was == now { return; }
    say(door);
    // One that was being installed is in, or failed half way: another amount of room is taken.
    if was.iter().any(|w| w.get("state").is_some_and(|s| s == "running") && !now.iter().any(|n| n.get("key") == w.get("key") && n.get("state") == w.get("state"))) { storage::changed(door); }
}

pub async fn answer(door: &Arc<Door>, ask: &Ask<'_>) -> Said {
    if ask.path != "parts" { return Err(no(404, "not found")); }
    if !ask.post { return Ok(list(door, here(ask.who)).await); }
    let Some(f) = feature(ask.text("key")) else { return Err(no(400, "Northstar has no such feature.")) };
    match ask.text("do") { "add" => add(door, f, true).await, "skip" => add(door, f, false).await, "remove" => remove(door, f, ask.who).await, _ => Err(no(400, "use: add, skip or remove")) }
}

/* ---- what there is ---- */
async fn quick(door: &Door, path: &str) -> Option<Value> { tokio::time::timeout(Duration::from_secs(8), door.ask(path)).await.ok().flatten().and_then(|b| json::read(&b)).map(|v| v.0) }
async fn list(door: &Arc<Door>, at_home: bool) -> Value {
    let (setup, status) = tokio::join!(quick(door, "/gw/setup"), quick(door, "/gw/status"));
    if let Some(s) = &status { heard(door, s); }
    storage::first(door);
    let d = door.clone();
    tokio::task::spawn_blocking(move || {
        let root = &d.settings.root;
        let card = d.engines.as_ref().map(|e| e.card.clone());
        let ram = platform::ram().map_or(0, |r| r.1);
        let states = d.manage.parts.now();
        let checks = setup.as_ref().and_then(|s| s.get("checks")).and_then(Value::as_array).cloned().unwrap_or_default();
        let parts: Vec<Value> = ALL.iter().map(|f| {
            let state = states.iter().find(|s| s.get("key").is_some_and(|k| k == f.key));
            let check = checks.iter().find(|c| c.get("key").is_some_and(|k| k == f.key));
            show(root, card.as_ref(), ram, f, check, state, at_home, d.manage.sizes.part(f.key))
        }).filter(there).collect();
        let busy = states.iter().find(|s| s.get("state").is_some_and(|s| s == "running")).map_or("", |s| json::text(s.get("key")));
        json!({ "parts": parts, "free": platform::space(root).map_or(0, |s| s.1), "busy": busy })
    }).await.unwrap_or_default()
}
/// Its program is on the disk. The gateway's own look counts first (it knows whether Code's wall holds), but not for the build for AMD
/// cards, which it doesn't know.
fn is_in(root: &Path, card: Option<&Card>, f: &Feature, check: Option<&Value>) -> bool {
    let build = card.map_or("", |c| c.vendor.folder());
    if let Some(c) = check && (build.is_empty() || !matches!(f.key, "llm" | "image")) { return json::yes(c.get("ok")); }
    let exe = |d: &str| root.join(d).join(format!("{}{}", f.shows, std::env::consts::EXE_SUFFIX)).is_file();
    match f.key { "llm" | "image" => f.dirs.first().is_some_and(|d| exe(&format!("{d}{build}"))), "code" => f.dirs.iter().any(|d| exe(d)), "voice" => root.join("audio/voice/.venv").is_dir(), "music" => root.join("audio/ace-step/.venv").is_dir(), k => root.join(k).join(".venv").is_dir() }
}
/// One that isn't offered is in the list only as long as it is here, or something is still said about it.
fn there(part: &Value) -> bool { offered(json::text(part.get("key"))) || json::yes(part.get("in")) || part.get("state").is_some_and(|s| !s.is_null()) }
#[allow(clippy::too_many_arguments)] // all of it is looked up once for the whole list
fn show(root: &Path, card: Option<&Card>, ram: u64, f: &Feature, check: Option<&Value>, state: Option<&Value>, at_home: bool, keeps: Option<u64>) -> Value {
    let is = is_in(root, card, f, check) && state.is_none();
    let (runs, mut why) = card.map_or(("", ""), |c| suits(c, ram, f.key));
    let off = json::text(check.and_then(|c| c.get("off")));
    if !off.is_empty() { why = off; }
    // A model of its own, not one of Chat's: is there one yet?
    let model = match check.and_then(|c| c.get("model_ok")) { Some(Value::Bool(true)) => "has", Some(Value::Bool(false)) => "needs", _ => "none" };
    // Chat may run a llama.cpp from somewhere else: that one isn't Northstar's to take away.
    let ours = f.dirs.iter().any(|d| root.join(d).is_dir());
    let stays = if !is { "" } else if f.key == "code" { CODE_STAYS } else if !ours { "Its program is not in Northstar's folder, so Northstar leaves it alone." } else if !at_home { FROM_AFAR } else { "" };
    let mut state = state.and_then(Value::as_object).cloned();
    if let Some(s) = &mut state { s.remove("key"); if !offered(f.key) { s.insert("again".into(), false.into()); } }
    let line = json::yes(check.and_then(|c| c.get("line")));
    json!({
        "key": f.key, "name": f.name, "about": f.about, "by": { "name": f.by.0, "url": f.by.1 }, "in": is,
        "get": (!is).then(|| check.and_then(|c| json::number(c.get("get"))).filter(|n| *n > 0.0).map_or(f.get, |n| n as u64)),
        "keep": if is { keeps } else { Some(f.keep) }, "runs": if off.is_empty() { runs } else { "" }, "why": why, "removable": is && stays.is_empty(), "stays": stays, "model": model, "state": state, "line": line && !is,
    })
}
/// How a feature runs here, by the smallest model that is usual for it (bytes; what the engine needs beside it). Those are guesses from
/// the makers' own files, so only the size of the card decides, and a model you pick has a label of its own.
fn suits(card: &Card, ram: u64, key: &str) -> (&'static str, &'static str) {
    let gb = |n: f64| (n * GB as f64) as u64;
    let feature = match key { "llm" | "code" | "cad" => "chat", k => k };
    let Some(room) = Room::of(card, ram, feature) else { return ("no", "It doesn't run on an AMD graphics card yet.") };
    if room.card == 0 && card.vendor == Vendor::Nvidia { return ("", ""); } // a card whose size nobody knows
    let runs = match key {
        "image" => fit::picture(room, Stages { text: gb(2.4), main: gb(4.0), vae: gb(0.3), all: gb(6.7) }, gb(1.5)),
        "voice" => fit::together(room, gb(1.4), gb(2.0)),
        "music" => { let whole = fit::together(room, gb(6.2), gb(2.0)); if whole.runs == Runs::Well { whole } else { fit::picture(room, Stages { text: gb(1.8), main: gb(4.7), vae: gb(0.3), all: gb(6.2) }, gb(0.8)) } }
        "clip" => fit::together(room, gb(1.6), gb(1.0)),
        _ => fit::together(room, gb(2.5), gb(1.0)),
    }.runs;
    (runs.word(), match (runs, room.card) {
        (Runs::Well, _) => "Your graphics card has room for it.",
        (Runs::Slowly, 0) if card.vendor == Vendor::Amd => "It can't use your graphics card yet, so the processor does the work.",
        (Runs::Slowly, 0) => "There is no graphics card for it, so the processor does the work.",
        (Runs::Slowly, _) => "Your graphics card is small for it, so it takes longer.",
        (Runs::No, _) => "This computer has too little memory for it.",
    })
}

/* ---- adding ---- */
async fn add(door: &Arc<Door>, f: &'static Feature, wanted: bool) -> Said {
    if wanted && !offered(f.key) { return Err(no(409, NO_PARTS)); }
    if door.manage.parts.goes(f.key) { return Err(no(409, format!("{} is just being removed. Wait until that is done.", f.name))); }
    let had = door.manage.parts.going.lock().is_ok_and(|mut g| g.remove(f.key).is_some()); // words about a removal that went wrong: read
    if had { say(door); if !wanted { return Ok(json!({ "ok": true })); } }
    let r = tokio::time::timeout(Duration::from_secs(30), door.order("/gw/install", &json!({ "key": f.key, "do": if wanted { "add" } else { "skip" } }))).await.ok().flatten();
    let v = told(r, "This version of Northstar can't add features from here yet. Paste the install line from Northstar's page on GitHub once more: it adds them.")?;
    heard(door, &v);
    Ok(json!({ "ok": true }))
}
/// The gateway's answer. An older one doesn't know the address: `older` says what to do then.
fn told(r: Option<(u16, Value)>, older: &str) -> Said {
    let Some((code, v)) = r else { return Err(no(503, "The part of Northstar that does this doesn't answer right now. Try again in a moment.")) };
    if code < 300 { return Ok(v); }
    if matches!(code, 404 | 405) { return Err(no(409, older)); }
    let (t, details) = plain(json::text(v.get("error")), "That didn't work. Nothing was changed.");
    if !details.is_empty() { log::line(&format!("features: {details}")); }
    Err(no(code, t))
}

/* ---- removing ---- */
/// Why this one can't be removed by this caller.
fn refused(f: &Feature, who: &Caller) -> Option<super::No> {
    if !here(who) { return Some(no(403, FROM_AFAR)); }
    (f.key == "code").then(|| no(409, CODE_STAYS))
}
async fn remove(door: &Arc<Door>, f: &'static Feature, who: &Caller) -> Said {
    if let Some(n) = refused(f, who) { return Err(n); }
    if door.manage.parts.goes(f.key) { return Err(no(409, format!("{} is being removed already.", f.name))); }
    if let Some(s) = quick(door, "/gw/status").await { heard(door, &s); }
    if door.manage.parts.now().iter().any(|p| p.get("key").is_some_and(|k| k == f.key) && p.get("state").is_some_and(|s| s != "failed")) { return Err(no(409, format!("{} is still being installed. Let that finish, then remove it.", f.name))); }
    door.manage.parts.going(f.key, Some(String::new()));
    say(door);
    if let Err(t) = let_go(door, f).await { door.manage.parts.going(f.key, None); say(door); return Err(no(409, t)); }
    // Gigabytes take a while. The page hears how it ends, and has its answer sooner when that is quick.
    let (d, late) = (door.clone(), Arc::new(AtomicBool::new(false)));
    let after = late.clone();
    let work = tokio::spawn(async move {
        let root = d.settings.root.clone();
        let own = f.key == "llm" || (f.key == "image" && root.join("sd-vulkan").is_dir());
        let r = if own { tokio::task::spawn_blocking(move || away(&root, f)).await.unwrap_or_else(|e| Err(e.to_string())).map_err(|t| no(409, t)) } else { told(d.order("/gw/setup/remove", &json!({ "key": f.key, "models": "stay" })).await, "This version of Northstar can't remove features from here.").map(|_| ()) };
        if r.is_ok() { log::line(&format!("feature removed: {}", f.name)); d.tell("/gw/inside/models", &json!({})).await; }
        d.manage.parts.going(f.key, r.as_ref().err().filter(|_| after.load(SeqCst)).map(|e| e.1.clone()));
        say(&d);
        storage::changed(&d);
        r
    });
    let abort = tokio::time::sleep(Duration::from_secs(12));
    tokio::select! {
        r = work => r.unwrap_or_else(|_| Err(no(500, "That didn't work. Try again."))).map(|()| json!({ "ok": true })),
        () = abort => { late.store(true, SeqCst); Ok(json!({ "ok": true, "going": true })) }
    }
}
/// Nobody works with it, and its engine is not loaded any more. The sentence when somebody does. Clip and 3D models are looked at by the gateway, which runs them.
async fn let_go(door: &Door, f: &Feature) -> Result<(), String> {
    let Some(e) = &door.engines else { return Ok(()) };
    let mine = |n: &Need| match f.key { "llm" => n.talks(), "image" => matches!(n, Need::Image(_)), "voice" => matches!(n, Need::Voice | Need::Talk), "music" => *n == Need::Music, _ => false };
    let s = e.now();
    if s.line.iter().any(|j| j.need().is_some_and(|n| mine(&n))) || s.working.as_ref().is_some_and(|w| mine(&w.1)) { return Err(format!("Something is being made with {}, or waits for its turn. Let it finish or take it off the list, then try again.", f.name)); }
    if f.key == "llm" && (e.talks.now() > 0 || !s.holds.is_empty()) { return Err("Chat's model is working right now. Wait until it is done, then try again.".into()); }
    let loaded = || { let s = e.now(); s.loaded.as_ref().is_some_and(&mine) || s.to.as_ref().is_some_and(|t| mine(&t.0)) || (s.stage == Stage::Stopping) };
    if !loaded() && !s.wish.as_ref().is_some_and(&mine) { return Ok(()); }
    if e.free(false, None).await == FreeSay::Busy { return Err(format!("{} is working right now. Wait until it is done, then try again.", f.name)); }
    let end = Instant::now() + Duration::from_secs(45);
    while loaded() && Instant::now() < end { tokio::time::sleep(Duration::from_millis(100)).await; }
    if !s.stopped { e.send(Msg::Look); } // giving the card back also stops the waiting list: what waits there has nothing to do with this
    if loaded() { return Err(format!("{} could not be taken off the graphics card. Free it at the top of the page, then try again.", f.name)); }
    Ok(())
}
const GOING: &str = ".removing-";
/// A feature's program goes. Its folders get another name first, all of them or none: so it is gone at once, and a file that is still in use
/// stops it before anything is deleted. The rest happens beside.
fn away(root: &Path, f: &Feature) -> Result<(), String> {
    let moved = aside(&f.dirs.iter().map(|d| root.join(d)).collect::<Vec<_>>(), f.name, &crate::engines::new_id().chars().skip(2).take(8).collect::<String>())?;
    left_out(root, f.key);
    std::thread::spawn(move || for d in moved { clear(&d); });
    Ok(())
}
fn aside(dirs: &[PathBuf], name: &str, id: &str) -> Result<Vec<PathBuf>, String> {
    let there: Vec<&PathBuf> = dirs.iter().filter(|d| std::fs::symlink_metadata(d).is_ok()).collect();
    for d in &there { if std::fs::symlink_metadata(d).is_ok_and(|m| platform::is_link(&m)) { return Err(format!("{} is a link to another place, so it can only be removed outside Northstar.", d.display())); } }
    let mut moved: Vec<(&PathBuf, PathBuf)> = Vec::new();
    for d in there {
        let mut to = d.clone().into_os_string();
        to.push(format!("{GOING}{id}"));
        let to = PathBuf::from(to);
        if let Err(e) = std::fs::rename(d, &to) {
            log::line(&format!("{}: {e}", d.display()));
            for (d, to) in moved { if let Err(e) = std::fs::rename(&to, d) { log::line(&format!("{} could not be put back: {e}", d.display())); } }
            return Err(format!("A file of {name} is in use, so nothing was removed. Close what uses it, then try again."));
        }
        moved.push((d, to));
    }
    Ok(moved.into_iter().map(|m| m.1).collect())
}
fn clear(d: &Path) { match std::fs::remove_dir_all(d) { Ok(()) => log::line(&format!("cleared away: {}", d.display())), Err(e) if e.kind() == std::io::ErrorKind::NotFound => {} Err(e) => log::line(&format!("{} goes at the next start: {e}", d.display())) } }
/// Engine\install\<key>.json, as Set-InstallPart writes it (tools\install-state.ps1): you left it out, so an update doesn't bring it back.
fn left_out(root: &Path, key: &str) {
    let p = root.join("install").join(format!("{key}.json"));
    let by = data::read_file(&p).ok().flatten().and_then(|b| json::read(&b)).map(|v| json::text(v.0.get("by")).to_string()).unwrap_or_default();
    let mut o = Map::new();
    for (k, v) in [("state", json!("off")), ("text", json!("")), ("done", json!(0)), ("total", json!(0)), ("error", json!("")), ("by", json!(by))] { o.insert(k.into(), v); }
    if let Err(e) = write_whole(&p, json::write(&Value::Object(o)).as_bytes()) { log::line(&format!("install\\{key}.json: {e}")); }
}
/// What a removal that was cut off left behind.
pub fn finish(root: PathBuf) {
    std::thread::spawn(move || {
        let l: Vec<PathBuf> = data::list(&root).unwrap_or_default().into_iter().filter(|p| p.is_dir() && p.file_name().unwrap_or_default().to_string_lossy().contains(GOING)).collect();
        // Cut off before it was written down.
        for f in ALL.iter().filter(|f| matches!(f.key, "llm" | "image")) { if l.iter().any(|p| f.dirs.iter().any(|d| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&format!("{d}{GOING}"))))) && !f.dirs.iter().any(|d| root.join(d).exists()) { left_out(&root, f.key); } }
        for d in l { if std::fs::symlink_metadata(&d).is_ok_and(|m| !platform::is_link(&m)) { clear(&d); } }
    });
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;
    use crate::data::tests::home;
    fn card(vendor: Vendor, gb: u64) -> Card { Card { vendor, name: String::new(), memory: gb << 30, uuid: String::new(), more: false } }
    #[test]
    fn nobody_removes_a_feature_from_afar() { // review problem 203
        let phone = Caller::Tailnet { login: "me@example.test".into() };
        for f in &ALL { for who in [&phone, &Caller::Agent, &Caller::Other] { assert_eq!(refused(f, who).unwrap().0, 403, "{}", f.key); } }
        assert_eq!(ALL.iter().filter(|f| refused(f, &Caller::Owner).is_some()).map(|f| f.key).collect::<Vec<_>>(), ["code"]);
    }
    #[test]
    fn how_it_runs_here() {
        let on = |c: &Card, k: &str| suits(c, 32 << 30, k).0;
        for (c, want) in [(card(Vendor::Nvidia, 12), ["well"; 7]), (card(Vendor::Nvidia, 6), ["well", "well", "slowly", "well", "slowly", "well", "well"]), (card(Vendor::Nvidia, 0), [""; 7]),
            (card(Vendor::Amd, 16), ["well", "well", "well", "slowly", "no", "slowly", "well"]), (card(Vendor::None, 0), ["slowly"; 7])] {
            let is: Vec<&str> = ALL.iter().map(|f| on(&c, f.key)).collect();
            assert_eq!(is, want, "{c:?}");
        }
        assert_eq!(suits(&card(Vendor::None, 0), 4 << 30, "music").0, "no");
    }
    #[test]
    fn the_installers_words_become_the_pages() {
        let s = json!({ "install": { "ready": 1, "parts": [{ "key": "voice", "label": "Voice", "state": "running", "text": "torch", "done": 5, "total": 10, "error": "", "again": "page" }, { "key": "llm", "state": "running", "text": "llama.cpp b12939", "done": 0, "total": 0 },
            { "key": "clip", "state": "failed", "error": "Exception calling \"Open\" with \"3\" argument(s): \"nope\"", "again": "page" }, { "key": "code", "state": "failed", "error": "Code makes a Windows account.", "again": "line" }, { "key": "cad", "state": "ok" }, { "key": "else", "state": "failed" }] } });
        let l = pending(&s);
        assert_eq!(l.iter().map(|p| json::text(p.get("key"))).collect::<Vec<_>>(), ["voice", "llm", "clip", "code"]);
        assert_eq!((&l[0]["text"], &l[0]["done"], &l[0]["again"], &l[1]["text"]), (&json!("torch"), &json!(5), &json!(false), &json!("downloading it")));
        assert_eq!((&l[2]["error"], &l[2]["again"], &l[2]["line"]), (&json!("It could not be set up."), &json!(true), &json!(false)), "raw words are details: review problem 180");
        assert!(l[2]["details"].as_str().unwrap().contains("nope"));
        assert_eq!((&l[3]["error"], &l[3]["again"], &l[3]["line"]), (&json!("Code makes a Windows account."), &json!(false), &json!(true)));
        assert!(installs(&s) && !installs(&json!({ "install": null })) && !installs(&json!({ "install": { "parts": [{ "state": "failed" }] } })) && pending(&json!({})).is_empty());
    }
    #[test]
    fn an_older_gateway_and_one_that_is_away() {
        assert_eq!(told(Some((404, json!({ "error": "not found" }))), "older").unwrap_err(), (409, "older".into()));
        assert_eq!(told(None, "older").unwrap_err().0, 503);
        assert_eq!(told(Some((409, json!({ "error": "This drive is full." }))), "").unwrap_err(), (409, "This drive is full.".into()));
        assert_eq!(told(Some((500, json!({ "error": "You cannot call a method on a null-valued expression" }))), "").unwrap_err().1, "That didn't work. Nothing was changed.");
        // Without a word from it Northstar looks itself.
        let h = home();
        let root = h.0.join("Engine");
        let x = std::env::consts::EXE_SUFFIX;
        h.write(&format!("Engine/llama.cpp-vulkan/llama-server{x}"), "x"); h.write("Engine/clip/.venv/x", "x");
        let is = |v| ALL.iter().filter(|f| is_in(&root, Some(&card(v, 8)), f, None)).map(|f| f.key).collect::<Vec<_>>();
        assert_eq!((is(Vendor::Nvidia), is(Vendor::Amd)), (vec!["clip"], vec!["llm", "clip"]));
        let row = |check: Option<Value>, home| show(&root, Some(&card(Vendor::Nvidia, 12)), 32 << 30, &ALL[5], check.as_ref(), None, home, Some(77));
        let r = row(None, true);
        assert_eq!((&r["in"], &r["get"], &r["keep"], &r["removable"], &r["stays"], &r["model"]), (&json!(true), &json!(null), &json!(77), &json!(true), &json!(""), &json!("none")));
        let r = row(None, false);
        assert_eq!((&r["removable"], &r["stays"]), (&json!(false), &json!(FROM_AFAR)));
        let r = row(Some(json!({ "ok": false, "get": 5, "model_ok": false })), true);
        assert_eq!((&r["in"], &r["get"], &r["keep"], &r["removable"], &r["model"]), (&json!(false), &json!(5), &json!(4_800_000_000u64), &json!(false), &json!("needs")));
    }
    #[test]
    fn all_of_its_folders_go_or_none() {
        let h = home();
        let root = h.0.join("Engine");
        let dirs = [root.join("a"), root.join("none"), root.join("b")];
        h.write("Engine/a/x.dll", "x"); h.write("Engine/b/y.dll", "y");
        let left = || { let mut l: Vec<String> = data::list(&root).unwrap().iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).filter(|n| n != "config").collect(); l.sort(); l };
        // The second one can't be moved (here: something lies in its way. On Windows also while a program has a file of it open).
        h.write("Engine/b.removing-22222222/z", "z");
        assert!(aside(&dirs, "Chat", "22222222").unwrap_err().contains("nothing was removed"));
        assert!(h.read("Engine/a/x.dll") == "x" && h.read("Engine/b/y.dll") == "y", "the first one is back");
        let moved = aside(&dirs, "Chat", "33333333").unwrap();
        assert!(moved.len() == 2 && moved.iter().all(|p| p.is_dir()) && left() == ["a.removing-33333333", "b.removing-22222222", "b.removing-33333333"], "{:?}", left());
        // Another start finishes it, and remembers that it was left out.
        h.write("Engine/llama.cpp.removing-0011aabb/x", "x"); h.write("Engine/install/llm.json", r#"{"state":"ok","by":"AB"}"#);
        finish(root.clone());
        for _ in 0..200 { if left() == ["install"] { break; } std::thread::sleep(Duration::from_millis(20)); }
        assert_eq!(left(), ["install"]);
        let v: Value = serde_json::from_str(&h.read("Engine/install/llm.json")).unwrap();
        assert_eq!((&v["state"], &v["by"]), (&json!("off"), &json!("AB")));
    }
    #[cfg(unix)]
    #[test]
    fn a_link_is_left_alone() {
        let h = home();
        let root = h.0.join("Engine");
        h.write("Else/llama-server", "x");
        std::os::unix::fs::symlink(h.0.join("Else"), root.join("llama.cpp")).unwrap();
        assert!(away(&root, &ALL[0]).unwrap_err().contains("is a link"));
        assert!(h.0.join("Else/llama-server").exists() && root.join("llama.cpp").exists() && !root.join("install").exists());
    }
}
