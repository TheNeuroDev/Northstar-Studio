//! What time does to a sign-in, and the files. From outside, as browsers meet it: engine-room\tests\login.rs.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]
use super::*;
use std::{collections::BTreeSet, path::PathBuf};

const WORD: &str = "seven blue herons";
struct Home(PathBuf);
impl Drop for Home { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn home() -> Home {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!("ns-login-{}-{}", std::process::id(), N.fetch_add(1, SeqCst)));
    std::fs::create_dir_all(&d).unwrap();
    Home(d)
}
fn from<'a>(who: &'a Caller, host: &str, cookie: &str) -> At<'a> {
    let mut h = HeaderMap::new();
    for (k, v) in [("host", host), ("origin", if host.starts_with("localhost") { "http://localhost:1240" } else { "https://studio.example.test" }), ("cookie", cookie), ("x-forwarded-for", "203.0.113.5, 198.51.100.7")] { if !v.is_empty() { h.insert(k, v.parse().unwrap()); } }
    At::new(who, &access::Rules { tailnet_owner: "me@example.test".into(), ..Default::default() }, &h, None, None)
}
const DESK: &str = "localhost:1240";
fn said<T>(r: Result<T, No>) -> T { r.map_err(|n| format!("{} {}", n.code, n.say)).unwrap() }
fn code<T>(r: Result<T, No>) -> u16 { r.map_or_else(|n| n.code, |_| 200) }
fn cookie_of(s: &Said) -> String { s.cookie.as_deref().unwrap().split(';').next().unwrap().to_string() }
/// Turned on at this computer, by its owner.
async fn on(h: &Home) -> (Arc<Login>, String) {
    let l = Login::open(&h.0, true);
    let c = cookie_of(&said(l.answer(&from(&Caller::Owner, DESK, ""), true, "password", &json!({ "password": WORD })).await));
    (l, c)
}
fn is_in(l: &Arc<Login>, who: &Caller, c: &str) -> bool { l.is_in(&from(who, DESK, c)) && l.seat(who, &from(who, DESK, c).cookies).is_some() }
/// As if so much time had gone by for this one.
fn later(l: &Login, hash: &str, used: i64, made: i64) { for d in l.state().devices.iter_mut().filter(|d| d.hash == hash) { d.used -= used; d.saved -= used; d.made -= made; } }
fn hash(c: &str) -> String { crate::sha256_hex(c.split_once('=').unwrap().1.as_bytes()) }

#[tokio::test]
async fn it_locks_by_itself_when_you_say_so() {
    let (h, me) = (home(), Caller::Owner);
    let (l, a) = on(&h).await;
    let at = from(&me, DESK, &a);
    assert_eq!(said(l.answer(&at, false, "", &Value::Null).await).value["after"], 0, "at first never");
    later(&l, &hash(&a), 29 * 24 * 60 * MINUTE, 0);
    l.clear().await;
    assert!(is_in(&l, &me, &a), "and never is never");
    for bad in [json!({}), json!({ "minutes": 1 }), json!({ "minutes": -5 }), json!({ "minutes": "5" }), json!({ "minutes": 5.5 })] { assert_eq!(code(l.answer(&at, true, "after", &bad).await), 400, "{bad}"); }
    let b = cookie_of(&said(l.public(&from(&me, DESK, ""), true, "in", &json!({ "password": WORD })).await));
    assert_eq!(said(l.answer(&at, true, "after", &json!({ "minutes": 15 })).await).value["after"], 15);
    assert!(is_in(&l, &me, &a) && is_in(&l, &me, &b), "it counts from now on, not from long ago");
    // One is used and one is not: each device counts for itself. Its streams end without anybody asking anything.
    let end = l.seat(&me, &from(&me, DESK, &b).cookies).unwrap().end.unwrap();
    for c in [&a, &b] { later(&l, &hash(c), 10 * MINUTE, 0); }
    assert_eq!(said(l.public(&from(&me, DESK, &a), true, "here", &json!({})).await).value["after"], 15);
    for c in [&a, &b] { later(&l, &hash(c), 6 * MINUTE, 0); }
    assert!(is_in(&l, &me, &a) && !is_in(&l, &me, &b) && !end.is_cancelled());
    assert_eq!(code(l.public(&from(&me, DESK, &b), true, "here", &json!({})).await), 401, "too late to say so");
    l.clear().await;
    assert!(end.is_cancelled() && l.state().devices.len() == 1);
    // Asking for things is no use: a page that is left open asks by itself all the time.
    later(&l, &hash(&a), 8 * MINUTE, 0);
    assert!(is_in(&l, &me, &a));
    later(&l, &hash(&a), MINUTE, 0);
    assert!(!is_in(&l, &me, &a));
}
#[tokio::test]
async fn a_restart_and_thirty_days() {
    let (h, me) = (home(), Caller::Owner);
    let (l, a) = on(&h).await;
    said(l.answer(&from(&me, DESK, &a), true, "after", &json!({ "minutes": 240 })).await);
    later(&l, &hash(&a), 200 * MINUTE, 0);
    said(l.save_devices().await);
    drop(l);
    let l = Login::open(&h.0, true);
    assert!(l.on() && is_in(&l, &me, &a) && l.state().keys.as_ref().unwrap().after == 240, "a restart signs nobody out, and forgets no time");
    later(&l, &hash(&a), 41 * MINUTE, 0);
    assert!(!is_in(&l, &me, &a));
    said(l.public(&from(&me, DESK, &a), true, "in", &json!({ "password": WORD })).await);
    let b = cookie_of(&said(l.public(&from(&me, DESK, ""), true, "in", &json!({ "password": WORD })).await));
    later(&l, &hash(&b), 0, KEPT - MINUTE);
    assert!(is_in(&l, &me, &b));
    later(&l, &hash(&b), 0, MINUTE);
    assert!(!is_in(&l, &me, &b), "thirty days, however much it is used");
}
#[tokio::test]
async fn wrong_tries_are_counted_for_each_device() {
    let h = home();
    let (l, _) = on(&h).await;
    let phone = Caller::Tailnet { login: "me@example.test".into() };
    let other = { let mut a = from(&phone, "studio.example.test", ""); a.from = "198.51.100.8".into(); a };
    let wrong = json!({ "password": "wrong" });
    let wait = async |at: &At<'_>, b: &Value| match l.public(at, true, "in", b).await { Ok(_) => 0, Err(n) => n.more.get("wait").and_then(Value::as_i64).unwrap_or(-1) };
    let at = from(&phone, "studio.example.test", "");
    let mut l1 = Vec::new();
    for _ in 0..5 { l1.push(wait(&at, &wrong).await); }
    assert_eq!(l1, [-1, -1, -1, -1, 5]);
    assert_eq!((wait(&other, &wrong).await, wait(&from(&Caller::Owner, DESK, ""), &wrong).await, wait(&from(&Caller::Owner, DESK, ""), &json!({ "password": WORD })).await), (-1, -1, 0));
    // Each time twice as long, and a passkey that is none counts like a password.
    for want in [10, 20] { for t in l.state().tries.values_mut() { t.1 -= 15 * MINUTE; } assert_eq!(wait(&at, &wrong).await, want); }
    for t in l.state().tries.values_mut() { t.1 -= 15 * MINUTE; }
    let asked = said(l.public(&at, true, "ask", &json!({})).await).value;
    let c = b64(&passkey::tests::fake::client("webauthn.get", asked["challenge"].as_str().unwrap(), "https://studio.example.test"));
    assert_eq!(code(l.public(&at, true, "in", &json!({ "passkey": { "id": "AAAA", "client": c } })).await), 403);
    assert!(wait(&at, &json!({ "password": WORD })).await >= 39, "the right one has to wait as well");
    for t in l.state().tries.values_mut() { t.1 -= 15 * MINUTE; }
    assert_eq!((wait(&at, &json!({ "password": WORD })).await, wait(&at, &wrong).await), (0, -1), "right: it begins anew");
    // A crowd of made-up addresses doesn't fill the disk.
    for i in 0..300 { let mut a = from(&phone, "studio.example.test", ""); a.from = format!("198.51.100.{i}"); let _ = l.may_try(&whose(&a)).await; }
    assert!(l.state().tries.len() <= DEVICES);
}
#[tokio::test]
async fn a_code_ends_by_itself() {
    let (h, me) = (home(), Caller::Owner);
    let (l, a) = on(&h).await;
    let at = from(&me, DESK, &a);
    let make = async || said(l.answer(&at, true, "invite", &json!({ "proof": { "password": WORD } })).await).value["code"].as_str().unwrap().to_string();
    let come = async |c: &str| code(l.public(&from(&me, DESK, ""), true, "in", &json!({ "code": c })).await);
    let c = make().await;
    l.state().invite.as_mut().unwrap().ends -= 5 * MINUTE;
    assert_eq!(come(&c).await, 403, "five minutes");
    let c = make().await;
    l.state().invite.as_mut().unwrap().ends += MINUTE;
    assert_eq!(come(&c).await, 403, "a clock that was turned back gives no more");
    let c = make().await;
    l.no_invite();
    assert_eq!(come(&c).await, 403);
    // A device that came in with one may add its passkey for five minutes, and no longer.
    let c = make().await;
    let b = cookie_of(&said(l.public(&from(&me, DESK, ""), true, "in", &json!({ "code": c })).await));
    let new = from(&me, DESK, &b);
    assert!(l.is_welcome(&new) && !l.is_welcome(&at));
    if let Some(w) = l.state().welcome.as_mut() { w.1 -= FRESH; }
    assert!(!l.is_welcome(&new) && is_in(&l, &me, &b));
    // Every letter is used, and two are never the same.
    let all: BTreeSet<String> = { let mut s = BTreeSet::new(); for _ in 0..200 { s.insert(l.new_invite().map_err(|n| n.say).unwrap()["code"].as_str().unwrap().to_string()); } s };
    assert!(all.len() == 200 && all.iter().flat_map(|c| c.chars()).collect::<BTreeSet<_>>().len() == 28);
    // A new password, or a lost passkey taken away: no code from before counts.
    let c = make().await;
    said(l.answer(&at, true, "password", &json!({ "password": "another sentence", "proof": { "password": WORD } })).await);
    assert_eq!(come(&c).await, 403);
}
/// However many try, and with however many devices: the guesses for one code stay few, and nobody else uses up what your own devices have.
#[tokio::test]
async fn guesses_for_a_code_stay_few() {
    let (h, me) = (home(), Caller::Owner);
    let (l, a) = on(&h).await;
    let far = |who: &str| Caller::Tailnet { login: who.into() };
    let try_it = async |who: &str, ip: String, c: &str| { let w = far(who); let mut at = from(&w, "studio.example.test", ""); at.from = ip; l.state().tries.clear(); code(l.public(&at, true, "in", &json!({ "code": c })).await) };
    let c = said(l.answer(&from(&me, DESK, &a), true, "invite", &json!({ "proof": { "password": WORD } })).await).value["code"].as_str().unwrap().to_string();
    for i in 0..200 { assert_eq!(try_it(&format!("guest{i}@example.test"), format!("203.0.113.{i}"), "2222-2222").await, 403); }
    assert_eq!(try_it("new@example.test", "203.0.113.250".into(), &c).await, 403, "nobody else may guess any more, not even right");
    for i in 0..4 { for _ in 0..9 { assert_eq!(try_it("me@example.test", format!("198.51.100.{i}"), "2222-2222").await, 403); } }
    assert!(l.state().invite.is_some());
    assert_eq!(try_it("me@example.test", "198.51.100.3".into(), &c).await, 403, "this one had its tries");
    assert_eq!(try_it("me@example.test", "198.51.100.9".into(), &c).await, 200);
    // All of your own devices at once are bounded as well.
    let c = said(l.answer(&from(&me, DESK, &a), true, "invite", &json!({ "proof": { "password": WORD } })).await).value["code"].as_str().unwrap().to_string();
    for i in 0..200 { assert_eq!(try_it("me@example.test", format!("198.51.100.{i}"), "2222-2222").await, 403); }
    assert_eq!(try_it("me@example.test", "198.51.100.250".into(), &c).await, 403);
}
#[tokio::test]
async fn what_lies_on_the_disk() {
    let h = home();
    assert!(!is_on(&h.0) && !Login::open(&h.0, true).on());
    let (l, c) = on(&h).await;
    assert!(is_on(&h.0) && l.files.in_use().exists() && program_word(&h.0).is_some());
    let k = l.keys().unwrap();
    assert_eq!(Keys::read(&k.write()), Some(k.clone()));
    // What can't be read is no open door.
    std::fs::write(l.files.keys(), "{").unwrap();
    drop(l);
    let l = Login::open(&h.0, true);
    assert!(l.on() && l.state().broken && !is_in(&l, &Caller::Owner, &c));
    assert_eq!(code(l.public(&from(&Caller::Owner, DESK, ""), true, "in", &json!({ "password": WORD })).await), 409);
    std::fs::write(l.files.keys(), k.write()).unwrap();
    l.look();
    said(l.turn_off().await);
    assert!(!is_on(&h.0) && !l.on() && program_word(&h.0).is_none());
    std::fs::write(l.files.in_use(), "").unwrap(); // left behind
    Login::open(&h.0, false);
    assert!(is_on(&h.0), "a test copy puts nothing away");
    Login::open(&h.0, true);
    assert!(!is_on(&h.0));
}
#[test]
fn cookies_are_cut_out_for_what_stands_behind() {
    for (all, kept) in [("northstar-login=a", None), ("a=1; northstar-login=b; c=2", Some("a=1; c=2")), ("__Host-northstar-login=x;y=1", Some("y=1")), ("z=northstar-login", Some("z=northstar-login"))] {
        let mut h = HeaderMap::new();
        h.insert("cookie", all.parse().unwrap());
        strip(&mut h);
        assert_eq!(h.get("cookie").map(|v| v.to_str().unwrap()), kept, "{all}");
    }
    assert_eq!(["Mozilla/5.0 (iPhone; CPU iPhone OS 18_0) Version/18.0 Mobile/15E148 Safari/604.1", "Mozilla/5.0 (Windows NT 10.0) Chrome/130.0 Safari/537.36 Edg/130.0", "curl/8"].map(device_name), ["iPhone, Safari", "Windows, Edge", "A device"]);
}
