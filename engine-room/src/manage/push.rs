//! Notifications on your phone, straight from Northstar (Web Push). A device signs up with the page's own button (web\manage-pings.js) and
//! names an address at the service that its maker runs for this: Apple's for an iPhone, Google's for Android. What is sent there is
//! encrypted for that one device (RFC 8291, `seal`), so the service carries it without being able to read it, and signed with a key made
//! here (VAPID), so nobody else can send in Northstar's name. The device itself says when one arrived (web\sw.js), which is what the
//! three-day trial counts. Today's pings through ntfy (gw\notify.ps1) go on beside it. What may be sent, quiet hours and details are one
//! set of settings for both: config\notify.json.
use super::{Ask, Said, no, own};
use crate::{Door, data::{chats::write_whole, json, now, read_file}, fetch::net::Sent, log, platform};
use axum::http::header;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use ring::{aead, agreement, hkdf, rand::SystemRandom, signature::{self, EcdsaKeyPair, KeyPair}};
use serde_json::{Map, Value, json};
use std::{collections::HashMap, path::Path, sync::{Arc, Mutex, OnceLock, atomic::{AtomicU64, Ordering::SeqCst}}, time::Duration};
use tokio::sync::Notify;

const FILE: &str = "manage/push.json";
const KEY: &str = "secrets/push-key.txt";
/// The reason in the log of connections.
const WHY: &str = "A notification to your phone";
/// The push services ask for somebody to write to when a sender misbehaves: the project, never a person.
const WHO: &str = "https://github.com/TheNeuroDev/Northstar-Studio";
/// How long a service keeps one for a phone that is off.
const KEPT: u32 = 86_400;
/// Before each try, in seconds. A service that is busy may ask for longer.
const TRIES: [u64; 4] = [0, 10, 60, 300];
const MOST: usize = 10;
/// The trial (the owner's decision: 50 over three days, and all of them have to arrive).
const SHOTS: i64 = 50;
const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const TRIAL: i64 = 72 * HOUR;

#[derive(Default)]
pub struct Push {
    store: Mutex<Option<Store>>,
    /// The trial begins, ends or changes.
    wake: Notify,
    /// A device that has the page in front, and when it said so.
    front: Mutex<HashMap<String, std::time::Instant>>, said: Notify,
    /// The last test of each device. Only as long as Northstar runs.
    tests: Mutex<HashMap<String, Test>>,
    turn: AtomicU64, ask: AtomicU64, clock: OnceLock<Clock>,
}
#[derive(Clone, Default)]
struct Test { id: String, sent: i64, came: i64, why: String }

/// The time. A test lets three days pass in seconds, also over a restart (manage\push-clock.json). A finished program never looks for that.
#[derive(Clone, Copy)]
struct Clock { base: i64, speed: i64 }
impl Clock {
    fn of(root: &Path) -> Clock {
        let v: Value = if cfg!(debug_assertions) { std::fs::read(root.join("manage/push-clock.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() } else { Value::Null };
        Clock { base: int(&v, "base"), speed: int(&v, "speed").max(1) }
    }
    fn now(self) -> i64 { self.base + (now() - self.base) * self.speed }
    async fn sleep(self, ms: i64) { tokio::time::sleep(Duration::from_millis((ms.max(0) / self.speed) as u64)).await; }
}
fn clock(door: &Door) -> Clock { *door.manage.push.clock.get_or_init(|| Clock::of(&door.settings.root)) }

// ---- what is kept: Engine\manage\push.json
#[derive(Clone, Debug, Default, PartialEq)]
struct Store { devices: Vec<Device>, trial: Option<Trial> }
#[derive(Clone, Debug, Default, PartialEq)]
struct Device { id: String, endpoint: String, key: String, auth: String, name: String, added: i64, /// The service took the last one, and the device said that it is there.
    ok: i64, came: i64, trouble: String }
#[derive(Clone, Debug, Default, PartialEq)]
struct Trial { id: String, device: String, name: String, from: i64, shots: Vec<Shot>, stopped: i64, /// The device took itself off the list meanwhile.
    gone: bool }
/// `why`: it could not be sent.
#[derive(Clone, Debug, Default, PartialEq)]
struct Shot { at: i64, sent: i64, came: i64, why: String }
fn int(v: &Value, k: &str) -> i64 { v.get(k).and_then(Value::as_i64).unwrap_or(0) }
fn text(v: &Value, k: &str) -> String { json::text(v.get(k)).to_string() }
fn each<T>(v: &Value, k: &str, f: impl Fn(&Value) -> T) -> Vec<T> { v.get(k).and_then(Value::as_array).into_iter().flatten().map(f).collect() }
impl Store {
    fn read(v: &Value) -> Store {
        Store {
            devices: each(v, "devices", |d| Device { id: text(d, "id"), endpoint: text(d, "endpoint"), key: text(d, "key"), auth: text(d, "auth"), name: text(d, "name"), added: int(d, "added"), ok: int(d, "ok"), came: int(d, "came"), trouble: text(d, "trouble") }),
            trial: v.get("trial").filter(|t| t.is_object()).map(|t| Trial { id: text(t, "id"), device: text(t, "device"), name: text(t, "name"), from: int(t, "from"), stopped: int(t, "stopped"), gone: json::yes(t.get("gone")), shots: each(t, "shots", |s| Shot { at: int(s, "at"), sent: int(s, "sent"), came: int(s, "came"), why: text(s, "why") }) }),
        }
    }
    fn write(&self) -> Value {
        json!({ "devices": self.devices.iter().map(|d| json!({ "id": d.id, "endpoint": d.endpoint, "key": d.key, "auth": d.auth, "name": d.name, "added": d.added, "ok": d.ok, "came": d.came, "trouble": d.trouble })).collect::<Vec<_>>(),
            "trial": self.trial.as_ref().map(|t| json!({ "id": t.id, "device": t.device, "name": t.name, "from": t.from, "stopped": t.stopped, "gone": t.gone, "shots": t.shots.iter().map(|s| json!({ "at": s.at, "sent": s.sent, "came": s.came, "why": s.why })).collect::<Vec<_>>() })) })
    }
    fn device(&mut self, id: &str) -> Option<&mut Device> { self.devices.iter_mut().find(|d| d.id == id) }
    fn drop_device(&mut self, id: &str) { self.devices.retain(|d| d.id != id); if let Some(t) = self.trial.as_mut().filter(|t| t.device == id && t.open()) { t.gone = true; } }
}
/// Reads or changes it, in a thread of its own. What changed is on the disk before this answers.
/// Is any device signed up? For the network mode, which knows only the folder.
pub fn devices(root: &Path) -> bool { read_file(&root.join(FILE)).ok().flatten().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).is_some_and(|v| v.get("devices").and_then(Value::as_array).is_some_and(|l| !l.is_empty())) }
const HELD: &str = "Notifications are unavailable in Offline first.";
async fn with<T: Send + 'static>(door: &Arc<Door>, f: impl FnOnce(&mut Store) -> T + Send + 'static) -> Result<T, String> {
    let d = door.clone();
    let r = tokio::task::spawn_blocking(move || {
        let mut s = d.manage.push.store.lock().map_err(|_| "it is in use".to_string())?;
        let at = d.settings.root.join(FILE);
        if s.is_none() { *s = Some(read_file(&at).map_err(|e| e.0)?.map(|b| Store::read(&serde_json::from_slice(&b).unwrap_or_else(|e| { log::line(&format!("{FILE} can't be read, so no device is signed up: {e}")); Value::Null }))).unwrap_or_default()); }
        let Some(is) = s.as_mut() else { return Err("nothing".into()) };
        let was = is.clone();
        let r = f(is);
        if *is != was && let Err(e) = write_whole(&at, is.write().to_string().as_bytes()) { *is = was; return Err(e.0); }
        Ok(r)
    }).await.map_err(|e| e.to_string())?;
    r.inspect_err(|e| log::line(&format!("the notifications: {e}")))
}
fn failed(_: String) -> super::No { no(500, "This can't be read or saved right now.") }
/// The open pages ask again.
fn tell(door: &Door) { door.manage.push.turn.fetch_add(1, SeqCst); news(door); }
fn news(door: &Door) { let p = &door.manage.push; door.manage.works(&door.live, "pings", json!({ "turn": p.turn.load(SeqCst), "ask": p.ask.load(SeqCst) })); }

// ---- the settings, from the file of today's pings (gw\notify.ps1)
struct Rules { quiet: Option<(i64, i64)>, details: bool, off: Vec<String> }
impl Rules {
    fn of(v: &Value) -> Rules {
        let at = |k: &str| { let t = v.pointer(&format!("/quiet/{k}")).and_then(Value::as_str)?; let (h, m) = t.split_once(':')?; Some(h.parse::<i64>().ok()? * 60 + m.parse::<i64>().ok()?) };
        Rules {
            quiet: at("from").zip(at("to")).filter(|_| v.pointer("/quiet/on") == Some(&Value::Bool(true))),
            details: json::yes(v.get("details")) && json::yes(v.get("detailsSet")), // an old file said yes without having been asked
            off: v.get("types").and_then(Value::as_object).into_iter().flatten().filter(|(_, on)| **on == Value::Bool(false)).map(|(k, _)| k.clone()).collect(),
        }
    }
    /// Across midnight when it ends earlier than it begins.
    fn quiet(&self, ms: i64) -> bool {
        let Some((from, to)) = self.quiet else { return false };
        let l = platform::local(ms);
        let m = i64::from(l.hour) * 60 + i64::from(l.minute);
        if from <= to { m >= from && m < to } else { m >= from || m < to }
    }
}
fn rules(door: &Door) -> Rules { Rules::of(&door.settings.config("notify.json")) }

// ---- the message: RFC 8188 and 8291
struct Len(usize);
impl hkdf::KeyType for Len { fn len(&self) -> usize { self.0 } }
fn derive<const N: usize>(salt: &[u8], secret: &[u8], info: &[&[u8]]) -> Option<[u8; N]> {
    let mut b = [0u8; N];
    hkdf::Salt::new(hkdf::HKDF_SHA256, salt).extract(secret).expand(info, Len(N)).ok()?.fill(&mut b).ok()?;
    Some(b)
}
/// One record of aes128gcm: how to open it stands in front.
fn seal(key: &[u8], salt: &[u8; 16], name: &[u8], text: &[u8]) -> Option<Vec<u8>> {
    let k: [u8; 16] = derive(salt, key, &[b"Content-Encoding: aes128gcm\0"])?;
    let n: [u8; 12] = derive(salt, key, &[b"Content-Encoding: nonce\0"])?;
    let mut t = [text, &[2]].concat(); // 2: the last record
    aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_128_GCM, &k).ok()?).seal_in_place_append_tag(aead::Nonce::assume_unique_for_key(n), aead::Aad::empty(), &mut t).ok()?;
    Some([salt.as_slice(), &4096u32.to_be_bytes(), &[u8::try_from(name.len()).ok()?], name, &t].concat())
}
/// What both sides know, from the two public keys and the device's own secret.
fn shared(secret: &[u8], auth: &[u8], device: &[u8], ours: &[u8]) -> Option<[u8; 32]> { derive(auth, secret, &[b"WebPush: info\0", device, ours]) }
/// For one device, with a key that is used once. None: what the device gave is no key.
fn encrypt(key: &str, auth: &str, text: &[u8]) -> Option<Vec<u8>> {
    let (device, auth) = (B64.decode(key).ok().filter(|k| k.len() == 65)?, B64.decode(auth).ok().filter(|a| a.len() == 16)?);
    let once = agreement::EphemeralPrivateKey::generate(&agreement::ECDH_P256, &SystemRandom::new()).ok()?;
    let ours = once.compute_public_key().ok()?;
    let mut salt = [0u8; 16];
    getrandom::fill(&mut salt).ok()?;
    let k = agreement::agree_ephemeral(once, &agreement::UnparsedPublicKey::new(&agreement::ECDH_P256, &device), |s| shared(s, &auth, &device, ours.as_ref())).ok()??;
    seal(&k, &salt, ours.as_ref(), text)
}

// ---- the signature: RFC 8292
/// Northstar's own key pair, made when it is first needed. A new one: no service takes anything for the devices of before.
fn signer(root: &Path) -> Result<(EcdsaKeyPair, bool), String> {
    let (at, alg, rng) = (root.join(KEY), &signature::ECDSA_P256_SHA256_FIXED_SIGNING, SystemRandom::new());
    let had = read_file(&at).map_err(|e| e.0)?.and_then(|b| B64.decode(b.trim_ascii()).ok()).and_then(|b| EcdsaKeyPair::from_pkcs8(alg, &b, &rng).ok());
    if let Some(k) = had { return Ok((k, false)); }
    let b = EcdsaKeyPair::generate_pkcs8(alg, &rng).map_err(|e| e.to_string())?;
    write_whole(&at, B64.encode(b.as_ref()).as_bytes()).map_err(|e| e.0)?;
    Ok((EcdsaKeyPair::from_pkcs8(alg, b.as_ref(), &rng).map_err(|e| e.to_string())?, true))
}
/// `until`: in seconds. The services take a day at most.
fn signed(k: &EcdsaKeyPair, to: &str, until: i64) -> Option<String> {
    let t = format!("{}.{}", B64.encode(br#"{"typ":"JWT","alg":"ES256"}"#), B64.encode(json!({ "aud": to, "exp": until, "sub": WHO }).to_string()));
    Some(format!("vapid t={t}.{}, k={}", B64.encode(k.sign(&SystemRandom::new(), t.as_bytes()).ok()?), B64.encode(k.public_key())))
}
/// The public half, for the page: a device signs up for messages from this key alone.
async fn public(door: &Arc<Door>) -> Result<String, String> {
    let root = door.settings.root.clone();
    let (k, new) = tokio::task::spawn_blocking(move || signer(&root)).await.map_err(|e| e.to_string())??;
    if new { with(door, |s| for id in s.devices.iter().map(|d| d.id.clone()).collect::<Vec<_>>() { s.drop_device(&id); }).await?; }
    Ok(B64.encode(k.public_key()))
}

// ---- the way there
/// Who carries it. None: that is no address of a push service we know, and nothing is ever sent there.
fn carrier(endpoint: &str) -> Option<(&'static str, String)> {
    let u = reqwest::Url::parse(endpoint).ok().filter(|u| endpoint.len() <= 2000 && u.scheme() == "https" && u.port().is_none() && u.username().is_empty() && u.password().is_none())?;
    let h = u.host_str()?;
    let who = match h { "web.push.apple.com" => "Apple", "fcm.googleapis.com" => "Google", "updates.push.services.mozilla.com" => "Mozilla", h if h.ends_with(".notify.windows.com") => "Microsoft", _ => return None };
    Some((who, format!("https://{h}")))
}
#[derive(Debug, PartialEq)]
enum End { Went, /// The device is not signed up any more.
    Gone, /// The service doesn't take it. For the person.
    No(String), /// It can't be reached: nobody's fault but the connection's.
    Away(String) }
/// Sends one, and tries again where that can help. When it went, by this clock.
async fn deliver(door: &Arc<Door>, device: &str, id: &str, what: &Value, quiet: bool) -> (End, i64) {
    let (c, mut longer) = (clock(door), 0);
    let mut why = End::Away("No response.".into());
    for wait in TRIES {
        c.sleep(1000 * (wait.max(longer) as i64)).await;
        if crate::network::offline(&door.settings.root) { return (End::Away(HELD.into()), c.now()); } // a delivery test goes on with this one in Connected
        let id2 = device.to_string();
        let Ok(d) = with(door, move |s| s.device(&id2).cloned()).await else { return (End::No("The registered devices can't be read.".into()), c.now()) };
        let (Some(d), Some(net)) = (d, door.fetch.as_ref().map(|f| f.net.clone())) else { return (End::Gone, c.now()) };
        let (root, text) = (door.settings.root.clone(), json::write(what));
        let made = tokio::task::spawn_blocking(move || { let (by, to) = carrier(&d.endpoint)?; Some((by, signed(&signer(&root).ok()?.0, &to, now() / 1000 + 43_200)?, encrypt(&d.key, &d.auth, text.as_bytes())?, d.endpoint)) }).await.ok().flatten();
        let Some((by, sign, body, to)) = made else { return (End::No("Encryption for this device failed. Turn notifications off and on again there.".into()), c.now()) };
        // Topic: one that still waits there is replaced by the same one sent again, so a try too many is never seen twice.
        let more = [(header::AUTHORIZATION.as_str(), sign.as_str()), ("content-encoding", "aes128gcm"), ("content-type", "application/octet-stream"), ("ttl", &KEPT.to_string()), ("urgency", if quiet { "low" } else { "high" }), ("topic", id)];
        let at = c.now();
        let end = net.send(&to, &more, body, WHY).await;
        (why, longer) = match end {
            Ok(Sent { code: 200..=299, .. }) => { let d = device.to_string(); let _ = with(door, move |s| if let Some(d) = s.device(&d) { d.ok = at; d.trouble.clear(); }).await; return (End::Went, at); }
            Ok(Sent { code: 404 | 410, .. }) => {
                let d = device.to_string();
                let _ = with(door, move |s| s.drop_device(&d)).await;
                log::line("a device is not signed up for notifications any more");
                door.manage.push.wake.notify_one();
                tell(door);
                return (End::Gone, at);
            }
            Ok(Sent { code: 408 | 429 | 500..=599, wait, .. }) => (End::No(format!("{by}'s push service was busy.")), wait.map_or(0, |w| w.as_secs().min(900))),
            Ok(Sent { code, says, .. }) => { log::line(&format!("{by} doesn't take a notification: {code} {says}")); why = End::No(format!("{by}'s push service rejected it (HTTP {code}).")); break; }
            Err(f) => (if f.again { End::Away(f.say) } else { End::No(f.say) }, 0),
        };
    }
    let (End::No(t) | End::Away(t)) = &why else { return (why, c.now()) };
    let (d, t) = (device.to_string(), t.clone());
    log::line(&format!("a notification was not sent: {t}"));
    let _ = with(door, move |s| if let Some(d) = s.device(&d) { d.trouble = t; }).await;
    (why, c.now())
}

// ---- something happened
/// `kind`: as in the settings (studio, codeDone, codeAsk, agent). `text` says what kind of thing it is, `detail` names it.
pub struct Ping { pub kind: String, pub text: String, pub detail: String, /// The section that a press opens.
    pub go: &'static str }
fn section(view: &str) -> &'static str { match view { "code" => "code", "studio" => "studio", "archive" | "gallery" => "gallery", "manage" => "manage", _ => "" } }
/// To every device that is signed up, and has not the page in front.
pub fn send(door: &Arc<Door>, p: Ping) {
    if !super::on(door) || crate::network::offline(&door.settings.root) { return; }
    let d = door.clone();
    tokio::spawn(async move {
        let r = rules(&d);
        if r.off.contains(&p.kind) { return; }
        let Ok(all) = with(&d, |s| s.devices.iter().map(|d| d.id.clone()).collect::<Vec<_>>()).await else { return };
        if all.is_empty() { return; }
        let front = in_front(&d, &all).await;
        let quiet = r.quiet(clock(&d).now());
        let detail: String = if r.details { p.detail.split_whitespace().collect::<Vec<_>>().join(" ") } else { String::new() };
        let detail = if detail.chars().count() > 300 { detail.chars().take(300).chain(['\u{2026}']).collect() } else { detail };
        for device in all.into_iter().filter(|i| !front.contains(i)) {
            let (d, id) = (d.clone(), format!("p-{device}-{}", some(4)));
            let what = json!({ "id": id, "title": p.text, "body": detail, "go": p.go, "silent": quiet });
            tokio::spawn(async move { deliver(&d, &device, &id, &what, quiet).await; tell(&d); });
        }
    });
}
fn some(n: usize) -> String { let mut b = vec![0u8; n]; let _ = getrandom::fill(&mut b); b.iter().map(|b| format!("{b:02x}")).collect() }
/// Which devices show Northstar right now. Only the page itself knows (web\frame.js): it is asked, and has a moment to say so. A phone that
/// was locked a second ago says nothing, whatever its connection still looks like.
async fn in_front(door: &Arc<Door>, all: &[String]) -> Vec<String> {
    if !door.live.watched() { return Vec::new(); }
    let (p, since) = (&door.manage.push, std::time::Instant::now());
    let mine = now() as u64;
    p.ask.store(mine, SeqCst);
    news(door);
    let here = || p.front.lock().map(|f| all.iter().filter(|i| f.get(*i).is_some_and(|t| *t >= since)).cloned().collect::<Vec<_>>()).unwrap_or_default();
    let _ = tokio::time::timeout(Duration::from_millis(1500), async { loop { let n = p.said.notified(); if here().len() == all.len() { return; } n.await; } }).await;
    if p.ask.compare_exchange(mine, 0, SeqCst, SeqCst).is_ok() { news(door); }
    here()
}
/// Something made in Studio came to its end (main.rs). `why`: it didn't work.
pub fn made(door: &Arc<Door>, j: &crate::data::jobs::Job, why: Option<&str>) {
    let (one, many) = match j.kind.as_str() { "img_gen" => ("A picture", "pictures"), "vid_gen" => ("A video", "videos"), "upscale" => ("An upscaled picture", "upscaled pictures"), "voice" => ("A voice clip", "voice clips"), "music" => ("A song", "songs"), _ => ("A Studio job", "things you made") };
    let l = j.made();
    let text = match (why, l.len()) { (Some(_), _) => format!("{one} could not be made"), (_, 0 | 1) => format!("{one} is ready"), (_, n) => format!("{n} {many} are ready") };
    let (d, why) = (door.clone(), why.map(str::to_string));
    tokio::task::spawn_blocking(move || {
        let of = l.first().and_then(|i| d.data.as_ref()?.gallery_entry(i).ok()?).map(|e| text_of(&e)).unwrap_or_default();
        send(&d, Ping { kind: "studio".into(), text, go: if why.is_some() { "studio" } else { "gallery" }, detail: why.unwrap_or(of) });
    });
}
fn text_of(e: &Value) -> String { json::text(e.get("prompt")).to_string() }
/// A model came, or didn't.
pub fn fetched(door: &Arc<Door>, name: &str, why: &str) { if !name.is_empty() { send(door, Ping { kind: "studio".into(), text: if why.is_empty() { "A model is ready" } else { "A model could not be downloaded" }.into(), detail: if why.is_empty() { name.into() } else { format!("{name}: {why}") }, go: "manage" }); } }
/// What only the gateway knows of: Code, Clip, 3D models (gw\notify.ps1, through engines\inside.rs).
pub fn told(door: &Arc<Door>, v: &Map<String, Value>) {
    let t = |k: &str| json::text(v.get(k)).to_string();
    if !t("text").is_empty() { send(door, Ping { kind: t("type"), text: t("text").chars().take(120).collect(), detail: t("detail"), go: section(&t("view")) }); }
}

// ---- the trial
impl Trial {
    /// Spread evenly over three days, without the quiet hours.
    fn new(d: &Device, from: i64, r: &Rules) -> Trial {
        let all: Vec<i64> = (0..TRIAL / (5 * MINUTE)).map(|n| from + n * 5 * MINUTE).collect();
        let loud: Vec<i64> = all.iter().copied().filter(|t| !r.quiet(*t)).collect();
        let l = if loud.is_empty() { all } else { loud };
        let shots = (0..SHOTS).filter_map(|n| l.get((n * (l.len() as i64 - 1) / (SHOTS - 1)) as usize)).map(|at| Shot { at: *at, ..Shot::default() }).collect();
        Trial { id: some(3), device: d.id.clone(), name: d.name.clone(), from, shots, stopped: 0, gone: false }
    }
    fn open(&self) -> bool { self.stopped == 0 && !self.gone && self.next().is_some() }
    fn next(&self) -> Option<(usize, &Shot)> { self.shots.iter().enumerate().find(|(_, s)| s.sent == 0) }
    /// How long until the next one is due. Those that Northstar missed while it was off come two minutes apart, not all at once.
    fn wait(&self, now: i64, r: &Rules) -> Option<i64> {
        if !self.open() { return None; }
        let last = self.shots.iter().map(|s| s.sent).max().unwrap_or(0);
        let at = self.next()?.1.at.max(last + 2 * MINUTE);
        Some(if at > now { at - now } else if r.quiet(now) { 5 * MINUTE } else { 0 })
    }
    fn view(&self, now: i64) -> Value {
        let (sent, came) = (self.shots.iter().filter(|s| s.sent > 0).count(), self.shots.iter().filter(|s| s.came > 0).count());
        let last = self.shots.iter().map(|s| s.sent).max().unwrap_or(0);
        // The last ones get an hour before the result stands. One that comes even later still counts, and changes it.
        let state = if came as i64 == SHOTS { "all" } else if self.gone { "gone" } else if self.stopped > 0 { "stopped" } else if self.next().is_some() { "runs" } else if now < last + HOUR { "waits" } else { "missing" };
        let missing: Vec<Value> = self.shots.iter().enumerate().filter(|(_, s)| s.sent > 0 && s.came == 0 && (!s.why.is_empty() || now > s.sent + 10 * MINUTE)).map(|(i, s)| json!({ "n": i + 1, "at": s.sent, "why": s.why })).collect();
        json!({ "device": self.name, "of": SHOTS, "sent": sent, "came": came, "missing": missing, "slowest": self.shots.iter().filter(|s| s.came > 0 && s.sent > 0).map(|s| (s.came - s.sent).max(0)).max(), "state": state, "from": self.from, "to": self.shots.last().map(|s| s.at), "next": if state == "runs" { self.next().map(|s| s.1.at) } else { None } })
    }
}
/// Goes on with the trial for as long as Northstar runs, wherever the last start of it left off.
pub fn begin(door: &Arc<Door>) {
    let d = door.clone();
    tokio::spawn(async move {
        let c = clock(&d);
        loop {
            let woken = d.manage.push.wake.notified();
            let r = rules(&d);
            let Ok(due) = with(&d, move |s| s.trial.as_ref().and_then(|t| Some((t.wait(c.now(), &r)?, t.next()?.0, t.id.clone(), t.device.clone())))).await else { c.sleep(MINUTE).await; continue };
            let Some((wait, n, id, device)) = due else { woken.await; continue };
            // Not in one long sleep: a computer that slept meanwhile wakes up with the rest of it.
            if wait > 0 { tokio::select! { () = c.sleep(wait.min(MINUTE.max(c.speed * 20))) => {}, () = woken => {} } continue; }
            let msg = format!("t{id}-{device}-{}", n + 1);
            let (end, at) = deliver(&d, &device, &msg, &json!({ "id": msg, "title": format!("Trial {} of {SHOTS}", n + 1), "body": "Nothing to do: Northstar counts it by itself.", "go": "manage" }), false).await;
            match end {
                End::Gone => {}
                // The computer is offline: that says nothing about the phone. This one is sent once it is back.
                End::Away(_) => c.sleep(5 * MINUTE).await,
                e => { let _ = with(&d, move |s| if let Some(s) = s.trial.as_mut().filter(|t| t.id == id).and_then(|t| t.shots.get_mut(n)) { s.sent = at; if let End::No(t) = e { s.why = t; } }).await; }
            }
            tell(&d);
        }
    });
}

// ---- what the page asks and says
fn device_id(endpoint: &str) -> String { crate::sha256_hex(endpoint.as_bytes()).chars().take(12).collect() }
async fn view(door: &Arc<Door>) -> Said {
    let key = public(door).await.map_err(failed)?;
    let (at, host) = (clock(door).now(), door.settings.rules().public_host);
    let tests = door.manage.push.tests.lock().map(|t| t.clone()).unwrap_or_default();
    with(door, move |s| json!({ "own": true, "key": key, "address": if host.is_empty() { String::new() } else { format!("https://{host}/") },
        "devices": s.devices.iter().map(|d| json!({ "id": d.id, "name": d.name, "by": carrier(&d.endpoint).map_or("", |c| c.0), "added": d.added, "ok": d.ok, "came": d.came, "trouble": d.trouble, "test": tests.get(&d.id).map(|t| json!({ "sent": t.sent, "ms": if t.came > 0 { Some((t.came - t.sent).max(0)) } else { None }, "why": t.why })) })).collect::<Vec<_>>(),
        "trial": s.trial.as_ref().map(|t| t.view(at)) })).await.map_err(failed)
}
async fn sign_up(door: &Arc<Door>, a: &Ask<'_>) -> Result<(), super::No> {
    let (endpoint, key, auth) = (a.text("endpoint").to_string(), a.text("p256dh").to_string(), a.text("auth").to_string());
    if carrier(&endpoint).is_none() { return Err(no(400, "This browser uses an unsupported push service.")); }
    if encrypt(&key, &auth, b"x").is_none() { return Err(no(400, "The key of this device is invalid. Reload the page and try again.")); }
    let name = Some(a.text("name").chars().filter(|c| !c.is_control()).take(40).collect::<String>()).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| "Device".into());
    public(door).await.map_err(failed)?; // a key that is only made now would take this device off again
    let at = clock(door).now();
    with(door, move |s| {
        let id = device_id(&endpoint);
        if s.device(&id).is_none() && s.devices.len() >= MOST { return Err(no(409, "The limit of ten devices is reached. Turn one off first.")); }
        s.devices.retain(|d| d.id != id);
        s.devices.push(Device { id, endpoint, key, auth, name, added: at, ..Device::default() });
        Ok(())
    }).await.map_err(failed)?
}
/// A device says which ones are there. Its clock may be off, and it may only get around to it later: the earlier of both times counts.
async fn came(door: &Arc<Door>, a: &Ask<'_>) -> Result<(), super::No> {
    let now = clock(door).now();
    let l: Vec<(String, i64)> = a.body.get("list").and_then(Value::as_array).into_iter().flatten().take(200).map(|v| (text(v, "id"), int(v, "at"))).collect();
    if let Ok(mut t) = door.manage.push.tests.lock() { for t in t.values_mut() { if t.came == 0 && let Some((_, at)) = l.iter().find(|(i, _)| *i == t.id) { t.came = real(*at, t.sent, now); } } }
    with(door, move |s| for (id, at) in l {
        let mut p = id.split('-');
        let (Some(what), Some(device), Some(n)) = (p.next(), p.next(), p.next()) else { continue };
        if let Some(d) = s.device(device) { d.came = d.came.max(real(at, 0, now)); }
        let Some(shot) = s.trial.as_mut().filter(|t| what.strip_prefix('t') == Some(&t.id) && t.device == device).and_then(|t| t.shots.get_mut(n.parse::<usize>().ok()?.checked_sub(1)?)) else { continue };
        if shot.came == 0 { shot.came = real(at, shot.sent, now); }
    }).await.map_err(failed)
}
fn real(at: i64, sent: i64, now: i64) -> i64 { if at >= sent && at > 0 && at < now { at } else { now } }

pub async fn answer(door: &Arc<Door>, a: &Ask<'_>) -> Said {
    if a.path != "pings" { return Err(no(404, "not found")); }
    // Another account that you let in gets to see none of it.
    if !own(door, a.who) { return Ok(json!({ "own": false })); }
    if !a.post { return view(door).await; }
    let id = a.text("id").to_string();
    let find = async |id: String| with(door, move |s| s.device(&id).cloned()).await.map_err(failed)?.ok_or_else(|| no(404, "This device no longer receives notifications."));
    if matches!(a.text("do"), "on" | "test" | "trial") && crate::network::offline(&door.settings.root) { return Err(no(409, HELD)); }
    match a.text("do") {
        // Said by every page that is in front: no need to look anything up.
        "front" => { if let Ok(mut f) = door.manage.push.front.lock() { f.retain(|_, t| t.elapsed() < Duration::from_secs(60)); f.insert(device_id(a.text("endpoint")), std::time::Instant::now()); } door.manage.push.said.notify_waiters(); return Ok(json!({ "ok": true })); }
        "came" => { came(door, a).await?; tell(door); return Ok(json!({ "ok": true })); }
        "on" => sign_up(door, a).await?,
        "off" => { with(door, move |s| s.drop_device(&id)).await.map_err(failed)?; door.manage.push.wake.notify_one(); }
        "test" => {
            let d = find(id).await?;
            let (door, msg) = (door.clone(), format!("x-{}-{}", d.id, some(4)));
            let set = |door: &Door, id: &str, f: &dyn Fn(&mut Test)| if let Ok(mut t) = door.manage.push.tests.lock() { let t = t.entry(id.to_string()).or_default(); f(t); };
            set(&door, &d.id, &|t| *t = Test { id: msg.clone(), sent: clock(&door).now(), ..Test::default() });
            tokio::spawn(async move {
                let what = json!({ "id": msg, "title": "Northstar test", "body": "Notifications are working.", "go": "manage" });
                let (end, at) = deliver(&door, &d.id, &msg, &what, false).await;
                set(&door, &d.id, &|t| if t.id == msg { if t.came == 0 { t.sent = at; } match &end { End::No(w) | End::Away(w) => t.why.clone_from(w), _ => {} } });
                tell(&door);
            });
        }
        "trial" => {
            let (d, r, at) = (find(id).await?, rules(door), clock(door).now());
            with(door, move |s| { if s.trial.as_ref().is_some_and(Trial::open) { return Err(no(409, "A delivery test is already running.")); } s.trial = Some(Trial::new(&d, at, &r)); Ok(()) }).await.map_err(failed)??;
            door.manage.push.wake.notify_one();
        }
        "stop" => { let at = clock(door).now(); with(door, move |s| if let Some(t) = s.trial.as_mut().filter(|t| t.open()) { t.stopped = at; }).await.map_err(failed)?; door.manage.push.wake.notify_one(); }
        _ => return Err(no(400, "Send do: on, off, test, trial, stop, came or front.")),
    }
    tell(door);
    view(door).await
}

#[cfg(test)]
#[path = "push_test.rs"]
mod tests;
