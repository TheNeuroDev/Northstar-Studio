//! Northstar's engine room. Today it is the front door: every request comes in here. It checks who is asking, serves the page
//! and the pictures itself, and passes the rest on to the gateway it replaces part by part (desktop\gateway.ps1).
//!
//!   northstar serve --root C:\Northstar\Engine               on 127.0.0.1:1240, with the gateway behind it on 1241
//!   northstar serve --root ... --port 1250 --beside 1240     a test copy: in front of a gateway that already runs
//!                   ... --data <folder>                      with a store and lists of its own (data import --copy-to made it)
//!                   ... --engines new                        and engines of its own: only while the other gateway has none loaded
//!                   ... --downloads new                      and its own way to fetch models, into the real folders
//!   northstar data check --root ...                      looks over the store of chats, memory, settings and the gallery's list
//!   northstar data old-files --root ...                  before the way back: a full copy, then both sides get what the other has.
//!                                                        1: not all of it could be written now. 3: the store can't be used
//!   northstar data import [--trial] --root ...           moves them into the store, or only tries it, with a report
//!   northstar update --root ...                          puts a new version of itself in place (manage\renew.rs). Started by itself
//!   northstar data locks --root ...                      what opens the store on this computer by itself, also while Northstar runs
//!   northstar data recovery-code --root ...              makes the code for paper that opens the store, or a copy of it, when this computer can't any more
//!   northstar data recover --root ...                    opens it with that code: on another computer, or after Windows was reset
//!   northstar data take-out <file> <to> --root ...       a readable copy of a sealed file beside the database (unreadable\..., attachments\...)
//!   northstar login off --root ...                       turns the sign-in off for whoever can't sign in any more, while Northstar is stopped
//!   northstar version
//! Ends with 75 when it could not start: gateway.ps1 then runs without it, as before.
mod access;
mod data;
mod engines;
mod fetch;
mod files;
mod gateway;
mod live;
mod log;
mod login;
mod manage;
mod models;
mod network;
mod page;
mod pass;
mod platform;
mod seal;
mod settings;
mod told;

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
    settings: Arc<settings::Settings>,
    page: page::Page,
    client: Client<HttpConnector, Body>,
    /// The gateway behind this door, as 127.0.0.1:1241.
    upstream: String,
    /// Made at each start. The gateway takes what this door says about a caller only together with it.
    key: String,
    asked_owner: std::sync::Mutex<Instant>,
    /// The store, when chats, memory and the gallery's list come from it. None: the old gateway answers for them.
    data: Option<Arc<data::Data>>,
    login: Arc<login::Login>,
    /// The store was wanted, whether it could be opened or not. With the sign-in on nobody answers from the old files in its place.
    wanted: bool,
    /// A test copy beside another Northstar.
    copy: bool,
    /// The engines, when they are run here. None: the old gateway runs them.
    engines: Option<Arc<engines::Engines>>,
    inside: Option<engines::inside::Inside>,
    /// Fetches models, when that is done here. None: the old gateway does.
    fetch: Option<Arc<fetch::Fetch>>,
    /// Finds models, wherever they are fetched from here.
    finder: Option<Arc<models::find::Finder>>,
    /// What was read of the model files on this computer.
    shelf: models::files::Shelf,
    /// What changes by itself, for every open page.
    pub live: Arc<live::Live>,
    manage: manage::Manage,
}
pub fn sha256_hex(b: &[u8]) -> String { use sha2::Digest; sha2::Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect() }

/// One connection. Who opened it is found out once: it can't change hands.
#[derive(Clone)]
pub struct Conn { ends: platform::Ends, who: Arc<OnceCell<platform::Trace>> }
impl Conn { pub async fn trace(&self) -> platform::Trace { self.who.get_or_init(|| { let e = self.ends; async move { tokio::task::spawn_blocking(move || platform::trace(e)).await.unwrap_or(platform::Trace::NoOne) } }).await.clone() } }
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

/// Answers on these from now on.
pub fn listen(l: Vec<TcpListener>, app: Router) { for l in l { let app = app.clone(); tokio::spawn(async move { let _ = axum::serve(AtOnce(l), app.into_make_service_with_connect_info::<Conn>()).await; }); } }
pub async fn enter(State(door): State<Arc<Door>>, ConnectInfo(conn): ConnectInfo<Conn>, mut req: Request) -> Response<Body> {
    req.extensions_mut().insert(data::chats::Turn::next());
    let mut seat = login::Seat::default();
    let mut r = handle(&door, &conn, req, &mut seat).await;
    door.login.after(&mut r, seat);
    framed(r)
}
pub fn framed(mut r: Response<Body>) -> Response<Body> {
    let h = r.headers_mut();
    // No other site may show these pages in a frame (a hidden Delete), and links out carry no address of this computer.
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("SAMEORIGIN"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("same-origin"));
    if !h.contains_key(header::CONTENT_SECURITY_POLICY) && h.get(header::CONTENT_TYPE).and_then(|k| k.to_str().ok()).is_some_and(page::is_page) { h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(page::NO_PAGE)); }
    r
}
/// Who is this, and may they come in at all? Before anything else, and before the sign-in.
pub fn who(settings: &settings::Settings, trace: &platform::Trace, rules: &access::Rules, req: &Request) -> Result<Caller, access::Refused> {
    let headers = req.headers();
    let h = |n: &str| headers.get(n).and_then(|v| v.to_str().ok());
    let ask = Ask { method: req.method().as_str(), path: req.uri().path(), host: h("host").unwrap_or_default(), origin: headers.get("origin").map(|v| v.to_str().unwrap_or("?")), authorization: h("authorization"), forwarded_for: h("x-forwarded-for"), login: h("tailscale-user-login"), site: h("sec-fetch-site"), mode: h("sec-fetch-mode"), dest: h("sec-fetch-dest"), referer: h("referer"), agent: h("user-agent") };
    access::decide(&ask, trace, rules, |ip| settings.is_here(ip))
}
async fn handle(door: &Arc<Door>, conn: &Conn, mut req: Request, seat: &mut login::Seat) -> Response<Body> {
    let trace = conn.trace().await;
    let rules = door.settings.rules();
    if trace == platform::Trace::Tailscale || req.headers().contains_key("tailscale-user-login") { door.owner_again(Duration::from_secs(600)); }
    let (method, path) = (req.method().clone(), req.uri().path().to_string());
    let who = match who(&door.settings, &trace, &rules, &req) {
        Ok(w) => w,
        Err(e) => {
            log::line(&format!("refused {method} {path}: {}", e.why));
            if trace == platform::Trace::Tailscale { door.owner_again(Duration::from_secs(30)); } // signed in with another account since?
            finish(req.into_body()).await;
            return files::problem(e.code, &e.say);
        }
    };
    // The sign-in, when it is on: behind the rules above, before everything below.
    if door.copy && login::is_on(&door.settings.root) { return files::problem(423, login::NO_COPY); } // turned on meanwhile
    if login::mine(&path) { return login::serve(door, &who, &rules, req).await; }
    let mut path = path;
    if door.login.on() {
        // With the cookie: the page's word is worked out from it, before it is cut out of the request.
        let raw = if matches!(path.as_str(), "/" | "/index.html") { door.login.raw_of(req.headers()) } else { String::new() };
        match door.login.gate(&door.settings, &who, &rules, &method, &path, req.headers_mut()).await { Ok(mut s) => { if let Some(b) = s.browser.take() { req.extensions_mut().insert(b); } *seat = s; } Err(r) => { finish(req.into_body()).await; return r } }
        if let Ok(v) = HeaderValue::from_str(&raw) { req.headers_mut().insert(page::RAW_WORD, v); }
        if let Some(p) = seat.path.take() {
            let to = match req.uri().query() { Some(q) => format!("{p}?{q}"), None => p.clone() };
            let Ok(u) = to.parse() else { return files::problem(400, "not an address") };
            *req.uri_mut() = u;
            path = p;
        }
    } else if path == "/api/v1/live" { *seat = door.login.unseated(); }
    if let Caller::Tailnet { .. } = who { manage::remote::came(door, &who, req.headers()); }
    if door.data.is_none() && door.wanted && door.login.on() && data::routes::named(&path) {
        finish(req.into_body()).await;
        return files::answer(StatusCode::LOCKED, &[(header::CONTENT_TYPE, "application/json; charset=utf-8"), (header::CACHE_CONTROL, "no-store")], serde_json::json!({ "error": "Your chats, notes and the gallery can't be opened right now. Nothing is lost: they are still in Northstar's store.", "details": data::OFF.get() }).to_string());
    }
    let owner = who.owns(&rules);
    if !owner && access::owners_only(method.as_str(), &path) { finish(req.into_body()).await; return files::problem(403, "Only the owner of this PC can change settings, models and downloads."); }
    if !who.here() && path.eq_ignore_ascii_case("/gw/models/engine-delete") { finish(req.into_body()).await; return files::problem(403, "Engine files can only be deleted on the PC itself."); }
    if let Some(d) = data::routes::mine(door, &path) { return data::routes::serve(door, d, &who, req).await; }
    if let Some(f) = fetch::routes::mine(door, &path) { return fetch::routes::serve(door, f, owner, req).await; }
    if let Some((f, get)) = models::routes::mine(door, &path) { return models::routes::serve(f, get, req).await; }
    if models::files::mine(door, &path) { return models::files::serve(door, owner, req).await; }
    if let Some(e) = engines::routes::mine(door, &path) { return engines::routes::serve(door, e, &who, req).await; }
    if manage::mine(door, &path) { return manage::serve(door, &who, req).await; }
    if path.to_ascii_lowercase().starts_with("/gw/inside/") { return files::problem(404, "not found"); } // only this program itself says something there
    if path == "/api/v1/live" && method == Method::GET { return door.live.answer(req.headers(), (!owner).then(|| manage::clean::tops(door))); }
    if path == "/api/v1/network" { return network::serve(door, owner, req).await; }
    if path == "/api/v1/frame" && method == Method::POST {
        use http_body_util::Limited;
        return match Limited::new(req.into_body(), 4096).collect().await { Ok(b) => page::choose(door, &b.to_bytes()), Err(_) => files::problem(400, "use: new or old") };
    }
    if path.starts_with("/api/v1/") { return own(door, &method, &path); }
    if path == "/gw/whoami" { return whoami(&who, &rules); }
    if let Some(r) = page::serve(door, &method, &path, req.uri().query(), req.headers()).await { return r; }
    if let Some(r) = page::made(door, &method, &path, req.headers()).await { return r; }
    let was = if method == Method::POST { network::before(&door.settings.root, &path) } else { None };
    let r = door.pass(req, &who).await;
    if let Some(w) = was { network::after(&door.settings.root, w); }
    r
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
        ("GET", "/api/v1/health") => json(&serde_json::json!({ "ok": true, "locked": false })), // before a sign-in: login\page.rs
        ("GET", "/api/v1/version") => json(&serde_json::json!({ "version": VERSION, "commit": COMMIT, "store": data::OFF.get() })), // null, or why the store isn't used
        _ => files::problem(404, "not found"),
    }
}
/// Who this device is to Northstar: what to put in allowedTailnetUsers.
fn whoami(who: &Caller, r: &access::Rules) -> Response<Body> {
    let login = if let Caller::Tailnet { login } = who { login.as_str() } else { "" };
    json(&serde_json::json!({ "who": who.word(), "login": login, "owner": r.tailnet_owner, "isOwner": !login.is_empty() && login == r.tailnet_owner, "limited": !r.tailnet_allowed.iter().any(|a| a == "*"), "allowed": r.tailnet_allowed }))
}
impl Door {
    /// Looks again, in the background, which Tailscale account this computer uses, if the last look is older than that.
    fn owner_again(self: &Arc<Self>, age: Duration) {
        let Ok(mut at) = self.asked_owner.lock() else { return };
        if at.elapsed() < age { return; }
        *at = Instant::now();
        let d = self.clone();
        tokio::spawn(async move { settings::refresh_owner(&d.settings).await; });
    }
}

struct Args { root: PathBuf, port: u16, beside: Option<u16>, parent: Option<u32>, data: Option<PathBuf>, engines: bool, downloads: bool }
fn args() -> Result<Args, String> {
    let mut a = std::env::args().skip(1);
    match a.next().as_deref() { Some("serve") => {} Some("version") => return Err(format!("northstar {VERSION} ({COMMIT})")), _ => return Err("usage: northstar serve --root <Northstar's Engine folder> [--port 1240] [--beside <port of a gateway that runs> [--data <folder of a test copy>]] [--parent <process>]\n       northstar version".into()) }
    let (mut root, mut port, mut beside, mut parent, mut data, mut engines, mut downloads) = (None, 1240, None, None, None, false, false);
    while let Some(k) = a.next() {
        let v = a.next().ok_or_else(|| format!("{k} needs a value"))?;
        let bad = |_| format!("{k}: {v} is not a number");
        match k.as_str() { "--root" => root = Some(PathBuf::from(&v)), "--data" => data = Some(PathBuf::from(&v)), "--engines" => engines = v == "new", "--downloads" => downloads = v == "new", "--port" => port = v.parse().map_err(bad)?, "--beside" => beside = Some(v.parse().map_err(bad)?), "--parent" => parent = Some(v.parse().map_err(bad)?), _ => return Err(format!("{k} is not known")) }
    }
    Ok(Args { root: root.ok_or("--root is missing")?, port, beside, parent, data, engines, downloads })
}

enum Do { Check, Old, Import(bool), Copy(PathBuf), Code, Recover, Locks, Out(String, PathBuf) }
/// `northstar data ...`: for a person or a script.
fn data_command() -> ExitCode {
    let mut a: Vec<String> = std::env::args().skip(2).collect();
    let root = a.iter().position(|x| x == "--root").and_then(|i| { a.remove(i); (i < a.len()).then(|| a.remove(i)) });
    let (Some(root), Some(what)) = (root, match a.iter().map(String::as_str).collect::<Vec<_>>()[..] { ["check"] => Some(Do::Check), ["old-files"] => Some(Do::Old), ["import"] => Some(Do::Import(false)), ["import", "--trial"] => Some(Do::Import(true)), ["import", "--copy-to", to] => Some(Do::Copy(to.into())), ["recovery-code"] => Some(Do::Code), ["recover"] => Some(Do::Recover), ["locks"] => Some(Do::Locks), ["take-out", file, to] => Some(Do::Out(file.replace('\\', "/"), to.into())), _ => None }) else { println!("usage: northstar data check | old-files --root <Northstar's Engine folder>\n       northstar data import [--trial | --copy-to <new folder>] --root <Northstar's Engine folder>\n       northstar data locks | recovery-code | recover | take-out <file> <to> --root <Northstar's Engine folder>"); return ExitCode::from(2) };
    let settings = settings::Settings::new(root.into());
    // The old gateway looks at the same paths.json, so a slip in it is mended before it takes over.
    let mended = if matches!(what, Do::Old) { settings.mend_paths() } else { Ok(None) };
    let places = match mended.and_then(|m| { if let Some(m) = m { println!("{m}"); } settings.places() }) { Ok(p) => p, Err(e) => { println!("{e}"); return ExitCode::from(1) } };
    let r = match what {
        Do::Import(trial) => data::import::run(places, trial),
        Do::Copy(to) => data::import::copy_to(places, &to),
        Do::Old => { let (text, back) = data::import::way_back(places); println!("{text}"); return ExitCode::from(match back { data::import::Back::Current => 0, data::import::Back::Owed => 1, data::import::Back::NoStore => 3 }); }
        Do::Locks => locks(&places).map(|t| (t.trim_end().to_string(), true)),
        Do::Code => recovery_code(&places),
        Do::Recover => recover(&places),
        Do::Out(file, to) => data::Data::open(places).and_then(|d| { let b = d.take_out(&file)?; data::at(&to, std::fs::File::create_new(&to).and_then(|mut f| std::io::Write::write_all(&mut f, &b)))?; Ok((format!("A readable copy is in {}.", to.display()), true)) }),
        Do::Check => data::Data::open(places).and_then(|d| { let lost = d.read_settings(false)?; d.back_up()?; d.upkeep(true)?; Ok((format!("{:#}\n{}{}", d.counts()?, locks(&d.places)?, lost.iter().map(|f| format!("config\\{f} can't be read\n")).collect::<String>()), true)) }),
    };
    match r { Ok((text, ok)) => { println!("{text}"); ExitCode::from(u8::from(!ok)) } Err(e) => { println!("{e}"); ExitCode::from(1) } }
}
/// What a person types, never an argument: other programs can read those. None: there is nobody there.
fn typed(ask: &str) -> Option<String> {
    println!("{ask}");
    let mut t = String::new();
    std::io::stdin().read_line(&mut t).ok().filter(|n| *n > 0).map(|_| t.trim().to_string())
}
/// Three tries. None: nobody typed anything any more.
fn tries(ask: &str, mut right: impl FnMut(&str) -> data::Res<bool>) -> data::Res<bool> {
    for i in 0..3 {
        let Some(t) = typed(ask) else { return Ok(false) };
        match right(&t) { Ok(true) => return Ok(true), Ok(false) => println!("That code doesn't open this store."), Err(e) if i < 2 => println!("{e}"), Err(e) => return Err(e) }
    }
    Ok(false)
}
fn locks(p: &data::Places) -> data::Res<String> { Ok(data::key::ways(p)?.iter().map(|(k, o)| format!("opens with {k}: {o}\n")).collect()) }
fn recovery_code(p: &data::Places) -> data::Res<(String, bool)> {
    if data::key::recovery(p)? == "none" && !p.data.join("northstar.db").exists() { return Err(data::Fault("Your data has not been moved into the store yet (northstar data import).".into())); }
    let code = data::key::new_code(p)?;
    println!("Your recovery code:\n\n    {code}\n\nWrite it on paper, and keep it away from this computer. Together with the folder\n{} it opens your chats when Windows was reset, or on another computer. The paper alone opens\nnothing: keep a copy of that folder on another disk (made while Northstar is stopped, without the folder \"before\" in it,\nwhich anyone can read). Each computer has a code of its own: write its name on the paper too. Without the code, and without\nthis Windows account, nobody can open your chats again, and nobody can help. It is shown only now.\n", p.data.display());
    let ok = tries("Type it here from your paper, to check it:", |t| data::key::confirm(p, t))?;
    Ok((if ok { "Right. This code counts from now on. An older one no longer opens the store on this computer, but it still\nopens copies of the folder that were made before now. So make a new copy first, then throw the old paper away.".into() } else { "It was not checked. It counts, but so does the one before it, if there was one. Run this again when you have pen and paper.".into() }, ok))
}
fn recover(p: &data::Places) -> data::Res<(String, bool)> {
    let ok = tries("Your recovery code:", |t| data::key::recover(p, t))?;
    Ok((if ok { "The store opens on this computer from now on. The code still counts.".into() } else { "The store stays closed. Nothing was changed.".into() }, ok))
}

fn login_command() -> ExitCode {
    match std::env::args().skip(2).collect::<Vec<_>>().iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["off", "--root", root] if std::path::Path::new(root).is_dir() => match login::off_command(root.as_ref()) { Ok(t) => { println!("{t}"); ExitCode::SUCCESS } Err(t) => { println!("{t}"); ExitCode::from(1) } },
        _ => { println!("usage: northstar login off --root <Northstar's Engine folder>"); ExitCode::from(2) }
    }
}
fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("data") { return data_command(); }
    if std::env::args().nth(1).as_deref() == Some("login") { return login_command(); }
    if std::env::args().nth(1).as_deref() == Some("update") { return manage::renew::command(); }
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
/// The store, when it is in use: always in a test copy that has one, else when config\engine-room.json says so. If it can't be used the
/// old gateway answers as before. Its files are current, so nothing is missing. But never while the sign-in is on (`login`): those files
/// lie there readable, and whoever locked the door expects that nobody goes round it.
fn wanted(a: &Args, s: &settings::Settings) -> bool { a.data.is_none() && a.beside.is_none() && s.config("engine-room.json").get("data").and_then(serde_json::Value::as_str) == Some("new") }
/// The store, when only a password opens it.
fn closed(a: &Args, s: &settings::Settings) -> Option<data::Places> {
    let p = match &a.data { Some(to) if a.beside.is_some() => s.places().ok()?.copy(to), None if wanted(a, s) => s.places().ok()?, _ => return None };
    data::key::closed(&p).ok()?.then_some(p)
}
/// `key`: from the password, when it was asked for.
fn store(a: &Args, s: &settings::Settings, key: Option<data::key::Key>, login: bool) -> Result<Option<Arc<data::Data>>, String> {
    let open = |p: data::Places| data::Data::open_with(p, key).and_then(|d| { if a.data.is_none() { d.read_settings(true)?; if !data::import::done(&d)? { return Err(data::Fault("your data has not been moved into the store yet (northstar data import)".into())); } } d.begin()?; Ok(Arc::new(d)) });
    let wanted = wanted(a, s);
    if !wanted && (a.data.is_none() || a.beside.is_none()) { return Ok(None); }
    let no = |e: &dyn std::fmt::Display| { let _ = data::OFF.set(e.to_string()); log::line(&format!("the store can't be used, so {}: {e}", if login { "your data stays closed, because the sign-in is on" } else { "the old gateway answers for your data" })); Ok(None) };
    let mended = if wanted { match s.mend_paths() { Ok(m) => m, Err(e) => return no(&e) } } else { None };
    let places = match s.places() { Ok(p) => p, Err(e) => return if wanted { no(&e) } else { Err(e) } };
    if wanted && !places.data.join("northstar.db").exists() && !places.data.join("backups").exists() { return no(&"your data has not been moved into the store yet (northstar data import)"); }
    let known = platform::sign_ins(); // before the try: a sign-in that comes in the middle of it is a new one
    match &a.data {
        Some(to) => { log::line(&format!("a test copy with its own data in {}", to.display())); open(places.copy(to)).map(Some).map_err(|e| e.0) }
        None => match open(places) {
            Ok(d) => { log::line("chats, memory and the gallery's list come from the store"); if let Some(m) = mended { d.notice(m); } Ok(Some(d)) }
            Err(e) => { if data::key::is_locked(&e) { tokio::spawn(after_sign_in(s.root.clone(), known)); } no(&e) }
        },
    }
}
/// Whether one of these sign-ins is new since Northstar started again for one. They are written down first: what can't be written down
/// is no reason to start again, or it would never end.
fn new_sign_in(mark: &std::path::Path, now: &[i64]) -> bool {
    let before = std::fs::read_to_string(mark).unwrap_or_default();
    now.iter().any(|i| !before.lines().any(|b| b == i.to_string())) && std::fs::write(mark, now.iter().map(|i| format!("{i}\n")).collect::<String>()).is_ok()
}
/// The key is with Windows' own keeping only, and nobody has signed in yet. A program that was started before can't open it even
/// afterwards, so Northstar's task has to start once more. Once for each time that this account signs in, also for one that came while the task
/// was still loading, and never twice for the same: if it is locked all the same, starting again helps nothing.
async fn after_sign_in(root: PathBuf, known: Vec<i64>) {
    let look = || async { tokio::task::spawn_blocking(platform::sign_ins).await.unwrap_or_default() };
    let mark = root.join("logs").join("started-again-for.txt");
    if !new_sign_in(&mark, &known) {
        let mut now = known.clone();
        while !now.iter().any(|i| !known.contains(i)) { tokio::time::sleep(Duration::from_secs(5)).await; now = look().await; }
        new_sign_in(&mark, &now);
    }
    log::line("you have signed in: starting again, to open the store");
    if let Err(e) = gateway::start_again(&root) { log::line(&format!("Northstar could not start again: {e}")); }
}
/// Old files that could not be written at once, and once a day what is due.
async fn look_after(d: Arc<data::Data>) {
    let mut minutes = 0u32;
    loop {
        tokio::time::sleep(Duration::from_secs(60)).await;
        minutes += 1;
        let d = d.clone();
        let (day, first) = (minutes.is_multiple_of(1440), minutes == 1);
        if let Ok(Err(e)) = tokio::task::spawn_blocking(move || { if day { d.daily() } else { d.write_old() }?; if day || first { d.upkeep(!cfg!(windows) || !platform::sign_ins().is_empty()) } else { Ok(()) } }).await { log::line(&format!("the store: {e}")); }
    }
}
async fn ends_with(parent: Option<u32>) { match parent { Some(p) => { let _ = tokio::task::spawn_blocking(move || platform::wait_for_end(p)).await; } None => std::future::pending().await } }
type Room = (Arc<engines::Engines>, engines::inside::Inside, TcpListener, tokio::sync::mpsc::UnboundedReceiver<engines::Event>);
/// The engines, ready to be asked. Nothing is loaded yet.
async fn room(a: &Args, s: &settings::Settings, data: Arc<data::Data>, key: &str) -> Result<Room, String> {
    if a.beside.is_none() { let r = a.root.clone(); tokio::task::spawn_blocking(move || engines::old::clear(&r)).await.map_err(|e| e.to_string())??; }
    let (l, inside) = engines::inside::open(&a.root, a.beside.is_none(), key).await?;
    let cfg = s.config("northstar.json");
    let (card, watts, look) = tokio::task::spawn_blocking(move || {
        let nv = engines::card::Nvidia::open().map(Arc::new);
        let card = engines::card::find(nv.as_deref(), &cfg);
        let look = engines::card::look(&card, nv.clone());
        let watts = nv.filter(|_| card.vendor == engines::card::Vendor::Nvidia).map(|n| { let id = card.uuid.clone(); Arc::new(move || n.watts(&id)) as engines::power::Watts });
        (card, watts, look)
    }).await.map_err(|e| e.to_string())?;
    log::line(&format!("the engines run on {}", card.write()));
    let mut http = HttpConnector::new();
    http.set_nodelay(true);
    http.set_connect_timeout(Some(Duration::from_secs(3)));
    let http = Client::builder(TokioExecutor::new()).pool_max_idle_per_host(0).build(http); // a connection for each question: an engine may close one it has answered on just as the next question goes out, and what was asked can't be sent twice
    // A test copy leaves OpenCode alone: its settings are the live Northstar's.
    let open = if a.beside.is_none() { gateway::code_opener(a.root.clone(), inside.model(), inside.key.clone()) } else { None };
    let (e, heard) = engines::Engines::start(a.root.clone(), data, http, card, watts, open).map_err(|e| e.0)?;
    if let Some(l) = look { e.memory.set(l); }
    Ok((e, inside, l, heard))
}
/// What was made or went wrong goes to the old gateway: it sends the pings through ntfy, and ends Clip and 3D models. The devices that
/// signed up for notifications straight from Northstar get them from here.
async fn news(door: Arc<Door>, mut heard: tokio::sync::mpsc::UnboundedReceiver<engines::Event>) {
    while let Some(e) = heard.recv().await {
        match &e { engines::Event::Made(j) if !j.body.contains_key("agent") => manage::push::made(&door, j, None), engines::Event::Failed(j, why) if !j.body.contains_key("agent") => manage::push::made(&door, j, Some(why)), _ => {} }
        let (path, what) = match e {
            engines::Event::LetGo => ("/gw/inside/let-go", serde_json::json!({})),
            engines::Event::Made(j) | engines::Event::Failed(j, _) if j.body.contains_key("agent") => continue, // Code says so itself once the agent has carried on
            engines::Event::Made(j) => ("/gw/inside/notify", serde_json::json!({ "kind": j.kind, "made": j.made().len(), "of": j.made().first() })),
            engines::Event::Failed(j, why) => ("/gw/inside/notify", serde_json::json!({ "kind": j.kind, "why": why })),
        };
        let d = door.clone();
        tokio::spawn(async move { d.tell(path, &what).await; });
    }
}
type Fetcher = (Arc<fetch::Fetch>, tokio::sync::mpsc::UnboundedReceiver<fetch::News>);
fn fetcher(s: &settings::Settings, card: engines::card::Card, data: Arc<data::Data>, live: Arc<live::Live>) -> Result<Fetcher, String> {
    // The tests bring their own internet. A finished program never listens to this.
    let made_up = if cfg!(debug_assertions) { std::env::var("NORTHSTAR_TEST_SITE").ok() } else { None };
    let stall = s.config("northstar.json").get("downloadStallSec").and_then(serde_json::Value::as_f64).filter(|n| (1.0..=3600.0).contains(n)).unwrap_or(120.0);
    let net = Arc::new(fetch::net::Net::new(&s.root, data.clone(), made_up)?);
    net.allow_home(s.config("northstar.json").get("downloadAllowLan") == Some(&serde_json::Value::Bool(true)));
    log::line("models are fetched from here");
    Ok(fetch::Fetch::new(s.root.clone(), data, net, live, fetch::Pace::usual(Duration::from_secs_f64(stall)), Arc::new(move |root, d| models::carry_out(root, &card, d))))
}
/// A model came, or didn't: the old gateway reads its settings again and tells the phone.
async fn arrived(door: Arc<Door>, mut heard: tokio::sync::mpsc::UnboundedReceiver<fetch::News>) {
    while let Some(n) = heard.recv().await {
        door.shelf.changed();
        let (d, why) = match &n { fetch::News::Done(d) => (d, ""), fetch::News::Failed(d) => (d, d.why.as_str()) };
        manage::push::fetched(&door, &d.name, why);
        door.tell("/gw/inside/models", &serde_json::json!({ "name": d.name, "feature": d.feature, "use": d.used_by(), "why": why })).await;
    }
}
async fn run(a: Args) -> Result<(), String> {
    if !a.root.join("web").join("index.html").is_file() { return Err(format!("{} is not Northstar's Engine folder", a.root.display())); }
    // Port 0: any free one (the tests).
    let mut v4 = TcpListener::bind((Ipv4Addr::LOCALHOST, a.port)).await;
    for _ in 0..12 { if v4.is_ok() { break; } tokio::time::sleep(Duration::from_millis(250)).await; v4 = TcpListener::bind((Ipv4Addr::LOCALHOST, a.port)).await; } // the last one may still be closing
    let v4 = v4.map_err(|e| format!("port {}: {e}", a.port))?;
    let port = v4.local_addr().map_err(|e| e.to_string())?.port();
    let v6 = TcpListener::bind((Ipv6Addr::LOCALHOST, port)).await.ok(); // localhost can mean this one: without it Windows waits first
    let tested = cfg!(debug_assertions) && std::env::var_os("NORTHSTAR_TEST_BESIDE").is_some(); // the tests have no other way to stand in front of a made-up gateway
    if a.beside.is_some() && !tested && login::is_on(&a.root) { return Err(login::NO_COPY.into()); } // it would leave its key where every program of this account can read it
    let behind = match a.beside { Some(p) => p, None => port_behind(port).await.ok_or("no free port for the gateway")? };
    let mut raw = [0u8; 32];
    getrandom::fill(&mut raw).map_err(|e| e.to_string())?;
    let key = sha256_hex(&raw);
    if a.beside.is_some() { // the gateway this program starts gets the key from it directly; one that runs already looks here
        let secrets = a.root.join("secrets");
        std::fs::create_dir_all(&secrets).and_then(|()| std::fs::write(secrets.join("door-key.txt"), &key)).map_err(|e| format!("secrets\\door-key.txt: {e}"))?;
    }
    let mut http = HttpConnector::new();
    http.set_nodelay(true);
    http.set_connect_timeout(Some(Duration::from_secs(3)));
    let settings = Arc::new(settings::Settings::new(a.root.clone()));
    // Before any engine or anything else is used: what an update left half done. A test copy leaves that to the live Northstar.
    let mended = if a.beside.is_none() || cfg!(debug_assertions) { manage::renew::at_start(&a.root, port); let r = a.root.clone(); tokio::task::spawn_blocking(move || manage::updates::mend(&r)).await.ok().flatten() } else { None };
    let login = login::Login::open(&a.root, a.beside.is_none() || tested);
    let mut all: Vec<TcpListener> = [Some(v4), v6].into_iter().flatten().collect();
    let (mut room_before, mut key_typed) = (None, None);
    if let Some(p) = closed(&a, &settings) {
        let (r, typed) = login::wait::room(std::mem::take(&mut all), &login, settings.clone(), p);
        println!("listening on {port}");
        key_typed = tokio::select! { k = typed => Some(k.map_err(|_| "the sign-in page ended")?), () = ends_with(a.parent) => return Ok(()) };
        room_before = Some(r);
    }
    let wanted_here = wanted(&a, &settings);
    let data = store(&a, &settings, key_typed, login.on())?;
    let wanted = if a.beside.is_none() { settings.config("engine-room.json").get("engines").and_then(serde_json::Value::as_str) == Some("new") } else { a.engines };
    let room = match &data { Some(d) if wanted => match room(&a, &settings, d.clone(), &key).await { Ok(r) => Some(r), Err(e) => { log::line(&format!("the engines can't be run from here, so the old gateway runs them: {e}")); d.notice(format!("Northstar runs the AI engines the old way for now: {e}")); None } }, _ => None };
    // Without them the old gateway counts the cost itself, and goes on from what was measured here. A picture that was just being saved is finished.
    if let (None, Some(d)) = (&room, &data) {
        let d = d.clone();
        let _ = tokio::task::spawn_blocking(move || {
            if let Err(e) = d.pick_up_jobs(None) { log::line(&format!("the waiting list: {e}")); }
            if let Err(e) = d.write_ledger(&d.places.ledger()) { log::line(&format!("the cost history: {e}")); }
        }).await;
    }
    let (engines, inside, heard) = match room { Some((e, i, l, h)) => (Some(e), Some(i), Some((l, h))), None => (None, None, None) };
    network::settle(&settings.root);
    let live = live::Live::new();
    let wanted = if a.beside.is_none() { settings.config("engine-room.json").get("downloads").and_then(serde_json::Value::as_str) == Some("new") } else { a.downloads };
    let (fetch, ends) = match (&data, &engines) {
        (Some(d), Some(e)) if wanted => match fetcher(&settings, e.card.clone(), d.clone(), live.clone()) { Ok((f, ends)) => (Some(f), Some(ends)), Err(e) => { log::line(&format!("models can't be fetched from here, so the old gateway does it: {e}")); (None, None) } },
        _ => (None, None),
    };
    let finder = fetch.as_ref().zip(engines.as_ref()).map(|(f, e)| Arc::new(models::routes::finder(&settings.root, f.net.clone(), &e.card)));
    let door = Arc::new(Door {
        data, login, wanted: wanted_here, copy: a.beside.is_some() && !tested, engines, inside, fetch, finder, shelf: models::files::Shelf::default(), live, settings, page: page::Page::default(), manage: manage::Manage::default(),
        client: Client::builder(TokioExecutor::new()).pool_idle_timeout(Duration::from_secs(20)).build(http),
        upstream: SocketAddr::from((Ipv4Addr::LOCALHOST, behind)).to_string(), key, asked_owner: std::sync::Mutex::new(Instant::now()),
    });
    let _ = door.manage.port.set(port);
    manage::updates::begin(&door, mended);
    network::tell(&door);
    if let Some(d) = door.data.clone() { tokio::spawn(look_after(d)); }
    manage::begin(&door);
    if let (Some((l, h)), Some(e)) = (heard, door.engines.clone()) { engines::inside::serve(l, door.clone(), e); tokio::spawn(news(door.clone(), h)); }
    if manage::on(&door) { let d = door.clone(); let _ = tokio::task::spawn_blocking(move || { manage::moving::tidy(&d); manage::safe::tidy(&d); }).await; }
    manage::safe::begin(&door);
    let end = tokio_util::sync::CancellationToken::new();
    let fetching = door.fetch.clone().zip(ends).map(|(f, ends)| { tokio::spawn(arrived(door.clone(), ends)); tokio::spawn(f.run(end.clone())) });
    settings::refresh_owner(&door.settings).await; // before the first request
    tokio::spawn(told::tell(door.clone()));
    manage::remote::start(&door, port);
    log::line(&format!("front door {VERSION} ({COMMIT}) on {port}, gateway on {behind}"));
    let app = Router::new().fallback(enter).with_state(door.clone());
    // Until the gateway answers, a page that is opened waits for it instead of showing an error.
    if a.beside.is_none() {
        let (tx, rx) = tokio::sync::oneshot::channel();
        tokio::spawn(gateway::keep(door.clone(), behind, tx));
        if !rx.await.unwrap_or(false) { return Err("the gateway did not come up behind the front door".into()); }
    }
    if let Some(r) = &room_before { r.opened(door.clone()); } else { listen(all, app); }
    let gone = ends_with(a.parent);
    let stop = async { let _ = tokio::signal::ctrl_c().await; };
    if room_before.is_none() { println!("listening on {port}"); }
    tokio::select! { () = gone => log::line("what started it has ended: ending too"), () = stop => {} }
    end.cancel();
    if let Some(f) = fetching { let _ = f.await; }
    if let Some(e) = &door.engines { e.end().await; }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    #[test]
    fn it_starts_again_once_for_each_sign_in() {
        let d = std::env::temp_dir().join(format!("ns-signin-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (mark, new) = (d.join("for.txt"), super::new_sign_in);
        assert!(!new(&mark, &[]) && new(&mark, &[11]) && !new(&mark, &[11]), "one that came while the task was loading, once");
        assert!(new(&mark, &[11, 12]) && !new(&mark, &[12]) && !new(&mark, &[12, 11]) && new(&mark, &[1]));
        assert!(!new(&d, &[5]), "what can't be written down never counts, or it would start again for ever");
        std::fs::remove_dir_all(d).unwrap();
    }
}
