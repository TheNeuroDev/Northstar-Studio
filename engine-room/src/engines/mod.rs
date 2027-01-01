//! The engine room itself: which AI program has the graphics card, what waits for it, and what is being made.
//! One task (keeper.rs) decides, one step at a time, so two devices that press at once are simply one after the other.
pub mod answers;
pub mod card;
pub mod inside;
pub mod keeper;
pub mod old;
pub mod parts;
pub mod plan;
pub mod power;
pub mod routes;
pub mod run;
pub mod save;
pub mod spec;
pub mod work;
#[cfg(test)]
mod check_test;
#[cfg(test)]
mod keeper_test;
#[cfg(test)]
mod made_up;

use crate::{data::{Data, Fault, jobs::Job, now, settings}, log, models::launch, platform};
use keeper::{By, FreeSay, Msg, UseSay};
use serde_json::{Map, Value, json};
use std::{collections::HashMap, path::PathBuf, sync::{Arc, Mutex, atomic::AtomicBool}, time::{Duration, Instant}};
use tokio::sync::{OnceCell, mpsc, oneshot, watch};
use tokio_util::sync::CancellationToken;

/// What something needs on the graphics card.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Need {
    Chat,
    Code,
    /// Code > Voice Control's own model.
    Freefall,
    /// The voice and the Chat model together.
    Talk,
    /// The image engine with this model (a name in models.json). Empty: any.
    Image(String),
    Voice,
    Music,
}
impl Need {
    /// The page's words for it.
    pub fn of(engine: &str, profile: &str) -> Option<Need> {
        Some(match engine { "llm" => Need::Chat, "code" => Need::Code, "freefall" => Need::Freefall, "talk" => Need::Talk, "image" => Need::Image(profile.into()), "voice" => Need::Voice, "music" => Need::Music, _ => return None })
    }
    pub fn engine(&self) -> &'static str { match self { Need::Chat => "llm", Need::Code => "code", Need::Freefall => "freefall", Need::Talk => "talk", Need::Image(_) => "image", Need::Voice => "voice", Need::Music => "music" } }
    pub fn profile(&self) -> Option<&str> { match self { Need::Image(p) if !p.is_empty() => Some(p), _ => None } }
    /// Runs on llama-server.
    pub fn talks(&self) -> bool { matches!(self, Need::Chat | Need::Code | Need::Freefall | Need::Talk) }
    pub fn write(&self) -> Value { json!({ "engine": self.engine(), "profile": self.profile() }) }
    pub fn read(v: &Value) -> Option<Need> { Need::of(v.get("engine")?.as_str()?, v.get("profile").and_then(Value::as_str).unwrap_or_default()) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage { Off, Loading, Ready, Stuck, Stopping }
#[derive(Clone, Debug, PartialEq)]
pub struct Trouble { pub need: Option<Need>, pub why: String, pub at: Instant }
/// How things stand, for everybody who asks. A new one after every step that changed something.
#[derive(PartialEq)]
pub struct Seen {
    pub stage: Stage,
    pub loaded: Option<Need>,
    /// What is being loaded, and since when.
    pub to: Option<(Need, Instant)>,
    /// What a person waits for.
    pub wish: Option<Need>,
    pub at: HashMap<&'static str, run::At>,
    pub speech_at: Option<run::At>,
    pub speech: (&'static str, String),
    pub models: HashMap<&'static str, String>,
    pub pids: HashMap<u32, &'static str>,
    pub same: String,
    pub working: Option<(String, Need)>,
    pub holds: Vec<String>,
    pub stopped: bool,
    pub trouble: Option<Trouble>,
    pub line: Vec<Job>,
}
/// What the rest of Northstar should hear about.
#[derive(Clone, Debug)]
pub enum Event { Made(Job), Failed(Job, String), /// Clip, a 3D model or the Code agent's job has to give the card back.
    LetGo }

/// Who talks to a language model right now, and when it was last used. A model that is in use is not taken away.
#[derive(Default)]
pub struct Talks { open: Mutex<Open>, /// When, how long the model stays then, and for whom (None: an answer is finished, and is being read).
    last: Mutex<Option<(Instant, Duration, Option<String>)>> }
/// How many there ever were, and those that are open: how to stop each, and how long the model stays after it.
#[derive(Default)]
struct Open(u64, HashMap<u64, Speaker>);
/// How to stop it, how long the model stays after it, and whose it is: chat:<id>, code, voice-control, clip, or nothing.
struct Speaker { stop: CancellationToken, pause: Duration, who: String }
/// After an answer the person reads, and may ask on. Code's agent runs its tools between two questions.
pub const CHAT_PAUSE: Duration = Duration::from_millis(if cfg!(test) { 700 } else { 20_000 });
pub const CODE_PAUSE: Duration = Duration::from_secs(60);
/// One answer that is being written. It counts until this is dropped. One that was cut off for something else is not read: no pause after it.
pub struct Talking { n: u64, of: Arc<Engines>, pub stop: CancellationToken }
impl Drop for Talking { fn drop(&mut self) { let gone = self.of.talks.open.lock().ok().and_then(|mut o| o.1.remove(&self.n)); if let Some(s) = gone && !s.stop.is_cancelled() { self.of.talks.used(s.pause, (s.who == "code").then_some(s.who)); } self.of.meter.wake.notify_one(); } }
impl Talks {
    pub fn now(&self) -> usize { self.open.lock().map_or(0, |o| o.1.len()) }
    /// Who is being answered right now.
    pub fn who(&self) -> Vec<String> { self.open.lock().map_or_else(|_| Vec::new(), |o| o.1.values().map(|s| s.who.clone()).collect()) }
    /// It was loaded for this one, who is about to use it.
    pub fn ready_for(&self, who: &str) { self.used(CHAT_PAUSE, Some(who.into())); }
    fn used(&self, pause: Duration, whose: Option<String>) { if let Ok(mut l) = self.last.lock() { *l = Some((Instant::now(), pause, whose)); } }
    /// The model is not taken away now for this one (None: for a job). A person's own press waits for an answer that is being written, for Code's
    /// agent between two questions and for what was just loaded for somebody else, but not until a finished answer was read.
    /// (No name: a page from before the change. It could be any.)
    pub fn busy(&self, by: Option<&By>) -> bool {
        let later = |whose: &Option<String>| match (whose, by) { (_, None) => true, (Some(w), Some(b)) => w.is_empty() || *w != b.who, (None, Some(b)) => !b.person };
        self.now() > 0 || self.last.lock().is_ok_and(|l| l.as_ref().is_some_and(|(t, p, whose)| t.elapsed() < *p && later(whose)))
    }
    /// This one is done with what was loaded for it.
    pub fn done_with(&self, who: &str) { if let Ok(mut l) = self.last.lock() && l.as_ref().is_some_and(|(_, _, w)| w.as_deref() == Some(who)) { *l = None; } }
    pub fn stop_all(&self) {
        if let Ok(o) = self.open.lock() { for s in o.1.values() { s.stop.cancel(); } }
        if let Ok(mut l) = self.last.lock() { *l = None; }
    }
}

/// Opens Code's workspace (OpenCode) on the model that is loaded. Ok: it runs. In the tests: nothing to open.
pub type OpenCode = Box<dyn Fn() -> std::pin::Pin<Box<dyn Future<Output = Result<(), String>> + Send>> + Send + Sync>;
pub struct Engines {
    pub root: PathBuf,
    pub data: Arc<Data>,
    pub http: run::Http,
    pub card: card::Card,
    /// How much of its memory is used, by all programs.
    pub memory: card::InUse,
    pub talks: Talks,
    pub meter: power::Meter,
    pub answers: answers::Answers,
    /// The old gateway's last word on its part of the status.
    pub last_status: Mutex<Map<String, Value>>,
    pub progress: work::Progress,
    /// A download runs: the computer stays awake for it.
    pub keep_awake: AtomicBool,
    tx: mpsc::UnboundedSender<Msg>,
    seen: watch::Receiver<Arc<Seen>>,
    events: mpsc::UnboundedSender<Event>,
    open_code: Option<OpenCode>,
    /// What this computer's llama-server can be told.
    pub knows: launch::Knows,
    /// The model that OpenCode was opened on.
    code_on: Mutex<String>,
    vulkan: OnceCell<Option<usize>>,
}
/// The waiting list does not start by itself when the engines were not in use for this long: what waits in it is old news.
const OLD: i64 = 12 * 3_600_000;
/// Where OpenCode answers.
const CODE_PORT: u16 = 4096;

impl Engines {
    /// Picks up what the last run left, and starts the keeper.
    pub fn start(root: PathBuf, data: Arc<Data>, http: run::Http, card: card::Card, watts: Option<power::Watts>, open_code: Option<OpenCode>) -> Result<(Arc<Engines>, mpsc::UnboundedReceiver<Event>), Fault> {
        let done = data.pick_up_jobs(None)?;
        data.end_answers(&answers::trouble(answers::RESTARTED))?;
        let (was, last) = { let c = data.db()?; (settings::get(&c, "store", "line stopped")? == Some(Value::Bool(true)), settings::get(&c, "store", "engines in use")?.and_then(|v| v.as_i64()).unwrap_or(0)) };
        let waits = data.line()?.len();
        let old = waits > 0 && now() - last > OLD;
        if old { data.notice(format!("{waits} jobs from {} hours ago still wait. They start when you ask for something.", (now() - last) / 3_600_000)); }
        settings::set(&*data.db()?, "store", "engines in use", &json!(now()))?;
        let (tx, rx) = mpsc::unbounded_channel();
        let (events, heard) = mpsc::unbounded_channel();
        let empty = Seen { stage: Stage::Off, loaded: None, to: None, wish: None, at: HashMap::new(), speech_at: None, speech: ("off", String::new()), models: HashMap::new(), pids: HashMap::new(), same: String::new(), working: None, holds: Vec::new(), stopped: was || old, trouble: None, line: Vec::new() };
        let (say, seen) = watch::channel(Arc::new(empty));
        let e = Arc::new(Engines { root, data, http, card, memory: card::InUse::default(), talks: Talks::default(), meter: power::Meter::new(watts), answers: answers::Answers::default(), last_status: Mutex::default(), progress: Mutex::new(Map::new()), keep_awake: AtomicBool::new(false), tx: tx.clone(), seen, events, open_code, knows: launch::Knows::default(), code_on: Mutex::default(), vulkan: OnceCell::new() });
        for j in done { e.tell(Event::Made(j)); }
        tokio::spawn(keeper::Keeper::new(e.clone(), tx, say, was || old).keep(rx));
        tokio::spawn(power::measure(e.clone()));
        Ok((e, heard))
    }
    fn tell(&self, e: Event) { let _ = self.events.send(e); }
    pub fn now(&self) -> Arc<Seen> { self.seen.borrow().clone() }
    /// Waits for the next step.
    pub fn watch(&self) -> watch::Receiver<Arc<Seen>> { self.seen.clone() }
    pub fn send(&self, m: Msg) { let _ = self.tx.send(m); }
    async fn ask<T>(&self, m: impl FnOnce(oneshot::Sender<T>) -> Msg) -> Option<T> { let (tx, rx) = oneshot::channel(); self.send(m(tx)); rx.await.ok() }
    pub async fn want(&self, need: Need, force: bool, by: impl Into<By>) -> UseSay { let by = by.into(); self.ask(|say| Msg::Use { need, force, by, say }).await.unwrap_or(UseSay::No("Northstar is ending.".into())) }
    pub async fn free(&self, force: bool, holder: Option<String>) -> FreeSay { self.ask(|say| Msg::Free { force, holder, say }).await.unwrap_or(FreeSay::Free) }
    pub async fn stop_job(&self, id: String) -> Result<bool, Fault> { self.ask(|say| Msg::Stop { id, say }).await.unwrap_or(Ok(false)) }
    pub async fn job_now(&self, id: String) -> Result<bool, Fault> { self.ask(|say| Msg::First { id, say }).await.unwrap_or(Ok(false)) }
    pub async fn hold(&self, who: String, with: Option<Need>) -> bool { self.ask(|say| Msg::Hold { who, with, say }).await.unwrap_or(false) }
    pub async fn speech_off(&self) { let _ = self.ask(Msg::SpeechOff).await; }
    /// Puts a job into the line. It is written down when this comes back.
    pub async fn add(&self, id: String, kind: &'static str, need: Need, more: Map<String, Value>, ask: Value) -> Result<Job, Fault> {
        let (d, agent) = (self.data.clone(), more.get("agent") == Some(&true.into()));
        let j = tokio::task::spawn_blocking(move || d.add_job(&id, kind, &need, more, &ask)).await.map_err(|_| Fault("the store did not answer".into()))??;
        self.send(if agent { Msg::LookOnly } else { Msg::Look });
        Ok(j)
    }
    /// A job that failed, once more.
    pub async fn again(&self, id: String) -> Result<Option<Job>, Fault> {
        let d = self.data.clone();
        let j = tokio::task::spawn_blocking(move || d.job_again(&id)).await.map_err(|_| Fault("the store did not answer".into()))??;
        self.send(Msg::Look);
        Ok(j)
    }
    pub fn talking(self: &Arc<Self>, who: &str, stop: CancellationToken) -> Talking {
        let pause = if who == "code" { CODE_PAUSE } else { CHAT_PAUSE };
        let n = self.talks.open.lock().map_or(0, |mut o| { o.0 += 1; let n = o.0; o.1.insert(n, Speaker { stop: stop.clone(), pause, who: who.into() }); n });
        self.meter.wake.notify_one();
        Talking { n, of: self.clone(), stop }
    }
    pub async fn end(self: &Arc<Self>) { let _ = tokio::time::timeout(Duration::from_secs(100), self.ask(Msg::Quit)).await; self.keep_power().await; }

    /// The card that the engines may see.
    pub async fn pin(&self) -> Vec<(String, String)> {
        let n = if self.card.vendor == card::Vendor::Amd && self.card.more {
            *self.vulkan.get_or_init(|| async {
                let exe = self.root.join("llama.cpp-vulkan").join(format!("llama-server{}", std::env::consts::EXE_SUFFIX));
                let mut c = tokio::process::Command::new(exe);
                c.arg("--list-devices").stdin(std::process::Stdio::null()).kill_on_drop(true);
                platform::hide(&mut c);
                let out = tokio::time::timeout(Duration::from_secs(30), c.output()).await.ok()?.ok()?;
                let n = card::vulkan_number(&format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)), &self.card.name);
                log::line(&format!("{} is number {n:?} of the cards that Vulkan lists", self.card.name));
                n
            }).await
        } else { None };
        self.card.pin(n)
    }
    async fn open_code(&self, same: &str) -> Result<(), String> {
        let Some(f) = &self.open_code else { return Ok(()) };
        f().await?;
        if let Ok(mut c) = self.code_on.lock() { *c = same.into(); }
        Ok(())
    }
    /// OpenCode runs, and knows the model that is loaded.
    async fn code_is_up(&self, same: &str) -> bool {
        if self.open_code.is_none() { return true; }
        if self.code_on.lock().is_ok_and(|c| *c != same) { return false; }
        tokio::time::timeout(Duration::from_millis(500), tokio::net::TcpStream::connect(("127.0.0.1", CODE_PORT))).await.is_ok_and(|r| r.is_ok())
    }
}
/// A name for a job that a page didn't give one.
pub fn new_id() -> String { format!("j_{}", run::key().chars().take(20).collect::<String>()) }
