//! Manage as the page meets it: the real program with the new Manage switched on, a made-up old gateway that a test can tell what to say,
//! a made-up internet. For every tests\manage*.rs:  #[path = "manage_room/mod.rs"] mod manage_room;
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing, dead_code)]
use axum::{Router, body::{Body, Bytes}, extract::{Request, State}, response::Response};
use http_body_util::BodyExt;
use hyper_util::{client::legacy::Client, rt::TokioExecutor};
use serde_json::{Value, json};
use std::{collections::HashMap, io::Read, path::PathBuf, process::{Child, Command, Stdio}, sync::{Arc, Mutex}, time::{Duration, Instant}};

#[path = "../../src/engines/made_up.rs"]
pub mod made_up;
#[path = "../../src/fetch/made_up.rs"]
pub mod internet;
use internet::Site;
use made_up::{Root, root};

/// The gateway of before. `says`: "GET /gw/setup" -> code and answer; anything else is {}. `heard`: what it was told, "POST /path {...}".
#[derive(Clone, Default)]
pub struct Old { pub says: Arc<Mutex<HashMap<String, (u16, Value)>>>, pub heard: Arc<Mutex<Vec<String>>> }
impl Old {
    pub fn say(&self, what: &str, code: u16, v: Value) { self.says.lock().unwrap().insert(what.into(), (code, v)); }
    pub fn told(&self, begins: &str) -> Vec<String> { self.heard.lock().unwrap().iter().filter(|h| h.starts_with(begins)).cloned().collect() }
}
async fn answer(State(o): State<Old>, r: Request) -> Response<Body> {
    let what = format!("{} {}", r.method(), r.uri().path());
    let b = r.into_body().collect().await.unwrap().to_bytes();
    if what.starts_with("POST") { o.heard.lock().unwrap().push(format!("{what} {}", String::from_utf8_lossy(&b))); }
    let (code, v) = o.says.lock().unwrap().get(&what).cloned().unwrap_or((200, json!({})));
    Response::builder().status(code).header("content-type", "application/json").body(Body::from(v.to_string())).unwrap()
}
pub struct Room { pub r: Root, pub to: PathBuf, pub door: Child, pub port: u16, pub old: Old, pub site: Site, old_port: u16, /// What the program is told when it starts again: kill(), set this, start().
    pub env: Vec<(&'static str, String)> }
impl Drop for Room { fn drop(&mut self) { self.kill(); } }
fn start(r: &Root, to: &std::path::Path, old: u16, site: &str, env: &[(&'static str, String)]) -> (Child, u16) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_northstar")).args(["serve", "--root"]).arg(&r.0).args(["--port", "0", "--beside", &old.to_string(), "--engines", "new", "--downloads", "new", "--data"]).arg(to).env("NORTHSTAR_TEST_SITE", site).envs(env.iter().map(|(k, v)| (k, v))).stdout(Stdio::piped()).spawn().unwrap();
    let (mut out, mut b) = (String::new(), [0u8; 1]);
    while !out.ends_with('\n') { if c.stdout.as_mut().unwrap().read(&mut b).unwrap() == 0 { break; } out.push(b[0] as char); }
    let port = out.trim().strip_prefix("listening on ").unwrap_or_else(|| panic!("{out}")).parse().unwrap();
    (c, port)
}
/// `manage`: what config\engine-room.json says about it ("new", or anything else for off). `before` puts things in place first.
pub async fn room_with(manage: &str, before: impl FnOnce(&Root)) -> Room {
    let r = root();
    r.do_this(&json!({}));
    r.write("web/index.html", "<html></html>");
    r.set("engine-room.json", &json!({ "frame": "new", "manage": manage }));
    let up = r.0.parent().unwrap().to_path_buf();
    let to = up.join("Copy");
    for d in ["Chats", "Studio"] { std::fs::create_dir_all(to.join(d)).unwrap(); }
    std::fs::create_dir_all(up.join("Studio/.trash")).unwrap();
    before(&r);
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (old, old_port) = (Old::default(), l.local_addr().unwrap().port());
    let app = Router::new().fallback(answer).with_state(old.clone());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap(); });
    let site = Site::new().await;
    let (door, port) = start(&r, &to, old_port, &site.at, &[]);
    Room { r, to, door, port, old, site, old_port, env: Vec::new() }
}
pub async fn room() -> Room { room_with("new", |_| {}).await }
impl Room {
    pub fn kill(&mut self) { let _ = self.door.kill(); let _ = self.door.wait(); }
    pub fn start(&mut self) { (self.door, self.port) = start(&self.r, &self.to, self.old_port, &self.site.at, &self.env); }
    /// `more`: headers, to play another caller.
    pub async fn ask_as(&self, more: &[(&str, &str)], method: &str, path: &str, v: Value) -> (u16, Value) {
        let own = format!("http://127.0.0.1:{}", self.port);
        let c: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
        let mut q = Request::builder().method(method).uri(format!("{own}{path}")).header("origin", &own).header("content-type", "application/json");
        for (k, v) in more { q = q.header(*k, *v); }
        let r = c.request(q.body(Body::from(Bytes::from(if v.is_null() { String::new() } else { v.to_string() }))).unwrap()).await.unwrap();
        let code = r.status().as_u16();
        let b = r.into_body().collect().await.unwrap().to_bytes();
        (code, serde_json::from_slice(&b).unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&b).into_owned())))
    }
    /// A section of Manage: get("storage"), post("storage", {...}).
    pub async fn get(&self, section: &str) -> (u16, Value) { self.ask_as(&[], "GET", &format!("/api/v1/manage{}{section}", if section.is_empty() { "" } else { "/" }), Value::Null).await }
    pub async fn post(&self, section: &str, v: Value) -> (u16, Value) { self.ask_as(&[], "POST", &format!("/api/v1/manage/{section}"), v).await }
    /// Asks again until it is as it should be.
    pub async fn until(&self, section: &str, is: impl Fn(&Value) -> bool) -> Value {
        let end = Instant::now() + Duration::from_secs(20);
        loop { let v = self.get(section).await.1; if is(&v) { return v; } assert!(Instant::now() < end, "never: {v}"); tokio::time::sleep(Duration::from_millis(50)).await; }
    }
    /// What the open pages hear, for as long as `f` runs: every state of "manage".
    pub async fn hear<T>(&self, f: impl Future<Output = T>) -> (T, Vec<Value>) { self.hear_as(&[], f).await }
    pub async fn hear_as<T>(&self, more: &[(&str, &str)], f: impl Future<Output = T>) -> (T, Vec<Value>) {
        let c: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
        let mut q = Request::builder().uri(format!("http://127.0.0.1:{}/api/v1/live", self.port));
        for (k, v) in more { q = q.header(*k, *v); }
        let mut b = c.request(q.body(Body::empty()).unwrap()).await.unwrap().into_body();
        let text = Arc::new(Mutex::new(String::new()));
        let t = text.clone();
        let reads = tokio::spawn(async move { while let Some(Ok(f)) = b.frame().await { if let Some(d) = f.data_ref() { t.lock().unwrap().push_str(&String::from_utf8_lossy(d)); } } });
        let r = f.await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        reads.abort();
        let l = text.lock().unwrap().split("\n\n").filter(|m| m.contains("event: manage\n")).filter_map(|m| serde_json::from_str(m.lines().find_map(|l| l.strip_prefix("data: "))?).ok()).collect();
        (r, l)
    }
}
