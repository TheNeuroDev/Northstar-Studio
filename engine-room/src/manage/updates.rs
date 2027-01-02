//! Updates: check, list, one by one or all. Each update keeps the version before, is really tried, and goes back by itself when it doesn't
//! work here (swap.rs moves the folders, projects.rs says what there is, renew.rs is Northstar itself).
//!   GET  updates   what is here and what there is, as it was at the last look. Never goes online
//!   POST updates   { do: "check" | "update" {key, version} | "all" | "back" {key} | "stop" {key} | "auto" {on} }
//! Goes online only for "check", for what an update fetches, and once a day while "Check for updates by itself" is on.
use super::{Ask, Said, no, projects::{self, Found, How, Offer, Project, Tested}, renew, signed, swap::{self, Place, Swap, point}, unzip::Zip};
use crate::{Door, data::{chats::write_whole, now}, engines::{Engines, Need, Stage, keeper::{By, FreeSay, Msg, UPDATE, UseSay}, run, spec}, fetch::net::Net, log, platform};
use serde_json::{Map, Value, json};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::{Arc, LazyLock, Mutex}, time::{Duration, Instant}};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

const DAY: i64 = 86_400_000;
/// So much of what happened is kept.
const HISTORY: usize = 20;
#[derive(Clone, Debug, PartialEq, Eq)]
enum Do { Update(Box<Offer>), Back }
#[derive(Clone)]
struct Item { p: &'static Project, what: Do, state: &'static str, text: String, done: u64, total: u64, why: String, details: String, stop: CancellationToken }
impl Item {
    fn write(&self) -> Value { json!({ "key": self.p.key, "back": self.what == Do::Back, "state": self.state, "text": self.text, "done": self.done, "total": self.total, "why": self.why, "details": self.details }) }
    fn over(&self) -> bool { matches!(self.state, "done" | "back" | "failed" | "stopped") }
}
#[derive(Default)]
struct Run { on: Vec<Item>, checking: bool, works: bool }
#[derive(Default)]
pub struct Updates { run: Mutex<Run>, /// What each part said its version is, and the file it said that of.
    said: Mutex<HashMap<&'static str, (String, String)>>, told: Mutex<Option<Instant>> }

/* ---------------- what is kept ---------------- */
/// manage\updates.json: { auto, checked, tried, trouble, found, list, history }. One for each Northstar, and not in `Updates`: the network
/// mode turns the daily look off and on too, and knows only the folder.
static KEPT: LazyLock<Mutex<HashMap<PathBuf, Map<String, Value>>>> = LazyLock::new(Mutex::default);
fn kept<T>(root: &Path, f: impl FnOnce(&mut Map<String, Value>) -> T) -> T {
    let mut k = KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    f(k.entry(root.to_path_buf()).or_insert_with(|| read(&file(root, "updates.json"))))
}
/// "Automatic checks": once a day, by itself.
pub fn auto(root: &Path) -> bool { kept(root, |m| m.get("auto") == Some(&Value::Bool(true))) }
pub fn set_auto(root: &Path, on: bool) -> Result<(), String> {
    kept(root, |m| { let was = m.insert("auto".into(), on.into()); write_whole(&file(root, "updates.json"), Value::Object(m.clone()).to_string().as_bytes()).map_err(|e| { match was { Some(w) => m.insert("auto".into(), w), None => m.remove("auto") }; e.to_string() }) })
}
fn file(root: &Path, name: &str) -> PathBuf { swap::dir(root).join(name) }
fn read(p: &Path) -> Map<String, Value> { std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
fn save(p: &Path, m: &Map<String, Value>) { if let Err(e) = write_whole(p, Value::Object(m.clone()).to_string().as_bytes()) { log::line(&format!("the updates: {e}")); } }
/// This version was tried here and didn't work (not: it was cut off). Update All and the dot leave it out, and it can still be tried by hand.
fn was_bad(m: &Map<String, Value>, key: &str, version: &str) -> bool { m.get("history").and_then(Value::as_array).into_iter().flatten().any(|h| { let t = |k: &str| h.get(k).and_then(Value::as_str).unwrap_or_default(); t("key") == key && t("to") == version && t("how") == "back" && !t("details").is_empty() }) }
impl Updates {
    fn keep<T>(&self, root: &Path, f: impl FnOnce(&mut Map<String, Value>) -> T) -> T { kept(root, |m| { let r = f(m); save(&file(root, "updates.json"), m); r }) }
    fn run<T>(&self, f: impl FnOnce(&mut Run) -> T) -> T { f(&mut self.run.lock().unwrap_or_else(std::sync::PoisonError::into_inner)) }
    fn found(&self, root: &Path, key: &str) -> Found { kept(root, |m| m.get("found").and_then(|f| f.get(key)).map(Found::read).unwrap_or_default()) }
    /// For the quiet dot: tested versions that are there to be had. An untested one of a project that brings out several a day would never let it go out.
    /// Northstar's own counts while it is newer than this one, also when only the install line can put it in.
    pub fn news(&self, root: &Path) -> usize {
        let here = format!("v{}", crate::VERSION);
        kept(root, |m| m.get("found").and_then(Value::as_object).into_iter().flatten().filter(|(k, f)| {
            let (f, own) = (Found::read(f), *k == "northstar");
            if own && signed::keys().is_empty() { return projects::newer(&f.newest, &here); }
            f.offers.iter().any(|o| o.tested && !was_bad(m, k, &o.version) && (!own || projects::newer(&o.version, &here)))
        }).count())
    }
    /// For renew.rs.
    pub fn say(&self, door: &Door, key: &str, s: &'static str, text: &str) { state(door, key, s, text); }
    fn past(&self, root: &Path, key: &str, (from, to): (&str, &str), how: &str, (why, details): (&str, &str)) {
        log::line(&format!("update of {key} from {from} to {to}: {how} {why} {details}"));
        self.keep(root, |m| {
            let mut l = m.get("history").and_then(Value::as_array).cloned().unwrap_or_default();
            l.insert(0, json!({ "key": key, "from": from, "to": to, "how": how, "why": why, "details": details.chars().take(4000).collect::<String>(), "at": now() }));
            l.truncate(HISTORY);
            m.insert("history".into(), l.into());
        });
    }
}
/// What the pages hear: `on` = what goes on (empty: nothing), `news` for the dot.
fn tell(door: &Door, at_once: bool) {
    let u = &door.manage.updates;
    if let Ok(mut t) = u.told.lock() { if !at_once && t.is_some_and(|t| t.elapsed() < Duration::from_millis(250)) { return; } *t = Some(Instant::now()); }
    let (on, checking) = u.run(|r| (r.on.iter().map(Item::write).collect::<Vec<_>>(), r.checking));
    door.manage.works(&door.live, "updates", json!({ "on": on, "checking": checking, "news": u.news(&door.settings.root) }));
}
fn set(door: &Door, key: &str, f: impl FnOnce(&mut Item)) {
    let changed = door.manage.updates.run(|r| r.on.iter_mut().find(|i| i.p.key == key && !i.over()).is_some_and(|i| { let was = i.state; f(i); i.state != was }));
    tell(door, changed);
}
fn state(door: &Door, key: &str, s: &'static str, text: &str) { set(door, key, |i| { i.state = s; i.text = text.into(); i.done = 0; i.total = 0; }); }

/* ---------------- what is here ---------------- */
fn marks(root: &Path) -> Map<String, Value> { read(&file(root, "versions.json")) }
fn word(m: &Map<String, Value>, key: &str, what: &str) -> String { m.get(key).and_then(|v| v.get(what)).and_then(Value::as_str).unwrap_or_default().into() }
fn mark(root: &Path, card: &crate::engines::card::Card, p: &Project, version: &str, before: &str) {
    let mut m = marks(root);
    m.insert(p.key.into(), json!({ "version": version, "before": before, "of": projects::probe(root, card, p).map(|f| projects::stamp(&f)), "at": now() }));
    save(&file(root, "versions.json"), &m);
}
/// None: not on this computer. "": here, and nobody knows which one.
async fn version(door: &Door, e: &Engines, p: &'static Project) -> Option<String> {
    let root = &door.settings.root;
    let stamp = projects::stamp(&projects::probe(root, &e.card, p)?);
    if let Ok(s) = door.manage.updates.said.lock() && let Some((at, v)) = s.get(p.key) && *at == stamp { return Some(v.clone()); }
    // While its folder changes, nothing that it says is kept.
    let busy = door.manage.updates.run(|r| r.on.iter().any(|i| i.p.key == p.key && !i.over()));
    let mut v = projects::says(root, &e.card, p).await;
    if v.is_empty() || p.key == "music" { let m = marks(root); if word(&m, p.key, "of") == stamp { v = word(&m, p.key, "version"); } }
    if !busy && let Ok(mut s) = door.manage.updates.said.lock() { s.insert(p.key, (stamp, v.clone())); }
    Some(v)
}
async fn here(door: &Door, e: &Engines) -> Vec<(&'static Project, String)> { let mut l = Vec::new(); for p in &projects::ALL { if let Some(v) = version(door, e, p).await { l.push((p, v)); } } l }
/// The version before is still there.
fn before(root: &Path, card: &crate::engines::card::Card, p: &Project) -> bool { if p.how == How::Own { renew::before(root).is_some() } else { places(root, card, p, None).is_some_and(|l| !l.is_empty() && l.iter().all(|x| root.join(format!("{}.before", x.at)).is_dir())) } }

async fn list(door: &Arc<Door>, e: &Engines) -> Value {
    let root = &door.settings.root;
    let l = here(door, e).await;
    let u = &door.manage.updates;
    let (marks, kept) = (marks(root), kept(root, |m| m.clone()));
    let tested = Tested { ours: Tested::shipped(root), newest: kept.get("list").cloned().unwrap_or_default() };
    let items: Vec<Value> = l.into_iter().map(|(p, now)| {
        let mut f = u.found(root, p.key);
        let newer = !now.is_empty() && projects::newer(&f.newest, &now);
        // Found by a Northstar that knew another way.
        let line = p.how == How::Own && signed::keys().is_empty();
        if line { f.offers.clear(); }
        // What is offered was worked out at the last look. Meanwhile it may be here.
        let offers: Vec<Value> = f.offers.iter().filter(|o| now.is_empty() || projects::newer(&o.version, &now)).map(|o| json!({ "version": o.version, "tested": o.tested, "page": o.page, "date": o.date, "bytes": o.bytes(), "bad": was_bad(&kept, p.key, &o.version) })).collect();
        let hold = match p.how { How::Shown => "Updated together with Northstar, because the agent's sandbox is tested with one exact version.".into(), How::Own => if line && newer { signed::by_line(&f.newest) } else { String::new() }, _ => tested.hold(p.key) };
        json!({ "key": p.key, "name": p.name, "by": p.by, "page": format!("https://github.com/{}", p.repo), "now": now, "offers": offers, "newest": f.newest, "newer": newer, "hold": hold, "trouble": f.trouble,
            "before": if before(root, &e.card, p) { if p.how == How::Own { renew::before(root).unwrap_or_default() } else { let b = word(&marks, p.key, "before"); if b.is_empty() { "?".into() } else { b } } } else { String::new() } })
    }).collect();
    let (on, checking) = u.run(|r| (r.on.iter().map(Item::write).collect::<Vec<_>>(), r.checking));
    let get = |k: &str| kept.get(k).cloned().unwrap_or(Value::Null);
    json!({ "items": items, "on": on, "checking": checking, "news": u.news(root), "auto": get("auto") == json!(true), "checked": get("checked"), "trouble": kept.get("trouble").cloned().unwrap_or(json!("")), "history": kept.get("history").cloned().unwrap_or(json!([])) })
}

/* ---------------- the page's questions ---------------- */
pub async fn answer(door: &Arc<Door>, a: &Ask<'_>) -> Said {
    if a.path != "updates" { return Err(no(404, "not found")); }
    let (Some(e), Some(f)) = (&door.engines, &door.fetch) else { return Err(no(404, "not found")) };
    let root = &door.settings.root;
    let u = &door.manage.updates;
    if !a.post { return Ok(list(door, e).await); }
    let one = || projects::of(a.text("key")).ok_or_else(|| no(400, "Which one?"));
    match a.text("do") {
        "check" => { if start_check(door) { let (d, e, n) = (door.clone(), e.clone(), f.net.clone()); tokio::spawn(async move { check(&d, &e, &n).await; }); } }
        "auto" => { let on = a.yes("on"); set_auto(root, on).and_then(|()| crate::network::touched(root, "updates")).map_err(|_| no(500, "The setting could not be saved."))?; }
        "update" => {
            let p = one()?;
            if p.how == How::Own && signed::keys().is_empty() { return Err(no(409, signed::by_line(""))); }
            let l = u.found(root, p.key).offers;
            let o = match a.text("version") { "" => l.first(), v => l.iter().find(|o| o.version == v) }.cloned().ok_or_else(|| no(409, "That version is no longer available. Check for updates first."))?;
            add(door, p, Do::Update(Box::new(o)))?;
        }
        "all" => { let mut n = 0; for p in &projects::ALL { if let Some(o) = u.found(root, p.key).offers.into_iter().find(|o| o.tested && !kept(root, |m| was_bad(m, p.key, &o.version))) && add(door, p, Do::Update(Box::new(o))).is_ok() { n += 1; } } if n == 0 { return Err(no(409, "No updates are available.")); } }
        "back" => { let p = one()?; if !before(root, &e.card, p) { return Err(no(409, "The previous version is no longer available.")); } add(door, p, Do::Back)?; }
        "stop" => {
            let k = one()?.key;
            let was = u.run(|r| r.on.iter().find(|i| i.p.key == k && !i.over()).map(|i| { if matches!(i.state, "waiting" | "getting") { i.stop.cancel(); } i.stop.is_cancelled() }));
            match was { Some(true) => {} Some(false) => return Err(no(409, "The installation can't be interrupted. If it fails, the previous version is restored automatically.")), None => return Err(no(409, "It has already finished.")) }
        }
        _ => return Err(no(400, "check, update, all, back, stop or auto?")),
    }
    Ok(list(door, e).await)
}
fn add(door: &Arc<Door>, p: &'static Project, what: Do) -> Result<(), super::No> {
    if p.how == How::Shown { return Err(no(409, "This component is updated together with Northstar.")); }
    if !cfg!(windows) && !cfg!(debug_assertions) { return Err(no(409, "Updates from here are not available on Mac yet.")); }
    let start = door.manage.updates.run(|r| {
        if r.on.iter().any(|i| i.p.key == p.key && !i.over()) { return Err(no(409, "This component is already being updated.")); }
        if !r.works { r.on.clear(); }
        r.on.retain(|i| i.p.key != p.key);
        r.on.push(Item { p, what, state: "waiting", text: "Queued".into(), done: 0, total: 0, why: String::new(), details: String::new(), stop: CancellationToken::new() });
        Ok(!std::mem::replace(&mut r.works, true))
    })?;
    tell(door, true);
    if start { let d = door.clone(); tokio::spawn(async move { work(&d).await; }); }
    Ok(())
}
fn start_check(door: &Door) -> bool { let y = door.manage.updates.run(|r| !std::mem::replace(&mut r.checking, true)); if y { tell(door, true); } y }
async fn check(door: &Arc<Door>, e: &Engines, net: &Net) {
    let root = &door.settings.root;
    let l = here(door, e).await;
    let (tested, found, trouble) = projects::look(net, root, &e.card, &l).await;
    let reached = found.values().any(|f| f.get("trouble").and_then(Value::as_str) == Some(""));
    let u = &door.manage.updates;
    u.keep(root, |m| {
        // What could not be asked now keeps what was known.
        let mut all = m.get("found").and_then(Value::as_object).cloned().unwrap_or_default();
        for (k, v) in found { let f = Found::read(&v); if f.trouble.is_empty() { all.insert(k, v); } else { let was = all.get(&k).map(Found::read).unwrap_or_default(); all.insert(k, Found { trouble: f.trouble, ..was }.write()); } }
        all.retain(|k, _| l.iter().any(|(p, _)| p.key == k));
        m.insert("found".into(), all.into());
        if tested.newest.is_object() { m.insert("list".into(), tested.newest); }
        if reached { m.insert("checked".into(), now().into()); }
        m.insert("tried".into(), now().into());
        m.insert("trouble".into(), trouble.into());
    });
    u.run(|r| r.checking = false);
    tell(door, true);
}

/* ---------------- one after the other ---------------- */
enum End { Done, /// The version before is back: why, and the raw words.
    Back(String, String), /// Nothing was changed.
    Failed(String, String), Stopped }
type Way<T> = Result<T, End>;
fn failed(why: &str, details: impl std::fmt::Display) -> End { End::Failed(why.into(), details.to_string()) }
/// Northstar last: it restarts everything, and what was still to do would be lost.
async fn work(door: &Arc<Door>) {
    let _awake = platform::Awake::new("Northstar is updating");
    let u = &door.manage.updates;
    let root = &door.settings.root;
    let (Some(e), Some(f)) = (&door.engines, &door.fetch) else { return };
    loop {
        let next = u.run(|r| { let n = r.on.iter().filter(|i| !i.over()).min_by_key(|i| i.p.how == How::Own).cloned(); if n.is_none() { r.works = false; } n });
        let Some(i) = next else { break };
        let key = i.p.key;
        let from = version(door, e, i.p).await.unwrap_or_default();
        let to = match &i.what { Do::Update(o) => o.version.clone(), Do::Back => if i.p.how == How::Own { renew::before(root).unwrap_or_default() } else { word(&marks(root), key, "before") } };
        let r = if i.stop.is_cancelled() { Err(End::Stopped) } else {
            match (&i.p.how, &i.what) {
                (How::Own, w) => renew::hand_over(door, e, &f.net, if let Do::Update(o) = w { Some(o) } else { None }, &i.stop).await.map_err(|(why, d)| if i.stop.is_cancelled() { End::Stopped } else { End::Failed(why, d) }),
                (How::Python { .. } | How::Program { .. }, w) => change(door, (e, &f.net), i.p, w, (&from, &to), &i.stop).await,
                (How::Shown, _) => Err(failed("This component is updated together with Northstar.", "")),
            }
        };
        let end = match r { Ok(()) => End::Done, Err(e) => e };
        if i.p.how == How::Own && matches!(end, End::Done) { return; } // handed over: this program is ended in a moment, and the next one tells how it went
        let (s, why, details) = match end { End::Done => ("done", String::new(), String::new()), End::Back(w, d) => ("back", w, d), End::Failed(w, d) => ("failed", w, d), End::Stopped => ("stopped", String::new(), String::new()) };
        if let Ok(mut l) = u.said.lock() { l.remove(key); }
        let proof = if s == "done" && i.what != Do::Back { proof(i.p) } else { &details };
        if s != "stopped" { u.past(root, key, (&from, &to), s, (&why, proof)); }
        if s == "done" { u.keep(root, |m| if let Some(f) = m.get_mut("found").and_then(Value::as_object_mut) && let Some(v) = f.get(key) { let mut n = Found::read(v); if i.what == Do::Back { n.offers.retain(|o| projects::newer(&o.version, &to)); } else { n.offers.retain(|o| o.version != to && projects::newer(&o.version, &to)); } f.insert(key.into(), n.write()); }); }
        let of = root.join("manage").join("get");
        let _ = tokio::task::spawn_blocking(move || std::fs::remove_dir_all(of)).await;
        set(door, key, |i| { i.state = s; i.text = String::new(); i.why = why; i.details = details; });
    }
    tell(door, true);
}

/// What it was checked with before it was tried. Only Northstar itself is signed by who made it (signed.rs); the rest says so in its details.
fn proof(p: &Project) -> &'static str {
    match p.how {
        How::Program { .. } => "Verified against the checksum published on GitHub. This confirms an intact download, not its author; no verifiable signature is available.",
        How::Python { dist: "", .. } => "Source downloaded from GitHub over HTTPS. No checksum or signature is available to verify it.",
        How::Python { .. } => "Downloaded from pypi.org over HTTPS. No checksum or signature is available to verify it.",
        _ => "",
    }
}

/* ---------------- fetching ---------------- */
/// One file, with its checksum where there is one (see `proof`).
pub async fn fetch(door: &Door, net: &Net, p: &Project, f: &projects::Part, to: &Path, stop: &CancellationToken, (before, total): (u64, u64)) -> Result<(), (String, String)> {
    let why = format!("Update of {}", p.name);
    let e = |x: std::io::Error| ("Not enough disk space for the update, or its folder is not writable.".to_string(), format!("{}: {x}", to.display()));
    if let Some(d) = to.parent() { tokio::fs::create_dir_all(d).await.map_err(e)?; }
    let net_no = |f: crate::fetch::net::Fail| (projects::sentence(&f), String::new());
    let mut o = tokio::select! { o = net.open(&f.url, None, &why) => o.map_err(net_no)?, () = stop.cancelled() => return Err((String::new(), String::new())) };
    let mut out = tokio::fs::File::create(to).await.map_err(e)?;
    let (mut sum, mut had) = (<sha2::Sha256 as sha2::Digest>::new(), 0u64);
    loop {
        let b = tokio::select! { b = tokio::time::timeout(Duration::from_secs(60), o.body.chunk()) => b, () = stop.cancelled() => return Err((String::new(), String::new())) };
        match b {
            Ok(Ok(Some(b))) => { had += b.len() as u64; if had > if f.bytes > 0 { f.bytes } else { 2 << 30 } { return Err(("The download exceeds its expected size and was discarded. Nothing was changed.".into(), format!("{}: more than {} bytes", f.name, f.bytes))); } sha2::Digest::update(&mut sum, &b); out.write_all(&b).await.map_err(e)?; set(door, p.key, |i| { i.done = before + had; i.total = total; }); }
            Ok(Ok(None)) => break,
            Ok(Err(x)) => return Err(("The connection was lost during the download. Nothing was changed. Try again.".into(), crate::fetch::net::chain(&x))),
            Err(_) => return Err(("The download stalled. Nothing was changed. Try again.".into(), String::new())),
        }
    }
    out.sync_all().await.map_err(e)?;
    let got: String = sha2::Digest::finalize(sum).iter().map(|b| format!("{b:02x}")).collect();
    if !f.sha.is_empty() && got != f.sha { return Err(("The downloaded file does not match the published one and was discarded. Nothing was changed.".into(), format!("{}: {got} instead of {} ({had} bytes)", f.name, f.sha))); }
    Ok(())
}
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> { tokio::task::spawn_blocking(f).await.map_err(|e| e.to_string())? }

/* ---------------- the graphics card ---------------- */
/// Nobody else starts anything on the card meanwhile. What was loaded is loaded again afterwards.
pub struct Card { e: Arc<Engines>, was: Option<Need>, stopped: bool }
/// Waits until nothing is made or answered. What runs is never cut off.
pub async fn card(door: &Door, e: &Arc<Engines>, key: &str, stop: &CancellationToken) -> Result<Card, String> {
    let begun = Instant::now();
    loop {
        if stop.is_cancelled() { return Err(String::new()); }
        let s = e.now();
        if s.working.is_none() && s.to.is_none() && s.holds.is_empty() && !e.talks.busy(None) && e.hold(UPDATE.into(), None).await {
            let c = Card { e: e.clone(), was: s.loaded.clone(), stopped: s.stopped };
            // An answer that began in this very moment goes on: then it waits for that.
            if e.free(false, Some(UPDATE.into())).await != FreeSay::Busy {
                let end = Instant::now() + Duration::from_secs(120);
                while e.now().stage != Stage::Off { if Instant::now() > end { c.give_back().await; return Err("The engine that is loaded does not end.".into()); } tokio::time::sleep(Duration::from_millis(50)).await; }
                e.speech_off().await;
                return Ok(c);
            }
            e.send(Msg::Release(UPDATE.into()));
        }
        if begun.elapsed() > Duration::from_secs(1) { state(door, key, "waiting", "Waiting for running jobs to finish"); }
        tokio::select! { () = tokio::time::sleep(Duration::from_millis(500)) => {} () = stop.cancelled() => {} }
    }
}
impl Card {
    /// Loads this one, as a press in the page would.
    async fn load(&self, n: Need) -> Result<(), String> {
        let end = Instant::now() + Duration::from_secs(30 * 60);
        let mut again = false;
        while Instant::now() < end {
            match self.e.want(n.clone(), false, By::program(UPDATE).again(again)).await { UseSay::Ready => return Ok(()), UseSay::No(t) => return Err(t), _ => {} }
            again = true;
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        Err("It did not get ready.".into())
    }
    async fn off(&self) { let _ = self.e.free(false, Some(UPDATE.into())).await; let end = Instant::now() + Duration::from_secs(120); while self.e.now().stage != Stage::Off && Instant::now() < end { tokio::time::sleep(Duration::from_millis(50)).await; } }
    pub async fn give_back(self) {
        if self.was.is_none() || self.e.now().loaded != self.was { self.off().await; }
        self.e.send(Msg::Release(UPDATE.into()));
        if let Some(n) = self.was.clone() { let _ = self.e.want(n, false, By::person("")).await; } else if self.stopped { let _ = self.e.free(false, None).await; }
    }
}

/* ---------------- one part ---------------- */
/// The folders that change, and what goes along. `new`: the version whose folder lies ready.
fn places(root: &Path, card: &crate::engines::card::Card, p: &Project, new: Option<&str>) -> Option<Vec<Place>> {
    let one = |at: &str, n: Option<&str>, carry: &[&str]| Place { at: at.into(), new: n.map(|v| format!("{at}.new-{v}")), carry: carry.iter().map(|c| (*c).to_string()).collect() };
    Some(match p.how {
        How::Program { folder, .. } => vec![one(&projects::folder(root, card, folder).strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/"), new, &[])],
        How::Python { .. } if p.key == "music" => vec![one("audio/ace-step", new, &["checkpoints"])], // the models are inside
        How::Python { .. } if p.key == "clip" => vec![one("clip/.venv", None, &[]), one("clip/src", None, &[])],
        How::Python { venv, .. } => vec![one(venv, None, &[])],
        _ => return None,
    })
}
async fn change(door: &Arc<Door>, (e, net): (&Arc<Engines>, &Net), p: &'static Project, what: &Do, (from, to): (&str, &str), stop: &CancellationToken) -> Way<()> {
    let root = door.settings.root.clone();
    let key = p.key;
    let python = matches!(p.how, How::Python { .. });
    let ends = |(why, d): (String, String)| if stop.is_cancelled() { End::Stopped } else { End::Failed(why, d) };
    let mut l = match what {
        Do::Back => { let mut l = places(&root, &e.card, p, None).unwrap_or_default(); for x in &mut l { x.new = Some(format!("{}.before", x.at)); } l }
        Do::Update(o) => {
            if !projects::plain(&o.version) { return Err(failed("The name of that version is not supported.", &o.version)); }
            let l = places(&root, &e.card, p, Some(&o.version)).unwrap_or_default();
            state(door, key, "getting", "Downloading");
            if python { get_python(door, net, p, o, stop).await } else { get_program(door, net, p, o, &l, stop).await }.map_err(ends)?;
            l
        }
    };
    if l.is_empty() { return Err(failed("This component can't be updated from here.", "")); }
    // Was there something to try it with before? If not even the old one could load a model, that says nothing about the new one.
    let tries = tried_with(&root, e, p);
    state(door, key, "waiting", "Ready. Installs when running jobs finish");
    let card = card(door, e, key, stop).await.map_err(|t| if stop.is_cancelled() { End::Stopped } else { failed("The loaded engine could not be stopped. Nothing was changed.", t) })?;
    state(door, key, "trying", "Installing");
    if let Do::Update(_) = what { for x in &mut l { if x.new.as_ref().is_some_and(|n| !root.join(n).is_dir()) { x.new = None; } } }
    let s = Swap::new(key, from, to, l);
    let (r, mut s) = { let (r, mut s) = (root.clone(), s); tokio::task::spawn_blocking(move || { let g = s.go(&r); (g, s) }).await.unwrap_or_else(|x| (Err(x.to_string()), Swap::new(key, from, to, Vec::new()))) };
    if let Err(t) = r { card.give_back().await; return Err(failed("The folder is in use by another program. Nothing was changed. Close that program or restart the PC, then try again.", t)); }
    let good = async {
        if python { if let Do::Update(o) = what { put_python(door, p, o).await?; } let r = root.clone(); s = { let mut s = s.clone(); blocking(move || { s.carry(&r)?; Ok(s) }).await? }; }
        state(door, key, "trying", "Testing");
        works(door, e, p, what, to, tries.as_ref(), &card).await
    }.await;
    point("tried");
    let bad = good.err();
    if bad.is_some() { state(door, key, "trying", "The new version failed on this PC. Restoring the previous one"); card.off().await; } // nothing of it may run while its folder moves
    let r = { let (r, bad) = (root.clone(), bad.is_some()); blocking(move || if bad { s.back(&r) } else { s.keep(&r) }).await };
    if let Ok(mut l) = door.manage.updates.said.lock() { l.remove(key); }
    let r = match (bad, r) {
        (None, r) => { if let Err(t) = r { log::line(&format!("tidying up after the update of {key}: {t}")); } mark(&root, &e.card, p, to, from); Ok(()) }
        (Some(t), Ok(())) => Err(End::Back("The new version failed on this PC. The previous one was restored.".into(), t)),
        (Some(t), Err(b)) => Err(failed("The new version failed on this PC, and the previous one could not be restored yet. Restart Northstar to complete the restore.", format!("{t}\n{b}"))),
    };
    card.give_back().await;
    r
}
/// The model that is loaded to see that it works. None: there is none to try it with.
fn tried_with(root: &Path, e: &Engines, p: &Project) -> Option<Need> {
    let has = |f: &str| root.join("config").join(f).is_file();
    let ok = |n: Need| spec::of(root, &e.card, &n).is_ok().then_some(n);
    match p.key {
        // Only a Chat or Code model that runs on this very program says something about it.
        "llm" => { let dir = projects::folder(root, &e.card, "llama.cpp"); [("chat", Need::Chat), ("code", Need::Code)].into_iter().filter(|(r, _)| spec::model(root, &e.card, r).is_ok_and(|m| m.server.starts_with(&dir))).find_map(|(_, n)| ok(n)) }
        "image" => { let now = e.now().loaded.clone().filter(|n| matches!(n, Need::Image(p) if !p.is_empty())); let m = spec::Models::read(root).ok()?; now.into_iter().chain(m.names().into_iter().map(Need::Image)).filter(|n| matches!(n, Need::Image(p) if m.load(root, p).is_ok())).find_map(ok) }
        "voice" if has("voice.json") => ok(Need::Voice),
        "music" if has("music.json") => ok(Need::Music),
        _ => None,
    }
}
/// Is it what it should be, does it start, and does it load a model?
async fn works(door: &Door, e: &Arc<Engines>, p: &'static Project, what: &Do, to: &str, tries: Option<&Need>, card: &Card) -> Result<(), String> {
    let root = &door.settings.root;
    projects::probe(root, &e.card, p).ok_or("The program is missing after the update.")?;
    if let How::Python { venv, .. } = p.how {
        let py = root.join(venv).join(platform::PYTHON);
        let import = match p.key { "voice" => "import torch, chatterbox", "speech" => "import sherpa_onnx, soundfile", "music" => "import torch, acestep", "clip" => "import autoclip, faster_whisper", _ => "import cadquery" };
        let (ok, said) = projects::ask(&py, &["-c", import], Duration::from_secs(300)).await?;
        if !ok { return Err(said); }
        let now = projects::says(root, &e.card, p).await;
        if matches!(what, Do::Update(_)) && p.key != "music" && now.trim_start_matches('v') != to.trim_start_matches('v') { return Err(format!("{to} was asked for, and {now} is there")); }
        if p.key == "speech" { let mut s = spec::speech(root)?; s.env.extend(spec::shared(root)); let r = run::start(&s, &e.http, &CancellationToken::new()).await?; return r.stop().await; }
    } else { quick(p, projects::probe(root, &e.card, p).as_deref().unwrap_or(root)).await?; }
    if let Some(n) = tries { card.load(n.clone()).await?; }
    Ok(())
}
/// Does it start at all?
async fn quick(p: &Project, exe: &Path) -> Result<(), String> { let (ok, said) = projects::ask(exe, &[if p.key == "llm" { "--version" } else { "--help" }], Duration::from_secs(120)).await?; if ok { Ok(()) } else { Err(format!("{}: {}", exe.display(), if said.is_empty() { "it ended at once and didn't say why" } else { &said })) } }

async fn get_program(door: &Arc<Door>, net: &Net, p: &'static Project, o: &Offer, l: &[Place], stop: &CancellationToken) -> Result<(), (String, String)> {
    let root = door.settings.root.clone();
    let How::Program { exe, .. } = p.how else { return Err((String::new(), String::new())) };
    if o.files.is_empty() || o.files.iter().any(|f| f.sha.is_empty()) { return Err(("No checksum is published for this version, so it was not installed. Nothing was changed.".into(), o.page.clone())); }
    let total = o.bytes();
    if let Some((_, free)) = platform::space(&root) && free < total.saturating_mul(4) { return Err((format!("Not enough disk space: {} GB required.", total.saturating_mul(4).div_ceil(1_000_000_000)), String::new())); }
    let get = root.join("manage").join("get");
    let (mut had, mut zips) = (0, Vec::new());
    for (i, f) in o.files.iter().enumerate() { let to = get.join(format!("{}-{i}.zip", p.key)); fetch(door, net, p, f, &to, stop, (had, total)).await?; had += f.bytes; zips.push(to); }
    state(door, p.key, "checking", "Verifying");
    let Some(new) = l.first().and_then(|x| x.new.as_ref()).map(|n| root.join(n)) else { return Err((String::new(), String::new())) }; // it is emptied first: never the Engine folder itself
    let (n, name) = (new.clone(), projects::program(exe));
    blocking(move || {
        let _ = std::fs::remove_dir_all(&n);
        for (i, z) in zips.iter().enumerate() {
            let mut z = Zip::open(z)?;
            // The program with everything that lies beside it. Of the second one only the files that it needs (DLLs), wherever they lie.
            if i == 0 { let at = z.list.iter().map(|e| e.name.clone()).filter(|e| e.rsplit('/').next() == Some(&name)).min_by_key(String::len).ok_or_else(|| format!("there is no {name} in it"))?; let dir = at.strip_suffix(&name).unwrap_or_default().to_string(); z.unpack(&n, |e| e.strip_prefix(&dir).map(str::to_string))?; }
            else { let had = n.clone(); z.unpack(&n, |e| e.rsplit('/').next().filter(|f| f.to_ascii_lowercase().ends_with(".dll") && !had.join(f).exists()).map(str::to_string))?; }
        }
        Ok(())
    }).await.map_err(|t| ("The update could not be unpacked. Nothing was changed.".to_string(), t))?;
    if let Err(t) = quick(p, &new.join(projects::program(exe))).await { let _ = blocking(move || swap::clear(&new).map_err(|e| e.to_string())).await; return Err(("This version does not start on this PC. Nothing was changed.".into(), t)); }
    Ok(())
}

/* ---------------- Python ---------------- */
/// tools\update-part.ps1 -Do fetch: everything it will need, while the part still works. -Do install: the usual set-up, in the place that is free then.
async fn script(door: &Door, p: &Project, o: &Offer, what: &str, stop: &CancellationToken) -> Result<(), String> {
    let root = &door.settings.root;
    // The set-up scripts and uv go online by themselves: that stands in the log of connections too.
    if let Some(d) = door.data.clone() { let why = format!("Update of {}", p.name); let hosts: &[&str] = match p.key { "voice" | "speech" | "music" => &["pypi.org", "files.pythonhosted.org", "download.pytorch.org"], "clip" => &["codeload.github.com", "pypi.org", "files.pythonhosted.org"], _ => &["pypi.org", "files.pythonhosted.org"] }; let _ = tokio::task::spawn_blocking(move || for h in hosts { let _ = d.add_connection(h, &why); }).await; }
    let mut c = match std::env::var("NORTHSTAR_TEST_PART") { Ok(t) if cfg!(debug_assertions) => tokio::process::Command::new(t), _ => { let mut c = tokio::process::Command::new("powershell.exe"); c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(root.join("tools").join("update-part.ps1")); c } };
    c.args(["-Do", what, "-Key", p.key, "-Version", if o.commit.is_empty() { &o.version } else { &o.commit }]).env("NORTHSTAR_ROOT", root).stdin(std::process::Stdio::null());
    let logs = root.join("logs");
    let out = std::fs::create_dir_all(&logs).and_then(|()| std::fs::File::options().create(true).append(true).open(logs.join("update-part.log"))).and_then(|f| Ok((f.try_clone()?, f))).map_err(|e| e.to_string())?;
    c.stdout(out.0).stderr(out.1);
    platform::hide(&mut c);
    let g = platform::Group::new().map_err(|e| e.to_string())?;
    let mut child = g.start(&mut c).map_err(|e| e.to_string())?;
    let r = tokio::select! { r = tokio::time::timeout(Duration::from_secs(3 * 3600), child.wait()) => r, () = stop.cancelled() => { g.end(); return Err("stopped".into()); } };
    match r { Ok(Ok(s)) if s.success() => Ok(()), Ok(Ok(_)) => Err(run::tail(&logs.join("update-part.log")).lines().rev().take(25).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n")), Ok(Err(e)) => Err(e.to_string()), Err(_) => { g.end(); Err("it took more than three hours".into()) } }
}
async fn get_python(door: &Arc<Door>, net: &Net, p: &'static Project, o: &Offer, stop: &CancellationToken) -> Result<(), (String, String)> {
    let root = door.settings.root.clone();
    if p.key == "music" {
        // Its source, in a folder beside: the set-up script takes the newest state of the day by itself, and this has to be this version.
        let zip = root.join("manage").join("get").join("music.zip");
        let at = if o.commit.is_empty() { format!("refs/tags/{}", o.version) } else { o.commit.clone() };
        let f = projects::Part { name: "ACE-Step".into(), url: format!("https://codeload.github.com/{}/zip/{at}", p.repo), ..projects::Part::default() };
        fetch(door, net, p, &f, &zip, stop, (0, 0)).await?;
        let (new, old) = (root.join(format!("audio/ace-step.new-{}", o.version)), root.join("audio/ace-step"));
        blocking(move || {
            let _ = std::fs::remove_dir_all(&new);
            Zip::open(&zip)?.unpack(&new, |e| e.split_once('/').map(|x| x.1.to_string()))?;
            if !new.join("pyproject.toml").is_file() { return Err("there is no pyproject.toml in it".into()); }
            if old.join(".env").is_file() { std::fs::copy(old.join(".env"), new.join(".env")).map_err(|e| e.to_string())?; }
            Ok(())
        }).await.map_err(|t| ("The update could not be unpacked. Nothing was changed.".to_string(), t))?;
    }
    script(door, p, o, "fetch", stop).await.map_err(|t| ("The update could not be downloaded. Nothing was changed. Try again.".into(), t))
}
async fn put_python(door: &Door, p: &Project, o: &Offer) -> Result<(), String> { script(door, p, o, "install", &CancellationToken::new()).await }

/* ---------------- start, and once a day ---------------- */
/// Before any engine runs: what was cut off is finished or taken back.
pub fn mend(root: &Path) -> Option<(Swap, bool)> {
    let r = match swap::mend(root) { Ok(r) => r, Err(t) => { log::line(&format!("an update that was cut off can't be mended yet: {t}")); return None; } };
    // Half fetched or half unpacked, and folders on their way out. Nothing of it was ever used.
    let _ = std::fs::remove_dir_all(root.join("manage").join("get"));
    for d in [root.to_path_buf(), root.join("audio"), root.join("audio/voice"), root.join("audio/speech"), root.join("clip"), root.join("cad")] {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let n = e.file_name().to_string_lossy().into_owned(); if e.path().is_dir() && (n.contains(".new-") || n.ends_with(".bad") || (0..5).any(|i| n.ends_with(&format!(".bad{i}")))) { let _ = std::fs::remove_dir_all(e.path()); } }
    }
    r
}
pub fn begin(door: &Arc<Door>, mended: Option<(Swap, bool)>) {
    let root = &door.settings.root;
    let u = &door.manage.updates;
    if let Some((s, good)) = mended {
        if good && let (Some(p), Some(e)) = (projects::of(&s.key), &door.engines) { mark(root, &e.card, p, &s.to, &s.from); }
        u.past(root, &s.key, (&s.from, &s.to), if good { "done" } else { "back" }, (if good { "" } else { "The PC or Northstar was shut down during the update. The previous version was restored." }, ""));
    }
    if renew::going(root) {
        // It is being tried right now, or how it ended is to be told.
        if let Some(p) = projects::of("northstar") { u.run(|r| { r.works = true; r.on.push(Item { p, what: Do::Back, state: "trying", text: "Verifying the installation".into(), done: 0, total: 0, why: String::new(), details: String::new(), stop: CancellationToken::new() }); }); }
        let d = door.clone();
        tokio::spawn(async move {
            let (u, root) = (&d.manage.updates, &d.settings.root);
            let end = Instant::now() + Duration::from_secs(900);
            while Instant::now() < end && renew::going(root) {
                if let Some((from, to, how, why, details)) = renew::ended(root) { u.past(root, "northstar", (&from, &to), how, (&why, &details)); set(&d, "northstar", |i| { i.state = how; i.why = why; i.details = details; }); break; }
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
            u.run(|r| { r.on.retain(Item::over); r.works = r.on.iter().any(|i| !i.over()); });
            tell(&d, true);
            work(&d).await; // what was pressed meanwhile
        });
    }
    let door = door.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(if cfg!(debug_assertions) { 1 } else { 90 })).await;
        loop {
            let (Some(e), Some(f)) = (&door.engines, &door.fetch) else { return };
            if super::on(&door) {
                tell(&door, false);
                let due = kept(&door.settings.root, |m| m.get("auto") == Some(&Value::Bool(true)) && now() - m.get("tried").and_then(Value::as_i64).unwrap_or(0) > DAY);
                if due && start_check(&door) { check(&door, e, &f.net).await; }
            }
            tokio::time::sleep(Duration::from_secs(600)).await;
        }
    });
}
