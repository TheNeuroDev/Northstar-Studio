//! Notifications straight from Northstar as a phone meets them: the real program, a made-up push service on the made-up internet, a made-up
//! phone that opens them with its own key. The encryption itself is in src\manage\push_test.rs.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
#[path = "../src/manage/made_phone.rs"]
mod made_phone;
#[path = "manage_room/mod.rs"]
mod manage_room;
use made_phone::Phone;
use manage_room::{Room, internet::Made, room, room_with};
use serde_json::{Value, json};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const APPLE: &str = "https://web.push.apple.com/";
fn takes(code: u16) -> Made { Made { code, ..Made::of(b"") } }
fn now() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64 }
/// Signed up, at a service that takes everything.
async fn phone(m: &Room, name: &str) -> (Phone, String) {
    m.site.put(&format!("/web.push.apple.com/{name}"), takes(201));
    let p = Phone::new(&format!("{APPLE}{name}"));
    let (c, v) = m.post("pings", p.signs_up(name)).await;
    assert_eq!(c, 200, "{v}");
    (p, v["devices"].as_array().unwrap().iter().find(|d| d["name"] == *name).unwrap()["id"].as_str().unwrap().into())
}
/// What the service got for this phone: the head and the content.
fn got(m: &Room, name: &str) -> Vec<(String, Vec<u8>)> { m.site.sent.lock().unwrap().iter().filter(|s| s.0 == format!("/web.push.apple.com/{name}")).map(|s| (s.1.to_ascii_lowercase(), s.2.clone())).collect() }
async fn wait_for(what: &str, is: impl Fn() -> bool) { for _ in 0..400 { if is() { return; } tokio::time::sleep(Duration::from_millis(25)).await; } panic!("never: {what}"); }
async fn picture(m: &Room, prompt: &str) { let (c, v) = m.ask_as(&[], "POST", "/sdcpp/v1/img_gen", json!({ "prompt": prompt })).await; assert_eq!(c, 202, "{v}"); }
/// Time goes so many times faster, also after a restart.
async fn hurried(speed: i64) -> Room { room_with("new", |r| r.write("manage/push-clock.json", &json!({ "base": now(), "speed": speed }).to_string())).await }

#[tokio::test(flavor = "multi_thread")]
async fn a_picture_is_done_and_only_the_phone_can_read_it() {
    let mut m = room().await;
    assert_eq!(m.get("pings").await.1["devices"], json!([]));
    let (p, id) = phone(&m, "iPhone").await;
    picture(&m, "a secret garden").await;
    wait_for("the notification", || got(&m, "iPhone").len() == 1).await;
    let (head, body) = got(&m, "iPhone").remove(0);
    for h in ["content-encoding: aes128gcm", "ttl: 86400", "urgency: high", "topic: p-", "authorization: vapid t="] { assert!(head.contains(h), "{h}: {head}"); }
    assert!(!String::from_utf8_lossy(&body).contains("picture") && Phone::new("").open(&body).is_none());
    let v = p.read(&body);
    assert_eq!((&v["title"], &v["body"], &v["go"], &v["silent"]), (&json!("A picture is ready"), &json!(""), &json!("gallery"), &json!(false)), "no name of anything: details are off");
    // Details that the person turned on; an old file that says so without having been asked doesn't count.
    m.r.set("notify.json", &json!({ "details": true }));
    picture(&m, "a secret garden").await;
    wait_for("the second", || got(&m, "iPhone").len() == 2).await;
    assert_eq!(p.read(&got(&m, "iPhone")[1].1)["body"], "");
    m.r.set("notify.json", &json!({ "details": true, "detailsSet": true, "quiet": { "on": true, "from": "00:00", "to": "23:59" } }));
    picture(&m, "a secret garden").await;
    wait_for("the third", || got(&m, "iPhone").len() == 3).await;
    let (head, body) = got(&m, "iPhone").remove(2);
    let v = p.read(&body);
    assert_eq!((&v["body"], &v["silent"], head.contains("urgency: low")), (&json!("a secret garden"), &json!(true), true), "in the quiet hours it comes, without a sound");
    // A kind that is switched off. Then one that isn't, so that waiting for nothing is over.
    m.r.set("notify.json", &json!({ "types": { "studio": false } }));
    picture(&m, "nobody hears of this").await;
    for _ in 0..200 { if m.ask_as(&[], "GET", "/api/v1/jobs", Value::Null).await.1["jobs"].as_array().is_some_and(Vec::is_empty) { break; } tokio::time::sleep(Duration::from_millis(25)).await; }
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(got(&m, "iPhone").len(), 3);
    // The device says that it came, the log of connections says where it went, and no answer holds an address that lets others send.
    let msg = v["id"].clone();
    assert_eq!(m.post("pings", json!({ "do": "came", "list": [{ "id": msg, "at": now() }] })).await.0, 200);
    let v = m.get("pings").await.1;
    assert!(v["devices"][0]["came"].as_i64() > Some(0) && v["devices"][0]["ok"].as_i64() > Some(0) && v["devices"][0]["by"] == "Apple" && !v.to_string().contains("web.push"), "{v}");
    let l = m.ask_as(&[], "GET", "/api/v1/connections", Value::Null).await.1.to_string();
    assert!(l.contains("web.push.apple.com") && l.contains("A notification to your phone") && !l.contains("secret garden"), "{l}");
    // Another start of Northstar knows the device and has the same key.
    m.kill();
    m.start();
    let again = m.get("pings").await.1;
    assert_eq!((&again["key"], &again["devices"][0]["id"]), (&v["key"], &json!(id)));
    assert_eq!(m.post("pings", json!({ "do": "off", "id": id })).await.1["devices"], json!([]));
    picture(&m, "after it was turned off").await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(got(&m, "iPhone").len(), 3);
}
#[tokio::test(flavor = "multi_thread")]
async fn who_may_sign_up_and_where() {
    let m = room_with("new", |r| r.set("northstar.json", &json!({ "allowedTailnetUsers": ["friend@example.test"], "publicHost": "test-pc.example.ts.net" }))).await;
    for u in ["https://push.example/x", "http://web.push.apple.com/x", "https://web.push.apple.com.evil.example/x", "https://192.168.1.2/x", "https://127.0.0.1/x", ""] { let (c, v) = m.post("pings", Phone::new(u).signs_up("x")).await; assert!(c == 400 && v["error"].is_string(), "{u}: {c}"); }
    let mut bad = Phone::new(&format!("{APPLE}x")).signs_up("x");
    bad["p256dh"] = json!("AAAA");
    assert_eq!(m.post("pings", bad).await.0, 400);
    assert!(m.site.sent.lock().unwrap().is_empty() && m.get("pings").await.1["address"] == "https://test-pc.example.ts.net/");
    if !cfg!(windows) { // there Windows says who asks, and this test is the owner
        let friend = [("tailscale-user-login", "friend@example.test"), ("x-forwarded-for", "fd00::51")];
        assert_eq!(m.ask_as(&friend, "POST", "/api/v1/manage/pings", Phone::new(&format!("{APPLE}x")).signs_up("x")).await.0, 403);
        assert_eq!(m.ask_as(&friend, "GET", "/api/v1/manage/pings", Value::Null).await.1, json!({ "own": false }));
    }
    for (v, c) in [(json!({ "do": "test", "id": "nobody" }), 404), (json!({ "do": "trial", "id": "nobody" }), 404), (json!({ "do": "explode" }), 400), (json!({}), 400)] { assert_eq!(m.post("pings", v.clone()).await.0, c, "{v}"); }
}
#[tokio::test(flavor = "multi_thread")]
async fn a_service_that_is_busy_and_one_that_forgot_the_phone() {
    let m = hurried(200).await;
    let (p, id) = phone(&m, "iPhone").await;
    let test = async || assert_eq!(m.post("pings", json!({ "do": "test", "id": id })).await.0, 200);
    let one = |v: &Value| v["devices"][0]["test"].clone();
    // Busy, then well again: one message, sent twice under one name.
    m.site.change("/web.push.apple.com/iPhone", |x| { x.code = 503; x.more = "retry-after: 60\r\n".into(); });
    test().await;
    wait_for("the first try", || got(&m, "iPhone").len() == 1).await;
    m.site.change("/web.push.apple.com/iPhone", |x| x.code = 201);
    wait_for("the second try", || got(&m, "iPhone").len() == 2).await;
    let (a, b) = (got(&m, "iPhone").remove(0), got(&m, "iPhone").remove(1));
    let topic = |h: &str| h.lines().find(|l| l.starts_with("topic: ")).map(str::to_string).unwrap();
    assert!(topic(&a.0) == topic(&b.0) && a.1 != b.1 && p.read(&a.1) == p.read(&b.1));
    m.until("pings", |v| v["devices"][0]["ok"].as_i64() > Some(0)).await;
    assert_eq!(m.post("pings", json!({ "do": "came", "list": [{ "id": p.read(&b.1)["id"], "at": 0 }] })).await.0, 200);
    assert!(one(&m.get("pings").await.1)["ms"].is_number());
    // Busy for good: it gives up, and says so.
    m.site.change("/web.push.apple.com/iPhone", |x| { x.code = 429; x.more = String::new(); });
    test().await;
    let v = m.until("pings", |v| one(v)["why"] != "").await;
    assert_eq!((one(&v)["why"].as_str(), v["devices"][0]["trouble"].as_str(), got(&m, "iPhone").len()), (Some("Apple's service was too busy to take it."), Some("Apple's service was too busy to take it."), 6));
    // It says no: once is enough.
    m.site.change("/web.push.apple.com/iPhone", |x| x.code = 403);
    test().await;
    m.until("pings", |v| one(v)["why"] == "Apple doesn't take it (HTTP 403).").await;
    assert_eq!(got(&m, "iPhone").len(), 7);
    // The phone is not signed up any more.
    m.site.change("/web.push.apple.com/iPhone", |x| x.code = 410);
    test().await;
    m.until("pings", |v| v["devices"] == json!([])).await;
    assert_eq!(got(&m, "iPhone").len(), 8);
}
/// The device that shows Northstar right now says so when it is asked, and gets none. The other one does.
#[tokio::test(flavor = "multi_thread")]
async fn not_while_the_page_is_in_front() {
    let m = room().await;
    let (_, _) = phone(&m, "looks").await;
    let (_, _) = phone(&m, "away").await;
    let (_, heard) = m.hear(async {
        picture(&m, "x").await;
        // As frame.js does: every new question gets an answer.
        for _ in 0..400 { if !got(&m, "away").is_empty() { break; } m.post("pings", json!({ "do": "front", "endpoint": format!("{APPLE}looks") })).await; tokio::time::sleep(Duration::from_millis(25)).await; }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }).await;
    assert_eq!((got(&m, "away").len(), got(&m, "looks").len()), (1, 0));
    assert!(heard.iter().any(|v| v["pings"]["ask"].as_i64() > Some(0)) && heard.last().unwrap()["pings"]["ask"] == 0, "{heard:?}");
}
/// What only the gateway sees comes in at its own address.
#[tokio::test(flavor = "multi_thread")]
async fn codes_word_from_the_gateway() {
    let m = room().await;
    let (p, _) = phone(&m, "iPhone").await;
    let log = std::fs::read_to_string(m.r.0.join("logs/front-door.log")).unwrap();
    let port: u16 = log.lines().rev().find_map(|l| l.split_once("the model's address is on port ")?.1.trim().parse().ok()).unwrap();
    use sha2::Digest;
    let word: String = sha2::Sha256::digest(format!("inside {}", std::fs::read_to_string(m.r.0.join("secrets/door-key.txt")).unwrap())).iter().map(|b| format!("{b:02x}")).collect();
    let c: hyper_util::client::legacy::Client<_, axum::body::Body> = hyper_util::client::legacy::Client::builder(hyper_util::rt::TokioExecutor::new()).build_http();
    let say = async |word: &str, v: Value| c.request(axum::http::Request::post(format!("http://127.0.0.1:{port}/{word}/ping")).body(axum::body::Body::from(v.to_string())).unwrap()).await.unwrap().status().as_u16();
    assert_eq!(say("guess", json!({ "type": "codeAsk", "text": "x" })).await, 404);
    assert_eq!(say(&word, json!({ "type": "codeAsk", "text": "Code needs your OK", "detail": "demo, edit", "view": "code" })).await, 200);
    wait_for("the notification", || got(&m, "iPhone").len() == 1).await;
    let v = p.read(&got(&m, "iPhone")[0].1);
    assert_eq!((&v["title"], &v["body"], &v["go"]), (&json!("Code needs your OK"), &json!(""), &json!("code")));
}
#[tokio::test(flavor = "multi_thread")]
async fn the_three_day_trial_over_a_restart() {
    let mut m = hurried(40_000).await; // three days in about 7 seconds
    let (p, id) = phone(&m, "iPhone").await;
    let v = m.post("pings", json!({ "do": "trial", "id": id })).await.1;
    assert_eq!((&v["trial"]["of"], &v["trial"]["state"], &v["trial"]["device"]), (&json!(50), &json!("runs"), &json!("iPhone")), "{v}");
    assert_eq!(m.post("pings", json!({ "do": "trial", "id": id })).await.0, 409);
    let ids = |m: &Room| got(m, "iPhone").iter().map(|g| p.read(&g.1)["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    wait_for("some of them", || got(&m, "iPhone").len() >= 12).await;
    m.kill();
    let before = ids(&m);
    tokio::time::sleep(Duration::from_millis(600)).await; // some come due meanwhile
    m.start();
    m.until("pings", |v| v["trial"]["sent"] == 50).await;
    let mut all = ids(&m);
    assert!(before.len() < 50 && p.read(&got(&m, "iPhone")[0].1)["title"] == "Trial 1 of 50");
    all.dedup(); // the one that was cut off may have gone twice, under one name
    assert_eq!(all.len(), 50, "each once, in order: {all:?}");
    assert!(all.iter().enumerate().all(|(i, x)| x.ends_with(&format!("-{}", i + 1))));
    // The phone reports 49 of them, all but number 7: that one is named, and the result says so after an hour.
    let list: Vec<Value> = all.iter().filter(|i| !i.ends_with("-7")).map(|i| json!({ "id": i, "at": 0 })).collect();
    m.post("pings", json!({ "do": "came", "list": list })).await;
    let v = m.until("pings", |v| v["trial"]["state"] == "missing").await;
    assert_eq!((&v["trial"]["came"], &v["trial"]["missing"][0]["n"], v["trial"]["missing"].as_array().unwrap().len()), (&json!(49), &json!(7), 1));
    // It comes after all, only late. Somebody else's word for a trial counts for nothing.
    m.post("pings", json!({ "do": "came", "list": [{ "id": "tffffff-nobody-7", "at": 0 }, { "id": "x" }, { "id": all[6].replace("-7", "-0"), "at": 0 }] })).await;
    assert_eq!(m.get("pings").await.1["trial"]["came"], 49);
    m.post("pings", json!({ "do": "came", "list": [{ "id": all[6], "at": 0 }] })).await;
    let v = m.get("pings").await.1;
    assert_eq!((&v["trial"]["state"], &v["trial"]["missing"]), (&json!("all"), &json!([])));
    // Another one, stopped; and one whose phone is gone.
    let n = got(&m, "iPhone").len();
    m.post("pings", json!({ "do": "trial", "id": id })).await;
    wait_for("the next trial", || got(&m, "iPhone").len() > n).await;
    assert_eq!(m.post("pings", json!({ "do": "stop" })).await.1["trial"]["state"], "stopped");
    tokio::time::sleep(Duration::from_millis(300)).await;
    let n = got(&m, "iPhone").len();
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert_eq!(got(&m, "iPhone").len(), n);
    m.site.change("/web.push.apple.com/iPhone", |x| x.code = 410);
    m.post("pings", json!({ "do": "trial", "id": id })).await;
    let v = m.until("pings", |v| v["trial"]["state"] == "gone").await;
    assert_eq!(v["devices"], json!([]));
}
