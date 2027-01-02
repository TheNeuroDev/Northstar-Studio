//! "Transfer to another PC": what its two halves share (move_out.rs makes the file, move_in.rs takes one in), and their addresses:
//!
//!   GET  move           { kinds, models, code, counting, to, left, job, last, found, show }     POST move/out   { models, code, password }
//!   POST move/look      { path } or { password }: what is in a file, and what of it is new       POST move/in    { skip }
//!   POST move/upload    the file itself, from a page on any of your devices                       POST move/stop, move/close, move/show
//!   GET  move/file      the last file that was made, also piece by piece
//!
//! One at a time. It goes on when the page is closed, can be stopped, and says how far it is as live "manage.move". What a crash left half
//! done is cleared away or offered again at the next start (Engine\manage\move.json).
use super::{Ask, No, Said, here, lockbox::Key, move_in, move_out, no, own};
use crate::{Door, access::Caller, data::{Data, Fault, Res, bring::Came, chats, disk_is_full, json as text, now, read_file}, files, log, models::config, platform};
use axum::{body::Body, http::{HeaderMap, HeaderValue, Method, Response, header}};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use serde_json::{Map, Value, json};
use std::{collections::HashSet, io::{self, Write}, path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU64, Ordering::SeqCst}}, time::{Duration, Instant}};

/// The kind of file that is written here. A file of a higher kind comes from a newer Northstar and isn't guessed at.
pub const FORMAT: u64 = 1;
/// Engines only come from a backup (kept.rs), never from a file.
pub const KINDS: [(&str, &str); 9] = [("chats", "Chats"), ("memory", "Memory notes"), ("settings", "Settings"), ("voices", "Voices"), ("gallery", "Gallery"), ("code", "Code projects"), ("models", "Models"), ("skills", "Code skills"), ("engines", "Engines")];
pub const STOPPED: &str = "stopped";
const FULL: &str = "The disk is full.";
/// So much stays free on every disk.
pub const SPARE: u64 = 500 << 20;

/// The settings that go along: choices of yours that mean the same on every computer. Their file, name, what they are called in the page, and
/// what they are before anybody chose. Everything else stays: folders, addresses, who may come in, what the card needs, keys, and every
/// switch that lets the Code agent or somebody else do more.
const PORTABLE: [(&str, &str, &str, &str); 38] = [
    ("memory", "enabled", "Use memory", "true"), ("memory", "auto", "Save memories automatically", "true"),
    ("northstar.json", "brand", "Name, color and spacing", r#"{"appName":"Northstar","shortName":"Northstar","slug":"northstar","accent":"","density":""}"#),
    ("northstar.json", "startView", "Start page", r#""studio""#), ("northstar.json", "voiceControl", "Voice Control", r#"{"phoneCheck":true,"thinking":false}"#),
    ("northstar.json", "bodyMaxMb", "Maximum request size", "64"), ("northstar.json", "importMaxMb", "Maximum Code import size", "2048"), ("northstar.json", "downloadStallSec", "Download stall timeout", "120"), ("northstar.json", "tuneMixtures", "Launch settings tuned for the GPU", "false"),
    ("talk.json", "fallback", "Talk: fallback voice", "true"), ("talk.json", "fallbackVoice", "Talk: fallback voice name", r#""af_heart""#), ("talk.json", "idleMinutes", "Talk: idle timeout", "30"),
    ("code-settings.json", "websearch", "Code: web search", "true"), ("code-settings.json", "webfetch", "Code: reading web pages", "true"),
    ("code-settings.json", "explain", "Code: explain each step", "true"), ("code-settings.json", "habits", "Code: work habits", "true"), ("code-settings.json", "bigjobs", "Code: split large tasks", "true"), ("code-settings.json", "loopguard", "Code: loop guard", "true"),
    ("code-settings.json", "loop_reads", "Code: loop guard, repeated reads", "3"), ("code-settings.json", "loop_compactions", "Code: loop guard, summaries", "3"), ("code-settings.json", "mcp_share", "Code: context for add-ons", "5"),
    ("code-settings.json", "freshsummary", "Code: fresh summaries", "true"), ("code-settings.json", "aboutpc", "Code: share PC details with the model", "true"), ("code-settings.json", "pastchats", "Code: search earlier chats", "true"), ("code-settings.json", "studio", "Code: create in Studio", "true"),
    ("electricity.json", "enabled", "Power and cost", "true"), ("electricity.json", "count", "Power and cost: measured usage", r#""work""#), ("electricity.json", "price_c", "Electricity price", "25"),
    ("notify.json", "quiet", "Phone notifications: quiet hours", r#"{"on":false,"from":"22:00","to":"07:00"}"#), ("notify.json", "types", "Phone notifications: types", r#"{"studio":true,"codeDone":true,"codeAsk":true,"agent":true}"#),
    ("search.json", "preview", "Private web search: preview", "true"), ("search.json", "fetch", "Private web search: page reading", "true"), ("search.json", "chatPages", "Private web search: pages in Chat", "2"), ("search.json", "engines", "Private web search: search engines", r#"["duckduckgo","brave","bing"]"#),
    ("search.json", "idleStopMin", "Private web search: idle timeout", "15"), ("search.json", "timeoutSec", "Private web search: request timeout", "20"), ("search.json", "perMinute", "Private web search: searches per minute", "10"),
    ("electricity.json", "edited", "Electricity price entered manually", "false"),
];
/// The lowest and the highest number of each setting, and whether it is a whole one: what today's gateway and the programs take (llm-config.ps1,
/// fetch, energy.ps1). With less of some of them a part of Northstar stops working, and nobody would look for the cause in an import.
const SPAN: [(&str, f64, f64, bool); 12] = [
    ("bodyMaxMb", 16.0, 1024.0, false), ("importMaxMb", 16.0, 100_000.0, false), ("downloadStallSec", 10.0, 3600.0, false), ("idleMinutes", 0.0, 1440.0, false), ("loop_reads", 1.0, 99.0, true), ("loop_compactions", 1.0, 99.0, true), ("mcp_share", 0.0, 100.0, true),
    ("price_c", 0.0, 200.0, false), ("chatPages", 0.0, 5.0, true), ("idleStopMin", 1.0, 240.0, true), ("timeoutSec", 5.0, 60.0, true), ("perMinute", 1.0, 60.0, true),
];
pub struct Choice { pub file: &'static str, pub name: &'static str, pub label: &'static str, start: Value }
pub fn portable() -> impl Iterator<Item = Choice> { PORTABLE.iter().map(|(file, name, label, start)| Choice { file, name, label, start: serde_json::from_str(start).unwrap_or_default() }) }
/// 25, 25.0 and 2.5e1 are the same.
pub fn alike(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Object(a), Value::Object(b)) => a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| alike(v, w))),
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(v, w)| alike(v, w)),
        _ => a == b,
    }
}
impl Choice {
    /// Nobody has chosen yet: it isn't there, or it is what it was at the beginning.
    pub fn untouched(&self, v: Option<&Value>) -> bool {
        match (v, &self.start) {
            (None | Some(Value::Null), _) => true,
            // A name that is empty is the usual one, and one that is missing too.
            (Some(Value::Object(o)), Value::Object(s)) => o.iter().all(|(k, v)| v == "" || s.get(k).is_some_and(|w| alike(v, w))),
            (Some(v), s) => alike(v, s) || (self.name == "startView" && v == ""),
        }
    }
    /// The same kind of value as it should be, short, and no place on a disk or in a network. A file can say anything.
    pub fn fits(&self, v: &Value) -> bool {
        fn short(s: &str) -> bool { s.chars().count() <= 100 && !s.contains(['\\', '/']) && !s.contains("..") && !s.chars().any(char::is_control) }
        match (v, &self.start) {
            (Value::Bool(_), Value::Bool(_)) => true,
            (Value::Number(n), Value::Number(_)) => n.as_f64().is_some_and(|n| SPAN.iter().any(|(k, low, high, whole)| *k == self.name && (*low..=*high).contains(&n) && (!whole || n.fract() == 0.0))),
            (Value::String(s), Value::String(_)) => short(s),
            (Value::Array(l), Value::Array(_)) => l.len() <= 50 && l.iter().all(|s| s.as_str().is_some_and(short)),
            (Value::Object(o), Value::Object(s)) => o.iter().all(|(k, v)| s.get(k).is_some_and(|w| match (v, w) { (Value::String(s), Value::String(_)) => short(s), (Value::Bool(_), Value::Bool(_)) => true, _ => false })),
            _ => false,
        }
    }
    /// One that comes from elsewhere: it counts only where nobody has chosen something else.
    pub fn bring(&self, root: &Path, d: &Data, v: &Value, really: bool, p: &mut move_in::Part) -> Res<()> {
        let now = match self.now(root, d) { Ok(v) => v, Err(e) => { p.not(format!("{}: {e}", self.label)); return Ok(()); } };
        if now.as_ref().is_some_and(|n| alike(n, v)) { p.one(Came::Here, 0); return Ok(()); }
        if !self.untouched(now.as_ref()) { p.not(format!("{}: set differently on this PC, kept.", self.label)); return Ok(()); }
        if really {
            if self.file == "memory" { let _ = d.change_memory(self.name, &json!({ "on": v }), false)?; }
            else if let Err(e) = config::change(root, self.file, |o| { o.insert(self.name.into(), v.clone()); Ok(()) }) { p.not(format!("{}: {e}", self.label)); return Ok(()); }
        }
        p.one(Came::New, 0);
        Ok(())
    }
    pub fn now(&self, root: &Path, d: &Data) -> Res<Option<Value>> {
        if self.file == "memory" { return Ok(d.memory()?.get(self.name).cloned()); }
        crate::engines::spec::settings(root, self.file).map(|m| m.and_then(|m| m.get(self.name).cloned())).map_err(Fault)
    }
}

/// Stands in a chat's text where a picture was: this, the picture's name in the file, | and what came before its content.
const PICTURE: &str = "northstar-picture:";
/// Takes the pictures out of a chat: in the file each is a picture that anybody can open, once, however many chats show it.
pub fn lift(v: &mut Value, put: &mut dyn FnMut(&str, &[u8]) -> Res<()>) -> Res<()> {
    chats::texts(v, &mut |s| {
        if s.starts_with(PICTURE) { return Ok(Some(format!("{PICTURE}:{s}"))); }
        let Some((kind, b)) = s.strip_prefix("data:").filter(|_| s.len() >= 1024).and_then(|s| s.split_once(";base64,")).filter(|(k, _)| k.len() < 200 && !k.contains('|')) else { return Ok(None) };
        let Some(raw) = B64.decode(b).ok().filter(|r| B64.encode(r) == b) else { return Ok(None) };
        let end = match kind.split(';').next().unwrap_or_default() { "image/png" => "png", "image/jpeg" => "jpg", "image/webp" => "webp", "image/gif" => "gif", _ => "bin" };
        let name = format!("chats/pictures/{}.{end}", crate::sha256_hex(&raw));
        put(&name, &raw)?;
        Ok(Some(format!("{PICTURE}{name}|data:{kind};base64,")))
    })
}
pub fn put_back(v: &mut Value, get: &mut dyn FnMut(&str) -> Res<Vec<u8>>) -> Res<()> {
    chats::texts(v, &mut |s| {
        let Some(rest) = s.strip_prefix(PICTURE) else { return Ok(None) };
        if let Some(was) = rest.strip_prefix(':') { return Ok(Some(was.into())); }
        let (name, before) = rest.split_once('|').filter(|(n, _)| n.starts_with("chats/pictures/")).ok_or_else(|| Fault("a picture without a name".into()))?;
        let mut o = before.to_string();
        B64.encode_string(get(name)?, &mut o);
        Ok(Some(o))
    })
}

/* ---------------- one at a time ---------------- */
#[derive(Default)]
pub struct Moving {
    job: Mutex<Option<Arc<Work>>>,
    /// How it stands, or how the last one ended until the page has closed it. Null: nothing.
    now: Mutex<Value>,
    pub looked: Mutex<Option<Looked>>,
    sizes: Mutex<Sizes>,
}
#[derive(Default)]
struct Sizes { at: Option<Instant>, v: Value, counting: bool }
/// The file that somebody wants to take in.
#[derive(Clone)]
pub struct Looked { pub file: PathBuf, pub name: String, /// It was brought here for this, so it goes when it is done.
    pub ours: bool, pub key: Option<Key>, /// How long it was and when it was written: what comes in is what was shown.
    was: Option<(u64, std::time::SystemTime)> }
impl Looked {
    pub fn new(file: PathBuf, name: String, ours: bool) -> Looked { let was = stamp(&file); Looked { file, name, ours, key: None, was } }
    pub fn changed(&self) -> bool { self.was.is_none() || stamp(&self.file) != self.was }
}
fn stamp(p: &Path) -> Option<(u64, std::time::SystemTime)> { let m = std::fs::metadata(p).ok()?; Some((m.len(), m.modified().ok()?)) }

pub struct Work { pub door: Arc<Door>, what: &'static str, stop: AtomicBool, done: AtomicU64, total: AtomicU64, said: Mutex<(String, Instant)>, _awake: Option<platform::Awake> }
impl Work {
    pub fn begin(door: &Arc<Door>, what: &'static str, says: &str) -> Result<Arc<Work>, No> {
        let m = &door.manage.moving;
        let mut j = m.job.lock().map_err(|_| no(500, "The operation failed. Restart Northstar."))?;
        if let Some(j) = &*j { return Err(no(409, if j.what == "out" { "An export is in progress." } else { "An import is in progress." })); }
        let w = Arc::new(Work { door: door.clone(), what, stop: AtomicBool::new(false), done: AtomicU64::new(0), total: AtomicU64::new(0), said: Mutex::new((says.into(), Instant::now())), _awake: platform::Awake::new("Northstar is transferring data") });
        *j = Some(w.clone());
        drop(j);
        w.tell();
        Ok(w)
    }
    fn tell(&self) {
        let t = self.said.lock().map(|mut s| { s.1 = Instant::now(); s.0.clone() }).unwrap_or_default();
        self.set(json!({ "do": self.what, "state": "running", "text": t, "done": self.done.load(SeqCst), "total": self.total.load(SeqCst) }));
    }
    fn set(&self, v: Value) { tell(&self.door, v); }
    pub fn says(&self, t: &str) { if let Ok(mut s) = self.said.lock() { s.0 = t.into(); } self.tell(); }
    pub fn total(&self, n: u64) { self.done.store(0, SeqCst); self.total.store(n, SeqCst); }
    pub fn stopped(&self) -> bool { self.stop.load(SeqCst) }
    /// So much more is done. An error when somebody has pressed Stop.
    pub fn step(&self, n: u64) -> io::Result<()> {
        if self.stopped() { return Err(io::Error::other(STOPPED)); }
        self.done.fetch_add(n, SeqCst);
        if self.said.lock().is_ok_and(|s| s.1.elapsed() > Duration::from_millis(400)) { self.tell(); }
        Ok(())
    }
    /// It is over. The last word stays until the page closes it, so a page that opens later sees it too.
    pub fn end(&self, v: Value) {
        let m = &self.door.manage.moving;
        if let Ok(mut s) = m.sizes.lock() { s.at = None; } // counted again when somebody looks
        if let Ok(mut j) = m.job.lock() { *j = None; }
        self.set(v);
    }
    /// How something that went wrong is said: the sentence, and the raw words.
    pub fn failed(&self, e: &Fault, what: &str, kept: &str) -> Value {
        if e.0 == STOPPED { return json!({ "do": self.what, "state": "stopped", "text": format!("Stopped. {kept}") }); }
        log::line(&format!("move {}: {e}", self.what));
        json!({ "do": self.what, "state": "failed", "error": if disk_is_full(e) { format!("{FULL} {kept} Free up space, then try again.") } else { format!("{what} {kept}") }, "details": e.0 })
    }
}
/// Keeps how it stands, and tells every open page. Those can belong to somebody else who may use Northstar, so the news has no path and no
/// name of a file or a chat: only that something runs or has ended. The owner's page then asks.
fn tell(door: &Door, v: Value) {
    let of = |l: &[&str]| Value::Object(l.iter().filter_map(|k| Some((k.to_string(), v.get(*k)?.clone()))).collect());
    let news = if v.is_null() { Value::Null } else if v.get("state") == Some(&json!("running")) { of(&["do", "state", "text", "done", "total"]) } else { of(&["do", "state"]) };
    if let Ok(mut n) = door.manage.moving.now.lock() { *n = v; }
    door.manage.works(&door.live, "move", news);
}
/// A name that is half the way to a whole one.
pub fn half(p: &Path) -> PathBuf { let mut n = p.file_name().unwrap_or_default().to_os_string(); n.push(".half"); p.with_file_name(n) }
/// A file being written. The tests say after how many bytes the disk is full.
pub struct Disk(pub std::fs::File);
impl Write for Disk {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> { wrote(b.len())?; self.0.write(b) }
    fn flush(&mut self) -> io::Result<()> { self.0.flush() }
}
pub fn told(name: &str) -> Option<u64> { if cfg!(debug_assertions) { std::env::var(name).ok()?.parse().ok() } else { None } }
pub fn wrote(n: usize) -> io::Result<()> {
    static LEFT: std::sync::OnceLock<Option<Mutex<u64>>> = std::sync::OnceLock::new();
    let Some(Ok(mut left)) = LEFT.get_or_init(|| told("NORTHSTAR_TEST_FULL").map(Mutex::new)).as_ref().map(|l| l.lock()) else { return Ok(()) };
    *left = left.checked_sub(n as u64).ok_or_else(|| io::Error::from_raw_os_error(if cfg!(windows) { 112 } else { 28 }))?;
    Ok(())
}
/// The disk that a folder is on, and what may still be written there.
pub fn room(p: &Path) -> (String, u64) { let (d, free) = platform::space(p).unwrap_or_default(); (d, told("NORTHSTAR_TEST_FREE").unwrap_or(free).saturating_sub(SPARE)) }
pub fn size(b: u64) -> String { if b >= 995_000_000 { format!("{:.1} GB", b as f64 / 1e9) } else { format!("{} MB", b.div_ceil(1_000_000).max(1)) } }
/// Rename, waiting a moment for a virus scanner.
pub fn rename(a: &Path, b: &Path) -> io::Result<()> { for wait in [20, 80, 200, 500, 1000] { if std::fs::rename(a, b).is_ok() { return Ok(()); } std::thread::sleep(Duration::from_millis(wait)); } std::fs::rename(a, b) }

/* ---------------- what a restart has to know ---------------- */
fn paper(root: &Path) -> PathBuf { root.join("manage").join("move.json") }
pub fn noted(root: &Path) -> Map<String, Value> { read_file(&paper(root)).ok().flatten().and_then(|b| text::read(&b)).and_then(|v| match v.0 { Value::Object(o) => Some(o), _ => None }).unwrap_or_default() }
/// `going`: what is being done now, or null. `last`: the last file that was made.
pub fn note(root: &Path, k: &str, v: Value) -> Res<()> {
    let mut o = noted(root);
    if v.is_null() { o.remove(k); } else { o.insert(k.into(), v); }
    chats::write_whole(&paper(root), text::write(&Value::Object(o)).as_bytes())
}
/// Where files that were sent here wait.
pub fn incoming(root: &Path) -> PathBuf { root.join("manage").join("incoming") }
/// Files on their way into a folder wait in here until they are whole: a rename inside one disk is all or nothing.
pub fn nest(base: &Path) -> PathBuf { base.join(".importing") }
/// A project on its way in. The gateway clears away every folder that begins with .importing- when it starts.
pub const PROJECT: &str = ".importing-from-pc-";
pub fn clear(door: &Door) {
    if let Some(d) = &door.data { for p in [&d.places.pictures, &d.places.voices] { let _ = std::fs::remove_dir_all(nest(p)); } }
    let _ = std::fs::remove_dir_all(nest(&door.settings.root.join("config").join("skills")));
    for p in door.settings.code().and_then(|c| std::fs::read_dir(c).ok()).into_iter().flatten().flatten() { if p.file_name().to_string_lossy().starts_with(PROJECT) { let _ = std::fs::remove_dir_all(p.path()); } }
}
/// Once at a start: what was cut off. Half an export goes, a file that was being taken in is offered again.
pub fn tidy(door: &Arc<Door>) {
    let root = &door.settings.root;
    clear(door);
    let _ = chats::no_halves(&root.join("manage"));
    if let Some(d) = &door.data { let _ = chats::no_halves(&d.places.data.join("backups")); } // the copy before an import, cut off
    let going = noted(root).remove("going").unwrap_or_default();
    let file = PathBuf::from(text::text(going.get("file")));
    let (mut keep, mut now) = (None, Value::Null);
    match text::text(going.get("do")) {
        "out" => { let _ = std::fs::remove_file(half(&file)); now = json!({ "do": "out", "state": "failed", "error": "Northstar was closed during the export. No data was changed. Start the export again." }); }
        "in" if file.is_file() => {
            let name = text::text(going.get("name")).to_string();
            now = json!({ "do": "in", "state": "cut", "name": name, "text": format!("Northstar was closed while importing {name}. Items imported so far are complete. The import can continue.") });
            if let Ok(mut l) = door.manage.moving.looked.lock() { *l = Some(Looked::new(file.clone(), name, going.get("ours") == Some(&Value::Bool(true)))); }
            keep = Some(file);
        }
        _ => {}
    }
    for p in std::fs::read_dir(incoming(root)).into_iter().flatten().flatten().map(|e| e.path()) { if keep.as_ref() != Some(&p) { let _ = std::fs::remove_file(p); } }
    if keep.is_none() && !going.is_null() { let _ = note(root, "going", Value::Null); }
    if !now.is_null() { tell(door, now); }
}
/// The file that was looked at isn't wanted any more.
pub fn forget(door: &Door) {
    let Some(l) = door.manage.moving.looked.lock().ok().and_then(|mut l| l.take()) else { return };
    if l.ours { let _ = std::fs::remove_file(&l.file); }
    let _ = note(&door.settings.root, "going", Value::Null);
}

/* ---------------- the addresses ---------------- */
fn data(door: &Door) -> Result<Arc<Data>, No> { door.data.clone().ok_or_else(|| no(503, "The data store is unavailable.")) }
pub async fn answer(door: &Arc<Door>, ask: &Ask<'_>) -> Said {
    if !own(door, ask.who) { return Err(no(403, "Only the owner of this PC can see that.")); }
    let what = ask.path.strip_prefix("move").unwrap_or_default().trim_start_matches('/');
    let ok = || Ok(json!({ "ok": true }));
    let m = &door.manage.moving;
    match (ask.post, what) {
        (false, "") => first(door, ask).await,
        (true, "out") => { let w = move_out::Wanted::read(&ask.body)?; data(door)?; move_out::start(door, w)?; ok() }
        (true, "look") => move_in::look(door, ask, here(ask.who)).await,
        (true, "in") => { move_in::start(door, ask)?; ok() }
        (true, "stop") => { if let Ok(j) = m.job.lock() && let Some(j) = &*j { j.stop.store(true, SeqCst); } ok() }
        (true, "close") => {
            if m.job.lock().is_ok_and(|j| j.is_some()) { return Err(no(409, "Still in progress. Stop it first.")); }
            let d = door.clone();
            let _ = tokio::task::spawn_blocking(move || forget(&d)).await;
            tell(door, Value::Null);
            ok()
        }
        (true, "show") => {
            if !here(ask.who) { return Err(no(403, "A folder can be opened only on the PC that runs Northstar.")); }
            let p = last(&door.settings.root).ok_or_else(|| no(404, "The file no longer exists."))?;
            if platform::show(&p) { ok() } else { Err(no(409, "The folder could not be opened. Copy the path into the address bar of File Explorer.")) }
        }
        _ => Err(no(404, "not found")),
    }
}
fn last(root: &Path) -> Option<PathBuf> { noted(root).get("last").map(|l| PathBuf::from(text::text(l.get("path")))).filter(|p| p.is_file()) }
/// What the section shows. The sizes are counted beside; until they are there it says so.
async fn first(door: &Arc<Door>, ask: &Ask<'_>) -> Said {
    let data = data(door)?;
    let m = &door.manage.moving;
    let (v, counting) = {
        let mut s = m.sizes.lock().map_err(|_| no(500, "The size could not be calculated."))?;
        if !s.counting && s.at.is_none_or(|t| t.elapsed() > Duration::from_secs(60)) {
            s.counting = true;
            let d = door.clone();
            tokio::task::spawn_blocking(move || {
                let v = move_out::count(&d, &data).unwrap_or_else(|e| { log::line(&format!("move: {e}")); Value::Null });
                if let Ok(mut s) = d.manage.moving.sizes.lock() { *s = Sizes { at: Some(Instant::now()), v, counting: false }; }
            });
        }
        (s.v.clone(), s.counting)
    };
    let mut o = match v { Value::Object(o) => o, _ => Map::new() };
    o.insert("counting".into(), counting.into());
    o.insert("job".into(), m.now.lock().map(|n| n.clone()).unwrap_or_default());
    let (d, at_home) = (door.clone(), here(ask.who));
    let more = tokio::task::spawn_blocking(move || {
        let root = &d.settings.root;
        let last = noted(root).remove("last").filter(|_| last(root).is_some());
        let mut found = Vec::new();
        for dir in move_out::folders(&d) { for p in crate::data::list(&dir).unwrap_or_default() {
            if at_home && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("northstar")) && let Ok(m) = std::fs::metadata(&p) && m.is_file() { found.push(json!({ "path": p.display().to_string(), "name": p.file_name().unwrap_or_default().to_string_lossy(), "bytes": m.len(), "at": m.modified().map_or(0, crate::data::ms) })); }
        } }
        found.sort_by_key(|f| std::cmp::Reverse(f.get("at").and_then(Value::as_i64)));
        found.truncate(5);
        json!({ "last": last, "found": found, "left": move_out::LEFT, "show": at_home && platform::has_desktop() })
    }).await.unwrap_or_default();
    if let Value::Object(m) = more { o.extend(m); }
    Ok(Value::Object(o))
}
/// The last file that was made, for another device. Range requests go on where a connection broke.
pub async fn file(door: &Door, who: &Caller, h: &HeaderMap) -> Response<Body> {
    if !own(door, who) { return files::problem(403, "Only the owner of this PC can download that."); }
    let Some(p) = last(&door.settings.root) else { return files::problem(404, "The file no longer exists.") };
    let mut r = files::send(&p, &Method::GET, h, "no-store").await;
    let name: String = p.file_name().unwrap_or_default().to_string_lossy().chars().filter(|c| c.is_ascii_alphanumeric() || " .-()".contains(*c)).collect();
    if let Ok(v) = HeaderValue::from_str(&format!("attachment; filename=\"{name}\"")) { r.headers_mut().insert(header::CONTENT_DISPOSITION, v); }
    r
}
/// Every file below a folder, by its name inside it. `skip`: a folder that stays out. Links are not followed. The second: folders with
/// nothing in them. The third: what could not be read.
pub struct Found { pub rel: String, pub path: PathBuf, pub bytes: u64, pub ms: i64 }
pub fn below(base: &Path, skip: &dyn Fn(&Path) -> bool) -> (Vec<Found>, Vec<String>, usize) {
    let (mut l, mut empty, mut lost, mut todo) = (Vec::new(), Vec::new(), 0, vec![(base.to_path_buf(), String::new())]);
    while let Some((dir, at)) = todo.pop() {
        let Ok(all) = std::fs::read_dir(&dir) else { lost += 1; continue };
        let mut any = false;
        for e in all.flatten() {
            any = true;
            let (Ok(m), p) = (std::fs::symlink_metadata(e.path()), e.path()) else { lost += 1; continue };
            if platform::is_link(&m) { continue; }
            let Some(rel) = e.file_name().to_str().map(|n| if at.is_empty() { n.to_string() } else { format!("{at}/{n}") }).filter(|r| super::zip::good(r)) else { lost += 1; continue };
            if m.is_dir() { if !skip(&p) { todo.push((p, rel)); } } else { l.push(Found { rel, path: p, bytes: m.len(), ms: m.modified().map_or(0, crate::data::ms) }); }
        }
        if !any && !at.is_empty() { empty.push(at); }
    }
    l.sort_by(|a, b| a.rel.cmp(&b.rel));
    // On a system that tells a.txt from A.txt: Windows can't have both.
    let mut names = HashSet::new();
    let n = l.len();
    l.retain(|f| names.insert(f.rel.to_lowercase()));
    (l, empty, lost + n - names.len())
}
/// "Northstar 2026-12-31": the day as the clock on the wall has it.
pub fn today() -> String { let t = platform::local(now()); format!("{:04}-{:02}-{:02}", t.year, t.month, t.day) }

#[cfg(test)]
#[path = "moving_test.rs"]
mod tests;
