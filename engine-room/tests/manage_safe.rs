//! "Backup" (its small part: chats, memory, settings) with the real program: a copy on another drive that only the code from the paper opens, what happens
//! when it is cut off or the drive is full, bringing back, and the copies that Northstar makes by itself.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
#[path = "manage_room/mod.rs"]
mod manage_room;
use axum::body::{Body, Bytes};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use http_body_util::BodyExt;
use hyper_util::{client::legacy::Client, rt::TokioExecutor};
use manage_room::{Room, room};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::{Path, PathBuf}, time::{Duration, Instant}};

const MARK: &str = "northstar-backup.json";
fn picture(n: u64) -> String { format!("data:image/png;base64,{}", B64.encode((0..4000u64).map(|i| (i * i + n * 7) as u8).collect::<Vec<_>>())) }
fn chat(id: &str, n: u64) -> Value { json!({ "id": id, "title": format!("About {n}"), "created": 1, "updated": 1000 + n, "messages": [{ "id": "u1", "role": "user", "text": format!("Hello {n}"), "images": [picture(n % 4)] }, { "id": "a1", "role": "assistant", "text": "Hi" }] }) }
fn files(d: &Path) -> BTreeMap<String, Vec<u8>> {
    let (mut l, mut todo) = (BTreeMap::new(), vec![d.to_path_buf()]);
    while let Some(p) = todo.pop() { for e in std::fs::read_dir(&p).into_iter().flatten().flatten() { if e.file_type().unwrap().is_dir() { todo.push(e.path()); } else { l.insert(e.path().strip_prefix(d).unwrap().to_string_lossy().replace('\\', "/"), std::fs::read(e.path()).unwrap_or_default()); } } }
    l
}
fn names(d: &Path) -> Vec<String> { let mut l: Vec<_> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.file_name().into_string().unwrap()).collect(); l.sort(); l }
/// On Windows a virus scanner may hold a folder for a moment.
fn moved(a: &Path, b: &Path) { for _ in 0..100 { if std::fs::rename(a, b).is_ok() { return; } std::thread::sleep(Duration::from_millis(30)); } std::fs::rename(a, b).unwrap(); }
fn mark(d: &Path) -> Value { serde_json::from_slice(&std::fs::read(d.join(MARK)).unwrap()).unwrap() }
/// The same for a copy that Northstar may be deleting right now: null once it is gone.
fn mark_if_there(d: &Path) -> Value { match std::fs::read(d.join(MARK)) { Err(e) if e.kind() == std::io::ErrorKind::NotFound => Value::Null, b => serde_json::from_slice(&b.unwrap()).unwrap() } }
fn parts(j: &Value, key: &str) -> [u64; 4] { let p = j["parts"].as_array().unwrap().iter().find(|p| p["key"] == key).cloned().unwrap_or_default(); ["new", "here", "gone", "beside"].map(|k| p[k].as_u64().unwrap_or(0)) }

/// A Northstar with chats, notes and a setting, and a drive beside it that is plugged in.
struct Pc { m: Room, stick: PathBuf }
impl std::ops::Deref for Pc { type Target = Room; fn deref(&self) -> &Room { &self.m } }
async fn pc(chats: u64) -> Pc {
    let m = room().await;
    let stick = m.to.parent().unwrap().join("Stick");
    std::fs::create_dir_all(&stick).unwrap();
    let mut p = Pc { m, stick };
    p.again(&[]);
    assert_eq!(p.post("safe/pick", json!({ "pick": { "store": true } })).await.0, 200);
    for n in 0..chats { p.save(chat(&format!("c_chat{n:04}"), n)).await; }
    if chats > 0 { for t in ["Likes tea", "Works in the morning"] { assert_eq!(p.ask_as(&[], "POST", "/gw/memory/add", json!({ "text": t })).await.0, 200); } }
    p
}
impl Pc {
    fn again(&mut self, more: &[(&'static str, &str)]) {
        self.m.kill();
        self.m.env = vec![("NORTHSTAR_TEST_DRIVES", format!("Stick={}", self.stick.display()))];
        self.m.env.extend(more.iter().map(|(k, v)| (*k, v.to_string())));
        self.m.start();
    }
    async fn save(&self, c: Value) { assert_eq!(self.ask_as(&[], "POST", "/gw/chats/save", c).await.0, 200); }
    async fn chats(&self) -> BTreeMap<String, Value> {
        let mut m = BTreeMap::new();
        for c in self.ask_as(&[], "GET", "/gw/chats", Value::Null).await.1["chats"].as_array().unwrap() { let id = c["id"].as_str().unwrap(); m.insert(id.into(), self.ask_as(&[], "GET", &format!("/gw/chats/{id}"), Value::Null).await.1); }
        m
    }
    /// A code that was written down and typed back: the code and its name.
    async fn code(&self) -> (String, String) {
        let (c, v) = self.post("safe/code", json!({})).await;
        assert_eq!(c, 200, "{v}");
        let code = v["code"].as_str().unwrap().to_string();
        assert_eq!(self.post("safe/confirm", json!({ "code": code })).await, (200, json!({ "ok": true })));
        (code, v["name"].as_str().unwrap().into())
    }
    async fn job(&self) -> Value { self.get("safe").await.1["job"].clone() }
    async fn over(&self) -> Value {
        let end = Instant::now() + Duration::from_secs(60);
        loop { let j = self.job().await; if j["state"] != "running" { return j; } assert!(Instant::now() < end, "it never ends: {j}"); tokio::time::sleep(Duration::from_millis(15)).await; }
    }
    async fn copy(&self) -> Value { assert_eq!(self.post("safe/copy", json!({ "to": self.stick })).await, (200, json!({ "ok": true }))); self.over().await }
    async fn good_copy(&self) -> PathBuf { let j = self.copy().await; assert_eq!(j["state"], "done", "{j}\n{}", self.log()); PathBuf::from(j["path"].as_str().unwrap()) }
    async fn look(&self, p: &Path, code: &str) -> (u16, Value) { let (c, v) = self.post("safe/look", json!({ "path": p, "code": code })).await; if c == 200 { (c, self.over().await) } else { (c, v) } }
    fn log(&self) -> String { std::fs::read_to_string(self.r.0.join("logs/front-door.log")).unwrap_or_default() }
    fn whole(&self) -> Vec<PathBuf> { names(&self.stick).into_iter().filter(|n| !n.ends_with(".half")).map(|n| self.stick.join(n)).filter(|p| p.join(MARK).is_file()).collect() }
    /// Where the program ends by itself in the middle, the answer may never come.
    async fn dies(&mut self, path: &str, v: Value) {
        let own = format!("http://127.0.0.1:{}", self.port);
        let c: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
        let _ = c.request(axum::http::Request::post(format!("{own}/api/v1/manage/{path}")).header("origin", &own).header("content-type", "application/json").body(Body::from(v.to_string())).unwrap()).await;
        let end = Instant::now() + Duration::from_secs(30);
        while self.m.door.try_wait().unwrap().is_none() { assert!(Instant::now() < end, "it never died"); tokio::time::sleep(Duration::from_millis(10)).await; }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn no_copy_without_a_code_that_was_typed_back() {
    let a = pc(3).await;
    let b = pc(0).await;
    let g = a.get("safe").await.1;
    assert_eq!((&g["here"], &g["recovery"], &g["ways"]["paper"], &g["last"], &g["job"]), (&json!(true), &json!({ "is": "none", "made": null, "name": "" }), &json!(false), &json!(null), &json!(null)), "{g}");
    assert_eq!((&g["holds"]["chats"], &g["holds"]["memory"], &g["auto"]), (&json!(3), &json!(2), &json!({ "on": false, "every": "week", "to": "", "label": null, "away": false, "next": null, "why": "" })), "{g}");
    let copy = || a.post("safe/copy", json!({ "to": a.stick }));
    assert_eq!(copy().await.0, 409);
    assert_eq!(a.post("safe/auto", json!({ "on": true, "every": "day", "to": a.stick })).await.0, 409);
    let (_, v) = a.post("safe/code", json!({})).await;
    let (first, name) = (v["code"].as_str().unwrap().to_string(), v["name"].as_str().unwrap().to_string());
    assert!(first.len() == 34 && name.len() == 4 && v["computer"].is_string(), "{v}");
    assert_eq!((copy().await.0, &a.get("safe").await.1["recovery"]), (409, &json!({ "is": "unchecked", "made": null, "name": "" })));
    // A slip of the pen, and the code of somebody else.
    let slip = first.replacen(&first[..1], if first.starts_with('0') { "1" } else { "0" }, 1);
    assert_eq!((a.post("safe/confirm", json!({ "code": slip })).await.0, a.post("safe/confirm", json!({ "code": "AB" })).await.0, a.post("safe/confirm", json!({})).await.0), (400, 400, 400));
    let (other, _) = b.code().await;
    assert_eq!(a.post("safe/confirm", json!({ "code": other })).await.0, 403);
    // As a person types it.
    assert_eq!(a.post("safe/confirm", json!({ "code": first.to_lowercase().replace('-', " ").replace('0', "o") })).await.0, 200);
    let g = a.get("safe").await.1;
    assert!(g["recovery"]["is"] == "checked" && g["recovery"]["name"] == name.as_str() && g["recovery"]["made"].is_number() && g["ways"]["paper"] == true, "{g}");
    // A newer one that was shown, and the older paper typed: that would take the new one away again.
    let (_, v) = a.post("safe/code", json!({})).await;
    let (code, t) = a.post("safe/confirm", json!({ "code": first })).await;
    assert!(code == 403 && t["error"].as_str().unwrap().contains(&format!("the previous code, {name}")), "{t}");
    assert_eq!(a.get("safe").await.1["recovery"]["name"], name.as_str(), "the older one counts until then");
    assert_eq!(a.post("safe/confirm", json!({ "code": v["code"] })).await.0, 200);
    assert_eq!(a.get("safe").await.1["recovery"]["name"], v["name"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_copy_opens_with_its_paper_and_brings_back_what_is_missing() {
    let a = pc(12).await;
    let (code, name) = a.code().await;
    let p = a.get("safe/places").await.1;
    assert!(p["places"].as_array().unwrap().len() == 1 && p["places"][0]["name"] == "Stick" && p["places"][0]["same"] == false && p["need"].as_u64() > Some(10_000) && p["places"][0]["copies"] == json!([]), "{p}");
    let dir = a.good_copy().await;
    assert_eq!(names(&a.stick), [dir.file_name().unwrap().to_str().unwrap()], "nothing half is left");
    assert_eq!(names(&dir), ["Data", "READ ME.txt", MARK]);
    let v = mark(&dir);
    assert!(v["name"] == name.as_str() && v["chats"] == 12 && v["memory"] == 2 && v["pictures"] == 4 && v["alone"] == false, "{v}");
    assert!(std::fs::read_to_string(dir.join("READ ME.txt")).unwrap().contains(&format!("recovery code {name} created on 20")));
    // Only the paper opens it, and nothing of a person can be read in it.
    for k in ["Data/northstar.key", "Data/backups/northstar.key"] { let v: Value = serde_json::from_slice(&std::fs::read(dir.join(k)).unwrap()).unwrap(); let l = v["locks"].as_array().unwrap(); assert!(l.len() == 1 && l[0]["kind"] == "recovery", "{v}"); }
    for (n, b) in files(&dir) { for t in ["Hello 3", "Likes tea", "About 3"] { assert!(!b.windows(t.len()).any(|w| w == t.as_bytes()), "{t} is in {n}"); } }
    assert!(!dir.join("Data/northstar.db-wal").exists());
    let g = a.get("safe").await.1;
    assert!(g["last"]["name"] == name.as_str() && g["last"]["older"] == false && g["last"]["path"] == dir.to_str().unwrap(), "{g}");
    // A newer code: the copy still opens with the paper of its time, and says which that is.
    let (new, new_name) = a.code().await;
    assert_eq!(a.get("safe").await.1["last"]["older"], true);
    let second = a.good_copy().await;
    assert!(second != dir && mark(&second)["name"] == new_name.as_str() && dir.join(MARK).is_file(), "always a folder of its own");
    let before = files(&dir);
    let (c, e) = a.look(&dir, &new).await;
    assert!(c == 403 && e["error"].as_str().unwrap().contains(&format!("recovery code {name} created on")), "{e}");
    let l = a.get("safe/places").await.1["places"][0]["copies"].clone();
    assert_eq!(l.as_array().unwrap().iter().map(|c| (c["name"].as_str().unwrap(), c["ours"].as_bool().unwrap(), c["alone"].as_bool().unwrap())).collect::<Vec<_>>(), [(new_name.as_str(), true, false), (name.as_str(), true, false)], "the newest first: {l}");

    // Another computer, where one chat has the same number and one is its own.
    let b = pc(0).await;
    let mut mine = chat("c_chat0002", 2);
    mine["messages"][1]["text"] = json!("B heard something else");
    b.save(mine).await;
    b.save(chat("c_onlyonb1", 70)).await;
    b.save(chat("c_chat0001", 1)).await;
    b.save(chat("c_chat0005", 5)).await;
    b.ask_as(&[], "POST", "/gw/chats/delete", json!({ "ids": ["c_chat0005"] })).await;
    let was = b.chats().await;
    assert_eq!(b.look(&b.stick, &code).await.0, 404);
    let (c, j) = b.look(&dir, &code).await;
    assert!(c == 200 && j["state"] == "looked" && j["name"] == name.as_str(), "{j}");
    assert_eq!((parts(&j, "chats"), parts(&j, "memory"), b.chats().await == was), ([9, 1, 1, 1], [2, 0, 0, 0], true), "a look changes nothing: {j}");
    assert_eq!(b.post("safe/back", json!({})).await.0, 200);
    let j = b.over().await;
    assert_eq!((&j["state"], parts(&j, "chats"), parts(&j, "memory")), (&json!("done"), [9, 1, 1, 1], [2, 0, 0, 0]), "{j}");
    let now = b.chats().await;
    for (id, c) in &was { assert_eq!(&now[id], c, "{id} of B was changed"); }
    for (id, c) in a.chats().await { assert!(now.get(&id) == Some(&c) || ["c_chat0002", "c_chat0005"].contains(&id.as_str()), "{id} did not come back as it was"); }
    assert!(now.values().any(|c| c["title"] == "About 2 (from a backup)") && !now.contains_key("c_chat0005"));
    assert_eq!(files(&dir), before, "nothing was written into the copy");
    assert!(!b.to.join("from-a-copy").exists(), "and it is closed again");
    // Once more: nothing is new.
    let (_, j) = b.look(&dir, &code).await;
    assert!(j["news"] == false && parts(&j, "chats")[0] == 0, "{j}");
    b.post("safe/close", json!({})).await;
    assert_eq!((b.job().await, b.post("safe/back", json!({})).await.0), (json!(null), 404));
}

/// The page is closed while a copy is being opened: that comes to its end all the same, and nothing is held up for ever.
#[tokio::test(flavor = "multi_thread")]
async fn a_page_that_is_closed_while_a_copy_is_opened() {
    let a = pc(8).await;
    let (code, _) = a.code().await;
    let dir = a.good_copy().await;
    a.post("safe/close", json!({})).await;
    for i in 0..8u64 {
        let b = json!({ "path": dir, "code": code }).to_string();
        let mut c = std::net::TcpStream::connect(("127.0.0.1", a.port)).unwrap();
        std::io::Write::write_all(&mut c, format!("POST /api/v1/manage/safe/look HTTP/1.1\r\nhost: 127.0.0.1:{}\r\norigin: http://127.0.0.1:{}\r\ncontent-length: {}\r\n\r\n{b}", a.port, a.port, b.len()).as_bytes()).unwrap();
        tokio::time::sleep(Duration::from_millis(i)).await;
        drop(c);
        tokio::time::sleep(Duration::from_millis(30)).await;
        let j = a.over().await;
        assert!(j.is_null() || j["state"] == "looked", "{i}: {j}");
    }
    assert_eq!(a.look(&dir, &code).await.1["state"], "looked");
}

/// The code is in the one answer that shows it, and that answer is kept by nobody.
#[tokio::test(flavor = "multi_thread")]
async fn the_code_is_nowhere_else() {
    let a = pc(2).await;
    let own = format!("http://127.0.0.1:{}", a.port);
    let c: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
    let mut live = c.request(axum::http::Request::get(format!("{own}/api/v1/live")).body(Body::empty()).unwrap()).await.unwrap().into_body();
    let heard = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let h = heard.clone();
    let reads = tokio::spawn(async move { while let Some(Ok(f)) = live.frame().await { if let Some(d) = f.data_ref() { h.lock().unwrap().push_str(&String::from_utf8_lossy(d)); } } });
    let mut all = Vec::<String>::new();
    let ask = async |path: &str, v: Value| {
        let r = c.request(axum::http::Request::post(format!("{own}/api/v1/manage/{path}")).header("origin", &own).body(Body::from(v.to_string())).unwrap()).await.unwrap();
        assert_eq!(r.headers()["cache-control"], "no-store", "{path}");
        let b: Bytes = r.into_body().collect().await.unwrap().to_bytes();
        String::from_utf8(b.to_vec()).unwrap()
    };
    let v: Value = serde_json::from_str(&ask("safe/code", json!({})).await).unwrap();
    let code = v["code"].as_str().unwrap().to_string();
    // Every way in which it can come back: right, with a slip, at the wrong address, in the wrong field, in words that can't be read.
    all.push(ask("safe/confirm", json!({ "code": format!("{code}X") })).await);
    all.push(ask("safe/confirm", json!({ "code": code[1..] })).await);
    all.push(ask("safe/confirm", json!({ "code": code })).await);
    for path in ["safe/place", "safe/copy", "safe/look", "safe/drop", "safe/auto", "safe/none"] { all.push(ask(path, json!({ "path": code, "to": code, "every": code, "code": code, "on": true })).await); }
    let r = c.request(axum::http::Request::post(format!("{own}/api/v1/manage/safe/confirm")).header("origin", &own).body(Body::from(format!("{{\"code\": {code}"))).unwrap()).await.unwrap();
    all.push(String::from_utf8(r.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap());
    let dir = a.good_copy().await;
    all.push(ask("safe/look", json!({ "path": dir, "code": code })).await);
    all.push(a.over().await.to_string());
    all.push(ask("safe/back", json!({})).await);
    all.push(a.over().await.to_string());
    for s in ["safe", "safe/places", "health", ""] { all.push(a.get(s).await.1.to_string()); }
    tokio::time::sleep(Duration::from_millis(200)).await;
    reads.abort();
    let heard = heard.lock().unwrap().clone();
    assert!(heard.contains(r#""safe":{"do":"copy","state":"done"}"#) && !heard.contains(a.stick.to_str().unwrap()), "{heard}");
    all.push(heard);
    // The whole folder of this Northstar, with its log, its store, the drive, and the paper's words in every shape.
    let flat = code.replace('-', "");
    let bad = [code.clone(), flat.clone(), code.to_lowercase(), flat.to_lowercase(), code.replace('-', " "), flat[4..16].to_string(), B64.encode(&code)[..30].to_string()];
    let found = |n: &str, b: &[u8]| { for s in &bad { assert!(!b.windows(s.len()).any(|w| w == s.as_bytes()), "the code is in {n}"); } };
    for t in all.iter() { found(t, t.as_bytes()); }
    let l = files(a.to.parent().unwrap());
    assert!(["Engine/logs/front-door.log", "Engine/manage/safe.json", "Copy/northstar.key"].iter().all(|n| l.contains_key(*n)), "{:?}", l.keys());
    for (n, b) in &l { found(n, b); }
}

/// Ended at any moment: no folder has the name of a copy and isn't one, and the next one works and clears the rest away.
#[tokio::test(flavor = "multi_thread")]
async fn cut_off_at_any_moment() {
    let mut a = pc(10).await;
    let (code, _) = a.code().await;
    let was = a.chats().await;
    let good = a.good_copy().await;
    for at in ["safe-begun", "safe-files", "safe-database", "safe-checked", "safe-named"] {
        a.again(&[("NORTHSTAR_TEST_DIE", at)]);
        let n = a.whole().len();
        let to = a.stick.clone();
        a.dies("safe/copy", json!({ "to": to })).await;
        assert_eq!((a.whole().len() - n, names(&a.stick).iter().filter(|n| n.ends_with(".half")).count()), if at == "safe-named" { (1, 0) } else { (0, 1) }, "{at}");
        a.again(&[]);
        let (g, l) = (a.get("safe").await.1, a.whole());
        if at == "safe-named" { assert!(g["job"].is_null() && l.iter().any(|p| p != &good && g["last"]["path"] == p.to_str().unwrap()), "it got its name in time, so it counts: {g}"); }
        else { assert!(g["job"]["state"] == "failed" && g["job"]["error"].as_str().unwrap().contains("Start the backup again") && g["last"]["path"] == good.to_str().unwrap(), "{at}: {g}"); }
        assert!(names(&a.stick).iter().all(|n| !n.ends_with(".half")), "{at}: {:?}", names(&a.stick));
        for p in l { assert_eq!(mark(&p)["chats"], 10); }
    }
    // And by force, a little later each time. The drive is away at the next start, so what is half there is cleared by the next copy.
    let away = a.stick.with_file_name("Away");
    for i in 0..12u64 {
        let _ = a.post("safe/copy", json!({ "to": a.stick })).await;
        tokio::time::sleep(Duration::from_millis(i * 7)).await;
        a.m.kill();
        moved(&a.stick, &away);
        a.again(&[]);
        moved(&away, &a.stick);
        for p in a.whole() { let v = mark(&p); assert!(v["made"].is_number() && v["chats"] == 10 && p.join("Data/northstar.key").is_file(), "{i}: {v}"); }
    }
    let last = a.good_copy().await;
    // The same while it brings back: what has come is whole, and the next time the rest comes.
    let mut b = pc(0).await;
    b.again(&[("NORTHSTAR_TEST_DIE", "safe-back")]);
    assert_eq!(b.look(&good, &code).await.1["state"], "looked");
    b.dies("safe/back", json!({})).await;
    b.again(&[]);
    assert!(b.chats().await.len() == 1 && !b.to.join("from-a-copy").exists(), "the opened copy is closed again");
    let j = b.look(&good, &code).await.1;
    assert_eq!(parts(&j, "chats"), [9, 1, 0, 0], "{j}");
    b.post("safe/back", json!({})).await;
    assert_eq!((b.over().await["state"].clone(), b.chats().await == was), (json!("done"), true));
    assert!(last.is_dir() && names(&a.stick).iter().all(|n| !n.ends_with(".half")), "{:?}", names(&a.stick));
    assert_eq!(a.chats().await, was);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_full_drive_and_a_copy_that_went_wrong() {
    let mut a = pc(6).await;
    let (code, _) = a.code().await;
    let good = a.good_copy().await;
    let before = files(&good);
    // Not enough room: nothing is begun.
    a.again(&[("NORTHSTAR_TEST_FREE", "20980000")]);
    let (c, v) = a.post("safe/copy", json!({ "to": a.stick })).await;
    assert!(c == 507 && v["error"].as_str().unwrap().contains("Insufficient space"), "{v}");
    // It looked like enough, and ran full at any file.
    for n in [0, 3000, 5000, 9000, 14_000, 17_000, 40_000, 100_000] {
        a.again(&[("NORTHSTAR_TEST_FULL", &n.to_string())]);
        let j = a.copy().await;
        assert!(j["state"] == "failed" && j["error"] == "The destination drive is full. No data was changed, and the incomplete backup was removed.", "{n}: {j}");
        assert_eq!(names(&a.stick).len(), 1, "{n}: {:?}", names(&a.stick));
    }
    // Damaged between writing and looking at it: it doesn't count.
    for what in ["database", "key", "picture", "gone"] {
        a.again(&[("NORTHSTAR_TEST_SPOIL", what)]);
        let j = a.copy().await;
        assert!(j["state"] == "failed" && j["details"].as_str().unwrap().contains("the copy is not good"), "{what}: {j}");
        assert_eq!(names(&a.stick).len(), 1, "{what}");
    }
    a.again(&[]);
    assert_eq!((files(&good) == before, a.look(&good, &code).await.1["state"].clone()), (true, json!("looked")), "the one from before is as it was");
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn links_and_other_peoples_folders() {
    use std::os::unix::fs::symlink;
    let a = pc(4).await;
    a.code().await;
    let good = a.good_copy().await;
    // Somebody has put links there that look like copies, whole and half, and lead to a real one elsewhere.
    let far = a.to.parent().unwrap().join("Far/Northstar backup 2020-01-01 0000");
    std::fs::create_dir_all(&far).unwrap();
    for (n, b) in files(&good) { let p = far.join(n); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, b).unwrap(); }
    let was = files(&far);
    let (link, half) = (a.stick.join("Northstar backup 2020-01-01 0000"), a.stick.join("Northstar backup 2020-01-02 0000.half"));
    symlink(&far, &link).unwrap();
    symlink(&far, &half).unwrap();
    // Half a copy that another computer is writing right now, and a folder that isn't Northstar's.
    let theirs = a.stick.join("Northstar backup 2020-01-03 0000.half");
    std::fs::create_dir(&theirs).unwrap();
    std::fs::write(theirs.join(MARK), r#"{"northstar":"safety copy","whole":false,"store":"somebody else"}"#).unwrap();
    let other = a.stick.join("Northstar backup of my holiday");
    std::fs::create_dir(&other).unwrap();
    std::fs::write(other.join("beach.jpg"), "sand").unwrap();
    assert_eq!(a.get("safe/places").await.1["places"][0]["copies"].as_array().unwrap().len(), 1);
    a.good_copy().await;
    for p in [&link, &half, &other, &a.stick] { assert_eq!(a.post("safe/drop", json!({ "path": p })).await.0, 404, "{}", p.display()); }
    assert!(files(&far) == was && link.is_symlink() && half.is_symlink() && theirs.join(MARK).is_file() && other.join("beach.jpg").is_file());
    // A link inside a copy goes itself, and what it leads to stays. Somebody's own file in it holds it back.
    std::fs::remove_dir_all(good.join("Data/attachments")).unwrap();
    symlink(&far, good.join("Data/attachments")).unwrap();
    std::fs::write(good.join("mine.txt"), "mine").unwrap();
    let (c, v) = a.post("safe/drop", json!({ "path": good })).await;
    assert!(c == 409 && v["error"].as_str().unwrap().contains("contains other files") && good.join("Data/northstar.db").is_file(), "{v}");
    std::fs::remove_file(good.join("mine.txt")).unwrap();
    assert_eq!(a.post("safe/drop", json!({ "path": good })).await.0, 200);
    assert!(!good.exists() && files(&far) == was);
    // Not into Northstar's own folders, also by another name, and not into a copy.
    let round = a.to.parent().unwrap().join("Round");
    symlink(&a.to, &round).unwrap();
    for p in [a.to.clone(), a.to.join("attachments"), a.r.0.clone(), round, a.whole()[0].join("Data")] { assert_eq!(a.post("safe/copy", json!({ "to": p })).await.0, 400, "{}", p.display()); }
    for p in ["relative", "../up", "/nowhere/at/all"] { assert!([400, 404].contains(&a.post("safe/copy", json!({ "to": p })).await.0), "{p}"); }
}

#[cfg(unix)] // on Windows a test can't play another device
#[tokio::test(flavor = "multi_thread")]
async fn from_afar_only_once_more_to_the_same_place() {
    let mut a = pc(2).await;
    let ts = a.to.parent().unwrap().join("tailscale");
    std::fs::write(&ts, "#!/bin/sh\necho '{\"BackendState\":\"Running\",\"Self\":{\"UserID\":7},\"User\":{\"7\":{\"LoginName\":\"me@example.test\"}}}'\n").unwrap();
    std::fs::set_permissions(&ts, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    a.again(&[("NORTHSTAR_TEST_TAILSCALE", ts.to_str().unwrap())]);
    a.code().await;
    let own = [("tailscale-user-login", "me@example.test"), ("x-forwarded-for", "100.64.0.0")];
    let (c, v) = a.ask_as(&own, "GET", "/api/v1/manage/safe", Value::Null).await;
    assert!(c == 200 && v["here"] == false, "{c} {v}");
    for s in ["code", "confirm", "pick", "place", "auto", "look", "back", "drop"] { assert_eq!(a.ask_as(&own, "POST", &format!("/api/v1/manage/safe/{s}"), json!({ "path": a.stick, "to": a.stick })).await.0, 403, "{s}"); }
    assert_eq!(a.ask_as(&own, "GET", "/api/v1/manage/safe/places", Value::Null).await.0, 403);
    assert_eq!(a.ask_as(&own, "POST", "/api/v1/manage/safe/copy", json!({ "to": a.stick })).await.0, 409, "no place was set here yet");
    let first = a.good_copy().await;
    let other = a.to.parent().unwrap().join("Other");
    std::fs::create_dir(&other).unwrap();
    assert_eq!(a.ask_as(&own, "POST", "/api/v1/manage/safe/copy", json!({ "to": other })).await.0, 200);
    let j = a.over().await;
    assert!(j["state"] == "done" && Path::new(j["path"].as_str().unwrap()).parent() == first.parent() && names(&other).is_empty(), "{j}");
}

/// The copies that nobody presses for. A day lasts a third of a second here.
#[tokio::test(flavor = "multi_thread")]
async fn kept_fresh_by_itself() {
    let day = [("NORTHSTAR_TEST_DAY", "330")];
    let mut a = pc(3).await;
    a.code().await;
    let pressed = a.good_copy().await;
    a.again(&day);
    tokio::time::sleep(Duration::from_millis(900)).await;
    assert_eq!(a.whole(), std::slice::from_ref(&pressed), "off until it is switched on");
    assert_eq!((a.post("safe/auto", json!({ "on": true, "every": "hour", "to": a.stick })).await.0, a.post("safe/auto", json!({ "on": true, "every": "day" })).await.0), (400, 400));
    let (c, v) = a.post("safe/auto", json!({ "on": true, "every": "day", "to": a.stick })).await;
    assert!(c == 200 && v["auto"]["on"] == true && v["auto"]["every"] == "day" && v["auto"]["to"] == a.stick.to_str().unwrap() && v["auto"]["next"].is_number() && v["holds"]["chats"] == 3, "{v}");
    let alone = |a: &Pc| a.whole().into_iter().filter(|p| mark_if_there(p)["alone"] == true).collect::<Vec<_>>();
    async fn until(what: &str, is: impl Fn() -> bool) { let end = Instant::now() + Duration::from_secs(30); while !is() { assert!(Instant::now() < end, "never: {what}"); tokio::time::sleep(Duration::from_millis(20)).await; } }
    until("one by itself", || !alone(&a).is_empty()).await;
    let j = a.job().await; // asked once: between two asks it can have ended
    assert!(j.is_null() || j["alone"] == true, "nobody has to close anything: {j}");
    // One that says it was made so, and isn't in this Northstar's list. And one in the list whose folder says that somebody pressed for it.
    let strange = a.stick.join("Northstar backup 2020-05-05 0000");
    std::fs::create_dir(&strange).unwrap();
    let mut v = mark(&pressed);
    (v["alone"], v["made"]) = (json!(true), json!(5));
    std::fs::write(strange.join(MARK), v.to_string()).unwrap();
    let begun = a.stick.join("Northstar backup 2020-05-06 0000");
    std::fs::create_dir(&begun).unwrap();
    (v["alone"], v["made"]) = (json!(false), json!(6));
    std::fs::write(begun.join(MARK), v.to_string()).unwrap();
    a.m.kill();
    let f = a.r.0.join("manage/safe.json");
    let mut note: Value = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
    if note["alone"].is_null() { note["alone"] = json!([]); } // ended between the copy's name and this list: the next start writes it in
    note["alone"].as_array_mut().unwrap().push(json!({ "path": begun, "made": 6 }));
    std::fs::write(&f, note.to_string()).unwrap();
    a.again(&day);
    let when = |p: &Path| mark(p)["made"].as_i64().unwrap(); // a name is used again once its folder is gone
    let seen = std::cell::RefCell::new(std::collections::BTreeSet::new());
    until("seven of them, one after the other", || { let l = alone(&a); assert!(l.len() <= 5, "three stay, and one is new: {l:?}"); seen.borrow_mut().extend(l.iter().filter_map(|p| mark_if_there(p)["made"].as_i64())); seen.borrow().len() >= 8 }).await;
    a.post("safe/auto", json!({ "on": false })).await;
    a.over().await;
    let l = alone(&a);
    assert!(l.len() == 4 && l.contains(&strange) && pressed.is_dir() && begun.is_dir(), "{l:?}");
    assert!(l.iter().filter(|p| **p != strange).all(|p| seen.borrow().iter().rev().take(3).min().unwrap() <= &when(p)), "the newest stay");
    tokio::time::sleep(Duration::from_millis(800)).await;
    let (now, g) = (alone(&a), a.get("safe").await.1);
    assert!(now == l && g["auto"]["on"] == false && g["auto"]["next"].is_null() && g["auto"]["every"] == "day", "off is off: {g}");

    // Something is being answered: it waits, and says so.
    a.old.say("GET /gw/status", 200, json!({ "busy": 1 }));
    a.post("safe/auto", json!({ "on": true })).await;
    let why = async |w: &str| a.until("safe", |v| v["auto"]["why"].as_str().unwrap().contains(w)).await;
    why("Waiting for the current job to finish.").await;
    assert_eq!(alone(&a), l);
    // The drive is pulled out: no error, only a line on the page, and it goes on when it is back.
    let away = a.stick.with_file_name("Away");
    moved(&a.stick, &away);
    a.old.say("GET /gw/status", 200, json!({}));
    let g = why("Drive not connected.").await;
    assert!(g["job"].is_null() && g["auto"]["next"].as_i64().is_some(), "{g}");
    assert!(!a.stick.exists());
    // Its days can be changed meanwhile.
    assert_eq!(a.post("safe/auto", json!({ "on": true, "every": "week", "to": a.stick })).await.1["auto"]["every"], "week");
    moved(&away, &a.stick);
    until("the next one", || alone(&a).iter().any(|p| !l.contains(p))).await;
    let g = a.until("safe", |v| v["job"].is_null() && v["auto"]["next"].as_i64() > v["last"]["at"].as_i64()).await;
    assert_eq!((g["auto"]["why"].as_str(), g["auto"]["next"].as_i64().unwrap() - g["last"]["at"].as_i64().unwrap()), (Some(""), 7 * 330));
}

/// Cut off, full or stopped while nobody looks: nothing to close on the page, and the older ones stay.
#[tokio::test(flavor = "multi_thread")]
async fn by_itself_and_gone_wrong() {
    let mut a = pc(3).await;
    a.code().await;
    a.post("safe/auto", json!({ "on": true, "every": "month", "to": a.stick })).await;
    a.again(&[("NORTHSTAR_TEST_DAY", "3600000"), ("NORTHSTAR_TEST_FULL", "9000")]);
    let g = a.until("safe", |v| v["auto"]["why"].as_str().unwrap().contains("The destination drive is full")).await;
    assert!(g["job"].is_null() && names(&a.stick).is_empty(), "{g} {:?}", names(&a.stick));
    for at in ["safe-database", "safe-named"] {
        a.m.kill();
        a.m.env = vec![("NORTHSTAR_TEST_DRIVES", format!("Stick={}", a.stick.display())), ("NORTHSTAR_TEST_DAY", "3600000".into()), ("NORTHSTAR_TEST_DIE", at.into())];
        a.m.start();
        let end = Instant::now() + Duration::from_secs(20);
        while a.m.door.try_wait().unwrap().is_none() { assert!(Instant::now() < end); tokio::time::sleep(Duration::from_millis(10)).await; }
        a.again(&[]);
        let g = a.get("safe").await.1;
        assert!(g["job"].is_null() && names(&a.stick).len() == usize::from(at == "safe-named"), "{at}: {g} {:?}", names(&a.stick));
    }
    // That one got its name in the last moment: it counts, and it is in the list of those that may be cleared away.
    let note: Value = serde_json::from_slice(&std::fs::read(a.r.0.join("manage/safe.json")).unwrap()).unwrap();
    assert!(note["alone"].as_array().unwrap().len() == 1 && note["auto"]["made"] == note["last"]["at"] && note.get("going").is_none(), "{note}");
}

/// What is written beside a backup, for everybody to read, is believed only when it was Northstar that wrote it.
#[tokio::test(flavor = "multi_thread")]
async fn what_a_backup_says_of_itself() {
    let a = pc(3).await;
    let (code, _) = a.code().await;
    let d = a.good_copy().await;
    let (c, v) = a.look(&d, &code).await;
    assert!(c == 200 && v["made"] == mark(&d)["made"] && v["computer"] == mark(&d)["computer"] && v["left"] == json!([]), "{v}");
    for (k, to) in [("made", json!(4_102_444_800_000u64)), ("computer", json!("SOMEBODY-ELSE")), ("seal", Value::Null)] {
        let was = std::fs::read(d.join(MARK)).unwrap();
        let mut m = mark(&d);
        m[k] = to;
        std::fs::write(d.join(MARK), m.to_string()).unwrap();
        let (c, v) = a.look(&d, &code).await;
        assert_eq!((c, &v["state"], &v["made"], &v["computer"]), (200, &json!("looked"), &Value::Null, &Value::Null), "{k}: {v}");
        assert_eq!(v["left"], json!(["The date and PC name of this backup were changed after it was made. Its contents are verified separately."]), "{k}");
        std::fs::write(d.join(MARK), was).unwrap();
    }
}
/// A picture of a chat is damaged in the backup, and the chat is here, whole: it doesn't come in once more without its picture.
#[tokio::test(flavor = "multi_thread")]
async fn a_damaged_picture_makes_no_second_chat() {
    let a = pc(3).await;
    let (code, _) = a.code().await;
    let d = a.good_copy().await;
    for p in files(&d).into_keys().filter(|n| n.starts_with("Data/attachments/")) { let p = d.join(p); let mut x = std::fs::read(&p).unwrap(); x[20] ^= 1; std::fs::write(&p, x).unwrap(); }
    // One is gone here, one has gone on since, and one is as it was.
    a.ask_as(&[], "POST", "/gw/chats/delete", json!({ "ids": ["c_chat0000"], "forever": true })).await;
    let mut on = a.chats().await["c_chat0001"].clone();
    on["messages"].as_array_mut().unwrap().push(json!({ "id": "u9", "role": "user", "text": "And then?" }));
    on["updated"] = json!(9000);
    a.save(on).await;
    let was = a.chats().await;
    let (c, v) = a.look(&d, &code).await;
    assert!(c == 200 && parts(&v, "chats")[3] == 0, "{v}");
    a.post("safe/back", json!({})).await;
    let j = a.over().await;
    assert_eq!((&j["state"], parts(&j, "chats")[3]), (&json!("done"), 0), "{j}");
    let now = a.chats().await;
    for (id, c) in &was { assert_eq!(&now[id], c, "{id}"); }
    assert!(now.keys().filter(|k| !was.contains_key(*k)).all(|k| k == "c_chat0000"), "{:?}", now.keys());
}
/// Another drive at the same letter. Nobody finds their backup on it, and somebody else finds this PC's name.
#[tokio::test(flavor = "multi_thread")]
async fn another_drive_at_the_same_place() {
    let mut a = pc(3).await;
    a.code().await;
    std::fs::write(a.stick.join(".number"), "1111").unwrap();
    assert_eq!(a.post("safe/auto", json!({ "on": true, "every": "day", "to": a.stick })).await.0, 200);
    a.good_copy().await;
    let away = a.stick.with_file_name("His");
    moved(&a.stick, &away);
    std::fs::create_dir_all(&a.stick).unwrap();
    std::fs::write(a.stick.join(".number"), "2222").unwrap();
    const OTHER: &str = "A different drive is connected here. Connect the backup drive, or select this one as the new destination.";
    let (c, v) = a.post("safe/copy", json!({ "to": a.stick })).await;
    assert_eq!((c, v["error"].as_str().unwrap()), (409, OTHER));
    // By itself neither: it waits and says why.
    a.again(&[("NORTHSTAR_TEST_DAY", "200")]);
    let end = Instant::now() + Duration::from_secs(20);
    loop { let v = a.get("safe").await.1; if v["auto"]["why"] == OTHER { break; } assert!(Instant::now() < end, "{}", v["auto"]); tokio::time::sleep(Duration::from_millis(50)).await; }
    assert_eq!(names(&a.stick), [".number"]);
    a.again(&[]);
    // His own again.
    std::fs::remove_dir_all(&a.stick).unwrap();
    moved(&away, &a.stick);
    a.good_copy().await;
    // Or this one from now on, because he picked it.
    std::fs::write(a.stick.join(".number"), "3333").unwrap();
    assert_eq!(a.post("safe/auto", json!({ "on": true, "every": "day", "to": a.stick })).await.0, 200, "the switch alone picks nothing");
    assert_eq!(a.post("safe/copy", json!({ "to": a.stick })).await.0, 409);
    assert_eq!(a.post("safe/auto", json!({ "on": true, "every": "day", "to": a.stick, "picked": true })).await.0, 200);
    a.good_copy().await;
}
