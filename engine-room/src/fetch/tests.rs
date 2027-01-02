//! Downloads against a site that does everything a site can do wrong. Everything in here is made up, also the site.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::*;
use crate::{data::tests::{Home, home}, sha256_hex};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::SeqCst};

#[path = "made_up.rs"]
mod made_up;
use made_up::{Made, Site, model};

fn part(url: &str, rel: &str, body: Option<&[u8]>) -> Part { Part { url: url.into(), kind: "llm".into(), rel: rel.into(), bytes: body.map(|b| b.len() as u64), sha: body.map(sha256_hex).unwrap_or_default(), ..Part::default() } }
fn order(name: &str, parts: Vec<Part>) -> Order { Order { name: name.into(), feature: "chat".into(), parts, then: json!({}), open: None } }
fn quick() -> Pace { Pace { again: [10, 10, 10, 10, 10].map(Duration::from_millis).to_vec(), stall: Duration::from_millis(300), safe: Duration::from_millis(20), rest: Duration::from_millis(300), later: Duration::from_secs(600), spare: 1000, least: 100 } }

/// Northstar with a disk of its own size, which can be ended and started again on the same folder.
struct Room { f: Arc<Fetch>, end: CancellationToken, runs: Option<tokio::task::JoinHandle<()>>, heard: mpsc::UnboundedReceiver<News>, done: Arc<Mutex<Vec<String>>> }
struct World { h: Home, site: Site, free: Arc<AtomicU64>, pace: Pace, fails: Arc<Mutex<Option<String>>> }
impl World {
    async fn new() -> World { World { h: home(), site: Site::new().await, free: Arc::new(AtomicU64::new(1 << 40)), pace: quick(), fails: Arc::default() } }
    fn root(&self) -> PathBuf { self.h.0.join("Engine") }
    fn file(&self, rel: &str) -> Option<Vec<u8>> { std::fs::read(self.root().join("models").join(rel)).ok() }
    fn names(&self) -> Vec<String> { let mut l: Vec<_> = std::fs::read_dir(self.root().join("models")).into_iter().flatten().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect(); l.sort(); l }
    fn start(&self) -> Room {
        let data = Arc::new(self.h.open());
        let net = Arc::new(Net::new(&self.root(), data.clone(), Some(self.site.at.clone())).unwrap());
        let done: Arc<Mutex<Vec<String>>> = Arc::default();
        let (d, fails, free) = (done.clone(), self.fails.clone(), self.free.clone());
        let (f, heard) = Fetch::with(self.root(), data, net, Live::new(), self.pace.clone(), Arc::new(move |_, x| { if let Some(e) = fails.lock().unwrap().clone() { return Err(e); } d.lock().unwrap().push(x.name.clone()); Ok(()) }), Box::new(move |_| Some(("c:".into(), free.load(SeqCst)))));
        let end = CancellationToken::new();
        Room { runs: Some(tokio::spawn(f.clone().run(end.clone()))), f, end, heard, done }
    }
}
impl Room {
    async fn add(&self, o: Order) -> String { self.f.add(o, None).await.unwrap() }
    async fn see(&self, id: &str) -> Value { self.f.list().await.unwrap()["list"].as_array().unwrap().iter().find(|d| d["id"] == *id).cloned().unwrap_or_default() }
    async fn until(&self, id: &str, what: impl Fn(&Value) -> bool) -> Value {
        for _ in 0..2000 { let d = self.see(id).await; if what(&d) { return d; } tokio::time::sleep(Duration::from_millis(5)).await; }
        panic!("it stays {}", self.see(id).await)
    }
    async fn state(&self, id: &str, s: &str) -> Value { self.until(id, |d| d["state"] == *s).await }
    async fn end(mut self) { self.end.cancel(); self.runs.take().unwrap().await.unwrap(); }
    /// Ends it in the middle of whatever it does. (tests/downloads.rs kills the whole program.)
    async fn cut(mut self) { let r = self.runs.take().unwrap(); r.abort(); let _ = r.await; for x in self.f.running.lock().unwrap().values() { x.end.cancel(); } while !self.f.running.lock().unwrap().is_empty() { tokio::time::sleep(Duration::from_millis(5)).await; } }
}
const A: &str = "https://models.example/a.gguf";
const PA: &str = "/models.example/a.gguf";

#[tokio::test]
async fn a_model_arrives_and_is_marked_as_whole() {
    let w = World::new().await;
    let body = model(3_000_000, 1);
    w.site.put(PA, Made::of(&body));
    let mut r = w.start();
    let id = r.add(order("A", vec![part(A, "a.gguf", Some(&body))])).await;
    let d = r.state(&id, "done").await;
    assert_eq!((&d["have"], &d["bytes"], &d["can"]), (&json!(body.len()), &json!(body.len()), &json!(["clear"])));
    assert_eq!((w.file("a.gguf").unwrap() == body, w.names()), (true, vec!["a.gguf".to_string(), "a.gguf.done".into()]));
    assert_eq!(*r.done.lock().unwrap(), ["A"]);
    assert!(matches!(r.heard.recv().await, Some(News::Done(_))));
    let log = r.f.data.connections().unwrap();
    assert_eq!((log.len(), &log[0]["host"]), (1, &json!("models.example")), "one line for one place");
    assert!(r.f.act(&id, Act::Clear).await.unwrap() && r.see(&id).await.is_null() && w.file("a.gguf").is_some());
}
#[tokio::test]
async fn a_dropped_connection_goes_on_where_it_was() {
    let w = World::new().await;
    let body = model(2_000_000, 2);
    w.site.put(PA, Made { cut: Some(300_000), ..Made::of(&body) });
    let r = w.start();
    let id = r.add(order("A", vec![part(A, "a.gguf", Some(&body))])).await;
    r.state(&id, "done").await;
    assert_eq!(w.file("a.gguf").unwrap(), body);
    let asked = w.site.asked(PA);
    // Many more drops than tries: each brought something new, so it never gave up. And no byte came twice.
    assert!(asked.len() >= 7 && asked[1].contains("bytes=300000-") && asked[2].contains("bytes=600000-"), "{asked:?}");
}
#[tokio::test]
async fn a_site_that_only_sends_all_of_it_is_taken_from_the_start() {
    let w = World::new().await;
    let body = model(900_000, 3);
    w.site.put(PA, Made { cut: Some(500_000), cuts: 1, whole_only: true, ..Made::of(&body) });
    let r = w.start();
    let id = r.add(order("A", vec![part(A, "a.gguf", Some(&body))])).await;
    r.state(&id, "done").await;
    assert_eq!(w.file("a.gguf").unwrap(), body);
    // And one that never gets further is given up, not asked for ever.
    w.site.put("/models.example/b.gguf", Made { cut: Some(500_000), whole_only: true, ..Made::of(&body) });
    let id = r.add(order("B", vec![part("https://models.example/b.gguf", "b.gguf", Some(&body))])).await;
    assert_eq!(r.state(&id, "failed").await["code"], "connection");
}
#[tokio::test]
async fn it_gives_up_after_a_while_and_go_on_goes_on() {
    let w = World::new().await;
    let body = model(1_000_000, 4);
    w.site.put(PA, Made { cut: Some(400_000), cuts: 1, ..Made::of(&body) });
    let mut r = w.start();
    let id = r.add(order("A", vec![part(A, "a.gguf", Some(&body))])).await;
    r.until(&id, |d| d["have"] == 400_000).await;
    w.site.change(PA, |m| m.code = 503);
    let d = r.state(&id, "failed").await;
    assert_eq!((&d["code"], &d["have"], &d["can"]), (&json!("connection"), &json!(400_000), &json!(["go-on", "stop"])));
    assert!(matches!(r.heard.recv().await, Some(News::Failed(_))));
    w.site.change(PA, |m| m.code = 200);
    assert!(r.f.act(&id, Act::GoOn).await.unwrap() && r.f.act(&id, Act::GoOn).await.unwrap());
    r.state(&id, "done").await;
    assert!(w.site.asked(PA).last().unwrap().contains("bytes=400000-"));
    assert_eq!(w.file("a.gguf").unwrap(), body);
}
#[tokio::test]
async fn silence_counts_as_a_dropped_connection() {
    let w = World::new().await;
    let body = model(1_000_000, 5);
    w.site.put(PA, Made { ..Made::of(&body) });
    w.site.change(PA, |m| m.slow = Duration::from_millis(700));
    let r = w.start();
    let id = r.add(order("A", vec![part(A, "a.gguf", Some(&body))])).await;
    let d = r.until(&id, |d| !d["trying"].is_null()).await;
    assert_eq!(d["trying"]["why"], "The connection timed out.");
    w.site.change(PA, |m| m.slow = Duration::ZERO);
    r.state(&id, "done").await;
    assert_eq!(w.file("a.gguf").unwrap(), body);
}
#[tokio::test]
async fn a_wrong_file_never_gets_the_name() {
    let w = World::new().await;
    let (good, bad) = (model(800_000, 6), model(800_000, 7));
    // Damaged once: fetched again. Damaged twice: gone, with a reason.
    w.site.put(PA, Made::of(&bad));
    let r = w.start();
    let id = r.add(order("A", vec![part(A, "a.gguf", Some(&good))])).await;
    let d = r.state(&id, "failed").await;
    assert_eq!((&d["code"], &d["have"], w.names()), (&json!("checksum"), &json!(0), Vec::<String>::new()));
    assert_eq!(w.site.asked(PA).len(), 2);
    w.site.put(PA, Made::of(&good));
    r.f.act(&id, Act::GoOn).await.unwrap();
    r.state(&id, "done").await;
    assert_eq!(w.file("a.gguf").unwrap(), good);
    // Without a checksum its size and its first bytes must do.
    for (name, body, more) in [("page.gguf", b"<!DOCTYPE html><html><body>Please sign in to go on. This is a page and not a file, and it is long enough.".to_vec(), ""), ("note.safetensors", b"version https://git-lfs.github.com/spec/v1\noid sha256:abc\nsize 12345678901\n and more".to_vec(), ""), ("else.gguf", vec![7; 5000], "")] {
        w.site.put(&format!("/models.example/{name}"), Made { more: more.into(), ..Made::of(&body) });
        let id = r.add(order(name, vec![Part { bytes: None, sha: String::new(), ..part(&format!("https://models.example/{name}"), name, None) }])).await;
        let d = r.state(&id, "failed").await;
        assert_eq!(d["code"], "wrong", "{name} {d}");
    }
}
#[tokio::test]
async fn another_file_at_the_same_address() {
    let w = World::new().await;
    let (old, new) = (model(1_000_000, 8), model(1_200_000, 9));
    w.site.put(PA, Made { cut: Some(300_000), cuts: 1, ..Made::of(&old) });
    let r = w.start();
    // No checksum is known: the new one counts, from its beginning. Never half of each.
    let id = r.add(order("A", vec![part(A, "a.gguf", None)])).await;
    r.until(&id, |d| d["have"].as_u64() >= Some(300_000)).await;
    w.site.put(PA, Made { tag: "v2".into(), ..Made::of(&new) });
    let d = r.state(&id, "done").await;
    assert_eq!((w.file("a.gguf").unwrap() == new, &d["bytes"]), (true, &json!(new.len())));
    // The checksum of a pick is for the file that was picked: another one is refused.
    w.site.put("/models.example/b.gguf", Made::of(&new));
    let id = r.add(order("B", vec![part("https://models.example/b.gguf", "b.gguf", Some(&old))])).await;
    assert_eq!(r.state(&id, "failed").await["code"], "changed");
    assert!(w.file("b.gguf").is_none());
}
#[tokio::test]
async fn hugging_face_says_the_checksum_and_gets_the_key_alone() {
    let w = World::new().await;
    let body = model(500_000, 10);
    w.h.write("Engine/secrets/huggingface-token.txt", " made-up-key \n");
    w.site.put("/huggingface.co/o/m/resolve/main/a.gguf", Made { sha: Some(sha256_hex(&body)), ..Made::of(&body) });
    let r = w.start();
    let id = r.add(order("A", vec![part("https://huggingface.co/o/m/resolve/main/a.gguf", "a.gguf", None)])).await;
    r.state(&id, "done").await;
    assert_eq!(r.f.data.download(&id).unwrap().unwrap().parts[0].sha, sha256_hex(&body), "nobody gave it, the site did");
    let all = w.site.asked.lock().unwrap().clone();
    assert!(all.iter().filter(|a| a.starts_with("/huggingface.co")).all(|a| a.contains("Bearer made-up-key")) && all.iter().filter(|a| a.starts_with("/cdn.example")).all(|a| !a.contains("made-up-key")), "{all:?}");
    // A damaged one is found with it.
    w.site.put("/huggingface.co/o/m/resolve/main/b.gguf", Made { sha: Some(sha256_hex(b"other")), ..Made::of(&body) });
    let id = r.add(order("B", vec![part("https://huggingface.co/o/m/resolve/main/b.gguf", "b.gguf", None)])).await;
    assert_eq!(r.state(&id, "failed").await["code"], "checksum");
}
#[tokio::test]
async fn what_the_site_says_no_to() {
    let w = World::new().await;
    let r = w.start();
    for (code, more, word, tries) in [(401, "", "login", 1), (403, "", "login", 1), (404, "", "gone", 1), (410, "", "gone", 1), (429, "", "connection", 6), (302, "location: http://models.example/x\r\n", "address", 1), (302, "location: https://127.0.0.1/x\r\n", "address", 1), (302, "location: https://192.168.1.4/x\r\n", "address", 1), (302, "location: https://models.example/n.gguf\r\n", "address", 6)] {
        w.site.asked.lock().unwrap().clear();
        w.site.put("/models.example/n.gguf", Made { code, more: more.into(), ..Made::of(b"") });
        let id = r.add(order("N", vec![part("https://models.example/n.gguf", "n.gguf", Some(b"GGUF...."))])).await;
        let d = r.state(&id, "failed").await;
        assert_eq!((d["code"].as_str().unwrap(), w.site.asked("/models.example/n.gguf").len()), (word, tries), "{code} {more} {d}");
        assert!(r.f.act(&id, Act::Stop).await.unwrap());
        r.f.clear().await.unwrap();
    }
}
#[tokio::test]
async fn the_space_is_for_the_whole_set() {
    let w = World::new().await;
    let body = model(400_000, 11);
    for n in ["a", "b", "c"] { w.site.put(&format!("/models.example/{n}.gguf"), Made::of(&body)); }
    let three = || order("Three", ["a", "b", "c"].iter().map(|n| part(&format!("https://models.example/{n}.gguf"), &format!("{n}.gguf"), Some(&body))).collect());
    // Two of the three would fit: today two would be fetched, and the third fails.
    w.free.store(1_000_000, SeqCst);
    let r = w.start();
    let id = r.add(three()).await;
    let d = r.state(&id, "failed").await;
    assert_eq!((&d["code"], w.names().len(), w.site.asked.lock().unwrap().len()), (&json!("space"), 0, 0));
    w.free.store(1_300_000, SeqCst);
    r.f.act(&id, Act::GoOn).await.unwrap();
    r.state(&id, "done").await;
    // The disk fills up while it runs: what is here stays.
    w.site.put("/models.example/big.gguf", Made { slow: Duration::from_millis(5), ..Made::of(&body) });
    let id = r.add(order("Big", vec![part("https://models.example/big.gguf", "big.gguf", Some(&body))])).await;
    r.until(&id, |d| d["have"].as_u64() > Some(50_000)).await;
    w.free.store(50, SeqCst);
    let d = r.state(&id, "failed").await;
    assert!(d["code"] == "space" && d["have"].as_u64() > Some(0) && w.root().join("models/big.gguf.part").exists(), "{d}");
}
#[tokio::test]
async fn pause_stop_and_go_on() {
    let w = World::new().await;
    let body = model(600_000, 12);
    w.site.put(PA, Made { slow: Duration::from_millis(4), ..Made::of(&body) });
    let r = w.start();
    let id = r.add(order("A", vec![part(A, "a.gguf", Some(&body))])).await;
    r.until(&id, |d| d["have"].as_u64() > Some(60_000)).await;
    assert!(r.f.act(&id, Act::Pause).await.unwrap());
    let d = r.see(&id).await;
    let have = d["have"].as_u64().unwrap();
    assert!(d["state"] == "paused" && have > 60_000 && at(&w.root().join("models/a.gguf.part")) == Some(have), "{d}");
    tokio::time::sleep(Duration::from_millis(60)).await;
    assert_eq!(r.see(&id).await["have"], json!(have), "it really stands still");
    // Also after a restart.
    r.end().await;
    let r = w.start();
    tokio::time::sleep(Duration::from_millis(60)).await;
    assert_eq!(r.see(&id).await["state"], "paused");
    w.site.change(PA, |m| m.slow = Duration::from_millis(1));
    r.f.act(&id, Act::GoOn).await.unwrap();
    r.until(&id, |d| d["have"].as_u64() > Some(have + 10_000)).await;
    assert!(w.site.asked(PA).last().unwrap().contains(&format!("bytes={have}-")));
    assert!(r.f.act(&id, Act::Stop).await.unwrap() && r.f.act(&id, Act::Stop).await.unwrap());
    assert_eq!((r.see(&id).await["state"].as_str(), w.names()), (Some("stopped"), vec![]));
    assert!(!r.f.act("d_0123456789", Act::Stop).await.unwrap());
}
#[tokio::test]
async fn two_at_a_time_and_a_shared_file_once() {
    let w = World::new().await;
    let (body, text) = (model(200_000, 13), model(300_000, 14));
    for n in ["a", "b", "c", "d"] { w.site.put(&format!("/models.example/{n}.gguf"), Made { slow: Duration::from_millis(3), ..Made::of(&body) }); }
    w.site.put("/models.example/text.gguf", Made { slow: Duration::from_millis(2), ..Made::of(&text) });
    let r = w.start();
    let with = |n: &str| order(n, vec![part("https://models.example/text.gguf", "text.gguf", Some(&text)), part(&format!("https://models.example/{n}.gguf"), &format!("{n}.gguf"), Some(&body))]);
    let (a, b) = (r.add(with("a")).await, r.add(with("b")).await);
    let alone = |n: &str| order(n, vec![part(&format!("https://models.example/{n}.gguf"), &format!("{n}.gguf"), Some(&body))]);
    let (c, d) = (r.add(alone("c")).await, r.add(alone("d")).await);
    let most = Arc::new(AtomicUsize::new(0));
    r.until(&d, |_| { most.fetch_max(r.f.busy(), SeqCst); r.f.busy() == 0 && w.names().len() == 10 }).await;
    assert_eq!((most.load(SeqCst), w.site.asked("/models.example/text.gguf").len()), (2, 1));
    for id in [&a, &b, &c, &d] { r.state(id, "done").await; }
    // Stop deletes what this one brought, not what another one needs or what was here.
    w.site.put("/models.example/e.gguf", Made { slow: Duration::from_millis(9), ..Made::of(&body) });
    let e = r.add(with("e")).await;
    r.until(&e, |d| d["file"] == 2 && d["have"].as_u64() > Some(300_000)).await;
    r.f.act(&e, Act::Stop).await.unwrap();
    assert!(w.file("text.gguf").is_some() && w.file("e.gguf").is_none());
}
#[tokio::test]
async fn asked_twice_it_is_one_download() {
    let w = World::new().await;
    let body = model(300_000, 15);
    w.site.put(PA, Made { slow: Duration::from_millis(2), ..Made::of(&body) });
    let r = w.start();
    let o = || order("A", vec![part(A, "a.gguf", Some(&body))]);
    let (x, y) = tokio::join!(r.f.add(o(), None), r.f.add(o(), None));
    assert_eq!(x, y);
    let id = x.unwrap();
    // The same place, but from somewhere else.
    assert_eq!(r.f.add(order("B", vec![part("https://other.example/a.gguf", "A.gguf", None)]), None).await.unwrap_err().0, 409);
    r.state(&id, "done").await;
    assert_eq!(w.site.asked(PA).len(), 1);
    // It is here: nothing is fetched, but what it is for is done again.
    let id = r.add(o()).await;
    r.state(&id, "done").await;
    assert_eq!((w.site.asked(PA).len(), r.done.lock().unwrap().len()), (1, 2));
    // Somebody's own file of that name is never overwritten or deleted.
    w.h.write("Engine/models/mine.gguf", "my own");
    assert_eq!(r.f.add(order("M", vec![part("https://models.example/mine.gguf", "mine.gguf", None)]), None).await.unwrap_err().0, 409);
    for (kind, rel) in [("llm", "../x.gguf"), ("llm", "a/../../x.gguf"), ("llm", "C:/x.gguf"), ("llm", ""), ("other", "x.gguf"), ("llm", "/x.gguf")] { assert_eq!(r.f.add(order("X", vec![Part { kind: kind.into(), rel: rel.into(), ..part(A, "", None) }]), None).await.unwrap_err().0, 400, "{kind} {rel}"); }
    assert_eq!(r.f.add(order("X", vec![part("http://models.example/a.gguf", "x.gguf", None)]), None).await.unwrap_err().0, 400);
}
#[tokio::test]
async fn a_set_that_is_asked_for_file_by_file() {
    let w = World::new().await;
    let body = model(100_000, 16);
    for n in ["m-00001-of-00002", "m-00002-of-00002", "eyes"] { w.site.put(&format!("/models.example/{n}.gguf"), Made::of(&body)); }
    let r = w.start();
    let one = |n: &str, main: bool| Order { then: if main { json!({ "do": "use", "roles": ["chat"], "main": format!("{n}.gguf") }) } else { json!({ "do": "use", "roles": ["chat"] }) }, ..order(if main { "Model" } else { n }, vec![part(&format!("https://models.example/{n}.gguf"), &format!("{n}.gguf"), None)]) };
    let set = || Some(("g1".to_string(), 3));
    let a = r.f.add(one("m-00002-of-00002", false), set()).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await; // the first is here before the second is asked for
    let b = r.f.add(one("m-00001-of-00002", true), set()).await.unwrap();
    let c = r.f.add(one("eyes", false), set()).await.unwrap();
    assert!(a == b && b == c);
    let d = r.state(&a, "done").await;
    assert_eq!((&d["files"], &d["name"], &d["use"]), (&json!(3), &json!("Model"), &json!(["chat"])));
    let x = r.f.data.download(&a).unwrap().unwrap().then;
    assert_eq!((&x["main"], r.done.lock().unwrap().len()), (&json!("m-00001-of-00002.gguf"), 1));
    // One that never comes: the others are used all the same.
    let a = r.f.add(Order { parts: vec![part(A, "a.gguf", None)], ..one("a", true) }, Some(("g2".into(), 2))).await.unwrap();
    w.site.put(PA, Made::of(&body));
    assert_eq!(r.until(&a, |d| d["state"] == "done" || d["state"] == "failed").await["files"], 1);
}
#[tokio::test]
async fn settings_that_cannot_be_written() {
    let w = World::new().await;
    let body = model(100_000, 17);
    w.site.put(PA, Made::of(&body));
    *w.fails.lock().unwrap() = Some("config can't be written".into());
    let r = w.start();
    let id = r.add(order("A", vec![part(A, "a.gguf", Some(&body))])).await;
    assert_eq!(r.state(&id, "failed").await["code"], "settings");
    *w.fails.lock().unwrap() = None;
    r.f.act(&id, Act::GoOn).await.unwrap();
    r.state(&id, "done").await;
    assert_eq!((w.site.asked(PA).len(), r.done.lock().unwrap().len()), (1, 1), "only that was tried again");
}
#[tokio::test]
async fn cut_off_at_any_moment_it_goes_on_by_itself() {
    let w = World::new().await;
    let body = model(1_500_000, 18);
    w.site.put(PA, Made { slow: Duration::from_micros(300), ..Made::of(&body) });
    let r = w.start();
    let id = r.add(order("A", vec![part(A, "a.gguf", Some(&body))])).await;
    r.cut().await;
    let mut cuts = 0;
    // Each time a little longer than the last: a slow computer can need more than any fixed wait to open the list and fetch a piece.
    for wait in (0..).map(|i| 3 + (i * 17) % 90 + i) {
        let r = w.start();
        tokio::time::sleep(Duration::from_millis(wait)).await;
        let over = r.see(&id).await["state"] == "done";
        r.cut().await;
        // Whatever stood behind the last safe byte is rubbish now.
        let p = w.root().join("models/a.gguf.part");
        if let Ok(mut f) = std::fs::File::options().append(true).open(&p) { std::io::Write::write_all(&mut f, &[0xEE; 5000]).unwrap(); }
        if over { break; }
        cuts += 1;
        assert!(cuts < 400);
    }
    assert!(cuts > 3, "{cuts}");
    assert_eq!((w.file("a.gguf").unwrap() == body, w.names()), (true, vec!["a.gguf".to_string(), "a.gguf.done".into()]));
}
#[tokio::test]
async fn cut_off_between_whole_and_its_name() {
    let w = World::new().await;
    let body = model(50_000, 19);
    let r = w.start();
    r.f.data.add_download("d_aaaaaaaaaa", "A", "", vec![Part { whole: true, have: body.len() as u64, ..part(A, "a.gguf", Some(&body)) }], json!({})).unwrap();
    r.f.data.add_download("d_bbbbbbbbbb", "B", "", vec![Part { whole: true, have: body.len() as u64, ..part("https://models.example/b.gguf", "b.gguf", Some(&body)) }], json!({})).unwrap();
    r.f.data.add_download("d_cccccccccc", "C", "", vec![Part { have: 7, ..part("https://models.example/c.gguf", "c.gguf", Some(&body)) }], json!({})).unwrap();
    r.f.data.change_download("d_cccccccccc", |d| { d.state = State::Stopped; true }).unwrap();
    r.cut().await;
    let m = w.root().join("models");
    std::fs::create_dir_all(&m).unwrap();
    std::fs::write(m.join("a.gguf.part"), &body).unwrap(); // whole, not named yet
    std::fs::write(m.join("b.gguf"), &body).unwrap(); // named, not marked yet
    std::fs::write(m.join("c.gguf.part"), b"GGUF...").unwrap(); // stopped, not deleted yet
    let r = w.start();
    for id in ["d_aaaaaaaaaa", "d_bbbbbbbbbb"] { r.state(id, "done").await; }
    assert_eq!((w.site.asked.lock().unwrap().len(), w.names()), (0, ["a.gguf", "a.gguf.done", "b.gguf", "b.gguf.done"].map(String::from).to_vec()));
}
#[tokio::test]
async fn the_page_hears_every_change_and_the_progress() {
    let w = World::new().await;
    let body = model(900_000, 20);
    w.site.put(PA, Made { slow: Duration::from_millis(6), ..Made::of(&body) });
    let r = w.start();
    let mut s = r.f.live.answer(&axum::http::HeaderMap::new(), true, None).into_body();
    let id = r.add(order("A", vec![part(A, "a.gguf", Some(&body))])).await;
    let (mut states, mut haves, mut speeds) = (Vec::new(), std::collections::BTreeSet::new(), 0);
    let until = tokio::time::Instant::now() + Duration::from_secs(20);
    while states.last().is_none_or(|s| s != "done") {
        let f = tokio::time::timeout_at(until, http_body_util::BodyExt::frame(&mut s)).await.unwrap().unwrap().unwrap().into_data().unwrap();
        for l in String::from_utf8(f.to_vec()).unwrap().lines().filter_map(|l| l.strip_prefix("data: ")) {
            let v: Value = serde_json::from_str(l).unwrap();
            let Some(d) = v["list"].as_array().and_then(|l| l.iter().find(|d| d["id"] == id.as_str())) else { continue };
            let state = d["state"].as_str().unwrap().to_string();
            if states.last() != Some(&state) { states.push(state); }
            haves.insert(d["have"].as_u64().unwrap());
            speeds += usize::from(d["speed"].as_u64().is_some_and(|s| s > 100_000) && d["left"].is_u64());
        }
    }
    let order = ["waiting", "looking", "getting", "checking", "finishing", "done"];
    let places: Vec<_> = states.iter().map(|s| order.iter().position(|o| o == s).unwrap()).collect();
    assert!(places.is_sorted() && states.contains(&"getting".to_string()) && haves.len() >= 3 && speeds > 0, "{states:?} {haves:?} {speeds}");
}
/// The speed is what arrived over time, and the time left is the rest of the files at that speed. Without one there is no number.
#[test]
fn speed_and_time_left_are_measured_or_not_told() {
    let now = |seen: &[(u64, u64)], arrived: u64| Now { have: arrived, arrived, seen: seen.iter().map(|(ms, b)| (Instant::now().checked_sub(Duration::from_millis(*ms)).unwrap(), *b)).collect(), ..Now::default() };
    let d = |bytes: Option<u64>, state: State| Download { n: 1, id: "d_a".into(), state, asked: 0, changed: 0, name: "A".into(), feature: "chat".into(), then: json!({}), code: String::new(), why: String::new(),
        parts: vec![Part { bytes: Some(1_000_000_000), have: 1_000_000_000, whole: true, ..Part::default() }, Part { bytes, ..Part::default() }] };
    let told = |bytes, state, n: &Now| { let v = show(&d(bytes, state), Some(&Now { file: 1, ..n.clone() }), false); (v["speed"].as_u64(), v["left"].as_u64()) };
    // 40 MB in the last 4 seconds, after 60 MB before them: 10 MB a second, and 900 MB to go.
    let moving = now(&[(4000, 60_000_000), (200, 98_000_000)], 100_000_000);
    let (s, l) = told(Some(1_000_000_000), State::Getting, &moving);
    assert!(s.is_some_and(|s| (9_500_000..=10_000_000).contains(&s)) && l.is_some_and(|l| (89..=95).contains(&l)), "{s:?} {l:?}");
    assert!(matches!(told(None, State::Getting, &moving), (Some(_), None)), "a file whose size nobody knows: how fast, but not how long");
    assert_eq!(told(Some(1_000_000_000), State::Getting, &now(&[], 0)), (None, None), "nothing yet");
    assert_eq!(told(Some(1_000_000_000), State::Getting, &now(&[(300, 1_000_000)], 9_000_000)), (None, None), "too early to tell");
    assert_eq!(told(Some(1_000_000_000), State::Getting, &now(&[(9000, 1_000_000), (6000, 90_000_000)], 90_000_000)), (Some(0), None), "nothing for six seconds: that is told, and no time is made up");
    assert_eq!(told(Some(1_000_000_000), State::Checking, &moving), (None, None));
    assert_eq!(told(Some(1_000_000_000), State::Getting, &Now { trying: Some(("Connection lost.".into(), 1)), ..moving.clone() }), (None, None), "it waits to try again");
}
#[test]
fn a_full_disk_is_told_from_a_broken_one() {
    let e = |n| work::disk(Path::new("a.gguf"), &std::io::Error::from_raw_os_error(n)).code;
    assert_eq!((e(if cfg!(windows) { 112 } else { 28 }), e(if cfg!(windows) { 21 } else { 5 })), ("space", "disk"));
}
fn song(rel: &str, body: &[u8]) -> Part { Part { kind: "music".into(), ..part(&format!("https://models.example/{}", rel.replace('/', "-")), rel, Some(body)) } }
/// An engine's own files of an older version stay, all of them, until all the new ones are here. Stop on the way leaves the old ones.
#[tokio::test]
async fn an_engines_older_files_are_replaced_at_the_end_or_not_at_all() {
    let w = World::new().await;
    let (old, new, big) = (model(5_000, 1), model(6_000, 2), model(900_000, 3));
    let at = |n: &str| models::place(&w.root(), "music", n).unwrap();
    w.h.write("Engine/audio/ace-step/checkpoints/vae/m.gguf", &old); w.h.write("Engine/audio/ace-step/checkpoints/vae/m.gguf.done", "");
    w.site.put("/models.example/vae-m.gguf", Made::of(&new));
    w.site.put("/models.example/dit-m.gguf", Made { slow: Duration::from_millis(8), ..Made::of(&big) });
    let r = w.start();
    let ask = || Order { feature: "music".into(), ..order("Song", vec![song("vae/m.gguf", &new), song("dit/m.gguf", &big)]) };
    let id = r.add(ask()).await;
    r.until(&id, |d| d["file"] == 2 && d["have"].as_u64() > Some(100_000)).await;
    assert_eq!(std::fs::read(at("vae/m.gguf")).unwrap(), old);
    r.f.act(&id, Act::Stop).await.unwrap();
    assert_eq!((std::fs::read(at("vae/m.gguf")).unwrap(), models::beside(&at("vae/m.gguf"), "part").exists(), at("dit/m.gguf").exists()), (old.clone(), false, false));
    // And cut off in the middle, it still knows which is which.
    let id = r.add(ask()).await;
    r.until(&id, |d| d["file"] == 2 && d["have"].as_u64() > Some(100_000)).await;
    r.cut().await;
    let r = w.start();
    r.state(&id, "done").await;
    assert_eq!((std::fs::read(at("vae/m.gguf")).unwrap(), std::fs::read(at("dit/m.gguf")).unwrap(), w.site.asked("/models.example/vae-m.gguf").len()), (new.clone(), big, 2));
    assert_eq!(std::fs::read_to_string(models::done(&at("vae/m.gguf"))).unwrap(), sha256_hex(&new), "the mark says which version it is");
}
/// Two versions of a model are often just as big. The checksum tells them apart, and the person decides.
#[tokio::test]
async fn another_version_that_is_just_as_big_is_seen() {
    let w = World::new().await;
    let (old, new) = (model(100_000, 1), model(100_000, 2));
    w.h.write("Engine/models/a.gguf", &old); w.h.write("Engine/models/a.gguf.done", "");
    w.site.put(PA, Made::of(&new));
    let r = w.start();
    let id = r.add(order("A", vec![part(A, "a.gguf", Some(&new))])).await;
    let d = r.state(&id, "failed").await;
    assert!(d["why"].as_str().unwrap().contains("Another version of a.gguf"), "{d}");
    assert!(w.file("a.gguf").unwrap() == old && w.site.asked(PA).is_empty());
    // Deleted, then Go on.
    std::fs::remove_file(w.root().join("models/a.gguf")).unwrap(); std::fs::remove_file(w.root().join("models/a.gguf.done")).unwrap();
    r.f.act(&id, Act::GoOn).await.unwrap();
    r.state(&id, "done").await;
    assert_eq!(w.file("a.gguf").unwrap(), new);
    // The very same one is here, with a mark from before: read once, taken, and not fetched.
    w.h.write("Engine/models/b.gguf", &new); w.h.write("Engine/models/b.gguf.done", "");
    let id = r.add(order("B", vec![part("https://models.example/b.gguf", "b.gguf", Some(&new))])).await;
    r.state(&id, "done").await;
    assert_eq!(std::fs::read_to_string(w.root().join("models/b.gguf.done")).unwrap(), sha256_hex(&new));
}
/// Manage asks this before it deletes or renames.
#[tokio::test]
async fn what_a_download_needs_nobody_takes_away() {
    let w = World::new().await;
    let body = model(900_000, 1);
    w.site.put("/models.example/dit-m.gguf", Made { slow: Duration::from_millis(8), ..Made::of(&body) });
    let r = w.start();
    let id = r.add(Order { feature: "music".into(), ..order("Song", vec![song("dit/m.gguf", &body)]) }).await;
    r.state(&id, "getting").await;
    let needs = async |k: &str, n: &str| r.f.needs(k, &[n.to_string()]).await;
    assert_eq!((needs("music", "DIT\\m.gguf").await, needs("music", "dit").await, needs("music", "di").await, needs("llm", "dit/m.gguf").await), (true, true, false, false));
    assert!(r.f.owed("music").await > 0);
    r.f.act(&id, Act::Pause).await.unwrap();
    assert!(!needs("music", "dit").await && r.f.owed("music").await == 0, "a paused one can be deleted: Go on sees it");
}
/// The router is off for an hour at night.
#[tokio::test]
async fn it_tries_again_by_itself_long_after_it_gave_up() {
    let mut w = World::new().await;
    w.pace.later = Duration::from_millis(300);
    let body = model(100_000, 1);
    w.site.put(PA, Made { cut: Some(0), ..Made::of(&body) });
    let mut r = w.start();
    let id = r.add(order("A", vec![part(A, "a.gguf", Some(&body))])).await;
    let d = r.state(&id, "failed").await;
    assert!(d["code"] == "connection" && d["why"].as_str().unwrap().contains("automatically"), "{d}");
    // It looks around every five seconds; here it is told to.
    let asked = w.site.asked(PA).len();
    r.until(&id, |_| { r.f.look.notify_one(); w.site.asked(PA).len() > asked }).await;
    r.state(&id, "failed").await;
    w.site.put(PA, Made::of(&body));
    r.until(&id, |d| { r.f.look.notify_one(); d["state"] == "done" }).await;
    // Word of it comes just after the list shows it, so wait for the good news instead of looking once.
    let mut said = Vec::new();
    while said.last() != Some(&true) { said.push(matches!(tokio::time::timeout(Duration::from_secs(10), r.heard.recv()).await.unwrap(), Some(News::Done(_)))); }
    assert_eq!(said, [false, true], "the person hears of it once, not every ten minutes");
}
/// The page asks for a model in parts file by file, and was closed after the first.
#[tokio::test]
async fn half_a_set_is_never_called_ready() {
    let w = World::new().await;
    let (a, b) = (model(50_000, 1), model(60_000, 2));
    let (one, two) = ("m-00001-of-00002.gguf", "m-00002-of-00002.gguf");
    for (n, b) in [(one, &a), (two, &b)] { w.site.put(&format!("/models.example/{n}"), Made::of(b)); }
    let r = w.start();
    let ask = |n: &str, b: &[u8]| order("M", vec![part(&format!("https://models.example/{n}"), n, Some(b))]);
    let id = r.f.add(ask(one, &a), Some(("g1".into(), 2))).await.unwrap();
    let d = r.state(&id, "failed").await;
    assert!(d["why"].as_str().unwrap().contains("Only 1 of 2 files") && r.done.lock().unwrap().is_empty(), "{d}");
    // The missing one is asked for after all: it goes on from there.
    assert_eq!(r.f.add(ask(two, &b), Some(("g1".into(), 2))).await.unwrap(), id);
    r.state(&id, "done").await;
    assert_eq!((w.file(one).unwrap(), w.file(two).unwrap(), w.site.asked(&format!("/models.example/{one}")).len()), (a, b, 1));
}
#[path = "check_test.rs"]
mod check_test;
#[tokio::test]
async fn offline_first_holds_what_runs_and_connected_goes_on_with_exactly_that() {
    let w = World::new().await;
    let body = model(600_000, 31);
    for n in ["a", "b", "c", "d"] { w.site.put(&format!("/models.example/{n}.gguf"), Made { slow: Duration::from_millis(4), ..Made::of(&body) }); }
    let of = |n: &str| order(n, vec![part(&format!("https://models.example/{n}.gguf"), &format!("{n}.gguf"), Some(&body))]);
    let r = w.start();
    let (runs, mine) = (r.add(of("a")).await, r.add(of("b")).await);
    r.until(&mine, |d| d["have"].as_u64() > Some(60_000)).await;
    r.f.act(&mine, Act::Pause).await.unwrap();
    r.until(&runs, |d| d["have"].as_u64() > Some(60_000)).await;
    w.site.put("/models.example/gone.gguf", Made { code: 503, ..Made::of(b"") });
    let tries = r.add(order("gone", vec![part("https://models.example/gone.gguf", "gone.gguf", Some(&body))])).await;
    r.state(&tries, "failed").await;
    assert_eq!(r.f.would_change().await.unwrap(), ["a", "gone"]);
    // Written down as network.rs does it, so a restart knows it too.
    w.h.write("Engine/config/network.json", r#"{"mode":"offline"}"#);
    r.f.hold(true).await.unwrap();
    let d = r.see(&runs).await;
    let have = d["have"].as_u64().unwrap();
    assert!(d["state"] == "paused" && d["code"] == "offline" && d["can"] == json!(["stop"]) && have > 60_000, "{d}");
    assert!(r.see(&tries).await["code"] == "offline" && r.see(&mine).await["code"] == "", "one that tries again by itself is held too, and what a person paused is theirs");
    let asked = w.site.asked("/models.example/a.gguf").len();
    assert_eq!(r.f.add(of("c"), None).await.unwrap_err().0, 409);
    tokio::time::sleep(Duration::from_millis(80)).await;
    r.end().await;
    let r = w.start();
    tokio::time::sleep(Duration::from_millis(80)).await;
    assert!(r.see(&runs).await["have"] == json!(have) && w.site.asked("/models.example/a.gguf").len() == asked, "nothing was fetched, also after a restart");
    w.h.write("Engine/config/network.json", r#"{"mode":"connected"}"#);
    assert_eq!(r.f.would_change().await.unwrap(), ["a", "gone"]);
    r.f.hold(false).await.unwrap();
    r.state(&runs, "done").await;
    assert!(w.site.asked("/models.example/a.gguf").last().unwrap().contains(&format!("bytes={have}-")), "it goes on where it was");
    assert!(r.see(&mine).await["state"] == "paused" && w.file("a.gguf") == Some(body.clone()));
    r.end().await;
}
#[tokio::test]
async fn a_power_cut_while_it_is_held() {
    let w = World::new().await;
    let body = model(600_000, 32);
    w.site.put(PA, Made { slow: Duration::from_millis(4), ..Made::of(&body) });
    let r = w.start();
    let id = r.add(order("A", vec![part(A, "a.gguf", Some(&body))])).await;
    r.until(&id, |d| d["have"].as_u64() > Some(60_000)).await;
    // The mode was written down, and then the power went: the next start holds it.
    w.h.write("Engine/config/network.json", r#"{"mode":"offline"}"#);
    r.cut().await;
    let r = w.start();
    assert_eq!(r.state(&id, "paused").await["code"], "offline");
    w.h.write("Engine/config/network.json", r#"{"mode":"connected"}"#);
    r.end().await;
    let r = w.start();
    r.state(&id, "done").await;
    r.end().await;
}
