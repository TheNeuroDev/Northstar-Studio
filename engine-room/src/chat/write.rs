//! One answer, from the moment it is due until it stands in the chat: it waits for the model, takes down its words as they come, does what
//! the model asks for in between, and says plainly when it ended too early. What there is of it is written down every two seconds.
use super::{Chats, Room, ask::{self, Asked, Want}, cut, cut_with, tools::{self, Web}, who};
use crate::{data::{chats::private_id, disk_is_full, json, tree::{Row, web_in}}, engines::{Need, Seen, answers, run::At, spec}, log};
use axum::{body::Body, http::{HeaderValue, Method, header}};
use http_body_util::{BodyExt, Limited};
use serde_json::{Map, Value, json};
use std::{collections::BTreeMap, sync::{Arc, atomic::Ordering::Relaxed}, time::{Duration, Instant}};
use tokio_util::sync::CancellationToken;

/// How long it is until what could not be written down is tried again.
pub const AGAIN: Duration = if cfg!(debug_assertions) { Duration::from_millis(300) } else { Duration::from_secs(20) };
const FLUSH: Duration = Duration::from_secs(2);
/// So often may the model ask for a tool before it has to answer.
const ROUNDS: usize = 8;
/// How long an answer waits for a model that is not here yet (it may be downloading), and for its turn on the graphics card.
const NO_MODEL: Duration = Duration::from_secs(24 * 3600);
const TURN: Duration = Duration::from_secs(3600);

/// An answer that is being made, and what belongs to it.
pub struct Job { pub chats: Arc<Chats>, pub n: i64, body: Map<String, Value>, pub steps: Vec<Value>, pub sources: Vec<Value>, pub notes: Vec<Value>, pub web: Option<Web>, pub web_show: bool, pub memory: &'static str, /// The model has seen nothing but this one message: only then are the search words its own.
    pub net: i64, pub only_this: bool, /// So many pages were read because it asked for them, and in all.
    pub reads: (usize, usize), /// Something from the web or a file is in this chat.
    pub foreign: Option<&'static str>, /// Pages that may be opened.
    pub known: Vec<String>, /// What you asked, in your own words only.
    pub asked: String, pub read_already: Vec<String>, /// Stands around everything from the web in this answer.
    pub mark: String }
/// How one go of the model ended.
enum End { /// Its own word for it: stop, length, tool_calls.
    Over(String), Stopped, Needed, /// It takes no such question (what it says about it).
    Refused(String), Broke(String) }
#[derive(Default)]
struct Call { id: String, name: String, args: String }
#[derive(Default)]
struct Heard { calls: BTreeMap<u64, Call>, usage: Option<i64>, speed: Option<f64> }

impl Chats {
    pub(super) async fn answer(self: &Arc<Self>, room: &Arc<Room>, r: Row) {
        let stop = CancellationToken::new();
        let on = r.body.contains_key("goes_on");
        let of = |k: &str| crate::data::chats::unescaped(json::text(r.body.get(k))).to_string();
        room.begin(r.n, &of("text"), &of("reasoning"));
        if let Ok(mut s) = room.stop.lock() { *s = Some((r.n, stop.clone())); }
        room.changed();
        self.told();
        let mut mark = [0u8; 8];
        let _ = getrandom::fill(&mut mark);
        let old = |k: &str| r.body.get(k).and_then(Value::as_array).filter(|_| on).cloned().unwrap_or_default();
        let mut j = Job { chats: self.clone(), n: r.n, steps: old("steps"), sources: old("sources"), notes: old("notes"), body: r.body.clone(), web: None, web_show: false, memory: "off", net: 0, only_this: false, reads: (0, 0), foreign: None, known: Vec::new(), asked: String::new(), read_already: Vec::new(), mark: mark.iter().map(|b| format!("{b:02x}")).collect() };
        let whole = self.write(&mut j, room, &stop, on).await;
        if let Err(c) = whole { j.body.insert("cut".into(), c); }
        let (text, think) = room.now(|n| (n.text.trim().to_string(), n.think.clone())).unwrap_or_default();
        j.put(&text, &think);
        for k in ["goes_on", "how"] { j.body.shift_remove(k); }
        let (id, n, body) = (room.id.clone(), j.n, j.body.clone());
        // A full disk, a locked file: nobody else has this answer, so it stays here, readable for the pages, until it is written down.
        let mut tries = 0u32;
        loop {
            let (id, body) = (id.clone(), body.clone());
            let Err(e) = self.of(&room.id, move |d| d.write_answer(&id, n, &body, true)).await else { break };
            if tries.is_multiple_of(100) { log::line(&format!("an answer can't be kept, it is tried again: {e}")); }
            room.step(if disk_is_full(&e) { "The disk is full. This answer is saved as soon as space is available." } else { "This answer could not be saved yet. Northstar is retrying." });
            tries += 1;
            tokio::time::sleep(if tries < 3 { AGAIN.min(Duration::from_secs(1)) } else { AGAIN }).await;
        }
        if let Ok(mut s) = room.stop.lock() { *s = None; }
        room.end();
        room.changed();
        self.told();
        if !text.is_empty() && !j.body.contains_key("cut") { self.name(room).await; }
    }

    /// Err: it is not whole, and why.
    async fn write(self: &Arc<Self>, j: &mut Job, room: &Arc<Room>, stop: &CancellationToken, on: bool) -> Result<(), Value> {
        let trouble = |e: crate::data::Fault| { log::line(&format!("an answer: {e}")); cut_with("broke", "Northstar could not read this chat. Try again.") };
        let at = self.model(room, stop).await?;
        let t = self.engines.talking(&who(&room.id), CancellationToken::new());
        let props = ask::props(&at).await;
        let id = room.id.clone();
        let n = j.n;
        let (rows, talk) = self.of(&room.id, move |d| Ok((d.said_before(n)?, d.talk_head(&id)?))).await.map_err(trouble)?;
        let Some((chat, more)) = talk else { return Err(cut("stopped")) }; // deleted meanwhile
        let mut s = self.settings().map_err(trouble)?;
        if private_id(&room.id) { s.memory = "off"; } // it takes no notes and is given none
        let (persona, creativity) = crate::data::tree::own(&chat, &more);
        if let Some(p) = persona { s.persona = p; }
        if let Some(t) = creativity { s.creativity = t; }
        let how = j.body.get("how").and_then(Value::as_object).cloned().unwrap_or_default();
        j.net = self.data.offline.load(Relaxed);
        // What a message said of the web counts in the network mode that it was written in.
        let told = how.get("web").filter(|_| how.get("net").and_then(Value::as_i64).unwrap_or(0) == j.net).map(|v| json::yes(Some(v))).or_else(|| web_in(&more, j.net));
        let think = how.get("think").or_else(|| more.get("think")).map_or(s.think, |v| json::yes(Some(v))) && !on; // what goes on is text, not thoughts
        j.memory = s.memory;
        // Going on, it finishes its sentence and looks nothing up.
        if told.unwrap_or(s.web) && !on { if let Some(d) = self.door() { j.web = tools::web(&d).await; }
            j.web_show = s.web_show.unwrap_or_else(|| j.web.as_ref().is_none_or(|w| w.shows));
            // Nobody is told about a search that nobody asked for.
            if j.web.is_none() && told == Some(true) { j.steps.push(json!({ "do": "search", "q": "", "found": 0, "why": "Web search is not available on this PC." })); } }
        let mut offered = if on { Vec::new() } else { tools::offered(j.web.as_ref(), s.memory) };
        let cost = if offered.is_empty() { 0 } else { ask::about(&json::write(&Value::Array(offered.clone()))) };
        let a: Asked = ask::make(self, rows, Want { chat: &room.id, at: Some(&at), props, settings: &s, web: j.web.is_some(), tools: cost, think }).await.map_err(trouble)?;
        j.foreign = a.foreign;
        j.only_this = a.foreign.is_none() && !a.earlier && !a.noted && s.persona.trim().is_empty();
        j.known.extend(a.known);
        j.asked = a.asked;
        for (k, v) in [("used", (!a.used.is_empty()).then(|| Value::Array(a.used))), ("left", (a.left > 0).then(|| a.left.into())), ("from", (a.from > 0).then(|| a.from.into()))] { match v { Some(v) => { j.body.insert(k.into(), v); } None => { j.body.shift_remove(k); } } }
        let name = self.engines.now().models.get("llm").cloned().unwrap_or_default();
        if !name.is_empty() { j.body.insert("model".into(), name.into()); }
        let mut messages = a.messages;
        let before = room.now(|n| { n.step.clear(); n.text.clone() }).unwrap_or_default();
        if on && !before.is_empty() { messages.push(json!({ "role": "assistant", "content": before })); }
        let began = Instant::now();
        let mut tried_plain = false;
        for round in 0..=ROUNDS {
            let mut q = json!({ "model": "northstar-chat", "messages": messages, "stream": true, "stream_options": { "include_usage": true }, "temperature": s.creativity, "top_p": if think { 0.95 } else { 0.8 }, "top_k": 20, "chat_template_kwargs": { "enable_thinking": think } });
            if let Some(o) = q.as_object_mut() { if s.longest > 0 { o.insert("max_tokens".into(), s.longest.into()); }
                if !offered.is_empty() && round < ROUNDS { o.insert("tools".into(), offered.clone().into()); } }
            let start = room.now(|n| n.text.len()).unwrap_or_default();
            let mut h = Heard::default();
            let end = self.go(j, room, &at, &q, stop, &t.stop, &mut h, began).await;
            if let Some(u) = h.usage { j.body.insert("tokens".into(), u.into()); if props.ctx > 0 { j.body.insert("ctx".into(), props.ctx.into()); } }
            if let Some(v) = h.speed { j.body.insert("stats".into(), format!("{} tok/s · {}", v.round() as i64, long(began.elapsed())).into()); }
            match end {
                End::Stopped => return Err(cut("stopped")),
                End::Needed => return Err(cut("needed")),
                End::Broke(e) => return Err(if e.is_empty() { cut("broke") } else { cut_with("broke", &e) }),
                // Some models can't go on from half an answer, others know no tools. Both can still answer.
                End::Refused(_) if on && !tried_plain => { tried_plain = true; messages.push(json!({ "role": "user", "content": "Go on with your answer exactly where it stops. Repeat nothing of it and say nothing about this." })); continue; }
                End::Refused(e) if !offered.is_empty() => { log::line(&log::kind(&format!("The model takes no tools. It reported: {e}"))); offered.clear(); if j.web.take().is_some() { j.steps.push(json!({ "do": "search", "q": "", "found": 0, "why": "This model does not support tools, which web search requires." })); } continue; }
                End::Refused(e) => return Err(cut_with("broke", &format!("The model rejected the request: {}.", e.trim_end_matches('.')))),
                End::Over(_) if !h.calls.is_empty() && round < ROUNDS => {
                    let said = room.now(|n| { let t = n.text.get(start..).unwrap_or_default().trim().to_string(); if !n.text.is_empty() && !n.text.ends_with('\n') { n.text.push_str("\n\n"); } t }).unwrap_or_default();
                    let calls: Vec<Call> = h.calls.into_values().take(4).enumerate().map(|(i, c)| Call { id: if c.id.is_empty() { format!("call_{round}_{i}") } else { c.id }, ..c }).collect();
                    messages.push(json!({ "role": "assistant", "content": said, "tool_calls": calls.iter().map(|c| json!({ "id": c.id, "type": "function", "function": { "name": c.name, "arguments": c.args } })).collect::<Vec<_>>() }));
                    for c in &calls {
                        // Only what it was offered: a model that goes on with its answer is offered nothing.
                        let there = offered.iter().any(|t| t.pointer("/function/name").is_some_and(|n| *n == c.name));
                        let got = tokio::select! { r = tools::run(j, room, if there { &c.name } else { "" }, &c.args, stop) => r, () = t.stop.cancelled() => return Err(cut("needed")) };
                        if stop.is_cancelled() { return Err(cut("stopped")); }
                        messages.push(json!({ "role": "tool", "tool_call_id": c.id, "content": got }));
                    }
                    room.step("");
                    self.keep(j, room).await;
                }
                End::Over(why) if why == "length" => return Err(if s.longest > 0 && h.usage.is_none_or(|u| props.ctx == 0 || (u as usize) + 16 < props.ctx) { cut("longest") } else { cut("full") }),
                End::Over(_) => {
                    if room.now(|n| n.text.trim().is_empty()).unwrap_or(true) { return Err(cut_with("broke", "The model returned no answer.")); }
                    return Ok(());
                }
            }
        }
        Err(cut("broke"))
    }
    /// Written down so far.
    async fn keep(&self, j: &mut Job, room: &Arc<Room>) {
        let Some((text, think)) = room.now(|n| (n.text.clone(), n.think.clone())) else { return };
        j.put(&text, &think);
        let (id, n, b) = (room.id.clone(), j.n, j.body.clone());
        if let Err(e) = self.of(&room.id, move |d| d.write_answer(&id, n, &b, false)).await { log::line(&format!("an answer can't be kept for now: {e}")); }
    }
    /// The Chat model, loaded for this if need be. Err: there is none, and why.
    async fn model(self: &Arc<Self>, room: &Arc<Room>, stop: &CancellationToken) -> Result<At, Value> {
        let e = &self.engines;
        let since = Instant::now();
        // No model yet: the question stays, and goes on by itself as soon as there is one.
        loop {
            let (root, card) = (e.root.clone(), e.card.clone());
            let Err(why) = tokio::task::spawn_blocking(move || spec::of(&root, &card, &Need::Chat).map(|_| ())).await.unwrap_or(Ok(())) else { break };
            if since.elapsed() > NO_MODEL { return Err(cut_with("model", &why)); }
            let coming = match self.door() { Some(d) => super::routes::coming(&d).await, None => false };
            room.step(if coming { "The model is still downloading. This message is answered when the download is complete." } else { &why });
            tokio::select! { () = tokio::time::sleep(Duration::from_secs(if cfg!(debug_assertions) { 1 } else { 3 })) => {}, () = stop.cancelled() => return Err(cut("stopped")) }
        }
        let by = format!("answer:{}", room.id);
        let turn = answers::turn(e, &by);
        tokio::pin!(turn);
        let r = loop {
            room.step(&waits(&e.now()));
            tokio::select! {
                r = &mut turn => break r.map_err(|t| cut_with("model", &t)),
                () = stop.cancelled() => break Err(cut("stopped")),
                () = tokio::time::sleep(Duration::from_millis(500)) => if since.elapsed() > TURN + NO_MODEL { break Err(cut_with("model", "The GPU was not available within an hour.")); },
            }
        };
        if r.is_err() { e.send(crate::engines::keeper::Msg::Unwish(by.clone())); }
        r
    }
    /// One go of the model: its words land in the room as they come.
    #[allow(clippy::too_many_arguments)]
    async fn go(&self, j: &mut Job, room: &Arc<Room>, at: &At, q: &Value, stop: &CancellationToken, needed: &CancellationToken, h: &mut Heard, began: Instant) -> End {
        const OFF: &str = "The chat model is not running.";
        let Some(mut r) = at.request(Method::POST, "/v1/chat/completions", None) else { return End::Broke(OFF.into()) };
        r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
        *r.body_mut() = Body::from(json::write(q));
        let r = tokio::select! { r = at.http.request(r) => r, () = stop.cancelled() => return End::Stopped, () = needed.cancelled() => return End::Needed };
        let Ok(r) = r else { return End::Broke(OFF.into()) };
        let code = r.status();
        if !code.is_success() {
            let b = Limited::new(r.into_body(), 1 << 20).collect().await.map(|b| b.to_bytes()).unwrap_or_default();
            let v = json::read(&b).map(|v| v.0).unwrap_or_default();
            let e = json::text(v.pointer("/error/message").or(v.get("error"))).to_string();
            return End::Refused(if e.is_empty() { format!("it answered {}", code.as_u16()) } else { e });
        }
        let (mut body, mut rest, mut kept, mut why) = (r.into_body(), Vec::new(), Instant::now(), String::new());
        loop {
            let f = tokio::select! { f = body.frame() => f, () = stop.cancelled() => return End::Stopped, () = needed.cancelled() => return End::Needed, () = tokio::time::sleep(FLUSH) => { if kept.elapsed() >= FLUSH { self.keep(j, room).await; kept = Instant::now(); } continue } };
            // It ended without its last word: cut off, unless it had said why it ends.
            let d = match f { None => return if why.is_empty() { End::Broke(String::new()) } else { End::Over(why) }, Some(Err(_)) => return End::Broke(String::new()), Some(Ok(f)) => match f.into_data() { Ok(d) => d, Err(_) => continue } };
            rest.extend_from_slice(&d);
            let (mut text, mut think) = (String::new(), String::new());
            let mut over = None;
            while let Some(i) = rest.iter().position(|c| *c == b'\n') {
                let l: Vec<u8> = rest.drain(..=i).collect();
                let l = String::from_utf8_lossy(&l);
                let Some(l) = l.trim().strip_prefix("data:").map(str::trim) else { continue };
                if l == "[DONE]" { over = Some(End::Over(if why.is_empty() { "stop".into() } else { why.clone() })); break; }
                let Some((v, _)) = json::read(l.as_bytes()) else { continue };
                if let Some(e) = v.get("error") { let t = json::text(e.get("message").or(Some(e))); over = Some(End::Broke(if t.is_empty() { String::new() } else { format!("The model stopped: {t}") })); break; }
                if let Some(n) = v.pointer("/usage/total_tokens").and_then(Value::as_i64) { h.usage = Some(n); }
                if let Some(t) = v.get("timings") { h.speed = t.get("predicted_per_second").and_then(Value::as_f64); if h.usage.is_none() { let n = |k: &str| t.get(k).and_then(Value::as_i64).unwrap_or(0); h.usage = Some(n("prompt_n") + n("cache_n") + n("predicted_n")).filter(|n| *n > 0); } }
                let Some(c) = v.pointer("/choices/0") else { continue };
                if let Some(w) = c.get("finish_reason").and_then(Value::as_str) { why = w.into(); }
                let Some(d) = c.get("delta") else { continue };
                think.push_str(json::text(d.get("reasoning_content")));
                text.push_str(json::text(d.get("content")));
                for t in d.get("tool_calls").and_then(Value::as_array).into_iter().flatten() {
                    let c = h.calls.entry(t.get("index").and_then(Value::as_u64).unwrap_or(0)).or_default();
                    if let Some(i) = t.get("id").and_then(Value::as_str).filter(|i| !i.is_empty()) { c.id = i.into(); }
                    if let Some(f) = t.get("function") { c.name.push_str(json::text(f.get("name"))); c.args.push_str(json::text(f.get("arguments"))); }
                }
            }
            if !think.is_empty() || !text.is_empty() {
                let first = room.now(|n| { let first = n.text.is_empty() && !text.trim().is_empty(); n.think.push_str(&think); if n.text.is_empty() { n.text.push_str(text.trim_start()); } else { n.text.push_str(&text); } n.step.clear(); first && !n.think.is_empty() }).unwrap_or(false);
                if first && !j.body.contains_key("thinkMs") { j.body.insert("thinkMs".into(), (began.elapsed().as_millis() as i64).into()); }
            }
            if let Some(o) = over { return o; }
            if kept.elapsed() >= FLUSH { self.keep(j, room).await; kept = Instant::now(); }
        }
    }
    /// A short name for a chat that has none of yours, after its first answer.
    async fn name(self: &Arc<Self>, room: &Arc<Room>) {
        let id = room.id.clone();
        let Ok(Some((first, true))) = self.of(&room.id, move |d| { let Some((head, more)) = d.talk_head(&id)? else { return Ok(None) }; let w = d.window(&id, None, 4)?.unwrap_or_default(); let first = w.get("messages").and_then(Value::as_array).into_iter().flatten().find(|m| m.get("role").is_some_and(|r| r == "user")).map(|m| json::text(m.get("text")).chars().take(600).collect::<String>()).unwrap_or_default(); Ok(Some((first, more.get("rough").is_some_and(|r| head.get("title") == Some(r))))) }).await else { return };
        let Some(at) = answers::model_now(&self.engines).filter(|_| !first.trim().is_empty()) else { return };
        let _t = self.engines.talking(&who(&room.id), CancellationToken::new());
        let q = json!({ "model": "northstar-chat", "max_tokens": 24, "temperature": 0.3, "chat_template_kwargs": { "enable_thinking": false }, "messages": [{ "role": "user", "content": format!("Write a short title (2 to 6 words) for a conversation that starts with this message. Reply with the title only, no quotes.\n\n{first}") }] });
        let Ok((c, b)) = at.ask(Method::POST, "/v1/chat/completions", Some(&q), Duration::from_secs(30)).await else { return };
        if !c.is_success() { return; }
        let v = json::read(&b).map(|v| v.0).unwrap_or_default();
        let t = json::text(v.pointer("/choices/0/message/content"));
        let t = t.rsplit("</think>").next().unwrap_or_default().trim().lines().next().unwrap_or_default().trim_matches(['"', '\'', '*', '#', '.', ' ', '“', '”']).to_string();
        // Too long is no title: then the first words stay.
        if t.is_empty() || t.chars().count() > 60 { return; }
        let id = room.id.clone();
        let mut a = Map::new();
        a.insert("title".into(), t.into());
        match self.of(&room.id, move |d| d.set_talk(&id, &a, false)).await { Ok(_) => { room.changed(); self.told(); } Err(e) => log::line(&format!("a chat's name: {e}")) }
    }
}
impl Job {
    fn put(&mut self, text: &str, think: &str) {
        self.body.insert("text".into(), text.into());
        if !think.is_empty() { self.body.insert("reasoning".into(), think.into()); }
        for (k, l) in [("steps", &self.steps), ("sources", &self.sources), ("notes", &self.notes)] { if !l.is_empty() { self.body.insert(k.into(), l.clone().into()); } }
    }
}
/// In words, why nothing comes yet.
fn waits(s: &Seen) -> String {
    if let Some((need, _)) = &s.to { return if *need == Need::Chat { "Loading the model".into() } else { "Waiting for the GPU".into() }; }
    if s.working.is_some() || !s.holds.is_empty() { return "Waiting for the GPU".into(); }
    if s.stage == crate::engines::Stage::Ready && s.loaded == Some(Need::Chat) { return String::new(); }
    "Loading the model".into()
}
fn long(d: Duration) -> String { let s = d.as_secs_f64(); if s < 60.0 { format!("{s:.1} s") } else { format!("{} min {} s", s as u64 / 60, s as u64 % 60) } }
