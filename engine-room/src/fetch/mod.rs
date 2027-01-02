//! Fetches models: what a person pressed Download for, to the last byte, whatever happens in between. Every state, and what an
//! interruption in each does, is in northstar/part-4/states.md; the tests follow that table.
//!
//! One download is one thing with all its files. Two run at a time, the files of one after another. What is on the disk is written down
//! only after the disk said so, so a power cut costs seconds and never leaves a file that looks whole.
pub mod net;
pub mod routes;
#[cfg(test)]
mod tests;
pub mod work;

use crate::{data::{Data, Fault, downloads::{Download, Part, State}, now}, live::Live, log, models::{self, Order}, platform};
use net::{Fail, Net};
use serde_json::{Value, json};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::SeqCst}}, time::{Duration, Instant}};
use tokio::sync::{Notify, mpsc};
use tokio_util::sync::CancellationToken;

const GB: u64 = 1 << 30;
/// How many run at a time. More of them only share the same line, and a disk with two heads to move is slower.
const AT_ONCE: usize = 2;
/// So often one that gave up tries again without a press: a day long, every ten minutes.
const ALONE: u32 = 144;
/// Why one is paused that Offline first holds (network.rs): Connected goes on with exactly those.
const HELD: &str = "offline";

/// Times and limits, all in one place. The tests have shorter ones.
#[derive(Clone)]
pub struct Pace {
    /// Before the next try, when nothing new arrives. After the last one it has failed.
    pub again: Vec<Duration>,
    /// Nothing at all for so long is a dropped connection (northstar.json downloadStallSec).
    pub stall: Duration,
    /// How often what has arrived is made safe and written down.
    pub safe: Duration,
    /// How long the last files of a set may take to be asked for: the page of today asks file by file.
    pub rest: Duration,
    /// One that gave up for want of a connection tries again by itself so much later, for a day.
    pub later: Duration,
    /// So much stays free on the disk before it starts, and at the least while it runs.
    pub spare: u64, pub least: u64,
}
impl Pace {
    pub fn usual(stall: Duration) -> Pace { Pace { again: [1, 2, 5, 10, 30, 60, 60, 60].map(Duration::from_secs).to_vec(), stall, safe: Duration::from_secs(5), rest: Duration::from_secs(20), later: Duration::from_secs(600), spare: 5 * GB, least: GB } }
}
/// What the rest of the program hears about: it tells the person, and today's gateway that there is another model.
#[derive(Clone, Debug)]
pub enum News { Done(Download), Failed(Download) }
/// The disk that a folder is on, and its free bytes.
type Space = Box<dyn Fn(&Path) -> Option<(String, u64)> + Send + Sync>;
/// Sets up what has arrived (`then` in an order).
pub type CarryOut = Arc<dyn Fn(&Path, &Download) -> Result<(), String> + Send + Sync>;

pub struct Fetch {
    pub root: PathBuf,
    data: Arc<Data>,
    pub net: Arc<Net>,
    live: Arc<Live>,
    pace: Pace,
    space: Space,
    then: CarryOut,
    news: mpsc::UnboundedSender<News>,
    /// Offline first: nothing is fetched.
    offline: AtomicBool,
    running: Mutex<HashMap<String, Arc<Run>>>,
    /// Asking and deleting go one after another.
    adding: Mutex<()>,
    /// How often one that gave up was tried again without a press.
    alone: Mutex<HashMap<String, u32>>,
    /// Somebody asked for something, or something ended.
    look: Notify,
    /// The list changed: the page should hear it now, not in a second.
    changed: Notify,
}
/// One that is being worked on. `end`: it was asked to let go; `gone`: it has.
struct Run { end: CancellationToken, gone: CancellationToken, now: Mutex<Now> }
impl Run { fn now(&self) -> std::sync::MutexGuard<'_, Now> { self.now.lock().unwrap_or_else(|e| e.into_inner()) } }
/// What is not worth writing to the disk every moment.
#[derive(Clone, Default)]
struct Now {
    /// The files it needs, as (kind, place): nobody else fetches one of them meanwhile.
    files: Vec<(String, String)>,
    /// Which file (from 0), how much of it is here, safe or not, and the most that ever was: only more than that counts as getting on.
    file: usize, have: u64, best: u64,
    /// The last seconds, to tell the speed.
    seen: std::collections::VecDeque<(Instant, u64)>, arrived: u64,
    /// It goes on by itself at that time.
    trying: Option<(String, i64)>,
}
impl Now {
    fn more(&mut self, bytes: u64) {
        self.have += bytes;
        self.arrived += bytes;
        let t = Instant::now();
        // Four a second are enough for a steady number.
        if self.seen.back().is_none_or(|(at, _)| t - *at > Duration::from_millis(250)) { self.seen.push_back((t, self.arrived)); }
        while self.seen.front().is_some_and(|(at, _)| t - *at > Duration::from_secs(10)) { self.seen.pop_front(); }
    }
    /// Bytes a second over the last ten seconds. 0: nothing has arrived for five. None: too early to tell.
    fn speed(&self) -> Option<u64> {
        let ((a, x), (b, _)) = (self.seen.front()?, self.seen.back()?);
        let t = a.elapsed().as_secs_f64();
        if b.elapsed() >= Duration::from_secs(5) { return Some(0); }
        (t >= 1.0).then(|| ((self.arrived - x) as f64 / t) as u64).filter(|s| *s > 0)
    }
}

impl Fetch {
    pub fn new(root: PathBuf, data: Arc<Data>, net: Arc<Net>, live: Arc<Live>, pace: Pace, then: CarryOut) -> (Arc<Fetch>, mpsc::UnboundedReceiver<News>) { Fetch::with(root, data, net, live, pace, then, Box::new(platform::space)) }
    fn with(root: PathBuf, data: Arc<Data>, net: Arc<Net>, live: Arc<Live>, pace: Pace, then: CarryOut, space: Space) -> (Arc<Fetch>, mpsc::UnboundedReceiver<News>) {
        let (news, heard) = mpsc::unbounded_channel();
        (Arc::new(Fetch { offline: crate::network::offline(&root).into(), root, data, net, live, pace, space, then, news, running: Mutex::default(), adding: Mutex::default(), alone: Mutex::default(), look: Notify::new(), changed: Notify::new() }), heard)
    }
    /// Goes on with what was under way, and from then on does what is asked for. `end`: this program ends.
    pub async fn run(self: Arc<Self>, end: CancellationToken) {
        let (f, r) = (self.clone(), self.root.clone());
        let _ = tokio::task::spawn_blocking(move || models::files::clear_halves(&r)).await;
        if let Err(e) = self.ask(move |d| { d.pick_up_downloads()?; for x in d.downloads()? { if x.state == State::Stopped && !x.parts.is_empty() { f.sweep(&x.id)?; } } Ok(()) }).await { log::line(&format!("downloads: {e}")); }
        if let Err(e) = self.hold(self.offline()).await { log::line(&format!("downloads: {e}")); }
        tokio::select! { () = self.clone().tell() => {}, () = self.start_all(&end) => {} }
        let all: Vec<_> = self.running.lock().map(|r| r.values().cloned().collect()).unwrap_or_default();
        for r in &all { r.end.cancel(); }
        for r in all { let _ = tokio::time::timeout(Duration::from_secs(3), r.gone.cancelled()).await; } // what has arrived is written down
    }
    async fn start_all(self: &Arc<Self>, end: &CancellationToken) {
        let mut awake = None; // until this function ends
        while !end.is_cancelled() {
            if let Err(e) = self.once_more().await { log::line(&format!("downloads: {e}")); }
            if let Err(e) = self.start_some().await { log::line(&format!("downloads: {e}")); }
            // The computer doesn't fall asleep in the middle of one.
            if self.busy() == 0 { awake = None; } else if awake.is_none() { awake = platform::Awake::new("Northstar is downloading a model"); }
            tokio::select! { () = self.look.notified() => {}, () = tokio::time::sleep(Duration::from_secs(5)) => {}, () = end.cancelled() => {} }
        }
    }
    fn busy(&self) -> usize { self.running.lock().map_or(0, |r| r.len()) }
    /// Work with the store and the disk never holds up a request.
    async fn ask<T: Send + 'static>(&self, f: impl FnOnce(&Data) -> Result<T, Fault> + Send + 'static) -> Result<T, Fault> { let d = self.data.clone(); tokio::task::spawn_blocking(move || f(&d)).await.map_err(|e| Fault(e.to_string()))? }
    /// A router that starts again at night must not leave half a model in the morning.
    async fn once_more(&self) -> Result<(), Fault> {
        if self.offline() { return Ok(()); }
        let due = now() - i64::try_from(self.pace.later.as_millis()).unwrap_or(i64::MAX / 2);
        let ready = move |d: &Download| d.state == State::Failed && d.code == "connection" && d.changed <= due;
        for d in self.ask(Data::downloads).await?.into_iter().filter(ready) {
            { let Ok(mut l) = self.alone.lock() else { return Ok(()) }; let n = l.entry(d.id.clone()).or_default(); if *n >= ALONE { continue; } *n += 1; }
            self.ask(move |s| s.change_download(&d.id, |d| { let r = ready(d); if r { again(d); } r })).await?;
        }
        Ok(())
    }
    async fn start_some(self: &Arc<Self>) -> Result<(), Fault> {
        if self.offline() || self.busy() >= AT_ONCE { return Ok(()); }
        for d in self.ask(Data::downloads).await?.into_iter().filter(|d| d.state == State::Waiting) {
            let files: Vec<_> = d.parts.iter().filter(|p| !p.whole).map(whose).collect();
            let r = {
                let Ok(mut all) = self.running.lock() else { return Ok(()) };
                if all.len() >= AT_ONCE { break; }
                // A file that another one is just fetching (a text encoder that both need) comes once: this one waits for it.
                if all.contains_key(&d.id) || all.values().any(|r| r.now().files.iter().any(|f| files.contains(f))) { continue; }
                let r = Arc::new(Run { end: CancellationToken::new(), gone: CancellationToken::new(), now: Mutex::new(Now { files, ..Now::default() }) });
                all.insert(d.id.clone(), r.clone());
                r
            };
            let me = self.clone();
            tokio::spawn(async move {
                me.work(&d.id, &r).await;
                if let Ok(mut l) = me.running.lock() { l.remove(&d.id); }
                r.gone.cancel();
                me.changed.notify_one();
                me.look.notify_one();
            });
        }
        Ok(())
    }
    pub fn offline(&self) -> bool { self.offline.load(SeqCst) }
    /// Would this one go on by itself? Then Offline first holds it. One that is being set up needs no internet any more.
    fn goes_on(&self, d: &Download) -> bool { (d.state.open() && d.state != State::Finishing) || (d.state == State::Failed && d.code == "connection" && self.alone.lock().is_ok_and(|l| l.get(&d.id).is_none_or(|n| *n < ALONE))) }
    fn held(d: &Download) -> bool { d.state == State::Paused && d.code == HELD }
    /// The names of those that a change of the network mode would hold, or let go on.
    pub async fn would_change(&self) -> Result<Vec<String>, Fault> { let off = self.offline(); Ok(self.ask(Data::downloads).await?.into_iter().filter(|d| if off { Self::held(d) } else { self.goes_on(d) }).map(|d| d.name).collect()) }
    /// Offline first (true) holds what is under way, Connected goes on with that and with nothing else.
    pub async fn hold(self: &Arc<Self>, off: bool) -> Result<(), Fault> {
        let me = self.clone();
        let ids = tokio::task::spawn_blocking(move || {
            let _one = me.adding.lock().unwrap_or_else(|e| e.into_inner()); // none is put on the list in between
            me.offline.store(off, SeqCst);
            let mut ids = Vec::new();
            for d in me.data.downloads()? {
                let mut done = false;
                me.data.change_download(&d.id, |d| { done = if off { me.goes_on(d) } else { Self::held(d) }; if done { if off { d.state = State::Paused; d.code = HELD.into(); d.why.clear(); } else { again(d); } } done })?;
                if done { ids.push(d.id); }
            }
            Ok::<_, Fault>(ids)
        }).await.map_err(|e| Fault(e.to_string()))??;
        if off { for id in &ids { self.let_go(id).await; } }
        self.news();
        Ok(())
    }
    fn news(&self) { self.changed.notify_one(); self.look.notify_one(); }

    // ---- what a person asks for
    /// Puts an order on the list, on disk before this returns. The same one again is the one that is there. `set`: this is one of so many
    /// files that are asked for one by one (their common name, how many).
    pub async fn add(self: &Arc<Self>, o: Order, set: Option<(String, u64)>) -> Result<String, (u16, String)> {
        let me = self.clone();
        let r = tokio::task::spawn_blocking(move || me.put_in_line(o, set)).await.unwrap_or_else(|e| Err((500, e.to_string())));
        self.news();
        r
    }
    fn put_in_line(&self, o: Order, set: Option<(String, u64)>) -> Result<String, (u16, String)> {
        let bad = |t: &str| (400, t.to_string());
        let broken = |f: Fault| { log::line(&format!("downloads: {f}")); (500, if crate::data::disk_is_full(&f) { "The disk is full. The download was not started.".into() } else { "The change could not be saved. See front-door.log for details.".to_string() }) };
        if o.parts.is_empty() || o.parts.len() > 400 { return Err(bad("No file to download.")); }
        let _one = self.adding.lock().unwrap_or_else(|e| e.into_inner());
        if self.offline() { return Err((409, crate::network::NO.into())); }
        let all: Vec<Download> = self.data.downloads().map_err(broken)?.into_iter().filter(|d| d.state.kept()).collect();
        for p in &o.parts {
            if !p.url.starts_with("https://") || p.url.len() > 4000 { return Err(bad("Enter the full https:// link to the file.")); }
            let Some(to) = models::place(&self.root, &p.kind, &p.rel) else { return Err(bad("Invalid file name.")) };
            let name = to.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if let Some(m) = at(&to) && !work::replaces(p) {
                // The very same one counts as here (work.rs looks closer). Another one is never replaced unasked.
                if p.bytes.is_none() { return Err((409, format!("A model named {name} already exists. Rename or delete it first."))); }
                if p.bytes != Some(m) { return Err((409, format!("Another version of {name} is installed. Rename or delete it in Settings > Models first."))); }
            }
            if all.iter().flat_map(|d| &d.parts).any(|x| whose(x) == whose(p) && x.url != p.url && (x.sha.is_empty() || x.sha != p.sha)) { return Err((409, format!("Another file named {name} is already downloading."))); }
        }
        let has = |d: &Download, p: &Part| d.parts.iter().any(|x| whose(x) == whose(p));
        let same = all.iter().find(|d| set.as_ref().is_some_and(|(name, _)| d.state != State::Finishing && d.then.get("set").and_then(Value::as_str) == Some(name)))
            .or_else(|| all.iter().find(|d| d.state != State::Finishing && o.parts.iter().all(|p| has(d, p))));
        let mut then = o.then.clone();
        if let (Some(y), Some(t)) = (o.open, then.as_object_mut()) { t.insert("open".into(), y.into()); }
        if let (Some((name, count)), Some(t)) = (&set, then.as_object_mut()) { t.insert("set".into(), name.as_str().into()); t.insert("count".into(), (*count).into()); }
        if let Some(d) = same {
            let changed = self.data.change_download(&d.id, |d| {
                for p in &o.parts { if !d.parts.iter().any(|x| whose(x) == whose(p)) { d.parts.push(p.clone()); } }
                // What it is for: the newest wish counts, and what only the first file of a set said stays.
                if let (Some(t), Some(new)) = (d.then.as_object_mut(), then.as_object()) { for (k, v) in new { t.insert(k.clone(), v.clone()); } }
                if new_name(&o, d) { d.name = o.name.clone(); d.feature = o.feature.clone(); }
                if !d.state.open() { again(d); }
                true
            }).map_err(broken)?;
            if let Some(d) = changed.filter(|d| d.state.open()) { return Ok(d.id); }
        }
        let mut raw = [0u8; 8];
        getrandom::fill(&mut raw).map_err(|e| (500, e.to_string()))?;
        let id = format!("d_{}", raw.iter().map(|b| format!("{b:02x}")).collect::<String>());
        log::line(&format!("download {id}: {} ({} files)", o.name, o.parts.len()));
        self.data.add_download(&id, &o.name, &o.feature, o.parts, then).map(|d| d.id).map_err(broken)
    }
    /// Pause, go-on, stop and clear. Ok(false): there is no such download.
    pub async fn act(self: &Arc<Self>, id: &str, what: Act) -> Result<bool, Fault> {
        if let Ok(mut l) = self.alone.lock() { l.remove(id); }
        let i = id.to_string();
        let d = self.ask(move |s| Ok(match what {
            Act::Clear => { s.clear_downloads(Some(&i))?; s.download(&i)? }
            Act::GoOn => s.change_download(&i, |d| { let r = matches!(d.state, State::Paused | State::Failed); if r { again(d); } r })?,
            Act::Pause => s.change_download(&i, |d| { let r = d.state.open() && d.state != State::Finishing; if r { d.state = State::Paused; } r })?,
            Act::Stop => s.change_download(&i, |d| { let r = d.state.kept() && d.state != State::Finishing; if r { d.state = State::Stopped; d.code.clear(); d.why.clear(); } r })?,
        })).await?;
        let Some(d) = d else { return Ok(what == Act::Clear) };
        if matches!(what, Act::Pause | Act::Stop) && matches!(d.state, State::Paused | State::Stopped) {
            self.let_go(id).await;
            if d.state == State::Stopped { let me = self.clone(); if let Err(e) = tokio::task::spawn_blocking(move || me.sweep(&d.id)).await.unwrap_or_else(|e| Err(Fault(e.to_string()))) { log::line(&format!("downloads: {e}")); } }
        }
        self.news();
        Ok(true)
    }
    pub async fn clear(&self) -> Result<(), Fault> { self.ask(|s| s.clear_downloads(None)).await?; self.news(); Ok(()) }
    /// Whoever works on it lets go of the file, with what has arrived written down.
    async fn let_go(&self, id: &str) {
        let Some(r) = self.running.lock().ok().and_then(|l| l.get(id).cloned()) else { return };
        r.end.cancel();
        let _ = tokio::time::timeout(Duration::from_secs(15), r.gone.cancelled()).await;
    }
    /// After Stop: deletes what this download brought. What was there before, what another download needs and what is in use stays. When
    /// something can't be deleted now, the next start tries again.
    fn sweep(&self, id: &str) -> Result<(), Fault> {
        let _one = self.adding.lock().unwrap_or_else(|e| e.into_inner());
        let Some(d) = self.data.download(id)?.filter(|d| d.state == State::Stopped) else { return Ok(()) };
        let others = self.data.downloads()?;
        for p in &d.parts {
            let Some(to) = models::place(&self.root, &p.kind, &p.rel) else { continue };
            // A finished one still needs what it brought, or what it found here.
            if others.iter().any(|o| o.id != d.id && o.state != State::Stopped && o.parts.iter().any(|x| whose(x) == whose(p))) { continue; }
            let waited = work::waits(&to, p); // then the file of that name is still the one from before
            gone(&models::beside(&to, "part"))?;
            if waited { continue; }
            // Whole, but its last step was not taken: a file of that name is somebody else's.
            if !p.whole || p.not_mine || models::config::named(&self.root, &p.kind, &p.rel) { continue; }
            gone(&models::done(&to))?;
            gone(&to)?;
            if matches!(p.kind.as_str(), "music" | "voice") { let _ = to.parent().map(std::fs::remove_dir); } // a folder of its own; only when it is empty
        }
        self.data.change_download(id, |d| { d.parts.clear(); true })?;
        Ok(())
    }

    /// Does a download that goes on need one of these files (or one inside, for a folder)? Then nobody may take it away meanwhile.
    pub async fn needs(&self, kind: &str, rels: &[String]) -> bool {
        let want: Vec<_> = rels.iter().map(|r| whose(&Part { kind: kind.into(), rel: r.clone(), ..Part::default() })).collect();
        self.ask(Data::downloads).await.map_or(true, |l| l.iter().filter(|d| d.state.open()).flat_map(|d| &d.parts).map(whose).any(|(k, r)| want.iter().any(|(kind, w)| *kind == k && r.strip_prefix(w.as_str()).is_some_and(|t| t.is_empty() || t.starts_with('/')))))
    }
    /// So much the downloads that are under way will still put on the disk of this kind's folder.
    pub async fn owed(&self, kind: &str) -> u64 {
        let disk = |k: &str| models::folder(&self.root, k).and_then(|f| (self.space)(&f)).map(|s| s.0);
        let here = disk(kind);
        self.ask(Data::downloads).await.map_or(0, |l| l.iter().filter(|d| d.state.open() && d.state != State::Waiting).flat_map(|d| &d.parts).filter(|p| disk(&p.kind) == here).map(Part::missing).sum())
    }

    // ---- what the page sees
    /// How one stands, and why it failed.
    pub async fn stands(&self, id: &str) -> Option<(State, String)> { let i = id.to_string(); self.ask(move |s| s.download(&i)).await.ok().flatten().map(|d| (d.state, d.why)) }
    pub async fn list(&self) -> Result<Value, Fault> {
        let (l, off) = (self.ask(Data::downloads).await?, self.offline());
        let now: HashMap<String, Now> = self.running.lock().map(|r| r.iter().map(|(k, r)| (k.clone(), r.now().clone())).collect()).unwrap_or_default();
        let (open, over): (Vec<_>, Vec<_>) = l.into_iter().partition(|d| d.state.open());
        let (run, wait): (Vec<_>, Vec<_>) = open.into_iter().partition(|d| d.state != State::Waiting);
        let mut over = over;
        over.sort_by_key(|d| std::cmp::Reverse(d.changed));
        Ok(json!({ "list": run.iter().chain(&wait).chain(&over).map(|d| show(d, now.get(&d.id), off)).collect::<Vec<_>>(), "free": (self.space)(&self.root).map(|s| s.1) }))
    }
    /// Every change at once, and once a second what moves, as long as somebody looks.
    async fn tell(self: Arc<Self>) {
        loop {
            match self.list().await { Ok(l) => self.live.say("downloads", &l), Err(e) => log::line(&format!("downloads: {e}")) }
            let moving = async { if self.busy() == 0 { std::future::pending::<()>().await; } self.live.wanted().await; tokio::time::sleep(Duration::from_secs(1)).await; };
            tokio::select! { () = self.changed.notified() => {}, () = moving => {} }
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act { Pause, GoOn, Stop, Clear }
/// Which file on the disk, however its name is written: Windows doesn't tell A from a.
fn whose(p: &Part) -> (String, String) { (p.kind.clone(), p.rel.replace('\\', "/").to_lowercase()) }
fn at(p: &Path) -> Option<u64> { std::fs::metadata(p).ok().filter(std::fs::Metadata::is_file).map(|m| m.len()) }
fn gone(p: &Path) -> Result<(), Fault> { match std::fs::remove_file(p) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Fault(format!("{}: {e}", p.display()))), _ => Ok(()) } }
/// Of a set that is asked for file by file, the model itself gives the name, not the file for its eyes.
fn new_name(o: &Order, d: &Download) -> bool { d.name != o.name && (o.then.get("main").is_some() || d.then.get("main").is_none()) && !o.name.is_empty() }
fn again(d: &mut Download) { d.state = State::Waiting; d.code.clear(); d.why.clear(); for p in &mut d.parts { p.again = false; } }

/// One download as the page gets it (northstar/part-4/api.md).
fn show(d: &Download, now: Option<&Now>, off: bool) -> Value {
    let live = now.filter(|_| matches!(d.state, State::Looking | State::Getting | State::Checking | State::Finishing));
    let of = |i: usize, p: &Part| match live { Some(n) if n.file == i && !p.whole => n.have, _ => if p.whole { p.bytes.unwrap_or(p.have) } else { p.have } };
    let have: u64 = d.parts.iter().enumerate().map(|(i, p)| of(i, p)).sum();
    let speed = live.filter(|n| d.state == State::Getting && n.trying.is_none()).and_then(Now::speed);
    let left = speed.zip(d.bytes()).and_then(|(s, b)| b.saturating_sub(have).checked_div(s)); // never a guess: none without a speed
    let file = live.map_or_else(|| d.parts.iter().filter(|p| p.whole).count(), |n| n.file) + 1;
    let can: &[&str] = match d.state { State::Waiting | State::Looking | State::Getting | State::Checking => &["pause", "stop"], State::Finishing => &[], State::Paused | State::Failed if off => &["stop"], State::Paused | State::Failed => &["go-on", "stop"], State::Done | State::Stopped => &["clear"], State::Newer => &[] };
    // The page knows no such state. It is over for this program, and it can say why.
    let (state, why) = if d.state == State::Newer { ("failed", "This download was started by a newer version of Northstar. Update Northstar to resume it.") } else { (d.state.word(), d.why.as_str()) };
    json!({ "id": d.id, "name": d.name, "feature": d.feature, "use": d.used_by(), "state": state, "bytes": d.bytes(), "have": have, "speed": speed, "left": left,
        "files": d.parts.len(), "file": file.min(d.parts.len()), "trying": live.and_then(|n| n.trying.as_ref()).map(|(why, at)| json!({ "why": why, "again": at })),
        "why": why, "code": d.code, "can": can, "asked": d.asked, "changed": d.changed })
}
