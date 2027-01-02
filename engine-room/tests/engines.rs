//! The front door with the engines behind it, as the page and the other programs meet them: the real program, stand-in engines, and a
//! small gateway made here. What only the page's addresses do is looked at here. The rules themselves are in src\engines\*_test.rs.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
use axum::{Router, body::{Body, Bytes}, extract::{Request, State}, response::Response};
use http_body_util::BodyExt;
use hyper_util::{client::legacy::Client, rt::TokioExecutor};
use serde_json::{Value, json};
use std::{io::Read, path::PathBuf, process::{Child, Command, Stdio}, sync::{Arc, Mutex, atomic::{AtomicUsize, Ordering::SeqCst}}, time::{Duration, Instant}};

#[path = "../src/engines/made_up.rs"]
mod made_up;
mod open;
use made_up::{Root, root};
#[allow(unused_imports)] // platform\keep.rs looks for it here, and not on every system
use open::seal;

/// The old gateway, as far as it is needed: its part of the status, and a list of what it was told.
#[derive(Clone, Default)]
struct Old { heard: Arc<Mutex<Vec<String>>>, slow: Arc<Mutex<Duration>>, asked: Arc<AtomicUsize> }
async fn old(State(o): State<Old>, r: Request) -> Response<Body> {
    let (path, by) = (r.uri().path().to_string(), r.headers().contains_key("x-northstar-door"));
    let b = r.into_body().collect().await.unwrap().to_bytes();
    let wait = *o.slow.lock().unwrap();
    tokio::time::sleep(wait).await;
    if path == "/gw/status" { o.asked.fetch_add(1, SeqCst); } else { o.heard.lock().unwrap().push(format!("{path} {} {by}", String::from_utf8_lossy(&b))); }
    let v = if path == "/gw/status" { json!({ "engine": "off", "ready": false, "ws": true, "busy": 1, "installed": { "image": true }, "install": { "parts": [{ "key": "cad", "state": "running", "done": 5, "total": 9 }], "ready": 2 }, "running": [{ "id": "clip_1", "kind": "clip", "title": "a clip" }], "chat_model": "Made up" }) } else { json!({ "old": path }) };
    Response::builder().header("content-type", "application/json").body(Body::from(v.to_string())).unwrap()
}
struct Room { r: Root, to: PathBuf, door: Child, port: u16, old: Old, old_port: u16 }
impl Drop for Room { fn drop(&mut self) { let _ = self.door.kill(); let _ = self.door.wait(); } }
fn start(r: &Root, to: &std::path::Path, beside: u16) -> (Child, u16) { start_with(r, to, beside, "new") }
fn start_with(r: &Root, to: &std::path::Path, beside: u16, engines: &str) -> (Child, u16) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_northstar")).args(["serve", "--root"]).arg(&r.0).args(["--port", "0", "--beside", &beside.to_string(), "--engines", engines, "--data"]).arg(to).stdout(Stdio::piped()).spawn().unwrap();
    let (mut out, mut b) = (String::new(), [0u8; 1]);
    while !out.ends_with('\n') { if c.stdout.as_mut().unwrap().read(&mut b).unwrap() == 0 { break; } out.push(b[0] as char); }
    let port = out.trim().strip_prefix("listening on ").unwrap_or_else(|| panic!("{out}")).parse().unwrap();
    (c, port)
}
async fn room(does: Value) -> Room {
    let r = root();
    r.do_this(&does);
    r.write("web/index.html", "<html></html>");
    let to = r.0.parent().unwrap().join("Copy");
    for d in ["Chats", "Studio"] { std::fs::create_dir_all(to.join(d)).unwrap(); }
    std::fs::create_dir_all(r.0.parent().unwrap().join("Studio/.trash")).unwrap();
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (o, old_port) = (Old::default(), l.local_addr().unwrap().port());
    let app = Router::new().fallback(old).with_state(o.clone());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap(); });
    let (door, port) = start(&r, &to, old_port);
    Room { r, to, door, port, old: o, old_port }
}
impl Room {
    /// As a crash or a power cut ends it: nothing is told, nothing is tidied up.
    fn crash_and_start(&mut self) { self.door.kill().unwrap(); self.door.wait().unwrap(); (self.door, self.port) = start(&self.r, &self.to, self.old_port); }
    async fn to(&self, port: u16, method: &str, path: &str, headers: &[(&str, &str)], body: impl Into<Bytes>) -> Response<hyper::body::Incoming> {
        let mut r = Request::builder().method(method).uri(format!("http://127.0.0.1:{port}{path}"));
        for (k, v) in headers { r = r.header(*k, *v); }
        let c: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
        c.request(r.body(Body::from(body.into())).unwrap()).await.unwrap()
    }
    async fn ask(&self, method: &str, path: &str, headers: &[(&str, &str)], v: Value) -> (u16, Value) {
        let own = format!("http://127.0.0.1:{}", self.port);
        let mut h = vec![("origin", own.as_str()), ("content-type", "application/json")];
        h.extend(headers);
        let r = self.to(self.port, method, path, &h, if v.is_null() { String::new() } else { v.to_string() }).await;
        let code = r.status().as_u16();
        let b = r.into_body().collect().await.unwrap().to_bytes();
        (code, serde_json::from_slice(&b).unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&b).into_owned())))
    }
    async fn get(&self, path: &str) -> (u16, Value) { self.ask("GET", path, &[], Value::Null).await }
    async fn post(&self, path: &str, v: Value) -> (u16, Value) { self.ask("POST", path, &[], v).await }
    async fn until(&self, path: &str, what: &str, f: impl Fn(&Value) -> bool) -> Value {
        let end = Instant::now() + Duration::from_secs(20);
        loop { let v = self.get(path).await.1; if f(&v) { return v; } assert!(Instant::now() < end, "never: {what}: {v}\n{}\n{}", self.r.log().join("\n"), self.log()); tokio::time::sleep(Duration::from_millis(40)).await; }
    }
    async fn stream(&self, id: &str, from: usize) -> Vec<String> { let v = self.get(&format!("/gw/llm/stream/{id}?from={from}&c=p1")).await.1; v.as_str().unwrap_or_else(|| panic!("{v}")).lines().filter(|l| l.starts_with("data:")).map(str::to_string).collect() }
    fn log(&self) -> String { std::fs::read_to_string(self.r.0.join("logs/front-door.log")).unwrap_or_default() }
    /// Until the model itself has begun with that many answers: one that is stopped before never reaches it, and nothing is there to be told.
    async fn heard(&self, n: usize) { for _ in 0..400 { if self.did("answers") >= n { return; } tokio::time::sleep(Duration::from_millis(25)).await; } panic!("the model never began: {:?}", self.r.log()); }
    fn did(&self, what: &str) -> usize { self.r.log().iter().filter(|l| l.contains(what)).count() }
    /// The door for programs: its port, the key that they have, and the start of the gateway's own addresses.
    fn inside(&self) -> (u16, String, String) {
        let port = self.log().lines().rev().find_map(|l| l.split_once("the model's address is on port ").map(|x| x.1.trim().parse().unwrap())).unwrap();
        let secret = |n: &str| std::fs::read_to_string(self.r.0.join("secrets").join(n)).unwrap();
        use sha2::Digest;
        let word = sha2::Sha256::digest(format!("inside {}", secret("door-key.txt")).as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
        (port, secret("model-key.txt"), word)
    }
    async fn gateway(&self, method: &str, path: &str, v: Value) -> (u16, Value) {
        let (port, _, word) = self.inside();
        let r = self.to(port, method, &format!("/{word}{path}"), &[], v.to_string()).await;
        let code = r.status().as_u16();
        (code, serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap_or_default())
    }
}
fn picture(prompt: &str) -> Value { json!({ "prompt": prompt, "width": 64, "height": 48, "seed": 3, "batch_count": 1, "sample_params": { "sample_steps": 4 } }) }
fn done(v: &Value) -> bool { v["status"] == "completed" || v["status"] == "done" || v["status"] == "failed" }

#[tokio::test(flavor = "multi_thread")]
async fn todays_page_makes_everything_without_asking_twice() {
    let m = room(json!({ "job_ms": 100 })).await;
    let s = m.get("/gw/status").await.1;
    assert_eq!((&s["engine"], &s["ready"], &s["queue"], &s["installed"]["image"], &s["busy"], &s["chat_model"], &s["switching"]), (&json!("off"), &json!(false), &json!(true), &json!(true), &json!(1), &json!("Made up"), &Value::Null));
    // How much of the card's memory is used: null where nothing can say it, and never missing.
    for p in ["/gw/status", "/api/v1/engines"] { let v = m.get(p).await.1; assert!(v.get("memory").is_some_and(|x| x.is_null() || (x["used"].as_u64() <= x["total"].as_u64() && x["total"].is_u64())), "{p}: {v}"); }
    // No engine runs, and none was asked for first (review problems 17 and 21).
    let (c, a) = m.ask("POST", "/sdcpp/v1/img_gen", &[("x-northstar-meta", r#"{"model":"FINE","mode":"create","profile":"fine","parent":null}"#)], picture("one")).await;
    assert_eq!((c, &a["status"]), (202, &json!("queued")), "{a}");
    let id = a["id"].as_str().unwrap().to_string();
    let v = m.until(&format!("/sdcpp/v1/jobs/{id}"), "the picture", done).await;
    assert_eq!((&v["status"], &v["error"]), (&json!("completed"), &Value::Null));
    let g = m.get("/gw/gallery").await.1;
    assert_eq!((g["count"].clone(), &g["items"][0]["job"], &g["items"][0]["model"], &g["items"][0]["prompt"]), (json!(1), &json!(id), &json!("FINE"), &json!("one")));
    let s = m.get("/gw/status").await.1;
    assert_eq!((&s["engine"], &s["ready"], &s["profile"], &s["profile_label"], &s["image"], &s["saved"]), (&json!("image"), &json!(true), &json!("fine"), &json!("FINE"), &json!("ready"), &json!(1)));
    let entry = g["items"][0]["id"].clone();
    let mut l = Vec::new();
    for (path, v) in [("/gw/upscale", json!({ "id": entry, "repeats": 1 })), ("/gw/voice/tts", json!({ "text": "hello", "voice": "", "temperature": 0.8 })), ("/gw/music", json!({ "prompt": "calm", "duration": 12, "auto_lyrics": true }))] {
        let (c, a) = m.post(path, v).await;
        assert_eq!(c, 202, "{path}: {a}");
        l.push(a["task"].as_str().unwrap().to_string());
    }
    let s = m.get("/gw/status").await.1;
    assert!(s["running"].as_array().unwrap().iter().filter(|r| l.iter().any(|i| r["id"] == **i)).count() >= 2 && s["running"].as_array().unwrap().iter().any(|r| r["id"] == "clip_1"), "{s}");
    for (id, kind) in l.iter().zip(["image", "voice", "music"]) { let v = m.until(&format!("/gw/task/{id}"), id, done).await; assert_eq!((&v["status"], &v["entry"]["kind"], &v["error"]), (&json!("done"), &json!(kind), &Value::Null), "{v}"); }
    // The old gateway hears of each (it sends the pings), and is asked about its own tasks.
    for _ in 0..50 { if m.old.heard.lock().unwrap().len() >= 4 { break; } tokio::time::sleep(Duration::from_millis(50)).await; }
    let h = m.old.heard.lock().unwrap().clone();
    assert_eq!(h.iter().filter(|t| t.starts_with("/gw/inside/notify") && t.ends_with(" true")).count(), 4, "{h:?}");
    let before = m.get(&format!("/gw/task/{}", l[0])).await.1["elapsed"].clone();
    tokio::time::sleep(Duration::from_millis(1100)).await;
    assert_eq!(m.get(&format!("/gw/task/{}", l[0])).await.1["elapsed"], before, "how long it took doesn't grow afterwards");
    assert_eq!(m.get("/gw/task/clip_1").await.1, json!({ "old": "/gw/task/clip_1" }));
    assert_eq!(m.post("/gw/task/cancel", json!({ "task": "clip_1" })).await.1, json!({ "old": "/gw/task/cancel" }));
    let l = m.get("/api/v1/jobs").await.1;
    assert_eq!((l["jobs"].as_array().unwrap().len(), l["ended"].as_array().unwrap().len()), (0, 4));
    assert!(!l.to_string().contains("hello"), "what a finished job asked for is not kept: {l}");
}
/// The stream of a page: what it hears of one subject, until that is as it should be.
struct Page { body: hyper::body::Incoming, had: String }
impl Page {
    async fn until(&mut self, subject: &str, what: &str, f: impl Fn(&Value) -> bool) -> Value {
        let (end, mut last) = (Instant::now() + Duration::from_secs(20), String::new());
        loop {
            while let Some((one, rest)) = self.had.split_once("\n\n") {
                let (kind, data) = (one.lines().find_map(|l| l.strip_prefix("event: ")).unwrap_or_default().to_string(), one.lines().find_map(|l| l.strip_prefix("data: ")).unwrap_or_default().to_string());
                self.had = rest.to_string();
                if kind == subject { let v = serde_json::from_str(&data).unwrap(); if f(&v) { return v; } last = data; }
            }
            let f = tokio::time::timeout(end.saturating_duration_since(Instant::now()), self.body.frame()).await.unwrap_or_else(|_| panic!("never: {what}: {last}")).unwrap().unwrap();
            if let Ok(b) = f.into_data() { self.had.push_str(std::str::from_utf8(&b).unwrap()); }
        }
    }
}
#[tokio::test(flavor = "multi_thread")]
async fn a_page_hears_what_moves_and_asks_nothing() {
    let m = room(json!({ "job_ms": 1500 })).await;
    tokio::time::sleep(Duration::from_millis(800)).await;
    let n = m.old.asked.load(SeqCst);
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(m.old.asked.load(SeqCst), n, "nobody looks, so nobody is asked");
    let r = m.to(m.port, "GET", "/api/v1/live", &[], "").await;
    assert_eq!(r.headers()["content-type"], "text/event-stream; charset=utf-8");
    let mut page = Page { body: r.into_body(), had: String::new() };
    page.until("jobs", "an empty list", |v| v["jobs"] == json!([]) && v["stopped"] == false).await;
    page.until("status", "nothing is loaded", |v| v["engine"] == "off" && v["chat_model"] == "Made up").await;
    let a = m.ask("POST", "/sdcpp/v1/img_gen", &[("x-northstar-meta", r#"{"model":"FINE","mode":"create","profile":"fine","parent":null}"#)], picture("made up")).await.1;
    let id = a["id"].as_str().unwrap().to_string();
    let of = |v: &Value| v["jobs"].as_array().unwrap().iter().find(|j| j["id"] == json!(id)).cloned().unwrap_or_default();
    let v = page.until("jobs", "the job is under way", |v| of(v)["state"] == "running").await;
    assert!(of(&v)["title"] == "made up" && of(&v).get("body").is_none() && of(&v)["progress"].is_object(), "{v}");
    page.until("status", "the engine that makes it", |v| v["engine"] == "image" && v["running"].as_array().unwrap().iter().any(|j| j["id"] == json!(id))).await;
    page.until("jobs", "it is made", |v| v["ended"].as_array().unwrap().iter().any(|j| j["id"] == json!(id) && j["state"] == "done")).await;
    // What failed stays until it is put away.
    assert_eq!(m.post("/api/v1/jobs/clear", json!({})).await, (200, json!({ "ok": true, "cleared": 0 })));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_job_that_failed_can_be_tried_again() {
    let m = room(json!({ "job_ms": 300, "fail": "made-up trouble" })).await;
    let a = m.ask("POST", "/sdcpp/v1/img_gen", &[("x-northstar-ask", "j_00000001"), ("x-northstar-meta", r#"{"profile":"fast"}"#)], picture("made up")).await;
    assert_eq!(a.0, 202, "{a:?}");
    let failed = |v: &Value, id: &str| v["ended"].as_array().unwrap().iter().any(|j| j["id"] == json!(id) && j["state"] == "failed");
    m.until("/api/v1/jobs", "it fails", |v| failed(v, "j_00000001")).await;
    let (c, a) = m.post("/api/v1/jobs/j_00000001/again", json!({})).await;
    let id = a["id"].as_str().unwrap_or_default().to_string();
    assert!(c == 200 && !id.is_empty(), "{c} {a}");
    let v = m.until("/api/v1/jobs", "the same is made once more", |v| failed(v, &id)).await;
    assert!(!failed(&v, "j_00000001"), "only one of them is on the list: {v}");
    assert_eq!(m.post("/api/v1/jobs/j_00000001/again", json!({})).await.0, 404);
}
#[tokio::test(flavor = "multi_thread")]
async fn what_cant_be_made_is_said_at_once() {
    let m = room(json!({})).await;
    let no = async |path: &str, h: &[(&str, &str)], v: Value| { let (c, a) = m.ask("POST", path, h, v).await; assert!((400..500).contains(&c), "{path}: {c} {a}"); a["error"].as_str().unwrap().to_string() };
    assert_eq!(no("/sdcpp/v1/img_gen", &[("x-northstar-meta", r#"{"profile":"../x"}"#)], picture("x")).await, "unknown profile");
    assert_eq!(no("/gw/use", &[], json!({ "engine": "image", "profile": "gone" })).await, "unknown profile");
    assert_eq!(no("/gw/use", &[], json!({ "engine": "toaster" })).await, "unknown engine");
    assert_eq!(no("/gw/upscale", &[], json!({ "id": "nothing" })).await, "image not found");
    assert_eq!(no("/gw/voice/tts", &[], json!({ "text": "  " })).await, "There is no text to speak.");
    std::fs::remove_dir_all(m.r.0.join("audio/ace-step/.venv")).unwrap();
    assert!(no("/gw/music", &[], json!({ "prompt": "x" })).await.contains("Music isn't added yet"));
    std::fs::remove_file(m.r.0.join("image-models/fine.gguf")).unwrap();
    assert!(no("/sdcpp/v1/img_gen", &[("x-northstar-meta", r#"{"profile":"fine"}"#)], picture("x")).await.contains("missing"));
    for (method, path) in [("GET", "/sdcpp/v1/models"), ("POST", "/sdcpp/v1/models/load"), ("GET", "/v1/models"), ("GET", "/sdapi/v1/options"), ("POST", "/gw/inside/notify"), ("POST", "/GW/Inside/let-go"), ("GET", "/sdcpp/v1/jobs/j_12345678"), ("GET", "/gw/llm/stream/s_123456789")] { assert_eq!(m.ask(method, path, &[], Value::Null).await.0, 404, "{path}"); }
    assert_eq!(m.to(m.port, "POST", "/gw/use", &[("origin", "https://example.test")], "{}").await.status(), 403);
    assert_eq!(m.post("/GW/USE", json!({ "engine": "toaster" })).await.0, 400, "the same address in capitals does not reach the old gateway");
    assert!(m.old.heard.lock().unwrap().is_empty());
}
#[tokio::test(flavor = "multi_thread")]
async fn a_job_says_how_long_its_own_steps_still_take() {
    let m = room(json!({ "job_ms": 8000 })).await;
    let mut p = picture("slow"); p["sample_params"] = json!({ "sample_steps": 16 });
    let (_, a) = m.ask("POST", "/sdcpp/v1/img_gen", &[("x-northstar-ask", "j_00000001"), ("x-northstar-meta", r#"{"profile":"fast"}"#)], p).await;
    let at = format!("/sdcpp/v1/jobs/{}", a["id"].as_str().unwrap());
    let first = m.until(&at, "it works", |v| v["status"] == "generating" && v["progress"]["total"] == 16).await;
    assert!(first["left"].is_null(), "nothing measured yet: {first}");
    let v = m.until(&at, "a time", |v| v["left"].is_u64()).await;
    let (left, rest) = (v["left"].as_u64().unwrap(), 16 - v["progress"]["completed"].as_u64().unwrap());
    assert!(left >= 1 && left <= rest && rest < 15, "half a second a step: {v}"); // twice that on a busy computer
    m.until(&at, "it is made", |v| v["status"] == "completed" && v["left"].is_null()).await;
}
#[tokio::test(flavor = "multi_thread")]
async fn one_ask_is_one_job_and_the_line_can_be_changed() {
    let m = room(json!({ "job_ms": 1500 })).await;
    let ask = async |n: u32| m.ask("POST", "/sdcpp/v1/img_gen", &[("x-northstar-ask", &format!("j_0000000{n}")), ("x-northstar-meta", r#"{"profile":"fast"}"#)], picture(&format!("p{n}"))).await;
    for n in [1, 1, 2, 3, 3] { let (c, a) = ask(n).await; assert_eq!((c, &a["id"]), (202, &json!(format!("j_0000000{n}")))); }
    m.until("/sdcpp/v1/jobs/j_00000001", "the first runs", |v| v["status"] == "generating" && v["preview"]["b64_json"].is_string() && v["progress"]["total"] == 4).await;
    assert_eq!((&m.get("/sdcpp/v1/jobs/j_00000002").await.1["queue_position"], &m.get("/sdcpp/v1/jobs/j_00000003").await.1["queue_position"]), (&json!(1), &json!(2)));
    assert!(m.get("/sdcpp/v1/jobs/j_00000002").await.1["left"].is_null(), "what waits has no measured time");
    // The card is asked for: it says what is in the way, and that it is asked for.
    let (c, a) = m.post("/gw/use", json!({ "engine": "llm" })).await;
    assert_eq!((c, &a["error"], a["status"]["running"].as_array().unwrap().len()), (409, &json!("media-busy"), 4));
    assert_eq!(m.post("/gw/unload", json!({})).await.1["error"], "in-use");
    assert_eq!(m.post("/sdcpp/v1/jobs/j_00000002/cancel", Value::Null).await, (200, json!({ "ok": true, "status": "cancelled" })));
    assert_eq!(m.get("/sdcpp/v1/jobs/j_00000002").await.1["status"], "cancelled");
    assert_eq!(m.post("/sdcpp/v1/jobs/j_00000002/cancel", Value::Null).await.0, 200, "stopped already: no error");
    assert_eq!(m.post("/api/v1/jobs/j_00000003/now", json!({})).await.0, 200);
    m.until("/sdcpp/v1/jobs/j_00000003", "the third goes first", |v| v["status"] == "generating").await;
    assert_eq!(m.get("/sdcpp/v1/jobs/j_00000001").await.1["status"], "queued", "it waits again, and is not lost");
    for n in [3, 1] { m.until(&format!("/sdcpp/v1/jobs/j_0000000{n}"), "the end", done).await; }
    assert_eq!(m.get("/gw/gallery").await.1["count"], 2);
}
#[tokio::test(flavor = "multi_thread")]
async fn a_job_survives_a_crash_and_is_made_once() {
    let mut m = room(json!({ "job_ms": 1200 })).await;
    for n in 1..=3 { m.ask("POST", "/sdcpp/v1/img_gen", &[("x-northstar-ask", &format!("j_0000000{n}")), ("x-northstar-meta", r#"{"profile":"fast"}"#)], picture(&format!("p{n}"))).await; }
    const HERON: &str = "nine herons at the blue door";
    m.ask("POST", "/gw/voice/tts", &[("x-northstar-ask", "j_00000004")], json!({ "text": HERON })).await;
    m.until("/sdcpp/v1/jobs/j_00000002", "the second runs", |v| v["status"] == "generating").await;
    m.door.kill().unwrap();
    m.door.wait().unwrap();
    // What waits lies in the store and nowhere else, and the store is sealed.
    let files: Vec<PathBuf> = std::fs::read_dir(&m.to).unwrap().flatten().map(|f| f.path()).filter(|p| p.is_file()).collect();
    assert!(files.iter().any(|p| p.ends_with("northstar.db")) && !files.iter().any(|p| std::fs::read(p).unwrap().windows(HERON.len()).any(|w| w == HERON.as_bytes())), "{files:?}");
    let asks: i64 = open::open(&m.to).query_row("SELECT count(*) FROM jobs WHERE id = 'j_00000004' AND (body LIKE '%nine herons%' OR ask LIKE '%nine herons%')", [], |r| r.get(0)).unwrap();
    assert_eq!(asks, 1, "with the key it is there");
    m.crash_and_start();
    m.until("/sdcpp/v1/jobs/j_00000003", "the last one", done).await;
    let g = m.get("/gw/gallery").await.1;
    let mut l: Vec<String> = g["items"].as_array().unwrap().iter().filter(|e| e["kind"] == "image").map(|e| e["prompt"].as_str().unwrap().into()).collect();
    l.sort();
    assert_eq!(l, ["p1", "p2", "p3"]);
    assert_eq!(g["items"][0]["seed"], "3", "as text: a browser would round a long number");
}
async fn begin(m: &Room, id: &str, chat: &str) -> u16 { m.ask("POST", &format!("/gw/llm/start?id={id}"), &[("x-northstar-chat", chat)], json!({ "stream": true, "messages": [{ "role": "user", "content": "hi" }] })).await.0 }
#[tokio::test(flavor = "multi_thread")]
async fn an_answer_goes_on_without_the_page() {
    let mut m = room(json!({ "words": 20, "word_ms": 60 })).await;
    // Nothing is loaded: the answer waits for its model by itself.
    assert_eq!(begin(&m, "s_aaaaaaaaaa", "c_chat0001").await, 202);
    assert_eq!(begin(&m, "s_aaaaaaaaaa", "c_chat0001").await, 202, "the same question again: its first answer was lost on the way");
    assert_eq!(begin(&m, "s_aaaaaaaaaa", "c_chat0002").await, 400, "that name is taken");
    let all = m.stream("s_aaaaaaaaaa", 0).await;
    assert_eq!((all.len(), all[0].contains("word0"), all[20].as_str()), (21, true, "data: [DONE]"));
    assert_eq!(m.stream("s_aaaaaaaaaa", 18).await, all[18..], "from where the phone was");
    assert_eq!(m.stream("s_aaaaaaaaaa", 99).await, Vec::<String>::new());
    // Long answers from here on: on a busy computer a short one is over before anybody can end it.
    m.r.do_this(&json!({ "words": 2000, "word_ms": 60 }));
    // The same chat asks again: the older answer ends. Another chat's goes on.
    begin(&m, "s_bbbbbbbbbb", "c_chat0001").await;
    m.heard(2).await;
    begin(&m, "s_cccccccccc", "c_chat0001").await;
    assert!(m.stream("s_bbbbbbbbbb", 0).await.len() < 1000);
    // Stop is stop, also for the model.
    m.heard(3).await;
    m.post("/gw/llm/stop", json!({ "id": "s_cccccccccc" })).await;
    assert!(m.stream("s_cccccccccc", 0).await.last().unwrap().ends_with("[DONE]"));
    for _ in 0..200 { if m.did("hung up") >= 2 { break; } tokio::time::sleep(Duration::from_millis(50)).await; }
    assert!(m.did("hung up") >= 2, "the model was told to stop");
    // A crash in the middle: what was written is kept, and says so.
    begin(&m, "s_dddddddddd", "c_chat0002").await;
    m.until("/gw/status", "it writes", |s| s["answering"] == 1).await;
    tokio::time::sleep(Duration::from_millis(1000)).await;
    m.crash_and_start();
    let l = m.stream("s_dddddddddd", 0).await;
    assert!(l.last().unwrap().contains("restarted"), "{l:?}");
    assert_eq!(m.stream("s_aaaaaaaaaa", 0).await, all, "an older one is still there");
    // The chat goes, and its answers with it.
    m.post("/gw/chats/delete", json!({ "ids": ["c_chat0001"] })).await;
    assert_eq!(m.get("/gw/llm/stream/s_aaaaaaaaaa?from=0").await.0, 404);
}
#[tokio::test(flavor = "multi_thread")]
async fn a_picture_waits_for_an_answer_and_a_slow_gateway_holds_up_nothing() {
    let m = room(json!({ "words": 30, "word_ms": 60, "job_ms": 100 })).await;
    m.post("/gw/use", json!({ "engine": "llm" })).await;
    m.until("/gw/status", "Chat", |s| s["engine"] == "llm" && s["ready"] == true).await;
    begin(&m, "s_aaaaaaaaaa", "c_chat0001").await;
    *m.old.slow.lock().unwrap() = Duration::from_secs(20);
    let t = Instant::now();
    m.ask("POST", "/sdcpp/v1/img_gen", &[("x-northstar-ask", "j_00000001"), ("x-northstar-meta", r#"{"profile":"fast"}"#)], picture("x")).await;
    let s = m.get("/gw/status").await.1;
    assert!(t.elapsed() < Duration::from_secs(3) && s["installed"]["image"] == true, "its last word is used: {s}");
    assert_eq!(m.stream("s_aaaaaaaaaa", 0).await.len(), 31, "the answer was not cut off");
    assert_eq!(m.get("/sdcpp/v1/jobs/j_00000001").await.1["status"], "queued");
}
#[tokio::test(flavor = "multi_thread")]
async fn programs_reach_the_model_with_their_key_and_nothing_else() {
    let m = room(json!({ "words": 6, "word_ms": 20, "close_ms": 60 })).await;
    let (port, key, word) = m.inside();
    let bearer = format!("Bearer {key}");
    let code = async |method: &str, path: &str, h: &[(&str, &str)]| m.to(port, method, path, h, "{\"stream\":true}").await.status().as_u16();
    assert_eq!(code("GET", "/v1/models", &[]).await, 401);
    assert_eq!(code("GET", "/v1/models", &[("authorization", "Bearer 000000000000000000000000000000000000000000000000")]).await, 401);
    assert_eq!(code("POST", "/v1/chat/completions", &[("authorization", &bearer)]).await, 503, "nothing is loaded");
    assert_eq!(code("POST", "/v1/chat/completions", &[("authorization", &bearer), ("origin", "http://127.0.0.1:1240")]).await, 403);
    assert_eq!((code("GET", "/state", &[("authorization", &bearer)]).await, code("GET", &format!("/{}/state", "0".repeat(64)), &[]).await, code("GET", &format!("/{word}/state"), &[]).await), (404, 404, 200));
    // As gw\engineroom.ps1 does it.
    assert_eq!(m.gateway("POST", "/use", json!({ "engine": "code" })).await.1["is"], "coming");
    for _ in 0..200 { if m.gateway("GET", "/state", Value::Null).await.1["stage"] == "ready" { break; } tokio::time::sleep(Duration::from_millis(50)).await; }
    let r = m.to(port, "POST", "/v1/chat/completions", &[("authorization", &bearer), ("content-type", "application/json")], "{\"stream\":true}").await;
    let (code, kind) = (r.status().as_u16(), r.headers()["content-type"].to_str().unwrap().to_string());
    let said = String::from_utf8_lossy(&r.into_body().collect().await.unwrap().to_bytes()).into_owned();
    assert_eq!((code, kind.as_str(), said.matches("data:").count()), (200, "text/event-stream", 7), "{said}\n{}\n{}\n{}", m.gateway("GET", "/state", Value::Null).await.1, m.r.log().join("\n"), m.log());
    assert_eq!(m.gateway("POST", "/llm/v1/chat/completions", json!({ "stream": false })).await.0, 200);
    // The Code agent's picture: it takes its turn like any other, and nobody is pinged.
    let (c, j) = m.gateway("POST", "/job", json!({ "kind": "image", "ask": picture("for the agent"), "meta": { "profile": "fast", "mode": "create" } })).await;
    assert_eq!(c, 200, "{j}");
    let id = j["id"].as_str().unwrap().to_string();
    m.gateway("POST", "/free", json!({ "force": true })).await; // Code would keep its model for a minute after an answer
    m.post("/api/v1/jobs/go-on", json!({})).await;
    let v = m.until(&format!("/sdcpp/v1/jobs/{id}"), "the agent's picture", done).await;
    assert_eq!(v["status"], "completed", "{v}");
    let j = m.gateway("GET", &format!("/job/{id}"), Value::Null).await.1;
    assert_eq!((&j["state"], j["files"].as_array().unwrap().len()), (&json!("done"), 1));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(m.old.heard.lock().unwrap().is_empty());
    // Clip takes the card: only when it is free, and only while it says so.
    assert_eq!(m.gateway("POST", "/hold", json!({ "holder": "clip", "engine": "llm" })).await.1["ok"], false);
    let mut has = json!(false); // the picture is done in the store a moment before its engine is free: who wants the card asks again, as the gateway does
    for _ in 0..100 { has = m.gateway("POST", "/hold", json!({ "holder": "mesh" })).await.1["ok"].clone(); if has == true { break; } tokio::time::sleep(Duration::from_millis(100)).await; }
    assert_eq!(has, true);
    m.gateway("POST", "/free", json!({ "holder": "mesh" })).await;
    m.ask("POST", "/sdcpp/v1/img_gen", &[("x-northstar-ask", "j_00000009"), ("x-northstar-meta", r#"{"profile":"fast"}"#)], picture("after")).await;
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert_eq!((m.get("/sdcpp/v1/jobs/j_00000009").await.1["status"].clone(), m.get("/gw/status").await.1["engine"].clone()), (json!("queued"), json!("off")));
    m.gateway("POST", "/holds", json!({ "all": [] })).await;
    m.until("/sdcpp/v1/jobs/j_00000009", "it starts once the card is given back", done).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_old_way_goes_on_with_the_cost_that_was_measured_here() {
    let mut m = room(json!({})).await;
    assert_eq!(m.get("/api/v1/connections").await.1["connections"], json!([]));
    m.door.kill().unwrap();
    m.door.wait().unwrap();
    let day = |wh: &str| format!("INSERT INTO power(owner, day, kind, item, sub, wh, ms, first, last) VALUES(1, '2026-12-05', 'image', 'job:j_{wh}', '', {wh}, 1, 1, 1)");
    open::open(&m.to).execute_batch(&day("2.5")).unwrap();
    (m.door, m.port) = start_with(&m.r, &m.to, m.old_port, "old");
    let l: Value = serde_json::from_str(&std::fs::read_to_string(m.to.join("ledger.json")).unwrap()).unwrap();
    assert_eq!(l["days"]["2026-12-05"]["image"].as_f64(), Some(2.5));
    assert_eq!(m.get("/gw/energy").await.1["old"], "/gw/energy", "the old gateway answers");
    assert!(!m.r.0.join("energy/ledger.json").exists(), "a test copy leaves the real one alone");
}
#[tokio::test(flavor = "multi_thread")]
async fn the_door_for_programs() {
    let mut m = room(json!({ "words": 60, "word_ms": 50 })).await;
    let (port, key, _) = m.inside();
    // Any other address of this computer: Linux gives all of 127.x.x.x to it.
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() && std::net::TcpStream::connect(("127.0.0.2", port)).is_err(), "only on 127.0.0.1");
    m.gateway("POST", "/use", json!({ "engine": "code" })).await;
    for _ in 0..200 { if m.gateway("GET", "/state", Value::Null).await.1["stage"] == "ready" { break; } tokio::time::sleep(Duration::from_millis(50)).await; }
    let _r = m.to(port, "POST", "/v1/chat/completions", &[("authorization", &format!("Bearer {key}")), ("content-type", "application/json")], "{\"stream\":true}").await;
    assert_eq!(m.gateway("GET", "/state", Value::Null).await.1["answering"], 1, "Code's question counts as use");
    assert_eq!(m.post("/gw/unload", json!({})).await.0, 409);
    drop(_r);
    assert_eq!(m.post("/llm/v1/chat/completions", json!({ "stream": false })).await.1["choices"][0]["message"]["content"], "a title");
    m.crash_and_start();
    assert_eq!(m.inside().1, key, "the key that OpenCode's settings hold stays right");
}
/// The engines can't be run from here at this start: the old gateway does it, says so, and nobody has to switch back.
#[tokio::test(flavor = "multi_thread")]
async fn when_the_engines_cant_start_the_old_way_goes_on() {
    let mut m = room(json!({})).await;
    m.door.kill().unwrap();
    m.door.wait().unwrap();
    let key = m.r.0.join("secrets/model-key.txt");
    std::fs::remove_file(&key).unwrap();
    std::fs::create_dir(&key).unwrap();
    (m.door, m.port) = start(&m.r, &m.to, m.old_port);
    assert_eq!(m.get("/gw/energy").await.1["old"], "/gw/energy", "the old gateway answers");
    assert_eq!(m.get("/api/v1/engines").await.0, 404, "how mode.ps1 knows that the engines are its own");
    let d = m.get("/api/v1/data").await.1;
    assert!(d["notices"][0].as_str().is_some_and(|t| t.contains("the old way for now")), "{d}");
}
/// A page and a program of the old gateway can take back what they wait for. The same job asked for twice is one.
#[tokio::test(flavor = "multi_thread")]
async fn who_waits_can_take_it_back() {
    let m = room(json!({ "job_ms": 60_000 })).await;
    m.ask("POST", "/sdcpp/v1/img_gen", &[("x-northstar-ask", "j_00000001"), ("x-northstar-meta", r#"{"profile":"fast"}"#)], picture("long")).await;
    m.until("/sdcpp/v1/jobs/j_00000001", "it runs", |v| v["status"] == "generating").await;
    let wish = async || { tokio::time::sleep(Duration::from_millis(200)).await; m.get("/api/v1/engines").await.1["wish"].clone() };
    m.post("/gw/use", json!({ "engine": "voice", "page": "p1" })).await;
    assert_eq!(wish().await["engine"], "voice");
    m.post("/gw/use", json!({ "cancel": true, "page": "p2" })).await;
    assert_eq!(wish().await["engine"], "voice", "another page has no say in it");
    m.post("/gw/use", json!({ "cancel": true, "page": "p1" })).await;
    assert_eq!(wish().await, Value::Null);
    m.gateway("POST", "/use", json!({ "engine": "code", "holder": "agent" })).await;
    assert_eq!(wish().await["engine"], "code");
    m.gateway("POST", "/use", json!({ "cancel": true, "holder": "agent" })).await;
    assert_eq!(wish().await, Value::Null);
    let ask = json!({ "id": "j_agent0001", "kind": "image", "ask": picture("for the agent"), "meta": { "profile": "fast", "mode": "create" } });
    for _ in 0..2 { assert_eq!(m.gateway("POST", "/job", ask.clone()).await.1["id"], "j_agent0001"); }
    assert_eq!(m.get("/api/v1/jobs").await.1["jobs"].as_array().unwrap().len(), 2);
}
/// The card was freed, and pictures wait. What the old gateway asks for (Clip, Voice chat, Code's agent) is no press of a person: the line
/// stays stopped, whatever the ask says about itself. A press in the page starts it.
#[tokio::test(flavor = "multi_thread")]
async fn only_a_persons_press_starts_a_line_that_was_stopped() {
    let m = room(json!({ "job_ms": 60_000 })).await;
    m.ask("POST", "/sdcpp/v1/img_gen", &[("x-northstar-ask", "j_00000001"), ("x-northstar-meta", r#"{"profile":"fast"}"#)], picture("one")).await;
    m.until("/sdcpp/v1/jobs/j_00000001", "it runs", |v| v["status"] == "generating").await;
    m.post("/gw/unload", json!({ "force": true })).await;
    m.until("/api/v1/engines", "free", |v| v["stage"] == "off" && v["stopped"] == true).await;
    let starts = m.did("starts");
    for more in [json!({}), json!({ "holder": "clip" }), json!({ "force": true }), json!({ "holder": "agent", "again": true }), json!({ "page": "p1", "person": true })] {
        let mut ask = json!({ "engine": "code" });
        ask.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        assert_eq!(m.gateway("POST", "/use", ask.clone()).await.1["is"], "no", "{ask}");
    }
    m.gateway("POST", "/job", json!({ "id": "j_agent0001", "kind": "image", "ask": picture("for the agent"), "meta": { "profile": "fast", "mode": "create" } })).await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let now = m.get("/api/v1/engines").await.1;
    assert!(now["stopped"] == true && now["stage"] == "off" && m.did("starts") == starts, "{now}");
    m.post("/gw/use", json!({ "engine": "image", "profile": "fast", "page": "p1" })).await;
    m.until("/sdcpp/v1/jobs/j_00000001", "it goes on", |v| v["status"] == "generating").await;
}
/// A program (or a phone on a bad line) that sends half a question and stops: the model is not kept for it.
#[tokio::test(flavor = "multi_thread")]
async fn half_a_question_holds_nothing() {
    use std::io::Write;
    let m = room(json!({})).await;
    let (port, key, _) = m.inside();
    m.gateway("POST", "/use", json!({ "engine": "code" })).await;
    for _ in 0..200 { if m.gateway("GET", "/state", Value::Null).await.1["stage"] == "ready" { break; } tokio::time::sleep(Duration::from_millis(50)).await; }
    let half = |port: u16, path: &str, more: &str| { let mut c = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap(); write!(c, "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{more}Content-Type: application/json\r\nContent-Length: 900\r\n\r\n{{\"stream\":").unwrap(); c };
    let _open = (half(port, "/v1/chat/completions", &format!("Authorization: Bearer {key}\r\n")), half(m.port, "/llm/v1/chat/completions", &format!("Origin: http://127.0.0.1:{}\r\n", m.port)));
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert_eq!(m.gateway("GET", "/state", Value::Null).await.1["answering"], 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_engine_that_is_still_being_installed_is_waited_for() {
    let m = room(json!({ "job_ms": 100 })).await;
    let part = |k: &str, state: &str| m.r.write(&format!("install/{k}.json"), &json!({ "state": state, "error": "no room" }).to_string());
    assert_eq!(m.get("/gw/status").await.1["install"]["parts"][0]["done"], 5, "the page sees how far it is");
    for (engine, k) in [("llm", "llm"), ("code", "code"), ("code", "llm"), ("talk", "voice"), ("voice", "voice"), ("image", "image")] {
        for state in ["waiting", "running"] {
            part(k, state);
            assert_eq!(m.post("/gw/use", json!({ "engine": engine, "again": true })).await, (409, json!({ "error": "installing", "part": k })), "{engine} {k} {state}");
        }
        part(k, "failed");
        let (c, a) = m.post("/gw/use", json!({ "engine": engine })).await;
        assert!(c == 503 && a["error"].as_str().unwrap().ends_with("could not be installed: no room"), "{engine} {k}: {c} {a}");
        // Files of an older Northstar that nobody has asked for since count as not added: what they start may be blocked by Windows.
        part(k, "old");
        let (c, a) = m.post("/gw/use", json!({ "engine": engine })).await;
        assert!(c == 503 && a["error"].as_str().unwrap().ends_with("isn't added yet. Add it in Settings > Add or remove features."), "{engine} {k}: {c} {a}");
        part(k, "off");
    }
    assert_eq!((m.get("/gw/status").await.1["wish"].clone(), m.did("start")), (Value::Null, 0), "nothing was loaded and nothing is waited for here: the page asks again");
    // What the page asks to be made waits in the line. The Code agent waits for its answer, so it hears at once.
    part("voice", "running");
    let (c, a) = m.post("/gw/voice/tts", json!({ "text": "hello" })).await;
    assert_eq!(c, 202, "{a}");
    let (c, a) = m.gateway("POST", "/job", json!({ "kind": "voice", "ask": { "text": "hello" }, "meta": {} })).await;
    assert!((400..500).contains(&c) && a["error"].as_str().unwrap().starts_with("Voice is still being installed"), "{c} {a}");
    part("voice", "ok");
    // Chat was left out in setup.
    std::fs::remove_dir_all(m.r.0.join("llama.cpp")).unwrap();
    for engine in ["llm", "code", "talk"] { assert_eq!(m.post("/gw/use", json!({ "engine": engine })).await, (503, json!({ "error": "Chat isn't added yet. Add it in Settings > Add or remove features." })), "{engine}"); }
}
