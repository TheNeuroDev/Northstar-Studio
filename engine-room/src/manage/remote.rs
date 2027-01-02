//! Remote connection: Northstar on your phone, a tablet or another computer, through Tailscale. Tailscale links the devices of one account
//! with each other; `tailscale serve` hands on what they ask for to this door, and nobody else gets in (access.rs). Never `funnel`: that
//! would open it to the whole internet. The account there and its terms are the person's own: Northstar only shows the page to sign in.
//!
//! The steps: install (they get it from Tailscale's own page, because that needs an administrator, and Northstar waits for it), sign in,
//! share. Each runs here to its end, whatever the page that began it does. If Northstar ends in the middle of the last one, the next start
//! finishes it (`mend`).
use super::{Ask, Said, here, no, own};
use crate::{Caller, Door, access::Rules, data::{chats::write_whole, json, now}, log, models::config, platform, settings};
use axum::http::HeaderMap;
use serde_json::{Map, Value, json};
use std::{collections::HashMap, net::IpAddr, path::PathBuf, process::Stdio, sync::{Arc, Mutex, atomic::{AtomicU16, Ordering::SeqCst}}, time::Duration};
use tokio::{io::{AsyncBufReadExt, AsyncRead, BufReader}, process::Command, sync::mpsc};
use tokio_util::sync::CancellationToken;

/// The page asks for this name's ordinary https port, and Code for its own (web\code.js). Behind that one is Code's sign-in gate; 4096 is
/// OpenCode itself, which an old setup shared without the gate.
const PAGE: u16 = 443;
const CODE: u16 = 8443;
const GATE: u16 = 4097;
const OPENCODE: u16 = 4096;
/// For a question, and for a step that waits for the person.
const ASK: Duration = Duration::from_secs(8);
const DO: Duration = Duration::from_secs(20);
const PERSON: Duration = Duration::from_secs(600);

#[derive(Default)]
pub struct Remote { /// Where this door listens.
    port: AtomicU16, state: Mutex<State> }
#[derive(Default)]
struct State {
    /// "", "install", "sign-in", "share" or "stop".
    busy: &'static str,
    stop: CancellationToken,
    /// Which step it is, and what the pages have heard of: another number is news.
    turn: u64,
    /// Tailscale's page where the person has to do something.
    link: String,
    /// What went wrong, and in which step.
    trouble: Option<(&'static str, Trouble)>,
    /// The first device of your own that opens Northstar from now on is told by name.
    waits: bool,
    /// Where that was asked, when it was a device too: its own addresses are no other device.
    asks: Vec<IpAddr>,
    phone: Option<IpAddr>,
    came: HashMap<IpAddr, Came>,
}
#[derive(Clone)]
struct Came { at: i64, agent: String }
/// What went wrong, for the person, and Tailscale's own words.
#[derive(Clone, Debug, PartialEq)]
struct Trouble(String, String);
impl From<String> for Trouble { fn from(t: String) -> Trouble { Trouble(t, String::new()) } }

// ---- the tailscale program
/// The tests bring their own. A finished program never listens to this.
pub fn program() -> Option<PathBuf> {
    if cfg!(debug_assertions) && let Some(p) = std::env::var_os("NORTHSTAR_TEST_TAILSCALE") { return Some(PathBuf::from(p)).filter(|p| p.is_file()); }
    platform::tailscale()
}
fn command(args: &[&str]) -> Option<Command> {
    let mut c = Command::new(program()?);
    c.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    platform::hide(&mut c);
    Some(c)
}
/// Its answer. Err: it is not there, says no, or takes too long.
async fn ask(args: &[&str], most: Duration) -> Result<String, Trouble> {
    let mut c = command(args).ok_or_else(|| Trouble::from("Tailscale is not installed on this PC.".to_string()))?;
    let o = tokio::time::timeout(most, c.output()).await.map_err(|_| Trouble::from("Tailscale did not respond in time. Check that it is running (icon in the notification area).".to_string()))?.map_err(|e| Trouble("Tailscale can't be started on this PC.".into(), e.to_string()))?;
    let (out, err) = (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned());
    if o.status.success() { Ok(out) } else { Err(said_no(&format!("{err}\n{out}"))) }
}
/// Its words when it says no, in ours where the way out is known.
fn said_no(raw: &str) -> Trouble {
    let low = raw.to_ascii_lowercase();
    let say = if low.contains("failed to connect") || low.contains("is tailscale running") { "Tailscale is not running on this PC. Start it, then try again." }
        else if low.contains("non-default flags") { "Tailscale has custom settings on this PC. Sign in from its icon in the notification area, then return here." }
        else if low.contains("access denied") || low.contains("administrator") || low.contains("permission") { "Tailscale requires an administrator of this PC for this." }
        else { "Tailscale rejected the request." };
    Trouble(say.into(), raw.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n").chars().take(1500).collect())
}
/// Starts it, tells every line, and waits for its end: a page of Tailscale's that has to be opened first can take minutes.
async fn follow(args: &[&str], stop: &CancellationToken, mut line: impl FnMut(&str)) -> Result<(), Trouble> {
    fn lines(from: impl AsyncRead + Unpin + Send + 'static, to: mpsc::Sender<String>) { tokio::spawn(async move { let mut l = BufReader::new(from).lines(); while let Ok(Some(t)) = l.next_line().await { if to.send(t).await.is_err() { return; } } }); }
    let mut child = command(args).ok_or_else(|| Trouble::from("Tailscale is not installed on this PC.".to_string()))?.spawn().map_err(|e| Trouble("Tailscale can't be started on this PC.".into(), e.to_string()))?;
    let (tx, mut rx) = mpsc::channel(64);
    if let Some(o) = child.stdout.take() { lines(o, tx.clone()); }
    if let Some(e) = child.stderr.take() { lines(e, tx.clone()); }
    drop(tx);
    let mut all = String::new();
    let run = async {
        while let Some(t) = rx.recv().await { line(&t); if all.len() < 20_000 { all.push_str(&t); all.push('\n'); } }
        child.wait().await
    };
    let end = tokio::select! { r = tokio::time::timeout(PERSON, run) => r, () = stop.cancelled() => return Err(Trouble(String::new(), String::new())) };
    match end {
        Err(_) => Err(Trouble::from("No activity on the Tailscale page for ten minutes. Try again.".to_string())),
        Ok(Err(e)) => Err(Trouble("Tailscale can't be started on this PC.".into(), e.to_string())),
        Ok(Ok(s)) if s.success() => Ok(()),
        Ok(Ok(_)) => Err(said_no(&all)),
    }
}
/// A plain https link in what it printed. `of`: only from there.
fn link(text: &str, of: &str) -> Option<String> {
    text.match_indices("https://").find_map(|(i, _)| {
        let t: &str = text.get(i..)?.split(|c: char| !(c.is_ascii_alphanumeric() || "/_-.?=&%~+:#".contains(c))).next()?;
        let t = t.trim_end_matches('.');
        let u = reqwest::Url::parse(t).ok()?;
        let host = u.host_str()?;
        (t.len() <= 300 && u.username().is_empty() && (of.is_empty() || host == of || host.strip_suffix(of).is_some_and(|h| h.ends_with('.')))).then(|| t.to_string())
    })
}

// ---- what it says
#[derive(Debug, Clone, Default, PartialEq)]
struct Net { state: String, name: String, /// This computer's name in the tailnet, whole.
    host: String, devices: Vec<Device> }
#[derive(Debug, Clone, PartialEq)]
struct Device { name: String, os: String, online: bool, ips: Vec<IpAddr> }
/// `tailscale status --json`. None: that is not what this is. Whatever is missing or odd in it is left out; one strange device never costs the
/// rest (finding 25). Only those that can open Northstar are listed: a shared one or a rented exit is none of them.
fn read_status(text: &str, rules: &Rules) -> Option<Net> {
    let v: Value = serde_json::from_str(text.trim().trim_start_matches('\u{feff}')).ok()?;
    let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().trim().to_string();
    let state = Some(s(&v, "BackendState")).filter(|s| !s.is_empty())?;
    let me = v.get("Self").unwrap_or(&Value::Null);
    let id = |v: &Value| v.get("UserID").map(|i| i.as_str().map_or_else(|| i.to_string(), str::to_string)).unwrap_or_default();
    let login = |i: &str| v.get("User").and_then(|u| u.get(i)).map(|u| s(u, "LoginName").to_lowercase()).unwrap_or_default();
    let tagged = |v: &Value| v.get("Tags").and_then(Value::as_array).is_some_and(|t| !t.is_empty());
    let (mine, all) = (id(me), rules.tailnet_allowed.iter().any(|a| a == "*"));
    let first = |h: &str| h.split('.').next().unwrap_or_default().to_string();
    let mut devices: Vec<Device> = v.get("Peer").and_then(Value::as_object).into_iter().flatten().filter_map(|(_, p)| {
        let u = id(p);
        let may = if tagged(p) { all && !p.get("Tags").is_some_and(|t| t.to_string().contains("mullvad")) } else { all || (!u.is_empty() && u == mine && !tagged(me)) || rules.tailnet_allowed.contains(&login(&u)) };
        // An iPhone calls itself localhost. Then its name in the tailnet is the one you know.
        let name = Some(s(p, "HostName")).filter(|n| !n.is_empty() && !n.eq_ignore_ascii_case("localhost")).unwrap_or_else(|| first(&s(p, "DNSName")));
        let ips = p.get("TailscaleIPs").and_then(Value::as_array).into_iter().flatten().filter_map(|i| i.as_str()?.parse().ok()).collect();
        (may && !name.is_empty()).then(|| Device { name: name.chars().take(63).collect(), os: s(p, "OS").chars().take(20).collect(), online: p.get("Online") == Some(&Value::Bool(true)), ips })
    }).collect();
    devices.sort_by_key(|d| (!d.online, d.name.to_lowercase()));
    devices.truncate(30);
    let host = s(me, "DNSName").trim_end_matches('.').to_lowercase();
    let host = if host.contains('.') && host.len() <= 253 && host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') { host } else { String::new() };
    Some(Net { state, name: s(me, "HostName").chars().take(63).collect(), host, devices })
}
/// Who has a port of this computer's address in the tailnet.
#[derive(Debug, Clone, PartialEq)]
enum Port { Free, /// Northstar. Others: something else is there too, on addresses below it.
    Ours { others: bool }, /// Something else, and what.
    Taken(String) }
/// `tailscale serve status --json`: what is shared on `port` of `host`. Entries under a name that this computer no longer has reach nobody.
fn read_port(v: &Value, host: &str, port: u16, ours: &[u16]) -> Port {
    let short = |t: &str| t.chars().filter(|c| !c.is_control()).take(120).collect::<String>();
    let (mut found, end) = (Port::Free, format!(":{port}"));
    // One that somebody holds open in a window is in a list of its own.
    for c in std::iter::once(v).chain(v.get("Foreground").and_then(Value::as_object).into_iter().flat_map(Map::values)) {
        if let Some(to) = c.get("TCP").and_then(|t| t.get(port.to_string())).and_then(|t| t.get("TCPForward")).and_then(Value::as_str).filter(|t| !t.is_empty()) { return Port::Taken(short(to)); }
        for (name, w) in c.get("Web").and_then(Value::as_object).into_iter().flatten() {
            let Some(name) = name.strip_suffix(&end) else { continue };
            if !host.is_empty() && !name.eq_ignore_ascii_case(host) { continue; }
            let Some(h) = w.get("Handlers").and_then(Value::as_object) else { continue };
            let Some(top) = h.get("/") else { continue }; // Northstar beside it takes nothing away
            let to = ["Proxy", "Path", "Redirect", "Text"].iter().map(|k| json::text(top.get(*k))).find(|t| !t.is_empty()).unwrap_or("something else");
            let at = to.trim_start_matches("https+insecure://").trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/');
            if ours.iter().any(|p| ["127.0.0.1", "localhost"].iter().any(|h| at == format!("{h}:{p}"))) { found = Port::Ours { others: h.len() > 1 }; } else { return Port::Taken(short(to)); }
        }
    }
    found
}
fn read_funnel(v: &Value) -> bool { v.get("AllowFunnel").and_then(Value::as_object).is_some_and(|f| f.values().any(|x| x == &Value::Bool(true))) }

/// Everything about it, right now.
struct Now { step: &'static str, net: Net, page: Port, code: Port, funnel: bool, trouble: Option<Trouble> }
async fn look(door: &Door) -> Now {
    let none = |step, trouble| Now { step, net: Net::default(), page: Port::Free, code: Port::Free, funnel: false, trouble };
    if program().is_none() { return none("install", None); }
    let (a, b) = tokio::join!(ask(&["status", "--json"], ASK), ask(&["serve", "status", "--json"], ASK));
    let net = match a.and_then(|t| read_status(&t, &door.settings.rules()).ok_or_else(|| Trouble("The response from Tailscale can't be read.".into(), t.chars().take(300).collect()))) { Ok(n) => n, Err(t) => return none("unknown", Some(t)) };
    let step = match net.state.as_str() { "NeedsLogin" | "NoState" => "sign-in", "NeedsMachineAuth" => "approve", "Stopped" => "start", "Running" => "share", _ => "wait" };
    if step != "share" { return Now { net, ..none(step, None) }; }
    // What is shared can't be read: then nothing may be shared either, or it could take somebody's place. An empty answer is an empty list.
    let served = match b.map(|t| if t.trim().is_empty() { Some(Value::Null) } else { serde_json::from_str(t.trim()).ok() }) { Ok(Some(v)) => v, Ok(None) => return Now { net, ..none("unknown", Some(Trouble::from("The Tailscale sharing settings of this PC can't be read.".to_string()))) }, Err(t) => return Now { net, ..none("unknown", Some(t)) } };
    if net.host.is_empty() { return Now { net, ..none("unknown", Some(Trouble::from("Tailscale has no name for this PC. Enable MagicDNS on the Tailscale page, under DNS.".to_string()))) }; }
    let port = door.manage.remote.port.load(SeqCst);
    let (page, code) = (read_port(&served, &net.host, PAGE, &[port]), read_port(&served, &net.host, CODE, &[GATE]));
    let code = if code == Port::Taken(format!("http://127.0.0.1:{OPENCODE}")) { Port::Free } else { code };
    Now { step: match page { Port::Free => "share", Port::Ours { .. } => "on", Port::Taken(_) => "taken" }, net, page, code, funnel: read_funnel(&served), trouble: None }
}

// ---- what the page gets
/// What a device is, in one word. Tailscale knows its system, the browser says more.
fn kind(os: &str, agent: &str) -> &'static str {
    let (o, a) = (os.to_ascii_lowercase(), |t: &str| agent.contains(t));
    if a("iPhone") { "iPhone" } else if a("iPad") || (o == "ios" && a("Macintosh")) { "iPad" } else if o == "android" || a("Android") { if a("Android") && !a("Mobile") { "Android tablet" } else { "Android phone" } }
    else if o == "ios" { "iPhone or iPad" } else if o == "macos" || a("Macintosh") { "Mac" } else if o == "windows" || a("Windows") { "Windows computer" } else { "device" }
}
async fn view(door: &Arc<Door>, who: &Caller) -> Value { let n = look(door).await; shown(door, who, n).await }
async fn shown(door: &Arc<Door>, who: &Caller, n: Now) -> Value {
    let r = &door.manage.remote;
    // Shared, but Northstar doesn't answer to that name yet: a share from before that was cut off in the middle (finding 69).
    if n.step == "on" && let Err(t) = known(door, &n.net.host).await { log::line(&format!("the remote connection: {t}")); }
    let Ok(mut s) = r.state.lock() else { return Value::Null };
    // Done since, some other way.
    let done = match &s.trouble { Some(("sign-in", _)) => matches!(n.step, "share" | "on" | "taken"), Some(("share", _)) => n.step == "on" && matches!(n.code, Port::Ours { .. }), Some(("stop", _)) => n.step == "share", _ => false };
    if done { s.trouble = None; }
    let devices: Vec<Value> = n.net.devices.iter().map(|d| { let c = d.ips.iter().find_map(|i| s.came.get(i)); json!({ "name": d.name, "kind": kind(&d.os, c.map_or("", |c| c.agent.as_str())), "online": d.online, "at": c.map(|c| c.at) }) }).collect();
    let phone = s.phone.and_then(|ip| s.came.get(&ip).map(|c| (n.net.devices.iter().find(|d| d.ips.contains(&ip)), c))).map(|(d, c)| json!({ "kind": kind(d.map_or("", |d| d.os.as_str()), &c.agent), "name": d.map_or("", |d| d.name.as_str()), "at": c.at }));
    let t = if n.step == "taken" { Some(taken(&n.page)) } else { s.trouble.as_ref().map(|t| t.1.clone()).or(n.trouble) };
    json!({
        "own": true, "here": here(who), "step": n.step, "name": n.net.name, "host": n.net.host, "address": if n.step == "on" { format!("https://{}/", n.net.host) } else { String::new() },
        "code": match &n.code { Port::Ours { .. } => "on", Port::Free => "off", Port::Taken(_) => "taken" }, "taken": if let Port::Taken(t) = &n.page { t.as_str() } else { "" }, "funnel": n.funnel,
        "devices": devices, "phone": phone, "waits": s.waits, "busy": s.busy, "link": s.link, "error": t.as_ref().map_or("", |t| t.0.as_str()), "details": t.as_ref().map_or("", |t| t.1.as_str()),
    })
}
/// Every open page hears that something is different and asks again. What it is stays out of the news, because not every device may read it.
fn tell(door: &Door) {
    let Ok(mut s) = door.manage.remote.state.lock() else { return };
    s.turn += 1;
    let v = if s.busy.is_empty() && !s.waits { Value::Null } else { json!({ "n": s.turn, "busy": s.busy, "waits": s.waits }) };
    drop(s);
    door.manage.works(&door.live, "remote", v);
}
/// The device's address on the tailnet. The last one is Tailscale's own word (access.rs).
pub fn address(h: &HeaderMap) -> Option<IpAddr> { h.get("x-forwarded-for")?.to_str().ok()?.rsplit(',').next()?.trim().parse().ok() }
/// Somebody came in through the tailnet (main.rs, every request). The first one since the page began to wait is the phone, when it is yours and
/// not the one that the page is open on.
pub fn came(door: &Door, who: &Caller, h: &HeaderMap) {
    let Some(ip) = address(h) else { return };
    if door.settings.is_here(&ip.to_string()) { return; }
    let (mine, agent) = (own(door, who), h.get("user-agent").and_then(|v| v.to_str().ok()).unwrap_or_default());
    let Ok(mut s) = door.manage.remote.state.lock() else { return };
    if s.came.len() > 60 { s.came.clear(); }
    s.came.insert(ip, Came { at: now(), agent: agent.chars().take(300).collect() });
    let first = s.waits && mine && !s.asks.contains(&ip);
    if first { (s.waits, s.phone) = (false, Some(ip)); }
    drop(s);
    if first { tell(door); }
}

// ---- the steps
/// This computer's name in the tailnet becomes one that Northstar answers to: here at once, for Code's gate through the file, and the gateway
/// is told. A name that somebody wrote there by hand, and that is no tailnet name, stays.
async fn known(door: &Arc<Door>, host: &str) -> Result<(), String> {
    let was = door.settings.rules().public_host.to_lowercase();
    if was == host || !(was.is_empty() || was.ends_with(".ts.net")) { return Ok(()); }
    let (root, h) = (door.settings.root.clone(), host.to_string());
    tokio::task::spawn_blocking(move || config::change(&root, "northstar.json", |c| { c.insert("publicHost".into(), h.into()); Ok(()) })).await.map_err(|e| e.to_string())??;
    log::line("the remote connection: Northstar answers to this computer's name in the tailnet");
    let (d, h) = (door.clone(), host.to_string());
    tokio::spawn(async move { d.tell("/gw/inside/host", &json!({ "host": h })).await; });
    Ok(())
}
/// Shares both: the page, and Code, which has a port of its own (finding 59). What something else has already is never taken (finding 117).
async fn share(door: &Arc<Door>, stop: &CancellationToken) -> Result<(), Trouble> {
    let n = look(door).await;
    match (n.step, n.trouble) { ("share" | "on", _) => {} ("taken", _) => return Err(Trouble(String::new(), String::new())), // the page says so for as long as it is so
         (_, Some(t)) => return Err(t), _ => return Err(Trouble::from("Sign in to Tailscale first.".to_string())) }
    let port = door.manage.remote.port.load(SeqCst);
    let serve = async |at: u16, to: u16| { let (a, b) = (format!("--https={at}"), format!("http://127.0.0.1:{to}")); follow(&["serve", "--bg", "--yes", &a, &b], stop, |l| if let Some(u) = link(l, "tailscale.com") { show(door, stop, u); }).await };
    if n.page == Port::Free { serve(PAGE, port).await?; }
    // It is shared now: whatever comes next, this name has to be known.
    known(door, &n.net.host).await?;
    settings::refresh_owner(&door.settings).await;
    if n.code == Port::Free { serve(CODE, GATE).await.map_err(|t| if t.0.is_empty() { t } else { Trouble("Northstar is available remotely. Code is not.".into(), format!("{}\n{}", t.0, t.1)) })?; }
    if let Ok(mut s) = door.manage.remote.state.lock() { (s.waits, s.phone, s.asks) = (true, None, Vec::new()); }
    Ok(())
}
fn taken(p: &Port) -> Trouble { let what = if let Port::Taken(t) = p { t.as_str() } else { "something else" }; Trouble::from(format!("Another service already uses this PC's Tailscale address ({what}). Stop it or assign it another port, then try again.")) }
/// Takes away only what leads to Northstar.
async fn unshare(door: &Arc<Door>) -> Result<(), Trouble> {
    let n = look(door).await;
    for (at, p) in [(PAGE, &n.page), (CODE, &n.code)] {
        let a = format!("--https={at}");
        match p { Port::Ours { others: false } => { ask(&["serve", &a, "off"], DO).await?; } Port::Ours { others: true } => { ask(&["serve", &a, "--set-path=/", "off"], DO).await?; } _ => {} }
    }
    if let Ok(mut s) = door.manage.remote.state.lock() { s.waits = false; s.phone = None; }
    Ok(())
}
async fn sign_in(door: &Arc<Door>, stop: &CancellationToken) -> Result<(), Trouble> {
    // With the first one this computer stays connected while nobody is signed in to Windows. Not everybody may set that.
    let mut end = Ok(());
    for args in [&["up", "--json", "--unattended"][..], &["up", "--json"][..]] {
        let mut shown = false;
        end = follow(args, stop, |l| if l.contains("\"AuthURL\"") && let Some(u) = link(l, "") { shown = true; show(door, stop, u); }).await;
        if end.is_ok() || shown || stop.is_cancelled() { break; }
    }
    end?;
    settings::refresh_owner(&door.settings).await; // or your own phone would be a stranger
    Ok(())
}
/// Waits until the program is there. Installing it is Windows' own window, with its question for the administrator.
async fn install(stop: &CancellationToken) -> Result<(), Trouble> {
    for _ in 0..PERSON.as_secs() * 3 {
        if program().is_some() && ask(&["status", "--json"], ASK).await.is_ok() { return Ok(()); }
        tokio::select! { () = tokio::time::sleep(Duration::from_secs(1)) => {}, () = stop.cancelled() => break }
    }
    Ok(()) // nobody did it: then it is still the first step, and nothing went wrong
}
fn show(door: &Door, step: &CancellationToken, u: String) {
    let Ok(mut s) = door.manage.remote.state.lock() else { return };
    if step.is_cancelled() || s.link == u { return; }
    s.link = u;
    drop(s);
    tell(door);
}
const HALF: &str = "manage/remote.json";
/// Runs a step on its own. A step that only waits for the person makes way for the next press; one that works doesn't.
fn begin(door: &Arc<Door>, what: &'static str) -> Result<(), super::No> {
    let stop = CancellationToken::new();
    {
        let mut s = door.manage.remote.state.lock().map_err(|_| no(500, "This isn't possible right now."))?;
        if !matches!(s.busy, "" | "install" | "sign-in") && s.link.is_empty() { return Err(no(409, "The previous step is still running. Try again in a moment.")); }
        s.stop.cancel();
        (s.busy, s.stop, s.link, s.trouble) = (what, stop.clone(), String::new(), None);
    }
    log::line(&format!("the remote connection: {what}"));
    let d = door.clone();
    tokio::spawn(async move {
        tell(&d);
        let half = d.settings.root.join(HALF);
        // Until it is done. If Northstar ends meanwhile, the next start goes on with it.
        if what == "share" { let h = half.clone(); let _ = tokio::task::spawn_blocking(move || write_whole(&h, b"{\"sharing\":true}")).await; }
        let r = match what { "share" => share(&d, &stop).await, "stop" => unshare(&d).await, "sign-in" => sign_in(&d, &stop).await, _ => install(&stop).await };
        if stop.is_cancelled() { if what == "share" && d.manage.remote.state.lock().is_ok_and(|s| s.busy != "share") { let _ = tokio::fs::remove_file(half).await; } return; }
        if what == "share" { let _ = tokio::fs::remove_file(half).await; }
        if let Err(t) = &r { log::line(&format!("the remote connection: {what}: {} {}", t.0, t.1.replace('\n', " "))); }
        if let Ok(mut s) = d.manage.remote.state.lock() { (s.busy, s.link, s.trouble) = ("", String::new(), r.err().filter(|t| !t.0.is_empty()).map(|t| (what, t))); }
        tell(&d);
    });
    Ok(())
}
/// At the start of Northstar: finishes a share that was cut off. Tailscale itself may start later than Northstar.
pub fn start(door: &Arc<Door>, port: u16) {
    door.manage.remote.port.store(port, SeqCst);
    if !super::on(door) || program().is_none() { return; }
    let d = door.clone();
    tokio::spawn(async move {
        let half = d.settings.root.join(HALF);
        for wait in [0, 5, 10, 20, 30, 60, 60, 120, 300] {
            tokio::time::sleep(Duration::from_secs(wait)).await;
            let n = look(&d).await;
            if !matches!(n.step, "share" | "on" | "taken") { continue; }
            if half.exists() { if let Err(e) = begin(&d, "share") { log::line(&e.1); } } else if n.step == "on" && let Err(t) = known(&d, &n.net.host).await { log::line(&format!("the remote connection: {t}")); }
            return;
        }
    });
}

/// `from`: the address of the device that asks, when it comes through the tailnet.
pub async fn answer(door: &Arc<Door>, a: &Ask<'_>, from: Option<IpAddr>) -> Said {
    if a.path != "remote" { return Err(no(404, "not found")); }
    // Another account that you let in gets to see none of it.
    if !own(door, a.who) { return Ok(json!({ "own": false })); }
    if a.post {
        let what = match a.text("do") { "install" => "install", "sign-in" => "sign-in", "share" => "share", "stop" => "stop", "check" => "check", _ => return Err(no(400, "Send do: install, sign-in, share, stop or check.")) };
        if what == "check" {
            let n = look(door).await;
            // A device has two addresses there (100.x and fd7a:...), and its next request may come from either.
            let asks = from.filter(|_| !here(a.who)).map(|ip| n.net.devices.iter().find(|d| d.ips.contains(&ip)).map_or(vec![ip], |d| d.ips.clone())).unwrap_or_default();
            if let Ok(mut s) = door.manage.remote.state.lock() { (s.waits, s.phone, s.asks) = (true, None, asks); }
            tell(door);
            return Ok(shown(door, a.who, n).await);
        }
        if !here(a.who) { return Err(no(403, "Available only on the PC that runs Northstar.")); }
        if what != "install" && program().is_none() { return Err(no(409, "Tailscale is not installed on this PC.")); }
        begin(door, what)?;
    }
    Ok(view(door, a.who).await)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    fn rules(l: &[&str]) -> Rules { Rules { tailnet_owner: "you@example.test".into(), tailnet_allowed: l.iter().map(|s| s.to_string()).collect(), ..Rules::default() } }
    /// Finding 25: several devices, none online, and fields that are odd or missing.
    #[test]
    fn many_devices_and_none_of_them_as_expected() {
        let v = json!({ "BackendState": "Running", "Self": { "HostName": "TEST-PC", "DNSName": "Test-PC.example.ts.net.", "UserID": 7, "Tags": null }, "User": { "7": { "LoginName": "you@example.test" }, "8": { "LoginName": "Friend@example.test" }, "9": null },
            "Peer": { "a": { "HostName": "localhost", "DNSName": "my-phone.example.ts.net.", "OS": "iOS", "UserID": 7, "Online": false, "TailscaleIPs": ["fd00::1", "x", 5] }, "b": { "HostName": "Laptop", "OS": "windows", "UserID": "7", "Online": false, "LastSeen": "0001-01-01T00:00:00Z" }, "c": null, "d": [], "e": { "UserID": 7 }, "f": { "HostName": "theirs", "UserID": 8, "Online": true },
                "g": { "HostName": "exit", "UserID": 9, "Tags": ["tag:mullvad-exit-node"], "Online": true }, "h": { "HostName": "tv", "UserID": 7, "Online": "yes", "OS": null, "TailscaleIPs": null } } });
        let names = |r: &Rules| read_status(&v.to_string(), r).unwrap().devices.iter().map(|d| d.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&rules(&[])), ["Laptop", "my-phone", "tv"]);
        assert_eq!(names(&rules(&["friend@example.test"])), ["theirs", "Laptop", "my-phone", "tv"]);
        assert_eq!(names(&rules(&["*"])), ["theirs", "Laptop", "my-phone", "tv"], "a rented exit is no device of yours");
        let n = read_status(&v.to_string(), &rules(&[])).unwrap();
        assert_eq!((n.state.as_str(), n.name.as_str(), n.host.as_str(), n.devices[1].ips.len()), ("Running", "TEST-PC", "test-pc.example.ts.net", 1));
        for (t, some) in [("", false), ("not json", false), ("{\"x\":1}", false), (r#"{"BackendState":"NeedsLogin","Self":null,"Peer":null}"#, true), (r#"{"BackendState":"Running","Self":{"DNSName":"a b/x."},"Peer":[]}"#, true)] { let n = read_status(t, &rules(&[])); assert!(n.is_some() == some && n.is_none_or(|n| n.host.is_empty() && n.devices.is_empty()), "{t}"); }
    }
    #[test]
    fn who_has_the_port() {
        let web = |port: u16, h: Value| json!({ "TCP": { port.to_string(): { "HTTPS": true } }, "Web": { format!("pc.example.ts.net:{port}"): { "Handlers": h } } });
        let of = |v: &Value| read_port(v, "pc.example.ts.net", 443, &[1240]);
        for (v, is) in [(Value::Null, Port::Free), (json!({}), Port::Free), (web(8443, json!({ "/": { "Proxy": "http://127.0.0.1:1240" } })), Port::Free),
            (web(443, json!({ "/": { "Proxy": "http://127.0.0.1:1240" } })), Port::Ours { others: false }), (web(443, json!({ "/": { "Proxy": "http://localhost:1240/" }, "/films": { "Proxy": "http://127.0.0.1:8096" } })), Port::Ours { others: true }),
            (web(443, json!({ "/films": { "Proxy": "http://127.0.0.1:8096" } })), Port::Free), (web(443, json!({ "/": { "Proxy": "http://127.0.0.1:12400" } })), Port::Taken("http://127.0.0.1:12400".into())), (web(443, json!({ "/": { "Path": "/a folder" } })), Port::Taken("/a folder".into())),
            (json!({ "TCP": { "443": { "TCPForward": "127.0.0.1:22" } } }), Port::Taken("127.0.0.1:22".into())), (json!({ "Foreground": { "s1": web(443, json!({ "/": { "Text": "hello" } })) } }), Port::Taken("hello".into()))] { assert_eq!(of(&v), is, "{v}"); }
        let old = json!({ "Web": { "old-name.example.ts.net:443": { "Handlers": { "/": { "Proxy": "http://127.0.0.1:1240" } } } } });
        assert_eq!((of(&old), read_port(&old, "", 443, &[1240])), (Port::Free, Port::Ours { others: false }), "a computer that got another name is not shared any more");
        assert!(read_funnel(&json!({ "AllowFunnel": { "pc.example.ts.net:443": true } })) && !read_funnel(&json!({ "AllowFunnel": { "x": false } })) && !read_funnel(&Value::Null));
    }
    #[test]
    fn only_a_plain_link_gets_through() {
        for (t, of, is) in [(r#"  "AuthURL": "https://login.tailscale.com/a/0123456789ab","#, "", Some("https://login.tailscale.com/a/0123456789ab")), ("  https://login.tailscale.com/f/serve?node=n0123.", "tailscale.com", Some("https://login.tailscale.com/f/serve?node=n0123")),
            ("Available: https://pc.example.ts.net/", "tailscale.com", None), ("https://eviltailscale.com/a", "tailscale.com", None), ("https://login.tailscale.com@evil.example/a", "tailscale.com", Some("https://login.tailscale.com")), ("http://login.tailscale.com/a javascript:alert(1)", "", None)] { assert_eq!(link(t, of).as_deref(), is, "{t}"); }
        assert_eq!(link(&format!("https://login.tailscale.com/{}", "a".repeat(300)), ""), None);
    }
    #[test]
    fn what_came_in_has_a_name() {
        for (os, agent, is) in [("iOS", "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0", "iPhone"), ("iOS", "Mozilla/5.0 (Macintosh; Intel Mac OS X", "iPad"), ("iOS", "", "iPhone or iPad"), ("android", "Mozilla/5.0 (Linux; Android 15) Mobile", "Android phone"), ("android", "Mozilla/5.0 (Linux; Android 15)", "Android tablet"), ("windows", "", "Windows computer"), ("macOS", "", "Mac"), ("", "", "device")] { assert_eq!(kind(os, agent), is, "{os} {agent}"); }
    }
}
