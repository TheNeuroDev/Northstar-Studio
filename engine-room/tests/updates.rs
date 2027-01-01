//! Updates as the page and a power cut meet them: the real program, a made-up internet with made-up engines on it, and a small gateway made
//! here. What a good and a bad folder swap look like from inside is in src\manage\swap.rs.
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
use internet::{Made, Site};
use made_up::{Root, root};

const X: &str = std::env::consts::EXE_SUFFIX;
type Busy = Arc<Mutex<Value>>;
async fn old(State(b): State<Busy>, r: Request) -> Response<Body> {
    let v = if r.uri().path() == "/gw/status" { b.lock().unwrap().clone() } else { json!({ "old": r.uri().path() }) };
    Response::builder().header("content-type", "application/json").body(Body::from(v.to_string())).unwrap()
}
struct Room { r: Root, to: PathBuf, door: Child, port: u16, old: u16, site: Site, env: Vec<(String, String)> }
impl Drop for Room { fn drop(&mut self) { let _ = self.door.kill(); let _ = self.door.wait(); } }
fn start(r: &Root, to: &std::path::Path, old: u16, site: &str, env: &[(String, String)], port: u16) -> (Child, u16) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_northstar"));
    c.args(["serve", "--root"]).arg(&r.0).args(["--port", &port.to_string(), "--beside", &old.to_string(), "--engines", "new", "--downloads", "new", "--data"]).arg(to).env("NORTHSTAR_TEST_SITE", site).stdout(Stdio::piped());
    for (k, v) in env { c.env(k, v); }
    let mut c = c.spawn().unwrap();
    let (mut out, mut b) = (String::new(), [0u8; 1]);
    while !out.ends_with('\n') { if c.stdout.as_mut().unwrap().read(&mut b).unwrap() == 0 { break; } out.push(b[0] as char); }
    let port = out.trim().strip_prefix("listening on ").unwrap_or_else(|| panic!("{out}")).parse().unwrap();
    (c, port)
}
async fn room(env: &[(&str, &str)]) -> Room {
    let r = root();
    r.do_this(&json!({}));
    r.write("web/index.html", "<html></html>");
    r.set("engine-room.json", &json!({ "frame": "new", "manage": "new" }));
    let to = r.0.parent().unwrap().join("Copy");
    for d in ["Chats", "Studio"] { std::fs::create_dir_all(to.join(d)).unwrap(); }
    std::fs::create_dir_all(r.0.parent().unwrap().join("Studio/.trash")).unwrap();
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (busy, old_port) = (Busy::new(Mutex::new(json!({ "busy": 0 }))), l.local_addr().unwrap().port());
    let app = Router::new().fallback(old).with_state(busy);
    tokio::spawn(async move { axum::serve(l, app).await.unwrap(); });
    let site = Site::new().await;
    let env: Vec<_> = env.iter().map(|(k, v)| ((*k).to_string(), (*v).to_string())).collect();
    let (door, port) = start(&r, &to, old_port, &site.at, &env, 0);
    Room { r, to, door, port, old: old_port, site, env }
}
impl Room {
    fn again(&mut self) { let _ = self.door.kill(); let _ = self.door.wait(); (self.door, self.port) = start(&self.r, &self.to, self.old, &self.site.at, &self.env, 0); }
    async fn ask(&self, method: &str, path: &str, v: Value) -> (u16, Value) {
        let own = format!("http://127.0.0.1:{}", self.port);
        let c: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
        let Ok(r) = c.request(Request::builder().method(method).uri(format!("{own}{path}")).header("origin", &own).header("content-type", "application/json").body(Body::from(Bytes::from(if v.is_null() { String::new() } else { v.to_string() }))).unwrap()).await else { return (0, Value::Null) };
        let code = r.status().as_u16();
        let b = r.into_body().collect().await.map(|b| b.to_bytes()).unwrap_or_default();
        (code, serde_json::from_slice(&b).unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&b).into_owned())))
    }
    async fn see(&self) -> Value { self.ask("GET", "/api/v1/manage/updates", Value::Null).await.1 }
    async fn item(&self, key: &str) -> Value { self.see().await["items"].as_array().into_iter().flatten().find(|i| i["key"] == *key).cloned().unwrap_or_default() }
    async fn does(&self, v: Value) -> (u16, Value) { self.ask("POST", "/api/v1/manage/updates", v).await }
    async fn until(&self, what: &str, f: impl Fn(&Value) -> bool) -> Value { let end = Instant::now() + Duration::from_secs(40); loop { let v = self.see().await; if f(&v) { return v; } assert!(Instant::now() < end, "never {what}: {v:#}\n{}", self.log()); tokio::time::sleep(Duration::from_millis(30)).await; } }
    async fn check(&self) -> Value { assert_eq!(self.does(json!({ "do": "check" })).await.0, 200); self.until("checked", |v| v["checking"] == false && (!v["checked"].is_null() || v["trouble"] != "")).await }
    /// How this one ended.
    async fn over(&self, key: &str) -> Value { self.until("over", |v| v["on"].as_array().is_some_and(|l| l.iter().any(|i| i["key"] == *key && ["done", "back", "failed", "stopped"].contains(&i["state"].as_str().unwrap())))).await["on"].as_array().unwrap().iter().find(|i| i["key"] == *key).cloned().unwrap() }
    fn log(&self) -> String { std::fs::read_to_string(self.r.0.join("logs/front-door.log")).unwrap_or_default() }
    fn has(&self, rel: &str) -> bool { self.r.0.join(rel).exists() }
    /// A release of llama.cpp on the made-up site: the stand-in, with how it behaves beside it.
    fn llama(&self, tag: &str, does: &Value) -> Value {
        let program = std::fs::read(self.r.0.join(format!("sd/sd-server{X}"))).unwrap();
        let does = does.to_string();
        let zip = zip::zip(&[zip::one(&format!("build/bin/llama-server{X}"), &program), zip::one("build/bin/stand-in.json", does.as_bytes()), zip::one("build/README.md", b"not needed")]);
        let name = format!("llama-{tag}-bin-win-cuda-12.4-x64.zip");
        self.asset(&format!("ggml-org/llama.cpp/releases/download/{tag}"), &name, zip)
    }
    fn asset(&self, at: &str, name: &str, body: Vec<u8>) -> Value {
        let a = json!({ "name": name, "size": body.len(), "digest": format!("sha256:{}", sha(&body)), "browser_download_url": format!("https://github.com/{at}/{name}") });
        self.site.put(&format!("/github.com/{at}/{name}"), Made::of(&body));
        a
    }
    fn releases(&self, repo: &str, l: &[(&str, Vec<Value>)]) { self.site.put(&format!("/api.github.com/repos/{repo}/releases?per_page=30"), Made::of(json!(l.iter().map(|(t, a)| json!({ "tag_name": t, "published_at": "2026-12-01T00:00:00Z", "assets": a })).collect::<Vec<_>>()).to_string().as_bytes())); }
    fn tested(&self, v: &Value) { self.site.put("/raw.githubusercontent.com/TheNeuroDev/Northstar-Studio/main/desktop/gw/tested-versions.json", Made::of(json!({ "projects": v }).to_string().as_bytes())); }
    /// Everything that is asked for at a check has an answer, and llama.cpp has this release.
    fn world(&self, tag: &str, does: &Value, good: bool) {
        let a = self.llama(tag, does);
        self.releases("ggml-org/llama.cpp", &[(tag, vec![a])]);
        for r in ["leejet/stable-diffusion.cpp", "ace-step/ACE-Step-1.5", "TheNeuroDev/Northstar-Studio"] { self.releases(r, &[]); }
        for p in ["chatterbox-tts", "sherpa-onnx"] { self.site.put(&format!("/pypi.org/pypi/{p}/json"), Made::of(b"{\"info\":{\"version\":\"9.9\"},\"releases\":{}}")); }
        self.tested(&json!({ "llm": { "tested": if good { vec![tag] } else { vec![] } } }));
    }
    async fn chat(&self, n: usize) -> Vec<String> { let end = Instant::now() + Duration::from_secs(20); loop { let l: Vec<String> = self.starts(); if l.len() >= n { return l; } assert!(Instant::now() < end, "{l:?}"); tokio::time::sleep(Duration::from_millis(50)).await; } }
    fn starts(&self) -> Vec<String> { std::fs::read_to_string(self.r.0.join("llama.cpp/stand-in.log")).unwrap_or_default().lines().filter(|l| l.contains(" starts ")).map(str::to_string).collect() }
    /// Whatever happened: a whole engine is in its place, and nothing half is left.
    async fn whole(&self, version: &str, why: &str) {
        assert_eq!(self.item("llm").await["now"], version, "{why}\n{}", self.log());
        for n in ["llama.cpp.was", "llama.cpp.new-b200", "llama.cpp.bad", "manage/swap.json", "manage/get"] { assert!(!self.has(n), "{why}: {n} is left\n{}", self.log()); }
        let (c, a) = self.ask("POST", "/gw/use", json!({ "engine": "llm" })).await;
        assert!(c == 200 || c == 202, "{why}: {c} {a}");
        let end = Instant::now() + Duration::from_secs(20);
        loop { let s = self.ask("GET", "/gw/status", Value::Null).await.1; if s["engine"] == "llm" && s["ready"] == true { break; } assert!(Instant::now() < end, "{why}: Chat doesn't load: {s}\n{}", self.log()); tokio::time::sleep(Duration::from_millis(50)).await; }
    }
}
fn sha(b: &[u8]) -> String { use sha2::Digest; sha2::Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect() }
/// The same maker of ZIPs as in src\manage\unzip.rs.
mod zip {
    use flate2::Crc;
    include!("../src/manage/made_zip.rs");
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_goes_online_without_a_press_and_a_good_update_stays() {
    let mut m = room(&[]).await;
    m.world("b200", &json!({ "version": "200" }), true);
    let v = m.see().await;
    assert_eq!((&v["checked"], &v["items"][0]["key"], &v["items"][0]["now"], &v["items"][1]["now"]), (&Value::Null, &json!("northstar"), &json!(format!("v{}", env!("CARGO_PKG_VERSION"))), &json!("b100")), "{v:#}");
    tokio::time::sleep(Duration::from_millis(1500)).await; // past the first look of the daily one
    assert!(m.site.asked.lock().unwrap().is_empty(), "{:?}", m.site.asked.lock().unwrap());
    assert_eq!(m.does(json!({ "do": "update", "key": "llm" })).await.0, 409, "nobody has looked yet");

    let v = m.check().await;
    let i = m.item("llm").await;
    assert_eq!((&i["offers"][0]["version"], &i["offers"][0]["tested"], &v["news"], &m.item("image").await["offers"]), (&json!("b200"), &json!(true), &json!(1), &json!([])), "{v:#}");
    assert_eq!(m.item("voice").await["offers"][0]["tested"], false, "new, and not tested yet");
    assert_eq!(m.ask("GET", "/api/v1/manage", Value::Null).await.1["news"], 1, "the quiet dot");
    let net = m.ask("GET", "/api/v1/connections", Value::Null).await.1.to_string();
    assert!(net.contains("api.github.com") && net.contains("Check for updates") && net.contains("pypi.org"), "{net}");

    // Update All: what was not tested is left alone.
    assert_eq!(m.does(json!({ "do": "all" })).await.0, 200);
    let i = m.over("llm").await;
    assert_eq!(i["state"], "done", "{i}\n{}", m.log());
    let v = m.see().await;
    assert_eq!((v["on"].as_array().unwrap().len(), &v["news"], &v["history"][0]["how"]), (1, &json!(0), &json!("done")), "{v:#}");
    assert!(m.chat(1).await[0].contains("chat.gguf"), "it was tried with the Chat model");
    let i = m.item("llm").await;
    assert_eq!((&i["now"], &i["before"], &i["offers"]), (&json!("b200"), &json!("b100"), &json!([])));
    assert!(m.has("llama.cpp.before") && !m.has("llama.cpp/README.md") && m.r.0.join("manage/versions.json").is_file());
    m.whole("b200", "a good one").await;
    // It is all still known after a restart, and the version before can be had back.
    m.again();
    assert_eq!(m.item("llm").await["before"], "b100");
    assert_eq!(m.does(json!({ "do": "back", "key": "llm" })).await.0, 200);
    assert_eq!(m.over("llm").await["state"], "done", "{}", m.log());
    m.whole("b100", "back to the version before").await;
    assert_eq!(m.item("llm").await["before"], "b200");
    assert_eq!(m.does(json!({ "do": "back", "key": "image" })).await.0, 409);
}
#[tokio::test(flavor = "multi_thread")]
async fn a_broken_update_comes_back_by_itself() {
    let m = room(&[]).await;
    // Chat's model is loaded, and is again afterwards.
    m.whole("b100", "at the start").await;
    m.world("b200", &json!({ "version": "200", "refuse": "error: made up trouble" }), false);
    m.check().await;
    assert_eq!(m.does(json!({ "do": "all" })).await.0, 409, "Update All leaves what nobody tested");
    assert_eq!(m.does(json!({ "do": "update", "key": "llm", "version": "b200" })).await.0, 200);
    let i = m.over("llm").await;
    assert_eq!((&i["state"], &i["why"]), (&json!("back"), &json!("It didn't work here, so the version from before is back.")), "{i}\n{}", m.log());
    assert!(i["details"].as_str().unwrap().contains("made up trouble"), "{i}");
    m.until("Chat is loaded again", |_| m.starts().len() >= 2).await;
    m.whole("b100", "a broken one").await;
    let v = m.see().await;
    assert_eq!((&v["history"][0]["how"], &v["history"][0]["to"], &m.item("llm").await["before"]), (&json!("back"), &json!("b200"), &json!("")));
    // A tested one that didn't work here isn't pressed on anybody again.
    m.world("b200", &json!({ "version": "200" }), true);
    let v = m.check().await;
    assert_eq!((&m.item("llm").await["offers"][0]["bad"], &v["news"], m.does(json!({ "do": "all" })).await.0), (&json!(true), &json!(0), 409), "{v:#}");
    // One that doesn't start at all never gets that far.
    m.world("b201", &json!({ "version": "201", "no_start": 3 }), true);
    m.check().await;
    m.does(json!({ "do": "update", "key": "llm" })).await;
    let i = m.over("llm").await;
    assert_eq!((&i["state"], i["why"].as_str().unwrap().contains("doesn't start on this computer")), (&json!("failed"), true), "{i}");
    m.whole("b100", "one that doesn't start").await;
}
#[tokio::test(flavor = "multi_thread")]
async fn what_arrives_wrong_is_not_used() {
    let m = room(&[]).await;
    m.world("b200", &json!({ "version": "200" }), true);
    m.check().await;
    let at = "/github.com/ggml-org/llama.cpp/releases/download/b200/llama-b200-bin-win-cuda-12.4-x64.zip";
    for (what, change) in [("not the file", (|f: &mut Made| f.body[1000] ^= 1) as fn(&mut Made)), ("", |f: &mut Made| f.body.extend([0; 100])), ("connection", |f: &mut Made| { f.body.truncate(f.body.len() - 100); f.cut = Some(50_000); })] {
        m.site.change(at, change);
        m.does(json!({ "do": "update", "key": "llm" })).await;
        let i = m.over("llm").await;
        assert!(i["state"] == "failed" && i["why"].as_str().unwrap().contains("Nothing was changed") && i["why"].as_str().unwrap().contains(what), "{what}: {i}");
        m.whole("b100", what).await;
    }
    // Without a checksum from GitHub it isn't fetched at all.
    let mut a = m.llama("b200", &json!({ "version": "200" }));
    a.as_object_mut().unwrap().remove("digest");
    m.releases("ggml-org/llama.cpp", &[("b200", vec![a])]);
    m.check().await;
    let n = m.site.asked(at).len();
    m.does(json!({ "do": "update", "key": "llm" })).await;
    assert!(m.over("llm").await["why"].as_str().unwrap().contains("no checksum") && m.site.asked(at).len() == n);
}
#[tokio::test(flavor = "multi_thread")]
async fn killed_at_every_step_an_engine_is_there_and_works() {
    for (step, stays) in [("written", false), ("aside", false), ("in", false), ("tried", false), ("good", true), ("tidy", true)] {
        let mut m = room(&[("NORTHSTAR_TEST_DIE", step)]).await;
        m.world("b200", &json!({ "version": "200" }), true);
        m.check().await;
        m.does(json!({ "do": "update", "key": "llm" })).await;
        let end = Instant::now() + Duration::from_secs(40);
        while m.door.try_wait().unwrap().is_none() { assert!(Instant::now() < end, "{step}: it never fell over\n{}", m.log()); tokio::time::sleep(Duration::from_millis(30)).await; }
        m.env.clear();
        m.again();
        m.whole(if stays { "b200" } else { "b100" }, step).await;
        let h = m.see().await["history"][0].clone();
        assert_eq!(h["how"], if stays { "done" } else { "back" }, "{step}: {h}");
        if stays { assert_eq!(m.item("llm").await["before"], "b100", "{step}"); }
    }
    // And on the way back: the program falls over while it puts the old one back.
    for step in ["out", "back"] {
        let mut m = room(&[("NORTHSTAR_TEST_DIE", step)]).await;
        m.world("b200", &json!({ "version": "200", "refuse": "error: made up trouble" }), true);
        m.check().await;
        m.does(json!({ "do": "update", "key": "llm" })).await;
        let end = Instant::now() + Duration::from_secs(40);
        while m.door.try_wait().unwrap().is_none() { assert!(Instant::now() < end, "{step}: it never fell over\n{}", m.log()); tokio::time::sleep(Duration::from_millis(30)).await; }
        m.env.clear();
        m.again();
        m.whole("b100", step).await;
    }
}
#[tokio::test(flavor = "multi_thread")]
async fn an_engine_in_use_is_waited_for() {
    let m = room(&[]).await;
    m.r.do_this(&json!({ "job_ms": 4000 }));
    m.world("b200", &json!({ "version": "200" }), true);
    m.check().await;
    let (c, j) = m.ask("POST", "/gw/voice/tts", json!({ "text": "a made-up sentence", "voice": "made up" })).await;
    assert_eq!(c, 202, "{j}");
    m.until("it is being made", |_| m.r.log().iter().any(|l| l.contains("speaks"))).await;
    m.does(json!({ "do": "update", "key": "llm" })).await;
    m.until("it waits", |v| v["on"][0]["state"] == "waiting" && v["on"][0]["text"].as_str().unwrap().contains("until nothing is being made")).await;
    assert_eq!(m.item("llm").await["now"], "b100");
    // It can be called off while it waits, and asked for again.
    assert_eq!(m.does(json!({ "do": "stop", "key": "llm" })).await.0, 200);
    assert_eq!(m.over("llm").await["state"], "stopped");
    m.does(json!({ "do": "update", "key": "llm" })).await;
    assert_eq!(m.over("llm").await["state"], "done", "{}", m.log());
    let jobs = m.ask("GET", "/api/v1/jobs", Value::Null).await.1;
    assert!(!jobs.to_string().contains("failed") && m.see().await["history"].as_array().unwrap().len() == 1, "nobody's work was cut off: {jobs}");
    m.whole("b200", "after the wait").await;
}
#[tokio::test(flavor = "multi_thread")]
async fn no_way_out_and_too_many_questions() {
    let m = room(&[("NORTHSTAR_TEST_SITE", "http://127.0.0.1:9")]).await;
    let v = m.check().await;
    assert!(v["trouble"].as_str().unwrap().contains("online?") && v["checked"].is_null(), "{v:#}");
    let m = room(&[]).await;
    m.world("b200", &json!({ "version": "200" }), true);
    m.check().await;
    let n = m.site.asked.lock().unwrap().len();
    for r in ["ggml-org/llama.cpp", "leejet/stable-diffusion.cpp", "ace-step/ACE-Step-1.5", "TheNeuroDev/Northstar-Studio"] { m.site.change(&format!("/api.github.com/repos/{r}/releases?per_page=30"), |f| f.code = 403); }
    assert_eq!(m.does(json!({ "do": "check" })).await.0, 200);
    let v = m.until("the second look", |v| v["checking"] == false && v["trouble"] != "").await;
    assert_eq!(v["trouble"], "GitHub has answered too many questions from your network. Try again in an hour.");
    assert_eq!(m.item("llm").await["offers"][0]["version"], "b200", "what was known stays");
    assert_eq!(m.site.asked.lock().unwrap()[n..].iter().filter(|a| a.starts_with("/api.github.com")).count(), 1, "after a no it asks no further questions");
}
#[tokio::test(flavor = "multi_thread")]
async fn once_a_day_only_with_the_switch() {
    let mut m = room(&[]).await;
    m.world("b200", &json!({ "version": "200" }), true);
    assert_eq!(m.does(json!({ "do": "auto", "on": true })).await.1["auto"], true);
    m.again();
    m.until("it looked by itself", |v| !v["checked"].is_null()).await;
    let n = m.site.asked.lock().unwrap().len();
    m.again();
    tokio::time::sleep(Duration::from_millis(2500)).await;
    assert_eq!(m.site.asked.lock().unwrap().len(), n, "once a day, not at every start");
}

/* ---------------- Python, and Northstar itself: with small scripts in place of PowerShell ---------------- */
#[cfg(unix)]
mod with_scripts {
    use super::*;
    fn script(m: &std::path::Path, name: &str, text: &str) -> String { use std::os::unix::fs::PermissionsExt; let p = m.join(name); let _ = std::fs::remove_file(&p); std::fs::write(&p, format!("#!/bin/sh\n{text}\n")).unwrap(); std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap(); p.display().to_string() }
    /// What tools\update-part.ps1 leaves: a Python with the package in it. $4: which part, $6: which version.
    const PART: &str = r#"echo "$2 $4 $6" >> "$NORTHSTAR_ROOT/part.log"
[ "$2" = install ] || exit 0
[ -e "$NORTHSTAR_ROOT/fail" ] && { echo "error: made up trouble with pip"; exit 1; }
v="$NORTHSTAR_ROOT/audio/voice/.venv"; mkdir -p "$v/bin" "$v/lib/python3.11/site-packages/chatterbox_tts-$6.dist-info"; : > "$v/pyvenv.cfg"
printf '#!/bin/sh\n[ "$1" = -c ] && [ ! -e "%s/bad-import" ]\n' "$NORTHSTAR_ROOT" > "$v/bin/python"; chmod 755 "$v/bin/python""#;
    #[tokio::test(flavor = "multi_thread")]
    async fn a_python_part_keeps_the_old_one_until_the_new_one_works() {
        let tmp = std::env::temp_dir().join(format!("ns-part-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let m = room(&[("NORTHSTAR_TEST_PART", &script(&tmp, "part.sh", PART))]).await;
        m.world("b200", &json!({ "version": "200" }), true);
        m.site.put("/pypi.org/pypi/chatterbox-tts/json", Made::of(b"{\"info\":{\"version\":\"0.1.8\"},\"releases\":{}}"));
        std::fs::create_dir_all(m.r.0.join("audio/voice/.venv/lib/python3.11/site-packages/chatterbox_tts-0.1.7.dist-info")).unwrap();
        m.r.write("audio/voice/models/big", "a model");
        script(&m.r.0, "audio/voice/.venv/bin/python", "exit 0"); m.r.write("audio/voice/.venv/pyvenv.cfg", "");
        m.check().await;
        let i = m.item("voice").await;
        assert_eq!((&i["now"], &i["offers"][0]["version"]), (&json!("0.1.7"), &json!("0.1.8")), "{i}");
        for (file, says) in [("fail", "made up trouble"), ("bad-import", "")] {
            m.r.write(file, "");
            m.does(json!({ "do": "update", "key": "voice" })).await;
            let i = m.over("voice").await;
            assert!(i["state"] == "back" && i["details"].as_str().unwrap().contains(says), "{file}: {i}\n{}", m.log());
            assert_eq!(m.item("voice").await["now"], "0.1.7");
            assert!(!m.has("audio/voice/.venv.was") && !m.has("audio/voice/.venv.bad") && m.has("audio/voice/models/big"));
            std::fs::remove_file(m.r.0.join(file)).unwrap();
        }
        m.does(json!({ "do": "update", "key": "voice" })).await;
        assert_eq!(m.over("voice").await["state"], "done", "{}", m.log());
        let i = m.item("voice").await;
        assert_eq!((&i["now"], &i["before"]), (&json!("0.1.8"), &json!("0.1.7")));
        assert_eq!(std::fs::read_to_string(m.r.0.join("part.log")).unwrap().lines().last().unwrap(), "install voice 0.1.8");
        m.does(json!({ "do": "back", "key": "voice" })).await;
        assert_eq!((m.over("voice").await["state"].clone(), m.item("voice").await["now"].clone()), (json!("done"), json!("0.1.7")), "{}", m.log());
        let _ = std::fs::remove_dir_all(tmp);
    }

    /// Northstar with a way to end and start it, as its scheduled task does.
    async fn own(die: &str) -> (Room, PathBuf) {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let tmp = std::env::temp_dir().join(format!("ns-own-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        std::fs::create_dir_all(&tmp).unwrap();
        let (stop, go) = (tmp.join("stop.sh").display().to_string(), tmp.join("start.sh").display().to_string());
        let mut m = room(&[("NORTHSTAR_TEST_STOP", &stop), ("NORTHSTAR_TEST_START", &go), ("NORTHSTAR_TEST_DIE", die), ("NORTHSTAR_TEST_WELL", "6")]).await;
        let (root, pid) = (m.r.0.display().to_string(), tmp.join("pid").display().to_string());
        for (f, t) in [("gateway.ps1", "old"), ("gw/http.ps1", "old"), ("gw/tested-versions.json", "{}"), ("web/index.html", "<html>old window.NORTHSTAR_UI</html>"), ("config/mine.json", "mine"), ("models/mine.gguf", "mine"), ("DEPLOYED.txt", "commit old")] { m.r.write(f, t); }
        std::fs::copy(env!("CARGO_BIN_EXE_northstar"), m.r.0.join("northstar")).unwrap();
        script(&tmp, "stop.sh", &format!("kill -9 $(cat {pid}) 2>/dev/null; sleep 0.2; exit 0"));
        // What starts it tries again for a while: the port may still be closing.
        script(&tmp, "start.sh", &format!("export NORTHSTAR_TEST_DIE=; {root}/northstar serve --root {root} --port {} --beside {} --engines new --downloads new --data {} >/dev/null 2>&1 & echo $! > {pid}", m.port, m.old, m.to.display()));
        std::fs::write(&pid, m.door.id().to_string()).unwrap();
        // A dead child of the test would still count as one that runs.
        let id = m.door.id();
        std::mem::forget(std::mem::replace(&mut m.door, Command::new("true").spawn().unwrap()));
        std::thread::spawn(move || unsafe { libc::waitpid(id as i32, std::ptr::null_mut(), 0); });
        m.world("b100", &json!({ "version": "100" }), true);
        (m, tmp)
    }
    fn package(m: &Room, tag: &str, program: &[u8], more: &[(&str, &str)]) {
        let name = format!("northstar-update-{tag}");
        let files: Vec<(String, Vec<u8>)> = [("README.md", "not needed"), ("desktop/gateway.ps1", "new"), ("desktop/gw/http.ps1", "new"), ("desktop/web/index.html", "<html>new window.NORTHSTAR_UI</html>"), ("desktop/web/added.js", "new"), ("desktop/config/mine.json", "not mine"), ("desktop/VERSION", "abc1234")].iter().chain(more).map(|(n, b)| (format!("{name}/{n}"), b.as_bytes().to_vec())).chain([(format!("{name}/desktop/northstar"), program.to_vec())]).collect();
        let zip = zip::zip(&files.iter().map(|(n, b)| zip::one(n, b)).collect::<Vec<_>>());
        let at = format!("TheNeuroDev/Northstar-Studio/releases/download/{tag}");
        let sums = format!("{}  {name}.pack\n", sha(&zip));
        let l = vec![m.asset(&at, &format!("{name}.pack"), zip), m.asset(&at, "SHA256SUMS.txt", sums.into_bytes())];
        m.releases("TheNeuroDev/Northstar-Studio", &[(tag, l)]);
    }
    fn read(m: &Room, f: &str) -> String { std::fs::read_to_string(m.r.0.join(f)).unwrap_or_default() }
    async fn ended(m: &Room, tmp: &std::path::Path) -> Value {
        let end = Instant::now() + Duration::from_secs(60);
        let v = loop { let v = m.see().await; if v["history"][0]["key"] == "northstar" { break v["history"][0].clone(); } assert!(Instant::now() < end, "{v}\n{}", m.log()); tokio::time::sleep(Duration::from_millis(100)).await; };
        assert_eq!((read(m, "config/mine.json"), read(m, "models/mine.gguf")), ("mine".into(), "mine".into()), "nothing of yours changes");
        for f in ["manage/northstar.json", "manage/northstar.new", "manage/northstar.was"] { assert!(!m.has(f), "{f}"); }
        let _ = Command::new("sh").arg(tmp.join("stop.sh")).status();
        v
    }
    #[tokio::test(flavor = "multi_thread")]
    async fn northstar_renews_itself_and_comes_back_when_it_does_not_work() {
        let (m, tmp) = own("").await;
        package(&m, "v9.0.0", &std::fs::read(env!("CARGO_BIN_EXE_northstar")).unwrap(), &[]);
        let v = m.check().await;
        assert_eq!((&v["items"][0]["offers"][0]["version"], &v["items"][0]["offers"][0]["tested"]), (&json!("v9.0.0"), &json!(true)), "{v:#}");
        assert_eq!(m.does(json!({ "do": "update", "key": "northstar" })).await.0, 200);
        let h = ended(&m, &tmp).await;
        assert_eq!((&h["how"], read(&m, "gateway.ps1"), read(&m, "gw/http.ps1"), read(&m, "web/added.js")), (&json!("done"), "new".into(), "new".into(), "new".into()), "{h}\n{}", m.log());
        assert!(read(&m, "DEPLOYED.txt").starts_with("version v9.0.0") && read(&m, "before/gateway.ps1") == "old" && read(&m, "before/about.json").contains("web/added.js"), "{}", read(&m, "DEPLOYED.txt"));

        // One whose program says its version and then doesn't run.
        let (m, tmp) = own("").await;
        let says = String::from_utf8(Command::new(env!("CARGO_BIN_EXE_northstar")).arg("version").output().unwrap().stdout).unwrap();
        package(&m, "v9.0.0", format!("#!/bin/sh\n[ \"$1\" = version ] && echo '{}' && exit 0\nexit 1\n", says.trim()).as_bytes(), &[]);
        m.check().await;
        m.does(json!({ "do": "update", "key": "northstar" })).await;
        let h = ended(&m, &tmp).await;
        assert_eq!((&h["how"], read(&m, "gateway.ps1"), read(&m, "gw/http.ps1"), read(&m, "DEPLOYED.txt"), m.has("web/added.js")), (&json!("back"), "old".into(), "old".into(), "commit old".into(), false), "{h}\n{}", m.log());

        // Not what SHA256SUMS.txt says.
        let (m, tmp) = own("").await;
        package(&m, "v9.0.0", b"x", &[]);
        m.asset("TheNeuroDev/Northstar-Studio/releases/download/v9.0.0", "SHA256SUMS.txt", format!("{}  northstar-update-v9.0.0.pack\n", "0".repeat(64)).into_bytes());
        m.check().await;
        m.does(json!({ "do": "update", "key": "northstar" })).await;
        let h = ended(&m, &tmp).await;
        assert!(h["how"] == "failed" && h["why"].as_str().unwrap().contains("Nothing was changed") && read(&m, "gateway.ps1") == "old", "{h}");
    }
    #[tokio::test(flavor = "multi_thread")]
    async fn northstars_own_update_can_be_cut_off_anywhere() {
        for (step, how) in [("own-copy", "failed"), ("own-placing", "back"), ("own-half", "back"), ("own-trying", "back"), ("own-good", "done")] {
            let (m, tmp) = own(step).await;
            package(&m, "v9.0.0", &std::fs::read(env!("CARGO_BIN_EXE_northstar")).unwrap(), &[]);
            m.check().await;
            m.does(json!({ "do": "update", "key": "northstar" })).await;
            let end = Instant::now() + Duration::from_secs(40);
            while !m.log().contains(&format!("a test ends the program at {step}")) { assert!(Instant::now() < end, "{step}\n{}", m.log()); tokio::time::sleep(Duration::from_millis(50)).await; }
            tokio::time::sleep(Duration::from_millis(300)).await;
            // The computer is switched on again.
            assert!(Command::new("sh").arg(tmp.join("stop.sh")).status().unwrap().success() && Command::new("env").args(["NORTHSTAR_TEST_WELL=6", &format!("NORTHSTAR_TEST_SITE={}", m.site.at), &format!("NORTHSTAR_TEST_STOP={}", tmp.join("stop.sh").display()), &format!("NORTHSTAR_TEST_START={}", tmp.join("start.sh").display()), "sh"]).arg(tmp.join("start.sh")).stdout(Stdio::null()).status().unwrap().success());
            let h = ended(&m, &tmp).await;
            let now = if how == "done" { "new" } else { "old" };
            assert_eq!((h["how"].as_str(), read(&m, "gateway.ps1"), read(&m, "gw/http.ps1"), read(&m, "web/index.html").contains(now)), (Some(how), now.into(), now.into(), true), "{step}: {h}\n{}", m.log());
        }
    }
}
