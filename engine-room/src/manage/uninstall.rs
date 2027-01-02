//! Uninstall Northstar: what goes and what stays, worked out from what is really on this computer, and the start of the uninstaller.
//! The work itself is desktop\tools\uninstall.ps1; the window that shows it, and is still there when this program is gone, is
//! uninstall-window.ps1. Only at the computer itself: that window opens there, and Windows asks there for permission.
use super::{Ask, Said, here, no};
use crate::{Door, log, models::{self, files::size}, platform};
use serde_json::{Value, json};
use std::{path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::SeqCst}}, time::{Duration, Instant}};

/// What Northstar itself puts at the top of its Engine folder ($Ours in uninstall.ps1; a test holds the two together). Anything else
/// there is somebody's own, and stays.
const OURS: &[&str] = &["llama.cpp", "llama.cpp-vulkan", "sd", "sd-vulkan", "audio", "clip", "cad", "search", "tools", "models", "image-models", "gw", "web", "config", "secrets", "logs", "archive", "agent", "energy", "skills", "code-home", "dl", "install", "manage", "before", "gateway.ps1", "mode.ps1", "llm-config.ps1", "VERSION", "files.json", "THIRD-PARTY-NOTICES.md", "DEPLOYED.txt", "deploy.lock", "northstar.ico", "uninstalling.txt"];
/// The programs among them.
const ENGINES: &[&str] = &["llama.cpp", "llama.cpp-vulkan", "sd", "sd-vulkan", "audio", "clip", "cad", "search", "tools"];
/// How an update names what it keeps for a while (swap.rs).
fn aside(end: &str) -> bool { end == "was" || end == "before" || end.strip_prefix("new-").is_some_and(|v| !v.is_empty()) || end.strip_prefix("bad").is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit())) }
fn ours(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    let exe = |n: &str| n == "northstar.exe" || n == "northstar-try.exe" || n.strip_prefix("northstar.old-").and_then(|n| n.strip_suffix(".exe")).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    let is = |o: &str| { let o = o.to_ascii_lowercase(); n == o || (!o.ends_with("models") && n.strip_prefix(&o).and_then(|r| r.strip_prefix('.')).is_some_and(aside)) };
    OURS.iter().any(|o| is(o)) || exe(&n) || n.find(".exe.").is_some_and(|i| exe(n.get(..i + 4).unwrap_or_default()) && aside(n.get(i + 5..).unwrap_or_default()))
}

/// What the lists are made from.
struct Place { root: PathBuf, studio: PathBuf, chats: PathBuf, data: PathBuf, code: PathBuf, /// Where programs share models (Hugging Face).
    hub: PathBuf, /// This account's own folder.
    profile: PathBuf, remote: bool }
impl Place {
    fn of(door: &Door) -> Result<Place, String> {
        let (root, p) = (door.settings.root.clone(), door.settings.places()?);
        let code = door.settings.config("paths.json").get("code").and_then(Value::as_str).map(str::trim).filter(|c| !c.is_empty()).map_or_else(|| p.chats.with_file_name("Code"), PathBuf::from);
        let profile = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default();
        let hub = std::env::var_os("HF_HOME").map_or_else(|| profile.join(".cache").join("huggingface"), PathBuf::from).join("hub");
        Ok(Place { root, studio: p.pictures, chats: p.chats, data: p.data, code, hub, profile, remote: !door.settings.rules().public_host.is_empty() })
    }
    /// Where the things of yours go that lie in the Engine folder: beside Studio.
    fn keep(&self) -> PathBuf { let up = self.root.parent().unwrap_or(&self.root); if up.parent().is_some() { up.to_path_buf() } else { up.join("Northstar") } }
    fn models(&self) -> Vec<PathBuf> { ["llm", "image", "music", "voice"].iter().filter_map(|k| models::folder(&self.root, k)).chain(self.shared()).collect() }
    /// The voice engine's model among those that programs share.
    fn shared(&self) -> Vec<PathBuf> { if self.root.join("audio").join("voice").is_dir() { names(&self.hub).into_iter().filter(|n| n.starts_with("models--ResembleAI--chatterbox")).map(|n| self.hub.join(n)).collect() } else { Vec::new() } }
}
fn names(dir: &Path) -> Vec<String> { let mut l: Vec<String> = std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default(); l.sort(); l }
fn any(dir: &Path) -> bool { std::fs::read_dir(dir).is_ok_and(|mut d| d.next().is_some()) }

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Sizes { app: u64, engines: u64, models: u64, count: u64 }
fn count(p: &Place) -> Sizes {
    let mut s = Sizes::default();
    for n in names(&p.root).iter().filter(|n| ours(n)) {
        let at = p.root.join(n);
        let b = if at.is_dir() { size(&at).0 } else { std::fs::metadata(&at).map_or(0, |m| m.len()) };
        if n.ends_with("models") { continue; }
        if ENGINES.iter().any(|e| n.starts_with(e)) { s.engines += b; } else { s.app += b; }
    }
    for m in p.models() { let (b, n) = size(&m); s.models += b; s.count += n; if m.starts_with(p.root.join("audio")) { s.engines = s.engines.saturating_sub(b); } }
    let kept = [p.root.join("audio").join("voices")].iter().map(|d| size(d).0).sum::<u64>();
    s.engines = s.engines.saturating_sub(kept);
    s
}

/// Several names as a sentence says them.
fn said(l: &[&str]) -> String { match l { [] => String::new(), [a] => (*a).to_string(), [first @ .., last] => format!("{} and {last}", first.join(", ")) } }
fn many(n: usize, one: &str, more: &str) -> String { if n == 1 { format!("1 {one}") } else { format!("{n} {more}") } }
/// The two lists. What isn't there isn't named.
fn lists(p: &Place, s: Option<Sizes>) -> Value {
    let (root, keep) = (&p.root, p.keep());
    let line = |key: &str, text: String, more: &str| json!({ "key": key, "text": text, "more": more });
    let mut out = vec![json!({ "key": "app", "text": "Northstar: program, interface, settings and logs", "more": "", "bytes": s.map(|s| s.app) })];
    let has = |rel: &str| rel.split('/').fold(root.clone(), |p, r| p.join(r)).exists();
    let engines: Vec<&str> = [("Chat", has("llama.cpp")), ("Code", has("tools/opencode")), ("Image and video", has("sd")), ("Voice", has("audio/voice/.venv")), ("Music", has("audio/ace-step/.venv")), ("Clip", has("clip")), ("3D models", has("cad"))].iter().filter(|e| e.1).map(|e| e.0).collect();
    if !engines.is_empty() { out.push(json!({ "key": "engines", "text": format!("Engines downloaded for {}", said(&engines)), "more": "", "bytes": s.map(|s| s.engines) })); }
    if any(&root.join("secrets")) { out.push(line("keys", "Stored passwords and keys, such as the one for Code".into(), "")); }
    if root.join("config").join("agent-sandbox.json").exists() { out.push(line("agent", "The separate Windows account of Code's agent, with its folder access rules".into(), "")); }
    if any(&p.profile.join("AppData").join("Local").join("Northstar").join("Window")) { out.push(line("window", "The profile of the Northstar window".into(), "Its cache and sign-in on this PC. Other browsers are not affected.")); }
    out.push(line("start", "Start with Windows, and the desktop and Start menu shortcuts".into(), ""));
    if p.remote { out.push(line("remote", "The remote access address".into(), "Tailscale remains installed.")); }

    let (mut stay, mut places) = (Vec::new(), Vec::new());
    let mut mine = |key: &str, text: String, name: &str, path: PathBuf, more: &str| { stay.push(line(key, text, more)); places.push(json!({ "name": name, "path": path.display().to_string() })); };
    if any(&p.studio) { mine("studio", "Your pictures, videos, speech and music from Studio".into(), "Pictures, videos, speech and music", p.studio.clone(), ""); }
    if any(&p.chats) { mine("chats", "Your chats and memory".into(), "Your chats", p.chats.clone(), ""); }
    let projects = names(&p.code).into_iter().filter(|n| !n.starts_with('.') && p.code.join(n).is_dir()).count();
    if projects > 0 { mine("code", if projects == 1 { "Your Code project".into() } else { format!("Your {projects} Code projects") }, "Your Code projects", p.code.clone(), ""); }
    if any(&root.join("agent").join("home").join("data").join("opencode")) { mine("code-chats", "Your chats with Code".into(), "Your chats with Code", keep.join("code-chats-kept"), ""); }
    let own = p.profile.join(".local").join("share").join("opencode");
    if !p.profile.as_os_str().is_empty() && any(&own) { mine("opencode", "Chats of OpenCode, the program behind Code, from your own account".into(), "Chats of OpenCode from your own account", own, ""); }
    let voices = names(&root.join("audio").join("voices")).iter().filter(|n| n.to_ascii_lowercase().ends_with(".wav")).count();
    if voices > 0 { mine("voices", format!("{} you cloned", many(voices, "voice", "voices")), "The voices you cloned", keep.join("voices-kept"), ""); }
    let skills = root.join("config").join("skills");
    let n = names(&skills).iter().filter(|n| skills.join(n).join("SKILL.md").is_file()).count();
    if n > 0 { mine("skills", format!("{} for Code that you wrote", many(n, "skill", "skills")), "Your own Code skills", keep.join("code-skills-kept"), ""); }
    if std::fs::metadata(root.join("config").join("agent-profile.md")).is_ok_and(|m| m.len() > 0) { mine("profile", "What you told Code's agent about yourself".into(), "Your profile for Code's agent", keep.join("agent-profile-kept.md"), ""); }
    let files = p.models().iter().any(|m| filled(m));
    let shared = p.shared();
    let model_places: Vec<Value> = if files { std::iter::once(json!({ "name": "Your models", "path": keep.join("models-kept").display().to_string() })).chain(shared.iter().map(|d| json!({ "name": "The voice model, in a folder shared with other AI programs", "path": d.display().to_string() }))).collect() } else { Vec::new() };
    let strangers: Vec<String> = names(root).into_iter().filter(|n| !ours(n)).collect();
    if !strangers.is_empty() { mine("others", format!("{} in the Northstar folder that Northstar did not create", many(strangers.len(), "thing", "things")), "Not created by Northstar; kept", root.clone(), &said(&strangers.iter().take(5).map(String::as_str).collect::<Vec<_>>())); }
    // The store is those chats and creations themselves: no line of its own, but its folder is named.
    if any(&p.data) { places.push(json!({ "name": "The data store of chats and gallery", "path": p.data.display().to_string() })); }
    json!({ "removed": out, "stays": stay, "keep": places, "models": { "any": files, "bytes": s.map(|s| s.models), "count": s.map(|s| s.count), "keep": model_places }, "home": keep.display().to_string() })
}
/// Is there any file in it?
fn filled(dir: &Path) -> bool { let mut l = vec![dir.to_path_buf()]; while let Some(d) = l.pop() { for e in std::fs::read_dir(&d).into_iter().flatten().flatten() { match e.file_type() { Ok(t) if t.is_dir() => l.push(e.path()), Ok(t) if t.is_file() => return true, _ => {} } } } false }

#[derive(Default)]
pub struct End { sizes: Mutex<Option<(Instant, Sizes)>>, counting: AtomicBool, /// What the window says: null, or { state, parts }.
    now: Mutex<Value>, /// The words that GET gave out and nobody has used (`word`), the oldest first.
    words: Mutex<Vec<(Instant, String)>> }
/// How long such a word counts. The page asks for one at the second press and brings it back at once.
const WORD: Duration = Duration::from_secs(60);
impl End {
    /// A word that starts the uninstaller once. So no single request that something sends blindly removes Northstar.
    fn word(&self) -> Option<String> {
        let mut b = [0u8; 16];
        getrandom::fill(&mut b).ok()?;
        let w: String = b.iter().map(|b| format!("{b:02x}")).collect();
        let mut l = self.words.lock().ok()?;
        l.retain(|w| w.0.elapsed() < WORD);
        if l.len() >= 32 { l.remove(0); } // other open pages ask too; only the newest ones matter
        l.push((Instant::now(), w.clone()));
        Some(w)
    }
    /// Was this given out a moment ago? After that no word counts any more.
    fn used(&self, word: &str) -> bool {
        let Ok(mut l) = self.words.lock() else { return false };
        let good = l.iter().any(|w| w.0.elapsed() < WORD && w.1 == word);
        if good { l.clear(); }
        good
    }
    fn now(&self) -> Value { self.now.lock().map(|n| n.clone()).unwrap_or_default() }
}
fn tell(door: &Door, v: Value) { if let Ok(mut n) = door.manage.end.now.lock() { n.clone_from(&v); } door.manage.works(&door.live, "uninstall", v); }

pub async fn answer(door: &Arc<Door>, ask: &Ask<'_>) -> Said {
    match (ask.path, ask.post) {
        ("uninstall", false) => list(door, here(ask.who)).await,
        ("uninstall", true) => start(door, ask).await,
        ("uninstall/open", true) => open(door, ask).await,
        _ => Err(no(404, "not found")),
    }
}
async fn list(door: &Arc<Door>, here: bool) -> Said {
    let had = door.manage.end.sizes.lock().ok().and_then(|s| *s);
    // Counted beside; the last numbers are shown meanwhile.
    if had.is_none_or(|(t, _)| t.elapsed() > Duration::from_secs(300)) && !door.manage.end.counting.swap(true, SeqCst) {
        let d = door.clone();
        tokio::task::spawn_blocking(move || {
            if let Ok(p) = Place::of(&d) { let s = count(&p); if let Ok(mut l) = d.manage.end.sizes.lock() { *l = Some((Instant::now(), s)); } }
            d.manage.end.counting.store(false, SeqCst);
        });
    }
    let d = door.clone();
    let mut v = tokio::task::spawn_blocking(move || Place::of(&d).map(|p| lists(&p, had.map(|h| h.1)))).await.map_err(|e| no(500, e.to_string()))?.map_err(|e| no(409, e))?;
    if let Some(o) = v.as_object_mut() {
        o.insert("can".into(), json!(starter(door).is_some()));
        o.insert("needs_admin".into(), json!(!platform::elevated()));
        o.insert("command".into(), json!(command(&door.settings.root)));
        o.insert("now".into(), door.manage.end.now());
        if here { o.insert("word".into(), json!(door.manage.end.word())); }
    }
    Ok(v)
}
fn command(root: &Path) -> String { format!("powershell -ExecutionPolicy Bypass -File \"{}\"", root.join("tools").join("uninstall.ps1").display()) }
/// tools\uninstall-window.ps1, ready to be told what to do. None: not on this computer. A test has a program of its own there.
fn starter(door: &Door) -> Option<tokio::process::Command> {
    let mut c = match std::env::var_os("NORTHSTAR_TEST_UNINSTALL").filter(|_| cfg!(debug_assertions)) {
        Some(p) => tokio::process::Command::new(p),
        None => {
            let tools = door.settings.root.join("tools");
            if !cfg!(windows) || !["uninstall.ps1", "uninstall-window.ps1", "at-desk.ps1"].iter().all(|f| tools.join(f).is_file()) { return None; }
            let mut c = tokio::process::Command::new("powershell.exe");
            c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(tools.join("uninstall-window.ps1"));
            c
        }
    };
    c.stdin(std::process::Stdio::null()).kill_on_drop(true);
    platform::hide(&mut c);
    Some(c)
}
/// Runs it. Err: why not, for the details.
async fn run(mut c: tokio::process::Command) -> Result<(), String> {
    let o = tokio::time::timeout(Duration::from_secs(60), c.output()).await.map_err(|_| "it did not answer within a minute".to_string())?.map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&o.stdout);
    let a: Value = text.lines().rev().find_map(|l| serde_json::from_str(l.trim_start_matches('\u{feff}')).ok()).unwrap_or_default();
    if a.get("ok") == Some(&Value::Bool(true)) { return Ok(()); }
    Err(a.get("why").and_then(Value::as_str).map(str::to_string).filter(|w| !w.is_empty()).unwrap_or_else(|| format!("{} {}", text.trim(), String::from_utf8_lossy(&o.stderr).trim()).trim().chars().take(600).collect()))
}
const HERE: &str = "Northstar can be uninstalled only on its own PC, from the Windows account that owns it.";
async fn start(door: &Arc<Door>, ask: &Ask<'_>) -> Said {
    if !here(ask.who) { return Err(no(403, HERE)); }
    let models = match ask.body.get("models") { None => false, Some(Value::Bool(b)) => *b, _ => return Err(no(400, "models: true or false")) };
    if !door.manage.end.used(ask.text("word")) { return Err(no(409, "This request has expired. Select Uninstall Northstar again.")); }
    let Some(mut c) = starter(door) else { return Err(no(409, "The uninstaller is missing. Run the install line again, then uninstall.")) };
    {
        let Ok(mut n) = door.manage.end.now.lock() else { return Err(no(500, "The action failed. Nothing was changed.")) };
        if !n.is_null() { return Err(no(409, "The uninstaller is already open on this PC. Continue there, or close it first.")); }
        *n = json!({ "state": "waiting" });
    }
    door.manage.works(&door.live, "uninstall", json!({ "state": "waiting" }));
    let mut b = [0u8; 6];
    let _ = getrandom::fill(&mut b);
    let dir = std::env::temp_dir().join(format!("northstar-uninstall-run-{}", b.iter().map(|b| format!("{b:02x}")).collect::<String>()));
    c.arg("-Start").arg("-Dir").arg(&dir).arg("-Engine").arg(&door.settings.root);
    if models { c.arg("-Models"); }
    if platform::elevated() { c.arg("-Admin"); }
    log::line(&format!("the uninstaller is asked for (models too: {models})"));
    if let Err(why) = run(c).await {
        log::line(&format!("the uninstaller's window did not open: {why}"));
        tell(door, Value::Null);
        // Not a failure of the person's: the page shows the way by hand.
        return Ok(json!({ "started": false, "why": why, "command": format!("{} -Yes{}", command(&door.settings.root), if models { " -DeleteModels" } else { "" }) }));
    }
    tokio::spawn(watch(door.clone(), dir));
    Ok(json!({ "started": true }))
}
/// Opens the folder that holds what is yours, on this computer's own screen.
async fn open(door: &Arc<Door>, ask: &Ask<'_>) -> Said {
    if !here(ask.who) { return Err(no(403, "Available only on the PC that runs Northstar.")); }
    let Some(mut c) = starter(door) else { return Err(no(409, "Folders can't be opened on this PC.")) };
    let d = door.clone();
    let at = tokio::task::spawn_blocking(move || Place::of(&d).map(|p| { let k = p.keep(); if k.is_dir() { k } else { p.studio } })).await.map_err(|e| no(500, e.to_string()))?.map_err(|e| no(409, e))?;
    c.arg("-Open").arg(&at);
    run(c).await.map_err(|e| { log::line(&format!("a folder could not be opened: {e}")); no(409, "Windows did not open the folder. Copy the path below into the address bar of File Explorer.") })?;
    Ok(json!({ "ok": true }))
}

/// What the window and the uninstaller have written so far: { state: waiting (it counts down, and can be canceled) | asking | no | running | end, parts: [{ key, text, is }] }, and whether
/// the window is closed.
fn read(state: &str, window: &str) -> (Value, bool) {
    let words: Vec<&str> = window.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let word = words.iter().rev().find(|w| ["open", "waiting", "asking", "no", "running"].contains(*w)).copied().unwrap_or("asking");
    let (mut parts, mut end) = (Vec::<Value>::new(), None);
    // The last line may still be on its way.
    for v in state.rsplit_once('\n').map_or("", |s| s.0).lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        if let Some(p) = v.get("plan").and_then(Value::as_array) { parts = p.iter().map(|p| json!({ "key": p.get("key"), "text": p.get("text"), "is": "" })).collect(); }
        if let (Some(k), Some(is)) = (v.get("step"), v.get("is")) { for p in &mut parts { if p.get("key") == Some(k) && let Some(o) = p.as_object_mut() { o.insert("is".into(), is.clone()); } } }
        if let Some(e) = v.get("end").and_then(Value::as_str) { end = Some(e.to_string()); }
    }
    let closed = words.last() == Some(&"closed");
    match end.as_deref() {
        Some("no") => (json!({ "state": "no" }), closed),
        Some(e) => (json!({ "state": "end", "good": e == "good", "parts": parts }), closed),
        None if word == "running" => (json!({ "state": "running", "parts": parts }), closed),
        None => (json!({ "state": match word { "no" => "no", "open" | "waiting" => "waiting", _ => "asking" } }), closed),
    }
}
/// Passes on what the window shows, for as long as this program lives: the uninstaller ends it.
async fn watch(door: Arc<Door>, dir: PathBuf) {
    let (began, mut had) = (Instant::now(), Value::Null);
    loop {
        tokio::time::sleep(Duration::from_millis(400)).await;
        let text = |n: &str| std::fs::read(dir.join(n)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let gone = !dir.exists(); // the window takes its folder with it
        let (now, closed) = read(&text("state.jsonl"), &text("window.txt"));
        let state = now.get("state").and_then(Value::as_str).unwrap_or_default().to_string();
        if gone || (closed && state != "running") || state == "end" || began.elapsed() > Duration::from_secs(if state == "asking" || state == "waiting" { 900 } else { 7200 }) {
            if state == "end" && !gone { tell(&door, now); return; }
            tell(&door, Value::Null);
            return;
        }
        if now != had { had = now.clone(); tell(&door, now); }
    }
}

#[cfg(test)]
#[path = "uninstall_test.rs"]
mod tests;
