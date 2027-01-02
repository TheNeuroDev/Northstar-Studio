//! Northstar's engine room. Today it is the front door: every request comes in here. It checks who is asking, serves the page
//! and the pictures itself, and passes the rest on to the gateway it replaces part by part (desktop\gateway.ps1).
//!
//!   northstar serve --root C:\Northstar\Engine               on 127.0.0.1:1240, with the gateway behind it on 1241
//!   northstar serve --root ... --port 1250 --beside 1240     a test copy: in front of a gateway that already runs
//!   northstar install [--plan] --root ...                unpacks Northstar's own files, which the program carries, into that folder,
//!                                                        and removes what an older version left and this one no longer has
//!   northstar window --root ... [--port 1240]         Northstar's own window (Windows): the page and nothing of a browser around it.
//!                                                        With "shell": "new" in config\engine-room.json the front door answers, at
//!                                                        this computer, only this window
//!   northstar version
//! Ends with 75 when it could not start: gateway.ps1 then runs without it, as before.
mod access;
mod files;
mod gateway;
mod install;
mod log;
mod page;
mod pass;
mod platform;
mod settings;
mod shell;

use access::{Ask, Caller};
use axum::{Router, body::Body, extract::{ConnectInfo, Request, State, connect_info::Connected}, http::{HeaderValue, Method, Response, StatusCode, header}, serve::{IncomingStream, Listener}};
use http_body_util::BodyExt;
use hyper::body::Body as _;
use hyper_util::{client::legacy::{Client, connect::HttpConnector}, rt::TokioExecutor};
use std::{net::{Ipv4Addr, Ipv6Addr, SocketAddr}, path::PathBuf, process::ExitCode, sync::Arc, time::{Duration, Instant}};
use tokio::{net::{TcpListener, TcpStream}, sync::OnceCell};

const COULD_NOT_START: u8 = 75;
const SPARE: u64 = 1024 * 1024;
const VERSION: &str = env!("CARGO_PKG_VERSION");
const COMMIT: &str = env!("NORTHSTAR_COMMIT");

pub struct Door {
    settings: settings::Settings,
    page: page::Page,
    client: Client<HttpConnector, Body>,
    /// The gateway behind this door, as 127.0.0.1:1241.
    upstream: String,
    /// Made at each start. The gateway takes what this door says about a caller only together with it.
    key: String,
    /// Made at each start, and written to secrets\shell-key.txt while the window rule is on: Northstar's own window shows it once.
    shell_key: String,
    /// What the window gets for its key and sends from then on. Never on disk, and no script in a page can read it.
    window_cookie: String,
    shell_key_out: std::sync::atomic::AtomicBool,
    asked_owner: std::sync::Mutex<Instant>,
}
pub fn sha256_hex(b: &[u8]) -> String { use sha2::Digest; sha2::Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect() }

/// One connection. Who opened it is found out once: it can't change hands.
#[derive(Clone)]
struct Conn { ends: platform::Ends, who: Arc<OnceCell<platform::Trace>> }
/// Sends every piece at once: a chat answer comes in small ones.
struct AtOnce(TcpListener);
impl Listener for AtOnce {
    type Io = TcpStream;
    type Addr = SocketAddr;
    async fn accept(&mut self) -> (TcpStream, SocketAddr) { let (s, a) = Listener::accept(&mut self.0).await; let _ = s.set_nodelay(true); (s, a) }
    fn local_addr(&self) -> std::io::Result<SocketAddr> { self.0.local_addr() }
}
impl Connected<IncomingStream<'_, AtOnce>> for Conn {
    fn connect_info(s: IncomingStream<'_, AtOnce>) -> Self {
        let caller = *s.remote_addr();
        let here = s.io().local_addr().unwrap_or(caller);
        Conn { ends: platform::Ends { here, caller }, who: Arc::default() }
    }
}

async fn enter(State(door): State<Arc<Door>>, ConnectInfo(conn): ConnectInfo<Conn>, req: Request) -> Response<Body> {
    let mut r = handle(&door, &conn, req).await;
    let h = r.headers_mut();
    // No other site may show these pages in a frame (a hidden Delete), and links out carry no address of this computer.
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("SAMEORIGIN"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("same-origin"));
    r
}
async fn handle(door: &Arc<Door>, conn: &Conn, req: Request) -> Response<Body> {
    let trace = conn.who.get_or_init(|| { let e = conn.ends; async move { tokio::task::spawn_blocking(move || platform::trace(e)).await.unwrap_or(platform::Trace::NoOne) } }).await.clone();
    let rules = door.settings.rules();
    if trace == platform::Trace::Tailscale || req.headers().contains_key("tailscale-user-login") { door.owner_again(Duration::from_secs(600)); }
    let (method, path) = (req.method().clone(), req.uri().path().to_string());
    let headers = req.headers();
    let h = |n: &str| headers.get(n).and_then(|v| v.to_str().ok());
    let ask = Ask { method: method.as_str(), path: &path, host: h("host").unwrap_or_default(), origin: headers.get("origin").map(|v| v.to_str().unwrap_or("?")), authorization: h("authorization"), forwarded_for: h("x-forwarded-for"), login: h("tailscale-user-login"), site: h("sec-fetch-site"), mode: h("sec-fetch-mode"), dest: h("sec-fetch-dest") };
    let said = access::decide(&ask, &trace, &rules, |ip| door.settings.is_here(ip));
    let who = match said {
        Ok(w) => w,
        Err(e) => {
            log::line(&format!("refused {method} {path}: {}", e.why));
            if trace == platform::Trace::Tailscale { door.owner_again(Duration::from_secs(30)); } // signed in with another account since?
            finish(req.into_body()).await;
            return files::problem(e.code, &e.say);
        }
    };
    if rules.window_only { door.shell_key_out(); }
    let shown = h(access::WINDOW_KEY).is_some_and(|k| access::same(k, &door.shell_key));
    let welcome = match access::window(&ask, &who, &trace, &rules, shown, access::has_cookie(h("cookie"), &door.window_cookie), |ip| door.settings.is_here(ip)) {
        access::Window::Pass => false,
        access::Window::Welcome => true,
        access::Window::Refuse => {
            log::line(&format!("refused {method} {path}: not Northstar's own window"));
            let page = method == Method::GET && (ask.dest == Some("document") || ask.mode == Some("navigate") || h("accept").is_some_and(|a| a.contains("text/html")));
            return if page { not_the_window() } else { files::problem(403, access::WINDOW_ONLY) };
        }
    };
    let mut req = req;
    mine_alone(req.headers_mut());
    let mut r = answer(door, &who, &rules, &method, &path, req).await;
    // For this start only, for this address only, and out of every script's reach. It is gone when the window's engine ends.
    if welcome && let Ok(v) = HeaderValue::from_str(&format!("{}={}; Path=/; HttpOnly; SameSite=Strict", access::WINDOW_COOKIE, door.window_cookie)) { r.headers_mut().append(header::SET_COOKIE, v); }
    r
}
async fn answer(door: &Arc<Door>, who: &Caller, rules: &access::Rules, method: &Method, path: &str, req: Request) -> Response<Body> {
    if path.starts_with("/api/v1/") { return own(door, method, path); }
    if path == "/gw/whoami" { return whoami(who, rules); }
    if let Some(r) = page::serve(door, method, path, req.uri().query(), req.headers()).await { return r; }
    if let Some(r) = page::made(door, method, path, req.headers()).await { return r; }
    door.pass(req, who).await
}
/// The window's key and its cookie are between the window and this door: nothing behind the door gets them.
fn mine_alone(h: &mut axum::http::HeaderMap) {
    h.remove(access::WINDOW_KEY);
    let Some(all) = h.get(header::COOKIE).and_then(|c| c.to_str().ok()) else { return };
    if !all.contains(access::WINDOW_COOKIE) { return; }
    match access::other_cookies(all).and_then(|rest| HeaderValue::from_str(&rest).ok()) { Some(v) => { h.insert(header::COOKIE, v); } None => { h.remove(header::COOKIE); } }
}
/// What a browser at this computer gets while the window rule is on: one calm page, and nothing of Northstar.
fn not_the_window() -> Response<Body> {
    const PAGE: &str = "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Northstar</title><style>html{background:#07080d;color:#e8e9f0;font:16px/1.5 system-ui,sans-serif}body{margin:0;min-height:100vh;display:grid;place-items:center}p{margin:0;padding:24px;text-align:center}</style><p>Northstar runs in its own window.</p></html>";
    files::answer(StatusCode::FORBIDDEN, &[(header::CONTENT_TYPE, "text/html; charset=utf-8"), (header::CACHE_CONTROL, "no-store"), (header::X_CONTENT_TYPE_OPTIONS, "nosniff"), (header::CONTENT_SECURITY_POLICY, "default-src 'none'; style-src 'unsafe-inline'")], PAGE)
}
/// Takes in what a refused caller is still sending, at most 1 MB and one second. Closing the connection on it instead makes
/// Windows throw away the refusal too: the caller then sees a broken connection and no reason.
async fn finish(mut body: Body) {
    if body.size_hint().lower() > SPARE { return; }
    let _ = tokio::time::timeout(Duration::from_secs(1), async { let mut n = 0; while let Some(Ok(f)) = body.frame().await { n += f.data_ref().map_or(0, |d| d.len() as u64); if n > SPARE { break; } } }).await;
}
fn json(v: &serde_json::Value) -> Response<Body> { files::answer(StatusCode::OK, &[(header::CONTENT_TYPE, "application/json; charset=utf-8"), (header::CACHE_CONTROL, "no-store"), (header::X_CONTENT_TYPE_OPTIONS, "nosniff")], v.to_string()) }
/// The new addresses. Those of a paired helper (1.1) are 404 for everyone until then.
fn own(_: &Door, method: &Method, path: &str) -> Response<Body> {
    match (method.as_str(), path) {
        ("GET", "/api/v1/version") => json(&serde_json::json!({ "version": VERSION, "commit": COMMIT })),
        _ => files::problem(404, "not found"),
    }
}
/// Who this device is to Northstar: what to put in allowedTailnetUsers.
fn whoami(who: &Caller, r: &access::Rules) -> Response<Body> {
    let login = if let Caller::Tailnet { login } = who { login.as_str() } else { "" };
    json(&serde_json::json!({ "who": who.word(), "login": login, "owner": r.tailnet_owner, "isOwner": !login.is_empty() && login == r.tailnet_owner, "limited": !r.tailnet_allowed.iter().any(|a| a == "*"), "allowed": r.tailnet_allowed }))
}
impl Door {
    /// Writes the window's key where the window finds it, once. Only a program that runs as the owner can read that folder.
    fn shell_key_out(&self) {
        use std::sync::atomic::Ordering::SeqCst;
        if self.shell_key_out.swap(true, SeqCst) { return; }
        let secrets = self.settings.root.join("secrets");
        if let Err(e) = std::fs::create_dir_all(&secrets).and_then(|()| std::fs::write(secrets.join("shell-key.txt"), &self.shell_key)) { self.shell_key_out.store(false, SeqCst); log::line(&format!("secrets\\shell-key.txt: {e}")); }
    }
    /// Looks again, in the background, which Tailscale account this computer uses, if the last look is older than that.
    fn owner_again(self: &Arc<Self>, age: Duration) {
        let Ok(mut at) = self.asked_owner.lock() else { return };
        if at.elapsed() < age { return; }
        *at = Instant::now();
        let d = self.clone();
        tokio::spawn(async move { settings::refresh_owner(&d.settings).await; });
    }
}

struct Args { root: PathBuf, port: u16, beside: Option<u16>, parent: Option<u32> }
fn args() -> Result<Args, String> {
    let mut a = std::env::args().skip(1);
    match a.next().as_deref() { Some("serve") => {} Some("version") => return Err(format!("northstar {VERSION} ({COMMIT})")), _ => return Err("usage: northstar serve --root <Northstar's Engine folder> [--port 1240] [--beside <port of a gateway that runs>] [--parent <process>]\n       northstar install [--plan] --root <Northstar's Engine folder>\n       northstar window --root <Northstar's Engine folder> [--port 1240]\n       northstar version".into()) }
    let (mut root, mut port, mut beside, mut parent) = (None, 1240, None, None);
    while let Some(k) = a.next() {
        let v = a.next().ok_or_else(|| format!("{k} needs a value"))?;
        let bad = |_| format!("{k}: {v} is not a number");
        match k.as_str() { "--root" => root = Some(PathBuf::from(&v)), "--port" => port = v.parse().map_err(bad)?, "--beside" => beside = Some(v.parse().map_err(bad)?), "--parent" => parent = Some(v.parse().map_err(bad)?), _ => return Err(format!("{k} is not known")) }
    }
    Ok(Args { root: root.ok_or("--root is missing")?, port, beside, parent })
}

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("install") { return install::command(); }
    if std::env::args().nth(1).as_deref() == Some("window") { return shell::command(); }
    let a = match args() { Ok(a) => a, Err(m) => { println!("{m}"); return if m.starts_with("northstar ") { ExitCode::SUCCESS } else { ExitCode::from(2) }; } };
    log::start(&a.root);
    let Ok(rt) = tokio::runtime::Builder::new_multi_thread().worker_threads(2).max_blocking_threads(32).enable_all().build() else { return ExitCode::from(COULD_NOT_START) };
    match rt.block_on(run(a)) { Ok(()) => ExitCode::SUCCESS, Err(m) => { log::line(&format!("could not start: {m}")); println!("{m}"); ExitCode::from(COULD_NOT_START) } }
}
/// The gateway behind this door gets the next port, or one near 1241 when another program has that. Never one of those that
/// the system hands out for outgoing connections (49152 and up): asking whether the gateway is up yet could then take the
/// very port that it is about to listen on.
async fn port_behind(port: u16) -> Option<u16> {
    for p in port.checked_add(1).into_iter().chain(1241..1441).filter(|p| *p < 49152 && *p != port) { if TcpListener::bind((Ipv4Addr::LOCALHOST, p)).await.is_ok() { return Some(p); } }
    None
}
async fn run(a: Args) -> Result<(), String> {
    if !a.root.join("web").join("index.html").is_file() { return Err(format!("{} is not Northstar's Engine folder", a.root.display())); }
    // Port 0: any free one (the tests).
    let mut v4 = TcpListener::bind((Ipv4Addr::LOCALHOST, a.port)).await;
    for _ in 0..12 { if v4.is_ok() { break; } tokio::time::sleep(Duration::from_millis(250)).await; v4 = TcpListener::bind((Ipv4Addr::LOCALHOST, a.port)).await; } // the last one may still be closing
    let v4 = v4.map_err(|e| format!("port {}: {e}", a.port))?;
    let port = v4.local_addr().map_err(|e| e.to_string())?.port();
    let v6 = TcpListener::bind((Ipv6Addr::LOCALHOST, port)).await.ok(); // localhost can mean this one: without it Windows waits first
    let behind = match a.beside { Some(p) => p, None => port_behind(port).await.ok_or("no free port for the gateway")? };
    let fresh = || { let mut raw = [0u8; 32]; getrandom::fill(&mut raw).map(|()| sha256_hex(&raw)).map_err(|e| e.to_string()) };
    let (key, shell_key, window_cookie) = (fresh()?, fresh()?, fresh()?);
    if a.beside.is_some() { // the gateway this program starts gets the key from it directly; one that runs already looks here
        let secrets = a.root.join("secrets");
        std::fs::create_dir_all(&secrets).and_then(|()| std::fs::write(secrets.join("door-key.txt"), &key)).map_err(|e| format!("secrets\\door-key.txt: {e}"))?;
    }
    let mut http = HttpConnector::new();
    http.set_nodelay(true);
    http.set_connect_timeout(Some(Duration::from_secs(3)));
    let door = Arc::new(Door {
        settings: settings::Settings::new(a.root), page: page::Page::default(),
        client: Client::builder(TokioExecutor::new()).pool_idle_timeout(Duration::from_secs(20)).build(http),
        upstream: SocketAddr::from((Ipv4Addr::LOCALHOST, behind)).to_string(), key, shell_key, window_cookie, shell_key_out: false.into(), asked_owner: std::sync::Mutex::new(Instant::now()),
    });
    if door.settings.rules().window_only { door.shell_key_out(); }
    settings::refresh_owner(&door.settings).await; // before the first request
    log::line(&format!("front door {VERSION} ({COMMIT}) on {port}, gateway on {behind}"));
    let app = Router::new().fallback(enter).with_state(door.clone());
    // Until the gateway answers, a page that is opened waits for it instead of showing an error.
    if a.beside.is_none() {
        let (tx, rx) = tokio::sync::oneshot::channel();
        tokio::spawn(gateway::keep(door, behind, tx));
        if !rx.await.unwrap_or(false) { return Err("the gateway did not come up behind the front door".into()); }
    }
    for l in [Some(v4), v6].into_iter().flatten() {
        let app = app.clone();
        tokio::spawn(async move { let _ = axum::serve(AtOnce(l), app.into_make_service_with_connect_info::<Conn>()).await; });
    }
    let gone = async { match a.parent { Some(p) => { let _ = tokio::task::spawn_blocking(move || platform::wait_for_end(p)).await; } None => std::future::pending().await } };
    let stop = async { let _ = tokio::signal::ctrl_c().await; };
    println!("listening on {port}");
    tokio::select! { () = gone => log::line("what started it has ended: ending too"), () = stop => {} }
    Ok(())
}
