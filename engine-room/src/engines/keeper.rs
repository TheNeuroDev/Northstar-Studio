//! The one that decides. Everybody who wants something from the graphics card tells this task, and it does one step at a time:
//! end an engine, start one, begin a job (plan.rs says which). It never waits for a step itself, so it always answers at once.
use super::{Engines, Event, Need, Seen, Stage, Trouble, parts, plan::{self, Card, Step, View, Want}, run::{self, Running}, save, spec::{self, Models, Spec}, work};
use crate::{data::{Fault, jobs::{Job, State}, settings}, log, models::launch, platform};
use axum::http::{Method, StatusCode};
use serde_json::json;
use std::{collections::HashMap, sync::Arc, time::{Duration, Instant}};
use tokio::sync::{mpsc, oneshot, watch};
use tokio_util::sync::CancellationToken;

/// A page that waits for an engine asks again every few seconds, in a hidden tab about once a minute. When it stops asking (closed, locked phone) its wish ends.
const WISH: Duration = Duration::from_secs(if cfg!(test) { 3 } else { 75 });
/// The card stays with a program that had it freed by force until it says "hold". It asks several times a second.
const RESERVED: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 30 });
/// How often "in use" is written down while something works.
const IN_USE: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 300 });
/// A finished job whose files can't be looked at now: the next look.
const AGAIN: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 60 });
/// Manage has the card while it puts another version of an engine in (manage\updates.rs). The old gateway's list of holders doesn't know this one.
pub const UPDATE: &str = "update";
pub const FREED: &str = "The graphics card is kept free until you ask again.";
const PROBE: Duration = Duration::from_millis(if cfg!(test) { 200 } else { 10_000 });
/// After the store could not be written: not again at once.
const REST: Duration = Duration::from_millis(if cfg!(test) { 300 } else { 5000 });

#[derive(Debug, PartialEq, Eq)]
pub enum UseSay { Ready, Coming, /// Something else is being made. The wish waits in the line.
    Busy, No(String) }
#[derive(Debug, PartialEq, Eq)]
pub enum FreeSay { Free, Coming, Busy }
/// Who asks. Everybody has a wish of their own: a page, an answer in Chat that waits for its model, a program of the old gateway.
#[derive(Clone, Debug, Default)]
pub struct By { pub who: String, /// A person's press. Only that starts a line that was stopped, or tries again what failed.
    pub person: bool, /// Not a new press: the same one, still waiting.
    pub again: bool }
impl By {
    pub fn person(who: impl Into<String>) -> By { By { who: who.into(), person: true, again: false } }
    pub fn program(who: impl Into<String>) -> By { By { who: who.into(), person: false, again: false } }
    pub fn again(self, again: bool) -> By { By { again, ..self } }
}
impl From<Option<String>> for By { fn from(holder: Option<String>) -> By { holder.map_or_else(|| By::person(""), By::program) } }
pub enum Msg {
    /// The store has a new job, or one was moved.
    Look,
    /// The same, and nobody pressed anything (the Code agent's job): a line that was stopped stays so, and the job waits in it.
    LookOnly,
    Use { need: Need, force: bool, by: By, say: oneshot::Sender<UseSay> },
    /// It doesn't want that any more.
    Unwish(String),
    Free { force: bool, holder: Option<String>, say: oneshot::Sender<FreeSay> },
    Stop { id: String, say: oneshot::Sender<Result<bool, Fault>> },
    First { id: String, say: oneshot::Sender<Result<bool, Fault>> },
    /// A program of the old gateway wants to work with what is loaded (None: with the free card). True: it has the card now.
    Hold { who: String, with: Option<Need>, say: oneshot::Sender<bool> },
    /// All that still hold it. Said again every few seconds.
    Holds(Vec<String>),
    /// This one is done with it. What went wrong while it tried something out is nobody else's trouble.
    Release(String),
    /// Ends Talk's hearing. It starts again when Talk needs it.
    SpeechOff(oneshot::Sender<()>),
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
/// `ended`: a person stopped it, and nothing that comes later brings it back. Called off without that, it goes into the line again.
/// `off`: the card is to be free then.
struct Working { id: String, stop: CancellationToken, ended: bool, off: bool, need: Need }
pub enum Done { Made(Job), Failed(Option<Job>, String), Hangs(Option<Job>, String), Stopped { clean: bool }, NotNow(String) }
/// The step that is under way: what is to be on the card then, and the job it is for.
struct Moving { turn: u64, to: Option<Need>, stop: CancellationToken, since: Instant, job: Option<String>, /// The card was freed meanwhile.
    free: bool }
struct Wish { by: By, need: Need, place: f64, until: Instant }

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
    /// One for each who asks, the oldest first.
    wishes: Vec<Wish>,
    holds: Vec<String>,
    /// Who had the card freed by force, and gets it next.
    first: Option<(String, Instant)>,
    stopped: bool,
    trouble: Option<Trouble>,
    /// How often in a row it did not answer.
    silent: u32,
    probed: Instant,
    rest: Option<Instant>,
    looked: Option<Instant>,
    in_use: Instant,
    speech: Option<Running>,
    speech_say: (&'static str, String),
    awake: Option<platform::Awake>,
    line: Vec<Job>,
    /// Stopped by a person, and the store could not write that down yet.
    ended: Vec<String>,
}

impl Keeper {
    pub fn new(e: Arc<Engines>, tx: mpsc::UnboundedSender<Msg>, seen: watch::Sender<Arc<Seen>>, stopped: bool) -> Keeper {
        Keeper { e, tx, seen, running: Vec::new(), loaded: None, moving: None, turn: 0, working: None, wishes: Vec::new(), holds: Vec::new(), first: None, stopped, trouble: None, silent: 0, probed: Instant::now(), rest: None, looked: None, in_use: Instant::now(), speech: None, speech_say: ("off", String::new()), awake: None, line: Vec::new(), ended: Vec::new() }
    }
    pub async fn keep(mut self, mut rx: mpsc::UnboundedReceiver<Msg>) {
        self.look().await;
        self.step().await;
        loop {
            let soon = if self.line.is_empty() && self.wishes.is_empty() { Duration::from_secs(3) } else { Duration::from_millis(500) };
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
    /// What is being made stops, and goes back into the line (unless a person stopped it before).
    fn call_off(&self) { if let Some(w) = &self.working { w.stop.cancel(); } }
    /// So that jobs that wait know after a restart whether Northstar was in use until then.
    async fn in_use(&mut self) {
        self.in_use = Instant::now();
        if let Err(e) = self.store(|d| settings::set(&*d.db()?, "store", "engines in use", &json!(crate::data::now()))).await { log::line(&format!("the waiting list: {e}")); }
    }
    fn held(&self) -> bool { !self.holds.is_empty() || self.first.is_some() }

    async fn hear(&mut self, m: Msg) {
        match m {
            Msg::Look => { self.set_stopped(false).await; self.look().await; }
            Msg::LookOnly => self.look().await,
            Msg::Use { need, force, by, say } => { let r = self.wants(need, force, by).await; self.publish(); let _ = say.send(r); } // whoever hears "ready" sees it in the status too
            Msg::Unwish(who) => self.wishes.retain(|w| w.by.who != who),
            Msg::Free { force, holder, say } => {
                let mine = holder.is_some() && self.holds.iter().all(|h| Some(h) == holder.as_ref());
                let busy = self.working.is_some() || (!self.holds.is_empty() && !mine) || self.e.talks.now() > 0;
                if busy && !force { let _ = say.send(FreeSay::Busy); return; }
                if holder.is_none() { self.set_stopped(true).await; self.wishes.clear(); self.first = None; }
                if force {
                    self.call_off();
                    if let Some(w) = &mut self.working { w.off = true; }
                    self.e.talks.stop_all();
                    if !mine && !self.holds.is_empty() { self.let_go(); }
                    if let Some(h) = holder { self.first = Some((h, Instant::now() + RESERVED)); }
                }
                if let Some(m) = &mut self.moving { m.stop.cancel(); m.free = true; }
                let off = self.running.is_empty() && self.moving.is_none();
                // A job that was just stopped gives its engine back first (`worked`).
                if !off && self.working.is_none() && self.moving.is_none() { self.change(None).await; }
                self.publish();
                let _ = say.send(if off { FreeSay::Free } else { FreeSay::Coming });
            }
            Msg::Stop { id, say } => {
                if let Some(w) = self.working.as_mut().filter(|w| w.id == id) { w.ended = true; w.stop.cancel(); let _ = say.send(Ok(true)); return; }
                let i = id.clone();
                let r = self.store(move |d| d.move_job(&i, State::Stopped, |_| {}).map(|j| j.is_some())).await;
                self.look().await;
                // Its engine was on the way for this job alone: nobody needs it now.
                if r.as_ref().is_ok_and(|x| *x) && let Some(m) = &self.moving && m.job.as_ref() == Some(&id) { m.stop.cancel(); }
                let _ = say.send(r);
            }
            Msg::First { id, say } => {
                self.set_stopped(false).await;
                if self.working.as_ref().is_some_and(|w| w.id == id && !w.ended) || self.moving.as_ref().is_some_and(|m| m.job.as_ref() == Some(&id) && !m.stop.is_cancelled()) { let _ = say.send(Ok(true)); return; }
                let i = id.clone();
                let r = self.store(move |d| d.job_first(&i)).await;
                self.look().await;
                if r.as_ref().is_ok_and(|x| *x) {
                    let (place, need) = self.line.iter().find(|j| j.id == id).map_or((0.0, None), |j| (j.place, j.need()));
                    for w in &mut self.wishes { w.place = w.place.max(place + 0.5); }
                    self.call_off();
                    self.e.talks.stop_all();
                    if !self.holds.is_empty() { self.let_go(); }
                    self.gives_way(need.as_ref()).await;
                }
                let _ = say.send(r);
            }
            Msg::Hold { who, with, say } => {
                let free = self.working.is_none() && self.moving.is_none() && self.holds.iter().all(|h| *h == who) && self.first.as_ref().is_none_or(|f| f.0 == who);
                let there = match &with { Some(n) => !self.running.is_empty() && self.fits(n), None => true };
                let ok = free && there;
                if ok { self.first = None; if !self.holds.contains(&who) { log::line(&format!("{who} has the graphics card")); self.holds.push(who); } self.set_stopped(false).await; }
                self.publish();
                let _ = say.send(ok);
            }
            Msg::Holds(l) => { self.holds.retain(|h| h == UPDATE || l.contains(h) || { log::line(&format!("{h} gave the graphics card back")); false }); }
            Msg::Release(who) => if self.holds.contains(&who) { self.holds.retain(|h| *h != who); self.wishes.retain(|w| w.by.who != who); self.e.talks.done_with(&who); self.trouble = None; log::line(&format!("{who} gave the graphics card back")); self.publish(); },
            Msg::SpeechOff(say) => { if let Some(r) = self.speech.take() { let _ = r.stop().await; } self.speech_say = ("off", String::new()); let _ = say.send(()); }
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
                log::line(&log::kind(&why));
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

    /// Something else goes first now: what is being loaded for another one is not waited for, and that one waits again.
    async fn gives_way(&mut self, to: Option<&Need>) {
        let Some(m) = &mut self.moving else { return };
        if m.to.is_some() && m.to.as_ref() != to { m.stop.cancel(); }
        if let Some(id) = m.job.take() { let r = self.store(move |d| d.move_job(&id, State::Waiting, |_| {})).await; if let Err(e) = r { self.not_now(&e); } self.look().await; }
    }
    async fn wants(&mut self, need: Need, force: bool, by: By) -> UseSay {
        let holds = self.holds.contains(&by.who);
        if by.person && !by.again { self.set_stopped(false).await; }
        // Changed settings count at once: the same words can mean another model now.
        if let Err(t) = spec::of(&self.e.root, &self.e.card, &need) { self.trouble = Some(Trouble { need: Some(need), why: t.clone(), at: Instant::now() }); self.wishes.retain(|w| w.by.who != by.who); return UseSay::No(t); }
        if self.card() == Card::Ready && self.fits(&need) && self.same_as_set(&need) && (need != Need::Code || self.e.code_is_up(&self.same()).await) {
            self.serves(need, &by.who);
            self.wishes.retain(|w| w.by.who != by.who);
            return UseSay::Ready;
        }
        // Whoever still waits hears what went wrong meanwhile. Only a new press loads it again.
        let no = if self.stopped && !holds { Some(FREED.to_string()) } else if by.again { self.trouble.as_ref().filter(|t| t.need.as_ref() == Some(&need)).map(|t| t.why.clone()) } else { None };
        if let Some(t) = no { self.wishes.retain(|w| w.by.who != by.who); return UseSay::No(t); }
        if self.trouble.as_ref().is_some_and(|t| t.need.as_ref() == Some(&need)) { self.trouble = None; }
        let places = || self.line.iter().map(|j| j.place);
        let place = if force { places().chain(self.wishes.iter().map(|w| w.place)).fold(0.0, f64::min) - 1.0 } else if let Some(w) = self.wishes.iter().find(|w| w.by.who == by.who && w.need == need) { w.place } else { places().fold(0.0, f64::max) + 0.5 };
        let ahead = !holds && (self.working.is_some() || self.held() || (self.card() == Card::Ready && self.e.talks.busy(Some(&by)))
            || self.line.iter().any(|j| matches!(j.state, State::Waiting | State::Loading) && j.place < place)
            || self.wishes.iter().take_while(|w| w.by.who != by.who).any(|w| w.need != need && w.place <= place));
        let until = Instant::now() + WISH;
        if let Some(w) = self.wishes.iter_mut().find(|w| w.by.who == by.who && w.need == need) { w.place = place; w.until = until; } else { self.wishes.retain(|w| w.by.who != by.who); self.wishes.push(Wish { by, need: need.clone(), place, until }); }
        if force {
            self.call_off();
            self.e.talks.stop_all();
            if !self.holds.is_empty() && !holds { self.let_go(); }
            self.gives_way(Some(&need)).await;
        }
        if ahead && !force { UseSay::Busy } else { UseSay::Coming }
    }
    /// What is loaded is used for this now.
    fn serves(&mut self, need: Need, who: &str) {
        if need.talks() && self.loaded != Some(Need::Talk) { self.loaded = Some(need); }
        if self.loaded.as_ref().is_some_and(Need::talks) { self.e.talks.ready_for(who); }
    }

    /// All who waited for this have it now.
    fn served(&mut self, need: Need) { let who = self.wishes.iter().find(|w| w.need == need).map(|w| w.by.who.clone()).unwrap_or_default(); self.wishes.retain(|w| w.need != need); self.serves(need, &who); }

    async fn step(&mut self) {
        self.wishes.retain(|w| w.until > Instant::now());
        if self.first.as_ref().is_some_and(|f| f.1 < Instant::now()) { self.first = None; }
        if self.in_use.elapsed() > IN_USE && (self.working.is_some() || self.moving.is_some() || self.e.talks.now() > 0) { self.in_use().await; }
        if self.rest.is_some_and(|t| t.elapsed() < REST) { self.publish(); return; }
        self.rest = None;
        if let Err(e) = self.left_over().await { self.not_now(&e); return; }
        // What needs a part that is still being installed keeps its place, and the others go on.
        let job = self.line.iter().find(|j| matches!(j.state, State::Waiting | State::Loading) && !j.need().is_some_and(|n| parts::coming(&self.e.root, &n)));
        let need = job.and_then(Job::need);
        // A job whose need can't be read any more would hold up all the others.
        if let (Some(j), None) = (job, &need) { let id = j.id.clone(); let _ = self.store(move |d| d.fail_job(&id, "This version of Northstar doesn't know this job's engine.")).await; self.look().await; self.publish(); return; }
        let mut wants = Vec::new();
        if let (Some(j), Some(n)) = (job, &need) { wants.push((Want { place: j.place, fits: self.fits(n), holder: false, person: false, waits: self.e.talks.busy(None) }, n.clone(), Some(j.id.clone()))); }
        for w in &self.wishes { wants.push((Want { place: w.place, fits: self.fits(&w.need) && self.same_as_set(&w.need), holder: self.holds.contains(&w.by.who), person: w.by.person, waits: self.e.talks.busy(Some(&w.by)) }, w.need.clone(), None)); }
        let l: Vec<Want> = wants.iter().map(|w| w.0).collect();
        let v = View { card: self.card(), working: self.working.is_some(), held: self.held(), stopped: self.stopped, wants: &l };
        match plan::next(&v) {
            Step::Rest => {}
            Step::Change(i) => if let Some((_, n, id)) = wants.get(i) {
                if let Some(id) = id.clone() && let Err(e) = self.store(move |d| d.move_job(&id, State::Loading, |_| {})).await { self.not_now(&e); return; }
                self.look().await;
                if self.trouble.as_ref().is_some_and(|t| t.need.as_ref() == Some(n)) { self.trouble = None; }
                self.change(Some((n.clone(), id.clone()))).await;
            },
            Step::Go(i) => match wants.into_iter().nth(i) {
                Some((_, n, Some(id))) => self.work(id, n),
                Some((_, n, None)) => if n == Need::Code && !self.e.code_is_up(&self.same()).await { self.change(Some((n, None))).await; } else { self.served(n); },
                None => {}
            },
        }
        self.publish();
    }
    /// The settings of a language model can have changed since it was loaded.
    fn same_as_set(&self, n: &Need) -> bool { !n.talks() || self.loaded == Some(Need::Talk) || spec::of(&self.e.root, &self.e.card, n).is_ok_and(|s| spec::same(&s) == self.same()) }
    /// A job that is under way in the store, and nobody works on it: the store failed when it ended. As after a crash.
    async fn left_over(&mut self) -> Result<(), Fault> {
        let mine = self.working.as_ref().map(|w| w.id.clone()).or_else(|| self.moving.as_ref().and_then(|m| m.job.clone()));
        let left = |s: &Self| s.line.iter().any(|j| matches!(j.state, State::Running | State::Saving) && Some(&j.id) != mine.as_ref());
        if self.looked.is_some_and(|t| t.elapsed() < AGAIN) || !left(self) { return Ok(()); }
        let (ended, not) = (self.ended.clone(), mine.clone());
        let done = self.store(move |d| { for i in ended { d.move_job(&i, State::Stopped, |_| {})?; } d.pick_up_jobs(not.as_deref()) }).await?;
        self.ended.clear();
        for j in done { self.e.tell(Event::Made(j)); }
        self.look().await;
        // One whose files can't be read right now stays. The others go on, and it is looked at again in a while.
        self.looked = left(self).then(Instant::now);
        Ok(())
    }
    fn not_now(&mut self, e: &Fault) { log::line(&format!("the waiting list: {e}")); self.rest = Some(Instant::now()); self.publish(); }

    /// Puts something else on the card (None: nothing), in a task of its own.
    async fn change(&mut self, to: Option<(Need, Option<String>)>) {
        self.turn += 1;
        let (turn, stop) = (self.turn, CancellationToken::new());
        let (need, job) = to.map_or((None, None), |(n, j)| (Some(n), j));
        self.moving = Some(Moving { turn, to: need.clone(), stop: stop.clone(), since: Instant::now(), job, free: false });
        self.loaded = None;
        self.silent = 0;
        let (e, tx, running) = (self.e.clone(), self.tx.clone(), std::mem::take(&mut self.running));
        let stuck = need.as_ref().is_some_and(|_| running.iter().any(|r| r.ended.borrow().is_some()));
        tokio::spawn(async move { let mut m = Moved { running, r: Ok(()) }; m.r = change(&e, &mut m.running, need.as_ref(), stuck, &stop).await; let _ = tx.send(Msg::Moved(turn, Box::new(m))); });
    }
    async fn moved(&mut self, m: Moved) {
        let Some(Moving { to, stop, job, free, .. }) = self.moving.take() else { return };
        self.running = m.running;
        for r in &self.running { self.watch(r); }
        self.probed = Instant::now();
        let off = stop.is_cancelled();
        // Called off: whoever did that has said what comes next. The job (if it wasn't stopped) waits on.
        if off && let Some(id) = job.clone() { let _ = self.store(move |d| d.move_job(&id, State::Waiting, |_| {})).await; }
        match m.r {
            Ok(()) => if let Some(n) = to { self.loaded = Some(n.clone()); if !off && self.wishes.iter().any(|w| w.need == n) { self.served(n); } },
            Err(why) => {
                // Only Code's workspace did not open: its model is there.
                if to == Some(Need::Code) && !self.running.is_empty() && self.same_as_set(&Need::Code) { self.loaded.clone_from(&to); }
                if !off {
                    log::line(&format!("could not load {}: {}", to.as_ref().map_or("nothing", Need::engine), log::kind(&why)));
                    self.trouble = Some(Trouble { need: to.clone(), why: why.clone(), at: Instant::now() });
                    self.wishes.retain(|w| Some(&w.need) != to.as_ref());
                    // The card can't be freed: that is no fault of this job, and the next ones would all fail the same way. The line waits.
                    if why.contains(run::STAYS) { self.set_stopped(true).await; if let Some(id) = job { let _ = self.store(move |d| d.move_job(&id, State::Waiting, |_| {})).await; } }
                    else if let Some(id) = job { let w = why.clone(); match self.store(move |d| d.fail_job(&id, &w)).await { Ok(Some(j)) => self.e.tell(Event::Failed(j, why)), Ok(None) => {} Err(e) => self.not_now(&e) } }
                }
            }
        }
        if free && !self.running.is_empty() { self.change(None).await; }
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
        let (e, tx, at, mut ended, stop) = (self.e.clone(), self.tx.clone(), r.at.clone(), r.ended.clone(), CancellationToken::new());
        let model = if let Need::Image(p) = &need { if p.is_empty() { String::new() } else { Models::read(&e.root).map(|m| m.label(p)).unwrap_or_default() } } else { r.model.clone() };
        self.working = Some(Working { id: id.clone(), stop: stop.clone(), ended: false, off: false, need });
        if let Ok(mut p) = e.progress.lock() { p.clear(); }
        tokio::spawn(async move {
            let d = e.data.clone();
            let i = id.clone();
            let begun = tokio::task::spawn_blocking(move || { let ask = d.job_ask(&i)?; Ok::<_, Fault>((d.move_job(&i, State::Running, |j| { let n = j.tries() + 1; j.body.insert("tries".into(), n.into()); j.body.insert("started".into(), crate::data::now().into()); })?, ask)) }).await;
            let done = match begun {
                Ok(Ok((Some(job), Some(mut ask)))) => {
                    let with = if job.kind == "upscale" { spec::upscaler_now(&e.root, crate::data::json::text(ask.get("upscaler"))).map(|u| if let Some(o) = ask.as_object_mut() { o.insert("upscaler".into(), u.into()); }) } else { Ok(()) };
                    let made = if let Err(why) = with { work::End::Failed(why) } else { tokio::select! { m = work::make(&e.data, &job, ask, &at, &model, &e.progress, &stop) => m, () = async { let _ = ended.wait_for(Option::is_some).await; } => work::End::Hangs(String::new()) } };
                    finish(&e, job, made, &stop).await
                }
                Ok(Ok((None, _))) => Done::Stopped { clean: true },
                Ok(Ok((Some(_), None))) => { let why = "This job's request can no longer be read."; let (d, i) = (e.data.clone(), id.clone()); let j = tokio::task::spawn_blocking(move || d.fail_job(&i, why)).await; Done::Failed(j.ok().and_then(Result::ok).flatten(), why.into()) }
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
        // Called off, whatever the engine said to that.
        let d = match d { Done::Hangs(..) if w.stop.is_cancelled() => Done::Stopped { clean: false }, d => d };
        match d {
            Done::Made(j) => self.e.tell(Event::Made(j)),
            Done::Failed(j, why) => { log::line(&format!("job {id} failed: {}", log::kind(&why))); if let Some(j) = j { self.e.tell(Event::Failed(j, why)); } }
            Done::Hangs(j, why) => {
                let why = self.running.iter().find(|r| r.ended.borrow().is_some()).map_or(why, Running::why);
                log::line(&format!("job {id} failed: {}", log::kind(&why)));
                let (i, t) = (id.clone(), why.clone());
                match self.store(move |d| d.fail_job(&i, &t)).await { Ok(j2) => if let Some(j) = j2.or(j) { self.e.tell(Event::Failed(j, why)); }, Err(e) => self.not_now(&e) }
                end = true;
            }
            Done::Stopped { clean } => {
                end = !clean;
                let i = id.clone();
                let r = if w.ended { self.store(move |d| d.move_job(&i, State::Stopped, |_| {}).map(|_| ())).await } else { self.behind(&i).await };
                if let Err(e) = r { if w.ended { self.ended.push(id.clone()); } self.not_now(&e); }
            }
            Done::NotNow(t) => self.not_now(&Fault(t)),
        }
        self.in_use().await;
        self.look().await;
        // `off`: also when it was done in that very moment.
        if end || w.off || self.running.iter().any(|r| r.ended.borrow().is_some()) { self.change(None).await; }
    }
    /// Back into the line: behind the one that goes first now, else where it was.
    async fn behind(&self, id: &str) -> Result<(), Fault> {
        let id = id.to_string();
        self.store(move |d| { let first = d.line()?.into_iter().find(|j| j.state == State::Waiting).map(|j| j.id); let before = match (&first, d.job(&id)?) { (Some(f), Some(me)) => d.job(f)?.is_some_and(|f| f.place < me.place), _ => false }; d.job_back(&id, first.as_deref().filter(|_| before)) }).await
    }
    async fn end_all(&mut self, rx: &mut mpsc::UnboundedReceiver<Msg>) {
        // Where a job is stays in the store: the next start puts it back into the line.
        if let Some(m) = self.moving.take() { m.stop.cancel(); if let Some(id) = m.job { let _ = self.store(move |d| d.move_job(&id, State::Waiting, |_| {})).await; } while let Some(x) = rx.recv().await { if let Msg::Moved(turn, x) = x && turn == m.turn { self.running = x.running; break; } } }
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
            stage, loaded: self.loaded.clone(), to: self.moving.as_ref().and_then(|m| Some((m.to.clone()?, m.since))), wish: self.wishes.iter().min_by(|a, b| a.place.total_cmp(&b.place)).map(|w| w.need.clone()),
            at: self.running.iter().map(|r| (r.name, r.at.clone())).collect::<HashMap<_, _>>(), speech_at: self.speech.as_ref().map(|r| r.at.clone()), speech: self.speech_say.clone(), models: self.running.iter().map(|r| (r.name, r.model.clone())).collect(), pids: self.running.iter().chain(&self.speech).flat_map(|r| r.pids().into_iter().map(|p| (p, r.name))).collect(),
            same: self.same(), working: self.working.as_ref().map(|w| (w.id.clone(), w.need.clone())), holds: self.holds.clone(), stopped: self.stopped, trouble: self.trouble.clone(), line,
        };
        // Whoever waits for news is only woken by news.
        self.seen.send_if_modified(|old| { let new = **old != s; if new { *old = Arc::new(s); } new });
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
        Some(Need::Code) => { let same = want.iter().map(|s| s.same.clone()).collect::<Vec<_>>().join("\n"); tokio::select! { r = e.open_code(&same) => r, () = stop.cancelled() => Err(run::CALLED_OFF.into()) } }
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
        if code == StatusCode::NOT_FOUND { return Err(format!("This image engine is too new for Northstar. Delete the folder {} and add Image and video again in Settings > Add or remove features: that gets the version that works.", e.root.join("sd").display())); }
        return Err(run::reason(&m.label(name), &t, &format!("HTTP {}", code.as_u16())));
    }
}
/// What was made goes to the disk and into the gallery.
async fn finish(e: &Arc<Engines>, job: Job, made: work::End, stop: &CancellationToken) -> Done {
    let fail = |why: String| { let (d, id, w) = (e.data.clone(), job.id.clone(), why.clone()); async move { let j = tokio::task::spawn_blocking(move || d.fail_job(&id, &w)).await.ok().and_then(Result::ok).flatten(); Done::Failed(j, why) } };
    match made {
        work::End::Made(l) => {
            let (d, j, root) = (e.data.clone(), job.clone(), e.root.clone());
            match tokio::task::spawn_blocking(move || { let r = save::keep(&d, &j, l); if j.kind == "music" && matches!(r, Ok(Ok(_))) { spec::music_leaves(&root, false); } r }).await {
                Ok(Ok(Ok(Some(j)))) => Done::Made(j),
                Ok(Ok(Ok(None))) => Done::Stopped { clean: true },
                Ok(Err(f)) => Done::NotNow(f.0), // the store: what was made is there, and `left_over` ends it
                Ok(Ok(Err(f))) => { log::line(&format!("job {}: {f}", job.id)); fail(save::trouble(&f)).await }
                Err(_) => fail("Northstar could not save this. The log (front-door.log) says more.".into()).await,
            }
        }
        work::End::Failed(_) if stop.is_cancelled() => Done::Stopped { clean: false },
        work::End::Failed(why) => fail(why).await,
        work::End::Hangs(why) => Done::Hangs(Some(job), why),
        work::End::Stopped { clean } => Done::Stopped { clean },
    }
}
