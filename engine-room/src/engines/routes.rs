//! The page's own addresses for everything that needs the graphics card, answered here once the engines are in Rust. The page of
//! today asks them as before. What is new for it: an ask is written down and waits its turn, so nothing says "not ready" any more.
use super::{Engines, Need, Stage, answers, inside, keeper::{By, FreeSay, UseSay}, new_id, parts, power, spec::{self, Models}};
use crate::{Door, data::{Fault, jobs::{self, Job, State}, json, now}, files, log};
use axum::{body::{Body, Bytes}, http::{HeaderMap, HeaderValue, Method, Request, Response, StatusCode, header}};
use http_body_util::{BodyExt, Limited};
use serde_json::{Map, Value, json};
use std::{sync::Arc, time::Duration};
use tokio_util::sync::CancellationToken;

pub fn say(code: u16, v: &Value) -> Response<Body> { files::answer(StatusCode::from_u16(code).unwrap_or(StatusCode::OK), &[(header::CONTENT_TYPE, "application/json; charset=utf-8"), (header::CACHE_CONTROL, "no-store"), (header::X_CONTENT_TYPE_OPTIONS, "nosniff")], json::write(v)) }
fn not_kept(f: &Fault) -> &'static str { log::line(&format!("the waiting list: {f}")); if crate::data::disk_is_full(f) { "Your computer's disk is full, so this could not be put in line." } else { "Northstar could not save or read this. The log (front-door.log) says more." } }
fn no(f: &Fault) -> Response<Body> { files::problem(500, not_kept(f)) }

/// The engines, when this address is one that they answer.
pub fn mine(door: &Door, path: &str) -> Option<Arc<Engines>> {
    let path = path.to_ascii_lowercase(); // the old gateway doesn't tell /GW/use from /gw/use, and must not answer here behind the engines' back
    let under = |p: &str| path.strip_prefix(p).is_some_and(|r| r.is_empty() || r.starts_with('/'));
    let exact = ["/gw/use", "/gw/unload", "/gw/status", "/gw/upscale", "/gw/voice/tts", "/gw/music", "/api/v1/connections"];
    door.engines.clone().filter(|_| exact.contains(&path.as_str()) || ["/sdcpp", "/v1", "/sdapi", "/llm", "/gw/llm", "/gw/task", "/gw/energy", "/api/v1/jobs", "/api/v1/engines"].iter().any(|p| under(p)))
}
pub async fn serve(door: &Arc<Door>, e: Arc<Engines>, who: &crate::Caller, req: Request<Body>) -> Response<Body> {
    let most = door.settings.body_most();
    let (path, query) = (req.uri().path().to_string(), req.uri().query().unwrap_or_default().to_string());
    let low = path.to_ascii_lowercase();
    let post = req.method() == Method::POST;
    let arg = |n: &str| query.split('&').find_map(|p| p.strip_prefix(n)?.strip_prefix('=')).and_then(files::decode).unwrap_or_default();
    let chat = req.headers().get("x-northstar-chat").and_then(|v| v.to_str().ok()).map(str::to_string).filter(|c| crate::data::chats::good_id(c));
    let last = |p: &str| low.strip_prefix(p).and_then(|_| path.get(p.len()..)).unwrap_or_default().to_string();
    match (post, low.as_str()) {
        (false, "/gw/status") => return say(200, &status(door, &e).await),
        (true, "/gw/llm/start") => return answers::start(&e, arg("id"), chat, req.into_body(), most).await,
        (false, p) if p.starts_with("/gw/llm/stream/") => return answers::read(&e, &last("/gw/llm/stream/"), arg("from").parse().unwrap_or(0), &arg("c")).await,
        (_, p) if p.starts_with("/llm/") => {
            let req = match answers::whole(req, most).await { Ok(r) => r, Err(no) => return no };
            let Some(at) = answers::model_now(&e) else { return files::problem(503, "The chat model is not running.") };
            let talks = post.then(|| e.talking(&chat.map_or("chat".into(), |c| format!("chat:{c}")), CancellationToken::new()));
            let to = req.uri().path_and_query().and_then(|q| q.as_str().get(4..)).unwrap_or("/").to_string();
            return answers::relay(&at, req, &to, talks).await;
        }
        (false, "/gw/energy" | "/gw/energy/details" | "/api/v1/connections") => return power::serve(&e, &low, arg("range"), None).await,
        (false, "/api/v1/engines") => { let mut s = inside::state_now(&e).await; if let (Some(o), Some(i)) = (s.as_object_mut(), &door.inside) { o.insert("model".into(), i.model().into()); } return say(200, &s); }
        (false, "/api/v1/jobs") => return list(&e).await,
        (false, p) if p.starts_with("/sdcpp/v1/jobs/") => return picture_job(&e, &last("/sdcpp/v1/jobs/")).await,
        (false, p) if p.starts_with("/gw/task/") => return match find(&e, &last("/gw/task/")).await { Ok(Some(j)) => task(&e, &j).await, Ok(None) => door.pass(req, who).await, Err(f) => no(&f) },
        (true, p) if p.starts_with("/sdcpp/v1/jobs/") && p.ends_with("/cancel") => return stop(&e, last("/sdcpp/v1/jobs/").trim_end_matches(|c: char| c != '/').trim_end_matches('/')).await,
        (true, p) if p.starts_with("/api/v1/jobs/") && p.ends_with("/stop") => return stop(&e, last("/api/v1/jobs/").trim_end_matches(|c: char| c != '/').trim_end_matches('/')).await,
        (true, p) if p.starts_with("/api/v1/jobs/") && p.ends_with("/now") => return match e.job_now(last("/api/v1/jobs/").trim_end_matches(|c: char| c != '/').trim_end_matches('/').to_string()).await { Ok(true) => say(200, &json!({ "ok": true })), Ok(false) => files::problem(404, "This job is no longer waiting."), Err(f) => no(&f) },
        (true, p) if p.starts_with("/api/v1/jobs/") && p.ends_with("/again") => return match e.again(last("/api/v1/jobs/").trim_end_matches(|c: char| c != '/').trim_end_matches('/').to_string()).await { Ok(Some(j)) => say(200, &json!({ "ok": true, "id": j.id })), Ok(None) => files::problem(404, "This job is no longer in the list."), Err(f) => no(&f) },
        (true, "/api/v1/jobs/clear") => { let d = e.data.clone(); return match tokio::task::spawn_blocking(move || d.clear_failed()).await { Ok(Ok(n)) => say(200, &json!({ "ok": true, "cleared": n })), Ok(Err(f)) => no(&f), Err(_) => files::problem(500, "Northstar could not change the list.") }; }
        (true, "/api/v1/jobs/go-on") => { e.send(super::Msg::Look); return say(200, &json!({ "ok": true })); }
        (true, "/gw/use" | "/gw/unload" | "/gw/upscale" | "/gw/voice/tts" | "/gw/music" | "/gw/llm/stop" | "/gw/task/cancel" | "/gw/energy/rate" | "/sdcpp/v1/img_gen" | "/sdcpp/v1/vid_gen") => {}
        _ => return files::problem(404, "not found"),
    }
    let (p, body) = req.into_parts();
    let b = match Limited::new(body, most).collect().await { Ok(b) => b.to_bytes(), Err(_) => return files::problem(413, "The request is too large.") };
    let Some(Value::Object(a)) = (if b.is_empty() { Some(json!({})) } else { json::read(&b).map(|v| v.0) }) else { return files::problem(400, "The request can't be read.") };
    match low.as_str() {
        "/gw/use" => use_it(door, &e, &a).await,
        "/gw/unload" => match e.free(json::yes(a.get("force")), None).await {
            FreeSay::Free => say(200, &json!({ "ok": true, "off": true })),
            FreeSay::Coming => say(202, &json!({ "ok": true, "switching": true })),
            FreeSay::Busy => say(409, &json!({ "error": "in-use", "status": status(door, &e).await })),
        },
        "/gw/energy/rate" => power::serve(&e, "/gw/energy/rate", String::new(), Some(a)).await,
        "/gw/llm/stop" => { e.answers.stop(json::text(a.get("id"))); say(200, &json!({ "ok": true })) }
        "/gw/task/cancel" => {
            let id = json::text(a.get("task")).to_string();
            if jobs::good_id(&id) { return stop(&e, &id).await; }
            door.pass(Request::from_parts(p, Body::from(b)), who).await
        }
        _ => {
            let kind = match low.as_str() { "/sdcpp/v1/img_gen" => "img_gen", "/sdcpp/v1/vid_gen" => "vid_gen", "/gw/upscale" => "upscale", "/gw/voice/tts" => "voice", _ => "music" };
            let Some(meta) = about(p.headers.get("x-northstar-meta")) else { return files::problem(400, "The model that this is for can't be read.") };
            match add(&e, kind, named(&p.headers), a, &meta, false).await {
                Ok(j) if kind.ends_with("_gen") => say(202, &json!({ "id": j.id, "status": "queued" })),
                Ok(j) => say(202, &json!({ "task": j.id })),
                Err((code, t)) => files::problem(code, &t),
            }
        }
    }
}
/// Which model, mode and picture the ask is for. None: it can't be read, and then no other model may take its place.
fn about(h: Option<&HeaderValue>) -> Option<Map<String, Value>> {
    let Some(h) = h else { return Some(Map::new()) };
    // A model's name can have any letter in it, and a browser sends those of Latin as one byte each.
    let v = json::read(h.as_bytes()).filter(|v| !v.1).or_else(|| json::read(h.as_bytes().iter().map(|c| char::from(*c)).collect::<String>().as_bytes()))?;
    if let Value::Object(o) = v.0 { Some(o) } else { None }
}
/// The name that the page gave its ask: sent twice (a phone that lost the answer), it is still one job.
fn named(h: &HeaderMap) -> Option<String> { h.get("x-northstar-ask").and_then(|v| v.to_str().ok()).filter(|i| jobs::good_id(i)).map(str::to_string) }

/// A new job from what the page (or the Code agent's Studio job) asked for.
pub async fn add(e: &Arc<Engines>, kind: &'static str, id: Option<String>, a: Map<String, Value>, meta: &Map<String, Value>, agent: bool) -> Result<Job, (u16, String)> {
    let bad = |t: &str| (400, t.to_string());
    let text = |k: &str| json::text(a.get(k)).to_string();
    let short = |t: String| t.chars().take(140).collect::<String>();
    let mut more = Map::new();
    let (need, ask, title) = match kind {
        "img_gen" | "vid_gen" => {
            let m = Models::read(&e.root).map_err(|t| (409, t))?;
            let want = json::text(meta.get("profile"));
            // A page from before the change names no model: the one that is loaded, as it was.
            let s = e.now();
            let on = if want.is_empty() { s.to.as_ref().map(|t| &t.0).or(s.wish.as_ref()).or(s.loaded.as_ref()).and_then(Need::profile).unwrap_or_default().to_string() } else { want.to_string() };
            if !on.is_empty() && !m.known(&on) { return Err(bad("unknown profile")); }
            let about: Map<String, Value> = ["model", "mode", "parent"].iter().filter_map(|k| Some((k.to_string(), meta.get(*k)?.clone()))).collect();
            more.insert("meta".into(), about.into());
            more.insert("body".into(), json!({ "prompt": text("prompt"), "width": a.get("width"), "height": a.get("height"), "seed": a.get("seed"), "sample_params": { "sample_steps": a.get("sample_params").and_then(|s| s.get("sample_steps")) } }));
            let t = text("prompt");
            (Need::Image(on), Value::Object(a), t)
        }
        "upscale" => {
            let (d, id) = (e.data.clone(), text("id"));
            let src = tokio::task::spawn_blocking(move || d.gallery_entry(&id)).await.ok().and_then(Result::ok).flatten().filter(|s| matches!(json::text(s.get("kind")), "" | "image")).ok_or((404, "image not found".to_string()))?;
            let with = Models::read(&e.root).and_then(|m| spec::upscaler(&e.root, &m)).map_err(|t| (409, t))?.ok_or((409, "No upscaler yet. Pick one in Settings.".to_string()))?;
            let t = json::text(src.get("prompt")).to_string();
            (Need::Image(String::new()), json!({ "source": src, "repeats": json::number(a.get("repeats")).unwrap_or(1.0).clamp(1.0, 2.0) as i64, "upscaler": with }), t)
        }
        "voice" => {
            let t = text("text");
            if t.trim().is_empty() { return Err(bad("There is no text to speak.")); }
            (Need::Voice, json!({ "text": t, "voice": text("voice"), "temperature": a.get("temperature") }), t)
        }
        _ => {
            let (long, plain, seed) = (json::number(a.get("duration")).filter(|n| *n != 0.0).unwrap_or(60.0).clamp(10.0, 300.0), json::yes(a.get("instrumental")), json::number(a.get("seed")).map_or(0, |n| n as i64));
            let t = text("prompt");
            // MP3 needs ffmpeg, which setup puts beside the engine.
            let body = json!({ "prompt": t, "lyrics": if plain { "[Instrumental]".to_string() } else { text("lyrics") }, "audio_duration": long, "batch_size": 1, "audio_format": "mp3", "inference_steps": 8, "thinking": true, "vocal_language": "en", "use_random_seed": seed == 0, "seed": if seed == 0 { -1 } else { seed } });
            (Need::Music, json!({ "body": body, "write_lyrics": json::yes(a.get("auto_lyrics")) && !plain }), t)
        }
    };
    // What can't be made is said now, not after an hour in the line.
    // One whose engine is still being installed waits for that in the line. The Code agent sits and waits for its answer, so it is told instead.
    if agent || !parts::coming(&e.root, &need) { spec::of(&e.root, &e.card, &need).map_err(|t| (409, t))?; }
    more.insert("title".into(), short(title).into());
    if agent { more.insert("agent".into(), true.into()); }
    e.add(id.unwrap_or_else(new_id), kind, need, more, ask).await.map_err(|f| (500, not_kept(&f).into()))
}

async fn use_it(door: &Arc<Door>, e: &Arc<Engines>, a: &Map<String, Value>) -> Response<Body> {
    let (engine, profile) = (json::text(a.get("engine")), json::text(a.get("profile")));
    // One wish for each page. What it says again while it waits is no new press, and it can take it back.
    let page: String = json::text(a.get("page")).chars().filter(char::is_ascii_alphanumeric).take(40).collect();
    let who = if page.is_empty() { page } else { format!("page:{page}") };
    if json::yes(a.get("cancel")) { e.send(super::Msg::Unwish(who)); return say(200, &json!({ "ok": true })); }
    let Some(need) = Need::of(engine, profile) else { return files::problem(400, "unknown engine") };
    if let Need::Image(p) = &need && !p.is_empty() && !Models::read(&e.root).is_ok_and(|m| m.known(p)) { return files::problem(400, "unknown profile"); }
    if !json::yes(a.get("again")) { log::line(&format!("the graphics card is asked for: {engine} {profile}{}", if json::yes(a.get("force")) { ", now" } else { "" })); }
    // Before anything is stopped for it: the page keeps the wish and asks again, or hears why it can't work.
    if let Some((code, v)) = parts::say(&e.root, &need) { return say(code, &v); }
    if need.talks() && !spec::chat_is_added(&e.root, &e.card) { return files::problem(503, &parts::not_added("llm")); }
    match e.want(need, json::yes(a.get("force")), By::person(who).again(json::yes(a.get("again")))).await {
        UseSay::Ready => say(200, &json!({ "ok": true, "ready": true })),
        UseSay::Coming => say(202, &json!({ "ok": true, "switching": true })),
        UseSay::Busy => say(409, &json!({ "error": "media-busy", "status": status(door, e).await })),
        UseSay::No(t) => files::problem(400, &t),
    }
}

async fn find(e: &Engines, id: &str) -> Result<Option<Job>, Fault> {
    if !jobs::good_id(id) { return Ok(None); }
    let (d, i) = (e.data.clone(), id.to_string());
    tokio::task::spawn_blocking(move || d.job(&i)).await.map_err(|_| Fault("the store did not answer".into()))?
}
async fn stop(e: &Engines, id: &str) -> Response<Body> {
    match e.stop_job(id.to_string()).await {
        Ok(true) => say(200, &json!({ "ok": true, "status": "cancelled" })),
        // It ended a moment ago: that is no error.
        Ok(false) => match find(e, id).await { Ok(Some(j)) => say(200, &json!({ "ok": true, "status": word(&j) })), Ok(None) => files::problem(404, "unknown task"), Err(f) => no(&f) },
        Err(f) => no(&f),
    }
}
fn word(j: &Job) -> &'static str { match j.state { State::Done => "done", State::Failed => "failed", State::Stopped => "cancelled", _ => "running" } }
/// How many are made before this one.
fn ahead(e: &Engines, j: &Job) -> usize { let s = e.now(); s.line.iter().take_while(|o| o.id != j.id).count() }
fn progress(e: &Engines, j: &Job) -> Map<String, Value> { if e.now().working.as_ref().is_some_and(|w| w.0 == j.id) { e.progress.lock().map(|p| p.clone()).unwrap_or_default() } else { Map::new() } }

/// As sd-server says it, which is what the page reads. `left`: seconds for the remaining steps, measured on this job, or null.
async fn picture_job(e: &Engines, id: &str) -> Response<Body> {
    let j = match find(e, id).await { Ok(Some(j)) => j, Ok(None) => return files::problem(404, "unknown task"), Err(f) => return no(&f) };
    let mut p = progress(e, &j);
    let mut o = json!({ "id": j.id, "status": match j.state { State::Waiting | State::Loading => "queued", State::Running | State::Saving => "generating", State::Done => "completed", State::Failed => "failed", State::Stopped => "cancelled" }, "state": j.state.word(), "queue_position": ahead(e, &j), "progress": p.remove("progress"), "preview": p.remove("preview"), "left": p.remove("left") });
    if j.state == State::Failed && let Some(o) = o.as_object_mut() { o.insert("error".into(), json!({ "message": j.text("why") })); }
    say(200, &o)
}
async fn task(e: &Engines, j: &Job) -> Response<Body> {
    let p = progress(e, j);
    let entry = match j.made().first().cloned() { Some(id) => { let d = e.data.clone(); tokio::task::spawn_blocking(move || d.gallery_entry(&id)).await.ok().and_then(Result::ok).flatten() } None => None };
    let began = j.body.get("started").and_then(Value::as_i64).unwrap_or(j.asked);
    let stage = match j.state { State::Running => p.get("stage").and_then(Value::as_str).unwrap_or(match j.kind.as_str() { "voice" => "speaking", "upscale" => "upscaling", _ => "composing" }), s => s.word() };
    say(200, &json!({ "id": j.id, "kind": j.kind, "status": word(j), "stage": stage, "queue_position": ahead(e, j), "progress": p.get("text"), "elapsed": (if j.state.open() { now() } else { j.changed } - began).max(0) / 1000, "entry": entry, "error": (j.state == State::Failed).then(|| j.text("why")), "title": null }))
}
/// One job for the list of all.
fn row(j: &Job) -> Value {
    let mut o = json!({ "id": j.id, "kind": j.kind, "state": j.state.word(), "asked": j.asked, "changed": j.changed, "title": j.text("title"), "mode": json::text(j.body.get("meta").and_then(|m| m.get("mode"))) });
    if let Some(o) = o.as_object_mut() { for k in ["need", "body", "why", "made", "started", "agent"] { if let Some(v) = j.body.get(k) { o.insert(k.into(), v.clone()); } } }
    o
}
async fn list(e: &Engines) -> Response<Body> { match jobs_now(e).await { Ok(v) => say(200, &v), Err(f) => no(&f) } }
/// The waiting list, and what ended lately.
pub async fn jobs_now(e: &Engines) -> Result<Value, Fault> {
    let d = e.data.clone();
    let (line, ended) = tokio::task::spawn_blocking(move || Ok::<_, Fault>((d.line()?, d.ended_lately()?))).await.map_err(|_| Fault("Northstar could not read the waiting list.".into()))??;
    Ok(json!({ "jobs": line.iter().map(row).collect::<Vec<_>>(), "ended": ended.iter().map(row).collect::<Vec<_>>(), "stopped": e.now().stopped }))
}
/// The same for the stream, which says it again whenever something moves: with how far the working one is, and without what is long
/// and doesn't change (a picture that was handed in, the picture so far).
pub async fn jobs_told(e: &Engines) -> Result<Value, Fault> {
    let mut v = jobs_now(e).await?;
    let working = e.now().working.as_ref().map(|w| w.0.clone());
    let far: Map<String, Value> = e.progress.lock().map(|p| p.iter().filter(|(k, _)| matches!(k.as_str(), "progress" | "text" | "stage" | "left")).map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
    for l in ["jobs", "ended"] {
        for j in v.get_mut(l).and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_object_mut) {
            j.remove("body");
            if working.is_some() && j.get("id").and_then(Value::as_str) == working.as_deref() { j.insert("progress".into(), Value::Object(far.clone())); }
        }
    }
    Ok(v)
}

/// How long the old gateway may take for its part of the status. It has one loop, and the page asks every second.
const PART: Duration = Duration::from_millis(1200);
/// The status as the page knows it: the old gateway's part (what is installed, its own jobs) and over it what is true here.
pub async fn status(door: &Arc<Door>, e: &Arc<Engines>) -> Value {
    let fresh = tokio::time::timeout(PART, door.ask("/gw/status")).await.ok().flatten().and_then(|b: Bytes| json::read(&b)).and_then(|v| if let Value::Object(o) = v.0 { Some(o) } else { None });
    let mut o = match fresh { Some(o) => { if let Ok(mut l) = e.last_status.lock() { l.clone_from(&o); } o } None => e.last_status.lock().map(|l| l.clone()).unwrap_or_default() };
    let s = e.now();
    let m = Models::read(&e.root).unwrap_or_default();
    let on = s.loaded.as_ref().or(s.to.as_ref().map(|t| &t.0));
    let ready = s.stage == Stage::Ready;
    let engine = on.map_or("off", |n| if *n == Need::Talk { "llm" } else { n.engine() });
    let profile = on.filter(|_| ready).and_then(|n| if let Need::Image(p) = n { Some(if p.is_empty() { m.first() } else { p.clone() }) } else { None });
    let llm = on.is_some_and(Need::talks);
    let ws = json::yes(o.get("ws"));
    let switching = match (&s.to, &s.trouble, s.stage) {
        (Some((n, t)), _, _) => json!({ "engine": n.engine(), "profile": n.profile(), "stage": "engine", "elapsed": t.elapsed().as_secs(), "error": null }),
        (None, _, Stage::Stopping) => json!({ "engine": "stop", "profile": null, "stage": "engine", "elapsed": 0, "error": null }),
        (None, Some(t), _) if t.at.elapsed() < Duration::from_secs(600) => json!({ "engine": t.need.as_ref().map(Need::engine), "profile": t.need.as_ref().and_then(Need::profile), "stage": "error", "elapsed": t.at.elapsed().as_secs(), "error": t.why }),
        _ => Value::Null,
    };
    let (d, root, card, same) = (e.data.clone(), e.root.clone(), e.card.clone(), s.same.clone());
    let e2 = e.clone();
    let (saved, code_same, cost, memory) = tokio::task::spawn_blocking(move || (d.gallery_count().ok(), spec::of(&root, &card, &Need::Code).is_ok_and(|c| spec::same(&c) == same), e2.cost(), e2.memory.write())).await.unwrap_or((None, false, Value::Null, Value::Null));
    let theirs = |k: &str| json::number(o.get(k)).unwrap_or(0.0) as usize;
    let busy = theirs("busy") + s.line.len();
    let mut running: Vec<Value> = s.line.iter().map(|j| json!({ "id": j.id, "kind": j.kind, "state": j.state.word(), "mode": json::text(j.body.get("meta").and_then(|m| m.get("mode"))), "title": j.text("title"), "body": j.body.get("body") })).collect();
    if let Some(w) = &s.working { running.sort_by_key(|j| json::text(j.get("id")) != w.0); }
    if let Some(Value::Array(l)) = o.get("running") { running.extend(l.iter().cloned()); }
    let image = match on { Some(Need::Image(_)) => if ready { "ready" } else { "starting" }, _ => "off" };
    let set = json!({
        "engine": engine, "ready": ready, "profile": profile, "profile_label": profile.as_ref().filter(|p| m.profile(p).is_some()).map(|p| m.label(p)), "image": image,
        "llm": llm, "code": llm && ready && ws, "talk": on == Some(&Need::Talk), "talk_ready": ready && on == Some(&Need::Talk), "code_loaded": llm && ready && code_same,
        "speech": s.speech.0, "speech_error": s.speech.1, "busy": busy, "pending": s.line.iter().filter(|j| j.kind.ends_with("_gen")).count(), "running": running, "switching": switching,
        "answering": e.answers.now().max(e.talks.now()), "parked": s.stopped, "cost": cost, "memory": memory, "queue": true, "wish": s.wish.as_ref().map(Need::write), "waiting": s.line.iter().filter(|j| j.state == State::Waiting).count(), "holds": s.holds,
    });
    if let Value::Object(set) = set { o.extend(set); }
    if let Some(n) = saved { o.insert("saved".into(), n.into()); }
    Value::Object(o)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    #[test]
    fn a_models_name_may_have_any_letter() {
        let name = |b: &[u8]| about(Some(&HeaderValue::from_bytes(b).unwrap())).map(|m| json::text(m.get("model")).to_string());
        assert_eq!(name(b"{\"model\":\"Fine \xb7 v1\"}").as_deref(), Some("Fine \u{b7} v1"), "as a browser sends it");
        assert_eq!(name("{\"model\":\"Mod\u{e8}le \u{2728}\"}".as_bytes()).as_deref(), Some("Mod\u{e8}le \u{2728}"));
        assert_eq!(name(br#"{"model":"Fine \u00b7 v1"}"#).as_deref(), Some("Fine \u{b7} v1"), "as the page sends it now");
        assert_eq!((name(b"{\"model\":"), name(b"[1]")), (None, None), "never another model without a word");
        assert_eq!(about(None), Some(Map::new()), "a page from before");
    }
}
