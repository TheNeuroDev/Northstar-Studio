//! Uninstall Northstar as the page meets it: the real program, with a made-up uninstaller (a real one is tests\manage_uninstall_test.ps1).
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
use axum::{Router, body::Body, extract::Request, response::Response};
use http_body_util::BodyExt;
use hyper_util::{client::legacy::Client, rt::TokioExecutor};
use serde_json::{Value, json};
use std::{io::Read, os::unix::fs::PermissionsExt, path::PathBuf, process::{Child, Command, Stdio}, time::{Duration, Instant}};

#[path = "../src/engines/made_up.rs"]
mod made_up;
use made_up::{Root, root};

struct Room { r: Root, door: Child, port: u16 }
impl Drop for Room { fn drop(&mut self) { let _ = self.door.kill(); let _ = self.door.wait(); } }
/// `does`: what the made-up uninstaller does, as a shell script. Its place is <Engine>/fake.sh.
async fn room(does: &str) -> Room {
    let r = root();
    r.do_this(&json!({}));
    r.write("web/index.html", "<html></html>");
    r.set("engine-room.json", &json!({ "frame": "new", "manage": "new" }));
    r.write("audio/voices/mine.wav", "me");
    let home = r.0.parent().unwrap().to_path_buf();
    for d in ["Copy/Chats", "Copy/Studio", "Studio/.trash", "Chats"] { std::fs::create_dir_all(home.join(d)).unwrap(); }
    let fake = r.0.join("fake.sh");
    std::fs::write(&fake, format!("#!/bin/sh\necho \"$@\" >> '{}/asked.txt'\n{does}\n", home.display())).unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let old = l.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(l, Router::new().fallback(|_: Request| async { Response::builder().header("content-type", "application/json").body(Body::from("{}")).unwrap() })).await.unwrap(); });
    let mut door = Command::new(env!("CARGO_BIN_EXE_northstar")).args(["serve", "--root"]).arg(&r.0).args(["--port", "0", "--beside", &old.to_string(), "--engines", "new", "--downloads", "new", "--data"]).arg(home.join("Copy")).env("NORTHSTAR_TEST_SITE", "http://127.0.0.1:9").env("NORTHSTAR_TEST_UNINSTALL", &fake).stdout(Stdio::piped()).spawn().unwrap();
    let (mut out, mut b) = (String::new(), [0u8; 1]);
    while !out.ends_with('\n') { if door.stdout.as_mut().unwrap().read(&mut b).unwrap() == 0 { break; } out.push(b[0] as char); }
    let port = out.trim().strip_prefix("listening on ").unwrap_or_else(|| panic!("{out}")).parse().unwrap();
    Room { r, door, port }
}
impl Room {
    async fn ask(&self, method: &str, path: &str, v: Value) -> (u16, Value) {
        let own = format!("http://127.0.0.1:{}", self.port);
        let c: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
        let r = c.request(Request::builder().method(method).uri(format!("{own}/api/v1/manage/{path}")).header("origin", &own).header("content-type", "application/json").body(Body::from(if v.is_null() { String::new() } else { v.to_string() })).unwrap()).await.unwrap();
        let code = r.status().as_u16();
        (code, serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap_or_default())
    }
    async fn get(&self) -> Value { self.ask("GET", "uninstall", Value::Null).await.1 }
    /// As the page does it: with the word that a question just before gave out.
    async fn post(&self, mut v: Value) -> (u16, Value) { v["word"] = self.get().await["word"].clone(); self.ask("POST", "uninstall", v).await }
    async fn until(&self, what: &str, ok: impl Fn(&Value) -> bool) -> Value { let end = Instant::now() + Duration::from_secs(20); loop { let v = self.get().await; if ok(&v) { return v; } assert!(Instant::now() < end, "never {what}: {v}"); tokio::time::sleep(Duration::from_millis(50)).await; } }
    fn asked(&self) -> Vec<String> { std::fs::read_to_string(self.r.0.parent().unwrap().join("asked.txt")).unwrap_or_default().lines().map(str::to_string).collect() }
    /// The folder the last window was given.
    fn dir(&self) -> PathBuf { self.asked().last().unwrap().split(' ').skip_while(|w| *w != "-Dir").nth(1).map(PathBuf::from).unwrap() }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_page_follows_the_window() {
    let m = room("mkdir -p \"$3\"; echo open > \"$3/window.txt\"; echo '{\"ok\":true,\"why\":\"\"}'").await;
    let v = m.until("counted", |v| v["removed"][0]["bytes"].is_u64()).await;
    assert!(v["can"] == true && v["needs_admin"] == true && v["now"].is_null() && v["models"]["bytes"].as_u64().unwrap() > 0, "{v}");
    assert!(v["stays"].to_string().contains("1 voice you cloned") && !v.to_string().contains("plan only"), "{v}");
    assert_eq!(m.post(json!({ "models": "yes" })).await.0, 400);
    assert!(m.asked().is_empty(), "nothing is started by a question that makes no sense");
    assert_eq!(m.post(json!({ "models": true })).await, (200, json!({ "started": true })));
    let a = m.asked();
    assert!(a.len() == 1 && a[0].starts_with("-Start -Dir ") && a[0].contains("northstar-uninstall-run-") && a[0].ends_with(&format!("-Engine {} -Models", m.r.0.display())), "{a:?}");
    let d = m.dir();
    let (c, v) = m.post(json!({})).await;
    assert!(c == 409 && v["error"].as_str().unwrap().contains("already open on this PC"), "{v}");
    assert_eq!(m.get().await["now"]["state"], "waiting", "it counts down first");
    std::fs::write(d.join("window.txt"), "open\nwaiting\nasking\n").unwrap();
    m.until("asking", |v| v["now"]["state"] == "asking").await;
    std::fs::write(d.join("window.txt"), "open\nasking\nrunning\n").unwrap();
    std::fs::write(d.join("state.jsonl"), "{\"plan\":[{\"key\":\"stop\",\"text\":\"It stops\"}]}\n{\"step\":\"stop\",\"is\":\"done\"}\n").unwrap();
    let v = m.until("running", |v| v["now"]["state"] == "running").await;
    assert_eq!(v["now"]["parts"], json!([{ "key": "stop", "text": "It stops", "is": "done" }]));
    std::fs::remove_dir_all(&d).unwrap();
    m.until("over", |v| v["now"].is_null()).await;
}
#[tokio::test(flavor = "multi_thread")]
async fn one_request_alone_starts_nothing() {
    let m = room("mkdir -p \"$3\"; echo open > \"$3/window.txt\"; echo '{\"ok\":true}'").await;
    for v in [json!({ "models": true }), json!({ "word": "" }), json!({ "word": null }), json!({ "word": ["x"] }), json!({ "word": "0123456789abcdef0123456789abcdef" })] {
        let (c, a) = m.ask("POST", "uninstall", v.clone()).await;
        assert!(c == 409 && a["error"].as_str().unwrap().contains("expired"), "{v}: {c} {a}");
    }
    let w = m.get().await["word"].clone();
    assert!(w.as_str().unwrap().len() == 32 && m.asked().is_empty());
    assert_eq!(m.ask("POST", "uninstall", json!({ "word": w })).await.1["started"], true);
    std::fs::remove_dir_all(m.dir()).unwrap();
    m.until("over", |v| v["now"].is_null()).await;
    assert_eq!(m.ask("POST", "uninstall", json!({ "word": w })).await.0, 409, "the same word a second time");
    assert_eq!(m.asked().len(), 1);
    // Another device reads the lists, and gets no word.
    let own = format!("http://127.0.0.1:{}", m.port);
    let c: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
    let r = c.request(Request::builder().uri(format!("{own}/api/v1/manage/uninstall")).header("origin", &own).header("tailscale-user-login", "me@example.test").header("x-forwarded-for", "203.0.113.9").body(Body::empty()).unwrap()).await.unwrap();
    assert!(!String::from_utf8_lossy(&r.into_body().collect().await.unwrap().to_bytes()).contains("\"word\""));
}
#[tokio::test(flavor = "multi_thread")]
async fn a_no_leaves_everything_and_it_can_be_asked_again() {
    let m = room("mkdir -p \"$3\"; printf 'open\\nasking\\nno\\n' > \"$3/window.txt\"; echo '{\"ok\":true}'").await;
    assert_eq!(m.post(json!({})).await.1["started"], true);
    assert!(!m.asked()[0].contains("-Models"), "the models only when they are ticked");
    m.until("no", |v| v["now"]["state"] == "no").await;
    let d = m.dir();
    std::fs::write(d.join("window.txt"), "open\nasking\nno\nclosed\n").unwrap();
    m.until("over", |v| v["now"].is_null()).await;
    std::fs::remove_dir_all(&d).unwrap();
    assert_eq!(m.post(json!({})).await.1["started"], true);
    std::fs::remove_dir_all(m.dir()).unwrap();
}
#[tokio::test(flavor = "multi_thread")]
async fn without_a_window_the_page_gets_the_way_by_hand() {
    let m = room("echo '{\"ok\":false,\"why\":\"Windows did not start it (code 5).\"}'").await;
    let (c, v) = m.post(json!({})).await;
    assert!(c == 200 && v["started"] == false && v["why"].as_str().unwrap().contains("code 5") && v["command"].as_str().unwrap().ends_with("uninstall.ps1\" -Yes"), "{v}");
    assert!(m.get().await["now"].is_null());
    assert_eq!(m.ask("POST", "uninstall/open", json!({})).await.0, 409);
    assert!(m.asked().last().unwrap().starts_with("-Open "), "{:?}", m.asked());
    assert_eq!(m.ask("GET", "uninstall/open", Value::Null).await.0, 404);
    // Another device: Tailscale hands its owner's name along. It never starts anything.
    let n = m.asked().len();
    for path in ["uninstall", "uninstall/open"] {
        let own = format!("http://127.0.0.1:{}", m.port);
        let c: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
        let r = c.request(Request::builder().method("POST").uri(format!("{own}/api/v1/manage/{path}")).header("origin", &own).header("tailscale-user-login", "me@example.test").header("x-forwarded-for", "203.0.113.9").body(Body::from("{}")).unwrap()).await.unwrap();
        assert_eq!(r.status().as_u16(), 403, "{path}");
    }
    assert_eq!(m.asked().len(), n);
}
