//! The store behind the program's own addresses, started as it is started for real. No gateway stands behind it here: every
//! answer has to come from the store.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
mod open;
use axum::body::{Body, Bytes};
use http_body_util::BodyExt;
#[allow(unused_imports)]
use open::seal;
use hyper_util::{client::legacy::Client, rt::TokioExecutor};
use serde_json::{Value, json};
use std::{io::Read, path::PathBuf, process::{Child, Command, Stdio}, sync::atomic::{AtomicUsize, Ordering::SeqCst}};

struct Room { root: PathBuf, door: Child, port: u16 }
impl Drop for Room { fn drop(&mut self) { let _ = self.door.kill(); let _ = self.door.wait(); let _ = std::fs::remove_dir_all(&self.root); } }
fn start(root: &std::path::Path, more: &[&str]) -> (Child, u16) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_northstar")).args(["serve", "--root"]).arg(root.join("Engine")).args(["--port", "0", "--beside", "1"]).args(more).stdout(Stdio::piped()).spawn().unwrap();
    let (mut out, mut b) = (String::new(), [0u8; 1]);
    while !out.ends_with('\n') { if c.stdout.as_mut().unwrap().read(&mut b).unwrap() == 0 { break; } out.push(b[0] as char); }
    let port = out.trim().strip_prefix("listening on ").unwrap_or_else(|| panic!("{out}")).parse().unwrap();
    (c, port)
}
fn room() -> Room {
    static N: AtomicUsize = AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!("ns-store-{}-{}", std::process::id(), N.fetch_add(1, SeqCst)));
    for d in ["Engine/web", "Engine/config", "Studio/.trash", "Copy/Chats", "Copy/Studio"] { std::fs::create_dir_all(root.join(d)).unwrap(); }
    std::fs::write(root.join("Engine/web/index.html"), "<html></html>").unwrap();
    let to = root.join("Copy");
    let (door, port) = start(&root, &["--data", to.to_str().unwrap()]);
    Room { root, door, port }
}
impl Room {
    async fn ask(&self, method: &str, path: &str, headers: &[(&str, &str)], body: impl Into<Bytes>) -> (u16, Bytes) {
        let own = format!("http://127.0.0.1:{}", self.port);
        let mut r = axum::http::Request::builder().method(method).uri(format!("{own}{path}"));
        if !headers.iter().any(|h| h.0 == "origin") { r = r.header("origin", &own); }
        for (k, v) in headers.iter().filter(|h| !h.1.is_empty()) { r = r.header(*k, *v); }
        let c: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
        let r = c.request(r.body(Body::from(body.into())).unwrap()).await.unwrap();
        (r.status().as_u16(), r.into_body().collect().await.unwrap().to_bytes())
    }
    async fn get(&self, path: &str) -> (u16, Value) { let (c, b) = self.ask("GET", path, &[], "").await; (c, serde_json::from_str(&String::from_utf8(b.to_vec()).unwrap().replace("\\ud83d", "half")).unwrap()) }
    async fn post(&self, path: &str, v: Value) -> (u16, Value) { let (c, b) = self.ask("POST", path, &[], v.to_string()).await; (c, serde_json::from_slice(&b).unwrap()) }
}

/// The same as tests\contract.js asks of any gateway, and what the page can't see.
#[tokio::test(flavor = "multi_thread")]
async fn chats_come_back_exactly() {
    let r = room();
    assert_eq!(r.get("/gw/chats").await, (200, json!({ "chats": [] })));
    let text = "é ß 漢字 👩‍👩‍👧 \\\" \u{202e} </script>\n";
    let raw = format!(r#"{{"updated":2,"id":"c_contract0001","title":"cut \ud83d","created":1.50,"messages":[{{"role":"user","text":{0},"n":1e-7}},{{"role":"assistant","text":"ok"}}],"extra":{{"b":[1,null,true],"a":0}}}}"#, json!(text));
    assert_eq!(r.ask("POST", "/gw/chats/save", &[], raw.clone()).await.0, 200);
    let (code, b) = r.ask("GET", "/gw/chats/c_contract0001", &[], "").await;
    assert_eq!((code, String::from_utf8(b.to_vec()).unwrap()), (200, raw));
    let big = json!({ "id": "c_contract0002", "title": "Big", "created": 3, "updated": 4, "messages": [{ "role": "user", "text": "x".repeat(300), "images": [format!("data:image/jpeg;base64,{}", "QUJD".repeat(1_500_000))] }] });
    assert_eq!(r.post("/gw/chats/save", big.clone()).await.0, 200);
    assert_eq!(r.get("/gw/chats/c_contract0002").await.1, big);
    // Review problem 223: one bad date does not spoil the list.
    assert_eq!(r.post("/gw/chats/save", json!({ "id": "c_baddate01", "updated": "yesterday" })).await.0, 200);
    let l = r.get("/gw/chats").await.1["chats"].clone();
    assert_eq!(l.as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect::<Vec<_>>(), ["c_contract0002", "c_contract0001", "c_baddate01"]);
    assert_eq!((l[0]["count"].clone(), l[0]["preview"].as_str().unwrap().len(), l[0]["updated"].clone(), l[2]["updated"].clone()), (json!(1), 120, json!(4), json!("yesterday")));
    for bad in ["{\"id\":\"../evil\"}", "{\"id\":\"c_x\"}", "{}", "not json", "[1]", "", "{\"id\":5}"] { assert_eq!(r.ask("POST", "/gw/chats/save", &[], bad).await.0, 400, "{bad}"); }
    assert_eq!(r.get("/gw/chats/c_..%2f..%2fconfig").await.0, 400);
    for bad in ["/gw/chats/c_doesnotexist", "/gw/chats/save", "/gw/chats/"] { assert_eq!(r.get(bad).await.0, 404, "{bad}"); }
    assert_eq!(r.post("/gw/chats/delete", json!({ "ids": ["c_contract0002", "../x", 5, "c_unknown01"] })).await, (200, json!({ "ok": true })));
    assert_eq!((r.get("/gw/chats/c_contract0002").await.0, r.get("/gw/chats").await.1["chats"].as_array().unwrap().len()), (404, 2));
    let n = r.get("/api/v1/data").await.1;
    assert_eq!((n["chats"].clone(), n["pictures"].clone(), n["deleted"].clone()), (json!(2), json!(1), json!(1)));
    // Still open on another device, and saved there: it is back.
    r.post("/gw/chats/save", big.clone()).await;
    assert_eq!(r.get("/gw/chats/c_contract0002").await.1, big);
    assert_eq!(r.ask("POST", "/gw/chats/save", &[("origin", "http://evil.test")], "{}").await.0, 403);
}
#[tokio::test(flavor = "multi_thread")]
async fn a_request_that_is_too_big_is_refused_and_settings_are_shown() {
    let r = room();
    std::fs::write(r.root.join("Engine/config/northstar.json"), r#"{"bodyMaxMb":1,"mine":2}"#).unwrap();
    assert_eq!(r.ask("POST", "/gw/chats/save", &[], vec![b' '; 1_100_000]).await.0, 413);
    let s = r.get("/api/v1/settings").await.1;
    assert_eq!((s["settings"][1]["name"].clone(), s["settings"][1]["known"].clone()), (json!("mine"), json!(false)));
}
#[tokio::test(flavor = "multi_thread")]
async fn memory_answers_as_before() {
    let r = room();
    let say = async |what: &str, v: Value| r.post(&format!("/gw/memory/{what}"), v).await;
    assert_eq!(r.get("/gw/memory").await.1, json!({ "enabled": true, "auto": true, "items": [] }));
    let it = say("add", json!({ "text": "  Likes \n short answers ", "topic": "prefs", "from": "chat" })).await.1["item"].clone();
    assert_eq!((it["text"].clone(), it["topic"].clone(), it["from"].clone(), it["id"].as_str().unwrap().len()), (json!("Likes short answers"), json!("prefs"), json!("chat"), 14));
    assert_eq!(say("add", json!({ "text": "likes SHORT answers" })).await.1["items"].as_array().unwrap().len(), 1);
    assert_eq!((say("add", json!({ "text": " " })).await.0, say("add", json!({ "text": "x".repeat(1001) })).await.0, r.ask("POST", "/gw/memory/add", &[], "[]").await.0), (400, 400, 400));
    let e = say("edit", json!({ "id": it["id"], "text": "Likes long answers", "topic": "about" })).await.1;
    assert_eq!((e["item"]["text"].clone(), e["item"]["at"].clone()), (json!("Likes long answers"), it["at"].clone()));
    assert_eq!((say("edit", json!({ "id": it["id"], "topic": "bad" })).await.0, say("edit", json!({ "id": it["id"], "text": "" })).await.0, say("edit", json!({ "id": "m_000000000000", "text": "x" })).await.0), (400, 400, 404));
    // Deleted and brought back: the same note in its old place. A made-up one with a proper number is taken, others are not.
    say("add", json!({ "text": "Second" })).await;
    let kept = r.get("/gw/memory").await.1["items"].clone();
    assert_eq!(say("delete", json!({ "ids": [it["id"], "x"] })).await.1["items"].as_array().unwrap().len(), 1);
    assert_eq!(say("restore", json!({ "items": [kept[0], { "id": "nonsense", "text": "x" }, 5] })).await.1["items"], kept);
    assert_eq!(say("restore", json!({ "items": [{ "id": "m_0123456789ab", "text": " a  b ", "at": 5, "topic": "odd" }] })).await.1["items"][2], json!({ "id": "m_0123456789ab", "text": "a b", "at": 5, "from": "", "topic": "other" }));
    for i in 0..197 { assert_eq!(say("add", json!({ "text": format!("note {i}") })).await.0, 200); }
    assert_eq!(say("add", json!({ "text": "one too many" })).await, (400, json!({ "error": "Memory is full (200 notes). Delete some first." })));
    // The switches, and a program without a page: only adding, and only while the models may save by themselves.
    say("delete", json!({ "ids": [it["id"], "m_0123456789ab"] })).await;
    let program = async |what: &str| r.ask("POST", &format!("/gw/memory/{what}"), &[("origin", "")], "{\"text\":\"from a tool\",\"from\":\"code\"}").await.0;
    assert_eq!((program("add").await, program("delete").await), (200, 403));
    assert_eq!(say("auto", json!({ "on": false })).await.1["auto"], false);
    assert_eq!((program("add").await, say("add", json!({ "text": "z", "from": "code" })).await.0), (403, 403));
    assert_eq!((say("enabled", json!({ "on": false })).await.1["enabled"].clone(), say("enabled", json!({ "on": true })).await.1["enabled"].clone(), say("nonsense", json!({})).await.0), (json!(false), json!(true), 404));
}
/// Two devices at the same moment: nothing is lost, and nobody waits long.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn many_devices_at_once() {
    let r = std::sync::Arc::new(room());
    let all: Vec<_> = (0..40).map(|i| { let r = r.clone(); tokio::spawn(async move {
        if i % 2 == 0 { r.post("/gw/memory/add", json!({ "text": format!("note {i}") })).await.0 } else { r.post("/gw/chats/save", json!({ "id": format!("c_many{i:04}"), "updated": i, "messages": [{ "role": "user", "text": "x".repeat(50_000) }] })).await.0 }
    }) }).collect();
    for a in all { assert_eq!(a.await.unwrap(), 200); }
    assert_eq!((r.get("/gw/memory").await.1["items"].as_array().unwrap().len(), r.get("/gw/chats").await.1["chats"].as_array().unwrap().len()), (20, 20));
}
/// In a test copy the real pictures show, the live Northstar's new ones too, and deleting there never moves one.
#[tokio::test(flavor = "multi_thread")]
async fn a_test_copy_never_touches_the_real_pictures() {
    let r = room();
    assert_eq!(r.get("/gw/gallery").await, (200, json!({ "items": [], "count": 0 })));
    std::fs::create_dir_all(r.root.join("Studio/2026-12")).unwrap();
    std::fs::write(r.root.join("Studio/2026-12/a.png"), "real").unwrap();
    let a = json!({ "id": "j1-0", "file": "2026-12/a.png", "prompt": "é", "created": 1.50 });
    std::fs::write(r.root.join("Studio/gallery.jsonl"), format!("{a}\r\n")).unwrap();
    assert_eq!(r.get("/gw/gallery").await.1, json!({ "items": [a], "count": 1 }));
    assert_eq!(r.ask("GET", "/gw/file/2026-12/a.png", &[], "").await.1, "real");
    assert_eq!(r.post("/gw/delete", json!({ "ids": ["j1-0", "j1-0", "nope"] })).await.1, json!({ "removed": 1, "ids": ["j1-0"], "failed": [] }));
    assert_eq!((r.get("/gw/gallery").await.1["count"].clone(), r.get("/api/v1/deleted").await.1["items"][0]["name"].clone()), (json!(0), json!("é")));
    assert_eq!(std::fs::read_to_string(r.root.join("Studio/2026-12/a.png")).unwrap(), "real");
    assert_eq!(r.post("/gw/restore", json!({ "ids": ["j1-0"] })).await.1, json!({ "restored": 1, "ids": ["j1-0"] }));
    assert_eq!(r.get("/gw/gallery").await.1["count"], 1);
    r.post("/gw/chats/save", json!({ "id": "c_goneback1", "title": "T" })).await;
    r.post("/gw/chats/delete", json!({ "ids": ["c_goneback1"] })).await;
    assert_eq!(r.post("/api/v1/deleted/restore", json!({ "kind": "chats", "ids": ["c_goneback1"] })).await.1["restored"], 1);
    assert_eq!(r.get("/gw/chats/c_goneback1").await.1["title"], "T");
}
/// The program is ended 200 times in the middle of saving, deleting and restoring. Every save that was answered is there, whole; the
/// one that was not answered is there whole or not at all; and at the next start the old files say the same as the store.
#[tokio::test(flavor = "multi_thread", worker_threads = 6)]
async fn ended_two_hundred_times_in_the_middle_of_a_save() {
    use std::{collections::HashMap, sync::{Arc, Mutex}, time::{Duration, Instant}};
    let mut r = room();
    let copy = r.root.join("Copy");
    let picture = |n: usize| format!("data:image/png;base64,{}", "QUJD".repeat(20_000 + n));
    // What each chat was when the last answer came, and what was on its way after that.
    let sure: Arc<Mutex<HashMap<String, usize>>> = Arc::default();
    let (mut saves, mut random, begun, took) = (0usize, 12345u64, Instant::now(), Arc::new(Mutex::new(Vec::<f64>::new())));
    let chat = move |id: &str, n: usize| json!({ "id": id, "updated": n, "title": format!("v{n}"), "messages": (0..=n % 40).map(|k| json!({ "id": format!("m{k}"), "role": "user", "text": format!("{id} {n} é漢👩‍👧 {}", "x".repeat(n * 37 % 3000)), "images": if k == 0 { json!([picture(n % 7)]) } else { Value::Null } })).collect::<Vec<_>>() });
    for round in 0..200usize {
        let port = r.port;
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let workers: Vec<_> = (0..3).map(|w| { let (sure, chat, stop, took) = (sure.clone(), chat, stop.clone(), took.clone()); tokio::spawn(async move {
            let c: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
            let own = format!("http://127.0.0.1:{port}");
            let say = async |path: &str, v: Value| matches!(c.request(axum::http::Request::post(format!("{own}{path}")).header("origin", &own).body(Body::from(v.to_string())).unwrap()).await, Ok(a) if a.status() == 200);
            let mut done = 0;
            for i in 0.. {
                if stop.load(SeqCst) { break; }
                let id = format!("c_kill{w}00{}", i % 3);
                let n = round * 1000 + i;
                let at = Instant::now();
                if !say("/gw/chats/save", chat(&id, n)).await { break; }
                took.lock().unwrap().push(at.elapsed().as_secs_f64() * 1000.0);
                sure.lock().unwrap().insert(id.clone(), n);
                done += 1;
                if i % 5 == 4 && (!say("/gw/chats/delete", json!({ "ids": [id] })).await || !say("/api/v1/deleted/restore", json!({ "kind": "chats", "ids": [id] })).await) { break; }
                if i % 7 == 6 && !say("/gw/memory/add", json!({ "text": format!("{w} {n}") })).await { break; }
            }
            done
        }) }).collect();
        random = random.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        // Three rounds of four: only once a save was answered, however slow the disk is, so the end comes in the middle of the next ones.
        let had = took.lock().unwrap().len();
        while round % 4 > 0 && took.lock().unwrap().len() == had && begun.elapsed().as_secs() < 300 { tokio::time::sleep(Duration::from_millis(1)).await; }
        tokio::time::sleep(Duration::from_millis(5 + (random >> 33) % 60)).await;
        r.door.kill().unwrap(); r.door.wait().unwrap();
        stop.store(true, SeqCst);
        for w in workers { saves += w.await.unwrap(); }
        let (door, port) = start(&r.root, &["--data", copy.to_str().unwrap()]);
        (r.door, r.port) = (door, port);
        let have = sure.lock().unwrap().clone();
        for (id, n) in have {
            // A delete that was answered or not may have come after the save: then the chat waits in the trash, whole.
            let (code, v) = r.get(&format!("/gw/chats/{id}")).await;
            let v = if code == 200 { v } else { assert_eq!(r.post("/api/v1/deleted/restore", json!({ "kind": "chats", "ids": [id] })).await.1["restored"], 1, "round {round}: {id} is gone"); r.get(&format!("/gw/chats/{id}")).await.1 };
            let is = v["updated"].as_u64().unwrap() as usize;
            assert!(is >= n && v == chat(&id, is), "round {round}: {id} is version {is}, {n} was answered");
            let old: Value = serde_json::from_slice(&std::fs::read(copy.join(format!("Chats/{id}.json"))).unwrap()).unwrap();
            assert!(old == v, "round {round}: the old file of {id} is not the same");
        }
        if round % 20 == 0 { // a note that is full stays full: make room
            let items = r.get("/gw/memory").await.1["items"].clone();
            r.post("/gw/memory/delete", json!({ "ids": items.as_array().unwrap().iter().map(|i| i["id"].clone()).collect::<Vec<_>>() })).await;
        }
        assert_eq!(r.get("/gw/memory").await.1["items"], serde_json::from_slice::<Value>(&std::fs::read(copy.join("Chats/memory.json")).unwrap_or(b"{\"items\":[]}".to_vec())).unwrap()["items"], "round {round}: the notes");
    }
    let n = r.get("/api/v1/data").await.1;
    let mut took = took.lock().unwrap().clone();
    took.sort_by(f64::total_cmp);
    println!("200 ends, {saves} answered saves, {:?}, a save took {:.0} ms, one in twenty over {:.0} ms: {n}", begun.elapsed(), took[took.len() / 2], took[took.len() * 19 / 20]);
    assert!(saves >= 150 && n["behind"] == 0 && n["notices"].as_array().unwrap().is_empty(), "{saves} {n}");
}
/// A chat with photos is on its way from a slow phone, and is saved again without them meanwhile: the later one stays, although the first
/// one is only whole after it.
#[tokio::test(flavor = "multi_thread")]
async fn a_slow_save_never_wins_over_a_later_one() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let r = room();
    let save = |n: usize, text: &str| json!({ "id": "c_order0001", "updated": n, "messages": [{ "id": format!("m{n}"), "role": "user", "text": text }] }).to_string();
    for deleted in [false, true] {
        let first = save(1, &"with photos ".repeat(50_000));
        let mut slow = tokio::net::TcpStream::connect(("127.0.0.1", r.port)).await.unwrap();
        slow.write_all(format!("POST /gw/chats/save HTTP/1.1\r\nHost: 127.0.0.1:{0}\r\nOrigin: http://127.0.0.1:{0}\r\nConnection: close\r\nContent-Length: {1}\r\n\r\n", r.port, first.len()).as_bytes()).await.unwrap();
        slow.write_all(&first.as_bytes()[..1000]).await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(700)).await; // it is surely in by now
        if deleted { r.post("/gw/chats/delete", json!({ "ids": ["c_order0001"] })).await; } else { assert_eq!(r.ask("POST", "/gw/chats/save", &[], save(2, "without")).await.0, 200); }
        slow.write_all(&first.as_bytes()[1000..]).await.unwrap();
        let mut answer = String::new();
        slow.read_to_string(&mut answer).await.unwrap();
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
        let (code, v) = r.get("/gw/chats/c_order0001").await;
        assert!(if deleted { code == 404 } else { v["updated"] == 2 && v["messages"][0]["text"] == "without" }, "{code} {}", v["updated"]);
    }
}
/// The same new pictures in three saves at once: all are answered, and every chat is whole.
#[tokio::test(flavor = "multi_thread", worker_threads = 6)]
async fn the_same_new_picture_in_saves_at_once() {
    let r = std::sync::Arc::new(room());
    for i in 0..12 {
        let photo = format!("data:image/png;base64,{}", "QUJD".repeat(700_000 + i));
        let chat = |k: usize| json!({ "id": format!("c_both{i:03}{k}"), "messages": [{ "role": "user", "text": "", "images": [photo] }] });
        let l: Vec<_> = (0..3).map(|k| { let (r, c) = (r.clone(), chat(k).to_string()); tokio::spawn(async move { r.ask("POST", "/gw/chats/save", &[], c).await.0 }) }).collect();
        for t in l { assert_eq!(t.await.unwrap(), 200); }
        for k in 0..3 { assert_eq!(r.get(&format!("/gw/chats/c_both{i:03}{k}")).await.1, chat(k)); }
    }
}
/// The old gateway doesn't tell capital letters apart. It must not answer here: it would change the old files behind the store's back.
#[tokio::test(flavor = "multi_thread")]
async fn capital_letters_reach_the_store_too() {
    let r = room();
    assert_eq!(r.post("/GW/Chats/Save", json!({ "id": "c_CapItal01", "title": "T" })).await.0, 200);
    assert_eq!((r.get("/Gw/chats/c_CapItal01").await.1["title"].clone(), r.get("/GW/CHATS").await.1["chats"][0]["id"].clone(), r.get("/gw/chats/c_capital01").await.0), (json!("T"), json!("c_CapItal01"), 404));
}
/// A slip in paths.json: no command guesses another place, and none makes an empty store there.
#[test]
fn a_slip_in_paths_json_stops_every_command() {
    let root = std::env::temp_dir().join(format!("ns-paths-{}", std::process::id()));
    for d in ["Engine/config", "Mine/Chats", "Mine/Studio"] { std::fs::create_dir_all(root.join(d)).unwrap(); }
    std::fs::write(root.join("Mine/Chats/c_mychat001.json"), r#"{"id":"c_mychat001","messages":[]}"#).unwrap();
    let paths = json!({ "chats": root.join("Mine/Chats"), "studio": root.join("Mine/Studio") }).to_string();
    let run = |a: &[&str]| { let o = Command::new(env!("CARGO_BIN_EXE_northstar")).arg("data").args(a).arg("--root").arg(root.join("Engine")).output().unwrap(); (o.status.success(), String::from_utf8(o.stdout).unwrap()) };
    std::fs::write(root.join("Engine/config/paths.json"), format!("{paths},")).unwrap();
    for a in [&["check"][..], &["import"], &["import", "--trial"], &["old-files"]] { let (ok, t) = run(a); assert!(!ok && t.contains("Mend that file first"), "{a:?}: {t}"); }
    assert!(!root.join("Data").exists() && !root.join("Mine/Data").exists());
    std::fs::write(root.join("Engine/config/paths.json"), &paths).unwrap();
    let (ok, t) = run(&["import"]);
    assert!(ok && root.join("Mine/Data/northstar.db").exists(), "{t}");
    let (ok, t) = run(&["old-files"]);
    assert!(ok && t.contains("The old files have everything that is in the store."), "{t}");
    // The slip is mended here too: the old gateway reads the same file.
    std::fs::write(root.join("Engine/config/paths.good"), &paths).unwrap();
    std::fs::write(root.join("Engine/config/paths.json"), format!("{paths},")).unwrap();
    let (ok, t) = run(&["old-files"]);
    assert!(ok && t.contains("its last good content is back") && std::fs::read_to_string(root.join("Engine/config/paths.json")).unwrap() == paths, "{t}");
    // One that can't be written: it says so, and is no success.
    std::fs::remove_file(root.join("Mine/Chats/c_mychat001.json")).unwrap();
    std::fs::create_dir_all(root.join("Mine/Chats/c_mychat001.json/x")).unwrap();
    let db = open::open(&root.join("Mine/Data"));
    db.execute("UPDATE old_files SET stale = 1", []).unwrap();
    drop(db);
    let (ok, t) = run(&["old-files"]);
    assert!(!ok && t.contains("could not be brought up to date") && t.contains("c_mychat001"), "{t}");
    std::fs::remove_dir_all(root).unwrap();
}
