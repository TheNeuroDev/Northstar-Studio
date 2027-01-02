//! The remote connection as the page and a phone meet it: the real program, a made-up tailscale (examples/made_up_tailscale.rs), a small
//! gateway made here. Every name and address in here is made up.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
use axum::{Router, body::Body, extract::{Request, State}, response::Response};
use http_body_util::BodyExt;
use hyper_util::{client::legacy::Client, rt::TokioExecutor};
use serde_json::{Value, json};
use std::{io::Read, path::PathBuf, process::{Child, Command, Stdio}, sync::{Arc, Mutex}, time::{Duration, Instant}};

#[path = "../src/engines/made_up.rs"]
mod made_up;
use made_up::{Root, root};

const HOST: &str = "test-pc.example.ts.net";
/// Windows says which program asks, and this test runs as the owner. So a device from afar can only be played elsewhere.
const AFAR: bool = !cfg!(windows);
type Heard = Arc<Mutex<Vec<String>>>;
async fn old(State(h): State<Heard>, r: Request) -> Response<Body> {
    let path = r.uri().path().to_string();
    let b = r.into_body().collect().await.unwrap().to_bytes();
    if path.starts_with("/gw/inside/") { h.lock().unwrap().push(format!("{path} {}", String::from_utf8_lossy(&b))); }
    Response::builder().header("content-type", "application/json").body(Body::from("{}")).unwrap()
}
struct Room { r: Root, ts: PathBuf, door: Child, port: u16, old: u16, heard: Heard }
impl Drop for Room { fn drop(&mut self) { let _ = self.door.kill(); let _ = self.door.wait(); } }
fn start(r: &Root, ts: &std::path::Path, old: u16, port: u16) -> (Child, u16) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_northstar")).args(["serve", "--root"]).arg(&r.0).args(["--port", &port.to_string(), "--beside", &old.to_string(), "--engines", "new", "--downloads", "new", "--data"]).arg(r.0.parent().unwrap().join("Copy")).env("NORTHSTAR_TEST_SITE", "http://127.0.0.1:9").env("NORTHSTAR_TEST_TAILSCALE", ts).stdout(Stdio::piped()).spawn().unwrap();
    let (mut out, mut b) = (String::new(), [0u8; 1]);
    while !out.ends_with('\n') { if c.stdout.as_mut().unwrap().read(&mut b).unwrap() == 0 { break; } out.push(b[0] as char); }
    let port = out.trim().strip_prefix("listening on ").unwrap_or_else(|| panic!("{out}")).parse().unwrap();
    (c, port)
}
fn status(state: &str) -> Value {
    json!({ "BackendState": state, "Self": { "HostName": "TEST-PC", "DNSName": format!("{HOST}."), "UserID": 7 }, "User": { "7": { "LoginName": "you@example.test" } },
        "Peer": { "a": { "HostName": "localhost", "DNSName": "my-phone.example.ts.net.", "OS": "iOS", "UserID": 7, "Online": false, "TailscaleIPs": ["fd00::51"] }, "b": { "HostName": "laptop", "OS": "windows", "UserID": 7, "Online": false } } })
}
/// `have`: is Tailscale there already, and what does it say?
async fn room(have: Option<Value>) -> Room {
    let r = root();
    r.do_this(&json!({}));
    r.write("web/index.html", "<html></html>");
    r.write("web/frame.html", "<html></html>");
    r.set("engine-room.json", &json!({ "frame": "new", "manage": "new" }));
    let dir = r.0.parent().unwrap().to_path_buf();
    for d in ["Chats", "Studio"] { std::fs::create_dir_all(dir.join("Copy").join(d)).unwrap(); }
    std::fs::create_dir_all(dir.join("Studio/.trash")).unwrap();
    std::fs::create_dir_all(dir.join("ts")).unwrap();
    let ts = dir.join("ts").join(format!("tailscale{}", std::env::consts::EXE_SUFFIX));
    if let Some(v) = have { put(&ts); say(&ts, &v); }
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (heard, old_port) = (Heard::default(), l.local_addr().unwrap().port());
    let app = Router::new().fallback(old).with_state(heard.clone());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap(); });
    let (door, port) = start(&r, &ts, old_port, 0);
    Room { r, ts, door, port, old: old_port, heard }
}
fn put(ts: &std::path::Path) {
    let name = format!("made_up_tailscale{}", std::env::consts::EXE_SUFFIX);
    let from = std::env::current_exe().unwrap().ancestors().map(|d| d.join("examples").join(&name)).find(|p| p.is_file()).expect("cargo build --example made_up_tailscale");
    std::fs::copy(from, ts).unwrap();
}
fn say(ts: &std::path::Path, v: &Value) { let h = ts.with_file_name("w"); std::fs::write(&h, v.to_string()).unwrap(); let to = ts.with_file_name("tailscale.json"); for wait in [5, 20, 100, 300] { if std::fs::rename(&h, &to).is_ok() { return; } std::thread::sleep(Duration::from_millis(wait)); } panic!("tailscale.json is in use"); }
impl Room {
    fn ts(&self) -> Value { for _ in 0..50 { if let Some(v) = std::fs::read(self.ts.with_file_name("tailscale.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()) { return v; } std::thread::sleep(Duration::from_millis(5)); } panic!("tailscale.json") }
    fn set(&self, k: &str, to: Value) { let mut v = self.ts(); v[k] = to; say(&self.ts, &v); }
    fn did(&self) -> Vec<String> { std::fs::read_to_string(self.ts.with_file_name("tailscale.log")).unwrap_or_default().lines().filter(|l| !l.contains("status")).map(str::to_string).collect() }
    fn web(&self, port: u16) -> Value { self.ts()["serve"]["Web"][format!("{HOST}:{port}")]["Handlers"]["/"]["Proxy"].clone() }
    fn cfg(&self) -> Value { std::fs::read(self.r.0.join("config/northstar.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    fn again(&mut self) { self.door.kill().unwrap(); self.door.wait().unwrap(); (self.door, self.port) = start(&self.r, &self.ts, self.old, self.port); }
    async fn send(&self, phone: Option<&str>, method: &str, path: &str, v: Value) -> (u16, Value) { self.from("fd00::51", phone, method, path, v).await }
    /// From this address of the tailnet.
    async fn from(&self, ip: &str, phone: Option<&str>, method: &str, path: &str, v: Value) -> (u16, Value) {
        let c: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
        let host = if phone.is_some() { HOST.to_string() } else { format!("127.0.0.1:{}", self.port) };
        let mut q = Request::builder().method(method).uri(format!("http://127.0.0.1:{}{path}", self.port)).header("host", &host).header("origin", format!("{}://{host}", if phone.is_some() { "https" } else { "http" }));
        if let Some(who) = phone { q = q.header("tailscale-user-login", who).header("x-forwarded-for", ip).header("user-agent", "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)"); }
        let r = c.request(q.body(Body::from(if v.is_null() { String::new() } else { v.to_string() })).unwrap()).await.unwrap();
        let code = r.status().as_u16();
        (code, serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap_or_default())
    }
    async fn get(&self) -> Value { let (c, v) = self.send(None, "GET", "/api/v1/manage/remote", Value::Null).await; assert_eq!(c, 200, "{v}"); v }
    async fn press(&self, what: &str) -> (u16, Value) { self.send(None, "POST", "/api/v1/manage/remote", json!({ "do": what })).await }
    async fn until(&self, what: &str, is: impl Fn(&Value) -> bool) -> Value { let end = Instant::now() + Duration::from_secs(20); loop { let v = self.get().await; if is(&v) { return v; } assert!(Instant::now() < end, "never {what}: {v}"); tokio::time::sleep(Duration::from_millis(30)).await; } }
}

/// From nothing to "Your iPhone is connected", with every step ended by the program itself while no page asks.
#[tokio::test(flavor = "multi_thread")]
async fn from_nothing_to_the_phone() {
    let m = room(None).await;
    let v = m.get().await;
    assert_eq!((v["step"].as_str(), v["here"].as_bool(), v["own"].as_bool(), v["busy"].as_str()), (Some("install"), Some(true), Some(true), Some("")));
    assert_eq!((m.press("share").await.0, m.press("explode").await.0, m.press("install").await.1["busy"].clone()), (409, 400, json!("install")));
    say(&m.ts, &json!({ "status": status("NeedsLogin"), "serve": {}, "consent": true, "plain": true }));
    put(&m.ts);
    m.until("installed", |v| v["step"] == "sign-in" && v["busy"] == "").await;
    assert_eq!(m.press("sign-in").await.0, 200);
    let v = m.until("the link to sign in", |v| v["link"] != "").await;
    assert_eq!((v["link"].as_str(), v["busy"].as_str()), (Some("https://login.tailscale.com/a/0123456789ab"), Some("sign-in")));
    m.set("signed", true.into());
    let v = m.until("signed in", |v| v["step"] == "share" && v["busy"] == "").await;
    assert_eq!((v["link"].as_str(), v["error"].as_str(), &m.did()[..]), (Some(""), Some(""), &["up --json --unattended".to_string(), "up --json".into()][..]));
    // The account is known at once, or your own phone would be a stranger.
    assert_eq!(std::fs::read_to_string(m.r.0.join("config/tailnet-owner.txt")).unwrap(), "you@example.test");
    m.press("share").await;
    let v = m.until("the link for https", |v| v["link"] != "").await;
    assert_eq!(v["link"], "https://login.tailscale.com/f/serve?node=n0123");
    // Finding 69: from here on nobody asks, and the phone gets in all the same. Before, it was refused until the page asked again.
    assert_eq!(m.send(Some("you@example.test"), "GET", "/api/v1/version", Value::Null).await.0, 403);
    m.set("consent", false.into());
    let end = Instant::now() + Duration::from_secs(15);
    while m.web(8443).is_null() || m.r.0.join("manage/remote.json").exists() { assert!(Instant::now() < end, "{}", m.ts()); tokio::time::sleep(Duration::from_millis(20)).await; }
    tokio::time::sleep(Duration::from_millis(150)).await;
    // Finding 59: Code has a port of its own, behind its gate.
    assert_eq!((m.web(443), m.web(8443)), (json!(format!("http://127.0.0.1:{}", m.port)), json!("http://127.0.0.1:4097")));
    if AFAR { assert_eq!(m.send(Some("stranger@example.test"), "GET", "/api/v1/version", Value::Null).await.0, 403); }
    assert_eq!(m.send(Some("you@example.test"), "GET", "/api/v1/version", Value::Null).await.0, 200);
    let v = m.get().await;
    assert_eq!((&v["step"], &v["code"], &v["address"], v["devices"].as_array().unwrap().len()), (&json!("on"), &json!("on"), &json!(format!("https://{HOST}/")), 2), "{v}");
    assert_eq!(m.cfg()["publicHost"], HOST);
    let end = Instant::now() + Duration::from_secs(5);
    while !m.heard.lock().unwrap().iter().any(|h| h.starts_with("/gw/inside/host") && h.contains(HOST)) { assert!(Instant::now() < end, "the gateway hears the name"); tokio::time::sleep(Duration::from_millis(20)).await; }
    // From afar: you see it and may ask for the check, but what changes this computer is done at this computer.
    if AFAR {
        assert_eq!((&v["phone"]["kind"], &v["phone"]["name"], &v["waits"]), (&json!("iPhone"), &json!("my-phone"), &json!(false)), "{v}");
        assert!(v["devices"].as_array().unwrap().iter().any(|d| d["name"] == "my-phone" && d["kind"] == "iPhone" && d["at"].is_i64()), "{v}");
        let phone = async |what: &str| m.send(Some("you@example.test"), "POST", "/api/v1/manage/remote", json!({ "do": what })).await;
        assert_eq!((phone("stop").await.0, phone("share").await.0, phone("check").await.1["here"].clone()), (403, 403, json!(false)));
    }
    m.press("stop").await;
    let v = m.until("off", |v| v["step"] == "share" && v["busy"] == "").await;
    assert_eq!((&v["address"], m.web(443), m.web(8443)), (&json!(""), Value::Null, Value::Null));
    assert!(!m.did().iter().any(|l| l.contains("funnel")));
}
/// "Test another device": only another one, and only one of your own.
#[tokio::test(flavor = "multi_thread")]
async fn another_device_of_your_own() {
    if !AFAR { return; }
    let web = json!({ "TCP": { "443": { "HTTPS": true } }, "Web": { format!("{HOST}:443"): { "Handlers": { "/": { "Proxy": "http://127.0.0.1:1" } } } } });
    let mut s = status("Running");
    s["Peer"]["a"]["TailscaleIPs"] = json!(["198.51.100.51", "fd00::51"]);
    s["Peer"]["b"]["TailscaleIPs"] = json!(["198.51.100.52", "fd00::52"]);
    let m = room(Some(json!({ "status": s, "serve": web }))).await;
    m.r.set("northstar.json", &json!({ "publicHost": HOST, "allowedTailnetUsers": ["friend@example.test"] }));
    let me = Some("you@example.test");
    let version = async |ip: &str, who: Option<&str>| assert_eq!(m.from(ip, who, "GET", "/api/v1/version", Value::Null).await.0, 200);
    // Asked for on the phone: what the phone itself asks next, from either of its two addresses, is no other device.
    let (c, v) = m.from("fd00::51", me, "POST", "/api/v1/manage/remote", json!({ "do": "check" })).await;
    assert_eq!((c, &v["waits"], &v["phone"]), (200, &json!(true), &Value::Null), "{v}");
    for ip in ["fd00::51", "198.51.100.51"] { version(ip, me).await; }
    version("fd00::99", Some("friend@example.test")).await; // somebody else's
    let v = m.from("fd00::51", me, "GET", "/api/v1/manage/remote", Value::Null).await.1;
    assert_eq!((&v["waits"], &v["phone"]), (&json!(true), &Value::Null), "{v}");
    version("198.51.100.52", me).await;
    let v = m.from("fd00::51", me, "GET", "/api/v1/manage/remote", Value::Null).await.1;
    assert_eq!((&v["waits"], &v["phone"]["name"]), (&json!(false), &json!("laptop")), "{v}");
    // Asked for at the computer: the phone counts again, and a stranger still doesn't.
    assert_eq!(m.press("check").await.1["waits"], true);
    version("fd00::99", Some("friend@example.test")).await;
    assert_eq!(m.get().await["phone"], Value::Null);
    version("198.51.100.51", me).await;
    assert_eq!(m.get().await["phone"]["name"], "my-phone");
}
/// Finding 117: what the computer shares there already stays, whatever is pressed.
#[tokio::test(flavor = "multi_thread")]
async fn something_else_is_there_already() {
    let films = json!({ "TCP": { "443": { "HTTPS": true } }, "Web": { format!("{HOST}:443"): { "Handlers": { "/": { "Proxy": "http://127.0.0.1:8096" } } } } });
    let m = room(Some(json!({ "status": status("Running"), "serve": films }))).await;
    let v = m.get().await;
    assert_eq!((v["step"].as_str(), v["taken"].as_str()), (Some("taken"), Some("http://127.0.0.1:8096")));
    m.press("share").await;
    let v = m.until("it says no", |v| v["error"] != "").await;
    assert!(v["error"].as_str().unwrap().contains("8096"), "{v}");
    m.press("stop").await;
    m.until("done", |v| v["busy"] == "").await;
    assert_eq!((m.ts()["serve"].clone(), m.did(), m.cfg()["publicHost"].clone()), (films, vec![], Value::Null));
    // Beside something else, on addresses below it: only Northstar's own goes again.
    m.set("serve", json!({ "TCP": { "443": { "HTTPS": true } }, "Web": { format!("{HOST}:443"): { "Handlers": { "/films": { "Proxy": "http://127.0.0.1:8096" } } }, format!("{HOST}:8443"): { "Handlers": { "/": { "Proxy": "http://127.0.0.1:3000" } } } } }));
    m.press("share").await;
    let v = m.until("shared", |v| v["step"] == "on" && v["busy"] == "").await;
    assert_eq!((v["code"].as_str(), m.web(8443)), (Some("taken"), json!("http://127.0.0.1:3000")));
    m.press("stop").await;
    m.until("off", |v| v["step"] == "share" && v["busy"] == "").await;
    let s = m.ts()["serve"]["Web"].clone();
    assert_eq!((&s[format!("{HOST}:443")]["Handlers"], &s[format!("{HOST}:8443")]["Handlers"]["/"]["Proxy"]), (&json!({ "/films": { "Proxy": "http://127.0.0.1:8096" } }), &json!("http://127.0.0.1:3000")));
}
/// Finding 69, the second half: Northstar ends while the last step waits. The next start finishes it, and mends an older one.
#[tokio::test(flavor = "multi_thread")]
async fn a_share_that_was_cut_off_is_finished() {
    let mut m = room(Some(json!({ "status": status("Running"), "serve": {}, "consent": true }))).await;
    m.press("share").await;
    m.until("it waits", |v| v["link"] != "").await;
    m.door.kill().unwrap();
    m.set("consent", false.into());
    m.again();
    let v = m.until("finished by itself", |v| v["step"] == "on" && v["code"] == "on" && v["busy"] == "").await;
    assert_eq!((v["waits"].as_bool(), m.cfg()["publicHost"].as_str()), (Some(true), Some(HOST)));
    // An older Northstar shared it and never wrote the name down. No page is open.
    m.r.set("northstar.json", &json!({ "mine": 1 }));
    m.again();
    let end = Instant::now() + Duration::from_secs(10);
    while m.cfg()["publicHost"] != HOST { assert!(Instant::now() < end, "{}", m.cfg()); tokio::time::sleep(Duration::from_millis(20)).await; }
    assert_eq!((m.cfg()["mine"].as_i64(), m.send(Some("you@example.test"), "GET", "/api/v1/version", Value::Null).await.0), (Some(1), 200));
    // A name that somebody wrote there by hand stays.
    m.r.set("northstar.json", &json!({ "publicHost": "studio.example.test" }));
    m.get().await;
    assert_eq!(m.cfg()["publicHost"], "studio.example.test");
}
/// Tailscale that says no, or nothing: a sentence, its own words behind a button, and the page never hangs.
#[tokio::test(flavor = "multi_thread")]
async fn tailscale_in_trouble() {
    let m = room(Some(json!({ "status": status("Running"), "serve": {}, "refuse": "failed to connect to local tailscaled; it doesn't appear to be running" }))).await;
    let v = m.get().await;
    assert_eq!(v["step"], "unknown");
    assert!(v["error"].as_str().unwrap().contains("is not running") && v["details"].as_str().unwrap().contains("local tailscaled"), "{v}");
    m.set("refuse", Value::Null);
    m.set("hang", "status".into());
    let t = Instant::now();
    let (v, other) = tokio::join!(m.get(), async { tokio::time::sleep(Duration::from_millis(200)).await; let t = Instant::now(); m.send(None, "GET", "/api/v1/version", Value::Null).await; t.elapsed() });
    assert!(v["step"] == "unknown" && v["error"].as_str().unwrap().contains("in time") && t.elapsed() < Duration::from_secs(12) && other < Duration::from_secs(2), "{v} {other:?}");
    // Nobody signs in, and it is begun again: the first one makes way.
    m.set("hang", Value::Null);
    m.set("status", status("NeedsLogin"));
    m.press("sign-in").await;
    m.until("a link", |v| v["link"] != "").await;
    assert_eq!(m.press("stop").await.0, 200);
    let v = m.until("given up", |v| v["busy"] == "").await;
    assert_eq!((v["step"].as_str(), v["link"].as_str(), v["error"].as_str()), (Some("sign-in"), Some(""), Some("")), "{v}");
    // Funnel is told, never used.
    m.set("status", status("Running"));
    m.set("serve", json!({ "AllowFunnel": { format!("{HOST}:443"): true } }));
    assert_eq!(m.get().await["funnel"], true);
    // Power and cost: this computer's card reports nothing here, so the page shows none of it.
    let (c, v) = m.send(None, "GET", "/api/v1/manage/power", Value::Null).await;
    assert_eq!((c, v["available"].as_bool(), v["currency"].as_str()), (200, Some(false), Some("USD")));
    let set = async |v: Value| m.send(None, "POST", "/api/v1/manage/power", v).await;
    assert_eq!((set(json!({ "price": 0.3, "currency": "CHF" })).await.1["price"].as_f64(), set(json!({ "currency": "x" })).await.0, set(json!({})).await.0), (Some(0.3), 400, 400));
}
