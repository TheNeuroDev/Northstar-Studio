//! The one that decides. Everybody who wants something from the graphics card tells this task, and it does one step at a time:
//! end an engine, start one, begin a job (plan.rs says which). It never waits for a step itself, so it always answers at once.
use super::{Engines, Event, Need, Seen, Stage, Trouble, plan::{self, Card, Step, View, Want}, run::{self, Running}, save, spec::{self, Models, Spec}, work};
use crate::{data::{Fault, jobs::{Job, State}, settings}, log, models::launch, platform};
use axum::http::{Method, StatusCode};
use serde_json::json;
use std::{collections::HashMap, sync::{Arc, Mutex}, time::{Duration, Instant}};
use tokio::sync::{mpsc, oneshot, watch};
use tokio_util::sync::CancellationToken;

/// A page that waits for an engine asks again every few seconds, in a hidden tab about once a minute. When it stops asking (closed, locked phone) its wish ends.
const WISH: Duration = Duration::from_secs(if cfg!(test) { 3 } else { 75 });
const PROBE: Duration = Duration::from_millis(if cfg!(test) { 200 } else { 10_000 });
/// After the store could not be written: not again at once.
const REST: Duration = Duration::from_millis(if cfg!(test) { 300 } else { 5000 });

#[derive(Debug, PartialEq, Eq)]
pub enum UseSay { Ready, Coming, /// Something else is being made. The wish waits in the line.
    Busy, No(String) }
#[derive(Debug, PartialEq, Eq)]
pub enum FreeSay { Free, Coming, Busy }
pub enum Msg {
    /// The store has a new job, or one was moved.
    Look,
    Use { need: Need, force: bool, holder: Option<String>, say: oneshot::Sender<UseSay> },
    Free { force: bool, holder: Option<String>, say: oneshot::Sender<FreeSay> },
    Stop { id: String, say: oneshot::Sender<Result<bool, Fault>> },
    First { id: String, say: oneshot::Sender<Result<bool, Fault>> },
    /// A program of the old gateway wants to work with what is loaded (None: with the free card). True: it has the card now.
    Hold { who: String, with: Option<Need>, say: oneshot::Sender<bool> },
    /// All that still hold it. Said again every few seconds.
    Holds(Vec<String>),
    Speech,
    Moved(u64, Box<Moved>),
    Worked(String, Box<Done>),
    Ended(u16),
    Probed(u16, bool),
    SpeechUp(Box<Result<Running, String>>),
    /// Ends every engine: this program is about to end.
    Quit(oneshot::Sender<()>),
}
pub struct Moved { running: Vec<Running>, r: Result<(), String> }
/// Stop: it is not wanted any more. Back: into the line again. Off: the same, and the card is to be free then.
#[derive(Clone, Copy)]
enum After { Stop, Back, Off }
struct Working { id: String, stop: CancellationToken, after: Arc<Mutex<After>>, need: Need }
pub enum Done { Made(Job), Failed(Option<Job>, String), Hangs(Option<Job>, String), Stopped { clean: bool }, NotNow(String) }
/// The step that is under way: what is to be on the card then, and the job it is for.
struct Moving { turn: u64, to: Option<Need>, stop: CancellationToken, since: Instant, job: Option<String> }
struct Wish { need: Need, place: f64, holder: Option<String>, until: Instant }

pub struct Keeper {
    e: Arc<Engines>,
    tx: mpsc::UnboundedSender<Msg>,
    seen: watch::Sender<Arc<Seen>>,
    running: Vec<Running>,
    /// What is on the card, or on its way there.
    loaded: Option<Need>,
    moving: Option<Moving>,
    turn: u64,
    working: Option<Working>,
    wish: Option<Wish>,
    holds: Vec<String>,
    stopped: bool,
    trouble: Option<Trouble>,
    /// How often in a row it did not answer.
    silent: u32,
    probed: Instant,
    rest: Option<Instant>,
    speech: Option<Running>,
    speech_say: (&'static str, String),
    awake: Option<platform::Awake>,
    line: Vec<Job>,
    /// Stopped by a person, and the store could not write that down yet.
    ended: Vec<String>,
}

impl Keeper {
    pub fn new(e: Arc<Engines>, tx: mpsc::UnboundedSender<Msg>, seen: watch::Sender<Arc<Seen>>, stopped: bool) -> Keeper {
        Keeper { e, tx, seen, running: Vec::new(), loaded: None, moving: None, turn: 0, working: None, wish: None, holds: Vec::new(), stopped, trouble: None, silent: 0, probed: Instant::now(), rest: None, speech: None, speech_say: ("off", String::new()), awake: None, line: Vec::new(), ended: Vec::new() }
    }
    pub async fn keep(mut self, mut rx: mpsc::UnboundedReceiver<Msg>) {
        self.look().await;
        self.step().await;
        loop {
            let soon = if self.line.is_empty() && self.wish.is_none() { Duration::from_secs(3) } else { Duration::from_millis(500) };
            match tokio::time::timeout(soon, rx.recv()).await {
                Ok(Some(Msg::Quit(say))) => { self.end_all(&mut rx).await; let _ = say.send(()); return; }
                Ok(Some(m)) => self.hear(m).await,
                Ok(None) => return,
                Err(_) => self.probe(),
            }
            self.step().await;
        }
    }
    /// The store's word for word: what is in the line now.
    async fn look(&mut self) {
        let d = self.e.data.clone();
        match tokio::task::spawn_blocking(move || d.line()).await { Ok(Ok(l)) => self.line = l, Ok(Err(e)) => { self.rest = Some(Instant::now()); log::line(&format!("the waiting list can't be read right now: {e}")); } Err(_) => {} }
    }
    async fn store<T: Send + 'static>(&self, f: impl FnOnce(&crate::data::Data) -> Result<T, Fault> + Send + 'static) -> Result<T, Fault> {
        let d = self.e.data.clone();
        tokio::task::spawn_blocking(move || f(&d)).await.map_err(|_| Fault("the store did not answer".into()))?
    }
    async fn set_stopped(&mut self, to: bool) {
        if self.stopped == to { return; }
        self.stopped = to;
        if let Err(e) = self.store(move |d| settings::set(&*d.db()?, "store", "line stopped", &json!(to))).await { log::line(&format!("the waiting list: {e}")); }
    }
    fn after(&self, a: After) { if let Some(w) = &self.working { if let Ok(mut x) = w.after.lock() { *x = a; } w.stop.cancel(); } }

    async fn hear(&mut self, m: Msg) {
        match m {
            Msg::Look => { self.set_stopped(false).await; self.look().await; }
            Msg::Use { need, force, holder, say } => { let r = self.wants(need, force, holder).await; self.publish(); let _ = say.send(r); } // whoever hears "ready" sees it in the status too
            Msg::Free { force, holder, say } => {
                let mine = holder.is_some() && self.holds.iter().all(|h| Some(h) == holder.as_ref());
                let busy = self.working.is_some() || (!self.holds.is_empty() && !mine) || self.e.talks.now() > 0;
                if busy && !force { let _ = say.send(FreeSay::Busy); return; }
                if holder.is_none() { self.set_stopped(true).await; }
                self.wish = None;
                if force { self.after(After::Off); self.e.talks.stop_all(); if !mine && !self.holds.is_empty() { self.let_go(); } }
                if let Some(m) = &self.moving { m.stop.cancel(); }
                let off = self.running.is_empty() && self.moving.is_none();
                // A job that was just stopped gives its engine back first (`worked`).
                if !off && self.working.is_none() && self.moving.is_none() { self.change(None).await; }
                self.publish();
                let _ = say.send(if off { FreeSay::Free } else { FreeSay::Coming });
            }
            Msg::Stop { id, say } => {
                if self.working.as_ref().is_some_and(|w| w.id == id) { self.after(After::Stop); let _ = say.send(Ok(true)); return; }
                let i = id.clone();
                let r = self.store(move |d| d.move_job(&i, State::Stopped, |_| {}).map(|j| j.is_some())).await;
                self.look().await;
                // Its engine was on the way for this job alone: nobody needs it now.
                if r.as_ref().is_ok_and(|x| *x) && let Some(m) = &self.moving && m.job.as_ref() == Some(&id) { m.stop.cancel(); }
                let _ = say.send(r);
            }
            Msg::First { id, say } => {
                self.set_stopped(false).await;
                if self.working.as_ref().is_some_and(|w| w.id == id) { let _ = say.send(Ok(true)); return; }
                let r = self.store(move |d| d.job_first(&id)).await;
                if r.as_ref().is_ok_and(|x| *x) { self.wish = None; self.after(After::Back); self.e.talks.stop_all(); if !self.holds.is_empty() { self.let_go(); } }
                self.look().await;
                let _ = say.send(r);
            }
            Msg::Hold { who, with, say } => {
                let free = self.working.is_none() && self.moving.is_none() && self.holds.iter().all(|h| *h == who);
                let there = match &with { Some(n) => !self.running.is_empty() && self.fits(n), None => true };
                let ok = free && there;
                if ok { if !self.holds.contains(&who) { log::line(&format!("{who} has the graphics card")); self.holds.push(who); } self.set_stopped(false).await; }
                self.publish();
                let _ = say.send(ok);
            }
            Msg::Holds(l) => { self.holds.retain(|h| l.contains(h) || { log::line(&format!("{h} gave the graphics card back")); false }); }
            Msg::Speech => if self.speech.is_none() && self.speech_say.0 != "starting" {
                self.speech_say = ("starting", String::new());
                let (e, tx) = (self.e.clone(), self.tx.clone());
                tokio::spawn(async move {
                    let r = match spec::speech(&e.root) { Ok(mut s) => { s.env.extend(spec::shared(&e.root)); run::start(&s, &e.http, &CancellationToken::new()).await } Err(t) => Err(t) };
                    let _ = tx.send(Msg::SpeechUp(Box::new(r)));
                });
            },
            Msg::SpeechUp(r) => match *r { Ok(r) => { self.watch(&r); self.speech = Some(r); self.speech_say = ("ready", String::new()); } Err(t) => self.speech_say = ("error", t) },
            Msg::Moved(turn, m) => if self.moving.as_ref().is_some_and(|x| x.turn == turn) { self.moved(*m).await; },
            Msg::Worked(id, d) => self.worked(id, *d).await,
            Msg::Ended(port) => {
                if self.speech.as_ref().is_some_and(|s| s.at.port == port) { self.speech = None; self.speech_say = ("off", String::new()); return; }
                let Some(r) = self.running.iter().find(|r| r.at.port == port) else { return };
                let why = r.why();
                log::line(&why);
                if let Some(t) = &r.tuned { let (e, t, w) = (self.e.clone(), t.clone(), why.clone()); let _ = tokio::task::spawn_blocking(move || launch::remember(&e, &t, &w)).await; }
                self.trouble = Some(Trouble { need: self.loaded.clone(), why, at: Instant::now() });
                if self.working.is_none() { self.change(None).await; }
            }
            Msg::Probed(port, ok) => if self.running.iter().any(|r| r.at.port == port) { self.silent = if ok { 0 } else { self.silent + 1 }; if self.silent == 3 { log::line("the engine doesn't answer"); } },
            Msg::Quit(_) => {}
        }
    }
    /// The programs of the old gateway end what they do and give the card back. `Holds` says when they have.
    fn let_go(&self) { self.e.tell(Event::LetGo); }

    /// Would what is loaded serve this too?
    fn fits(&self, n: &Need) -> bool {
        let Some(l) = &self.loaded else { return false };
        if l == n { return true; }
        match (l, n) {
            (Need::Image(_), Need::Image(p)) => p.is_empty(),
            (Need::Talk, Need::Chat | Need::Voice) => true,
            _ if l.talks() && n.talks() && *n != Need::Talk && *l != Need::Talk => spec::of(&self.e.root, &self.e.card, n).is_ok_and(|s| spec::same(&s) == self.same()),
            _ => false,
        }
    }
    fn same(&self) -> String { self.running.iter().map(|r| r.same.as_str()).collect::<Vec<_>>().join("\n") }
    fn card(&self) -> Card { if self.moving.is_some() { Card::Moving } else if self.running.is_empty() { Card::Off } else if self.silent >= 3 || self.loaded.is_none() || self.running.iter().any(|r| r.ended.borrow().is_some()) { Card::Stuck } else { Card::Ready } }

    async fn wants(&mut self, need: Need, force: bool, holder: Option<String>) -> UseSay {
        if holder.is_none() { self.set_stopped(false).await; }
        // Changed settings count at once: the same words can mean another model now.
        let there = self.card() == Card::Ready && self.fits(&need) && match spec::of(&self.e.root, &self.e.card, &need) { Ok(s) if !matches!(need, Need::Image(_) | Need::Voice | Need::Music) && self.loaded != Some(Need::Talk) => spec::same(&s) == self.same(), Ok(_) => true, Err(t) => { self.trouble = Some(Trouble { need: Some(need), why: t.clone(), at: Instant::now() }); return UseSay::No(t); } };
        if there && (need != Need::Code || self.e.code_is_up(&self.same()).await) {
            if need.talks() { if self.loaded != Some(Need::Talk) { self.loaded = Some(need); } self.e.talks.touch(); }
            if self.wish.as_ref().is_some_and(|w| w.holder == holder) { self.wish = None; }
            return UseSay::Ready;
        }
        if let Err(t) = spec::of(&self.e.root, &self.e.card, &need) { self.trouble = Some(Trouble { need: Some(need), why: t.clone(), at: Instant::now() }); return UseSay::No(t); }
        let places = || self.line.iter().map(|j| j.place);
        let place = if force { places().fold(0.0, f64::min) - 1.0 } else if let Some(w) = self.wish.as_ref().filter(|w| w.need == need) { w.place } else { places().fold(0.0, f64::max) + 0.5 };
        if self.wish.as_ref().is_none_or(|w| w.need != need) { self.trouble = None; }
        let of_holder = holder.is_some();
        self.wish = Some(Wish { need: need.clone(), place, holder, until: Instant::now() + WISH });
        if force {
            self.after(After::Back);
            self.e.talks.stop_all();
            if !self.holds.is_empty() && !of_holder { self.let_go(); }
            if let Some(m) = &self.moving && m.to.as_ref() != Some(&need) { m.stop.cancel(); }
        }
        let ahead = !of_holder && (self.working.is_some() || !self.holds.is_empty() || self.line.iter().any(|j| j.state == State::Waiting && j.place < place));
        if ahead && !force { UseSay::Busy } else { UseSay::Coming }
    }

    async fn step(&mut self) {
        if self.wish.as_ref().is_some_and(|w| w.holder.is_none() && w.until < Instant::now()) { self.wish = None; }
        if self.rest.is_some_and(|t| t.elapsed() < REST) { self.publish(); return; }
        self.rest = None;
        if let Err(e) = self.left_over().await { self.not_now(&e); return; }
        let job = self.line.iter().find(|j| matches!(j.state, State::Waiting | State::Loading));
        let need = job.and_then(Job::need);
        // A job whose need can't be read any more would hold up all the others.
        if let (Some(j), None) = (job, &need) { let id = j.id.clone(); let _ = self.store(move |d| d.fail_job(&id, "What this needs is not known to this Northstar.")).await; self.look().await; self.publish(); return; }
        let mut wants = Vec::new();
        if let (Some(j), Some(n)) = (job, &need) { wants.push((Want { place: j.place, fits: self.fits(n), holder: false, person: false }, n.clone(), Some(j.id.clone()))); }
        if let Some(w) = &self.wish { wants.push((Want { place: w.place, fits: self.fits(&w.need) && self.same_as_set(&w.need), holder: w.holder.as_ref().is_some_and(|h| self.holds.is_empty() || self.holds.contains(h)), person: true }, w.need.clone(), None)); }
        let l: Vec<Want> = wants.iter().map(|w| w.0).collect();
        let v = View { card: self.card(), working: self.working.is_some(), held: !self.holds.is_empty(), talking: self.e.talks.busy(), stopped: self.stopped, wants: &l };
        match plan::next(&v) {
            Step::Rest => {}
            Step::Change(i) => if let Some((_, n, id)) = wants.get(i) {
                if let Some(id) = id.clone() && let Err(e) = self.store(move |d| d.move_job(&id, State::Loading, |_| {})).await { self.not_now(&e); return; }
                self.look().await;
                self.trouble = None;
                self.change(Some((n.clone(), id.clone()))).await;
            },
            Step::Go(i) => match wants.into_iter().nth(i) { Some((_, n, Some(id))) => self.work(id, n), Some((_, n, None)) => { if n == Need::Code && !self.e.code_is_up(&self.same()).await { self.change(Some((n, None))).await; } else { self.wish = None; if n.talks() { if self.loaded != Some(Need::Talk) { self.loaded = Some(n); } self.e.talks.touch(); } } } None => {} },
        }
        self.publish();
    }
    /// The settings of a language model can have changed since it was loaded.
    fn same_as_set(&self, n: &Need) -> bool { !n.talks() || self.loaded == Some(Need::Talk) || spec::of(&self.e.root, &self.e.card, n).is_ok_and(|s| spec::same(&s) == self.same()) }
    /// A job that is under way in the store, and nobody works on it: the store failed when it ended. As after a crash.
    async fn left_over(&mut self) -> Result<(), Fault> {
        let mine = self.working.as_ref().map(|w| w.id.clone());
        if !self.line.iter().any(|j| matches!(j.state, State::Running | State::Saving) && Some(&j.id) != mine.as_ref()) { return Ok(()); }
        let ended = self.ended.clone();
        let done = self.store(move |d| { for i in ended { d.move_job(&i, State::Stopped, |_| {})?; } d.pick_up_jobs(mine.as_deref()) }).await?;
        self.ended.clear();
        for j in done { self.e.tell(Event::Made(j)); }
        self.look().await;
        Ok(())
    }
    fn not_now(&mut self, e: &Fault) { log::line(&format!("the waiting list: {e}")); self.rest = Some(Instant::now()); self.publish(); }

    /// Puts something else on the card (None: nothing), in a task of its own.
    async fn change(&mut self, to: Option<(Need, Option<String>)>) {
        self.turn += 1;
        let (turn, stop) = (self.turn, CancellationToken::new());
        let (need, job) = to.map_or((None, None), |(n, j)| (Some(n), j));
        self.moving = Some(Moving { turn, to: need.clone(), stop: stop.clone(), since: Instant::now(), job });
        self.loaded = None;
        self.silent = 0;
        let (e, tx, running) = (self.e.clone(), self.tx.clone(), std::mem::take(&mut self.running));
        let stuck = need.as_ref().is_some_and(|_| running.iter().any(|r| r.ended.borrow().is_some()));
        tokio::spawn(async move { let mut m = Moved { running, r: Ok(()) }; m.r = change(&e, &mut m.running, need.as_ref(), stuck, &stop).await; let _ = tx.send(Msg::Moved(turn, Box::new(m))); });
    }
    async fn moved(&mut self, m: Moved) {
        let Some(Moving { to, stop, job, .. }) = self.moving.take() else { return };
        self.running = m.running;
        for r in &self.running { self.watch(r); }
        self.probed = Instant::now();
        match m.r {
            Ok(()) => { self.loaded = to; if self.loaded.as_ref().is_some_and(Need::talks) { self.e.talks.touch(); } }
            // Called off: whoever did that has said what comes next. The job (if it wasn't stopped) waits on.
            Err(_) if stop.is_cancelled() => { if let Some(id) = job { let _ = self.store(move |d| d.move_job(&id, State::Waiting, |_| {})).await; } }
            Err(why) => {
                log::line(&format!("could not load {}: {why}", to.as_ref().map_or("nothing", Need::engine)));
                self.trouble = Some(Trouble { need: to.clone(), why: why.clone(), at: Instant::now() });
                if self.wish.as_ref().is_some_and(|w| Some(&w.need) == to.as_ref()) { self.wish = None; }
                if let Some(id) = job { let w = why.clone(); match self.store(move |d| d.fail_job(&id, &w)).await { Ok(Some(j)) => self.e.tell(Event::Failed(j, why)), Ok(None) => {} Err(e) => self.not_now(&e) } }
            }
        }
        self.look().await;
    }
    fn watch(&self, r: &Running) {
        let (mut ended, tx, port) = (r.ended.clone(), self.tx.clone(), r.at.port);
        tokio::spawn(async move { if ended.wait_for(Option::is_some).await.is_ok() { let _ = tx.send(Msg::Ended(port)); } });
    }
    /// Now and then: does it still answer? Not during a job (that asks all the time) or an answer.
    fn probe(&mut self) {
        if self.probed.elapsed() < PROBE || self.working.is_some() || self.moving.is_some() || self.e.talks.now() > 0 { return; }
        self.probed = Instant::now();
        for r in &self.running {
            let (at, tx, port) = (r.at.clone(), self.tx.clone(), r.at.port);
            let path = if r.name == "image" { "/v1/models" } else { "/health" };
            tokio::spawn(async move { let ok = at.ask(Method::GET, path, None, PROBE.min(Duration::from_secs(8))).await.is_ok(); let _ = tx.send(Msg::Probed(port, ok)); });
        }
    }

    fn work(&mut self, id: String, need: Need) {
        let name = match need { Need::Voice => "voice", Need::Music => "music", _ => "image" };
        let Some(r) = self.running.iter().find(|r| r.name == name) else { return };
        let (e, tx, at, mut ended, stop, after) = (self.e.clone(), self.tx.clone(), r.at.clone(), r.ended.clone(), CancellationToken::new(), Arc::new(Mutex::new(After::Stop)));
        let model = if let Need::Image(p) = &need { if p.is_empty() { String::new() } else { Models::read(&e.root).map(|m| m.label(p)).unwrap_or_default() } } else { r.model.clone() };
        self.working = Some(Working { id: id.clone(), stop: stop.clone(), after, need });
        if let Ok(mut p) = e.progress.lock() { p.clear(); }
        tokio::spawn(async move {
            let d = e.data.clone();
            let i = id.clone();
            let begun = tokio::task::spawn_blocking(move || { let ask = d.job_ask(&i)?; Ok::<_, Fault>((d.move_job(&i, State::Running, |j| { let n = j.tries() + 1; j.body.insert("tries".into(), n.into()); j.body.insert("started".into(), crate::data::now().into()); })?, ask)) }).await;
            let done = match begun {
                Ok(Ok((Some(job), Some(ask)))) => {
                    let made = tokio::select! { m = work::make(&e.data, &job, ask, &at, &model, &e.progress, &stop) => m, () = async { let _ = ended.wait_for(Option::is_some).await; } => work::End::Hangs(String::new()) };
                    finish(&e, job, made).await
                }
                Ok(Ok((None, _))) => Done::Stopped { clean: true },
                Ok(Ok((Some(_), None))) => { let why = "What was asked for can't be read any more."; let (d, i) = (e.data.clone(), id.clone()); let j = tokio::task::spawn_blocking(move || d.fail_job(&i, why)).await; Done::Failed(j.ok().and_then(Result::ok).flatten(), why.into()) }
                Ok(Err(f)) => Done::NotNow(f.0),
                Err(_) => Done::NotNow("the store did not answer".into()),
            };
            let _ = tx.send(Msg::Worked(id, Box::new(done)));
        });
    }
    async fn worked(&mut self, id: String, d: Done) {
        let Some(w) = self.working.take() else { return };
        if let Ok(mut p) = self.e.progress.lock() { p.clear(); }
        let mut end = false;
        let after = w.after.lock().map_or(After::Back, |a| *a);
        match d {
            Done::Made(j) => self.e.tell(Event::Made(j)),
            Done::Failed(j, why) => { log::line(&format!("job {id} failed: {why}")); if let Some(j) = j { self.e.tell(Event::Failed(j, why)); } }
            Done::Hangs(j, why) => {
                let why = self.running.iter().find(|r| r.ended.borrow().is_some()).map_or(why, Running::why);
                log::line(&format!("job {id} failed: {why}"));
                let (i, t) = (id.clone(), why.clone());
                match self.store(move |d| d.fail_job(&i, &t)).await { Ok(j2) => if let Some(j) = j2.or(j) { self.e.tell(Event::Failed(j, why)); }, Err(e) => self.not_now(&e) }
                end = true;
            }
            Done::Stopped { clean } => { end = !clean; let i = id.clone(); let r = if !matches!(after, After::Stop) { self.behind(&i).await } else { self.store(move |d| d.move_job(&i, State::Stopped, |_| {}).map(|_| ())).await }; if let Err(e) = r { if matches!(after, After::Stop) { self.ended.push(id.clone()); } self.not_now(&e); } }
            Done::NotNow(t) => self.not_now(&Fault(t)),
        }
        self.look().await;
        let free = matches!(after, After::Off); // also when it was done in that very moment
        if end || free || self.running.iter().any(|r| r.ended.borrow().is_some()) { self.change(None).await; }
    }
    /// Back into the line: behind the one that goes first now, else where it was.
    async fn behind(&self, id: &str) -> Result<(), Fault> {
        let id = id.to_string();
        self.store(move |d| { let first = d.line()?.into_iter().find(|j| j.state == State::Waiting).map(|j| j.id); let before = match (&first, d.job(&id)?) { (Some(f), Some(me)) => d.job(f)?.is_some_and(|f| f.place < me.place), _ => false }; d.job_back(&id, first.as_deref().filter(|_| before)) }).await
    }
    async fn end_all(&mut self, rx: &mut mpsc::UnboundedReceiver<Msg>) {
        // Where a job is stays in the store: the next start puts it back into the line.
        if let Some(m) = self.moving.take() { m.stop.cancel(); while let Some(x) = rx.recv().await { if let Msg::Moved(turn, x) = x && turn == m.turn { self.running = x.running; break; } } }
        for r in self.running.drain(..).chain(self.speech.take()) { let _ = r.stop().await; }
    }
    fn publish(&mut self) {
        let stage = match self.card() { Card::Off => Stage::Off, Card::Moving => match &self.moving { Some(Moving { to: Some(_), .. }) => Stage::Loading, _ => Stage::Stopping }, Card::Ready => Stage::Ready, Card::Stuck => Stage::Stuck };
        let busy = self.working.is_some() || stage == Stage::Loading || self.e.talks.now() > 0 || self.e.keep_awake.load(std::sync::atomic::Ordering::SeqCst);
        if !busy { self.awake = None; } else if self.awake.is_none() { self.awake = platform::Awake::new("Northstar is making something"); }
        // The job at work wrote that down by itself: the list here is from before.
        let mut line = self.line.clone();
        if let Some(j) = self.working.as_ref().and_then(|w| line.iter_mut().find(|j| j.id == w.id)) && j.state != State::Saving { j.state = State::Running; }
        let s = Seen {
            stage, loaded: self.loaded.clone(), to: self.moving.as_ref().and_then(|m| Some((m.to.clone()?, m.since))), wish: self.wish.as_ref().map(|w| w.need.clone()),
            at: self.running.iter().map(|r| (r.name, r.at.clone())).collect::<HashMap<_, _>>(), speech_at: self.speech.as_ref().map(|r| r.at.clone()), speech: self.speech_say.clone(), models: self.running.iter().map(|r| (r.name, r.model.clone())).collect(), pids: self.running.iter().chain(&self.speech).flat_map(|r| r.pids().into_iter().map(|p| (p, r.name))).collect(),
            same: self.same(), working: self.working.as_ref().map(|w| (w.id.clone(), w.need.clone())), holds: self.holds.clone(), stopped: self.stopped, trouble: self.trouble.clone(), line,
        };
        self.seen.send_replace(Arc::new(s));
    }
}

/// Ends what is in the way, then starts what is missing, in order. What stays loaded stays in `running`.
async fn change(e: &Engines, running: &mut Vec<Running>, need: Option<&Need>, broken: bool, stop: &CancellationToken) -> Result<(), String> {
    let want: Vec<Spec> = match need { Some(n) => spec::of(&e.root, &e.card, n)?, None => Vec::new() };
    // Talk's voice loads first and the Chat model takes the room that is left: a Chat model that is there already goes too.
    let all = running.len();
    let keeps = |r: &Running| !broken && r.ended.borrow().is_none() && want.iter().any(|s| s.name == r.name && s.same == r.same) && (want.len() == 1 || all == want.len() || r.name == "voice");
    let (stay, go): (Vec<_>, Vec<_>) = std::mem::take(running).into_iter().partition(|r| keeps(r));
    *running = stay;
    for r in go { if let Err(t) = r.stop().await { running.push(r); return Err(t); } } // nothing else starts beside it
    let mut fresh = Vec::new();
    for s in &want {
        if running.iter().any(|r| r.name == s.name) { continue; }
        let mut s = s.clone();
        s.env.extend(e.pin().await);
        match launch::start(e, &s, running.iter().any(|r| r.name == "voice"), stop).await { Ok(r) => { fresh.push(r.name); running.push(r); } Err(t) => { for r in running.drain(..) { let _ = r.stop().await; } return Err(t); } }
    }
    let r = match need {
        Some(Need::Image(p)) if !p.is_empty() => picture_model(e, running, p, stop).await,
        Some(Need::Code) => e.open_code(&want.iter().map(|s| s.same.clone()).collect::<Vec<_>>().join("\n")).await,
        _ => Ok(()),
    };
    // Its model can't be used: an engine with nothing in it helps nobody. OpenCode is another matter: the model is fine.
    if r.is_err() && !matches!(need, Some(Need::Code)) { for r in running.drain(..) { let _ = r.stop().await; } }
    r
}
/// Has sd-server load a picture model from the list.
async fn picture_model(e: &Engines, running: &[Running], name: &str, stop: &CancellationToken) -> Result<(), String> {
    let m = Models::read(&e.root)?;
    if m.at_start(name) { return Ok(()); }
    let body = m.load(&e.root, name)?;
    let r = running.iter().find(|r| r.name == "image").ok_or("The image engine is gone.")?;
    let mut again = false;
    loop {
        let (code, b) = tokio::select! { a = r.at.ask(Method::POST, "/sdcpp/v1/models/load", Some(&body), Duration::from_secs(900)) => a.map_err(|_| r.why())?, () = stop.cancelled() => return Err(run::CALLED_OFF.into()) };
        if code == StatusCode::OK { return Ok(()); }
        let t = String::from_utf8_lossy(&b).into_owned();
        // It lists the files when it starts: one that came since is new to it, once.
        if code == StatusCode::BAD_REQUEST && t.contains("unknown model") && !again { again = true; let _ = r.at.ask(Method::POST, "/sdcpp/v1/models/refresh", Some(&json!({})), Duration::from_secs(60)).await; continue; }
        if code == StatusCode::NOT_FOUND { return Err(format!("This image engine is too new for Northstar. Delete the folder {} and run Install.cmd again: it gets the version that works.", e.root.join("sd").display())); }
        return Err(run::reason(&m.label(name), &t, &format!("HTTP {}", code.as_u16())));
    }
}
/// What was made goes to the disk and into the gallery.
async fn finish(e: &Arc<Engines>, job: Job, made: work::End) -> Done {
    let fail = |why: String| { let (d, id, w) = (e.data.clone(), job.id.clone(), why.clone()); async move { let j = tokio::task::spawn_blocking(move || d.fail_job(&id, &w)).await.ok().and_then(Result::ok).flatten(); Done::Failed(j, why) } };
    match made {
        work::End::Made(l) => {
            let (d, j) = (e.data.clone(), job.clone());
            match tokio::task::spawn_blocking(move || save::keep(&d, &j, l)).await {
                Ok(Ok(Ok(Some(j)))) => Done::Made(j),
                Ok(Ok(Ok(None))) => Done::Stopped { clean: true },
                Ok(Err(f)) => Done::NotNow(f.0), // the store: what was made is there, and `left_over` ends it
                Ok(Ok(Err(f))) => { log::line(&format!("job {}: {f}", job.id)); fail(save::trouble(&f)).await }
                Err(_) => fail("Northstar could not save this. The log (front-door.log) says more.".into()).await,
            }
        }
        work::End::Failed(why) => fail(why).await,
        work::End::Hangs(why) => Done::Hangs(Some(job), why),
        work::End::Stopped { clean } => Done::Stopped { clean },
    }
}
