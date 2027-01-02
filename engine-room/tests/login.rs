//! The sign-in as browsers meet it: the real program with a made-up gateway behind it, a made-up tailscale that says whose computer this is,
//! and a pretend device with passkeys (open/passkey.rs). What a time does is in src/login/tests.rs. Every name in here is made up.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
use axum::{Router, body::{Body, Bytes}, extract::{Request, State}, http::HeaderMap, response::Response};
use http_body_util::BodyExt;
use hyper_util::{client::legacy::Client, rt::TokioExecutor};
use serde_json::{Value, json};
use std::{collections::BTreeSet, io::{BufRead, Read, Write}, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{Arc, Mutex}, time::{Duration, Instant}};
#[path = "../src/engines/made_up.rs"]
mod made_up;
#[path = "open/passkey.rs"]
mod passkey;
use made_up::{Root, root};

const WORD: &str = "seven blue herons";
const HOST: &str = "test-pc.example.ts.net";
/// Windows says which program asks, and this test runs as the owner. So a device from afar can only be played elsewhere.
const AFAR: bool = !cfg!(windows);
const BIG: usize = 40 << 20;
type Heard = Arc<Mutex<Vec<String>>>;
async fn old(State(h): State<Heard>, r: Request) -> Response<Body> {
    let cookie = r.headers().get("cookie").map(|c| c.to_str().unwrap().to_string()).unwrap_or_default();
    h.lock().unwrap().push(format!("{} {} [{cookie}]", r.method(), r.uri().path()));
    if r.uri().path() == "/gw/film" { return Response::builder().header("content-type", "video/mp4").body(Body::from(vec![7; BIG])).unwrap(); }
    Response::builder().header("content-type", if r.uri().path().ends_with("ui.js") { "text/javascript" } else { "application/json" }).body(Body::from(if r.uri().path().ends_with("ui.js") { "window.NORTHSTAR_UI = {\"brand\":{}};" } else { "{}" })).unwrap()
}
struct Room { r: Root, door: Child, port: u16, old: u16, heard: Heard, beside: bool }
impl Drop for Room { fn drop(&mut self) { self.kill(); } }
fn begin(r: &Root, old: u16, port: u16, beside: bool) -> Child {
    let up = r.0.parent().unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_northstar"));
    c.args(["serve", "--root"]).arg(&r.0).args(["--port", &port.to_string(), "--beside", &old.to_string(), "--data"]).arg(up.join("Copy")).env("NORTHSTAR_TEST_TAILSCALE", up.join("ts").join(format!("tailscale{}", std::env::consts::EXE_SUFFIX))).env("NORTHSTAR_TEST_FILES", "1").stdout(Stdio::piped());
    if beside { c.env("NORTHSTAR_TEST_BESIDE", "1"); }
    if std::fs::read_to_string(r.0.join("config/engine-room.json")).is_ok_and(|t| t.contains("engines")) { c.args(["--engines", "new", "--downloads", "new"]); } // Settings needs both
    c.spawn().unwrap()
}
fn line(c: &mut Child) -> String { let (mut out, mut b) = (String::new(), [0u8; 1]); while !out.ends_with('\n') { if c.stdout.as_mut().unwrap().read(&mut b).unwrap() == 0 { break; } out.push(b[0] as char); } out.trim().to_string() }
async fn room() -> Room {
    let r = root();
    let up = r.0.parent().unwrap().to_path_buf();
    for f in ["index.html", "login.html", "login.css", "login.js", "look.css", "sign-in.js", "manifest.webmanifest", "icon.svg"] { std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("../desktop/web").join(f), r.0.join("web").join(f)).unwrap(); }
    for d in ["Copy/Chats", "Copy/Studio/2026-12", "Copy/Studio/.trash", "ts"] { std::fs::create_dir_all(up.join(d)).unwrap(); }
    std::fs::write(up.join("Copy/Studio/2026-12/a.png"), "a picture").unwrap();
    // The command line finds the same store as the copy that runs.
    r.set("paths.json", &json!({ "data": up.join("Copy"), "chats": up.join("Copy/Chats"), "studio": up.join("Copy/Studio") }));
    r.set("northstar.json", &json!({ "publicHost": HOST, "allowedTailnetUsers": ["friend@example.test"] }));
    r.set("engine-room.json", &json!({ "frame": "old", "manage": "new" }));
    let (ts, name) = (up.join("ts"), format!("made_up_tailscale{}", std::env::consts::EXE_SUFFIX));
    let from = std::env::current_exe().unwrap().ancestors().map(|d| d.join("examples").join(&name)).find(|p| p.is_file()).expect("cargo build --example made_up_tailscale");
    std::fs::copy(from, ts.join(format!("tailscale{}", std::env::consts::EXE_SUFFIX))).unwrap();
    std::fs::write(ts.join("tailscale.json"), json!({ "serve": {}, "status": { "BackendState": "Running", "Self": { "HostName": "TEST-PC", "DNSName": format!("{HOST}."), "UserID": 7 }, "User": { "7": { "LoginName": "you@example.test" } } } }).to_string()).unwrap();
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (heard, old_port) = (Heard::default(), l.local_addr().unwrap().port());
    let app = Router::new().fallback(old).with_state(heard.clone());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap(); });
    let mut m = Room { door: begin(&r, old_port, 0, true), r, port: 0, old: old_port, heard, beside: true };
    m.up();
    m
}
/// Who asks: at the computer under this name, or a device on the tailnet with this account and address.
#[derive(Clone, Copy, PartialEq)]
enum Who { Here(&'static str), Far(&'static str, &'static str) }
use Who::{Far, Here};
const DESK: Who = Here("localhost");
const PHONE: Who = Far("you@example.test", "198.51.100.7");
struct Said { code: u16, head: HeaderMap, text: String }
impl Said {
    fn v(&self) -> Value { serde_json::from_str(&self.text).unwrap_or_default() }
    fn of(&self, n: &str) -> String { self.head.get(n).map(|v| v.to_str().unwrap().to_string()).unwrap_or_default() }
    /// The cookie, as a browser sends it back.
    fn cookie(&self) -> String { self.of("set-cookie").split(';').next().unwrap().to_string() }
}
impl Room {
    fn kill(&mut self) { let _ = self.door.kill(); let _ = self.door.wait(); }
    fn up(&mut self) { let t = line(&mut self.door); self.port = t.strip_prefix("listening on ").unwrap_or_else(|| panic!("{t}")).parse().unwrap(); }
    fn again(&mut self) { self.kill(); self.door = begin(&self.r, self.old, self.port, self.beside); self.up(); }
    fn origin(&self, w: Who) -> String { match w { Here(n) => format!("http://{n}:{}", self.port), Far(..) => format!("https://{HOST}") } }
    fn file(&self, n: &str) -> PathBuf { self.r.0.join("secrets").join(n) }
    async fn raw(&self, w: Who, m: &str, path: &str, head: &[(&str, &str)], body: Value) -> Response<hyper::body::Incoming> {
        let mut q = axum::http::Request::builder().method(m).uri(format!("http://127.0.0.1:{}{path}", self.port));
        let origin = self.origin(w);
        q = q.header("host", origin.split_once("://").unwrap().1);
        if m != "GET" && !head.iter().any(|h| h.0 == "origin") { q = q.header("origin", &origin).header("content-type", "application/json"); }
        if let Far(who, at) = w { q = q.header("tailscale-user-login", who).header("x-forwarded-for", at).header("x-forwarded-proto", "https"); }
        for (k, v) in head.iter().filter(|h| !h.1.is_empty()) { q = q.header(*k, *v); }
        let c: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
        c.request(q.body(Body::from(Bytes::from(if body.is_null() { String::new() } else { body.to_string() }))).unwrap()).await.unwrap()
    }
    async fn ask(&self, w: Who, m: &str, path: &str, cookie: &str, body: Value) -> Said { self.with(w, m, path, &[("cookie", cookie)], body).await }
    async fn with(&self, w: Who, m: &str, path: &str, head: &[(&str, &str)], body: Value) -> Said {
        let (p, b) = self.raw(w, m, path, head, body).await.into_parts();
        Said { code: p.status.as_u16(), head: p.headers, text: String::from_utf8_lossy(&b.collect().await.unwrap().to_bytes()).into_owned() }
    }
    async fn get(&self, w: Who, path: &str, cookie: &str) -> Said { self.ask(w, "GET", path, cookie, Value::Null).await }
    async fn post(&self, w: Who, path: &str, cookie: &str, v: Value) -> Said { self.ask(w, "POST", path, cookie, v).await }
    /// Turns it on, or signs in when it is on. The cookie.
    async fn signed(&self, w: Who) -> String {
        let on = self.get(w, "/api/v1/login", "").await.v()["on"] == true;
        let a = if on { self.post(w, "/api/v1/login/in", "", json!({ "password": WORD })).await } else { self.post(w, "/api/v1/manage/login/password", "", json!({ "password": WORD })).await };
        assert_eq!(a.code, 200, "{}", a.text);
        a.cookie()
    }
    fn run(&self, args: &[&str]) -> (i32, String) { let o = Command::new(env!("CARGO_BIN_EXE_northstar")).args(args).arg("--root").arg(&self.r.0).output().unwrap(); (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).into_owned()) }
}
async fn soon(what: &str, mut is: impl AsyncFnMut() -> bool) { let end = Instant::now() + Duration::from_secs(20); while !is().await { assert!(Instant::now() < end, "never: {what}"); tokio::time::sleep(Duration::from_millis(50)).await; } }

/// Every address that stands anywhere in the program, the old gateway or the page. A new one is in here by itself.
fn addresses() -> BTreeSet<String> {
    let (top, mut all, mut todo) = (Path::new(env!("CARGO_MANIFEST_DIR")).join(".."), BTreeSet::new(), vec!["engine-room/src", "desktop/gw", "desktop/web", "desktop/gateway.ps1", "desktop/tools"].into_iter().map(PathBuf::from).collect::<Vec<_>>());
    let words = regex_lite::Regex::new(r#"["'`(| ](/(?:gw|api/v1|llm|sdcpp|sdapi|v1)(?:/[A-Za-z0-9._-]+)*/?)"#).unwrap();
    while let Some(p) = todo.pop() {
        let p = top.join(p);
        if p.is_dir() { todo.extend(std::fs::read_dir(&p).unwrap().map(|e| e.unwrap().path())); continue; }
        if !matches!(p.extension().and_then(|e| e.to_str()), Some("rs" | "ps1" | "js" | "html")) || p.to_string_lossy().contains("test") { continue; }
        all.extend(words.captures_iter(&String::from_utf8_lossy(&std::fs::read(&p).unwrap())).map(|c| c[1].to_string()).filter(|a| !a.ends_with('.') && !a.contains("..")));
    }
    all
}
const OPEN: [&str; 5] = ["/api/v1/health", "/api/v1/login", "/api/v1/login/", "/api/v1/login/state", "/login"];

#[tokio::test(flavor = "multi_thread")]
async fn off_it_changes_nothing() {
    let m = room().await;
    let s = m.get(DESK, "/api/v1/login", "").await.v();
    assert_eq!((&s["on"], &s["in"]), (&json!(false), &json!(false)));
    let p = m.get(DESK, "/", "").await;
    assert!(p.code == 200 && !p.text.contains("data-login") && p.of("cache-control") == "no-cache" && p.of("set-cookie").is_empty());
    assert_eq!(m.get(DESK, "/api/v1/health", "").await.v(), json!({ "ok": true, "locked": false }));
    assert_eq!(m.get(DESK, "/gw/status", "").await.code, 200);
    assert!(!m.file("login-in-use").exists() && !m.file("login.json").exists());
    for p in ["in", "ask", "recover"] { assert_eq!(m.post(DESK, &format!("/api/v1/login/{p}"), "", json!({})).await.code, 409, "{p}"); }
    for bad in [json!({}), json!({ "password": "short" }), json!({ "password": "x".repeat(1100) })] { assert_eq!(m.post(DESK, "/api/v1/manage/login/password", "", bad).await.code, 400); }
    assert_eq!(m.with(DESK, "POST", "/api/v1/manage/login/password", &[("origin", "http://localhost:3000")], json!({ "password": WORD })).await.code, 403, "only from Northstar's own page");
    for (w, o) in [(DESK, m.origin(DESK).replace("http:", "https:")), (PHONE, m.origin(PHONE).replace("https:", "http:"))] { if AFAR || w == DESK { assert_eq!(m.with(w, "POST", "/gw/anything", &[("origin", &o)], json!({})).await.code, 403, "{o} is another page"); assert_eq!(m.post(w, "/gw/anything", "", json!({})).await.code, 200); } }
    assert_eq!(m.post(DESK, "/api/v1/login/out", "", json!({})).await.code, 409, "no such address: manage/login/lock signs out");
    if AFAR { assert_eq!(m.post(Far("friend@example.test", "198.51.100.9"), "/api/v1/manage/login/password", "", json!({ "password": WORD })).await.code, 403, "only the owner"); }
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_sign_in_no_address_says_anything() {
    let m = room().await;
    let cookie = m.signed(DESK).await;
    m.heard.lock().unwrap().clear();
    let (all, mut tried) = (addresses(), 0);
    assert!(all.len() > 150 && ["/gw/whoami", "/api/v1/version", "/gw/ui.js", "/api/v1/live", "/gw/file/", "/gw/code/raw/", "/gw/chats", "/api/v1/manage/", "/llm/v1/chat/completions"].iter().all(|p| all.contains(*p)), "{all:?}");
    let more = ["/core.js", "/sign-in.js", "/index.htm", "/GW/status", "/gw/file/2026-12/a.png", "/gw/code/raw/demo/index.html", "/gw/chats/c_abc123", "/api/v1/login/settings", "/api/v1/manage/login", "/api/v1/manage/logs", "/api/v1/manage/logs/open", "/API/v1/health", "/api/v1/health/", "/login/", "/sw.js", "/nothing"];
    for p in all.iter().map(String::as_str).chain(more).filter(|p| !OPEN.contains(p)) {
        for (who, c) in [(DESK, ""), (DESK, "northstar-login=0000000000000000000000000000000000000000000000000000000000000000"), (Here("127.0.0.1"), ""), (PHONE, "")] {
            if matches!(who, Far(..)) && !AFAR { continue; }
            let a = m.get(who, p, c).await;
            if p.starts_with("/api/v1/login/") && !p.starts_with("/api/v1/login/settings") { assert_eq!((a.code, a.v()), (404, json!({ "error": "not found" })), "GET {p}"); continue; } // the sign-in's own, each with a test below
            assert_eq!((a.code, a.v()), (401, json!({ "error": "Sign in to Northstar first.", "login": true })), "GET {p}");
            assert!(a.of("x-northstar-login") == "1" && a.of("cache-control") == "no-store" && a.of("set-cookie").is_empty(), "GET {p}");
            for method in ["POST", "PUT", "DELETE"] { let a = m.ask(who, method, p, c, json!({})).await; assert!(a.code == 401 || (a.code == 405 && p.starts_with("/api/v1/manage/login")), "{method} {p}: {} {}", a.code, a.text); }
            tried += 1;
        }
    }
    assert!(tried > 400);
    // A page is the sign-in page instead, whole, and nothing in it is about you.
    for p in ["/", "/index.html", "/?inside=1", "/gw/file/2026-12/a.png", "/nothing"] {
        let a = m.with(DESK, "GET", p, &[("sec-fetch-mode", "navigate"), ("sec-fetch-dest", "document"), ("sec-fetch-site", "none")], Value::Null).await;
        assert!(a.code == 401 && a.text.contains("id=\"password\"") && !a.text.contains("NORTHSTAR_UI") && !a.text.contains("src=\"/") && a.of("cache-control") == "no-store" && a.of("content-security-policy").contains("script-src 'sha256-"), "{p}");
    }
    assert_eq!(m.get(DESK, "/api/v1/health", "").await.v(), json!({ "ok": true, "locked": true }));
    for p in ["/icon.svg", "/manifest.webmanifest", "/login"] { assert_eq!(m.get(DESK, p, "").await.code, 200, "{p}"); }
    assert!(m.heard.lock().unwrap().is_empty(), "the gateway heard nothing of it: {:?}", m.heard.lock().unwrap());
    // Signed in: as before, and the gateway doesn't see the cookie.
    for p in ["/gw/status", "/gw/anything", "/gw/file/2026-12/a.png", "/api/v1/version", "/api/v1/manage/login"] { assert_eq!(m.get(DESK, p, &format!("a=1; {cookie}; b=2")).await.code, 200, "{p}"); }
    assert!(m.heard.lock().unwrap().iter().all(|h| !h.contains("northstar-login")) && m.heard.lock().unwrap().iter().any(|h| h == "GET /gw/anything [a=1; b=2]"));
    let p = m.get(DESK, "/", &cookie).await;
    assert!(p.code == 200 && p.text.contains("<html lang=\"en\" data-login=\"") && p.of("cache-control") == "no-store" && p.of("etag").is_empty());
    assert_eq!(m.get(DESK, "/gw/anything", &cookie).await.of("cache-control"), "no-store", "what says nothing about it is kept nowhere");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cookie_counts_only_where_it_was_made() {
    let m = room().await;
    let a = m.post(DESK, "/api/v1/manage/login/password", "", json!({ "password": WORD })).await;
    let set = a.of("set-cookie");
    assert!(set.starts_with("northstar-login=") && ["; Path=/", "; HttpOnly", "; SameSite=Strict", "; Max-Age=2592000"].iter().all(|w| set.contains(w)) && !set.contains("Domain") && !set.contains("Secure"), "{set}");
    let here = a.cookie();
    let kept = std::fs::read_to_string(m.file("login-devices.json")).unwrap();
    assert!(!kept.contains(here.split_once('=').unwrap().1) && !std::fs::read_to_string(m.file("login.json")).unwrap().contains("heron"), "only what came of them is kept");
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; assert_eq!(std::fs::metadata(m.r.0.join("secrets")).unwrap().permissions().mode() & 0o777, 0o700, "nobody else of this computer reads them"); }
    #[cfg(windows)]
    { let o = Command::new("icacls").arg(m.r.0.join("secrets")).output().unwrap(); let t = String::from_utf8_lossy(&o.stdout).into_owned(); assert!(t.matches(":(").count() == 3 && !t.contains("Users:") && !t.contains("(I)"), "{t}"); }
    // What a browser brought along never becomes the sign-in.
    let b = m.post(DESK, "/api/v1/login/in", &here, json!({ "password": WORD })).await;
    assert!(b.cookie() != here && m.get(DESK, "/gw/status", &here).await.code == 401 && m.get(DESK, "/gw/status", &b.cookie()).await.code == 200);
    let here = b.cookie();
    if AFAR {
        let a = m.post(PHONE, "/api/v1/login/in", "", json!({ "password": WORD })).await;
        assert!(a.of("set-cookie").starts_with("__Host-northstar-login=") && a.of("set-cookie").contains("; Secure") && a.v()["offer"] == true, "{}", a.text);
        let far = a.cookie();
        assert_eq!(m.get(PHONE, "/gw/status", &far).await.code, 200);
        for (who, c) in [(DESK, far.replace("__Host-", "")), (DESK, far.clone()), (PHONE, here.clone()), (PHONE, format!("__Host-{here}")), (Far("friend@example.test", "198.51.100.7"), far.clone())] { assert_eq!(m.get(who, "/gw/status", &c).await.code, 401, "{c}"); }
        // Somebody else's account signs in too, and changes nothing about the sign-in.
        let friend = Far("friend@example.test", "198.51.100.9");
        let c = m.signed(friend).await;
        let v = m.get(friend, "/api/v1/manage/login", &c).await.v();
        assert!(v["own"] == false && v["devices"] == json!([]) && v["passkeys"] == json!([]), "{v}");
        for p in ["password", "off", "add", "remove", "files", "after", "device"] { assert_eq!(m.post(friend, &format!("/api/v1/manage/login/{p}"), &c, json!({ "password": "another sentence", "minutes": 5, "proof": { "password": WORD } })).await.code, 403, "{p}"); }
        assert_eq!(m.post(friend, "/api/v1/manage/login/lock", &c, json!({ "all": true })).await.code, 403);
        assert_eq!(m.get(DESK, "/api/v1/manage/login", &here).await.v()["devices"].as_array().unwrap().len(), 3);
    }
    // A new password signs all the others out, and this browser stays with a new cookie.
    let n = m.post(DESK, "/api/v1/manage/login/password", &here, json!({ "password": "another sentence" })).await;
    assert_eq!((n.code, n.v()["again"].clone()), (403, json!(true)), "an open page is no proof");
    let n = m.post(DESK, "/api/v1/manage/login/password", &here, json!({ "password": "another sentence", "proof": { "password": WORD } })).await;
    assert!(n.code == 200 && n.v()["devices"].as_array().unwrap().len() == 1 && m.get(DESK, "/gw/status", &here).await.code == 401 && m.get(DESK, "/gw/status", &n.cookie()).await.code == 200);
    let out = m.post(DESK, "/api/v1/manage/login/lock", &n.cookie(), json!({})).await;
    assert!(out.of("clear-site-data") == "\"cache\"" && out.of("set-cookie").contains("Max-Age=0") && m.get(DESK, "/gw/status", &n.cookie()).await.code == 401);
}

/// Turning it on is for the computer itself: whoever has your phone in hand could otherwise shut you out of your own computer.
#[tokio::test(flavor = "multi_thread")]
async fn only_the_computer_turns_it_on() {
    if !AFAR { return; }
    let mut m = room().await;
    m.kill();
    paper(&m);
    m.again();
    let (far, p) = (m.origin(PHONE), passkey::Device::new(true));
    let q = m.post(PHONE, "/api/v1/manage/login/ask", "", json!({ "for": "new" })).await.v();
    for a in [m.post(PHONE, "/api/v1/manage/login/password", "", json!({ "password": WORD })).await, m.post(PHONE, "/api/v1/manage/login/add", "", json!({ "passkey": p.create(&q, HOST, &far) })).await] { assert_eq!((a.code, a.v()["error"].as_str()), (403, Some("App lock can be turned on only on the PC that runs Northstar.")), "{}", a.text); }
    let v = m.get(PHONE, "/api/v1/manage/login", "").await.v();
    assert_eq!((&v["on"], &v["here"], m.get(DESK, "/gw/status", "").await.code), (&json!(false), &json!(false), 200));
    // From then on a phone that proves who it is may change everything, as before.
    m.signed(DESK).await;
    let c = m.signed(PHONE).await;
    let a = m.post(PHONE, "/api/v1/manage/login/password", &c, json!({ "password": "another sentence", "proof": { "password": WORD } })).await;
    assert_eq!(a.code, 200, "{}", a.text);
    assert_eq!(m.post(PHONE, "/api/v1/manage/login/off", &a.cookie(), json!({ "proof": { "password": "another sentence" } })).await.code, 200);
    assert_eq!(m.post(PHONE, "/api/v1/manage/login/password", "", json!({ "password": WORD })).await.code, 403, "off is off");
}

/// Of many first ones at the same moment one counts, and that one opens it afterwards.
#[tokio::test(flavor = "multi_thread")]
async fn many_first_passwords_at_once() {
    for with_keys in [false, true] {
        let mut m = room().await;
        m.kill();
        paper(&m);
        m.again();
        let (own, m) = (m.origin(DESK), Arc::new(m));
        let mut all = Vec::new();
        for i in 0..12 {
            let (path, body) = if with_keys && i % 2 == 0 {
                let q = m.post(DESK, "/api/v1/manage/login/ask", "", json!({ "for": "new" })).await.v();
                ("add", json!({ "passkey": passkey::Device::new(false).create(&q, "localhost", &own) }))
            } else { ("password", json!({ "password": format!("sentence number {i}") })) };
            all.push((i, path, body));
        }
        let all: Vec<_> = all.into_iter().map(|(i, path, body)| { let m = m.clone(); tokio::spawn(async move { (i, path, m.post(DESK, &format!("/api/v1/manage/login/{path}"), "", body).await) }) }).collect();
        let mut first = Vec::new();
        for a in all { let (i, path, a) = a.await.unwrap(); if a.code == 200 { first.push((i, path, a.cookie())); } else { assert!(a.code == 401 || (a.code == 403 && a.v()["again"] == true), "{}", a.text); } } // 401: it came after the first was done
        assert_eq!(first.len(), 1, "{first:?}");
        let (i, path, c) = &first[0];
        let v = m.get(DESK, "/api/v1/manage/login", c).await.v();
        assert_eq!((v["devices"].as_array().unwrap().len(), v["passkeys"].as_array().unwrap().len(), &v["password"]), (1, usize::from(*path == "add"), &json!(*path == "password")), "{v}");
        if *path == "password" { assert_eq!(m.post(DESK, "/api/v1/login/in", "", json!({ "password": format!("sentence number {i}") })).await.code, 200); }
    }
}

/// Whatever makes it weaker, or shuts somebody else out, asks once more who you are. What only concerns this browser, or locks sooner, doesn't.
#[tokio::test(flavor = "multi_thread")]
async fn an_open_page_is_no_proof() {
    let m = room().await;
    let (c, other) = (m.signed(DESK).await, m.signed(DESK).await);
    let send = async |path: &str, b: Value| m.post(DESK, &format!("/api/v1/manage/login/{path}"), &c, b).await;
    let proof = json!({ "password": WORD });
    for (n, code) in [(0, 200), (240, 200), (15, 200), (15, 200), (60, 403), (0, 403), (5, 200)] { let a = send("after", json!({ "minutes": n })).await; assert_eq!((a.code, a.v()["again"] == true), (code, code == 403), "{n}: {}", a.text); }
    assert_eq!(send("after", json!({ "minutes": 0, "proof": { "password": "wrong" } })).await.code, 403);
    assert_eq!(send("after", json!({ "minutes": 0 })).await.code, 403);
    assert_eq!(m.get(DESK, "/api/v1/manage/login", &c).await.v()["after"], 5, "nothing of it was done");
    assert_eq!(send("after", json!({ "minutes": 0, "proof": proof })).await.v()["after"], 0);
    let l = m.get(DESK, "/api/v1/manage/login", &c).await.v()["devices"].clone();
    let id = |this: bool| l.as_array().unwrap().iter().find(|d| (d["this"] == true) == this).unwrap()["id"].clone();
    for (path, b) in [("device", json!({ "id": id(false) })), ("device", json!({ "id": id(false), "proof": { "password": "wrong" } })), ("lock", json!({ "all": true }))] { assert_eq!(send(path, b.clone()).await.code, 403, "{path} {b}"); }
    assert_eq!(m.get(DESK, "/gw/status", &other).await.code, 200, "still signed in");
    assert_eq!(send("device", json!({ "id": id(false), "proof": proof })).await.v()["devices"].as_array().unwrap().len(), 1);
    assert_eq!((m.get(DESK, "/gw/status", &other).await.code, m.get(DESK, "/gw/status", &c).await.code), (401, 200));
    assert_eq!(send("device", json!({ "id": id(false), "proof": proof })).await.code, 404);
    assert_eq!((send("device", json!({ "id": id(true) })).await.code, m.get(DESK, "/gw/status", &c).await.code), (200, 401), "yourself: with nothing more");
    let c = m.signed(DESK).await;
    assert_eq!((m.post(DESK, "/api/v1/manage/login/lock", &c, json!({})).await.code, m.get(DESK, "/gw/status", &c).await.code), (200, 401));
    let (c, other) = (m.signed(DESK).await, m.signed(DESK).await);
    assert_eq!(m.post(DESK, "/api/v1/manage/login/lock", &c, json!({ "all": true, "proof": proof })).await.v()["out"], 2);
    assert_eq!(m.get(DESK, "/gw/status", &other).await.code, 401);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lock_ends_what_is_open() {
    let m = room().await;
    // A page that was open before it was turned on hears of it at once.
    let mut before = m.raw(DESK, "GET", "/api/v1/live", &[], Value::Null).await.into_body();
    let c = m.signed(DESK).await;
    let mut heard = String::new();
    while let Some(Ok(f)) = tokio::time::timeout(Duration::from_secs(10), before.frame()).await.unwrap() { heard += &String::from_utf8_lossy(f.data_ref().unwrap()); }
    assert!(heard.ends_with("event: locked\ndata: {}\n\n"), "{heard}");
    let mut live = m.raw(DESK, "GET", "/api/v1/live", &[("cookie", &c)], Value::Null).await.into_body();
    let mut film = m.raw(DESK, "GET", "/gw/film", &[("cookie", &c)], Value::Null).await;
    assert_eq!((film.status().as_u16(), film.headers()["content-length"].to_str().unwrap().parse::<usize>().unwrap()), (200, BIG));
    assert!(live.frame().await.unwrap().unwrap().data_ref().unwrap().starts_with(b"retry:"));
    let mut n = film.body_mut().frame().await.unwrap().unwrap().data_ref().unwrap().len();
    let a = m.post(DESK, "/api/v1/manage/login/lock", &c, json!({})).await;
    assert!(a.code == 200 && a.v()["out"] == 1 && a.of("clear-site-data") == "\"cache\"");
    let mut heard = String::new();
    while let Some(Ok(f)) = tokio::time::timeout(Duration::from_secs(5), live.frame()).await.unwrap() { heard += &String::from_utf8_lossy(f.data_ref().unwrap()); }
    assert!(heard.ends_with("event: locked\ndata: {}\n\n"), "{heard}");
    let end = loop { match tokio::time::timeout(Duration::from_secs(5), film.body_mut().frame()).await.unwrap() { Some(Ok(f)) => n += f.data_ref().map_or(0, Bytes::len), r => break r } };
    assert!(n < BIG && end.is_some_and(|e| e.is_err()), "a film that was being sent breaks off: {n}");
    assert_eq!((m.get(DESK, "/api/v1/live", &c).await.code, m.post(DESK, "/api/v1/login/here", &c, json!({})).await.code), (401, 401));
}

#[tokio::test(flavor = "multi_thread")]
async fn wrong_tries_slow_down_only_who_makes_them() {
    if !AFAR { return; }
    let mut m = room().await;
    m.signed(DESK).await;
    let other = Far("you@example.test", "198.51.100.8");
    let mut l = Vec::new();
    for _ in 0..5 { let a = m.post(PHONE, "/api/v1/login/in", "", json!({ "password": "wrong" })).await; l.push((a.code, a.v()["wait"].as_i64().unwrap_or(0))); }
    assert_eq!(l, [(403, 0), (403, 0), (403, 0), (403, 0), (403, 5)]);
    let a = m.post(PHONE, "/api/v1/login/in", "", json!({ "password": WORD })).await;
    assert!(a.code == 429 && a.v()["wait"].as_i64().unwrap() >= 3 && a.v()["error"].as_str().unwrap().contains("Try again in"), "{}", a.text);
    for w in [other, DESK, Here("127.0.0.1")] { m.signed(w).await; }
    m.again(); // and a restart gives no more tries
    assert_eq!(m.post(PHONE, "/api/v1/login/in", "", json!({ "password": WORD })).await.code, 429);
    soon("the phone may try again", async || m.post(PHONE, "/api/v1/login/in", "", json!({ "password": WORD })).await.code == 200).await;
    // A crowd: each password costs 64 MB, so only a few are worked on, and the rest hears so at once.
    let m = Arc::new(m);
    let crowd: Vec<_> = (0..12).map(|i| { let m = m.clone(); tokio::spawn(async move { m.post(Far("you@example.test", ["203.0.113.1", "203.0.113.2", "203.0.113.3", "203.0.113.4"][i % 4]), "/api/v1/login/in", "", json!({ "password": "wrong" })).await.code }) }).collect();
    let mut codes = Vec::new();
    for c in crowd { codes.push(c.await.unwrap()); }
    assert!(codes.contains(&429) && codes.contains(&403), "{codes:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn passkeys_here_and_on_the_phone() {
    let m = room().await;
    let c = m.signed(DESK).await;
    let (own, mut d) = (m.origin(DESK), passkey::Device::new(false));
    let proof = json!({ "password": WORD });
    assert!(m.get(Here("127.0.0.1"), "/api/v1/login", "").await.v()["passkey"] == false);
    let q = m.post(DESK, "/api/v1/manage/login/ask", &c, json!({ "for": "new" })).await.v();
    // Any other page on localhost has the same name. What it got from the device doesn't count here, and its own question neither.
    for bad in [d.create(&q, "localhost", "http://localhost:3000"), { let mut q = q.clone(); q["challenge"] = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into(); d.create(&q, "localhost", &own) }] { let a = m.post(DESK, "/api/v1/manage/login/add", &c, json!({ "passkey": bad, "proof": proof })).await; assert!(a.code == 400 || a.code == 403, "{}", a.text); }
    let q = m.post(DESK, "/api/v1/manage/login/ask", &c, json!({ "for": "new" })).await.v();
    assert_eq!(m.post(DESK, "/api/v1/manage/login/add", &c, json!({ "passkey": d.create(&q, "localhost", &own) })).await.code, 403, "not without a proof");
    let a = m.post(DESK, "/api/v1/manage/login/add", &c, json!({ "passkey": d.create(&q, "localhost", &own), "proof": proof })).await;
    assert!(a.code == 200 && a.v()["passkeys"][0]["at"] == "localhost" && a.v()["passkeys"][0]["here"] == true, "{}", a.text);
    let id = a.v()["passkeys"][0]["id"].clone();
    let ask = async |w: Who| m.post(w, "/api/v1/login/ask", "", json!({})).await.v();
    assert!(m.get(DESK, "/api/v1/login", "").await.v()["passkey"] == true && m.get(Here("127.0.0.1"), "/api/v1/login", "").await.v()["elsewhere"] == true);
    // In with it. The same answer twice, or one that was made for a page at http://localhost:3000, is refused.
    let good = d.get(&ask(DESK).await, "localhost", &own);
    let a = m.post(DESK, "/api/v1/login/in", "", json!({ "passkey": good })).await;
    let with_key = a.cookie();
    assert!(a.code == 200 && m.get(DESK, "/gw/status", &with_key).await.code == 200);
    assert_eq!(m.post(DESK, "/api/v1/login/in", "", json!({ "passkey": good })).await.code, 403);
    let stolen = d.get(&ask(DESK).await, "localhost", "http://localhost:3000");
    assert_eq!(m.post(DESK, "/api/v1/login/in", "", json!({ "passkey": stolen })).await.code, 403);
    assert_eq!(m.with(DESK, "POST", "/api/v1/login/in", &[("origin", "http://localhost:3000")], json!({ "passkey": stolen })).await.code, 403);
    assert_eq!(m.with(DESK, "POST", "/api/v1/login/ask", &[("origin", "http://localhost:3000")], json!({})).await.code, 403);
    d.flags = 0x01; // there, but nobody checked who it was
    let unchecked = d.get(&ask(DESK).await, "localhost", &own);
    assert_eq!(m.post(DESK, "/api/v1/login/in", "", json!({ "passkey": unchecked })).await.code, 403);
    if AFAR {
        // The phone signs in once with the password, and adds its own for its own name. Then each opens where it belongs, and nowhere else.
        let (far, mut p) = (m.origin(PHONE), passkey::Device::new(true));
        assert!(m.get(PHONE, "/api/v1/login", "").await.v()["elsewhere"] == true);
        let a = m.post(PHONE, "/api/v1/login/in", "", json!({ "password": WORD })).await;
        assert_eq!(a.v()["offer"], true, "the page asks for it then");
        let q = m.post(PHONE, "/api/v1/login/settings/ask", &a.cookie(), json!({ "for": "new" })).await.v();
        assert_eq!(m.post(PHONE, "/api/v1/login/settings/add", &a.cookie(), json!({ "passkey": p.create(&q, HOST, &far), "proof": proof })).await.code, 200);
        let good = p.get(&ask(PHONE).await, HOST, &far);
        assert_eq!(m.post(PHONE, "/api/v1/login/in", "", json!({ "passkey": good })).await.code, 200);
        assert_eq!(m.post(PHONE, "/api/v1/login/in", "", json!({ "password": WORD })).await.v()["offer"], false, "it has one now");
        for origin in ["http://localhost:3000", "http://test-pc.example.ts.net", "https://test-pc.example.ts.net:8443", "https://other.example.ts.net"] { let bad = p.get(&ask(PHONE).await, HOST, origin); assert!(m.post(PHONE, "/api/v1/login/in", "", json!({ "passkey": bad })).await.code >= 403, "{origin}"); }
    }
    // Removed: who came in with it is out, this browser stays.
    let a = m.post(DESK, "/api/v1/manage/login/remove", &c, json!({ "id": id, "proof": proof })).await;
    assert!(a.code == 200 && m.get(DESK, "/gw/status", &with_key).await.code == 401 && m.get(DESK, "/gw/status", &c).await.code == 200, "{}", a.text);
}

/// What a page in Code's preview loads comes without the cookie, from "another site": the word of the device that shows it opens it.
#[tokio::test(flavor = "multi_thread")]
async fn a_preview_loads_its_own_files() {
    let m = room().await;
    let c = m.signed(DESK).await;
    let page = m.get(DESK, "/", &c).await.text;
    let word = page.split("data-login=\"").nth(1).unwrap().split('"').next().unwrap().to_string();
    assert!(word.len() == 32 && m.post(DESK, "/api/v1/login/here", &c, json!({})).await.v()["raw"] == word && !c.contains(&word));
    let (head, raw) = ([("sec-fetch-site", "cross-site"), ("sec-fetch-mode", "no-cors"), ("sec-fetch-dest", "script")], "/gw/code/raw");
    m.heard.lock().unwrap().clear();
    assert_eq!(m.with(DESK, "GET", &format!("{raw}/{word}/My%20App/app.js?t=1"), &head, Value::Null).await.code, 200);
    assert_eq!(*m.heard.lock().unwrap(), ["GET /gw/code/raw/My%20App/app.js []"], "the gateway knows no word");
    m.heard.lock().unwrap().clear();
    assert_eq!(m.get(DESK, &format!("{raw}/{word}/My%20App/index.html"), &c).await.code, 200);
    assert_eq!(*m.heard.lock().unwrap(), ["GET /gw/code/raw/My%20App/index.html []"], "the same with the cookie");
    let bad = format!("{raw}/{}/My%20App/app.js", "0".repeat(32));
    for (w, p) in [(DESK, bad.as_str()), (DESK, "/gw/code/raw/My%20App/app.js"), (PHONE, &format!("{raw}/{word}/My%20App/app.js"))] { if AFAR || w == DESK { assert_eq!(m.with(w, "GET", p, &head, Value::Null).await.code, 401, "{p}"); } }
    assert_eq!(m.post(DESK, &format!("{raw}/{word}/x"), "", json!({})).await.code, 401);
    assert_eq!(m.with(DESK, "GET", &format!("{raw}/{word}/../../chats"), &head, Value::Null).await.code, 400);
    m.post(DESK, "/api/v1/manage/login/lock", &c, json!({})).await;
    assert_eq!(m.with(DESK, "GET", &format!("{raw}/{word}/My%20App/app.js"), &head, Value::Null).await.code, 401, "signed out: nor the preview");
}

/// Programs that need no sign-in, and how far each gets.
#[tokio::test(flavor = "multi_thread")]
async fn programs_get_their_own_addresses_and_no_more() {
    let m = room().await;
    m.signed(DESK).await;
    let none = [("origin", "")];
    assert_eq!(m.with(DESK, "POST", "/gw/notify/send", &none, json!({})).await.code, 200, "the agent's tools, while the agent has no account of its own");
    assert_eq!(m.post(DESK, "/gw/notify/send", "", json!({})).await.code, 401, "but no page");
    assert_eq!(m.with(DESK, "GET", "/gw/voice-control/v1/models", &[("authorization", "Bearer x")], Value::Null).await.code, 200, "Voice Control: the gateway checks its key");
    assert_eq!(m.with(DESK, "GET", "/gw/voice-control/v1/models", &[], Value::Null).await.code, 401);
    assert_eq!(m.with(DESK, "GET", "/gw/voice-control/key", &[("authorization", "Bearer x")], Value::Null).await.code, 401);
    let key = std::fs::read_to_string(m.file("program-key.txt")).unwrap();
    for (p, code) in [("/gw/status", 200), ("/api/v1/version", 200), ("/gw/chats", 401), ("/gw/file/2026-12/a.png", 401), ("/api/v1/manage/login", 401)] { assert_eq!(m.with(DESK, "GET", p, &[("x-northstar-program", &key)], Value::Null).await.code, code, "{p}"); }
    assert_eq!(m.with(DESK, "GET", "/gw/status", &[("x-northstar-program", &key.replace(|c: char| c.is_ascii_digit(), "0"))], Value::Null).await.code, 401);
    assert_eq!(m.with(DESK, "GET", "/gw/status", &[("x-northstar-program", &key), ("sec-fetch-mode", "cors"), ("sec-fetch-site", "same-origin")], Value::Null).await.code, 401, "no page");
    assert_eq!(m.with(DESK, "POST", "/gw/use", &[("x-northstar-program", &key)], json!({})).await.code, 401, "and nothing but reading");
    if AFAR { assert_eq!(m.with(PHONE, "GET", "/gw/status", &[("x-northstar-program", &key)], Value::Null).await.code, 401); }
}

/// The ways round it: a test copy, the command, the mark on the disk.
#[tokio::test(flavor = "multi_thread")]
async fn no_second_door() {
    let mut m = room().await;
    let c = m.signed(DESK).await;
    assert!(m.file("login-in-use").exists());
    let (code, t) = m.run(&["login", "off"]);
    assert!(code == 1 && t.contains("Northstar is running"), "{t}");
    m.again();
    assert_eq!(m.get(DESK, "/gw/status", &c).await.code, 200, "a restart signs nobody out");
    m.kill();
    std::fs::remove_file(m.file("door-key.txt")).unwrap();
    // A test copy as it is really started.
    let mut copy = begin(&m.r, m.old, 0, false);
    assert!(line(&mut copy).contains("no test copy") && copy.wait().unwrap().code() == Some(75) && !m.file("door-key.txt").exists());
    let (code, t) = m.run(&["login", "off"]);
    assert!(code == 0 && t.contains("The sign-in is off") && !m.file("login-in-use").exists() && !m.file("login.json").exists(), "{t}");
    // One that runs already when the sign-in is turned on stays closed from then on.
    m.beside = false;
    m.again();
    assert_eq!(m.get(DESK, "/gw/status", "").await.code, 200);
    std::fs::write(m.file("login-in-use"), "").unwrap();
    for p in ["/", "/gw/status", "/api/v1/login", "/gw/chats"] { assert_eq!(m.get(DESK, p, "").await.code, 423, "{p}"); }
    // Left behind by hand: the next real start puts it away.
    m.beside = true;
    m.again();
    assert!(!m.file("login-in-use").exists());
    // Turned off on the page: everybody is in again, and the mark is gone.
    let c = m.signed(DESK).await;
    assert_eq!(m.post(DESK, "/api/v1/manage/login/off", &c, json!({ "proof": { "password": "wrong" } })).await.code, 403);
    assert_eq!(m.post(DESK, "/api/v1/manage/login/off", &c, json!({ "proof": { "password": WORD } })).await.code, 200);
    assert!(m.get(DESK, "/gw/status", "").await.code == 200 && !m.file("login-in-use").exists() && m.get(DESK, "/gw/status", &c).await.code == 200);
    let c = m.signed(DESK).await;
    assert!(m.file("login-in-use").exists() && m.get(DESK, "/gw/status", &c).await.code == 200, "and on once more");
}

/// A recovery code on paper, and typed back. While Northstar is stopped.
fn paper(m: &Room) -> String {
    let mut p = Command::new(env!("CARGO_BIN_EXE_northstar")).args(["data", "recovery-code", "--root"]).arg(&m.r.0).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let (mut out, mut l, mut code) = (std::io::BufReader::new(p.stdout.take().unwrap()), String::new(), String::new());
    while code.is_empty() { l.clear(); assert!(out.read_line(&mut l).unwrap() > 0); if l.starts_with("    ") { code = l.trim().into(); } }
    writeln!(p.stdin.take().unwrap(), "{code}").unwrap();
    let mut rest = String::new();
    out.read_to_string(&mut rest).unwrap();
    assert!(p.wait().unwrap().success(), "{rest}");
    code
}

/// A passkey is the only way in, and the phone has none. "Add a device" at the computer, or wherever the owner is signed in.
#[tokio::test(flavor = "multi_thread")]
async fn a_code_lets_one_new_device_in() {
    let mut m = room().await;
    assert_eq!(m.post(DESK, "/api/v1/manage/login/invite", "", json!({})).await.code, 409, "off: there is nothing to let in to");
    m.kill();
    paper(&m);
    m.again();
    let (own, mut d) = (m.origin(DESK), passkey::Device::new(false));
    let q = m.post(DESK, "/api/v1/manage/login/ask", "", json!({ "for": "new" })).await.v();
    let a = m.post(DESK, "/api/v1/manage/login/add", "", json!({ "passkey": d.create(&q, "localhost", &own) })).await;
    assert!(a.code == 200 && a.v()["password"] == false && a.v()["on"] == true && a.v()["invite"] == Value::Null, "{}", a.text);
    let c = a.cookie();
    for (cookie, body, code) in [("", json!({}), 401), (&c, json!({}), 403), (&c, json!({ "proof": { "password": WORD } }), 400), (&c, json!({ "proof": { "passkey": {} } }), 403)] { assert_eq!(m.post(DESK, "/api/v1/manage/login/invite", cookie, body.clone()).await.code, code, "{body}"); }
    assert_eq!(m.with(DESK, "POST", "/api/v1/manage/login/invite", &[("cookie", &c), ("origin", "http://localhost:3000")], json!({})).await.code, 403, "only from Northstar's own page");
    let mut invite = async |m: &Room| {
        let q = m.post(DESK, "/api/v1/manage/login/ask", &c, json!({ "for": "again" })).await.v();
        let a = m.post(DESK, "/api/v1/manage/login/invite", &c, json!({ "proof": { "passkey": d.get(&q, "localhost", &own) } })).await;
        let (code, left) = (a.v()["code"].as_str().unwrap_or_else(|| panic!("{}", a.text)).to_string(), a.v()["ends"].as_i64().unwrap() - std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64);
        assert!(a.of("cache-control") == "no-store" && code.len() == 9 && code.chars().all(|c| c == '-' || (c.is_ascii_alphanumeric() && !"01ILOUZSB".contains(c))) && (290_000..=300_000).contains(&left), "{}", a.text);
        code
    };
    let live = m.raw(DESK, "GET", "/api/v1/live", &[("cookie", &c)], Value::Null).await.into_body();
    let (first, code) = (invite(&m).await, invite(&m).await);
    let (new, far) = if AFAR { (PHONE, true) } else { (Here("127.0.0.1"), false) };
    let come = async |m: &Room, t: &str| m.post(new, "/api/v1/login/in", "", json!({ "code": t })).await;
    assert_eq!(m.get(new, "/api/v1/login", "").await.v()["elsewhere"], true);
    assert_eq!(come(&m, &first).await.code, 403, "one at a time: a new one ends the one before");
    assert_eq!(m.post(DESK, "/api/v1/login/in", "", json!({ "code": 5 })).await.code, 403);
    let s = m.get(DESK, "/api/v1/manage/login", &c).await;
    assert!(s.v()["invite"].is_i64() && !s.text.contains(&code));
    // As people type it.
    let a = come(&m, &format!(" {} ", code.to_lowercase().replace('-', " "))).await;
    assert!(a.code == 200 && a.v()["offer"] == far, "{}", a.text);
    let phone = a.cookie();
    assert!(m.get(new, "/gw/status", &phone).await.code == 200 && come(&m, &code).await.code == 403, "one use");
    let s = m.get(DESK, "/api/v1/manage/login", &c).await.v();
    assert!(s["invite"] == Value::Null && s["devices"].as_array().unwrap().iter().any(|d| d["how"] == "code"), "{s}");
    if far {
        // Its own passkey, with nothing else to show, once. What the code opened ends with that passkey.
        let (host, mut p, mut p2) = (m.origin(PHONE), passkey::Device::new(true), passkey::Device::new(false));
        let ask = async |cookie: &str| m.post(PHONE, "/api/v1/login/settings/ask", cookie, json!({ "for": "new" })).await.v();
        let add = async |cookie: &str, v: Value| m.post(PHONE, "/api/v1/login/settings/add", cookie, json!({ "passkey": v })).await.code;
        assert_eq!(add(&phone, p.create(&ask(&phone).await, HOST, "https://other.example.ts.net")).await, 400);
        assert_eq!(add(&phone, p.create(&ask(&phone).await, HOST, &host)).await, 200);
        assert_eq!(add(&phone, p2.create(&ask(&phone).await, HOST, &host)).await, 403, "the next one needs a proof");
        let q = m.post(PHONE, "/api/v1/login/ask", "", json!({})).await.v();
        assert_eq!(m.post(PHONE, "/api/v1/login/in", "", json!({ "passkey": p.get(&q, HOST, &host) })).await.code, 200);
        // A second phone, at the same name: it has to have its own too. Signed in as the owner it can ask for a code as well.
        let other = Far("you@example.test", "198.51.100.8");
        let code = invite(&m).await;
        let b = m.post(other, "/api/v1/login/in", "", json!({ "code": code })).await;
        assert_eq!((b.code, b.v()["offer"].clone()), (200, json!(true)), "{}", b.text);
        assert_eq!(add(&b.cookie(), p2.create(&ask(&b.cookie()).await, HOST, &host)).await, 200);
        let q = m.post(other, "/api/v1/manage/login/ask", &b.cookie(), json!({ "for": "again" })).await.v();
        let ids: Vec<_> = q["allowCredentials"].as_array().unwrap().iter().map(|c| c["id"].clone()).collect();
        assert_eq!(ids.len(), 2);
        let a = m.post(other, "/api/v1/manage/login/remove", &b.cookie(), json!({ "id": ids[0], "proof": { "passkey": p2.get(&q, HOST, &host) } })).await;
        assert!(a.code == 200 && m.get(PHONE, "/gw/status", &phone).await.code == 401 && m.get(other, "/gw/status", &b.cookie()).await.code == 200, "{}", a.text);
        // Somebody else's account may come in with one, and changes nothing about the sign-in.
        let friend = Far("friend@example.test", "198.51.100.9");
        let b = m.post(friend, "/api/v1/login/in", "", json!({ "code": invite(&m).await })).await;
        assert!(b.code == 200 && b.v()["offer"] == false && m.post(friend, "/api/v1/manage/login/invite", &b.cookie(), json!({})).await.code == 403);
        assert_eq!(m.get(friend, "/api/v1/manage/login", &b.cookie()).await.v()["invite"], Value::Null);
        // Somebody else's wrong ones don't end it, from however many devices, and nor do those of one device of your own.
        let code = invite(&m).await;
        let (x, y) = (Far("you@example.test", "203.0.113.1"), |i: usize| Far("friend@example.test", ["203.0.113.2", "203.0.113.3", "203.0.113.4", "203.0.113.5"][i % 4]));
        for i in 0..12 { assert_eq!(m.post(y(i), "/api/v1/login/in", "", json!({ "code": "2222-2222" })).await.code, 403); }
        for _ in 0..5 { assert_eq!(m.post(x, "/api/v1/login/in", "", json!({ "code": "2222-2222" })).await.code, 403); }
        assert_eq!(m.post(x, "/api/v1/login/in", "", json!({ "code": "2222-2222" })).await.code, 429, "who typed them has to wait");
        assert_eq!(m.post(Far("friend@example.test", "203.0.113.6"), "/api/v1/login/in", "", json!({ "code": code })).await.code, 403, "an account that used up its tries: not the right one either, from a new device");
        assert!(m.get(DESK, "/api/v1/manage/login", &c).await.v()["invite"].is_i64(), "it still counts");
        assert_eq!(m.post(Far("you@example.test", "203.0.113.7"), "/api/v1/login/in", "", json!({ "code": code })).await.code, 200);
    }
    // A restart ends it, and so does signing everybody out.
    let code = invite(&m).await;
    m.again();
    assert_eq!(come(&m, &code).await.code, 403);
    let last = invite(&m).await;
    assert_eq!(m.post(DESK, "/api/v1/manage/login/lock", &c, json!({ "all": true })).await.v()["again"], true, "an open page is no proof");
    let q = m.post(DESK, "/api/v1/manage/login/ask", &c, json!({ "for": "again" })).await.v();
    assert_eq!(m.post(DESK, "/api/v1/manage/login/lock", &c, json!({ "all": true, "proof": { "passkey": d.get(&q, "localhost", &own) } })).await.code, 200);
    assert_eq!(come(&m, &last).await.code, 403);
    // Written down nowhere, and no news of it.
    let mut all = Vec::new();
    for dir in [m.r.0.clone(), m.r.0.parent().unwrap().join("Copy")] { let mut todo = vec![dir]; while let Some(d) = todo.pop() { if d.is_dir() { todo.extend(std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().path())); } else { all.extend(std::fs::read(&d).unwrap_or_default()); } } }
    let mut news = live;
    while let Ok(Some(Ok(f))) = tokio::time::timeout(Duration::from_secs(2), news.frame()).await { all.extend_from_slice(f.data_ref().unwrap()); }
    let all = String::from_utf8_lossy(&all).into_owned();
    assert!(all.contains("a code for a new device was made"), "the log says that there was one");
    for c in [first, code, last] { assert!(!all.contains(&c) && !all.contains(&c.replace('-', "")), "{c}"); }
}

/// "Password locks files too": after a restart nothing opens before the password, and a passkey or a cookie doesn't do it.
#[tokio::test(flavor = "multi_thread")]
async fn locked_files_wait_for_the_password() {
    let mut m = room().await;
    assert_eq!(m.post(DESK, "/gw/chats/save", "", json!({ "id": "c_made0001", "title": "Kept", "updated": 5, "messages": [] })).await.code, 200);
    let c = m.signed(DESK).await;
    let files = async |m: &Room, on: bool| m.post(DESK, "/api/v1/manage/login/files", &c, json!({ "on": on, "proof": { "password": WORD } })).await;
    let a = files(&m, true).await;
    assert!(a.code == 409 && a.v()["error"].as_str().unwrap().contains("recovery code"), "{}", a.text);
    m.kill();
    let code = paper(&m);
    m.again();
    let a = files(&m, true).await;
    assert!(a.code == 200 && a.v()["files"]["on"] == true, "{}", a.text);
    assert_eq!(m.get(DESK, "/gw/chats/c_made0001", &c).await.code, 200, "what is open stays open");
    m.again();
    for p in ["/gw/chats", "/gw/chats/c_made0001", "/", "/api/v1/version", "/gw/gallery"] { assert_eq!(m.get(DESK, p, &c).await.code, 401, "{p}: a sign-in from before opens nothing"); }
    let s = m.get(DESK, "/api/v1/login", &c).await.v();
    assert_eq!((&s["on"], &s["files"], &s["passkey"]), (&json!(true), &json!(true), &json!(false)));
    assert_eq!(m.get(DESK, "/api/v1/health", "").await.v(), json!({ "ok": true, "locked": true }));
    assert_eq!(m.with(DESK, "POST", "/gw/memory/add", &[("origin", "")], json!({ "text": "x" })).await.code, 423, "a program hears that it is locked");
    let key = std::fs::read_to_string(m.file("program-key.txt")).unwrap();
    assert_eq!(m.with(DESK, "GET", "/api/v1/version", &[("x-northstar-program", &key)], Value::Null).await.v()["locked"], true, "northstar update looks for this");
    assert_eq!(m.post(DESK, "/api/v1/login/in", "", json!({ "password": "seven blue heron" })).await.code, 403);
    assert_eq!(m.post(DESK, "/api/v1/login/in", "", json!({ "passkey": {} })).await.code, 403);
    let a = m.post(DESK, "/api/v1/login/in", "", json!({ "password": WORD })).await;
    assert_eq!(a.code, 200, "{}", a.text);
    soon("the rest of the start", async || m.get(DESK, "/gw/chats/c_made0001", &a.cookie()).await.v()["title"] == "Kept").await;
    // The paper opens it too, here at the computer, and turns the sign-in off.
    m.again();
    if AFAR { assert_eq!(m.post(PHONE, "/api/v1/login/recover", "", json!({ "code": code })).await.code, 403); }
    assert_eq!(m.post(DESK, "/api/v1/login/recover", "", json!({ "code": code })).await.code, 200);
    soon("open without a sign-in", async || m.get(DESK, "/gw/chats/c_made0001", "").await.v()["title"] == "Kept").await;
    m.again();
    assert_eq!(m.get(DESK, "/gw/chats/c_made0001", "").await.code, 200, "and by itself from then on");
}

/// A page that was left open can't make a recovery code, and a code that nobody typed back turns nothing off.
#[tokio::test(flavor = "multi_thread")]
async fn a_recovery_code_asks_who_you_are() {
    let mut m = room().await;
    m.r.set("engine-room.json", &json!({ "frame": "new", "manage": "new", "engines": "new" }));
    m.r.do_this(&json!({}));
    m.again();
    // Without a sign-in there is nothing to ask for.
    let code = async |m: &Room, c: &str, b: Value| m.post(DESK, "/api/v1/manage/safe/code", c, b).await;
    let confirm = async |m: &Room, c: &str, b: Value| m.post(DESK, "/api/v1/manage/safe/confirm", c, b).await;
    let recover = async |m: &Room, t: &Value| m.post(DESK, "/api/v1/login/recover", "", json!({ "code": t })).await;
    let notes = async |m: &Room, c: &str| m.get(DESK, "/api/v1/manage/safe", c).await.v()["notices"].to_string();
    let a = code(&m, "", json!({})).await;
    assert_eq!(a.code, 200, "{}", a.text);
    let paper = a.v()["code"].clone();
    assert_eq!(confirm(&m, "", json!({ "code": paper })).await.code, 200);
    assert!(!notes(&m, "").await.contains("recovery code"), "the first one replaces nothing");
    let c = m.signed(DESK).await;
    let proof = json!({ "password": WORD });
    for b in [json!({}), json!({ "proof": {} }), json!({ "proof": { "password": "seven blue heron" } })] { let a = code(&m, &c, b).await; assert!(a.code == 403 && a.v().get("code").is_none(), "{}", a.text); }
    // Made with the password, and the page closed before it was typed back: it turns nothing off, and the paper still counts.
    let a = code(&m, &c, json!({ "proof": proof })).await;
    assert_eq!(a.code, 200, "{}", a.text);
    let new = a.v()["code"].clone();
    assert_eq!(recover(&m, &new).await.code, 403);
    assert_eq!(m.get(DESK, "/gw/status", "").await.code, 401, "still on");
    // Another browser of this computer that is signed in has to show who it is too, and so has this one after a restart.
    let other = m.signed(DESK).await;
    assert_eq!(confirm(&m, &other, json!({ "code": new })).await.code, 403);
    m.again();
    assert_eq!(confirm(&m, &c, json!({ "code": new })).await.code, 403);
    assert_eq!(confirm(&m, &c, json!({ "code": new, "proof": proof })).await.code, 200);
    assert!(notes(&m, &c).await.contains("new recovery code"), "every page says it: {}", notes(&m, &c).await);
    assert_eq!(recover(&m, &paper).await.code, 403, "the old one is over");
    // The browser that has just shown it needn't once more for what it made.
    let last = code(&m, &c, json!({ "proof": proof })).await.v()["code"].clone();
    let a = confirm(&m, &c, json!({ "code": last })).await;
    assert_eq!(a.code, 200, "{}", a.text);
    // And the same while the password locks the files.
    let a = m.post(DESK, "/api/v1/manage/login/files", &c, json!({ "on": true, "proof": proof })).await;
    assert_eq!(a.code, 200, "{}", a.text);
    let a = code(&m, &c, json!({ "proof": proof })).await;
    assert_eq!(a.code, 200, "{}", a.text);
    let locked = a.v()["code"].clone();
    assert_eq!(confirm(&m, &c, json!({ "code": locked })).await.code, 200);
    m.again();
    assert_eq!(m.get(DESK, "/api/v1/health", "").await.v()["locked"], true, "still only the password or the code");
    assert_eq!((recover(&m, &last).await.code, recover(&m, &locked).await.code), (403, 200));
    soon("open without a sign-in", async || m.get(DESK, "/gw/status", "").await.code == 200).await;
}

/// A store that can't be opened: without the sign-in the old gateway answers from the old files, as ever. With it nobody does. The program runs
/// here without a made-up gateway before it, so a small program in Python plays PowerShell.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_store_that_cannot_be_opened_is_no_way_round() {
    use std::os::unix::fs::PermissionsExt;
    if Command::new("python3").arg("--version").output().is_err() { println!("skipped: no python3"); return; }
    let mut m = room().await;
    let c = m.signed(DESK).await;
    m.kill();
    let up = m.r.0.parent().unwrap().to_path_buf();
    for f in ["northstar.key", "backups/northstar.key"] { std::fs::write(up.join("Copy").join(f), "{ broken").unwrap(); }
    m.r.set("engine-room.json", &json!({ "door": "new", "data": "new" }));
    std::fs::create_dir_all(up.join("bin")).unwrap();
    std::fs::write(up.join("bin/old.py"), "import http.server as h, os, threading, time\nmine = os.getppid()\ndef look():\n    while os.getppid() == mine: time.sleep(.2)\n    os._exit(0)\nthreading.Thread(target=look, daemon=True).start()\nclass H(h.BaseHTTPRequestHandler):\n    def do_GET(s):\n        b = ('{\"old\":\"%s\"}' % os.environ['NORTHSTAR_DATA']).encode(); s.send_response(200); s.send_header('Content-Type', 'application/json'); s.send_header('Content-Length', str(len(b))); s.end_headers(); s.wfile.write(b)\n    do_POST = do_GET\n    def log_message(s, *a): pass\nh.ThreadingHTTPServer(('127.0.0.1', int(os.environ['NORTHSTAR_BEHIND_DOOR'])), H).serve_forever()\n").unwrap();
    std::fs::write(up.join("bin/pwsh"), format!("#!/bin/sh\nexec python3 -I {}\n", up.join("bin/old.py").display())).unwrap();
    std::fs::set_permissions(up.join("bin/pwsh"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let root = m.r.0.clone();
    let real = || Command::new(env!("CARGO_BIN_EXE_northstar")).args(["serve", "--root"]).arg(&root).args(["--port", "0"]).env("PATH", format!("{}:{}", up.join("bin").display(), std::env::var("PATH").unwrap())).env("NORTHSTAR_TEST_TAILSCALE", "/none").stdout(Stdio::piped()).spawn().unwrap();
    m.door = real();
    m.up();
    for p in ["/gw/chats", "/gw/chats/c_made0001", "/GW/Memory", "/gw/gallery", "/api/v1/data"] {
        assert_eq!(m.get(DESK, p, "").await.code, 401);
        let a = m.get(DESK, p, &c).await;
        assert!(a.code == 423 && a.v()["error"].as_str().unwrap().contains("Nothing is lost") && !a.text.contains("old\""), "{p}: {} {}", a.code, a.text);
    }
    assert_eq!(m.post(DESK, "/gw/chats/save", &c, json!({ "id": "c_made0002" })).await.code, 423, "nor is anything written there");
    assert_eq!(m.get(DESK, "/gw/status", &c).await.v(), json!({ "old": "new" }), "the gateway still does the rest, and keeps its hands off the old files");
    m.kill();
    assert_eq!(m.run(&["login", "off"]).0, 0);
    m.door = real();
    m.up();
    assert_eq!(m.get(DESK, "/gw/chats", "").await.v(), json!({ "old": "old" }), "as before without a sign-in");
}
