//! Downloads as the page and a power cut meet them: the real program, a made-up internet, a small gateway made here. What a site can do
//! wrong is in src\fetch\tests.rs.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
use axum::{Router, body::{Body, Bytes}, extract::{Request, State}, response::Response};
use http_body_util::BodyExt;
use hyper_util::{client::legacy::Client, rt::TokioExecutor};
use serde_json::{Value, json};
use std::{io::Read, path::PathBuf, process::{Child, Command, Stdio}, sync::{Arc, Mutex}, time::{Duration, Instant}};

#[path = "../src/engines/made_up.rs"]
mod made_up;
#[path = "../src/fetch/made_up.rs"]
mod internet;
use internet::{Made, Site, model};
use made_up::{Root, root};

type Heard = Arc<Mutex<Vec<String>>>;
async fn old(State(h): State<Heard>, r: Request) -> Response<Body> {
    let path = r.uri().path().to_string();
    let b = r.into_body().collect().await.unwrap().to_bytes();
    if path != "/gw/status" { h.lock().unwrap().push(format!("{path} {}", String::from_utf8_lossy(&b))); }
    Response::builder().header("content-type", "application/json").body(Body::from(json!({ "old": path }).to_string())).unwrap()
}
struct Room { r: Root, to: PathBuf, door: Child, port: u16, heard: Heard, old: u16, site: Site }
impl Drop for Room { fn drop(&mut self) { let _ = self.door.kill(); let _ = self.door.wait(); } }
fn start(r: &Root, to: &std::path::Path, old: u16, site: &str) -> (Child, u16) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_northstar")).args(["serve", "--root"]).arg(&r.0).args(["--port", "0", "--beside", &old.to_string(), "--engines", "new", "--downloads", "new", "--data"]).arg(to).env("NORTHSTAR_TEST_SITE", site).env("NORTHSTAR_TEST_TAILSCALE", r.0.join("tailscale")).stdout(Stdio::piped()).spawn().unwrap();
    let (mut out, mut b) = (String::new(), [0u8; 1]);
    while !out.ends_with('\n') { if c.stdout.as_mut().unwrap().read(&mut b).unwrap() == 0 { break; } out.push(b[0] as char); }
    let port = out.trim().strip_prefix("listening on ").unwrap_or_else(|| panic!("{out}")).parse().unwrap();
    (c, port)
}
async fn room() -> Room {
    let r = root();
    r.do_this(&json!({}));
    r.write("web/index.html", "<html></html>");
    let to = r.0.parent().unwrap().join("Copy");
    for d in ["Chats", "Studio"] { std::fs::create_dir_all(to.join(d)).unwrap(); }
    std::fs::create_dir_all(r.0.parent().unwrap().join("Studio/.trash")).unwrap();
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (heard, old_port) = (Heard::default(), l.local_addr().unwrap().port());
    let app = Router::new().fallback(old).with_state(heard.clone());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap(); });
    let site = Site::new().await;
    let (door, port) = start(&r, &to, old_port, &site.at);
    Room { r, to, door, port, heard, old: old_port, site }
}
impl Room {
    fn kill(&mut self) { self.door.kill().unwrap(); self.door.wait().unwrap(); }
    fn start(&mut self) { (self.door, self.port) = start(&self.r, &self.to, self.old, &self.site.at); }
    async fn ask(&self, method: &str, path: &str, v: Value) -> (u16, Value) { self.ask_as(&[], method, path, v).await }
    /// The first messages of the stream.
    #[cfg(unix)]
    async fn stream(&self, h: &[(&str, &str)]) -> String {
        let c: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
        let mut q = Request::builder().uri(format!("http://127.0.0.1:{}/api/v1/live", self.port));
        for (k, v) in h { q = q.header(*k, *v); }
        let (mut b, mut t) = (c.request(q.body(Body::empty()).unwrap()).await.unwrap().into_body(), String::new());
        while let Ok(Some(Ok(f))) = tokio::time::timeout(Duration::from_millis(700), b.frame()).await { t.push_str(&String::from_utf8_lossy(f.data_ref().unwrap())); if t.len() > 20_000 { break; } }
        t
    }
    async fn ask_as(&self, h: &[(&str, &str)], method: &str, path: &str, v: Value) -> (u16, Value) {
        let own = format!("http://127.0.0.1:{}", self.port);
        let c: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
        let mut q = Request::builder().method(method).uri(format!("{own}{path}")).header("origin", &own);
        for (k, v) in h { q = q.header(*k, *v); }
        let r = c.request(q.header("content-type", "application/json").body(Body::from(Bytes::from(if v.is_null() { String::new() } else { v.to_string() }))).unwrap()).await.unwrap();
        let code = r.status().as_u16();
        let b = r.into_body().collect().await.unwrap().to_bytes();
        (code, serde_json::from_slice(&b).unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&b).into_owned())))
    }
    async fn get(&self, path: &str) -> Value { self.ask("GET", path, Value::Null).await.1 }
    async fn post(&self, path: &str, v: Value) -> (u16, Value) { self.ask("POST", path, v).await }
    async fn see(&self, id: &str) -> Value { self.get("/api/v1/downloads").await["list"].as_array().unwrap().iter().find(|d| d["id"] == *id).cloned().unwrap_or_default() }
    async fn state(&self, id: &str, s: &str) -> Value {
        let end = Instant::now() + Duration::from_secs(20);
        loop { let d = self.see(id).await; if d["state"] == *s { return d; } assert!(Instant::now() < end, "never {s}: {d}"); tokio::time::sleep(Duration::from_millis(20)).await; }
    }
    fn file(&self, rel: &str) -> Option<Vec<u8>> { std::fs::read(self.r.0.join(rel)).ok() }
}
const URL: &str = "https://models.example/files/Some%20model.gguf?download=true";
const AT: &str = "/models.example/files/Some%20model.gguf?download=true";

#[tokio::test(flavor = "multi_thread")]
async fn the_page_of_before_and_the_new_one() {
    let m = room().await;
    let body = model(400_000, 1);
    m.site.put(AT, Made::of(&body));
    let (c, a) = m.post("/gw/models/download", json!({ "kind": "llm", "url": URL })).await;
    assert_eq!((c, &a["path"], &a["task"]), (202, &json!("Some model.gguf"), &a["id"]), "{a}");
    let id = a["id"].as_str().unwrap();
    let d = m.state(id, "done").await;
    assert_eq!((&d["name"], &d["feature"], &d["file"], &d["files"]), (&json!("Some model"), &json!("chat"), &json!(1), &json!(1)));
    assert!(m.file("models/Some model.gguf").unwrap() == body && m.file("models/Some model.gguf.done").is_some());
    // The old gateway hears of it, once: it tells the phone.
    for _ in 0..50 { if m.heard.lock().unwrap().iter().any(|h| h.starts_with("/gw/inside/models")) { break; } tokio::time::sleep(Duration::from_millis(20)).await; }
    assert_eq!(m.heard.lock().unwrap().iter().filter(|h| h.starts_with("/gw/inside/models") && h.contains("Some model")).count(), 1);
    let net = m.get("/api/v1/connections").await.to_string();
    assert!(net.contains("models.example") && !net.contains("Some"), "where it went, not what for: {net}");
    // An image file goes into its folder; what can't be right is refused with a sentence.
    m.site.put("/models.example/x.safetensors", Made { slow: Duration::from_millis(40), ..Made::of(&[9u64.to_le_bytes().as_slice(), b"{\"a\":\"b\"}", &[0; 300_000]].concat()) });
    let (c, a) = m.post("/api/v1/downloads", json!({ "kind": "image", "folder": "vae", "url": "https://models.example/x.safetensors" })).await;
    assert_eq!((c, &a["path"]), (202, &json!("vae/x.safetensors")));
    let id = a["id"].as_str().unwrap().to_string();
    m.state(&id, "getting").await;
    assert_eq!((m.post(&format!("/api/v1/downloads/{id}/pause"), Value::Null).await.0, &m.see(&id).await["state"]), (200, &json!("paused")));
    assert_eq!((m.post(&format!("/api/v1/downloads/{id}/go-on"), Value::Null).await.0, m.state(&id, "getting").await["can"].clone()), (200, json!(["pause", "stop"])));
    assert_eq!((m.post("/gw/models/cancel", json!({ "task": id })).await.0, &m.see(&id).await["state"], m.file("image-models/vae/x.safetensors.part")), (200, &json!("stopped"), None));
    assert_eq!((m.post("/api/v1/downloads/clear", Value::Null).await.0, m.get("/api/v1/downloads").await["list"].clone()), (200, json!([])));
    for v in [json!({}), json!([]), json!({ "kind": "llm" }), json!({ "kind": "other", "url": URL }), json!({ "kind": "llm", "url": "http://models.example/a.gguf" }), json!({ "kind": "llm", "url": "file:///c:/a.gguf" }), json!({ "kind": "llm", "url": "https://models.example/a.exe" }), json!({ "kind": "llm", "url": "https://models.example/" }), json!({ "kind": "llm", "url": 7 }), json!({ "kind": "image", "url": URL, "use": ["chat"] }), json!({ "kind": "llm", "url": URL, "name": "..gguf" }), json!({ "kind": "llm", "url": URL, "group": "../x", "count": 2 })] {
        let (c, a) = m.post("/gw/models/download", v.clone()).await;
        assert!(c == 400 && a["error"].is_string(), "{v}: {c} {a}");
    }
    for p in ["/api/v1/downloads/d_nothing00/stop", "/api/v1/downloads/d_nothing00/explode"] { assert_eq!(m.post(p, Value::Null).await.0, 404, "{p}"); }
    assert_eq!(m.post("/api/v1/downloads/../x/stop", Value::Null).await.0, 400, "the door refuses such an address itself");
    // A name that leads out of the folder is only its last part.
    let (c, a) = m.post("/gw/models/download", json!({ "kind": "llm", "url": URL, "name": "..\\..\\config\\evil.gguf" })).await;
    assert_eq!((c, &a["path"]), (202, &json!("evil.gguf")));
}
#[tokio::test(flavor = "multi_thread")]
async fn killed_at_any_moment_the_file_is_right_in_the_end() {
    let mut m = room().await;
    let (a, b) = (model(12_000_000, 2), model(5_000_000, 3));
    m.site.put("/models.example/a.gguf", Made { slow: Duration::from_micros(150), ..Made::of(&a) });
    m.site.put("/models.example/b.gguf", Made { slow: Duration::from_micros(150), cut: Some(2_000_000), ..Made::of(&b) });
    let mut ids = Vec::new();
    for n in ["a", "b"] { ids.push(m.post("/gw/models/download", json!({ "kind": "llm", "url": format!("https://models.example/{n}.gguf") })).await.1["id"].as_str().unwrap().to_string()); }
    let mut kills = 0;
    for i in 0..25u64 {
        tokio::time::sleep(Duration::from_millis(20 + (i * 97) % 500)).await;
        let over = m.see(&ids[0]).await["state"] == "done" && m.see(&ids[1]).await["state"] == "done";
        m.kill();
        kills += 1;
        // Nothing that has its name may be anything but whole, at any moment.
        for (n, body) in [("a", &a), ("b", &b)] { if let Some(f) = m.file(&format!("models/{n}.gguf")) { assert!(f == *body, "{n} after {kills}"); } }
        m.start();
        if over { break; }
        if i == 12 { for n in ["a", "b"] { m.site.change(&format!("/models.example/{n}.gguf"), |m| m.slow = Duration::ZERO); } }
    }
    for id in &ids { m.state(id, "done").await; }
    assert!(kills > 3 && m.file("models/a.gguf").unwrap() == a && m.file("models/b.gguf").unwrap() == b, "{kills}");
    assert!(m.file("models/a.gguf.part").is_none() && m.file("models/b.gguf.done").is_some());
}
/// What a model file begins with: enough for a file without anything in it.
fn head() -> Vec<u8> { [b"GGUF".as_slice(), &3u32.to_le_bytes(), &0u64.to_le_bytes(), &1u64.to_le_bytes(), &20u64.to_le_bytes(), b"general.architecture", &8u32.to_le_bytes(), &5u64.to_le_bytes(), b"llama", &[0; 5000]].concat() }
#[tokio::test(flavor = "multi_thread")]
async fn a_model_in_parts_becomes_chats_once_all_of_it_is_here() {
    let m = room().await;
    for n in ["Big-00001-of-00002", "Big-00002-of-00002", "Big-mmproj"] { m.site.put(&format!("/models.example/{n}.gguf"), Made { slow: Duration::from_millis(20), ..Made::of(&head()) }); }
    let mut ids = std::collections::BTreeSet::new();
    for (n, main) in [("Big-00001-of-00002", true), ("Big-00002-of-00002", false), ("Big-mmproj", false)] {
        let (c, a) = m.post("/gw/models/download", json!({ "kind": "llm", "url": format!("https://models.example/{n}.gguf"), "use": ["chat"], "group": "g1", "count": 3, "main": main, "ctx": 65536 })).await;
        assert_eq!(c, 202, "{a}");
        ids.insert(a["id"].as_str().unwrap().to_string());
    }
    assert_eq!(ids.len(), 1);
    let d = m.state(ids.first().unwrap(), "done").await;
    assert_eq!((&d["name"], &d["use"], &d["files"]), (&json!("Big"), &json!(["chat"]), &json!(3)));
    let c: Value = serde_json::from_slice(&m.file("config/chat-model.json").unwrap()).unwrap();
    assert!(c["name"] == "Big" && c["ctx"] == 65536 && c["mmproj"].as_str().unwrap().ends_with("Big-mmproj.gguf") && c.get("extra_args").is_none(), "{c}");
    // Manage shows it at once, in the words of before.
    let l = m.get("/gw/models").await;
    let row = l["llm"]["files"].as_array().unwrap().iter().find(|f| f["path"] == "Big-00001-of-00002.gguf").cloned().unwrap();
    assert_eq!((&row["used"], &row["parts"], &row["complete"]), (&json!(["Chat"]), &json!(2), &json!(true)));
    assert_eq!((&l["downloads"][0]["status"], &l["downloads"][0]["progress"], &l["hf_token"]), (&json!("done"), &json!(100.0), &json!(false)));
    assert!(l["free"].as_u64() > Some(0) && l["storage"].as_array().unwrap().len() == 5 && l["storage"][3]["files"].as_u64() > Some(5), "{}", l["storage"]);
}
#[tokio::test(flavor = "multi_thread")]
async fn bring_your_own_model() {
    let m = room().await;
    let send = async |q: &str, b: Vec<u8>, says: Option<usize>| {
        let own = format!("http://127.0.0.1:{}", m.port);
        let c: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
        let mut r = Request::builder().method("POST").uri(format!("{own}/gw/models/upload?{q}")).header("origin", &own);
        if let Some(n) = says { r = r.header("content-length", n); }
        match c.request(r.body(Body::from(b)).unwrap()).await { Ok(r) => r.status().as_u16(), Err(_) => 0 }
    };
    assert_eq!((send("kind=llm&name=My+own%20model.gguf", head(), None).await, m.file("models/My own model.gguf").unwrap() == head(), m.file("models/My own model.gguf.done").is_some()), (200, true, true));
    assert_eq!(send("kind=image&folder=vae&name=v.pth", [b"PK".as_slice(), &[0; 100]].concat(), None).await, 200);
    assert!(m.file("image-models/vae/v.pth").is_some());
    for (q, b, code) in [("kind=llm&name=My+own%20model.gguf", head(), 409), ("kind=llm&name=x.exe", head(), 400), ("kind=llm&name=page.gguf", vec![b'<'; 500], 400), ("kind=other&name=x.gguf", head(), 400), ("kind=llm&name=", head(), 400), ("kind=llm&name=short.gguf", b"GGUF".to_vec(), 400)] { assert_eq!(send(q, b, None).await, code, "{q}"); }
    // Half of a paused download lies there: that name is taken too.
    std::fs::write(m.r.0.join("models/paused.gguf.part"), head()).unwrap();
    assert_eq!((send("kind=llm&name=paused.gguf", head(), None).await, m.file("models/paused.gguf").is_none(), m.file("models/paused.gguf.part").is_some()), (409, true, true));
    std::fs::remove_file(m.r.0.join("models/paused.gguf.part")).unwrap();
    assert_eq!(send("kind=llm&name=..%2F..%2Fconfig%2Fevil.gguf", head(), None).await, 200);
    assert!(m.file("models/evil.gguf").is_some() && m.file("config/evil.gguf").is_none());
    let left: Vec<String> = std::fs::read_dir(m.r.0.join("models")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.contains("upload") || n.contains("short") || n.contains("page")).collect();
    assert!(left.is_empty(), "{left:?}");
}
/// A file goes where it belongs by itself. One for another feature is refused, before all of it was sent and with the reason.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_is_brought_is_looked_at_first() {
    let m = room().await;
    let st = |names: &[&str], more: usize| { let t = format!("{{{}}}", names.iter().map(|n| format!("\"{n}\":{{\"dtype\":\"F16\",\"shape\":[1],\"data_offsets\":[0,2]}}")).collect::<Vec<_>>().join(",")); [(t.len() as u64).to_le_bytes().as_slice(), t.as_bytes(), &vec![7; more]].concat() };
    let text = |s: &str| [(s.len() as u64).to_le_bytes().as_slice(), s.as_bytes()].concat();
    let chat = [b"GGUF".as_slice(), &3u32.to_le_bytes(), &0u64.to_le_bytes(), &2u64.to_le_bytes(), &text("general.architecture"), &8u32.to_le_bytes(), &text("llama"), &text("llama.context_length"), &4u32.to_le_bytes(), &8192u32.to_le_bytes(), &[0; 500]].concat();
    let send = async |path: &str, b: Vec<u8>| -> (u16, Value) {
        let own = format!("http://127.0.0.1:{}", m.port);
        let c: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
        let r = c.request(Request::builder().method("POST").uri(format!("{own}/gw/models/{path}")).header("origin", &own).body(Body::from(b)).unwrap()).await.unwrap();
        (r.status().as_u16(), serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap())
    };
    let picture = st(&["double_blocks.0.img_attn.qkv.weight", "single_blocks.0.linear1.weight"], 3_000_000);
    // Only its beginning, and the page knows.
    let (c, v) = send("look?name=p.safetensors&size=3000100&for=music", picture[..40].to_vec()).await;
    assert_eq!((c, &v["more"]), (200, &json!(64)), "{v}");
    let (_, v) = send("look?name=p.safetensors&size=3000100&for=music", picture[..1000].to_vec()).await;
    assert!(v["ok"] == false && v["what"] == "picture" && v["fits"] == json!(["image", "edit"]) && v["error"] == "This is an image model and cannot be used for Music. Supported: Images and Edit.", "{v}");
    for bad in ["look?name=p.exe", "look?name=p.gguf&for=nothing", "look?name=p.gguf&kind=other"] { assert_eq!(send(bad, picture[..1000].to_vec()).await.0, 400, "{bad}"); }
    let (c, v) = send("upload?name=p.safetensors&for=chat", picture.clone()).await;
    assert!(c == 409 && v["what"] == "picture" && v["error"].as_str().unwrap().contains("Supported: Images and Edit"), "{v}");
    let (c, v) = send("upload?name=p.safetensors&kind=llm", picture.clone()).await;
    assert!(c == 409 && v["what"] == "picture", "{v}");
    // By itself.
    let (c, v) = send("upload?name=p.safetensors", picture.clone()).await;
    assert_eq!((c, &v["path"], &v["kind"], m.file("image-models/diffusion_models/p.safetensors").unwrap() == picture), (200, &json!("diffusion_models/p.safetensors"), &json!("image"), true), "{v}");
    let (c, v) = send("upload?name=ae.safetensors&kind=image&folder=diffusion_models", st(&["decoder.conv_in.weight"], 10)).await;
    assert_eq!((c, &v["path"]), (200, &json!("vae/ae.safetensors")), "{v}");
    assert_eq!(send("upload?name=c.gguf&for=code", chat.clone()).await.1["path"], "c.gguf");
    // Nobody can tell: the person says it.
    let (c, v) = send("upload?name=odd.safetensors", st(&["something.else"], 10)).await;
    assert!(c == 409 && v["ask"] == true, "{v}");
    assert_eq!(send("upload?name=odd.safetensors&kind=image&folder=vae", st(&["something.else"], 10)).await.0, 200);
    for bad in ["upload?name=x.gguf&for=nothing", "upload?name=x.gguf&kind=voice"] { assert_eq!(send(bad, chat.clone()).await.0, 400, "{bad}"); }
    let l = m.get("/gw/models").await;
    let row = |k: &str, n: &str| l[k]["files"].as_array().unwrap().iter().find(|f| f["path"] == n).cloned().unwrap_or_else(|| panic!("{n}: {l}"));
    assert!(row("llm", "c.gguf")["own"] == true && row("llm", "c.gguf")["label"] == "" && row("image", "vae/ae.safetensors")["label"].is_null());
    assert_eq!(m.post("/gw/models/label", json!({ "kind": "llm", "path": "c.gguf", "label": "uncensored" })).await, (200, json!({ "ok": true, "label": "uncensored" })));
    // A link that leads to another kind of model than the person thinks.
    for (n, more) in [("small", 300), ("big", 9_000_000)] {
        m.site.put(&format!("/models.example/{n}.safetensors"), Made::of(&st(&["double_blocks.0.img_attn.qkv.weight"], more)));
        let (_, a) = m.post("/gw/models/download", json!({ "kind": "llm", "url": format!("https://models.example/{n}.safetensors"), "use": ["chat"] })).await;
        let d = m.state(a["id"].as_str().unwrap(), "failed").await;
        assert!(d["why"].as_str().unwrap().contains("This is an image model") && m.file(&format!("models/{n}.safetensors")).is_none(), "{d}");
    }
    // What the page of its maker says of a model stays with the file.
    for (repo, l) in [("somebody/Thing-9B-Uncensored-GGUF", "uncensored"), ("unsloth/Thing-9B-GGUF", "censored"), ("somebody/Thing-9B-GGUF", "")] {
        let n = repo.replace('/', "-");
        m.site.put(&format!("/huggingface.co/{repo}/resolve/main/{n}.gguf"), Made::of(&chat));
        let (_, a) = m.post("/gw/models/download", json!({ "kind": "llm", "url": format!("https://huggingface.co/{repo}/resolve/main/{n}.gguf") })).await;
        m.state(a["id"].as_str().unwrap(), "done").await;
        let all = m.get("/gw/models").await;
        let row = all["llm"]["files"].as_array().unwrap().iter().find(|f| f["path"] == format!("{n}.gguf")).cloned().unwrap();
        assert!(row["label"] == l && row["own"] == false && row["own_word"] == false, "{repo}: {row}");
    }
    // How Chat and Code run here, with nobody asked.
    let asked = m.heard.lock().unwrap().len();
    let v = m.get("/gw/models/fit/here").await;
    assert!(["chat", "code"].iter().all(|k| ["well", "slowly", "no"].contains(&v[k]["runs"].as_str().unwrap()) && !v[k]["why"].as_str().unwrap().is_empty()) && m.heard.lock().unwrap().len() == asked, "{v}");
}
/// From "which model?" to "Studio uses it", with a made-up Hugging Face.
#[tokio::test(flavor = "multi_thread")]
async fn a_pick_is_found_fetched_and_set_up() {
    let m = room().await;
    const HF: &str = "/huggingface.co";
    let page = |v: Value| Made::of(v.to_string().as_bytes());
    let sum = |b: &[u8]| { use sha2::Digest; sha2::Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect::<String>() };
    let (main, text, vae) = (model(300_000, 1), model(200_000, 2), [9u64.to_le_bytes().as_slice(), b"{\"a\":\"b\"}", &[0; 90_000]].concat());
    m.site.put(&format!("{HF}/api/models/stabilityai/stable-diffusion-xl-base-1.0"), page(json!({ "id": "stabilityai/stable-diffusion-xl-base-1.0" })));
    for (repo, file, b) in [("leejet/Z-Image-Turbo-GGUF", "z_image_turbo-Q4_K_M.gguf", &main), ("unsloth/Qwen3-4B-Instruct-2507-GGUF", "Qwen3-4B-Instruct-2507-Q4_K_M.gguf", &text), ("Comfy-Org/z_image_turbo", "split_files/vae/ae.safetensors", &vae)] {
        m.site.put(&format!("{HF}/api/models/{repo}"), page(json!({ "id": repo, "sha": "abc", "downloads": 9000, "cardData": { "license": "apache-2.0" } })));
        m.site.put(&format!("{HF}/api/models/{repo}/tree/abc?recursive=true"), page(json!([{ "type": "file", "path": file, "size": 130, "lfs": { "oid": sum(b), "size": b.len() } }])));
        m.site.put(&format!("{HF}/{repo}/resolve/abc/{file}"), Made { sha: Some(sum(b)), cut: Some(70_000), ..Made::of(b) });
    }
    let l = m.get("/gw/picker?feature=image").await;
    let p = l["picks"].as_array().unwrap().iter().find(|p| p["family"] == "z-image-turbo").unwrap_or_else(|| panic!("{l:#}")).clone();
    assert!(p["runs"].is_string() && p["why"].is_string() && p["bytes"] == json!(main.len() + text.len() + vae.len()) && p["open"] == false && l["open_first"] == false, "{p:#}");
    let (c, a) = m.post("/gw/picker/install", json!({ "id": p["id"], "feature": "image" })).await;
    assert_eq!((c, &a["tasks"][0]), (202, &a["id"]), "{a}");
    let d = m.state(a["id"].as_str().unwrap(), "done").await;
    assert_eq!((&d["feature"], &d["files"]), (&json!("image"), &json!(3)));
    // It is one of Studio's models now, and the engine that Part 3 runs takes it.
    let c: Value = serde_json::from_slice(&m.file("config/models.json").unwrap()).unwrap();
    let (key, prof) = c["profiles"].as_object().unwrap().iter().find(|(_, p)| p["recipe"] == "z-image-turbo").unwrap();
    assert_eq!((prof["models"].as_object().unwrap().len(), c["profiles"].get("fast").is_some()), (3, true), "the ones from before stay");
    assert_eq!(m.post("/gw/use", json!({ "engine": "image", "profile": key })).await.0 / 100, 2);
    let row = m.get("/gw/models").await["image"]["files"].as_array().unwrap().iter().find(|f| f["path"].as_str().unwrap().ends_with("z_image_turbo-Q4_K_M.gguf")).cloned().unwrap();
    assert!(!row["used"].as_array().unwrap().is_empty() && row["label"] == "censored", "{row}");
    assert!(p["tag"] == "recommended" && p["takes"] == json!([]), "{p:#}");
    // Uncensored first is remembered, for every kind of model.
    assert_eq!(m.post("/api/v1/models/open", json!({ "open": true })).await.0, 200);
    assert_eq!(m.get("/gw/picker?feature=image").await["open_first"], true);
    assert_eq!((m.post("/api/v1/models/open", json!({ "open": "x" })).await.0, m.post("/api/v1/downloads", json!({ "pick": "made up" })).await.0, m.get("/gw/models/fit").await["installed"].clone()), (400, 404, json!(false)));
}

/// The same model file is brought in twice at once (two tabs, or pressed again while the first still runs).
#[tokio::test(flavor = "multi_thread")]
async fn check_the_same_upload_twice_at_once() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let m = room().await;
    let bytes = |seed: u8| { let mut b = head(); b.extend((0..12_000_000usize).map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed))); b };
    let send = async |b: Vec<u8>, wait: u64| {
        let mut c = tokio::net::TcpStream::connect(("127.0.0.1", m.port)).await.unwrap();
        c.write_all(format!("POST /gw/models/upload?kind=llm&name=mine.gguf HTTP/1.1\r\nhost: 127.0.0.1:{0}\r\norigin: http://127.0.0.1:{0}\r\ncontent-length: {1}\r\nconnection: close\r\n\r\n", m.port, b.len()).as_bytes()).await.unwrap();
        for p in b.chunks(200_000) { if c.write_all(p).await.is_err() { break; } tokio::time::sleep(Duration::from_millis(wait)).await; }
        let mut s = String::new(); let _ = c.read_to_string(&mut s).await; s.lines().next().unwrap_or_default().to_string() + " " + s.rsplit("\r\n\r\n").next().unwrap_or_default()
    };
    let (a, b) = (bytes(1), bytes(2));
    let (x, y) = tokio::join!(send(a.clone(), 30), async { tokio::time::sleep(Duration::from_millis(100)).await; send(b.clone(), 45).await });
    println!("{x}\n{y}");
    let f = m.file("models/mine.gguf");
    println!("marked as whole: {}, bytes {:?}", m.file("models/mine.gguf.done").is_some(), f.as_ref().map(Vec::len));
    assert!(x.contains("200"), "{x}");
    assert!(f.is_some_and(|f| f == a), "the first one was told that its file is here whole, and it isn't that file");
    assert!(y.contains("409") && y.contains("already being added"), "{y}");
}
/// Manage may not take away what is being fetched, and a file that came by hand while another one was brought in stays.
#[tokio::test(flavor = "multi_thread")]
async fn what_is_coming_in_is_left_alone() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let m = room().await;
    let (a, b) = (model(200_000, 1), model(900_000, 2));
    for (n, b, slow) in [("m-00001-of-00002.gguf", &a, 0), ("m-00002-of-00002.gguf", &b, 10)] { m.site.put(&format!("/models.example/{n}"), Made { slow: Duration::from_millis(slow), ..Made::of(b) }); }
    let get = async |n: &str| m.post("/gw/models/download", json!({ "kind": "llm", "url": format!("https://models.example/{n}"), "name": n, "group": "g1", "count": 2 })).await.1["id"].as_str().unwrap().to_string();
    let id = get("m-00001-of-00002.gguf").await;
    assert_eq!(get("m-00002-of-00002.gguf").await, id);
    while m.see(&id).await["file"] != 2 { tokio::time::sleep(Duration::from_millis(10)).await; }
    for (what, body) in [("delete", json!({ "kind": "llm", "paths": ["m-00001-of-00002.gguf"], "force": true })), ("rename", json!({ "kind": "llm", "path": "M-00001-of-00002.gguf", "to": "other" })), ("rename", json!({ "kind": "llm", "path": "m-00001-of-00002.gguf", "to": "other" }))] {
        let (c, v) = m.post(&format!("/gw/models/{what}"), body).await;
        assert!(c == 409 && v["error"].as_str().unwrap().contains("still downloading"), "{what}: {c} {v}");
    }
    m.state(&id, "done").await;
    assert_eq!(m.file("models/m-00001-of-00002.gguf").unwrap(), a);
    assert_eq!(m.post("/gw/models/delete", json!({ "kind": "llm", "paths": ["m-00001-of-00002.gguf"], "force": true })).await.0, 200);
    // Somebody copies a file in while one of that name is being brought in.
    let (sent, theirs) = ([head(), vec![7; 2_000_000]].concat(), [head(), vec![9; 5000]].concat());
    let mut c = tokio::net::TcpStream::connect(("127.0.0.1", m.port)).await.unwrap();
    c.write_all(format!("POST /gw/models/upload?kind=llm&name=mine.gguf HTTP/1.1\r\nhost: 127.0.0.1:{0}\r\norigin: http://127.0.0.1:{0}\r\ncontent-length: {1}\r\nconnection: close\r\n\r\n", m.port, sent.len()).as_bytes()).await.unwrap();
    c.write_all(&sent[..1_000_000]).await.unwrap();
    while m.file("models/mine.gguf.upload").is_none() { tokio::time::sleep(Duration::from_millis(10)).await; }
    std::fs::write(m.r.0.join("models/mine.gguf"), &theirs).unwrap();
    c.write_all(&sent[1_000_000..]).await.unwrap();
    let mut s = String::new();
    let _ = c.read_to_string(&mut s).await;
    assert!(s.starts_with("HTTP/1.1 409") && s.contains("mine.gguf already exists"), "{s}");
    assert_eq!((m.file("models/mine.gguf").unwrap(), m.file("models/mine.gguf.upload").is_none(), m.file("models/mine.gguf.done").is_none()), (theirs, true, true));
    // Cut off in the middle: nothing of it stays, and nothing is called whole.
    let mut c = tokio::net::TcpStream::connect(("127.0.0.1", m.port)).await.unwrap();
    c.write_all(format!("POST /gw/models/upload?kind=llm&name=half.gguf HTTP/1.1\r\nhost: 127.0.0.1:{0}\r\norigin: http://127.0.0.1:{0}\r\ncontent-length: {1}\r\nconnection: close\r\n\r\n", m.port, sent.len()).as_bytes()).await.unwrap();
    c.write_all(&sent[..1_000_000]).await.unwrap();
    while m.file("models/half.gguf.upload").is_none() { tokio::time::sleep(Duration::from_millis(10)).await; }
    drop(c);
    while m.file("models/half.gguf.upload").is_some() { tokio::time::sleep(Duration::from_millis(10)).await; }
    assert!(m.file("models/half.gguf").is_none() && m.file("models/half.gguf.done").is_none());
}
/// The program ends while a model is brought in: what stays, and does anybody see it?
#[tokio::test(flavor = "multi_thread")]
async fn check_half_an_upload_is_cleared_away() {
    use tokio::io::AsyncWriteExt;
    let mut m = room().await;
    let mut c = tokio::net::TcpStream::connect(("127.0.0.1", m.port)).await.unwrap();
    c.write_all(format!("POST /gw/models/upload?kind=llm&name=big.gguf HTTP/1.1\r\nhost: 127.0.0.1:{0}\r\norigin: http://127.0.0.1:{0}\r\ncontent-length: 90000000\r\n\r\n", m.port).as_bytes()).await.unwrap();
    c.write_all(&[head(), vec![7; 20_000_000]].concat()).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    m.kill(); m.start();
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let l = m.get("/gw/models").await;
    let left: Vec<String> = std::fs::read_dir(m.r.0.join("models")).unwrap().map(|e| { let e = e.unwrap(); format!("{} {}", e.file_name().to_string_lossy(), e.metadata().unwrap().len()) }).collect();
    assert!(!left.iter().any(|n| n.contains(".upload")) || l["llm"]["files"].to_string().contains("big"), "{left:?} stays, and Settings doesn't list it");
}
/// What is asked of the internet when a page only looks at Chat's suggestions, without a press.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn check_looking_at_suggestions_asks_nobody() {
    use std::os::unix::fs::PermissionsExt;
    let m = room().await;
    let models: Vec<Value> = (0..8).map(|i| json!({ "name": format!("maker/Model-{i}B"), "parameter_count": "4B", "params_b": 4.0, "is_moe": false, "category": "Chat", "fit_level": "perfect", "run_mode": "gpu", "score": 90, "best_quant": "Q4_K_M", "context_length": 32768, "runnable": true, "capability_ids": [], "gguf_sources": [{ "repo": format!("maker/Model-{i}B-GGUF") }] })).collect();
    let out = json!({ "system": { "gpu_name": "x", "gpu_vram_gb": 12, "total_ram_gb": 32, "backend": "CUDA" }, "models": models });
    let p = m.r.0.join("tools/llmfit/llmfit"); std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(m.r.0.join("tools/llmfit/out.json"), out.to_string()).unwrap();
    std::fs::write(&p, format!("#!/bin/sh\ncat '{}'\n", m.r.0.join("tools/llmfit/out.json").display())).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    let l = m.get("/gw/models/fit").await;
    println!("{} models, labels {:?}", l["models"].as_array().map_or(0, Vec::len), l["models"].as_array().unwrap().iter().map(|m| m["runs"].clone()).collect::<Vec<_>>());
    let asked = m.site.asked.lock().unwrap().clone();
    assert!(asked.is_empty(), "{} requests without a press: {asked:#?}", asked.len());
}
#[tokio::test(flavor = "multi_thread")]
async fn offline_first_asks_nobody_and_connected_goes_on() {
    let mut m = room().await;
    let body = model(3_000_000, 9);
    m.site.put(AT, Made { slow: Duration::from_millis(2), ..Made::of(&body) });
    let a = m.get("/api/v1/network").await;
    assert_eq!((&a["mode"], &a["changes"]), (&json!("connected"), &json!([{ "key": "links", "name": "Model links", "from": "available", "to": "files" }])), "{a}");
    assert_eq!(m.post("/gw/models/fit/weekly", json!({ "on": true })).await.0, 200);
    let id = m.post("/gw/models/download", json!({ "kind": "llm", "url": URL })).await.1["id"].as_str().unwrap().to_string();
    while m.see(&id).await["have"].as_u64() == Some(0) { tokio::time::sleep(Duration::from_millis(10)).await; }
    for v in [json!({}), json!({ "mode": "off" }), json!([]), json!({ "mode": true })] { assert_eq!(m.post("/api/v1/network", v.clone()).await.0, 400, "{v}"); }
    assert_eq!(m.get("/api/v1/network").await["changes"], json!([{ "key": "picks", "name": "Weekly refresh of model recommendations", "from": "on", "to": "off" }, { "key": "links", "name": "Model links", "from": "available", "to": "files" }, { "key": "download", "name": "Some model", "from": "running", "to": "paused" }]));
    let (c, a) = m.post("/api/v1/network", json!({ "mode": "offline" })).await;
    assert_eq!((c, &a["mode"], &a["changes"]), (200, &json!("offline"), &json!([{ "key": "picks", "name": "Weekly refresh of model recommendations", "from": "off", "to": "on" }, { "key": "links", "name": "Model links", "from": "files", "to": "available" }, { "key": "download", "name": "Some model", "from": "paused", "to": "running" }])));
    let d = m.see(&id).await;
    assert!(d["state"] == "paused" && d["code"] == "offline" && d["have"].as_u64() > Some(0), "{d}");
    m.kill(); m.start(); // it stands still after that too
    let asked = m.site.asked.lock().unwrap().len();
    assert_eq!(m.get("/gw/models/fit/weekly").await["weekly"], false);
    for (method, path, v) in [("POST", "/gw/models/download".to_string(), json!({ "kind": "llm", "url": URL, "name": "b.gguf" })), ("POST", "/api/v1/downloads".into(), json!({ "pick": "x" })), ("POST", format!("/api/v1/downloads/{id}/go-on"), Value::Null), ("GET", "/gw/picker?feature=image".into(), Value::Null), ("GET", "/gw/models/fit".into(), Value::Null), ("GET", "/gw/models/hf?repo=a/b".into(), Value::Null), ("POST", "/gw/models/fit/catalog".into(), json!({})), ("POST", "/gw/models/fit/install".into(), json!({})), ("POST", "/gw/picker/install".into(), json!({ "id": "x" }))] {
        let (c, a) = m.ask(method, &path, v).await;
        assert_eq!((c, &a["code"]), (409, &json!("offline")), "{path}: {a}");
    }
    // A file of your own needs no internet.
    assert!(m.get("/gw/models").await["llm"]["files"].is_array());
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(m.site.asked.lock().unwrap().len(), asked, "nobody was asked");
    assert_eq!(m.post("/api/v1/network", json!({ "mode": "connected" })).await.1["mode"], "connected");
    assert_eq!(m.get("/gw/models/fit/weekly").await["weekly"], true);
    m.state(&id, "done").await;
    assert!(m.file("models/Some model.gguf").unwrap() == body);
}
/// Who asks: the owner at the computer, the owner's phone, somebody the owner let in, a device without an account.
#[cfg(unix)]
const WHO: [(&str, &[(&str, &str)]); 4] = [("owner", &[]), ("phone", &[("tailscale-user-login", "me@example.test"), ("x-forwarded-for", "203.0.113.5")]), ("friend", &[("tailscale-user-login", "friend@example.test"), ("x-forwarded-for", "203.0.113.6")]), ("nobody", &[("x-forwarded-for", "203.0.113.7")])];
/// Every address that changes models or downloads, as each of them. A new one is closed by main.rs (`owners_only`) without being named there.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn only_the_owner_changes_models_and_downloads() {
    use std::os::unix::fs::PermissionsExt;
    let mut m = room().await;
    m.kill();
    m.r.write("config/northstar.json", r#"{"allowedTailnetUsers":["friend@example.test"]}"#);
    m.r.write("tailscale", "#!/bin/sh\necho '{\"BackendState\":\"Running\",\"Self\":{\"UserID\":7},\"User\":{\"7\":{\"LoginName\":\"me@example.test\"}}}'\n");
    std::fs::set_permissions(m.r.0.join("tailscale"), std::fs::Permissions::from_mode(0o755)).unwrap();
    for n in ["mine", "used"] { std::fs::write(m.r.0.join(format!("models/{n}.gguf")), head()).unwrap(); std::fs::write(m.r.0.join(format!("models/{n}.gguf.done")), "").unwrap(); }
    m.start();
    let body = model(3_000_000, 12);
    m.site.put(AT, Made { slow: Duration::from_millis(3), ..Made::of(&body) });
    let id = m.post("/gw/models/download", json!({ "kind": "llm", "url": URL })).await.1["id"].as_str().unwrap().to_string();
    let own = format!("/api/v1/downloads/{id}");
    let all = ["/gw/models/download", "/gw/models/cancel", "/gw/models/use", "/gw/models/rename", "/gw/models/upload?kind=llm&name=x.gguf", "/gw/models/look?name=x.gguf&size=9", "/gw/models/label", "/gw/models/context", "/gw/models/engine-delete", "/gw/models/fit/install", "/gw/models/fit/catalog", "/gw/models/fit/weekly", "/gw/models/something-new", "/gw/picker/install", "/gw/picker/install-audio", "/gw/picker/skip", "/gw/install", "/gw/setup/remove", "/api/v1/downloads", "/api/v1/downloads/clear", "/api/v1/models/open", "/api/v1/models/something-new", "/api/v1/network", "/gw/models/delete"].map(String::from).into_iter()
        .chain(["pause", "go-on", "stop", "clear"].map(|a| format!("{own}/{a}"))).chain(["/GW/Models/Delete", "/gw/%6Dodels/delete", "/gw//models/delete", "/gw/./models/delete", "/gw/x/../models/delete", "/gw%2Fmodels%2Fdelete", "/gw/x/%2e%2e/models/delete"].map(String::from)).collect::<Vec<_>>();
    let gone = json!({ "kind": "llm", "paths": ["mine.gguf"], "force": true, "mode": "sideways" });
    for (who, h) in &WHO[2..] {
        for path in &all {
            let (c, a) = m.ask_as(h, "POST", path, gone.clone()).await;
            let odd = ["%", "//", "/."].iter().any(|o| path.contains(o)); // Part 5's front door reads no such spelling at all: 400, for everybody
            assert!((c == 403 || (odd && c == 400)) && a["error"].is_string(), "{who} {path}: {c} {a}");
        }
        for path in ["/api/v1/connections"] { assert_eq!(m.ask_as(h, "GET", path, Value::Null).await.0, 403, "{who} {path}"); }
    }
    assert!(m.file("models/mine.gguf").is_some() && m.see(&id).await["state"] != "stopped", "nothing was touched");
    // What the owner downloads, and from where, is the owner's: not in the lists, not in the stream, not in what the mode would change.
    let (friend, phone) = (WHO[2].1, WHO[1].1);
    for path in ["/api/v1/downloads", "/gw/models", "/api/v1/network"] {
        let t = m.ask_as(friend, "GET", path, Value::Null).await;
        assert!(t.0 == 200 && !t.1.to_string().contains("Some model"), "{path}: {t:?}");
        assert!(m.ask_as(phone, "GET", path, Value::Null).await.1.to_string().contains("Some model"), "{path}");
    }
    assert!(m.stream(phone).await.contains("Some model") && !m.stream(friend).await.contains("Some model"));
    // The owner's phone may do it all but take an engine's own files away; the computer itself may do that too.
    for (who, h) in &WHO[..2] {
        for path in all.iter().filter(|p| !p.contains("something-new") && !p.to_lowercase().contains("delete") && !p.contains("stop") && !p.contains("cancel") && !p.contains("clear")) {
            let c = m.ask_as(h, "POST", path, json!({ "mode": "sideways" })).await.0;
            assert!(c != 403, "{who} {path}: {c}");
        }
        let c = m.ask_as(h, "POST", "/gw/models/engine-delete", json!({ "key": "voice", "dir": "x" })).await.0;
        assert_eq!(c == 403, *who == "phone", "{who}: {c}");
    }
    assert_eq!(m.ask_as(phone, "POST", "/gw/models/delete", gone).await.0, 200);
    assert!(m.file("models/mine.gguf").is_none());
    assert_eq!(m.ask_as(phone, "POST", &format!("{own}/stop"), Value::Null).await.0, 200);
}
