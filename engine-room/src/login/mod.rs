//! The sign-in: off until you turn it on. Then every device, this computer too, gets nothing but the sign-in page before it has shown a
//! password or a passkey. It stands behind access.rs (who may come in at all) and never in its place.
//!
//!   keep.rs      what is remembered, in the folder `secrets`
//!   password.rs  Argon2id, and how long to wait after wrong tries
//!   passkey.rs   WebAuthn
//!   settings.rs  turning it on and off, passkeys, devices: /api/v1/login/settings, the same as /api/v1/manage/login
//!   wait.rs      "Password locks files too": the start stops before the store until the password was typed
//!   page.rs      the page (web\login.html), whole in one answer
//!
//! While it is off a request costs one look at a flag. While it is on: the hash of its cookie, and a look at who is signed in.
//!
//! What comes in without a sign-in, because it is no person: Code's agent and Northstar's tools for it (their five addresses, access.rs), a
//! program with Voice Control's own key (three), and Northstar's own scripts on this computer, which read a key in `secrets`.
pub mod keep;
pub mod page;
pub mod passkey;
pub mod password;
mod settings;
pub mod wait;
#[cfg(test)]
mod tests;

use crate::{Door, access::{self, Caller}, data::{self, Data, Fault, Places, now}, files, log, settings::Settings};
use axum::{body::{Body, Bytes}, http::{HeaderMap, HeaderValue, Method, Request, Response, StatusCode, header}};
use http_body_util::{BodyExt, Limited};
use keep::{Device, Files, Keys, Tries};
use serde_json::{Value, json};
use std::{fs::File, path::Path, pin::Pin, sync::{Arc, Mutex, MutexGuard, atomic::{AtomicBool, Ordering::SeqCst}}, task::{Context, Poll}};
use tokio_util::sync::{CancellationToken, WaitForCancellationFutureOwned};

const HOUR: i64 = 3_600_000;
/// A device that is not used for so long has to sign in again.
const KEPT: i64 = 30 * 24 * HOUR;
const FRESH: i64 = 5 * 60_000; // how long a passkey may take to answer
const DEVICES: usize = 100;
const COOKIE: &str = "northstar-login";
const SAFE_COOKIE: &str = "__Host-northstar-login"; // over https: no other name and no unprotected page can set this one
pub const MARK: &str = "x-northstar-login"; // on every "sign in first": sign-in.js looks for it
const PROGRAM: &str = "x-northstar-program";

/// A plain sentence for the person, the code of the answer, and what the page needs besides.
pub struct No { code: u16, say: String, more: Value }
pub fn no(code: u16, say: impl Into<String>) -> No { No { code, say: say.into(), more: Value::Null } }
fn trouble(e: Fault) -> No { log::line(&format!("the sign-in: {e}")); No { code: if data::disk_is_full(&e) { 507 } else { 500 }, say: "Northstar could not save that. Nothing was changed.".into(), more: json!({ "details": e.0 }) } }
fn broke(e: String) -> No { trouble(Fault(e)) }
/// What goes back: the answer, and what happens to the cookie.
#[derive(Default)]
pub struct Said { value: Value, cookie: Option<String>, forget: bool }
impl From<Value> for Said { fn from(value: Value) -> Self { Said { value, ..Default::default() } } }

/// Which answer of a passkey is waited for. Each question is good for one answer.
#[derive(Clone, Debug, PartialEq, Eq)]
enum What { In, Again, New { user: Vec<u8> } }
struct Question { bytes: [u8; 32], what: What, name: String, who: String, at: i64 }

#[derive(Default)]
struct State { keys: Option<Keys>, /// login.json is there and can't be read: nobody comes in.
    broken: bool, devices: Vec<Device>, tries: Tries, asked: Vec<Question> }
pub struct Login {
    on: AtomicBool,
    files: Files,
    /// Held while this program runs: only one Northstar writes these files.
    mine: Mutex<Option<File>>,
    state: Mutex<State>,
    /// One change at a time, and one file at a time.
    changing: tokio::sync::Mutex<()>,
    writing: Mutex<()>,
    /// One password at a time: each costs 64 MB.
    one: tokio::sync::Semaphore,
    program: Mutex<Option<String>>,
    /// Ends the news that devices hear without a sign-in, once it is turned on.
    before: Mutex<CancellationToken>,
}
/// Who is asking, and from where. `cookies`: the hashes of what was brought along.
pub struct At<'a> { pub who: &'a Caller, pub host: String, pub origin: String, pub agent: String, cookies: Vec<(String, String)>, pub own: bool, pub data: Option<&'a Arc<Data>>, pub places: Option<Places> }
/// What the check found, for the answer: a cookie that is due again, and what ends a stream.
#[derive(Default)]
pub struct Seat { renew: Option<String>, end: Option<CancellationToken> }

/// A cookie counts only for the kind of caller that got it, and on the tailnet only for that account.
fn who_key(w: &Caller) -> String { if let Caller::Tailnet { login } = w { format!("tailnet {login}") } else { w.word().into() } }
/// At this computer, in the account that runs Northstar. Unknown: the tests on a system that can't tell.
pub fn here(w: &Caller) -> bool { matches!(w, Caller::Owner) || (cfg!(debug_assertions) && matches!(w, Caller::Unknown)) }
/// Here, or on a device with this computer's own Tailscale account.
fn own(w: &Caller, r: &access::Rules) -> bool { here(w) || matches!(w, Caller::Tailnet { login } if !login.is_empty() && *login == r.tailnet_owner) }
fn field<'a>(h: &'a HeaderMap, n: &str) -> &'a str { h.get(n).and_then(|v| v.to_str().ok()).unwrap_or_default() }
/// The sign-ins in the Cookie lines: (the word itself, its hash).
fn cookies(h: &HeaderMap) -> Vec<(String, String)> {
    let all = h.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';')).filter_map(|c| c.trim().split_once('='));
    all.filter(|(n, v)| (*n == COOKIE || *n == SAFE_COOKIE) && v.len() == 64).map(|(_, v)| (v.to_string(), crate::sha256_hex(v.as_bytes()))).take(4).collect()
}
/// The gateway behind this door and what it starts need no sign-in, so they don't see one.
fn strip(h: &mut HeaderMap) {
    if !h.contains_key(header::COOKIE) { return; }
    let kept: Vec<String> = h.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';')).map(str::trim).filter(|c| !c.is_empty() && !c.starts_with(COOKIE) && !c.starts_with(SAFE_COOKIE)).map(String::from).collect();
    h.remove(header::COOKIE);
    if let Ok(v) = HeaderValue::from_str(&kept.join("; ")) && !kept.is_empty() { h.insert(header::COOKIE, v); }
}
fn cookie(value: &str, https: bool, age: i64) -> String { format!("{}={value}; Path=/; Max-Age={age}; HttpOnly; SameSite=Strict{}", if https { SAFE_COOKIE } else { COOKIE }, if https { "; Secure" } else { "" }) }
fn random<const N: usize>() -> Result<[u8; N], No> { let mut b = [0u8; N]; getrandom::fill(&mut b).map_err(|e| broke(e.to_string()))?; Ok(b) }
pub fn put(v: &mut Value, k: &str, x: impl Into<Value>) { if let Some(o) = v.as_object_mut() { o.insert(k.into(), x.into()); } }
fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
fn seconds(ms: i64) -> String { let s = (ms + 999) / 1000; if s < 91 { format!("{s} second{}", if s == 1 { "" } else { "s" }) } else { format!("{} minutes", (s + 59) / 60) } }
/// "iPhone, Safari": enough to tell your devices apart.
fn device_name(agent: &str) -> String {
    let find = |l: &[(&str, &str)]| l.iter().find(|(w, _)| agent.contains(w)).map(|(_, n)| (*n).to_string());
    let on = find(&[("iPhone", "iPhone"), ("iPad", "iPad"), ("Android", "Android"), ("Windows", "Windows"), ("Macintosh", "Mac"), ("Linux", "Linux")]);
    let with = find(&[("Edg", "Edge"), ("OPR/", "Opera"), ("Firefox/", "Firefox"), ("FxiOS", "Firefox"), ("CriOS", "Chrome"), ("Chrome/", "Chrome"), ("Safari/", "Safari")]);
    match (on, with) { (Some(a), Some(b)) => format!("{a}, {b}"), (Some(a), None) | (None, Some(a)) => a, _ => "A device".into() }
}
fn kinds(w: &Caller) -> [(String, u32); 2] { [(w.word().into(), 4), ("all".into(), 19)] }
const PAPER: &str = "paper"; // its own count: whoever forgot the password has tried it often enough

impl Login {
    fn blank(root: &Path) -> Login {
        Login { on: AtomicBool::new(false), files: Files::of(root), mine: Mutex::default(), state: Mutex::default(), changing: tokio::sync::Mutex::default(), writing: Mutex::default(), one: tokio::sync::Semaphore::new(1), program: Mutex::default(), before: Mutex::default() }
    }
    /// `live`: not a test copy beside another Northstar.
    pub fn open(root: &Path, live: bool) -> Arc<Login> {
        let l = Login::blank(root);
        if l.files.keys().exists() {
            // At a restart the one before may still be closing.
            let _ = (0..if live { 60 } else { 1 }).any(|i| { if i > 0 { std::thread::sleep(std::time::Duration::from_millis(50)); } l.take() });
            l.look();
            l.program_key();
            log::line(if l.state().broken { "the sign-in is on, and its file can't be read: nobody can sign in. The recovery code or northstar login off turns it off" } else { "the sign-in is on" });
        }
        Arc::new(l)
    }
    fn state(&self) -> MutexGuard<'_, State> { self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner) }
    /// Is this the Northstar that may write these files?
    fn take(&self) -> bool {
        let Ok(mut m) = self.mine.lock() else { return false };
        if m.is_some() { return true; }
        let _ = std::fs::create_dir_all(&self.files.0);
        *m = File::options().create(true).truncate(false).write(true).open(self.files.in_use()).ok().filter(|f| f.try_lock().is_ok());
        m.is_some()
    }
    /// Reads the files. There, but not readable, is on and closed.
    fn look(&self) {
        let (keys, broken) = match data::read_file(&self.files.keys()) { Ok(None) => (None, false), Ok(Some(b)) => { let k = Keys::read(&b); let b = k.is_none(); (k, b) } Err(_) => (None, true) };
        let (devices, tries) = self.files.read_devices(keys.as_ref().map_or("", |k| &k.id));
        self.on.store(keys.is_some() || broken, SeqCst);
        let mut s = self.state();
        (s.keys, s.broken, s.devices, s.tries) = (keys, broken, devices, tries);
    }
    fn program_key(&self) {
        if !self.on() || !self.take() { return; }
        let Ok(k) = random::<32>().map(|b| hex(&b)) else { return };
        match data::chats::write_whole(&self.files.program(), k.as_bytes()) { Ok(()) => if let Ok(mut p) = self.program.lock() { *p = Some(k); }, Err(e) => log::line(&format!("Northstar's own scripts have no key: {e}")) }
    }
    #[inline]
    pub fn on(&self) -> bool { self.on.load(SeqCst) }

    /* ---------------- the check ---------------- */
    /// May this go on? `Err`: what it gets instead.
    pub async fn gate(self: &Arc<Self>, settings: &Settings, who: &Caller, rules: &access::Rules, m: &Method, path: &str, h: &mut HeaderMap) -> Result<Seat, Response<Body>> {
        if self.no_person(who, rules, m, path, h) { strip(h); return Ok(Seat::default()); }
        let brought = cookies(h);
        if let Some(s) = self.seat(who, &brought) { strip(h); return Ok(s); }
        Err(page::instead(settings, m, path, h, !brought.is_empty()).await)
    }
    /// Programs with a right of their own. A page always sends an Origin with a change, or says what it is (Sec-Fetch), so no page is one of these.
    fn no_person(&self, who: &Caller, rules: &access::Rules, m: &Method, path: &str, h: &HeaderMap) -> bool {
        let page = h.contains_key(header::ORIGIN) || h.contains_key("sec-fetch-mode");
        match who {
            Caller::Agent | Caller::Helper { .. } => return true, // access.rs has let them to their own addresses and no further
            // Without an account of its own the agent is the owner to Windows. It gets those addresses, and no more.
            _ if !page && here(who) && rules.agent_user.is_none() && access::agent_path(m.as_str(), path) => return true,
            _ => {}
        }
        if !page && access::voice_control(m.as_str(), path) && field(h, "authorization").starts_with("Bearer ") { return true; } // the gateway checks that key
        !page && here(who) && m == Method::GET && h.contains_key(PROGRAM) && self.program.lock().is_ok_and(|p| p.as_ref().is_some_and(|p| password::same(p.as_bytes(), field(h, PROGRAM).as_bytes())))
    }
    fn seat(self: &Arc<Self>, who: &Caller, brought: &[(String, String)]) -> Option<Seat> {
        if brought.is_empty() { return None; }
        let (who, t) = (who_key(who), now());
        let mut s = self.state();
        let d = s.devices.iter_mut().find(|d| d.who == who && t - d.used < KEPT && brought.iter().any(|(_, h)| *h == d.hash))?;
        d.used = t;
        let due = t - d.saved > HOUR;
        if due { d.saved = t; }
        let seat = Seat { renew: brought.iter().find(|(_, h)| due && *h == d.hash).map(|(c, _)| c.clone()), end: Some(d.end.clone()) };
        drop(s);
        if due { let l = self.clone(); tokio::spawn(async move { if let Err(e) = l.save_devices().await { log::line(&format!("the sign-in: {}", e.more)); } }); }
        Some(seat)
    }
    /// On the way out: the cookie lasts from now on again, and a stream ends when its device is signed out.
    pub fn after(&self, r: &mut Response<Body>, s: Seat, https: bool) {
        if let Some(c) = s.renew && let Ok(v) = HeaderValue::from_str(&cookie(&c, https, KEPT / 1000)) { r.headers_mut().append(header::SET_COOKIE, v); }
        if let Some(end) = s.end && hyper::body::Body::size_hint(r.body()).exact().is_none() { let b = std::mem::take(r.body_mut()); *r.body_mut() = Body::new(Until { body: b, end: Box::pin(end.cancelled_owned()), over: false }); }
    }

    /// While it is off: what ends /api/v1/live, the one answer that never ends by itself, when it is turned on.
    pub fn unseated(&self) -> Seat { Seat { end: self.before.lock().ok().map(|b| b.clone()), ..Seat::default() } }

    /* ---------------- keeping it ---------------- */
    async fn beside<T: Send + 'static>(self: &Arc<Self>, f: impl FnOnce(&Login) -> T + Send + 'static) -> Result<T, No> { let l = self.clone(); tokio::task::spawn_blocking(move || f(&l)).await.map_err(|e| broke(e.to_string())) }
    async fn save_devices(self: &Arc<Self>) -> Result<(), No> {
        self.beside(|l| {
            let _w = l.writing.lock();
            let (id, d, t) = { let s = l.state(); (s.keys.as_ref().map(|k| k.id.clone()).unwrap_or_default(), s.devices.clone(), s.tries.clone()) };
            if (id.is_empty() && t.is_empty()) || !l.take() { return Ok(()); } // off meanwhile, or another Northstar's
            l.files.write_devices(&id, &d, &t)
        }).await?.map_err(trouble)
    }
    /// It counts once it is on the disk.
    async fn keep(self: &Arc<Self>, k: Keys) -> Result<(), No> {
        self.beside(move |l| {
            let _w = l.writing.lock();
            if !l.take() { return Err(no(409, "Another Northstar on this computer is using this sign-in, like a test copy. Close it first.")); }
            l.files.write_keys(&k).map_err(trouble)?;
            let mut s = l.state();
            (s.keys, s.broken) = (Some(k), false);
            l.on.store(true, SeqCst);
            if let Ok(mut b) = l.before.lock() { std::mem::take(&mut *b).cancel(); }
            Ok(())
        }).await??;
        if self.program.lock().is_ok_and(|p| p.is_none()) { self.beside(Login::program_key).await?; }
        Ok(())
    }
    async fn turn_off(self: &Arc<Self>) -> Result<(), No> {
        self.beside(|l| {
            let _w = l.writing.lock();
            if !l.take() { return Err(no(409, "Another Northstar on this computer is using this sign-in, like a test copy. Close it first.")); }
            l.files.off().map_err(trouble)?;
            if let Ok(mut p) = l.program.lock() { *p = None; }
            *l.state() = State::default();
            l.on.store(false, SeqCst);
            Ok(())
        }).await?
    }
    fn keys(&self) -> Option<Keys> { self.state().keys.clone() }

    /* ---------------- wrong tries ---------------- */
    fn left(&self, which: &[(String, u32)]) -> i64 { let (s, t) = (self.state(), now()); which.iter().map(|(k, free)| s.tries.get(k).map_or(0, |(n, at)| password::left(*n, *free, *at, t))).max().unwrap_or(0) }
    /// Before a try: is one allowed now? It counts as a wrong one until it was right, on the disk too, so neither many at once nor a restart gives more.
    async fn may_try(self: &Arc<Self>, which: &[(String, u32)]) -> Result<(), No> {
        let wait = self.left(which);
        if wait > 0 { return Err(No { more: json!({ "wait": (wait + 999) / 1000 }), ..no(429, format!("Too many wrong tries. Try again in {}.", seconds(wait))) }); }
        { let mut s = self.state(); for (k, _) in which { let e = s.tries.entry(k.clone()).or_insert((0, 0)); *e = (e.0.saturating_add(1), now()); } }
        self.save_devices().await
    }
    async fn was_right(self: &Arc<Self>, which: &[(String, u32)]) { { let mut s = self.state(); for (k, _) in which { s.tries.remove(k); } } let _ = self.save_devices().await; }
    fn wrong(&self, which: &[(String, u32)], say: &str) -> No { let w = self.left(which); if w > 0 { No { more: json!({ "wait": (w + 999) / 1000 }), ..no(403, format!("{say} Try again in {}.", seconds(w))) } } else { no(403, say) } }

    /* ---------------- is it you ---------------- */
    async fn password_is(self: &Arc<Self>, at: &At<'_>, typed: &str) -> Result<password::Root, No> {
        let _one = self.one.acquire().await.map_err(|e| broke(e.to_string()))?;
        let which = kinds(at.who);
        if self.state().broken { return Err(no(409, "Northstar can't read its sign-in file, so nobody can sign in. At the computer it runs on, your recovery code turns the sign-in off.")); }
        let Some(p) = self.keys().and_then(|k| k.password) else { return Err(no(400, "There is no password. Use your passkey.")) };
        self.may_try(&which).await?;
        let (typed, check) = (typed.to_string(), p.check);
        let root = self.beside(move |_| if typed.len() > 1024 { Ok(None) } else { p.way.work(&typed).and_then(|r| Ok(password::same(&r.check()?, &check).then_some(r))) }).await?.map_err(broke)?;
        match root { Some(r) => { self.was_right(&which).await; Ok(r) } None => Err(self.wrong(&which, "That password isn't right.")) }
    }
    fn question(&self, at: &At, what: What) -> Result<(String, String), No> {
        let name = passkey::name_of(&at.host).ok_or_else(|| no(409, "A passkey needs an address with a name."))?;
        if !(at.origin.starts_with("https://") || name == "localhost") { return Err(no(409, "A passkey needs a protected address (https).")); }
        let (bytes, t) = (random::<32>()?, now());
        let mut s = self.state();
        s.asked.retain(|q| t - q.at < FRESH);
        if s.asked.len() >= 256 { s.asked.remove(0); }
        s.asked.push(Question { bytes, what, name: name.clone(), who: who_key(at.who), at: t });
        Ok((b64(&bytes), name))
    }
    /// The question that this answers, once. None: it was never asked, by somebody else, for another name, or too long ago.
    fn answered(&self, at: &At, v: &Value, fits: impl Fn(&What) -> bool) -> Option<Question> {
        let c = passkey::challenge_of(v)?;
        let mut s = self.state();
        let i = s.asked.iter().position(|q| q.bytes[..] == c[..])?;
        let q = s.asked.remove(i);
        ((0..FRESH).contains(&(now() - q.at)) && fits(&q.what) && q.who == who_key(at.who) && Some(&q.name) == passkey::name_of(&at.host).as_ref()).then_some(q)
    }
    async fn passkey_is(self: &Arc<Self>, at: &At<'_>, v: &Value, what: What) -> Result<(), No> {
        let old = || no(403, "That took too long. Try again.");
        let _one = self.changing.lock().await;
        let q = self.answered(at, v, |w| *w == what).ok_or_else(old)?;
        let mut k = self.keys().ok_or_else(old)?;
        let id = passkey::id_of(v).unwrap_or_default();
        let bad = |why: &str| { log::line(&format!("a passkey was refused: {why}")); no(403, "That passkey doesn't open Northstar.") };
        let p = k.passkeys.iter_mut().find(|p| p.id == id && p.at == q.name).ok_or_else(|| bad("it is not known"))?;
        p.count = passkey::used(v, &passkey::Asked { challenge: &q.bytes, name: &q.name, origin: &at.origin }, &p.key, p.count).map_err(bad)?;
        p.used = now();
        // A test copy may let you in all the same: it only can't write down how often the passkey was used.
        if self.take_quietly().await { self.keep(k).await } else { self.state().keys = Some(k); Ok(()) }
    }
    async fn take_quietly(self: &Arc<Self>) -> bool { self.beside(Login::take).await.unwrap_or(false) }
    /// This browser is signed in from now on. What it had before is over.
    async fn let_in(self: &Arc<Self>, at: &At<'_>, how: &str) -> Result<Said, No> {
        let (word, t) = (hex(&random::<32>()?), now());
        {
            let mut s = self.state();
            s.devices.retain(|d| { let stays = t - d.used < KEPT && !at.cookies.iter().any(|(_, h)| *h == d.hash); if !stays { d.end.cancel(); } stays });
            if s.devices.len() >= DEVICES && let Some(i) = s.devices.iter().enumerate().min_by_key(|(_, d)| d.used).map(|(i, _)| i) { s.devices.remove(i).end.cancel(); }
            s.devices.push(Device { hash: crate::sha256_hex(word.as_bytes()), who: who_key(at.who), name: device_name(&at.agent), made: t, used: t, how: how.into(), saved: t, end: CancellationToken::new() });
        }
        self.save_devices().await?;
        log::line(&format!("signed in with a {how}: {} ({})", device_name(&at.agent), at.who.word()));
        Ok(Said { value: json!({ "ok": true }), cookie: Some(cookie(&word, at.https(), KEPT / 1000)), forget: false })
    }
    /// Signs out what `which` picks. On the disk before anybody is told, or a restart would bring it back.
    async fn sign_out(self: &Arc<Self>, which: impl Fn(&Device) -> bool) -> Result<usize, No> {
        let n = { let mut s = self.state(); let n = s.devices.len(); s.devices.retain(|d| { let out = which(d); if out { d.end.cancel(); } !out }); n - s.devices.len() };
        if n > 0 { self.save_devices().await?; }
        Ok(n)
    }

    /* ---------------- before you are in ---------------- */
    fn looks(&self, at: &At, files: bool) -> Value {
        let name = passkey::name_of(&at.host);
        let seated = self.on() && self.is_in(at);
        let s = self.state();
        let (keys, on) = (s.keys.as_ref(), self.on() || files);
        let keyed = keys.is_some_and(|k| k.passkeys.iter().any(|p| Some(&p.at) == name.as_ref()));
        json!({ "on": on, "in": seated, "files": files, "broken": s.broken && !files, "password": files || keys.is_some_and(|k| k.password.is_some()), "passkey": keyed && !files, "elsewhere": !keyed && !files && keys.is_some_and(|k| !k.passkeys.is_empty()),
            "recover": on && here(at.who) && at.paper(), "wait": 0 })
    }
    fn is_in(&self, at: &At) -> bool { let (who, t) = (who_key(at.who), now()); self.state().devices.iter().any(|d| d.who == who && t - d.used < KEPT && at.cookies.iter().any(|(_, h)| *h == d.hash)) }
    async fn public(self: &Arc<Self>, at: &At<'_>, post: bool, path: &str, b: &Value) -> Result<Said, No> {
        if !post { if self.state().broken { let _ = self.beside(Login::look).await; } let mut v = self.looks(at, false); put(&mut v, "wait", (self.left(&kinds(at.who)) + 999) / 1000); return if path.is_empty() || path == "state" { Ok(v.into()) } else { Err(no(404, "not found")) }; }
        if path == "out" { let n = self.sign_out(|d| at.cookies.iter().any(|(_, h)| *h == d.hash)).await?; return Ok(Said { value: json!({ "ok": true, "out": n }), cookie: Some(cookie("", at.https(), 0)), forget: true }); }
        if !self.on() { return Err(no(409, "The sign-in is off. Open Northstar.")); }
        match path {
            "in" => {
                if let Some(p) = b.get("passkey") { self.passkey_is(at, p, What::In).await?; return self.let_in(at, "passkey").await; }
                self.password_is(at, b.get("password").and_then(Value::as_str).unwrap_or_default()).await?;
                self.let_in(at, "password").await
            }
            "ask" => { let (challenge, name) = self.question(at, What::In)?; Ok(self.ask(&challenge, &name).into()) }
            "recover" => {
                if !here(at.who) { return Err(no(403, "The recovery code turns the sign-in off only at the computer that Northstar runs on.")); }
                let (Some(p), typed) = (at.places.clone(), b.get("code").and_then(Value::as_str).unwrap_or_default().to_string()) else { return Err(no(409, "There is no recovery code on this computer yet.")) };
                self.paper_is(p, typed).await?;
                self.turn_off().await?;
                log::line("the sign-in was turned off with the recovery code");
                Ok(Said { value: json!({ "ok": true, "off": true }), cookie: Some(cookie("", at.https(), 0)), forget: false })
            }
            _ => Err(no(404, "not found")),
        }
    }
    async fn paper_is(self: &Arc<Self>, p: Places, typed: String) -> Result<(), No> {
        let which = [(PAPER.to_string(), 4)];
        self.may_try(&which).await?;
        match self.beside(move |_| data::key::knows_code(&p, &typed)).await? { Ok(true) => { self.was_right(&which).await; Ok(()) } Ok(false) => Err(self.wrong(&which, "That is not the recovery code of this computer.")), Err(e) => Err(self.wrong(&which, &e.0)) }
    }
    /// The question to a passkey that is known here.
    fn ask(&self, challenge: &str, name: &str) -> Value {
        let ids: Vec<_> = self.state().keys.iter().flat_map(|k| &k.passkeys).filter(|p| p.at == name).map(|p| json!({ "type": "public-key", "id": b64(&p.id) })).collect();
        json!({ "challenge": challenge, "rpId": name, "allowCredentials": ids, "userVerification": "required", "timeout": FRESH })
    }
}
pub fn b64(b: &[u8]) -> String { use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B}; B.encode(b) }
impl At<'_> {
    pub fn new<'a>(who: &'a Caller, rules: &access::Rules, h: &HeaderMap, data: Option<&'a Arc<Data>>, places: Option<Places>) -> At<'a> {
        At { who, host: field(h, "host").to_ascii_lowercase(), origin: field(h, "origin").to_string(), agent: field(h, "user-agent").to_string(), cookies: cookies(h), own: own(who, rules), data, places }
    }
    fn https(&self) -> bool { self.origin.starts_with("https://") }
    fn paper(&self) -> bool { self.places.as_ref().is_some_and(|p| p.data.is_dir() && data::key::recovery(p).is_ok_and(|r| r != "none")) }
}
/// Over https the browser sends its page's address only with a change; for the rest tailscale serve says it.
pub fn https(h: &HeaderMap) -> bool { field(h, "x-forwarded-proto") == "https" || field(h, "origin").starts_with("https://") }

/// Is this one of the sign-in's own addresses? They stand before the check.
pub fn mine(path: &str) -> bool { path == "/login" || ["/api/v1/login", "/api/v1/manage/login"].iter().any(|p| path.strip_prefix(p).is_some_and(|r| r.is_empty() || r.starts_with('/'))) }
pub async fn serve(door: &Door, who: &Caller, rules: &access::Rules, req: Request<Body>) -> Response<Body> {
    let l = &door.login;
    let places = door.data.as_ref().map(|d| d.places.clone()).or_else(|| door.settings.places().ok());
    let (p, body) = req.into_parts();
    let at = At::new(who, rules, &p.headers, door.data.as_ref(), places);
    if p.uri.path() == "/login" { return page::page(&door.settings, &p.method, StatusCode::OK, &p.headers, !at.cookies.is_empty() && !l.is_in(&at)).await; }
    let (post, b) = match read(&p.method, body).await { Ok(v) => v, Err(r) => return r };
    let path = p.uri.path();
    let r = match path.strip_prefix("/api/v1/manage/login").or_else(|| path.strip_prefix("/api/v1/login/settings").filter(|r| r.is_empty() || r.starts_with('/'))) {
        Some(rest) => if l.on() && l.seat(who, &at.cookies).is_none() { return first() } else { l.answer(&at, post, rest.trim_start_matches('/'), &b).await },
        None => l.public(&at, post, path.strip_prefix("/api/v1/login").unwrap_or_default().trim_start_matches('/'), &b).await,
    };
    say(r)
}
async fn read(m: &Method, body: Body) -> Result<(bool, Value), Response<Body>> {
    let post = match *m { Method::GET | Method::HEAD => return Ok((false, Value::Null)), Method::POST => true, _ => return Err(files::problem(405, "method")) };
    let Ok(b) = Limited::new(body, 1 << 16).collect().await else { return Err(files::problem(413, "That request is too big.")) };
    let b = b.to_bytes();
    match if b.is_empty() { Ok(json!({})) } else { serde_json::from_slice::<Value>(&b) } { Ok(v) if v.is_object() => Ok((post, v)), _ => Err(files::problem(400, "That request can't be read.")) }
}
const JSON: [(header::HeaderName, &str); 3] = [(header::CONTENT_TYPE, "application/json; charset=utf-8"), (header::CACHE_CONTROL, "no-store"), (header::X_CONTENT_TYPE_OPTIONS, "nosniff")];
fn say(r: Result<Said, No>) -> Response<Body> {
    match r {
        Ok(s) => {
            let mut a = files::answer(StatusCode::OK, &JSON, s.value.to_string());
            if let Some(v) = s.cookie.and_then(|c| HeaderValue::from_str(&c).ok()) { a.headers_mut().insert(header::SET_COOKIE, v); }
            if s.forget { a.headers_mut().insert("clear-site-data", HeaderValue::from_static("\"cache\"")); } // pictures that this browser kept
            a
        }
        Err(n) => { let mut v = if n.more.is_object() { n.more } else { json!({}) }; put(&mut v, "error", n.say); files::answer(StatusCode::from_u16(n.code).unwrap_or(StatusCode::BAD_REQUEST), &JSON, v.to_string()) }
    }
}
/// "Sign in first", for a program or a script of the page.
pub fn first() -> Response<Body> {
    let mut r = files::answer(StatusCode::UNAUTHORIZED, &JSON, json!({ "error": "Sign in to Northstar first.", "login": true }).to_string());
    r.headers_mut().insert(MARK, HeaderValue::from_static("1"));
    r
}

/// A stream that ends when its device is signed out.
struct Until { body: Body, end: Pin<Box<WaitForCancellationFutureOwned>>, over: bool }
impl hyper::body::Body for Until {
    type Data = Bytes;
    type Error = axum::Error;
    fn poll_frame(mut self: Pin<&mut Self>, c: &mut Context<'_>) -> Poll<Option<Result<hyper::body::Frame<Bytes>, axum::Error>>> {
        if self.over { return Poll::Ready(None); }
        if self.end.as_mut().poll(c).is_ready() { self.over = true; self.body = Body::empty(); return Poll::Ready(Some(Err(axum::Error::new("signed out")))); }
        Pin::new(&mut self.body).poll_frame(c)
    }
    fn size_hint(&self) -> hyper::body::SizeHint { self.body.size_hint() }
}

/// `northstar login off --root ...`: for whoever can't sign in any more. It proves nothing but that these files may be changed.
pub fn off_command(root: &Path) -> Result<String, String> {
    let f = Files::of(root);
    let l = Login::blank(root);
    let closed = Settings::new(root.into()).places().ok().is_some_and(|p| data::key::closed(&p).unwrap_or(false));
    let and = if closed { "\nYour files are locked with the password too, and this command can't open them: Northstar asks for the password when it starts,\nand your recovery code opens them as well (northstar data recover)." } else { "" };
    if !f.keys().exists() { return Ok(format!("The sign-in is off already. Nothing was changed.{and}")); }
    if !l.take() { return Err("Northstar is running, so nothing was changed. Stop it first, then run this again. Or turn the sign-in off in Manage.".into()); }
    f.off().map_err(|e| e.0)?;
    Ok(format!("The sign-in is off. Every device can open Northstar again without a password.\nThis needed no password, because whoever can change Northstar's files in this Windows account could do it by hand: the sign-in keeps\nothers away from the page, not somebody who uses this Windows account.{and}"))
}
