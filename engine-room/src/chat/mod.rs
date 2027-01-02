//! The new Chat. Northstar keeps the conversation and writes the answers into it itself; a page only shows a chat and says what was
//! pressed. So nothing hangs on one device: a page may close, two may write at once, and all of them see the same.
//!
//!   mod.rs     which chats are open, who writes in them, and what the pages hear of it
//!   routes.rs  the addresses (/api/v1/chat/...)
//!   write.rs   one answer: waiting for the model, its words as they come, its tools, how it ends
//!   ask.rs     what the model is given: who you are to it, what was said, and as much of it as fits
//!   tools.rs   what the model may do by itself: search the web, read a page, remember something
//!   files.rs   files in a chat: which parts of a long one fit the question
pub mod ask;
pub mod files;
pub mod routes;
pub mod tools;
pub mod write;

use crate::{Door, data::{Data, Fault, Res, chats::private_id, json, now, settings, tree::web_usual}, engines::Engines, live::Live, log};
use serde_json::{Map, Value, json};
use std::{collections::{HashMap, VecDeque}, sync::{Arc, Mutex, OnceLock, Weak, atomic::{AtomicU64, Ordering::Relaxed}}, time::{Duration, Instant}};
use tokio::sync::{oneshot, watch};
use tokio_util::sync::CancellationToken;

/// What is being written right now, for whoever looks.
#[derive(Default, Clone)]
pub struct Now { /// The answer's row, 0: none.
    pub n: i64, pub text: String, pub think: String, pub step: String, /// Words that wait for your yes before they go out.
    pub asks: Option<String>, /// Another one: the text begins anew.
    turn: u64 }
/// So long is a private chat still there with no page that shows it (a phone that sleeps). Then it is gone.
const ALONE: Duration = Duration::from_secs(if cfg!(debug_assertions) { 6 } else { 600 });
/// A chat of this Chat: one that is kept (c_), or a private one (p_), which today's page and its addresses don't know.
pub fn good_id(id: &str) -> bool { crate::data::chats::good_id(id) || private_id(id) }
/// What others are told of who talks. A private chat has no name for them, and its use of the card is nobody's in particular.
fn who(id: &str) -> String { if private_id(id) { "chat".into() } else { format!("chat:{id}") } }
/// One chat that somebody looks at or that is being written in.
pub struct Room { pub id: String, news: watch::Sender<u64>, /// Grows whenever a message changed.
    sync: AtomicU64, now: Mutex<Now>, /// What is being answered, and how to stop it.
    stop: Mutex<Option<(i64, CancellationToken)>>, /// Somebody writes in here; and there is more to do after it.
    works: Mutex<(bool, bool)>, yes: Mutex<Option<(i64, oneshot::Sender<Option<String>>)>> }
impl Room {
    fn new(id: &str) -> Arc<Room> { Arc::new(Room { id: id.into(), news: watch::channel(0).0, sync: AtomicU64::new(1), now: Mutex::default(), stop: Mutex::default(), works: Mutex::default(), yes: Mutex::default() }) }
    fn ring(&self) { self.news.send_modify(|n| *n += 1); }
    /// A message is different now.
    pub fn changed(&self) { self.sync.fetch_add(1, Relaxed); self.ring(); }
    pub fn now<T>(&self, f: impl FnOnce(&mut Now) -> T) -> Option<T> { let r = self.now.lock().ok().map(|mut n| f(&mut n)); self.ring(); r }
    fn begin(&self, n: i64, text: &str, think: &str) { self.now(|w| { *w = Now { n, text: text.into(), think: think.into(), turn: w.turn + 1, ..Now::default() }; }); }
    fn end(&self) { self.now(|w| { *w = Now { turn: w.turn + 1, ..Now::default() }; }); }
    pub fn step(&self, t: &str) { if self.now.lock().is_ok_and(|n| n.step != t) { self.now(|n| n.step = t.into()); } }
    fn writes(&self) -> bool { self.stop.lock().is_ok_and(|s| s.is_some()) }
}

pub struct Chats { pub data: Arc<Data>, pub engines: Arc<Engines>, live: Arc<Live>, door: OnceLock<Weak<Door>>, rooms: Mutex<HashMap<String, Arc<Room>>>, /// Grows whenever the list of chats is different.
    sync: AtomicU64, /// The private chats: each has a store of its own in memory, and when somebody last looked at it.
    private: Mutex<HashMap<String, (Arc<Data>, Instant)>>, /// Those that ended since this program began: what still comes for one is refused, and never begins it anew.
    ended: Mutex<VecDeque<String>>, /// A test copy that has it on, whatever the settings say.
    always: bool, begun: tokio::sync::OnceCell<()> }
impl Chats {
    pub fn new(data: Arc<Data>, engines: Arc<Engines>, live: Arc<Live>, always: bool) -> Arc<Chats> { Arc::new(Chats { data, engines, live, door: OnceLock::new(), rooms: Mutex::default(), sync: AtomicU64::new(now().unsigned_abs()), private: Mutex::default(), ended: Mutex::default(), always, begun: tokio::sync::OnceCell::new() }) }
    /// Everything runs: goes on with what was left.
    pub fn start(self: &Arc<Self>, door: &Arc<Door>) {
        let _ = self.door.set(Arc::downgrade(door));
        if crate::network::offline(&door.settings.root) && let Err(e) = self.still_offline() { log::line(&format!("network mode, web search in Chat: {e}")); }
        if self.on() { let me = self.clone(); tokio::spawn(async move { me.begin().await; }); }
    }
    /// What was left by the program before this one goes on. Once, and before anything new is said: what is written from then on is ours.
    pub async fn begin(self: &Arc<Self>) {
        self.begun.get_or_init(|| async {
            match self.store(|d| d.pick_up_answers(&cut("restart"))).await { Ok(l) => for id in l { self.work(&id); }, Err(e) => log::line(&format!("the answers that were left: {e}")) }
            self.told();
        }).await;
    }
    pub fn door(&self) -> Option<Arc<Door>> { self.door.get().and_then(Weak::upgrade) }
    /// Is the new Chat on? One word in config\engine-room.json, read again whenever it changed.
    pub fn on(&self) -> bool {
        let on = self.always || self.door().is_some_and(|d| matches!(d.settings.config("engine-room.json").get("chat").and_then(Value::as_str), Some("new")));
        self.data.branching.store(on, Relaxed);
        on
    }
    /// The store, off the threads that answer everybody.
    pub async fn store<T: Send + 'static>(&self, f: impl FnOnce(&Data) -> Res<T> + Send + 'static) -> Res<T> { on(self.data.clone(), f).await }
    /// The store that this chat is in. A private one that is gone has an empty one: there is no such chat.
    pub async fn of<T: Send + 'static>(&self, id: &str, f: impl FnOnce(&Data) -> Res<T> + Send + 'static) -> Res<T> {
        if !private_id(id) { return self.store(f).await; }
        on(match self.looked_at(id) { Some(d) => d, None => Arc::new(Data::private()?) }, f).await
    }
    fn looked_at(&self, id: &str) -> Option<Arc<Data>> { let mut l = self.private.lock().ok()?; let p = l.get_mut(id)?; p.1 = Instant::now(); Some(p.0.clone()) }
    /// The store of a chat that is written in. A private one begins here, and ends when it is left: by a word of the page, or when none shows it any more.
    /// None: it has ended.
    pub fn begun_in(self: &Arc<Self>, id: &str) -> Res<Option<Arc<Data>>> {
        if !private_id(id) { return Ok(Some(self.data.clone())); }
        if let Some(d) = self.looked_at(id) { return Ok(Some(d)); }
        let (d, s) = (Arc::new(Data::private()?), self.settings()?);
        d.offline.store(self.data.offline.load(Relaxed), Relaxed);
        let (web, offline) = { let c = self.data.db()?; (web_usual(&c, 0)?, settings::get(&c, "chat", "web_offline")?.unwrap_or_default()) };
        { let c = d.db()?; for (k, v) in [("web", web.into()), ("web_offline", offline), ("think", s.think.into())] { settings::set(&c, "chat", k, &v)?; } }
        // Two sends at the same moment: one of them made it.
        let d = { let mut l = self.private.lock().map_err(|_| Fault("the store is not usable any more".into()))?; if let Some(p) = l.get(id) { return Ok(Some(p.0.clone())); }
            if self.has_ended(id) { return Ok(None); } l.insert(id.into(), (d.clone(), Instant::now())); d };
        let (me, id) = (Arc::downgrade(self), id.to_string());
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(ALONE / 10).await;
                let Some(me) = me.upgrade() else { return };
                let room = me.room(&id);
                let busy = room.news.receiver_count() > 0 || room.writes();
                let Ok(mut l) = me.private.lock() else { return };
                let Some(p) = l.get_mut(&id) else { return };
                if busy { p.1 = Instant::now(); } else if p.1.elapsed() > ALONE { me.ends(&id); l.remove(&id); return; }
            }
        });
        Ok(Some(d))
    }
    pub fn forget(&self, id: &str) { if let Ok(mut l) = self.private.lock() { self.ends(id); l.remove(id); } }
    fn ends(&self, id: &str) { if let Ok(mut l) = self.ended.lock() && !l.iter().any(|e| e == id) { l.push_back(id.into()); if l.len() > 1000 { l.pop_front(); } } }
    pub fn has_ended(&self, id: &str) -> bool { self.ended.lock().is_ok_and(|l| l.iter().any(|e| e == id)) }
    /// A file of a private chat that is open somewhere.
    pub fn private_file(&self, f: &str) -> Option<Vec<u8>> { let l: Vec<Arc<Data>> = self.private.lock().ok()?.values().map(|p| p.0.clone()).collect(); l.iter().find_map(|d| d.bytes_of(f).ok().flatten()) }
    pub fn room(&self, id: &str) -> Arc<Room> {
        let Ok(mut l) = self.rooms.lock() else { return Room::new(id) };
        // Nobody looks at them and nothing is written in them.
        if l.len() > 200 { l.retain(|_, r| r.news.receiver_count() > 0 || Arc::strong_count(r) > 1); }
        l.entry(id.into()).or_insert_with(|| Room::new(id)).clone()
    }
    /// The list is different, or somebody began or ended an answer.
    pub fn told(&self) {
        let n = self.sync.fetch_add(1, Relaxed) + 1;
        self.live.say("chats", &json!({ "sync": n, "net": self.data.offline.load(Relaxed), "writing": self.writing().iter().filter(|i| !private_id(i)).collect::<Vec<_>>() }));
    }
    pub fn writing(&self) -> Vec<String> { let mut l: Vec<String> = self.rooms.lock().map_or_else(|_| Vec::new(), |r| r.values().filter(|r| r.writes()).map(|r| r.id.clone()).collect()); l.sort(); l }
    /// Something changed chats past this Chat: today's page on another device, or Recently deleted.
    pub fn changed_elsewhere(self: &Arc<Self>) {
        self.changed_all();
        // One that came back may have a question that still waits for its answer.
        let me = self.clone();
        tokio::spawn(async move { match me.store(Data::due).await { Ok(l) => for id in l { me.work(&id); }, Err(e) => log::line(&format!("the answers that wait: {e}")) } });
    }
    /// The notes are different: Code's agent reads them from its house rules. (A test copy has notes of its own, and Code isn't its.)
    pub fn notes_changed(&self) {
        log::line("the notes changed: Code's house rules are written again");
        if self.data.places.studio == self.data.places.pictures && let Some(d) = self.door() { crate::gateway::rules_again(&d); }
    }
    /// One writer in a chat, whoever asks for it and however often.
    pub fn work(self: &Arc<Self>, id: &str) {
        let room = self.room(id);
        { let Ok(mut w) = room.works.lock() else { return }; if w.0 { w.1 = true; return; } w.0 = true; }
        let me = self.clone();
        tokio::spawn(async move {
            let mut tries = 0u32;
            loop {
                let id = room.id.clone();
                match me.of(&id.clone(), move |d| d.next_answer(&id)).await {
                    Ok(Some(r)) => { tries = 0; me.answer(&room, r).await; continue; }
                    Ok(None) => {}
                    // A full disk: what waits goes on waiting, and is looked at again.
                    Err(e) => { if tries.is_multiple_of(100) { log::line(&format!("the next answer: {e}")); } tries += 1; tokio::time::sleep(write::AGAIN).await; continue; }
                }
                let Ok(mut w) = room.works.lock() else { return };
                if !w.1 { w.0 = false; return; }
                w.1 = false;
            }
        });
    }
    /// Stops an answer: this one, or (None) what is being written now.
    pub async fn stop(&self, id: &str, n: Option<i64>) -> Res<()> {
        let room = self.room(id);
        // One that begins at this very moment is neither waiting nor yet to be stopped: a little later it is.
        for _ in 0..20 {
            let is = room.stop.lock().ok().and_then(|s| s.clone());
            if let Some((at, t)) = is && n.is_none_or(|n| n == at) { t.cancel(); return Ok(()); }
            let Some(n) = n else { return Ok(()) };
            let i = id.to_string();
            if self.of(id, move |d| d.stop_waiting(&i, n, &cut("stopped"))).await? { room.changed(); self.told(); return Ok(()); }
            let i = id.to_string();
            if self.of(id, move |d| d.message(&i, n)).await?.is_none_or(|r| r.state.is_empty()) { return Ok(()); }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        Ok(())
    }
    /// Your answer to the words of a search. False: nobody waits for it.
    pub fn answered(&self, id: &str, n: i64, q: Option<String>) -> bool {
        let Some((_, say)) = self.room(id).yes.lock().ok().and_then(|mut y| y.take_if(|y| y.0 == n)) else { return false };
        say.send(q).is_ok()
    }

    pub fn settings(&self) -> Res<Settings> {
        let c = self.data.db()?;
        let of = |k: &str| settings::get(&c, "chat", k);
        let yes = |k: &str, usual: bool| -> Res<bool> { Ok(of(k)?.map_or(usual, |v| json::yes(Some(&v)))) };
        let num = |k: &str, usual: f64| -> Res<f64> { Ok(json::number(of(k)?.as_ref()).unwrap_or(usual)) };
        let on = settings::get(&c, "memory", "enabled")?;
        let auto = settings::get(&c, "memory", "auto")?.is_none_or(|v| json::yes(Some(&v)));
        let kept = of("memory")?.map(|v| json::text(Some(&v)).to_string());
        // On until somebody turns it off, as today's page has it too.
        let on = on.is_none_or(|v| json::yes(Some(&v)));
        let memory = if !on { "off" } else { match kept.as_deref() { Some("ask") => "ask", Some("told") => "told", Some("show") if auto => "show", _ if auto => "show", _ => "told" } };
        // In Connected, web search is on where the private search is: that one goes out only after somebody has installed it and switched it on (tools::web).
        Ok(Settings { open: if of("open")?.is_some_and(|v| v == "last") { "last" } else { "new" }, memory, web: web_usual(&c, self.data.offline.load(Relaxed))?, web_show: of("web_show")?.map(|v| json::yes(Some(&v))), think: yes("think", false)?, persona: of("persona")?.map(|v| json::text(Some(&v)).to_string()).unwrap_or_default(), creativity: num("creativity", 0.7)?.clamp(0.0, 2.0), longest: num("longest", 0.0)?.clamp(0.0, 1_000_000.0) as i64, frames: num("frames", 8.0)?.clamp(2.0, 16.0) as i64, sound_secs: num("sound_secs", 120.0)?.clamp(10.0, 600.0) as i64, aloud: yes("aloud", false)? })
    }
    /// Chat's row in the network mode (network.rs): off in Offline first, in every chat, as it was in Connected. `first`: it was chosen in setup,
    /// so nothing was on before, and nothing comes on by itself later. An answer that is being written searches no more.
    pub fn offline(&self, is: bool, first: bool) -> Res<()> {
        if is == (self.data.offline.load(Relaxed) != 0) { return Ok(()); }
        let n = if is {
            let mut c = self.data.db()?;
            let t = c.transaction()?;
            let n = settings::get(&t, "chat", "offline_times")?.and_then(|v| v.as_i64()).unwrap_or(0) + 1;
            settings::set(&t, "chat", "offline_times", &n.into())?;
            if first { settings::set(&t, "chat", "web", &false.into())?; }
            t.commit()?;
            n
        } else { 0 };
        self.goes(n);
        Ok(())
    }
    /// Would the other network mode change a web search? One that is on for all chats, or in one of them.
    pub fn would_change(&self) -> Res<bool> {
        let (c, n) = (self.data.db()?, self.data.offline.load(Relaxed));
        let usual = web_usual(&c, 0)?;
        if n != 0 && web_usual(&c, n)? { return Ok(false); }
        Ok(usual || c.query_row("SELECT EXISTS(SELECT 1 FROM chats WHERE json_extract(more, '$.web') = 1)", [], |r| r.get(0))?)
    }
    /// The program begins in Offline first: the same time in it goes on.
    pub fn still_offline(&self) -> Res<()> { let n = settings::get(&*self.data.db()?, "chat", "offline_times")?.and_then(|v| v.as_i64()).unwrap_or(0).max(1); self.goes(n); Ok(()) }
    fn goes(&self, n: i64) {
        self.data.offline.store(n, Relaxed);
        if let Ok(l) = self.private.lock() { for (d, _) in l.values() { d.offline.store(n, Relaxed); } }
        self.changed_all();
    }
    fn changed_all(&self) { if let Ok(l) = self.rooms.lock() { for r in l.values() { r.changed(); } } self.told(); }
    pub fn set(&self, a: &Map<String, Value>) -> Res<Result<(), String>> {
        let mut c = self.data.db()?;
        let t = c.transaction()?;
        let mut notes = false;
        for (k, v) in a {
            let offline = self.data.offline.load(Relaxed);
            if k == "web" && offline != 0 { settings::set(&t, "chat", "web_offline", &if json::yes(Some(v)) { offline } else { 0 }.into())?; } // somebody chose it: it counts in Connected too
            let v = match k.as_str() {
                "web" | "web_show" | "think" | "aloud" => Value::Bool(json::yes(Some(v))),
                "open" if v == "last" || v == "new" => v.clone(),
                "persona" => Value::String(json::text(Some(v)).chars().take(8000).collect()),
                "creativity" | "longest" | "frames" | "sound_secs" => match json::number(Some(v)) { Some(n) if n >= 0.0 => json!(n), _ => return Ok(Err(format!("{k} must be a number."))) },
                "memory" if ["off", "show", "ask", "told"].iter().any(|w| v == w) => {
                    settings::set(&t, "memory", "enabled", &Value::Bool(v != "off"))?;
                    // The same choice for Code's agent: may it save by itself?
                    if v != "off" { settings::set(&t, "memory", "auto", &Value::Bool(v != "told"))?; }
                    self.data.behind(&t, "memory.json")?;
                    notes = true;
                    if v == "off" { continue; }
                    v.clone()
                }
                _ => return Ok(Err(format!("{k} is not a valid Chat setting or value."))),
            };
            settings::set(&t, "chat", k, &v)?;
        }
        t.commit()?;
        drop(c);
        if notes { self.data.write_changed(&["memory.json".into()])?; }
        Ok(Ok(()))
    }
}
#[derive(Clone)]
pub struct Settings { pub open: &'static str, pub memory: &'static str, pub web: bool, /// None: nobody has chosen in this Chat, so it is as today's search has it.
    pub web_show: Option<bool>, pub think: bool, pub persona: String, pub creativity: f64, pub longest: i64, pub frames: i64, pub sound_secs: i64, pub aloud: bool }

async fn on<T: Send + 'static>(d: Arc<Data>, f: impl FnOnce(&Data) -> Res<T> + Send + 'static) -> Res<T> { tokio::task::spawn_blocking(move || f(&d)).await.map_err(|_| Fault("the store did not answer".into()))? }

/// Why an answer is not whole, in a sentence.
pub fn cut(why: &str) -> Value {
    json!({ "why": why, "say": match why {
        "stopped" => "Stopped.",
        "restart" => "Northstar restarted while this answer was being generated.",
        "needed" => "Interrupted: the GPU was needed for another job.",
        "full" => "The context limit was reached before the answer was complete.",
        "longest" => "The maximum response length was reached.",
        _ => "The model stopped before the answer was complete.",
    } })
}
/// The same with words of its own.
pub fn cut_with(why: &str, say: &str) -> Value { json!({ "why": why, "say": say }) }

/// What one page has seen of one chat. It goes out as a part of the page's one stream (live.rs).
pub struct Reader { chats: Arc<Chats>, id: String, room: Arc<Room>, news: watch::Receiver<u64>, sync: u64, gone: bool, had: HashMap<i64, u64>, at: (i64, u64), /// Bytes, and the same counted as a browser counts.
    text: (usize, usize), think: (usize, usize), step: String, asks: Option<String> }
impl Reader {
    pub fn new(chats: &Arc<Chats>, id: &str) -> Reader { let room = chats.room(id); let news = room.news.subscribe(); Reader { chats: chats.clone(), id: id.into(), room, news, sync: 0, gone: false, had: HashMap::new(), at: (0, 0), text: (0, 0), think: (0, 0), step: String::new(), asks: None } }
    pub fn seen(&mut self) { self.news.borrow_and_update(); }
    pub async fn wait(&mut self) { if self.news.changed().await.is_err() { std::future::pending::<()>().await; } }
    /// Everything that is new for this page, as pieces of the stream.
    pub async fn more(&mut self) -> String {
        let mut out = String::new();
        let sync = self.room.sync.load(Relaxed);
        if sync != self.sync {
            let id = self.id.clone();
            let first = self.sync == 0; // only then: what is being typed on another device never comes over what you type here
            match self.chats.of(&self.id, move |d| { let mut w = d.window(&id, None, crate::data::tree::WINDOW)?; if first && let (Some(Value::Object(o)), Some(x)) = (&mut w, d.draft(&id)?) { o.insert("draft".into(), x); } Ok(w) }).await {
                Ok(Some(mut w)) => { self.sync = sync; self.gone = false; self.only_new(&mut w, sync); out.push_str(&event("chat", &w)); }
                Ok(None) => { self.sync = sync; if !self.gone { self.gone = true; self.had.clear(); out.push_str(&event("chat", &json!({ "id": self.id, "gone": true }))); } }
                Err(e) => log::line(&format!("a chat can't be read: {e}")), // again at the next news
            }
        }
        let Some(p) = self.piece() else { return out };
        out.push_str(&event("piece", &p));
        out
    }
    fn only_new(&mut self, w: &mut Value, sync: u64) {
        let Some(o) = w.as_object_mut() else { return };
        o.insert("sync".into(), sync.into());
        let Some(Value::Array(mut l)) = o.get_mut("messages").map(Value::take) else { return };
        let asks = self.room.now.lock().ok().and_then(|w| Some((w.n, w.asks.clone()?)));
        if let Some((n, q)) = asks && let Some(m) = l.iter_mut().find(|m| m.get("n").and_then(Value::as_i64) == Some(n)).and_then(Value::as_object_mut) { m.insert("asks".into(), json!({ "q": q })); }
        let order: Vec<i64> = l.iter().filter_map(|m| m.get("n").and_then(Value::as_i64)).collect();
        let mut had = HashMap::new();
        let mut new = Vec::new();
        for m in l {
            let n = m.get("n").and_then(Value::as_i64).unwrap_or_default();
            let h = { use std::hash::{DefaultHasher, Hash, Hasher}; let mut h = DefaultHasher::new(); json::write(&m).hash(&mut h); h.finish() };
            if self.had.get(&n) != Some(&h) { new.push(m); }
            had.insert(n, h);
        }
        self.had = had;
        o.insert("messages".into(), new.into());
        o.insert("order".into(), order.into());
    }
    fn piece(&mut self) -> Option<Value> {
        let w = self.room.now.lock().ok()?;
        if w.n == 0 { self.at = (0, w.turn); return None; }
        let begins = self.at != (w.n, w.turn);
        if begins { self.at = (w.n, w.turn); self.text = (0, 0); self.think = (0, 0); self.step.clear(); self.asks = None; }
        let mut o = Map::new();
        for (k, now, at) in [("text", &w.text, &mut self.text), ("think", &w.think, &mut self.think)] {
            let more = now.get(at.0..).unwrap_or_default();
            if more.is_empty() && !begins { continue; }
            o.insert(k.into(), json!({ "at": at.1, "more": more }));
            *at = (now.len(), at.1 + more.encode_utf16().count());
        }
        if self.step != w.step || begins { self.step.clone_from(&w.step); o.insert("step".into(), w.step.as_str().into()); }
        if self.asks != w.asks { self.asks.clone_from(&w.asks); o.insert("asks".into(), w.asks.as_ref().map_or(Value::Null, |q| json!({ "q": q }))); }
        if o.is_empty() { return None; }
        o.insert("id".into(), self.id.as_str().into());
        o.insert("n".into(), w.n.into());
        Some(o.into())
    }
}
fn event(kind: &str, v: &Value) -> String { format!("event: {kind}\ndata: {}\n\n", json::write(v)) }

/// This address is one of the new Chat's. None: it is off, or it isn't there.
pub fn mine(door: &Door, path: &str) -> Option<Arc<Chats>> { door.chats.clone().filter(|c| (path == "/api/v1/chat" || path.starts_with("/api/v1/chat/")) && c.on()) }
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;
    #[test]
    fn why_it_stopped_is_a_sentence() { for w in ["stopped", "restart", "needed", "full", "longest", "broke"] { assert!(cut(w)["say"].as_str().unwrap().ends_with('.') && cut(w)["why"] == w); } }
}
