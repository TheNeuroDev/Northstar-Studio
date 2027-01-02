//! Downloads as the page and a power cut meet them: the real program, a made-up internet, a small gateway made here. What a site can do
//! wrong is in src\fetch\tests.rs.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
use axum::{Router, body::{Body, Bytes}, extract::{Request, State}, response::Response};
use http_body_util::BodyExt;
use hyper_util::{client::legacy::Client, rt::TokioExecutor};
use serde_json::{Value, json};
use std::{io::Read, path::PathBuf, process::{Child, Command, Stdio}, sync::{Arc, Mutex}, time::{Duration, Instant}};

#[path = "../src/engines/made_up.rs"]
mod made_up;
#[path = "../src/fetch/made_up.rs"]
mod internet;
use internet::{Made, Site, model};
use made_up::{Root, root};

type Heard = Arc<Mutex<Vec<String>>>;
async fn old(State(h): State<Heard>, r: Request) -> Response<Body> {
    let path = r.uri().path().to_string();
    let b = r.into_body().collect().await.unwrap().to_bytes();
    if path != "/gw/status" { h.lock().unwrap().push(format!("{path} {}", String::from_utf8_lossy(&b))); }
    Response::builder().header("content-type", "application/json").body(Body::from(json!({ "old": path }).to_string())).unwrap()
}
struct Room { r: Root, to: PathBuf, door: Child, port: u16, heard: Heard, old: u16, site: Site }
impl Drop for Room { fn drop(&mut self) { let _ = self.door.kill(); let _ = self.door.wait(); } }
fn start(r: &Root, to: &std::path::Path, old: u16, site: &str) -> (Child, u16) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_northstar")).args(["serve", "--root"]).arg(&r.0).args(["--port", "0", "--beside", &old.to_string(), "--engines", "new", "--downloads", "new", "--data"]).arg(to).env("NORTHSTAR_TEST_SITE", site).stdout(Stdio::piped()).spawn().unwrap();
    let (mut out, mut b) = (String::new(), [0u8; 1]);
    while !out.ends_with('\n') { if c.stdout.as_mut().unwrap().read(&mut b).unwrap() == 0 { break; } out.push(b[0] as char); }
    let port = out.trim().strip_prefix("listening on ").unwrap_or_else(|| panic!("{out}")).parse().unwrap();
    (c, port)
}
async fn room() -> Room {
    let r = root();
    r.do_this(&json!({}));
    r.write("web/index.html", "<html></html>");
    let to = r.0.parent().unwrap().join("Copy");
    for d in ["Chats", "Studio"] { std::fs::create_dir_all(to.join(d)).unwrap(); }
    std::fs::create_dir_all(r.0.parent().unwrap().join("Studio/.trash")).unwrap();
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (heard, old_port) = (Heard::default(), l.local_addr().unwrap().port());
    let app = Router::new().fallback(old).with_state(heard.clone());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap(); });
    let site = Site::new().await;
    let (door, port) = start(&r, &to, old_port, &site.at);
    Room { r, to, door, port, heard, old: old_port, site }
}
impl Room {
    fn kill(&mut self) { self.door.kill().unwrap(); self.door.wait().unwrap(); }
    fn start(&mut self) { (self.door, self.port) = start(&self.r, &self.to, self.old, &self.site.at); }
    async fn ask(&self, method: &str, path: &str, v: Value) -> (u16, Value) {
        let own = format!("http://127.0.0.1:{}", self.port);
        let c: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
        let r = c.request(Request::builder().method(method).uri(format!("{own}{path}")).header("origin", &own).header("content-type", "application/json").body(Body::from(Bytes::from(if v.is_null() { String::new() } else { v.to_string() }))).unwrap()).await.unwrap();
        let code = r.status().as_u16();
        let b = r.into_body().collect().await.unwrap().to_bytes();
        (code, serde_json::from_slice(&b).unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&b).into_owned())))
    }
    async fn get(&self, path: &str) -> Value { self.ask("GET", path, Value::Null).await.1 }
    async fn post(&self, path: &str, v: Value) -> (u16, Value) { self.ask("POST", path, v).await }
    async fn see(&self, id: &str) -> Value { self.get("/api/v1/downloads").await["list"].as_array().unwrap().iter().find(|d| d["id"] == *id).cloned().unwrap_or_default() }
    async fn state(&self, id: &str, s: &str) -> Value {
        let end = Instant::now() + Duration::from_secs(20);
        loop { let d = self.see(id).await; if d["state"] == *s { return d; } assert!(Instant::now() < end, "never {s}: {d}"); tokio::time::sleep(Duration::from_millis(20)).await; }
    }
    fn file(&self, rel: &str) -> Option<Vec<u8>> { std::fs::read(self.r.0.join(rel)).ok() }
}
const URL: &str = "https://models.example/files/Some%20model.gguf?download=true";
const AT: &str = "/models.example/files/Some%20model.gguf?download=true";

#[tokio::test(flavor = "multi_thread")]
async fn the_page_of_before_and_the_new_one() {
    let m = room().await;
    let body = model(400_000, 1);
    m.site.put(AT, Made::of(&body));
    let (c, a) = m.post("/gw/models/download", json!({ "kind": "llm", "url": URL })).await;
    assert_eq!((c, &a["path"], &a["task"]), (202, &json!("Some model.gguf"), &a["id"]), "{a}");
    let id = a["id"].as_str().unwrap();
    let d = m.state(id, "done").await;
    assert_eq!((&d["name"], &d["feature"], &d["file"], &d["files"]), (&json!("Some model"), &json!("chat"), &json!(1), &json!(1)));
    assert!(m.file("models/Some model.gguf").unwrap() == body && m.file("models/Some model.gguf.done").is_some());
    // The old gateway hears of it, once: it tells the phone.
    for _ in 0..50 { if m.heard.lock().unwrap().iter().any(|h| h.starts_with("/gw/inside/models")) { break; } tokio::time::sleep(Duration::from_millis(20)).await; }
    assert_eq!(m.heard.lock().unwrap().iter().filter(|h| h.starts_with("/gw/inside/models") && h.contains("Some model")).count(), 1);
    let net = m.get("/api/v1/connections").await.to_string();
    assert!(net.contains("models.example") && !net.contains("Some"), "where it went, not what for: {net}");
    // An image file goes into its folder; what can't be right is refused with a sentence.
    m.site.put("/models.example/x.safetensors", Made { slow: Duration::from_millis(40), ..Made::of(&[9u64.to_le_bytes().as_slice(), b"{\"a\":\"b\"}", &[0; 300_000]].concat()) });
    let (c, a) = m.post("/api/v1/downloads", json!({ "kind": "image", "folder": "vae", "url": "https://models.example/x.safetensors" })).await;
    assert_eq!((c, &a["path"]), (202, &json!("vae/x.safetensors")));
    let id = a["id"].as_str().unwrap().to_string();
    m.state(&id, "getting").await;
    assert_eq!((m.post(&format!("/api/v1/downloads/{id}/pause"), Value::Null).await.0, &m.see(&id).await["state"]), (200, &json!("paused")));
    assert_eq!((m.post(&format!("/api/v1/downloads/{id}/go-on"), Value::Null).await.0, m.state(&id, "getting").await["can"].clone()), (200, json!(["pause", "stop"])));
    assert_eq!((m.post("/gw/models/cancel", json!({ "task": id })).await.0, &m.see(&id).await["state"], m.file("image-models/vae/x.safetensors.part")), (200, &json!("stopped"), None));
    assert_eq!((m.post("/api/v1/downloads/clear", Value::Null).await.0, m.get("/api/v1/downloads").await["list"].clone()), (200, json!([])));
    for v in [json!({}), json!([]), json!({ "kind": "llm" }), json!({ "kind": "other", "url": URL }), json!({ "kind": "llm", "url": "http://models.example/a.gguf" }), json!({ "kind": "llm", "url": "file:///c:/a.gguf" }), json!({ "kind": "llm", "url": "https://models.example/a.exe" }), json!({ "kind": "llm", "url": "https://models.example/" }), json!({ "kind": "llm", "url": 7 }), json!({ "kind": "image", "url": URL, "use": ["chat"] }), json!({ "kind": "llm", "url": URL, "name": "..gguf" }), json!({ "kind": "llm", "url": URL, "group": "../x", "count": 2 })] {
        let (c, a) = m.post("/gw/models/download", v.clone()).await;
        assert!(c == 400 && a["error"].is_string(), "{v}: {c} {a}");
    }
    for p in ["/api/v1/downloads/d_nothing00/stop", "/api/v1/downloads/../x/stop", "/api/v1/downloads/d_nothing00/explode"] { assert_eq!(m.post(p, Value::Null).await.0, 404, "{p}"); }
    // A name that leads out of the folder is only its last part.
    let (c, a) = m.post("/gw/models/download", json!({ "kind": "llm", "url": URL, "name": "..\\..\\config\\evil.gguf" })).await;
    assert_eq!((c, &a["path"]), (202, &json!("evil.gguf")));
}
#[tokio::test(flavor = "multi_thread")]
async fn killed_at_any_moment_the_file_is_right_in_the_end() {
    let mut m = room().await;
    let (a, b) = (model(12_000_000, 2), model(5_000_000, 3));
    m.site.put("/models.example/a.gguf", Made { slow: Duration::from_micros(150), ..Made::of(&a) });
    m.site.put("/models.example/b.gguf", Made { slow: Duration::from_micros(150), cut: Some(2_000_000), ..Made::of(&b) });
    let mut ids = Vec::new();
    for n in ["a", "b"] { ids.push(m.post("/gw/models/download", json!({ "kind": "llm", "url": format!("https://models.example/{n}.gguf") })).await.1["id"].as_str().unwrap().to_string()); }
    let mut kills = 0;
    for i in 0..25u64 {
        tokio::time::sleep(Duration::from_millis(20 + (i * 97) % 500)).await;
        let over = m.see(&ids[0]).await["state"] == "done" && m.see(&ids[1]).await["state"] == "done";
        m.kill();
        kills += 1;
        // Nothing that has its name may be anything but whole, at any moment.
        for (n, body) in [("a", &a), ("b", &b)] { if let Some(f) = m.file(&format!("models/{n}.gguf")) { assert!(f == *body, "{n} after {kills}"); } }
        m.start();
        if over { break; }
        if i == 12 { for n in ["a", "b"] { m.site.change(&format!("/models.example/{n}.gguf"), |m| m.slow = Duration::ZERO); } }
    }
    for id in &ids { m.state(id, "done").await; }
    assert!(kills > 3 && m.file("models/a.gguf").unwrap() == a && m.file("models/b.gguf").unwrap() == b, "{kills}");
    assert!(m.file("models/a.gguf.part").is_none() && m.file("models/b.gguf.done").is_some());
}
