//! Northstar's own update. What comes is one program, which brings all of Northstar's files with it: signed.rs says whether it is really
//! Northstar's. It places its files in a folder beside first (`northstar install --root`, run on a copy of the files that are here, so that
//! it takes away what it no longer has and finds what you changed, by its own rules). Nothing that is in use has changed until then.
//! A program can't replace itself while it runs, so a copy of this one (manage\northstar-update.exe, started so that it goes on when Northstar
//! ends) does the rest: `northstar update --root <Engine> [--port 1240]`. It ends Northstar, keeps the files that change in `was`, puts the new
//! ones in, starts Northstar, looks whether it is really the new one and works, and puts everything back by itself if not. Only Northstar's
//! own program files change: never a setting, a model or anything of yours (`may`).
//! How far it is stands in manage\northstar.json before each step, so the next start finishes what a power cut left (`at_start`).
//!   handed   -> copy    -> placing      -> trying     -> good    -> done | back | failed
//!   (nothing changed)      (files mixed)  (is it well?) (tidying)
use super::{projects::{self, Offer, Part}, signed, swap::{dir, point}, unzip, updates};
use crate::{Door, data::{self, chats::write_whole}, engines::Engines, fetch::net::Net, log, platform, settings::Settings};
use serde_json::{Map, Value, json};
use std::{path::{Path, PathBuf}, process::ExitCode, sync::Arc, time::{Duration, Instant}};
use tokio_util::sync::CancellationToken;

type Told<T> = Result<T, String>;
fn job(root: &Path) -> PathBuf { dir(root).join("northstar.json") }
fn was(root: &Path) -> PathBuf { dir(root).join("northstar.was") }
fn fresh(root: &Path) -> PathBuf { dir(root).join("northstar.new") }
/// The version before, with about.json: { version, says, added, store }.
fn kept(root: &Path) -> PathBuf { root.join("before") }
fn read(p: &Path) -> Map<String, Value> { std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
fn word<'a>(m: &'a Map<String, Value>, k: &str) -> &'a str { m.get(k).and_then(Value::as_str).unwrap_or_default() }
fn list(m: &Map<String, Value>, k: &str) -> Vec<String> { m.get(k).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect() }
/// The version that can be gone back to.
pub fn before(root: &Path) -> Option<String> { let a = read(&kept(root).join("about.json")); Some(word(&a, "version").to_string()).filter(|v| !v.is_empty() && kept(root).join("gateway.ps1").is_file()) }

/// What no update may touch, whoever signed it: your settings, and the folders that hold what is yours or was fetched.
fn may(rel: &str) -> bool {
    let r = rel.to_ascii_lowercase();
    unzip::good(rel) && match r.split_once('/') { None => true, Some(("config", f)) => f.ends_with(".example.json"), Some((d, _)) => !matches!(d, "secrets" | "models" | "image-models" | "logs" | "manage" | "before" | REPLACED) }
}
/// Where the program keeps your version of a file of Northstar's that you changed, and its list of what it placed: { files: { name: sha256 } }.
const REPLACED: &str = "replaced";
const LIST: &str = "files.json";
fn listed(at: &Path) -> Map<String, Value> { read(&at.join(LIST)).get("files").and_then(Value::as_object).cloned().unwrap_or_default() }
/// Does this look like one of Northstar's program files? Only for what lies there without being on a list: a new kind of file needs nothing here.
fn ours(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or_default();
    let end = |l: &[&str]| l.iter().any(|e| name.to_ascii_lowercase().ends_with(e));
    match rel.split_once('/') {
        None => end(&[".ps1"]) || matches!(name, "VERSION" | "THIRD-PARTY-NOTICES.md"),
        Some(("web", _)) => true,
        Some((_, r)) if r.contains('/') => false,
        Some(("gw", _)) => end(&[".ps1", ".json"]),
        Some(("tools", _)) => end(&[".ps1", ".js", ".py"]),
        Some(("audio", _)) => end(&[".py", ".ps1"]),
        Some(("skills", _)) => end(&[".md"]),
        Some(("config", _)) => end(&[".example.json"]),
        _ => false,
    }
}
/// Every file below `at`, with "/". `deep`: false = only where Northstar has its own, because models and engines lie there too.
fn files(at: &Path, deep: bool) -> Vec<String> {
    let (mut l, mut todo) = (Vec::new(), vec![at.to_path_buf()]);
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let (p, Ok(kind)) = (e.path(), e.file_type()) else { continue }; // a link to somewhere else is neither
            let Ok(r) = p.strip_prefix(at).map(|r| r.to_string_lossy().replace('\\', "/")) else { continue };
            if kind.is_file() { l.push(r); } else if kind.is_dir() && (deep || r.starts_with("web/") || matches!(r.as_str(), "web" | "gw" | "tools" | "audio" | "skills" | "config")) { todo.push(p); }
        }
    }
    l.sort();
    l
}
/// Those that start Northstar come last, each in one step: with them in place the rest can always be mended.
fn in_order(mut l: Vec<String>) -> Vec<String> { l.sort_by_key(|r| (r == "gateway.ps1" || r.starts_with("northstar"), r.clone())); l.dedup(); l }

/* ---------------- in Northstar: get it, check it, hand it over ---------------- */
type No = (String, String);
fn no(why: &str, d: impl std::fmt::Display) -> No { (why.into(), d.to_string()) }
async fn says(exe: &Path) -> Told<String> { let (ok, t) = projects::ask(exe, &["version"], Duration::from_secs(60)).await?; t.lines().find_map(|l| l.trim().strip_prefix("northstar ")).filter(|_| ok).map(str::to_string).ok_or_else(|| format!("it says: {t}")) }
pub fn busy(s: &Value) -> bool { let n = |k: &str| s.get(k).and_then(Value::as_f64).unwrap_or(0.0) > 0.0; n("busy") || n("answering") || s.get("clip").is_some_and(|c| !c.is_null()) }

/// Fetches the signed list, and then the program that it names. Nothing of either is used before it was checked.
async fn get(door: &Door, net: &Net, o: &Offer, stop: &CancellationToken) -> Result<PathBuf, No> {
    let keys = signed::keys();
    if keys.is_empty() { return Err((signed::by_line(&o.version), String::new())); }
    let file = |n: &str| o.files.iter().find(|f| f.name == n).ok_or_else(|| no("This version has no signed list of its files, so nothing of it was used. Nothing was changed.", format!("{n} is missing: {}", o.page)));
    let (list, sign, program) = (file(signed::LIST)?, file(signed::SIGN)?, file(signed::PROGRAM)?);
    let p = projects::of("northstar").ok_or_else(|| no("", ""))?;
    let get = dir(&door.settings.root).join("get");
    door.manage.updates.say(door, "northstar", "getting", "Fetching it");
    let mut both = Vec::new();
    for f in [list, sign] {
        let to = get.join(&f.name);
        updates::fetch(door, net, p, &Part { bytes: if f.bytes == 0 { 1 << 20 } else { f.bytes.min(1 << 20) }, ..f.clone() }, &to, stop, (0, 0)).await?;
        both.push(tokio::fs::read(&to).await.map_err(|x| no("What arrived can't be read. Nothing was changed.", x))?);
    }
    let [list, sign] = both.as_slice() else { return Err(no("", "")) };
    let l = signed::read(list, sign, &keys, &o.version, &format!("v{}", crate::VERSION))?;
    let exe = get.join(projects::program("northstar-new"));
    updates::fetch(door, net, p, &Part { sha: l.sha, bytes: l.bytes, ..program.clone() }, &exe, stop, (0, l.bytes)).await?;
    door.manage.updates.say(door, "northstar", "checking", "Checking it");
    platform::runnable(&exe);
    // Or it would be offered again and again.
    let is = says(&exe).await.map_err(|t| no(NO_START, t))?;
    if !is.strip_suffix(')').and_then(|t| t.split_once(" (")).is_some_and(|(v, c)| v == l.tag.trim_start_matches('v') && l.commit.starts_with(c)) { return Err(no("This version's program says that it is another version, so it wasn't used. Nothing was changed.", format!("it says {is}, its list {} ({})", l.tag, l.commit))); }
    Ok(exe)
}
const NO_START: &str = "This version doesn't start on this computer, so nothing was changed.";
/// The new program places its files in `fresh`, on top of a copy of those that are here. Says what then has to change here:
/// `new` = the files to put in, `gone` = those that it took away, `replaced` = those that you had changed.
async fn stage(root: &Path, exe: &Path) -> Told<[(&'static str, Vec<String>); 3]> {
    let (r, to) = (root.to_path_buf(), fresh(root));
    let given = tokio::task::spawn_blocking(move || -> Told<Vec<String>> {
        let to = fresh(&r);
        if to.exists() { super::swap::clear(&to).map_err(|e| format!("{}: {e}", to.display()))?; }
        std::fs::create_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
        let mut l: Vec<String> = files(&r, false).into_iter().filter(|f| ours(f)).chain(listed(&r).into_iter().map(|(f, _)| f).filter(|f| may(f) && r.join(f).is_file())).collect();
        l.sort();
        l.dedup();
        for f in l.iter().map(String::as_str).chain([LIST]) { if r.join(f).is_file() { place(&r.join(f), &to.join(f))?; } }
        Ok(l)
    }).await.map_err(|x| x.to_string())??;
    let (ok, said) = projects::ask(exe, &["install", "--root", &to.display().to_string()], Duration::from_secs(300)).await?;
    if !ok { return Err(said); }
    let (r, exe) = (root.to_path_buf(), exe.to_path_buf());
    tokio::task::spawn_blocking(move || {
        let list = listed(&to);
        for (f, sum) in &list {
            if !may(f) { return Err(format!("it wants to change {f}")); }
            let b = std::fs::read(to.join(f)).map_err(|e| format!("{f}: {e}"))?;
            if sum.as_str() != Some(&crate::sha256_hex(&b)) { return Err(format!("{f} is not what its own list says")); }
        }
        for f in ["gateway.ps1", "web/index.html"] { if !list.contains_key(f) { return Err(format!("it has no {f}")); } }
        // It brings itself along.
        let me = projects::program("northstar");
        if !to.join(&me).is_file() { place(&exe, &to.join(&me))?; platform::runnable(&to.join(&me)); }
        let gone = given.iter().filter(|f| !list.contains_key(*f) && !to.join(f).exists()).cloned().collect();
        // What lies in the place of a new file and was unknown to both of us is yours too.
        let other = list.keys().filter(|f| given.binary_search(f).is_err() && std::fs::read(r.join(f)).is_ok_and(|b| std::fs::read(to.join(f)).is_ok_and(|n| n != b))).cloned();
        let replaced = files(&to.join(REPLACED), true).into_iter().chain(other).filter(|f| may(f)).collect();
        Ok([("new", in_order(list.keys().cloned().chain([LIST.into(), me]).collect())), ("gone", gone), (REPLACED, replaced)])
    }).await.map_err(|x| x.to_string())?
}

/// `o`: None = back to the version before. Ok: this program is about to be ended. Err: nothing was changed.
pub async fn hand_over(door: &Arc<Door>, e: &Arc<Engines>, net: &Net, o: Option<&Offer>, stop: &CancellationToken) -> Result<(), No> {
    let root = door.settings.root.clone();
    let mut j = Map::new();
    let (from, exe) = if let Some(o) = o {
        let exe = get(door, net, o, stop).await?;
        j.insert("to".into(), o.version.clone().into());
        (fresh(&root), Some(exe))
    } else {
        let a = read(&kept(&root).join("about.json"));
        let there = kept(&root);
        // What the newer one has written can't be read by the one before.
        let places = door.settings.places().map_err(|t| no("It isn't clear where your data is. Nothing was changed.", t))?;
        if let (Some(then), Some(now)) = (a.get("store").and_then(Value::as_u64), data::store_version(&places)) && now as u64 > then { return Err(no("The version before can't read what this one has written, so it can't be put back any more.", format!("store {now}, before {then}"))); }
        j.insert("to".into(), word(&a, "version").into());
        j.insert("new".into(), in_order(files(&there, true).into_iter().filter(|f| f != "about.json" && f != "DEPLOYED.txt" && may(f)).collect()).into());
        j.insert("gone".into(), a.get("added").cloned().unwrap_or(json!([])));
        (there, None)
    };
    // Whatever is being made or answered comes to its end first.
    door.manage.updates.say(door, "northstar", "waiting", "Ready. It is put in as soon as nothing is being made or answered");
    let card = loop {
        let c = updates::card(door, e, "northstar", stop).await.map_err(|t| no("Nothing was changed, because the engine that is loaded could not be ended.", t))?;
        if !busy(&crate::engines::routes::status(door, e).await) { break c; }
        c.give_back().await;
        tokio::select! { () = tokio::time::sleep(Duration::from_secs(3)) => {} () = stop.cancelled() => return Err(no("", "")) }
    };
    // Only now, when nothing else happens any more: what you changed a moment ago counts too.
    door.manage.updates.say(door, "northstar", "trying", "Putting it in");
    point("own-got");
    let ready = async {
        if let Some(x) = &exe { for (k, v) in stage(&root, x).await.map_err(|t| no("The update can't be used, so nothing was changed.", t))? { j.insert(k.into(), v.into()); } }
        says(&from.join(projects::program("northstar"))).await.map_err(|t| no(NO_START, t))
    }.await;
    let expect = match ready { Ok(x) => x, Err(e) => { card.give_back().await; let _ = tokio::fs::remove_dir_all(fresh(&root)).await; return Err(e); } };
    point("own-staged");
    for (k, v) in [("step", "handed".to_string()), ("from", format!("v{}", crate::VERSION)), ("says", format!("{} ({})", crate::VERSION, crate::COMMIT)), ("expect", expect), ("dir", from.display().to_string())] { j.insert(k.into(), v.into()); }
    let started = async {
        let me = std::env::current_exe().map_err(|x| x.to_string())?;
        let copy = dir(&root).join(projects::program("northstar-update"));
        std::fs::copy(&me, &copy).map_err(|x| format!("{}: {x}", copy.display()))?;
        write_whole(&job(&root), Value::Object(j).to_string().as_bytes()).map_err(|x| x.0)?;
        let port = door.manage.port.get().copied().unwrap_or(1240);
        let args = ["update", "--root", &root.display().to_string(), "--port", &port.to_string()].map(String::from);
        tokio::task::spawn_blocking(move || platform::detached(&copy, &args)).await.map_err(|x| x.to_string())?
    }.await;
    door.manage.updates.say(door, "northstar", "trying", "Northstar is updating and will be right back");
    let r = if let Err(t) = started { let _ = std::fs::remove_file(job(&root)); Err(no("The update could not be started, so nothing was changed.", t)) } else {
        // It ends this program now. If that doesn't work it says why.
        let end = Instant::now() + Duration::from_secs(300);
        loop {
            tokio::time::sleep(Duration::from_millis(500)).await;
            if let Some((_, _, _, why, d)) = ended(&root) { break Err((why, d)); }
            if Instant::now() > end { let _ = std::fs::remove_file(job(&root)); break Err(no("The update did not start, so nothing was changed.", "")); }
        }
    };
    card.give_back().await;
    let _ = tokio::fs::remove_dir_all(fresh(&root)).await;
    r
}
/// How it ended, once it has. Told once: (from, to, how, why, details).
pub fn ended(root: &Path) -> Option<(String, String, &'static str, String, String)> {
    let j = read(&job(root));
    let how = match word(&j, "step") { "done" => "done", "back" => "back", "failed" => "failed", _ => return None };
    std::fs::remove_file(job(root)).ok()?;
    let t = |k: &str| word(&j, k).to_string();
    Some((t("from"), t("to"), how, t("why"), t("details")))
}
pub fn going(root: &Path) -> bool { job(root).is_file() }

/* ---------------- the one that does it ---------------- */
struct Work { root: PathBuf, port: u16, j: Map<String, Value>, places: Option<data::Places> }
/// Only one at a time, for as long as it lives. Windows and Linux both let go of it when it ends, however it ends.
fn lock(root: &Path) -> Option<std::fs::File> { let _ = std::fs::create_dir_all(dir(root)); let f = std::fs::File::options().create(true).truncate(false).write(true).open(dir(root).join("update.lock")).ok()?; f.try_lock().ok().map(|()| f) }
/// At Northstar's start: an update that nobody works on any more was cut off.
pub fn at_start(root: &Path, port: u16) {
    if !going(root) { let _ = std::fs::remove_dir_all(fresh(root)); return; } // one that was cut off before it began
    let Some(l) = lock(root) else { return }; // it is at work: it has just started this program to try it
    let mut j = read(&job(root));
    match word(&j, "step") {
        "placing" | "trying" | "good" => {
            drop(l);
            log::line("an update of Northstar was cut off: it is being mended");
            let args = ["update", "--root", &root.display().to_string(), "--port", &port.to_string()].map(String::from);
            if let Err(t) = platform::detached(&dir(root).join(projects::program("northstar-update")), &args) { log::line(&format!("that could not be started: {t}")); }
        }
        "done" | "back" | "failed" => {}
        _ => { clean(root); j.insert("step".into(), "failed".into()); j.insert("why".into(), "The computer was switched off before the update began. Nothing was changed.".into()); let _ = write_whole(&job(root), Value::Object(j).to_string().as_bytes()); }
    }
}
/// What an update that is over leaves.
fn clean(root: &Path) { for d in [fresh(root), was(root)] { let _ = std::fs::remove_dir_all(d); } }
/// The tests end and start Northstar their own way. A finished program never listens to this.
fn northstar(root: &Path, on: bool) -> Told<()> {
    if cfg!(debug_assertions) && let Ok(c) = std::env::var(if on { "NORTHSTAR_TEST_START" } else { "NORTHSTAR_TEST_STOP" }) { return std::process::Command::new(c).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().map_err(|e| e.to_string()).and_then(|s| if s.success() { Ok(()) } else { Err(format!("code {s}")) }); }
    platform::northstar(root, on)
}
/// One file in one step: whoever looks sees the old one or the new one.
fn place(a: &Path, b: &Path) -> Told<()> {
    let e = |x: std::io::Error| format!("{}: {x}", b.display());
    if let Some(d) = b.parent() { std::fs::create_dir_all(d).map_err(e)?; }
    let mut half = b.as_os_str().to_owned();
    half.push(".half");
    let half = PathBuf::from(half);
    std::fs::copy(a, &half).map_err(e)?;
    std::fs::File::options().write(true).open(&half).and_then(|f| f.sync_all()).map_err(e)?;
    let mut last = None;
    for wait in [0u64, 50, 200, 500, 1000, 2000, 4000] { std::thread::sleep(Duration::from_millis(wait)); match std::fs::rename(&half, b) { Ok(()) => return Ok(()), Err(x) => last = Some(x) } }
    let _ = std::fs::remove_file(&half);
    last.map_or(Ok(()), |x| Err(e(x)))
}
impl Work {
    fn write(&self) -> Told<()> { write_whole(&job(&self.root), Value::Object(self.j.clone()).to_string().as_bytes()).map_err(|e| e.0) }
    fn step(&mut self, s: &str) -> Told<()> { log::line(&format!("Northstar's update: {s}")); self.j.insert("step".into(), s.into()); let r = self.write(); point(&format!("own-{s}")); r }
    fn over(&mut self, how: &str, why: &str, details: &str) { self.j.insert("why".into(), why.into()); self.j.insert("details".into(), details.chars().take(4000).collect::<String>().into()); let _ = self.step(how); }

    /// What is used now, in a folder of its own. Nothing has changed yet.
    fn copy(&mut self) -> Told<()> {
        let (from, to) = (PathBuf::from(word(&self.j, "dir")), was(&self.root));
        self.step("copy")?;
        let _ = std::fs::remove_dir_all(&to);
        let mut l = list(&self.j, "new");
        if l.is_empty() || l.iter().any(|f| !may(f) || !from.join(f).is_file()) { return Err(format!("{} is not whole", from.display())); }
        l.push("DEPLOYED.txt".into());
        l.extend(list(&self.j, "gone").into_iter().filter(|r| may(r)));
        let mut added = Vec::new();
        for r in &l { let f = self.root.join(r); if f.is_file() { place(&f, &to.join(r))?; } else { added.push(r.clone()); } }
        self.j.insert("added".into(), added.into());
        self.j.insert("store".into(), self.places.as_ref().and_then(data::store_version).map(|v| v as u64).into());
        Ok(())
    }
    fn put_in(&mut self) -> Told<()> {
        let from = PathBuf::from(word(&self.j, "dir"));
        self.step("placing")?;
        for (i, r) in list(&self.j, "new").iter().enumerate() { place(&from.join(r), &self.root.join(r))?; if i == 2 { point("own-half"); } }
        for r in list(&self.j, "gone") { if may(&r) { let _ = std::fs::remove_file(self.root.join(r)); } }
        let t = platform::local(data::now());
        // gw\setup.ps1 Get-Version and Manage read this one.
        let note = format!("version {} ({})\r\ndeployed {:04}-{:02}-{:02} {:02}:{:02}:{:02} from Settings (update)\r\nbackup {}", word(&self.j, "to"), word(&self.j, "expect"), t.year, t.month, t.day, t.hour, t.minute, t.second, kept(&self.root).display());
        write_whole(&self.root.join("DEPLOYED.txt"), note.as_bytes()).map_err(|e| e.0)
    }
    /// Northstar as it was, and what it wrote into the store meanwhile only if the old one can read it.
    fn put_back(&mut self, why: &str) -> Told<()> {
        northstar(&self.root, false)?;
        let was = was(&self.root);
        for r in list(&self.j, "new").into_iter().chain(["DEPLOYED.txt".to_string()]).chain(list(&self.j, "gone")) { let f = was.join(&r); if f.is_file() { place(&f, &self.root.join(&r))?; } }
        for r in list(&self.j, "added") { let _ = std::fs::remove_file(self.root.join(r)); }
        if let (Some(p), Some(v)) = (&self.places, self.j.get("store").and_then(Value::as_u64)) && let Err(e) = data::put_version_back(p, v as usize) { log::line(&format!("the store: {e}")); }
        northstar(&self.root, true)?;
        let says = word(&self.j, "says").to_string();
        match well(&self.root, self.port, &says) {
            Ok(()) => { clean(&self.root); self.over("back", "It didn't work here, so the version from before is back.", why); }
            Err(t) => self.over("failed", "It didn't work here. The version from before is back in its place, but Northstar doesn't answer as it should. Restart the computer.", &format!("{why}\n{t}")),
        }
        Ok(())
    }
    fn tidy(&mut self) -> Told<()> {
        let (was, kept) = (was(&self.root), kept(&self.root));
        if was.is_dir() {
            for r in list(&self.j, REPLACED) { if was.join(&r).is_file() { place(&was.join(&r), &self.root.join(REPLACED).join(&r))?; } }
            let added: Vec<_> = list(&self.j, "added").into_iter().filter(|r| r != "DEPLOYED.txt").collect();
            write_whole(&was.join("about.json"), json!({ "version": word(&self.j, "from"), "says": word(&self.j, "says"), "added": added, "store": self.j.get("store") }).to_string().as_bytes()).map_err(|e| e.0)?;
            if kept.exists() { let old = dir(&self.root).join("northstar.old"); let _ = std::fs::remove_dir_all(&old); std::fs::rename(&kept, &old).map_err(|e| e.to_string())?; let _ = std::fs::remove_dir_all(&old); }
            point("own-tidy");
            std::fs::rename(&was, &kept).map_err(|e| e.to_string())?;
        }
        let _ = std::fs::remove_dir_all(fresh(&self.root));
        Ok(())
    }
    fn done(&mut self) {
        let _ = self.step("good");
        let t = self.tidy().err().unwrap_or_default();
        let l = list(&self.j, REPLACED);
        let yours = if l.is_empty() { String::new() } else { format!("You had changed {} of Northstar's own files. Your version is kept in the folder \"{REPLACED}\": {}. ", l.len(), l.join(", ")) };
        self.over("done", "", format!("{yours}{t}").trim());
    }
    fn go(&mut self) {
        match word(&self.j, "step") {
            "placing" | "trying" => { if let Err(t) = self.put_back("The computer or Northstar was switched off during the update.") { self.over("failed", "The computer was switched off during the update, and the version from before could not be put back. Run Northstar's install line again: it keeps everything of yours.", &t); } return; }
            "good" => return self.done(),
            "handed" => {}
            _ => return,
        }
        if let Err(t) = northstar(&self.root, false) { let _ = northstar(&self.root, true); clean(&self.root); return self.over("failed", "Northstar could not be stopped, so nothing was changed.", &t); }
        if let Err(t) = self.copy() { let _ = northstar(&self.root, true); clean(&self.root); return self.over("failed", "The version that is in use could not be kept, so nothing was changed.", &t); }
        let r = self.put_in().and_then(|()| self.step("trying")).and_then(|()| northstar(&self.root, true)).and_then(|()| well(&self.root, self.port, word(&self.j, "expect")));
        match r {
            Ok(()) => self.done(),
            Err(t) => if let Err(b) = self.put_back(&t) { self.over("failed", "It didn't work here, and the version from before could not be put back. Run Northstar's install line again: it keeps everything of yours.", &format!("{t}\n{b}")); },
        }
    }
}
/// Is it that version, does it say how it stands, and does the page come? Twice, some seconds apart: one that falls over again and again isn't well.
fn well(root: &Path, port: u16, expect: &str) -> Told<()> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    rt.block_on(async {
        use http_body_util::{BodyExt, Limited};
        let c: hyper_util::client::legacy::Client<_, axum::body::Body> = hyper_util::client::legacy::Client::builder(hyper_util::rt::TokioExecutor::new()).pool_max_idle_per_host(0).build_http();
        let get = async |path: &str| -> Told<String> {
            let mut q = axum::http::Request::get(format!("http://127.0.0.1:{port}{path}"));
            if let Some((k, v)) = crate::login::program_word(root) { q = q.header(k, v); } // with the sign-in on. Another one at each start
            let r = tokio::time::timeout(Duration::from_secs(15), c.request(q.body(axum::body::Body::empty()).map_err(|_| "address")?)).await.map_err(|_| format!("{path} doesn't answer"))?.map_err(|e| format!("{path}: {}", crate::fetch::net::chain(&e)))?;
            let code = r.status();
            let b = tokio::time::timeout(Duration::from_secs(15), Limited::new(r.into_body(), 8 << 20).collect()).await.map_err(|_| format!("{path} doesn't come to an end"))?.map_err(|e| e.to_string())?.to_bytes();
            if code.is_success() { Ok(String::from_utf8_lossy(&b).into_owned()) } else { Err(format!("{path} answers {code}")) }
        };
        let look = async || -> Told<()> {
            let v: Value = serde_json::from_str(&get("/api/v1/version").await?).unwrap_or_default();
            let t = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
            let says = format!("{} ({})", t("version"), t("commit"));
            if says != expect { return Err(format!("it says that it is {says}, not {expect}")); }
            // "Password locks files too": the rest of it starts only when somebody typed the password. It can't be asked for more until then.
            if v.get("locked") == Some(&Value::Bool(true)) { return if get("/login").await?.contains("id=\"password\"") { Ok(()) } else { Err("the sign-in page is not whole".into()) }; }
            serde_json::from_str::<Value>(&get("/gw/status").await?).ok().filter(|s| s.get("engine").is_some()).ok_or("/gw/status doesn't say how it stands")?;
            if !get("/").await?.contains("window.NORTHSTAR_UI") { return Err("the page is not whole".into()); }
            Ok(())
        };
        let end = Instant::now() + Duration::from_secs(if cfg!(debug_assertions) { std::env::var("NORTHSTAR_TEST_WELL").ok().and_then(|n| n.parse().ok()).unwrap_or(180) } else { 180 });
        let mut good = 0;
        loop {
            let r = look().await;
            match r { Ok(()) => { good += 1; if good == 2 { return Ok(()); } tokio::time::sleep(Duration::from_secs(3)).await; continue; } Err(t) if Instant::now() > end => return Err(t), Err(_) => good = 0 }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    })
}
/// `northstar update ...`: started by Northstar itself, never by a person.
pub fn command() -> ExitCode {
    let a: Vec<String> = std::env::args().skip(2).collect();
    let of = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let Some(root) = of("--root").map(PathBuf::from) else { println!("usage: northstar update --root <Northstar's Engine folder> [--port 1240]. Northstar starts this itself: Settings > Updates"); return ExitCode::from(2) };
    log::start(&root);
    let Some(_one) = lock(&root) else { println!("an update is under way already"); return ExitCode::from(3) };
    if !going(&root) { println!("there is nothing to do: start updates in Settings"); return ExitCode::SUCCESS; }
    let places = Settings::new(root.clone()).places().ok().filter(|_| read(&root.join("config").join("engine-room.json")).get("data").and_then(Value::as_str) == Some("new"));
    let mut w = Work { port: of("--port").and_then(|p| p.parse().ok()).unwrap_or(1240), j: read(&job(&root)), root, places };
    w.go();
    println!("{}", word(&w.j, "step"));
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    #[test]
    fn nothing_of_yours_may_change() {
        for (f, is) in [("gateway.ps1", true), ("web/main.js", true), ("fonts/new/a.woff2", true), ("config/models.example.json", true), ("files.json", true), ("northstar.exe", true),
            ("config/models.json", false), ("Config/northstar.json", false), ("config/skills/mine/SKILL.md", false), ("models/a.gguf", false), ("image-models/a.gguf", false), ("secrets/key.txt", false), ("logs/gateway.log", false), ("manage/updates.json", false), ("before/gateway.ps1", false), ("replaced/gateway.ps1", false), ("../x", false), ("C:/x", false), ("web/../../x", false), ("web/a:b", false), ("", false)] { assert_eq!(may(f), is, "{f}"); }
    }
    #[test]
    fn what_looks_like_northstars_own() {
        for (f, is) in [("gateway.ps1", true), ("web/main.js", true), ("web/pic/x.png", true), ("gw/http.ps1", true), ("gw/tested-versions.json", true), ("tools/clip_run.py", true), ("audio/stt.py", true), ("config/models.example.json", true), ("VERSION", true),
            ("config/models.json", false), ("models/a.gguf", false), ("secrets/key.txt", false), ("tools/uv/uv.exe", false), ("audio/voices/me.wav", false), ("audio/voice/.venv/x.py", false), ("llama.cpp/llama-server.exe", false), ("Studio/a.png", false), ("logs/gateway.log", false), ("paths.json", false)] { assert_eq!(ours(f), is, "{f}"); }
    }
    /// A Northstar without a list yet: what it has now must be found, so that a later version can take away what it no longer has.
    #[test]
    fn everything_in_the_repos_desktop_folder_is_covered() {
        let at = Path::new("../desktop");
        let have: Vec<_> = files(at, false).into_iter().filter(|f| ours(f)).collect();
        for f in files(at, true) { assert!(have.contains(&f) && may(&f), "an update would not know that {f} is Northstar's: add it to `ours`"); }
        assert_eq!(in_order(have.into_iter().chain(["northstar".into(), LIST.into()]).collect()).iter().rev().take(2).collect::<Vec<_>>(), ["northstar", "gateway.ps1"], "what starts Northstar comes last");
    }
}
