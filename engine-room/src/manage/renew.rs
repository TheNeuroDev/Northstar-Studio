//! Northstar's own update. A program can't replace itself while it runs, so a copy of this one (manage\northstar-update.exe, started so that
//! it goes on when Northstar ends) does it: `northstar update --root <Engine> --from <the new files> [--port 1240]`. It ends Northstar, keeps
//! the files that change in `was`, puts the new ones in, starts Northstar, looks whether it is really the new one and works, and puts
//! everything back by itself if not. Only Northstar's own program files change (`ours`): never a setting, a model or anything of yours.
//! How far it is stands in manage\northstar.json before each step, so the next start finishes what a power cut left (`at_start`).
//!   handed   -> copy    -> placing      -> trying     -> good    -> done | back | failed
//!   (nothing changed)      (files mixed)  (is it well?) (tidying)
use super::{projects::{self, Offer, Part}, swap::{dir, point}, unzip::Zip, updates};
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

/// Is this one of the program files that an update may change? The same ones as scripts\deploy.ps1 puts in place, and the examples.
fn ours(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or_default();
    let end = |l: &[&str]| l.iter().any(|e| name.to_ascii_lowercase().ends_with(e));
    match rel.split_once('/') {
        None => end(&[".ps1"]) || name == projects::program("northstar") || matches!(name, "VERSION" | "THIRD-PARTY-NOTICES.md"),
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
fn files(at: &Path) -> Vec<String> {
    let (mut l, mut todo) = (Vec::new(), vec![at.to_path_buf()]);
    while let Some(d) = todo.pop() { for e in std::fs::read_dir(&d).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { todo.push(p); } else if let Ok(r) = p.strip_prefix(at) { l.push(r.to_string_lossy().replace('\\', "/")); } } }
    l.retain(|r| ours(r));
    // Those that start Northstar come last, each in one step: with them in place the rest can always be mended.
    l.sort_by_key(|r| (r == "gateway.ps1" || r.starts_with("northstar"), r.clone()));
    l
}

/* ---------------- in Northstar: get it, check it, hand it over ---------------- */
type No = (String, String);
fn no(why: &str, d: impl std::fmt::Display) -> No { (why.into(), d.to_string()) }
/// The sum of this file in SHA256SUMS.txt.
fn sum_of(text: &str, name: &str) -> Option<String> { text.lines().filter_map(|l| l.trim().split_once(char::is_whitespace)).find(|(_, n)| n.trim().trim_start_matches('*') == name).map(|(s, _)| s.to_ascii_lowercase()).filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())) }
async fn says(exe: &Path) -> Told<String> { let (ok, t) = projects::ask(exe, &["version"], Duration::from_secs(60)).await?; t.lines().find_map(|l| l.trim().strip_prefix("northstar ")).filter(|_| ok).map(str::to_string).ok_or_else(|| format!("it says: {t}")) }
pub fn busy(s: &Value) -> bool { let n = |k: &str| s.get(k).and_then(Value::as_f64).unwrap_or(0.0) > 0.0; n("busy") || n("answering") || s.get("clip").is_some_and(|c| !c.is_null()) }

/// `o`: None = back to the version before. Ok: this program is about to be ended. Err: nothing was changed.
pub async fn hand_over(door: &Arc<Door>, e: &Arc<Engines>, net: &Net, o: Option<&Offer>, stop: &CancellationToken) -> Result<(), No> {
    let root = door.settings.root.clone();
    let mut j = Map::new();
    let from = if let Some(o) = o {
        const NONE: &str = "This version can't be put in from here. The install line on its page does it, and keeps everything of yours.";
        let zip = o.files.iter().find(|f| f.name.ends_with(".pack")).ok_or_else(|| no(NONE, &o.page))?;
        let sums = o.files.iter().find(|f| f.name == "SHA256SUMS.txt").ok_or_else(|| no(NONE, &o.page))?;
        door.manage.updates.say(door, "northstar", "getting", "Fetching it");
        let get = dir(&root).join("get");
        let p = projects::of("northstar").ok_or_else(|| no("", ""))?;
        updates::fetch(door, net, p, sums, &get.join("sums.txt"), stop, (0, 0)).await?;
        let text = tokio::fs::read_to_string(get.join("sums.txt")).await.map_err(|x| no("What arrived can't be read. Nothing was changed.", x))?;
        const WRONG: &str = "What arrived is not the file that its makers put there, so it was thrown away. Nothing was changed.";
        let sum = sum_of(&text, &zip.name).ok_or_else(|| no(WRONG, format!("SHA256SUMS.txt has no {}", zip.name)))?;
        if !zip.sha.is_empty() && zip.sha != sum { return Err(no(WRONG, format!("{}: GitHub says {}, SHA256SUMS.txt {sum}", zip.name, zip.sha))); }
        updates::fetch(door, net, p, &Part { sha: sum, ..zip.clone() }, &get.join("northstar.zip"), stop, (0, zip.bytes)).await?;
        door.manage.updates.say(door, "northstar", "checking", "Checking it");
        let (to, z) = (fresh(&root), get.join("northstar.zip"));
        let there = tokio::task::spawn_blocking(move || {
            let _ = std::fs::remove_dir_all(&to);
            // <name>/desktop/... in the ZIP is Northstar's Engine folder. The rest of the repo isn't needed here.
            Zip::open(&z)?.unpack(&to, |n| n.split_once("/desktop/").map(|x| x.1.to_string()).filter(|r| ours(r)))?;
            for f in ["gateway.ps1".into(), "web/index.html".into(), projects::program("northstar")] { if !to.join(&f).is_file() { return Err(format!("it has no {f}")); } }
            Ok(to)
        }).await.map_err(|x| no("The update can't be unpacked. Nothing was changed.", x))?.map_err(|t| no("The update can't be used, so nothing was changed.", t))?;
        j.insert("to".into(), o.version.clone().into());
        there
    } else {
        let a = read(&kept(&root).join("about.json"));
        let there = kept(&root);
        // What the newer one has written can't be read by the one before.
        let places = door.settings.places().map_err(|t| no("It isn't clear where your data is. Nothing was changed.", t))?;
        if let (Some(then), Some(now)) = (a.get("store").and_then(Value::as_u64), data::store_version(&places)) && now as u64 > then { return Err(no("The version before can't read what this one has written, so it can't be put back any more.", format!("store {now}, before {then}"))); }
        j.insert("to".into(), word(&a, "version").into());
        j.insert("gone".into(), a.get("added").cloned().unwrap_or(json!([])));
        there
    };
    let expect = says(&from.join(projects::program("northstar"))).await.map_err(|t| no("This version doesn't start on this computer, so nothing was changed.", t))?;
    // Whatever is being made or answered comes to its end first.
    door.manage.updates.say(door, "northstar", "waiting", "Ready. It is put in as soon as nothing is being made or answered");
    let card = loop {
        let c = updates::card(door, e, "northstar", stop).await.map_err(|t| no("Nothing was changed, because the engine that is loaded could not be ended.", t))?;
        if !busy(&crate::engines::routes::status(door, e).await) { break c; }
        c.give_back().await;
        tokio::select! { () = tokio::time::sleep(Duration::from_secs(3)) => {} () = stop.cancelled() => return Err(no("", "")) }
    };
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
    if !going(root) { return; }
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
        let mut l = files(&from);
        if l.is_empty() { return Err(format!("{} is empty", from.display())); }
        let new = l.clone();
        l.push("DEPLOYED.txt".into());
        l.extend(list(&self.j, "gone").into_iter().filter(|r| ours(r)));
        let mut added = Vec::new();
        for r in &l { let f = self.root.join(r); if f.is_file() { place(&f, &to.join(r))?; } else { added.push(r.clone()); } }
        self.j.insert("files".into(), new.into());
        self.j.insert("added".into(), added.into());
        self.j.insert("store".into(), self.places.as_ref().and_then(data::store_version).map(|v| v as u64).into());
        Ok(())
    }
    fn put_in(&mut self) -> Told<()> {
        let from = PathBuf::from(word(&self.j, "dir"));
        self.step("placing")?;
        for (i, r) in list(&self.j, "files").iter().enumerate() { place(&from.join(r), &self.root.join(r))?; if i == 2 { point("own-half"); } }
        for r in list(&self.j, "gone") { if ours(&r) { let _ = std::fs::remove_file(self.root.join(r)); } }
        let t = platform::local(data::now());
        // gw\setup.ps1 Get-Version and Manage read this one.
        let note = format!("version {} ({})\r\ndeployed {:04}-{:02}-{:02} {:02}:{:02}:{:02} from Manage (update)\r\nbackup {}", word(&self.j, "to"), word(&self.j, "expect"), t.year, t.month, t.day, t.hour, t.minute, t.second, kept(&self.root).display());
        write_whole(&self.root.join("DEPLOYED.txt"), note.as_bytes()).map_err(|e| e.0)
    }
    /// Northstar as it was, and what it wrote into the store meanwhile only if the old one can read it.
    fn put_back(&mut self, why: &str) -> Told<()> {
        northstar(&self.root, false)?;
        let was = was(&self.root);
        for r in list(&self.j, "files").into_iter().chain(["DEPLOYED.txt".to_string()]).chain(list(&self.j, "gone")) { let f = was.join(&r); if f.is_file() { place(&f, &self.root.join(&r))?; } }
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
            let added: Vec<_> = list(&self.j, "added").into_iter().filter(|r| r != "DEPLOYED.txt").collect();
            write_whole(&was.join("about.json"), json!({ "version": word(&self.j, "from"), "says": word(&self.j, "says"), "added": added, "store": self.j.get("store") }).to_string().as_bytes()).map_err(|e| e.0)?;
            if kept.exists() { let old = dir(&self.root).join("northstar.old"); let _ = std::fs::remove_dir_all(&old); std::fs::rename(&kept, &old).map_err(|e| e.to_string())?; let _ = std::fs::remove_dir_all(&old); }
            std::fs::rename(&was, &kept).map_err(|e| e.to_string())?;
        }
        let _ = std::fs::remove_dir_all(fresh(&self.root));
        Ok(())
    }
    fn go(&mut self) {
        match word(&self.j, "step") {
            "placing" | "trying" => { if let Err(t) = self.put_back("The computer or Northstar was switched off during the update.") { self.over("failed", "The computer was switched off during the update, and the version from before could not be put back. Run Northstar's install line again: it keeps everything of yours.", &t); } return; }
            "good" => { let r = self.tidy(); self.over("done", "", &r.err().unwrap_or_default()); return; }
            "handed" => {}
            _ => return,
        }
        if let Err(t) = northstar(&self.root, false) { let _ = northstar(&self.root, true); clean(&self.root); return self.over("failed", "Northstar could not be stopped, so nothing was changed.", &t); }
        if let Err(t) = self.copy() { let _ = northstar(&self.root, true); clean(&self.root); return self.over("failed", "The version that is in use could not be kept, so nothing was changed.", &t); }
        let r = self.put_in().and_then(|()| self.step("trying")).and_then(|()| northstar(&self.root, true)).and_then(|()| well(&self.root, self.port, word(&self.j, "expect")));
        match r {
            Ok(()) => { let _ = self.step("good"); let r = self.tidy(); self.over("done", "", &r.err().unwrap_or_default()); }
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
    let Some(root) = of("--root").map(PathBuf::from) else { println!("usage: northstar update --root <Northstar's Engine folder> [--port 1240]. Northstar starts this itself: Manage > Updates"); return ExitCode::from(2) };
    log::start(&root);
    let Some(_one) = lock(&root) else { println!("an update is under way already"); return ExitCode::from(3) };
    if !going(&root) { println!("there is nothing to do: start updates in Manage"); return ExitCode::SUCCESS; }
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
    fn only_northstars_own_files_change() {
        for (f, is) in [("gateway.ps1", true), ("web/main.js", true), ("web/pic/x.png", true), ("gw/http.ps1", true), ("gw/tested-versions.json", true), ("tools/clip_run.py", true), ("audio/stt.py", true), ("config/models.example.json", true), ("VERSION", true),
            ("config/models.json", false), ("config/northstar.json", false), ("models/a.gguf", false), ("secrets/key.txt", false), ("tools/uv/uv.exe", false), ("audio/voices/me.wav", false), ("audio/voice/.venv/x.py", false), ("llama.cpp/llama-server.exe", false), ("Studio/a.png", false), ("logs/gateway.log", false), ("paths.json", false)] { assert_eq!(ours(f), is, "{f}"); }
    }
    #[test]
    fn everything_in_the_repos_desktop_folder_is_covered() {
        let at = Path::new("../desktop");
        let have = files(at);
        let mut todo = vec![at.to_path_buf()];
        while let Some(d) = todo.pop() { for e in std::fs::read_dir(d).unwrap() { let p = e.unwrap().path(); if p.is_dir() { todo.push(p); } else { let r = p.strip_prefix(at).unwrap().to_string_lossy().replace('\\', "/"); assert!(have.contains(&r), "an update would leave {r} as it was: add it to `ours`"); } } }
        assert_eq!(have.last().map(String::as_str), Some("gateway.ps1"), "last, and northstar.exe after it when it is there");
    }
    #[test]
    fn the_checksum_of_the_right_file() {
        let (a, b) = ("a".repeat(64), "b".repeat(64));
        let t = format!("{a}  other.zip\n{b} *northstar-update-v1.0.0.pack\nshort  x.zip\n");
        assert_eq!((sum_of(&t, "northstar-update-v1.0.0.pack"), sum_of(&t, "x.zip"), sum_of(&t, "northstar-update-v1.0.1.pack")), (Some(b), None, None));
    }
}
