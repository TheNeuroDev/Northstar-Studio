//! A second door, for programs on this computer only. A language model has a port and a key of its own at every start, so everything that
//! talks to it (Code's agent, Clip, 3D models) asks here, with one key that stays the same. The old gateway gets the rest: where the engines
//! are, its turn on the graphics card for Clip and 3D models, and the Code agent's jobs. Its addresses begin with a word that only it knows.
use super::{Engines, Need, Stage, answers, keeper::{By, FreeSay, Msg, UseSay}, routes::{self, say}, run};
use crate::{Door, data::json, files, log};
use axum::{Router, body::Body, extract::{Request, State}, http::{Method, Response, header}};
use http_body_util::{BodyExt, Limited};
use serde_json::{Map, Value, json};
use std::{net::Ipv4Addr, path::Path, sync::Arc};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

/// Where the model has always been: OpenCode's and Clip's settings name it.
const USUAL: u16 = 8099;

pub struct Inside { pub port: u16, /// For everything that asks the model.
    pub key: String, /// For the old gateway.
    pub word: String }
impl Inside {
    pub fn gateway(&self) -> String { format!("http://127.0.0.1:{}/{}", self.port, self.word) }
    pub fn model(&self) -> String { format!("http://127.0.0.1:{}/v1", self.port) }
}
/// secrets\model-key.txt: made once, so that settings that hold it stay right.
pub fn model_key(root: &Path) -> std::io::Result<String> {
    let p = root.join("secrets").join("model-key.txt");
    match std::fs::read_to_string(&p) { Ok(t) if t.trim().len() == 48 && t.trim().bytes().all(|b| b.is_ascii_hexdigit()) => return Ok(t.trim().into()), Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e), _ => {} }
    let k = run::key();
    if let Some(d) = p.parent() { std::fs::create_dir_all(d)?; }
    std::fs::write(&p, &k)?;
    Ok(k)
}
/// Takes the port, and says where it is.
pub async fn open(root: &Path, usual: bool, door_key: &str) -> Result<(TcpListener, Inside), String> {
    let key = model_key(root).map_err(|e| format!("secrets\\model-key.txt: {e}"))?;
    let l = match if usual { TcpListener::bind((Ipv4Addr::LOCALHOST, USUAL)).await.ok() } else { None } {
        Some(l) => l,
        None => { let p = run::free_port(&[]).await.ok_or("no free port for the model's address")?; if usual { log::line(&format!("port {USUAL} is taken by another program: the model is at {p}")); } TcpListener::bind((Ipv4Addr::LOCALHOST, p)).await.map_err(|e| e.to_string())? }
    };
    let port = l.local_addr().map_err(|e| e.to_string())?.port();
    log::line(&format!("the model's address is on port {port}"));
    Ok((l, Inside { port, key, word: crate::sha256_hex(format!("inside {door_key}").as_bytes()) }))
}
pub fn serve(l: TcpListener, door: Arc<Door>, e: Arc<Engines>) { tokio::spawn(async move { let _ = axum::serve(l, Router::new().fallback(enter).with_state((door, e))).await; }); }

/// Compares in the same time wherever they differ.
fn same(a: &str, b: &str) -> bool { a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |x, (a, b)| x | (a ^ b)) == 0 }

async fn enter(State((door, e)): State<(Arc<Door>, Arc<Engines>)>, req: Request) -> Response<Body> {
    let Some(i) = &door.inside else { return files::problem(404, "not found") };
    // Programs send no Origin. A page of some website, open on this computer, does.
    if req.headers().contains_key(header::ORIGIN) { return files::problem(403, "not for web pages"); }
    let full = req.uri().path_and_query().map_or("/", |q| q.as_str()).to_string();
    let path = req.uri().path().to_string();
    if let Some((word, _)) = path.strip_prefix('/').and_then(|p| p.split_once('/')) && same(word, &i.word) {
        let to = full.get(1 + word.len()..).unwrap_or("/").to_string();
        // What only the gateway sees end (Code, Clip, 3D models), for the devices that get their notifications straight from here.
        if to == "/ping" && req.method() == Method::POST { if let Some((Value::Object(o), _)) = Limited::new(req.into_body(), 1 << 16).collect().await.ok().and_then(|b| json::read(&b.to_bytes())) { crate::manage::push::told(&door, &o); } return say(200, &json!({ "ok": true })); }
        return gateway(&e, req, &to, door.settings.body_most()).await;
    }
    if !(path.starts_with("/v1/") || path == "/health" || path == "/props") { return files::problem(404, "not found"); }
    let given = req.headers().get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).unwrap_or_default();
    if !same(given, &i.key) { return files::problem(401, "This address needs Northstar's model key."); }
    let req = match answers::whole(req, door.settings.body_most()).await { Ok(r) => r, Err(no) => return no };
    let Some(at) = answers::model_now(&e) else {
        // OpenCode asks again by itself after this.
        let mut r = files::problem(503, "Code's model isn't loaded: the graphics card is used for something else right now.");
        r.headers_mut().insert(header::RETRY_AFTER, header::HeaderValue::from_static("15"));
        return r;
    };
    let who = if e.now().loaded == Some(Need::Code) { "code" } else { "program" };
    let talks = (req.method() == Method::POST).then(|| e.talking(who, CancellationToken::new()));
    answers::relay(&at, req, &full, talks).await
}

/// How things stand, short.
pub fn state(e: &Engines) -> Value {
    let s = e.now();
    json!({
        "stage": match s.stage { Stage::Off => "off", Stage::Loading => "loading", Stage::Ready => "ready", Stage::Stuck => "stuck", Stage::Stopping => "stopping" },
        "loaded": s.loaded.as_ref().map(Need::write), "to": s.to.as_ref().map(|t| t.0.write()), "wish": s.wish.as_ref().map(Need::write), "models": s.models, "speech": s.speech.0, "speech_error": s.speech.1,
        "working": s.working.as_ref().map(|w| json!({ "id": w.0, "need": w.1.write() })), "holds": s.holds, "stopped": s.stopped, "trouble": s.trouble.as_ref().map(|t| json!({ "need": t.need.as_ref().map(Need::write), "why": t.why })),
        "answering": e.talks.now(), "line": s.line.iter().map(|j| json!({ "id": j.id, "kind": j.kind, "state": j.state.word(), "mode": json::text(j.body.get("meta").and_then(|m| m.get("mode"))), "agent": j.body.get("agent") })).collect::<Vec<_>>(), "card": e.card.write(), "memory": e.memory.write(),
    })
}
/// The same, in a thread of its own: it asks the graphics card.
pub async fn state_now(e: &Arc<Engines>) -> Value { let e = e.clone(); tokio::task::spawn_blocking(move || state(&e)).await.unwrap_or_default() }
async fn gateway(e: &Arc<Engines>, req: Request, to: &str, most: usize) -> Response<Body> {
    let path = to.split('?').next().unwrap_or(to).to_string();
    // An engine's own addresses, with its key put in here.
    for (name, from) in [("llm", "/llm/"), ("voice", "/voice/"), ("speech", "/speech/")] {
        if path.starts_with(from) {
            let req = match answers::whole(req, most).await { Ok(r) => r, Err(no) => return no };
            let s = e.now();
            let at = if name == "speech" { s.speech_at.clone() } else { s.at.get(name).cloned() }.filter(|_| name == "speech" || s.stage == Stage::Ready);
            let Some(at) = at else { return files::problem(503, "That engine is not running.") };
            let talks = (req.method() == Method::POST && name != "speech").then(|| e.talking("voice-control", CancellationToken::new()));
            return answers::relay(&at, req, to.get(from.len() - 1..).unwrap_or("/"), talks).await;
        }
    }
    let post = req.method() == Method::POST;
    if !post { return match path.as_str() { "/state" => say(200, &state_now(e).await), p => match p.strip_prefix("/job/") { Some(id) => job(e, id).await, None => files::problem(404, "not found") } }; }
    let Ok(b) = Limited::new(req.into_body(), most).collect().await else { return files::problem(413, "too big") };
    let a = match json::read(&b.to_bytes()) { Some((Value::Object(o), _)) => o, _ => Map::new() };
    let who = Some(json::text(a.get("holder")).to_string()).filter(|h| !h.is_empty());
    let need = || Need::of(json::text(a.get("engine")), json::text(a.get("profile")));
    match path.as_str() {
        "/use" if json::yes(a.get("cancel")) => { e.send(Msg::Unwish(who.unwrap_or_default())); say(200, &json!({ "ok": true })) }
        "/use" => { let Some(n) = need() else { return files::problem(400, "unknown engine") }; say(200, &match e.want(n, json::yes(a.get("force")), By::program(who.unwrap_or_else(|| "gateway".into())).again(json::yes(a.get("again")))).await { UseSay::Ready => json!({ "is": "ready" }), UseSay::Coming => json!({ "is": "coming" }), UseSay::Busy => json!({ "is": "busy" }), UseSay::No(t) => json!({ "is": "no", "why": t }) }) }
        "/free" => say(200, &json!({ "is": match e.free(json::yes(a.get("force")), who).await { FreeSay::Free => "ready", FreeSay::Coming => "coming", FreeSay::Busy => "busy" } })),
        "/hold" => match who { Some(w) => { let ok = e.hold(w, need()).await; say(200, &json!({ "ok": ok })) } None => files::problem(400, "who?") },
        "/holds" => { e.keep_awake.store(json::yes(a.get("awake")), std::sync::atomic::Ordering::SeqCst); e.send(Msg::Holds(a.get("all").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect())); say(200, &json!({ "ok": true })) }
        "/speech" => { e.send(Msg::Speech); say(200, &json!({ "ok": true })) }
        "/job" => {
            let kind = match json::text(a.get("kind")) { "image" => "img_gen", "voice" => "voice", "music" => "music", _ => return files::problem(400, "unknown kind") };
            let part = |k: &str| if let Some(Value::Object(o)) = a.get(k) { o.clone() } else { Map::new() };
            match routes::add(e, kind, Some(json::text(a.get("id")).to_string()).filter(|i| crate::data::jobs::good_id(i)), part("ask"), &part("meta"), true).await { Ok(j) => say(200, &json!({ "id": j.id })), Err((c, t)) => files::problem(c, &t) }
        }
        p => match p.strip_prefix("/job/").and_then(|p| p.strip_suffix("/stop")) { Some(id) => say(200, &json!({ "ok": e.stop_job(id.into()).await.unwrap_or(false) })), None => files::problem(404, "not found") },
    }
}
/// One job of the agent's: how it stands, and the files it made.
async fn job(e: &Engines, id: &str) -> Response<Body> {
    let (d, id) = (e.data.clone(), id.to_string());
    let r = tokio::task::spawn_blocking(move || { let Some(j) = d.job(&id)? else { return Ok(None) }; let mut l = Vec::new(); for m in j.made() { if let Some(g) = d.gallery_entry(&m)? { l.push(g.get("file").cloned().unwrap_or_default()); } } Ok::<_, crate::data::Fault>(Some((j, l))) }).await;
    match r { Ok(Ok(Some((j, l)))) => say(200, &json!({ "state": j.state.word(), "why": j.text("why"), "files": l })), Ok(Ok(None)) => files::problem(404, "unknown job"), _ => files::problem(500, "the store did not answer") }
}
