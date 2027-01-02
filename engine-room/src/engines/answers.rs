//! Chat's answers. The engine room reads them from the model and keeps every line, so an answer goes on when the phone locks or the
//! page closes, and the page picks it up where it was. Also the plain way to a language model, for the page and other programs.
use super::{Engines, Need, Talking, keeper::{By, FREED, UseSay}, run::At};
use crate::{data::json, files, log};
use axum::{body::{Body, Bytes}, http::{HeaderName, HeaderValue, Method, Request, Response, StatusCode, header}};
use http_body_util::{BodyExt, Limited};
use serde_json::json;
use std::{collections::HashMap, pin::Pin, sync::{Arc, Mutex}, task::{Context, Poll}, time::{Duration, Instant}};
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;

const CUT: &str = "The model stopped before finishing. Press Regenerate to try again.";
pub const RESTARTED: &str = "Northstar was restarted while this was being written. Press Regenerate to try again.";
/// Run now, "load it now" or the power button took the model away.
const NEEDED: &str = "This was cut off: the graphics card was needed for something else. Press Regenerate to try again.";
const PING: Duration = Duration::from_secs(8);
/// How often what is new is written down.
const FLUSH: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 5 });
/// How long an answer waits for its model: other work goes first.
const WAIT: Duration = Duration::from_secs(3600);
/// How often it says that it still waits, when nothing happens. A wish ends without that (keeper.rs).
const RENEW: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 20 });
/// How long somebody may leave what a model wrote unread before the answer is let go.
const UNREAD: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 120 });
/// How long an ended answer stays at hand. After that it is read from the store.
const KEEP: Duration = Duration::from_secs(600);

pub fn trouble(t: &str) -> String { format!("data: {}", json!({ "error": { "message": t } })) }
pub fn good_id(id: &str) -> bool { id.strip_prefix("s_").is_some_and(|r| (8..=40).contains(&r.len()) && r.bytes().all(|b| b.is_ascii_alphanumeric())) }

struct Answer { chat: String, lines: Mutex<Vec<String>>, /// How many lines there are, and whether that is all.
    state: watch::Sender<(usize, bool)>, stop: CancellationToken, ended: Mutex<Option<Instant>>, readers: Mutex<HashMap<String, watch::Sender<()>>> }
impl Answer {
    fn add(&self, l: String) { let n = self.lines.lock().map_or(0, |mut v| { v.push(l); v.len() }); self.state.send_modify(|s| s.0 = n); }
    fn over(&self) -> bool { self.state.borrow().1 }
}
#[derive(Default)]
pub struct Answers(Mutex<HashMap<String, Arc<Answer>>>);
impl Answers {
    pub fn stop(&self, id: &str) { if let Ok(m) = self.0.lock() && let Some(a) = m.get(id) { a.stop.cancel(); } }
    fn get(&self, id: &str) -> Option<Arc<Answer>> { self.0.lock().ok()?.get(id).cloned() }
    pub fn now(&self) -> usize { self.0.lock().map_or(0, |m| m.values().filter(|a| !a.over()).count()) }
}

/// A body that is made while it is sent.
pub struct Pipe(pub mpsc::Receiver<Bytes>);
impl futures_core::Stream for Pipe { type Item = Result<Bytes, std::convert::Infallible>; fn poll_next(mut self: Pin<&mut Self>, c: &mut Context<'_>) -> Poll<Option<Self::Item>> { self.0.poll_recv(c).map(|b| b.map(Ok)) } }
fn sse(rx: mpsc::Receiver<Bytes>) -> Response<Body> { files::answer(StatusCode::OK, &[(header::CONTENT_TYPE, "text/event-stream"), (header::CACHE_CONTROL, "no-store"), (HeaderName::from_static("x-accel-buffering"), "no")], Body::from_stream(Pipe(rx))) }

/// POST /gw/llm/start?id=<id>, with the page's question.
pub async fn start(e: &Arc<Engines>, id: String, chat: Option<String>, body: Body, most: usize) -> Response<Body> {
    if !good_id(&id) { return files::problem(400, "bad stream id"); }
    let b = match Limited::new(body, most).collect().await { Ok(b) => b.to_bytes(), Err(_) => return files::problem(413, "The request is too large.") };
    if b.is_empty() { return files::problem(400, "empty request"); }
    let chat = chat.filter(|c| crate::data::chats::good_id(c)).unwrap_or_default();
    let ok = || files::answer(StatusCode::ACCEPTED, &[(header::CONTENT_TYPE, "application/json; charset=utf-8")], r#"{"ok":true}"#);
    // The same question again, because its first "ok" was lost on the way: it is being answered.
    if e.answers.get(&id).is_some_and(|a| a.chat == chat) { return ok(); }
    let (d, i, c) = (e.data.clone(), id.clone(), chat.clone());
    match tokio::task::spawn_blocking(move || d.answer_begins(&i, &c)).await { Ok(Ok(true)) => {} Ok(Ok(false)) => return files::problem(400, "bad stream id"), Ok(Err(f)) => log::line(&format!("an answer can't be kept: {f}")), Err(_) => {} } // the answer is still written, only not kept
    let a = Arc::new(Answer { chat, lines: Mutex::default(), state: watch::channel((0, false)).0, stop: CancellationToken::new(), ended: Mutex::new(None), readers: Mutex::default() });
    if let Ok(mut m) = e.answers.0.lock() {
        m.retain(|_, o| !o.ended.lock().is_ok_and(|t| t.is_some_and(|t| t.elapsed() > KEEP)));
        // One answer at a time in a chat: asking again ends the one before.
        for o in m.values().filter(|o| !a.chat.is_empty() && o.chat == a.chat) { o.stop.cancel(); }
        m.insert(id.clone(), a.clone());
    }
    let e = e.clone();
    tokio::spawn(async move { write(&e, &id, &a, b).await; });
    ok()
}
async fn write(e: &Arc<Engines>, id: &str, a: &Arc<Answer>, ask: Bytes) {
    let keep = tokio::spawn(keeps(e.clone(), id.to_string(), a.clone()));
    let end = match model(e, id, &a.stop).await {
        Ok(at) => { let t = e.talking(&if a.chat.is_empty() { "chat".into() } else { format!("chat:{}", a.chat) }, CancellationToken::new()); tokio::select! { r = pump(&at, a, ask) => r, () = a.stop.cancelled() => Ok(()), () = t.stop.cancelled() => Err(NEEDED.into()) } }
        Err(t) => Err(t),
    };
    a.add(match end { Err(t) if !a.stop.is_cancelled() => trouble(&t), _ => "data: [DONE]".into() });
    if let Ok(mut t) = a.ended.lock() { *t = Some(Instant::now()); }
    a.state.send_modify(|s| s.1 = true);
    let _ = keep.await;
}
/// The Chat model, loaded for this if need be: the page may be closed by now.
async fn model(e: &Arc<Engines>, id: &str, stop: &CancellationToken) -> Result<At, String> {
    let by = format!("answer:{id}");
    let r = tokio::select! { r = turn(e, &by) => r.map_err(|t| if t == FREED { format!("{t} Press Regenerate to try again.") } else { t }), () = stop.cancelled() => Err("Stopped.".into()), () = tokio::time::sleep(WAIT) => Err("The model had no turn within an hour. Press Regenerate to try again.".into()) };
    if r.is_err() { e.send(super::Msg::Unwish(by)); }
    r
}
/// Waits for the Chat model as long as it takes. Err: it can't be had, and why.
pub async fn turn(e: &Arc<Engines>, by: &str) -> Result<At, String> {
    let mut seen = e.watch();
    // It asks once, again when something changed that can concern it, and now and then so that its wish goes on.
    let what = |s: &super::Seen| (s.stage, s.loaded.clone(), s.working.is_some(), s.stopped, s.trouble.as_ref().map(|t| t.at));
    let mut again = false;
    loop {
        let was = what(&seen.borrow_and_update());
        match e.want(Need::Chat, false, By::person(by).again(again)).await {
            UseSay::Ready => if let Some(at) = model_now(e) { return Ok(at); },
            UseSay::No(t) => return Err(t),
            UseSay::Coming | UseSay::Busy => {}
        }
        again = true;
        let _ = tokio::time::timeout(RENEW, seen.wait_for(|s| what(s) != was)).await;
    }
}
/// The lines from the model as they come. Ok: it finished.
async fn pump(at: &At, a: &Answer, ask: Bytes) -> Result<(), String> {
    const OFF: &str = "The chat model is not running.";
    let mut r = at.request(Method::POST, "/v1/chat/completions", None).ok_or(OFF)?;
    r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    *r.body_mut() = Body::from(ask);
    let r = at.http.request(r).await.map_err(|_| OFF.to_string())?;
    let code = r.status();
    if !code.is_success() {
        let b = Limited::new(r.into_body(), 1 << 20).collect().await.map(|b| b.to_bytes()).unwrap_or_default();
        let v = json::read(&b).map(|v| v.0).unwrap_or_default();
        return Err(Some(json::text(v.get("error").and_then(|e| e.get("message"))).to_string()).filter(|t| !t.is_empty()).unwrap_or_else(|| format!("The model answered HTTP {}", code.as_u16())));
    }
    let (mut body, mut rest) = (r.into_body(), Vec::new());
    while let Some(f) = body.frame().await {
        let Ok(f) = f else { return Err(CUT.into()) };
        let Ok(d) = f.into_data() else { continue };
        rest.extend_from_slice(&d);
        while let Some(i) = rest.iter().position(|c| *c == b'\n') {
            let l: Vec<u8> = rest.drain(..=i).collect();
            let l = String::from_utf8_lossy(&l).trim_end().to_string();
            match l.strip_prefix("data:") { Some(d) if d.trim() == "[DONE]" => return Ok(()), Some(_) => a.add(l), None => {} }
        }
    }
    Err(CUT.into())
}
/// Writes down what is new every few seconds, and at the end.
async fn keeps(e: Arc<Engines>, id: String, a: Arc<Answer>) {
    let mut seen = a.state.subscribe();
    let mut kept = 0;
    loop {
        let _ = tokio::time::timeout(FLUSH, seen.wait_for(|s| s.1)).await;
        let (n, over) = *a.state.borrow();
        let more: String = a.lines.lock().map_or_else(|_| String::new(), |l| l.get(kept..n).unwrap_or_default().iter().map(|l| format!("{l}\n")).collect());
        if n > kept || over {
            let (d, i) = (e.data.clone(), id.clone());
            match tokio::task::spawn_blocking(move || d.answer_goes_on(&i, &more, over)).await { Ok(Ok(())) => kept = n, Ok(Err(f)) => log::line(&format!("an answer can't be kept: {f}")), Err(_) => {} }
        }
        if over { return; }
    }
}
/// GET /gw/llm/stream/<id>?from=N&c=<page>: every line from N on, and a sign of life in between.
pub async fn read(e: &Arc<Engines>, id: &str, from: usize, page: &str) -> Response<Body> {
    let Some(a) = e.answers.get(id) else {
        let (d, i) = (e.data.clone(), id.to_string());
        return match tokio::task::spawn_blocking(move || d.answer(&i)).await {
            Ok(Ok(Some((l, true)))) => { let (tx, rx) = mpsc::channel(1); let t: String = l.get(from..).unwrap_or_default().iter().map(|l| format!("{l}\n\n")).collect(); let _ = tx.send(Bytes::from(format!(": ok\n\n{t}"))).await; sse(rx) }
            Ok(Err(f)) => { log::line(&format!("an answer: {f}")); files::problem(503, "Northstar can't read that answer right now.") }
            _ => files::problem(404, "That answer is no longer on your computer. Press Regenerate."),
        };
    };
    let (tx, rx) = mpsc::channel::<Bytes>(8);
    // A newer connection of the same page takes over from the one before.
    let mut replaced = { let (t, r) = watch::channel(()); if let Ok(mut m) = a.readers.lock() { m.insert(page.into(), t); } r };
    tokio::spawn(async move {
        let (mut from, mut state) = (from, a.state.subscribe());
        if tx.send(Bytes::from_static(b": ok\n\n")).await.is_err() { return; }
        loop {
            let (n, over) = *state.borrow_and_update();
            if from < n {
                let t: String = a.lines.lock().map_or_else(|_| String::new(), |l| l.get(from..n).unwrap_or_default().iter().map(|l| format!("{l}\n\n")).collect());
                from = n;
                // A phone that stops reading is let go after two minutes. It comes back where it left off.
                if !matches!(tokio::time::timeout(Duration::from_secs(120), tx.send(Bytes::from(t))).await, Ok(Ok(()))) { return; }
                continue;
            }
            if over { return; }
            tokio::select! { r = state.changed() => if r.is_err() { return; }, () = tokio::time::sleep(PING) => if tx.try_send(Bytes::from_static(b": ping\n\n")).is_err() { return; }, () = tx.closed() => return, r = replaced.changed() => if r.is_err() { return; } }
        }
    });
    sse(rx)
}

/// Passes a request on to an engine and its answer back as it comes. `talks`: it counts as an answer until it ends.
pub async fn relay(at: &At, req: Request<Body>, path: &str, talks: Option<Talking>) -> Response<Body> {
    let (p, body) = req.into_parts();
    let Some(mut r) = at.request(p.method, path, None) else { return files::problem(400, "not an address") };
    for h in [header::CONTENT_TYPE, header::CONTENT_LENGTH, header::ACCEPT] { if let Some(v) = p.headers.get(&h) { r.headers_mut().insert(h, v.clone()); } }
    *r.body_mut() = body;
    let stop = talks.as_ref().map(|t| t.stop.clone()).unwrap_or_default();
    let r = tokio::select! { r = at.http.request(r) => r, () = stop.cancelled() => return files::problem(503, "The model is needed for something else.") };
    let Ok(r) = r else { return files::problem(503, "The engine did not answer.") };
    let (code, kind) = (r.status(), r.headers().get(header::CONTENT_TYPE).cloned());
    let (tx, rx) = mpsc::channel::<Bytes>(64);
    tokio::spawn(async move {
        let (mut b, _talks) = (r.into_body(), talks);
        loop {
            // The one who asked hung up: letting go of the answer here tells the engine to stop.
            let f = tokio::select! { f = b.frame() => f, () = tx.closed() => return, () = stop.cancelled() => return };
            // One who doesn't read on (a laptop that sleeps, a program that hangs) must not hold the graphics card.
            match f { Some(Ok(f)) => if let Ok(d) = f.into_data() { let sent = tokio::select! { r = tokio::time::timeout(UNREAD, tx.send(d)) => matches!(r, Ok(Ok(()))), () = stop.cancelled() => false }; if !sent { return; } }, _ => return }
        }
    });
    let mut out = files::answer(code, &[(header::CACHE_CONTROL, "no-store"), (HeaderName::from_static("x-accel-buffering"), "no"), (header::X_CONTENT_TYPE_OPTIONS, "nosniff")], Body::from_stream(Pipe(rx)));
    out.headers_mut().insert(header::CONTENT_TYPE, kind.unwrap_or(HeaderValue::from_static("application/json")));
    out
}
/// What was asked, whole, before it counts as a question: one that is sent slowly, or never to its end, holds nothing up.
pub async fn whole(req: Request<Body>, most: usize) -> Result<Request<Body>, Response<Body>> {
    let (p, body) = req.into_parts();
    match Limited::new(body, most).collect().await { Ok(b) => Ok(Request::from_parts(p, Body::from(b.to_bytes()))), Err(_) => Err(files::problem(413, "The request is too large, or it broke off.")) }
}
/// The language model that is loaded now, for a request that doesn't wait for one.
pub fn model_now(e: &Engines) -> Option<At> { let s = e.now(); (s.stage == super::Stage::Ready).then(|| s.at.get("llm").cloned()).flatten() }
