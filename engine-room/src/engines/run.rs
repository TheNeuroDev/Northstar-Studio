//! One running engine: started with a free port and a key of its own, watched, and ended with everything it started. Only
//! programs that were started here are ever ended here.
use super::spec::{KEY, PORT, Spec};
use crate::{log, platform};
use axum::{body::{Body, Bytes}, http::{Method, Request, StatusCode, header}};
use http_body_util::{BodyExt, Limited};
use hyper_util::client::legacy::{Client, connect::HttpConnector};
use std::{fs::File, io::Write, net::{Ipv4Addr, SocketAddr}, path::{Path, PathBuf}, sync::{Arc, LazyLock, Mutex, atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}}, time::{Duration, Instant}};
use tokio::{io::{AsyncBufReadExt, AsyncRead, BufReader}, net::TcpListener, sync::watch};
use tokio_util::sync::CancellationToken;

pub type Http = Client<HttpConnector, Body>;
pub const CALLED_OFF: &str = "called off";
/// How long an ended engine may take to give its memory back. A big model needs a while.
const LET_GO: Duration = Duration::from_secs(if cfg!(test) { 3 } else { 90 });
/// In the reason when an engine is still there after that. Nothing else may start beside it.
pub const STAYS: &str = "doesn't end, so the graphics card is not free";

pub fn key() -> String { let mut b = [0u8; 24]; if getrandom::fill(&mut b).is_err() { return String::new(); } b.iter().map(|b| format!("{b:02x}")).collect() }
/// A port that nobody listens on, and none that it gave lately: an engine takes a moment to listen, and until then its port looks free.
/// The low ones are for programs with a fixed one, and from 49152 up Windows hands them out itself.
pub async fn free_port() -> Option<u16> {
    static NEXT: LazyLock<AtomicU32> = LazyLock::new(|| { let mut b = [0u8; 2]; let _ = getrandom::fill(&mut b); AtomicU32::new(u16::from_le_bytes(b).into()) });
    for _ in 0..900 { let p = 18100 + (NEXT.fetch_add(1, Relaxed) % 900) as u16; if TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, p))).await.is_ok() { return Some(p); } }
    None
}

/// Where an engine is reached.
#[derive(Clone, Debug)]
pub struct At { pub port: u16, pub key: String, pub http: Http }
impl PartialEq for At { fn eq(&self, o: &At) -> bool { self.port == o.port && self.key == o.key } }
impl At {
    pub fn request(&self, method: Method, path: &str, body: Option<&serde_json::Value>) -> Option<Request<Body>> {
        let r = Request::builder().method(method).uri(format!("http://127.0.0.1:{}{path}", self.port)).header(header::AUTHORIZATION, format!("Bearer {}", self.key));
        match body { Some(b) => r.header(header::CONTENT_TYPE, "application/json").body(Body::from(crate::data::json::write(b))), None => r.body(Body::empty()) }.ok()
    }
    /// One question. Err: no answer, in words for the log.
    pub async fn ask(&self, method: Method, path: &str, body: Option<&serde_json::Value>, wait: Duration) -> Result<(StatusCode, Bytes), String> {
        let r = self.request(method, path, body).ok_or("that is no address")?;
        let get = async { let r = self.http.request(r).await.map_err(|e| e.to_string())?; let code = r.status(); Limited::new(r.into_body(), 2 << 30).collect().await.map(|b| (code, b.to_bytes())).map_err(|e| e.to_string()) };
        tokio::time::timeout(wait, get).await.map_err(|_| format!("no answer within {} s", wait.as_secs()))?
    }
}

pub struct Running {
    pub name: &'static str,
    pub title: &'static str,
    pub at: At,
    pub same: String,
    pub model: String,
    /// See `Spec`.
    pub tuned: Option<String>,
    group: Arc<platform::Group>,
    log: PathBuf,
    /// Its last words, for the page. They are never written down once it is up (`keep`).
    last: Arc<Mutex<String>>,
    /// It works: from now on its words can be the person's.
    up: Arc<AtomicBool>,
    /// How it ended, once it has.
    pub ended: watch::Receiver<Option<String>>,
}
impl Drop for Running { fn drop(&mut self) { self.group.end(); } }

/// Starts it and waits until it can work. Err: the reason, in a sentence for the person.
pub async fn start(s: &Spec, http: &Http, stop: &CancellationToken) -> Result<Running, String> {
    let mut again = false;
    loop {
        match attempt(s, http, stop).await {
            // Another program took the port in the moment between looking and starting: once more, with another one.
            Err((port, why)) if !again && port_was_taken(&tail(&s.log)) => { log::line(&format!("{}: port {port} was taken meanwhile ({why})", s.name)); again = true; }
            r => return r.map_err(|e| e.1),
        }
    }
}
async fn attempt(s: &Spec, http: &Http, stop: &CancellationToken) -> Result<Running, (u16, String)> {
    let begun = Instant::now();
    let port = free_port().await.ok_or((0, "No free port on this computer for the engine.".to_string()))?;
    let no = |t: String| (port, t);
    let key = key();
    if key.is_empty() { return Err(no("Windows returned no random number for the engine's key.".into())); }
    let fill = |t: &str| match t { PORT => port.to_string(), KEY => key.clone(), t => t.to_string() };
    if let Some(d) = s.log.parent() { let _ = std::fs::create_dir_all(d); }
    let _ = std::fs::rename(&s.log, s.log.with_extension("log.1")); // the one before is what tells why it ended
    let out = File::create(&s.log).map(|f| Arc::new(Mutex::new(f))).map_err(|e| no(format!("{} could not start: its log {} can't be written ({e}).", s.title, s.log.display())))?;
    let mut c = tokio::process::Command::new(&s.exe);
    c.args(s.args.iter().map(|a| fill(a))).current_dir(&s.folder).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    for (k, v) in &s.env { c.env(k, fill(v)); }
    // Nothing of the front door's own secrets reaches an engine.
    for k in ["NORTHSTAR_DOOR_KEY", "NORTHSTAR_ENGINES", "NORTHSTAR_MODEL_KEY"] { c.env_remove(k); }
    let group = Arc::new(platform::Group::new().map_err(|e| no(format!("{} could not start: {e}.", s.title)))?);
    let mut child = group.start(&mut c).map_err(|e| no(format!("{} could not start: {} ({e}).", s.title, s.exe.display())))?;
    let (up, last) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(String::new())));
    let said = [child.stdout.take().map(|o| tokio::spawn(keep(o, out.clone(), last.clone(), up.clone()))), child.stderr.take().map(|o| tokio::spawn(keep(o, out, last.clone(), up.clone())))];
    let (tx, ended) = watch::channel(None);
    // Its last words are in the log before anybody hears that it ended. Something it started may hold the line open: that isn't waited for.
    tokio::spawn(async move { let r = child.wait().await; let _ = tokio::time::timeout(Duration::from_secs(2), async { for s in said.into_iter().flatten() { let _ = s.await; } }).await; let _ = tx.send(Some(match r { Ok(s) => s.code().map_or_else(|| "ended from outside".into(), |c| format!("code {c}")), Err(e) => e.to_string() })); });
    log::line(&format!("{} starts on {port}: {}", s.name, s.exe.display()));
    let r = Running { name: s.name, title: s.title, at: At { port, key, http: http.clone() }, same: s.same.clone(), model: s.model.clone(), tuned: s.tuned.clone(), group, log: s.log.clone(), last, up, ended };
    let mut end = r.ended.clone();
    loop {
        let ask = r.at.ask(Method::GET, s.ready, None, Duration::from_secs(5));
        let answer = tokio::select! {
            a = ask => a,
            () = stop.cancelled() => { r.stop().await.map_err(no)?; return Err(no(CALLED_OFF.into())); }
            () = async { let _ = end.wait_for(Option::is_some).await; } => { let why = r.why(); let _ = r.stop().await; return Err(no(why)); }
        };
        if answer.is_ok_and(|(code, _)| code == StatusCode::OK || (s.loose && code.as_u16() < 500)) { r.up.store(true, Relaxed); log::line(&format!("{} is ready after {} ms", s.name, begun.elapsed().as_millis())); return Ok(r); }
        if begun.elapsed() > s.within { let why = reason(s.title, &tail(&s.log), &format!("it was not ready after {} minutes", s.within.as_secs() / 60)); r.stop().await.map_err(no)?; return Err(no(why)); }
        tokio::select! { () = tokio::time::sleep(Duration::from_millis(200)) => {} () = stop.cancelled() => {} }
    }
}
impl Running {
    /// Why it ended by itself, in a sentence.
    pub fn why(&self) -> String { reason(self.title, &self.last.lock().map(|l| l.clone()).unwrap_or_default(), self.ended.borrow().as_deref().unwrap_or("no answer")) }
    pub fn pids(&self) -> Vec<u32> { self.group.pids().unwrap_or_default() }
    /// Ends it and waits until nothing of it is left. Err: something is, and then nothing else may start on the card.
    pub async fn stop(&self) -> Result<(), String> {
        self.group.end();
        let begun = Instant::now();
        let mut ended = self.ended.clone();
        while begun.elapsed() < LET_GO {
            let gone = ended.borrow_and_update().is_some();
            // What it started counts too. Windows not saying who is left is not the same as nobody.
            let kept = cfg!(test) && self.log.with_file_name("cant-end").exists(); // a test says that something it started stays
            let left = if kept { Some(vec![0]) } else { self.group.pids() };
            if gone && left.is_some_and(|p| p.is_empty()) { log::line(&format!("{} has ended ({} ms)", self.name, begun.elapsed().as_millis())); if self.name == "music" && let Some(root) = self.log.parent().and_then(Path::parent) { super::spec::music_leaves(root, true); } return Ok(()); }
            tokio::select! { _ = ended.changed(), if !gone => {} () = tokio::time::sleep(Duration::from_millis(50)) => {} }
        }
        log::line(&format!("{} can't be ended", self.name));
        Err(format!("{} {STAYS}. Restart the computer to free it.", self.title))
    }
}

/// What an engine writes goes into its log until it is up: that tells why one didn't start, and nobody has asked it for anything yet.
/// Afterwards it may repeat what it was asked for (ACE-Step writes down every song's lyrics, llama.cpp an answer it can't read), so only
/// the kind of an error is written. The last words stay in memory: the page shows them when it ends by itself.
/// A line is cut at 8000 letters, and so much is kept of the last ones.
async fn keep(from: impl AsyncRead + Unpin, to: Arc<Mutex<File>>, last: Arc<Mutex<String>>, up: Arc<AtomicBool>) {
    let (mut r, mut b) = (BufReader::new(from), Vec::new());
    loop {
        b.clear();
        match r.read_until(b'\n', &mut b).await { Ok(0) | Err(_) => return, Ok(_) => {} }
        let t = String::from_utf8_lossy(&b); let t = t.trim_end();
        if let Ok(mut k) = last.lock() { k.extend(t.chars().take(8000)); k.push('\n'); if k.len() > 128 * 1024 { let from = k.len() - 64 * 1024; let from = (from..k.len()).find(|i| k.is_char_boundary(*i)).unwrap_or(0); k.drain(..from); } }
        let l = if up.load(Relaxed) { log::of_an_engine(t) } else { Some(t.chars().take(8000).collect()) };
        if let Some(l) = l && let Ok(mut f) = to.lock() { let _ = writeln!(f, "{l}"); }
    }
}

/// The last part of an engine's log.
pub fn tail(p: &Path) -> String {
    use std::io::{Read, Seek, SeekFrom};
    let mut b = Vec::new();
    let r = File::open(p).and_then(|mut f| { let n = f.metadata()?.len(); f.seek(SeekFrom::Start(n.saturating_sub(64 * 1024)))?; f.take(64 * 1024).read_to_end(&mut b) });
    if r.is_err() { return String::new(); }
    String::from_utf8_lossy(&b).into_owned()
}
fn port_was_taken(log: &str) -> bool { let l = log.to_ascii_lowercase(); ["address already in use", "couldn't bind", "failed to bind", "only one usage of each socket address", "10048"].iter().any(|t| l.contains(t)) }
/// What the log says, in words a person can act on.
pub fn reason(title: &str, log: &str, end: &str) -> String {
    let l = log.to_ascii_lowercase();
    let says = |t: &[&str]| t.iter().any(|t| l.contains(t));
    if says(&["out of memory", "outofdevicememory", "outofhostmemory", "unable to allocate", "failed to allocate", "cannot allocate", "not enough space", "failed to fit params", "insufficient memory"]) { return format!("{title} is too big for the memory of this computer's graphics card. Pick a smaller one in Settings, or a shorter context."); }
    if says(&["unknown model architecture", "unsupported model architecture", "unknown pre-tokenizer"]) { return format!("{title}: this model is newer than the engine that runs it. Update Northstar's engines (Install.cmd), or pick another model."); }
    if says(&["localentrynotfound", "offlinemodeisenabled", "cannot find the requested files in the disk cache", "outgoing traffic has been disabled"]) { return format!("{title}: a part of its model is not on this computer. Download it again in Settings."); }
    if says(&["invalid magic", "not within the file bounds", "tensor data is not within", "file is truncated", "corrupted or incomplete"]) { return format!("{title}: the model's file is not whole. Download it again in Settings."); }
    if says(&["cuda driver version is insufficient", "no kernel image is available", "libcuda", "nvcuda.dll"]) { return format!("{title}: the graphics card's driver is too old for it. Update the driver."); }
    if port_was_taken(log) { return format!("{title} found no free port. Another program took it."); }
    // Its own last words: usually the reason.
    let last = log.lines().rev().map(str::trim).find(|l| { let t = l.to_ascii_lowercase(); ["error", "failed", "exception", "fatal", "abort"].iter().any(|w| t.contains(w)) }).map(|l| l.chars().filter(|c| !c.is_control()).take(200).collect::<String>());
    match last { Some(t) => format!("{title} stopped unexpectedly ({end}). Last error: {t}"), None => format!("{title} stopped unexpectedly ({end}) without an error message.") }
}
#[cfg(test)]
#[path = "run_test.rs"]
pub mod tests;
