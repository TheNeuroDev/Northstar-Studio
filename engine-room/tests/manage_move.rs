//! "Transfer to another PC" with the real program, twice, each with a home of its own: everything of PC A goes into a file, and PC B takes it in.
//! What B had stays byte for byte, the second time changes nothing, no key of A is in the file, and a stop at any moment costs nothing.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
use axum::body::{Body, Bytes};
use http_body_util::BodyExt;
use hyper_util::{client::legacy::Client, rt::TokioExecutor};
use serde_json::{Value, json};
use std::{collections::BTreeMap, io::{Read, Write}, path::{Path, PathBuf}, process::{Child, Command, Stdio}, time::{Duration, Instant}};

#[path = "../src/engines/made_up.rs"]
mod made_up;
mod open;
use made_up::{Root, root};
#[allow(unused_imports)]
use open::seal;

struct Pc { r: Root, home: PathBuf, door: Child, port: u16 }
impl Drop for Pc { fn drop(&mut self) { let _ = self.door.kill(); let _ = self.door.wait(); } }
fn run(r: &Root, more: &[(&str, &str)]) -> (Child, u16) {
    let home = r.0.parent().unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_northstar"));
    c.args(["serve", "--root"]).arg(&r.0).args(["--port", "0", "--beside", "1", "--engines", "new", "--downloads", "new", "--data"]).arg(home.join("Copy")).env("NORTHSTAR_TEST_DOWNLOADS", home.join("Downloads")).envs(more.iter().copied()).stdout(Stdio::piped());
    let mut c = c.spawn().unwrap();
    let (mut out, mut b) = (String::new(), [0u8; 1]);
    while !out.ends_with('\n') { if c.stdout.as_mut().unwrap().read(&mut b).unwrap() == 0 { break; } out.push(b[0] as char); }
    let port = out.trim().strip_prefix("listening on ").unwrap_or_else(|| panic!("{out}")).parse().unwrap();
    (c, port)
}
/// An empty Northstar with the new Manage on. `fill` puts things into it before it starts.
fn pc(fill: impl FnOnce(&Root, &Path)) -> Pc {
    let r = root();
    r.do_this(&json!({}));
    r.write("web/index.html", "<html></html>");
    r.set("engine-room.json", &json!({ "manage": "new", "frame": "new" }));
    let home = r.0.parent().unwrap().to_path_buf();
    for d in ["Copy/Chats", "Copy/Studio", "Studio/.trash", "Code", "Downloads"] { std::fs::create_dir_all(home.join(d)).unwrap(); }
    fill(&r, &home);
    let (door, port) = run(&r, &[]);
    Pc { r, home, door, port }
}
fn put(p: PathBuf, b: impl AsRef<[u8]>) { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, b).unwrap(); }
fn sha(b: &[u8]) -> String { use sha2::Digest; sha2::Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect() }
/// Bytes that don't pack, always the same for one number.
fn noise(n: u64, len: usize) -> Vec<u8> { let mut x = n.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1; (0..len).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x >> 24) as u8 }).collect() }

impl Pc {
    fn kill(&mut self) { self.door.kill().unwrap(); self.door.wait().unwrap(); }
    fn again(&mut self, more: &[(&str, &str)]) { let _ = self.door.kill(); let _ = self.door.wait(); (self.door, self.port) = run(&self.r, more); }
    async fn raw(&self, method: &str, path: &str, head: &[(&str, &str)], b: impl Into<Bytes>) -> (u16, axum::http::HeaderMap, Bytes) {
        let own = format!("http://127.0.0.1:{}", self.port);
        let mut q = axum::http::Request::builder().method(method).uri(format!("{own}{path}")).header("origin", &own);
        for (k, v) in head { q = q.header(*k, *v); }
        let c: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
        let r = c.request(q.body(Body::from(b.into())).unwrap()).await.unwrap();
        let (code, h) = (r.status().as_u16(), r.headers().clone());
        (code, h, r.into_body().collect().await.unwrap().to_bytes())
    }
    async fn ask(&self, method: &str, path: &str, v: Value) -> (u16, Value) {
        let (c, _, b) = self.raw(method, path, &[("content-type", "application/json")], if v.is_null() { String::new() } else { v.to_string() }).await;
        (c, serde_json::from_slice(&b).unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&b).into_owned())))
    }
    async fn get(&self, path: &str) -> Value { self.ask("GET", path, Value::Null).await.1 }
    async fn post(&self, path: &str, v: Value) -> (u16, Value) { self.ask("POST", path, v).await }
    /// Every file has a password: where a test says none, it is PW, for the file that is made and for the one that is looked at.
    async fn go(&self, what: &str, v: Value) -> Value {
        let plain = v.get("password").is_none();
        let (c, a) = self.post(&format!("/api/v1/manage/move/{what}"), if what == "out" { secret(v) } else { v }).await;
        assert_eq!(c, 200, "{what}: {a}");
        let j = self.over().await;
        if what != "look" || !plain || j["state"] != "password" { return j; }
        assert_eq!(self.post("/api/v1/manage/move/look", json!({ "password": PW })).await.0, 200);
        self.over().await
    }
    async fn job(&self) -> Value { self.get("/api/v1/manage/move").await["job"].clone() }
    async fn over(&self) -> Value {
        let end = Instant::now() + Duration::from_secs(120);
        loop { let j = self.job().await; if j["state"] != "running" { return j; } assert!(Instant::now() < end, "it never ends: {j}"); tokio::time::sleep(Duration::from_millis(25)).await; }
    }
    async fn export(&self, v: Value) -> PathBuf { let j = self.go("out", v).await; assert_eq!(j["state"], "done", "{j}\n{}", self.log()); PathBuf::from(j["path"].as_str().unwrap()) }
    async fn import(&self, p: &Path) -> Value {
        let l = self.go("look", json!({ "path": p })).await;
        assert_eq!(l["state"], "looked", "{l}\n{}", self.log());
        let j = self.go("in", json!({})).await;
        assert_eq!(j["state"], "done", "{j}\n{}", self.log());
        // The look had said what would come.
        for p in j["parts"].as_array().unwrap() { let was = part(&l, p["key"].as_str().unwrap()); for k in ["n", "new", "here", "gone", "beside", "left"] { assert_eq!(p[k], was[k], "{k}: {l}\n{j}"); } }
        j
    }
    fn log(&self) -> String { std::fs::read_to_string(self.r.0.join("logs/front-door.log")).unwrap_or_default() }
    /// Everything of the person, as the page and the programs find it.
    async fn state(&self) -> BTreeMap<String, String> {
        let mut m = BTreeMap::new();
        for c in self.get("/gw/chats").await["chats"].as_array().unwrap() { let id = c["id"].as_str().unwrap(); let (code, _, b) = self.raw("GET", &format!("/gw/chats/{id}"), &[], "").await; assert_eq!(code, 200); m.insert(format!("chat {id}"), sha(&b)); }
        for n in self.get("/gw/memory").await["items"].as_array().unwrap() { m.insert(format!("note {}", n["text"].as_str().unwrap()), n["at"].to_string()); }
        for i in self.get("/gw/gallery").await["items"].as_array().unwrap() {
            for f in ["file", "thumb", "mesh"].iter().filter_map(|k| i[*k].as_str()).chain(i["files"].as_object().into_iter().flat_map(|o| o.values()).filter_map(Value::as_str)) {
                if f.contains("not-there") { continue; }
                let p = self.home.join("Studio").join(f);
                m.insert(format!("item {} {f}", i["id"].as_str().unwrap()), sha(&std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))));
            }
        }
        for d in ["Code", "Engine/audio/voices", "Engine/models", "Engine/image-models"] { for (n, b) in files(&self.home.join(d)) { m.insert(format!("{d}/{n}"), sha(&b)); } }
        for n in std::fs::read_dir(self.r.0.join("config")).unwrap().flatten().filter(|n| n.path().extension().is_some_and(|e| e == "json")) { let v: Value = serde_json::from_slice(&std::fs::read(n.path()).unwrap()).unwrap(); for (k, v) in v.as_object().unwrap() { m.insert(format!("setting {} {k}", n.file_name().to_string_lossy()), v.to_string()); } }
        m
    }
    /// Nothing half done lies anywhere. (Half a picture of a chat is cleared away by the store itself, after a day.)
    fn tidy(&self) { for (n, _) in files(&self.home).into_iter().filter(|f| !f.0.starts_with("Copy/attachments")) { assert!(![".half", ".upload", ".part"].iter().any(|e| n.ends_with(e) && !n.ends_with("coming.gguf.part")) && !n.contains(".importing"), "{n} was left behind"); } }
}
fn files(d: &Path) -> Vec<(String, Vec<u8>)> {
    let (mut l, mut todo) = (Vec::new(), vec![d.to_path_buf()]);
    while let Some(p) = todo.pop() { for e in std::fs::read_dir(&p).into_iter().flatten().flatten() { if e.path().is_dir() { todo.push(e.path()); } else { l.push((e.path().strip_prefix(d).unwrap().to_string_lossy().replace('\\', "/"), std::fs::read(e.path()).unwrap_or_default())); } } }
    l.sort();
    l
}
fn part<'a>(j: &'a Value, key: &str) -> &'a Value { static NONE: Value = Value::Null; j["parts"].as_array().unwrap().iter().find(|p| p["key"] == key).unwrap_or(&NONE) }
fn numbers(j: &Value, key: &str) -> [u64; 5] { let p = part(j, key); ["n", "new", "here", "gone", "beside"].map(|k| p[k].as_u64().unwrap_or(0)) }

const PW: &str = "a long enough one";
fn secret(mut v: Value) -> Value { if v.get("password").is_none() { v["password"] = PW.into(); } v }
/// The key of a file, worked out by something that isn't Northstar's own code: Argon2id (or what the head says), then HMAC-SHA256 for the check
/// and for the key of AES-256-GCM, piece by piece.
fn pieces(head: &[u8], password: &str) -> ([u8; 16], ring::aead::LessSafeKey) {
    let n = |at: usize| u32::from_be_bytes(head[at..at + 4].try_into().unwrap());
    let mut k = [0u8; 32];
    openssl::kdf::argon2id(None, password.as_bytes(), &head[18..34], None, None, n(14), 1, n(10), &mut k).unwrap();
    let of = |t: &str| ring::hmac::sign(&ring::hmac::Key::new(ring::hmac::HMAC_SHA256, &k), t.as_bytes());
    (of("northstar export: check").as_ref()[..16].try_into().unwrap(), ring::aead::LessSafeKey::new(ring::aead::UnboundKey::new(&ring::aead::AES_256_GCM, of("northstar export: pieces").as_ref()).unwrap()))
}
fn nonce(n: usize, last: bool) -> ring::aead::Nonce { let mut b = [0u8; 12]; b[3] = last.into(); b[4..].copy_from_slice(&(n as u64).to_be_bytes()); ring::aead::Nonce::assume_unique_for_key(b) }
fn opened(f: &[u8]) -> Vec<u8> {
    assert!(f.starts_with(b"NSLOCK\r\n\x02\x14"), "every file is encrypted");
    let (head, rest) = f.split_at(50);
    let (check, k) = pieces(head, PW);
    assert_eq!(head[34..], check);
    let (k, l) = (k, rest.chunks((1 << 20) + 16).collect::<Vec<_>>());
    l.iter().enumerate().flat_map(|(n, p)| { let mut b = p.to_vec(); k.open_in_place(nonce(n, n + 1 == l.len()), ring::aead::Aad::from(head), &mut b).unwrap().to_vec() }).collect()
}
/// And the other way: what somebody else could make with the same password. One round and little memory, so that the tests don't wait.
fn closed(z: &[u8]) -> Vec<u8> {
    let mut head = [b"NSLOCK\r\n\x02\x14".as_slice(), &8u32.to_be_bytes(), &1u32.to_be_bytes(), b"the tests' salt."].concat();
    let (check, k) = pieces(&head, PW);
    head.extend_from_slice(&check);
    let (k, l) = (k, if z.is_empty() { vec![z] } else { z.chunks(1 << 20).collect::<Vec<_>>() });
    let mut f = head.clone();
    for (n, p) in l.iter().enumerate() { let mut b = p.to_vec(); k.seal_in_place_append_tag(nonce(n, n + 1 == l.len()), ring::aead::Aad::from(&head[..]), &mut b).unwrap(); f.extend_from_slice(&b); }
    f
}
/// The file, read by something that isn't Northstar's own reader.
fn unpack(z: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let n = |at: usize, len: usize| z[at..at + len].iter().rev().fold(0usize, |v, b| v << 8 | usize::from(*b));
    let end = z.windows(4).rposition(|w| w == b"PK\x05\x06").unwrap();
    let (count, mut at) = (n(end + 10, 2), n(end + 16, 4));
    (0..count).map(|_| {
        let (method, packed, name, more, from) = (n(at + 10, 2), n(at + 20, 4), n(at + 28, 2), n(at + 30, 2), n(at + 42, 4));
        let what = String::from_utf8(z[at + 46..at + 46 + name].to_vec()).unwrap();
        at += 46 + name + more;
        let data = from + 30 + n(from + 26, 2) + n(from + 28, 2);
        let raw = &z[data..data + packed];
        let mut b = Vec::new();
        if method == 8 { flate2::read::DeflateDecoder::new(raw).read_to_end(&mut b).unwrap(); } else { b = raw.to_vec(); }
        (what, b)
    }).collect()
}
/// And written by it: every file as it is, nothing packed.
fn pack(l: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    let (mut z, mut list) = (Vec::new(), Vec::new());
    for (name, b) in l {
        let mut c = flate2::Crc::new();
        c.update(b);
        let mut h = Vec::new();
        for (v, w) in [(20u32, 2), (0x800, 2), (0, 2), (0x5D21_0000, 4), (c.sum(), 4), (b.len() as u32, 4), (b.len() as u32, 4), (name.len() as u32, 2), (0, 2)] { h.extend_from_slice(&v.to_le_bytes()[..w]); }
        list.extend_from_slice(b"PK\x01\x02\x14\x00");
        list.extend_from_slice(&h);
        list.extend_from_slice(&[0; 10]);
        list.extend_from_slice(&(z.len() as u32).to_le_bytes());
        list.extend_from_slice(name.as_bytes());
        z.extend_from_slice(b"PK\x03\x04");
        z.extend_from_slice(&h);
        z.extend_from_slice(name.as_bytes());
        z.extend_from_slice(b);
    }
    let at = z.len() as u32;
    z.extend_from_slice(&list);
    z.extend_from_slice(b"PK\x05\x06\0\0\0\0");
    for v in [l.len() as u16, l.len() as u16] { z.extend_from_slice(&v.to_le_bytes()); }
    for v in [list.len() as u32, at] { z.extend_from_slice(&v.to_le_bytes()); }
    z.extend_from_slice(&[0, 0]);
    z
}

const PLANTED: &str = "PLANTED-SECRET-";
fn photo(n: u64) -> String { use base64::Engine; format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(noise(n, 3000 + n as usize))) }
fn chat(id: &str, n: u64) -> Value { json!({ "id": id, "title": format!("About {n} \u{1f469}\u{200d}\u{1f467}"), "created": 1.5, "updated": 1000 + n, "preset": "x", "messages": [{ "id": "u1", "role": "user", "text": format!("Hello {n} \u{e9}\u{6f22}\u{5b57}"), "images": [photo(n % 5)] }, { "id": "a1", "role": "assistant", "text": "Hi" }] }) }
fn item(id: &str, day: &str, name: &str, at: u64) -> Value { json!({ "id": id, "kind": "image", "file": format!("{day}/{name}.png"), "thumb": format!(".thumbs/{day}/{name}.png.jpg"), "prompt": format!("a {name}"), "created": at }) }
fn studio(home: &Path, l: &[(Value, u64)], len: usize) {
    let mut t = String::new();
    for (v, n) in l { for (k, len) in [("file", len), ("thumb", 300)] { put(home.join("Studio").join(v[k].as_str().unwrap()), noise(n * 2 + u64::from(k == "file"), len)); } t.push_str(&format!("{v}\r\n")); }
    put(home.join("Copy/Studio/gallery.jsonl"), t);
}
/// Everything that somebody can have, and a planted secret in every place where Northstar keeps one.
fn a_pc() -> Pc {
    pc(|r, home| {
        for (i, f) in ["huggingface-token.txt", "opencode-server-key.txt", "opencode-username.txt", "opencode-password.txt", "voice-control-key.txt", "search-helper-key.txt", "mcp-mine.txt", "github-token.txt"].iter().enumerate() { r.write(&format!("secrets/{f}"), &format!("{PLANTED}s{i}")); }
        let s = |n: &str| format!("{PLANTED}{n}");
        r.set("northstar.json", &json!({ "publicHost": s("host.ts.net"), "allowedTailnetUsers": [s("friend@example.test")], "allowOtherWindowsUsers": true, "ownerOnlySwitches": false, "gpu": s("gpu"), "startView": "chat", "brand": { "appName": "Mine", "accent": "#336699" }, "bodyMaxMb": 64, "own": s("unknown") }));
        r.set("code-settings.json", &json!({ "websearch": false, "habits": false, "loop_reads": 5, "bash": "allow", "fence": false, "admin": true, "folders": [{ "path": home.join(s("folder")), "write": true }], "github": true, "mcp": { "mine": { "url": s("url"), "headers": { "Authorization": s("bearer") }, "environment": { "KEY": s("env") }, "command": [s("program")] } } }));
        r.set("notify.json", &json!({ "on": true, "server": s("server"), "topic": s("topic"), "details": true, "quiet": { "on": true, "from": "23:00", "to": "06:00" }, "types": { "studio": true, "codeDone": true, "codeAsk": true, "agent": true } }));
        r.set("search.json", &json!({ "enabled": true, "route": "direct", "proxy": s("user:word@proxy"), "engines": ["brave"], "perMinute": 7 }));
        r.set("mesh-models.json", &json!({ "models": [{ "id": s("mesh"), "python": home.join("x.exe") }] }));
        r.set("electricity.json", &json!({ "enabled": true, "count": "all", "price_c": 31.5, "edited": true, "utility": s("company"), "town": s("town") }));
        r.set("talk.json", &json!({ "fallback": true, "fallbackVoice": home.join(s("voice")), "idleMinutes": 5, "cpuThreads": 9 }));
        r.write("config/tailnet-owner.txt", &s("owner"));
        put(r.0.join("audio/voices/My voice.wav"), noise(900, 5000));
        put(r.0.join("audio/voices/Second.wav"), noise(901, 700));
        put(r.0.join("models/deep/extra-00001-of-00002.gguf"), noise(910, 9000));
        put(r.0.join("models/deep/extra-00002-of-00002.gguf"), noise(911, 8000));
        put(r.0.join("models/coming.gguf.part"), "half");
        put(r.0.join("models/coming.gguf"), "half");
        put(r.0.join("image-models/diffusion_models/paint.safetensors"), noise(912, 7000));
        let p = home.join("Code/my game");
        for (n, b) in [("index.html", b"<h1>hi</h1>".to_vec()), (".git/HEAD", b"ref: x".to_vec()), (".env", b"MODE=1".to_vec()), ("src/\u{e9}t\u{e9}.js", noise(920, 40_000)), ("node_modules/a/index.js", b"no".to_vec()), ("venv/pyvenv.cfg", b"no".to_vec()), ("target/CACHEDIR.TAG", b"no".to_vec()), ("target/x", b"no".to_vec())] { put(p.join(n), b); }
        std::fs::create_dir_all(p.join(".git/refs/heads")).unwrap();
        std::fs::create_dir_all(home.join("Code/.hidden")).unwrap();
        put(home.join("Code/second/a.txt"), "a");
        let mut cad = json!({ "id": "cad_1", "kind": "cad", "file": "2026-11/part.step", "thumb": ".thumbs/2026-11/part.svg", "mesh": "2026-11/part.json", "files": { "step": "2026-11/part.step", "stl": "2026-11/part.stl", "py": "2026-11/part.py" }, "prompt": "a box", "created": 500 });
        cad["more"] = json!([1, 2.50]);
        for f in ["2026-11/part.step", "2026-11/part.json", "2026-11/part.stl", "2026-11/part.py"] { put(home.join("Studio").join(f), format!("made up {f}")); }
        put(home.join("Studio/.thumbs/2026-11/part.svg"), "<?xml version=\"1.0\"?><svg><g><path d=\"M0 0\"/></g></svg>");
        studio(home, &[(item("j_1-0", "2026-12", "cat", 1000), 1), (item("j_2-0", "2026-12", "dog", 2000), 2), (item("j_3-0", "2026-12", "gone", 3000), 3)], 20_000);
        std::fs::OpenOptions::new().append(true).open(home.join("Copy/Studio/gallery.jsonl")).unwrap().write_all(format!("{cad}\r\n{}\r\n", json!({ "id": "j_4-0", "kind": "image", "file": "2026-12/not-there.png", "created": 4000 })).as_bytes()).unwrap();
    })
}
/// Chats and notes, as the page makes them, and branches as the new Chat will.
async fn talk(a: &mut Pc) {
    for n in 0..12 { assert_eq!(a.post("/gw/chats/save", chat(&format!("c_chat{n:04}"), n)).await.0, 200); }
    a.post("/gw/chats/save", chat("c_deleted01", 50)).await;
    a.post("/gw/chats/delete", json!({ "ids": ["c_deleted01"] })).await;
    for t in ["Likes tea", "Works in the morning", "A deleted note"] { a.post("/gw/memory/add", json!({ "text": t, "topic": "about" })).await; }
    let id = a.get("/gw/memory").await["items"][2]["id"].clone();
    a.post("/gw/memory/delete", json!({ "ids": [id] })).await;
    a.post("/gw/delete", json!({ "ids": ["j_3-0"] })).await;
    a.kill();
    let db = open::open(&a.home.join("Copy"));
    let (c, m): (i64, i64) = db.query_row("SELECT c.n, m.n FROM chats c JOIN messages m ON m.chat = c.n AND m.id = 'u1' WHERE c.id = 'c_chat0003'", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    for (id, up) in [("b1", m), ("b2", 0)] {
        let up = if up == 0 { db.last_insert_rowid() } else { up };
        db.execute("INSERT INTO messages(owner, chat, parent, id, role, body) VALUES(1, ?1, ?2, ?3, 'assistant', ?4)", (c, up, id, json!({ "id": id, "role": "assistant", "text": format!("another way {id}") }).to_string())).unwrap();
    }
    drop(db);
    a.again(&[]);
}
/// Another computer that is in use: some of it clashes with A.
async fn b_pc() -> Pc {
    let b = pc(|r, home| {
        r.set("northstar.json", &json!({ "publicHost": "b.example.test", "startView": "code", "mine": 1 }));
        r.set("code-settings.json", &json!({ "websearch": true, "habits": true, "loop_reads": 9, "bash": "ask", "fence": true }));
        put(r.0.join("audio/voices/My voice.wav"), noise(990, 5000));
        put(r.0.join("models/mine.gguf"), "mine");
        put(home.join("Code/my game/index.html"), "<h1>another game</h1>");
        studio(home, &[(item("j_1-0", "2026-12", "cat", 7777), 80), (item("j_b-0", "2026-12", "dog", 9000), 81)], 5000);
    });
    let mut other = chat("c_chat0001", 1);
    other["messages"].as_array_mut().unwrap().push(json!({ "id": "x", "role": "user", "text": "B went on" }));
    b.post("/gw/chats/save", other).await;
    let mut other = chat("c_chat0002", 2);
    other["messages"][1]["text"] = json!("B heard something else");
    b.post("/gw/chats/save", other).await;
    b.post("/gw/chats/save", chat("c_onlyonb1", 70)).await;
    b.post("/gw/chats/save", chat("c_chat0005", 5)).await;
    b.post("/gw/chats/delete", json!({ "ids": ["c_chat0005"] })).await;
    for t in ["likes TEA", "Has a dog"] { b.post("/gw/memory/add", json!({ "text": t })).await; }
    b
}

#[tokio::test(flavor = "multi_thread")]
async fn everything_of_a_comes_to_b_and_nothing_of_b_changes() {
    let mut a = a_pc();
    talk(&mut a).await;
    let was = a.state().await;
    // What there is, counted beside.
    let end = Instant::now() + Duration::from_secs(30);
    let g = loop { let g = a.get("/api/v1/manage/move").await; if g["counting"] == false { break g; } assert!(Instant::now() < end); tokio::time::sleep(Duration::from_millis(30)).await; };
    assert_eq!(g["kinds"].as_array().unwrap().iter().map(|k| (k["key"].as_str().unwrap(), k["n"].as_u64().unwrap())).collect::<Vec<_>>(), [("chats", 12), ("memory", 2), ("settings", 12), ("voices", 2), ("gallery", 3), ("code", 2), ("models", 8), ("skills", 0)], "{g}");
    assert_eq!((g["code"][0]["name"].clone(), g["code"][0]["bytes"].clone(), g["models"].as_array().unwrap().iter().find(|m| m["name"] == "extra.gguf").unwrap()["bytes"].clone()), (json!("my game"), json!(40_000 + 11 + 6 + 6), json!(17_000)));
    let p = a.export(json!({ "models": true, "code": true })).await;
    assert_eq!(a.state().await, was, "an export changes nothing");
    a.tidy();
    let z = unpack(&opened(&std::fs::read(&p).unwrap()));
    // No key, no name, no folder of A.
    let here = a.home.to_string_lossy().into_owned();
    for (n, b) in &z { for bad in [PLANTED, here.as_str(), "example.test"] { assert!(!b.windows(bad.len()).any(|w| w == bad.as_bytes()) && !n.contains(bad), "{bad} is in {n}"); } }
    assert!(z.keys().all(|n| !["node_modules", "venv", "target", "coming", "not-there", "gone", ".hidden", "c_deleted01"].iter().any(|b| n.contains(b))), "{:?}", z.keys());
    let set: Value = serde_json::from_slice(&z["settings.json"]).unwrap();
    assert_eq!(set, json!({ "code-settings.json": { "websearch": false, "habits": false, "loop_reads": 5 }, "electricity.json": { "count": "all", "price_c": 31.5, "edited": true }, "northstar.json": { "brand": { "appName": "Mine", "accent": "#336699" }, "startView": "chat" }, "notify.json": { "quiet": { "on": true, "from": "23:00", "to": "06:00" } }, "search.json": { "engines": ["brave"], "perMinute": 7 }, "talk.json": { "idleMinutes": 5 } }));
    assert_eq!(z.keys().filter(|n| n.starts_with("chats/pictures/")).count(), 5, "each picture once");

    let b = b_pc().await;
    let before = b.state().await;
    let j = b.import(&p).await;
    assert_eq!((numbers(&j, "chats"), numbers(&j, "memory"), numbers(&j, "voices"), numbers(&j, "gallery"), numbers(&j, "code"), numbers(&j, "models")), ([12, 9, 1, 1, 1], [2, 1, 1, 0, 0], [2, 1, 0, 0, 1], [3, 2, 0, 0, 1], [2, 1, 0, 0, 1], [9, 3, 6, 0, 0]), "{j}");
    assert_eq!((part(&j, "settings")["new"].clone(), part(&j, "settings")["left"].clone()), (json!(10), json!(["Start page: set differently on this PC, kept.", "Code: loop guard, repeated reads: set differently on this PC, kept."])));
    let after = b.state().await;
    for (k, v) in &before { let new = &after[k]; if k == "setting code-settings.json websearch" || k == "setting code-settings.json habits" { assert_eq!(new, "false"); } else { assert_eq!(new, v, "{k} of B was changed"); } }
    // All of A is there: under its own name, or beside B's.
    for (k, v) in was.iter().filter(|(k, _)| !k.starts_with("setting ") && !["node_modules", "venv", "target", "coming", "c_chat0005"].iter().any(|b| k.contains(b))) { assert!(k.starts_with("note ") || after.values().any(|w| w == v) || k.starts_with("chat c_chat0002") || k.starts_with("chat c_chat0001"), "{k} is missing"); }
    for k in ["Code/my game-from-another-PC/src/\u{e9}t\u{e9}.js", "Code/my game-from-another-PC/.env", "Code/second/a.txt", "Engine/audio/voices/My voice from another PC.wav", "Engine/models/deep/extra-00002-of-00002.gguf", "Engine/models/deep/extra-00002-of-00002.gguf.done", "note Works in the morning"] { assert!(after.contains_key(k), "{k}: {:?}", after.keys()); }
    assert!(b.home.join("Code/my game-from-another-PC/.git/refs/heads").is_dir());
    let l = b.get("/gw/gallery").await["items"].clone();
    let cat = l.as_array().unwrap().iter().find(|i| i["created"] == 1000).unwrap();
    assert!(cat["id"].as_str().unwrap().starts_with("j_1-0-") && cat["file"] == "2026-12/cat-2.png" && cat["thumb"] == ".thumbs/2026-12/cat.png-2.jpg", "{cat}");
    assert_eq!(std::fs::read(b.home.join("Studio/2026-12/cat-2.png")).unwrap(), noise(3, 20_000));
    let l = b.get("/gw/chats").await["chats"].clone();
    let second = l.as_array().unwrap().iter().find(|c| c["title"] == "About 2 \u{1f469}\u{200d}\u{1f467} (from another PC)").unwrap()["id"].as_str().unwrap().to_string();
    assert_eq!(b.get(&format!("/gw/chats/{second}")).await["messages"], chat("x", 2)["messages"]);
    assert_eq!(b.get("/gw/chats/c_chat0003").await, chat("c_chat0003", 3));
    let db = open::open(&b.home.join("Copy"));
    assert_eq!(db.query_row("SELECT group_concat(m.id || '<' || coalesce(p.id, ''), ' ') FROM messages m LEFT JOIN messages p ON p.n = m.parent WHERE m.chat = (SELECT n FROM chats WHERE id = 'c_chat0003') ORDER BY m.n", [], |r| r.get::<_, String>(0)).unwrap().split(' ').collect::<std::collections::BTreeSet<_>>(), ["u1<", "a1<u1", "b1<u1", "b2<b1"].into(), "the branches");
    drop(db);
    assert_eq!(files(&b.home.join("Copy/backups")).iter().filter(|f| f.0.ends_with(".db")).count(), 2, "a copy of before, beside the one of the day");
    b.tidy();
    // The same again, twice, also after a restart: nothing changes, not even the copies.
    let mut b = b;
    for i in 0..2 {
        let j = b.import(&p).await;
        for k in ["chats", "memory", "settings", "voices", "gallery", "code", "models"] { let n = numbers(&j, k); assert_eq!((n[1], n[4]), (0, 0), "{k}, once more: {j}"); }
        assert_eq!(b.state().await, after);
        assert_eq!(files(&b.home.join("Copy/backups")).iter().filter(|f| f.0.ends_with(".db")).count(), 2);
        if i == 0 { b.again(&[]); assert_eq!(b.job().await, Value::Null); }
    }
    // And back to A: only what B had of its own is new there.
    let back = b.export(json!({ "code": true })).await;
    let j = a.import(&back).await;
    assert_eq!((numbers(&j, "chats"), numbers(&j, "gallery"), numbers(&j, "voices"), numbers(&j, "code")), ([13, 1, 10, 0, 2], [5, 1, 3, 0, 1], [3, 0, 2, 0, 1], [3, 0, 2, 0, 1]), "{j}");
    assert_eq!(a.get("/gw/chats/c_onlyonb1").await, chat("c_onlyonb1", 70));
}
/// The program itself refuses, whatever page or script asks: nothing is begun, and no file is there.
#[tokio::test(flavor = "multi_thread")]
async fn no_file_without_a_password() {
    let a = pc(|r, _| put(r.0.join("audio/voices/One.wav"), noise(1, 900)));
    for (v, why) in [(json!({}), "Enter a file password."), (json!({ "password": "" }), "Enter a file password."), (json!({ "password": null }), "Enter a file password."), (json!({ "password": false }), "Enter a file password."), (json!({ "password": ["a long enough one"] }), "Enter a file password."), (json!({ "password": "eleven char" }), "The file password needs at least 12 characters."), (json!({ "password": "x".repeat(1001) }), "The file password is too long.")] {
        assert_eq!(a.post("/api/v1/manage/move/out", v.clone()).await, (400, json!({ "error": why })), "{v}");
        assert!(a.job().await.is_null() && files(&a.home.join("Downloads")).is_empty(), "{v}");
    }
    let p = a.export(json!({ "password": "twelve chars" })).await;
    assert!(std::fs::read(p).unwrap().starts_with(b"NSLOCK"));
}
#[tokio::test(flavor = "multi_thread")]
async fn with_a_password_and_from_another_device() {
    let mut a = a_pc();
    talk(&mut a).await;
    assert_eq!(a.post("/api/v1/manage/move/out", json!({ "password": "\u{e9}leven char" })).await, (400, json!({ "error": "The file password needs at least 12 characters." })));
    let p = a.export(json!({ "password": "corr\u{e9}ct horse", "code": ["second"], "models": ["llm/deep/extra.gguf"] })).await;
    let raw = std::fs::read(&p).unwrap();
    let n = |at: usize| u32::from_be_bytes(raw[at..at + 4].try_into().unwrap());
    assert!(raw[8] == 2 && n(10) == 64 * 1024 && n(14) >= 3, "Argon2id with 64 MB, three rounds or more");
    assert!(raw.starts_with(b"NSLOCK") && ["Likes tea", "chats/", "about.json", "PK\x03\x04"].iter().all(|t| !raw.windows(t.len()).any(|w| w == t.as_bytes())));
    // The page of another device gets it in pieces.
    let (code, h, b) = a.raw("GET", "/api/v1/manage/move/file", &[("range", "bytes=8-107")], "").await;
    assert_eq!((code, &b[..], h["content-disposition"].to_str().unwrap()), (206, &raw[8..108], format!("attachment; filename=\"{}\"", p.file_name().unwrap().to_str().unwrap()).as_str()));
    let b = pc(|_, _| {});
    let before = b.state().await;
    let (code, v) = { let (c, _, v) = b.raw("POST", "/api/v1/manage/move/upload?name=My%20old%20PC.northstar", &[], raw.clone()).await; (c, String::from_utf8(v.to_vec()).unwrap()) };
    assert_eq!(code, 200, "{v}");
    let j = b.over().await;
    assert_eq!((j["state"].clone(), j["name"].clone()), (json!("password"), json!("My old PC.northstar")), "{j}");
    // Every page that is open hears that much and no more: it can belong to somebody else.
    let own = format!("http://127.0.0.1:{}", b.port);
    let c: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
    let mut live = c.request(axum::http::Request::get(format!("{own}/api/v1/live")).header("origin", &own).body(Body::empty()).unwrap()).await.unwrap().into_body();
    let mut news = String::new();
    while !news.contains("event: manage") || !news.ends_with("\n\n") { news.push_str(&String::from_utf8_lossy(&live.frame().await.unwrap().unwrap().into_data().unwrap())); }
    assert!(news.contains(r#"{"move":{"do":"in","state":"password"}}"#) && !news.contains("My old PC"), "{news}");
    drop(live);
    let (code, v) = b.post("/api/v1/manage/move/look", json!({ "password": "correct horse" })).await;
    assert_eq!((code, v["error"].clone(), b.job().await["state"].clone()), (403, json!("Incorrect password."), json!("password")));
    assert_eq!(b.go("look", json!({ "password": "corr\u{e9}ct horse" })).await["state"], "looked");
    assert_eq!(b.state().await, before, "a look changes nothing");
    let j = b.go("in", json!({})).await;
    assert_eq!((j["state"].clone(), numbers(&j, "chats"), numbers(&j, "code"), numbers(&j, "models")), (json!("done"), [12, 12, 0, 0, 0], [1, 1, 0, 0, 0], [2, 2, 0, 0, 0]), "{j}");
    // On an empty computer it is the same as on A.
    let (was, is) = (a.state().await, b.state().await);
    for (k, v) in was.iter().filter(|(k, _)| k.starts_with("chat ") || k.starts_with("note ") || k.starts_with("item ") || k.contains("voices")) { assert_eq!(is.get(k), Some(v), "{k}"); }
    b.tidy();
    assert!(files(&b.r.0.join("manage/incoming")).is_empty(), "what was sent here is gone again");
    assert!(!b.log().contains("horse") && !a.log().contains("horse"));
    // Nothing that runs, nothing to look at.
    assert_eq!((b.post("/api/v1/manage/move/in", json!({})).await.0, b.post("/api/v1/manage/move/look", json!({ "path": "/nowhere/x.northstar" })).await.0, b.post("/api/v1/manage/move/look", json!({ "path": "x.northstar" })).await.0), (404, 404, 404));
    b.post("/api/v1/manage/move/close", json!({})).await;
    assert_eq!(b.job().await, Value::Null);
}
/// Folders deeper than the 260 letters that Windows once knew, a file nobody may write to (git makes such ones), and a clash with something
/// that somebody has open right now.
#[tokio::test(flavor = "multi_thread")]
async fn deep_folders_and_files_that_are_open_or_locked() {
    let deep = format!("{}/{}/{}/deep.txt", "a".repeat(90), "b".repeat(90), "c".repeat(90));
    let a = pc(|r, home| {
        put(home.join("Code/far").join(&deep), "deep");
        put(home.join("Code/far/.git/objects/ab/cdef"), noise(3, 900));
        let p = home.join("Code/far/.git/objects/ab/cdef");
        let mut m = std::fs::metadata(&p).unwrap().permissions();
        m.set_readonly(true);
        std::fs::set_permissions(&p, m).unwrap();
        put(r.0.join("audio/voices/My voice.wav"), noise(1, 900));
    });
    let p = a.export(json!({ "code": true })).await;
    let b = pc(|r, home| { put(home.join("Code/far/x.txt"), "of B"); put(r.0.join("audio/voices/My voice.wav"), noise(2, 900)); });
    let open: Vec<_> = ["Code/far/x.txt", "Engine/audio/voices/My voice.wav"].iter().map(|f| std::fs::File::open(b.home.join(f)).unwrap()).collect();
    let j = b.import(&p).await;
    assert_eq!((numbers(&j, "code"), numbers(&j, "voices"), part(&j, "code")["left"].clone()), ([1, 0, 0, 0, 1], [1, 0, 0, 0, 1], json!([])), "{j}");
    drop(open);
    let has = |f: String| std::fs::read(b.home.join(f)).unwrap();
    assert!(has(format!("Code/far-from-another-PC/{deep}")) == b"deep" && has("Code/far-from-another-PC/.git/objects/ab/cdef".into()) == noise(3, 900));
    assert!(has("Code/far/x.txt".into()) == b"of B" && files(&b.home.join("Code/far")).len() == 1 && has("Engine/audio/voices/My voice.wav".into()) == noise(2, 900));
    b.tidy();
    let j = b.import(&p).await;
    assert_eq!((numbers(&j, "code"), numbers(&j, "voices")), ([1, 0, 1, 0, 0], [1, 0, 1, 0, 0]), "{j}");
}
/// A home with much in it, so that a stop can hit every kind.
fn big() -> Pc {
    pc(|r, home| {
        studio(home, &(0..120).map(|n| (item(&format!("j_{n}-0"), "2026-12", &format!("p{n}"), 1000 + n), n)).collect::<Vec<_>>(), 300_000);
        for n in 0..150 { put(home.join(format!("Code/big/src/f{n}.txt")), noise(n, 5000)); }
        put(r.0.join("models/llm-big.gguf"), noise(5, 20_000_000));
        for n in 0..3 { put(r.0.join(format!("audio/voices/v{n}.wav")), noise(n, 400_000)); }
    })
}
async fn big_chats(a: &Pc) { for n in 0..60 { a.post("/gw/chats/save", chat(&format!("c_big{n:05}"), n)).await; } for n in 0..20 { a.post("/gw/memory/add", json!({ "text": format!("note {n}") })).await; } }
#[tokio::test(flavor = "multi_thread")]
async fn killed_in_the_middle_of_both() {
    let mut a = big();
    big_chats(&a).await;
    let all = secret(json!({ "models": true, "code": true }));
    let begun = Instant::now();
    let whole = a.export(all.clone()).await;
    let took = begun.elapsed().as_millis() as u64;
    let want = unpack(&opened(&std::fs::read(&whole).unwrap()));
    let mut cut = 0;
    for i in 1..8u64 {
        assert_eq!(a.post("/api/v1/manage/move/out", all.clone()).await.0, 200);
        // By how far it is, not by the clock: the next one can be twice as fast as the first.
        loop { let j = a.job().await; if j["state"] != "running" || j["total"].as_u64() > Some(0) && j["done"].as_u64().unwrap() * 9 >= j["total"].as_u64().unwrap() * i { break; } }
        a.again(&[]);
        a.tidy();
        let j = a.job().await;
        if j["state"] == "failed" { cut += 1; assert!(j["error"].as_str().unwrap().contains("closed during the export"), "{j}"); }
        // Whatever has the name of a whole one is a whole one.
        for (n, b) in files(&a.home.join("Downloads")) { assert_eq!(unpack(&opened(&b)).len(), want.len(), "{n}"); }
    }
    println!("an export took {took} ms and was cut off {cut} times of 7");
    assert!(cut >= 4);
    let mut never = pc(|_, _| {});
    let begun = Instant::now();
    never.import(&whole).await;
    let took = begun.elapsed().as_millis() as u64;
    let want = never.state().await;
    never.kill();
    let mut b = pc(|_, _| {});
    let (mut cut, mut some) = (0, 0);
    // At every kind once or more, a few moments after it has begun.
    for (i, at) in ["current data", "chats", "chats", "voices", "gallery", "gallery", "gallery", "gallery", "project", "project", "model", "model", "model"].iter().enumerate() {
        // The look takes a part of it; from the second time on it goes on with what a restart offers.
        let l = if i == 0 || b.job().await["state"] != "cut" { b.go("look", json!({ "path": whole })).await } else { b.go("look", json!({})).await };
        assert_eq!(l["state"], "looked", "{l}\n{}", b.log());
        let short = part(&l, "gallery")["new"].as_u64().unwrap();
        assert_eq!(b.post("/api/v1/manage/move/in", json!({})).await.0, 200);
        loop { let j = b.job().await; if j["state"] != "running" || j["text"].as_str().unwrap().contains(at) && j["text"].as_str().unwrap().contains(if i == 0 { "Backing" } else { "Importing" }) { break; } }
        if i == 5 || i == 6 { let had = 120 - short; while b.get("/gw/gallery").await["count"].as_u64().unwrap() == had && b.job().await["state"] == "running" {} } // some of them are in the list now
        tokio::time::sleep(Duration::from_millis(i as u64 * 7 % 23)).await;
        b.again(&[]);
        b.tidy();
        let j = b.job().await;
        if j["state"] == "cut" { cut += 1; }
        println!("{at}: {short} of the gallery were missing before, then {}", j["state"]);
        if (1..120).contains(&short) { some += 1; }
        // Everything that is there is whole and as it should be.
        for (k, v) in b.state().await { if !k.starts_with("setting ") && !k.starts_with("note ") { assert_eq!(want.get(&k), Some(&v), "{k} after {i}"); } }
    }
    println!("an import took {took} ms and was cut off {cut} times, {some} times with a part of the gallery in");
    assert!(cut >= 7 && some >= 1);
    b.import(&whole).await;
    let strip = |m: BTreeMap<String, String>| m.into_iter().filter(|(k, _)| !k.starts_with("setting chat-model") && !k.starts_with("setting code-model")).collect::<BTreeMap<_, _>>(); // whole paths of that home
    assert_eq!(strip(b.state().await), strip(want));
}
#[tokio::test(flavor = "multi_thread")]
async fn a_full_disk_and_a_stop() {
    let mut a = big();
    big_chats(&a).await;
    let all = secret(json!({ "models": true, "code": true }));
    let whole = a.export(all.clone()).await;
    a.again(&[("NORTHSTAR_TEST_FULL", "9000000")]);
    let j = a.go("out", all.clone()).await;
    assert_eq!((j["state"].clone(), j["error"].clone()), (json!("failed"), json!("The disk is full. No data was changed. Free up space, then try again.")), "{j}");
    a.tidy();
    assert_eq!(files(&a.home.join("Downloads")).len(), 1);
    a.again(&[("NORTHSTAR_TEST_FREE", "530000000")]); // 500 MB always stay free
    let j = a.go("out", all.clone()).await;
    assert!(j["state"] == "failed" && j["error"].as_str().unwrap().starts_with("Insufficient disk space: about "), "{j}");
    assert_eq!(a.go("out", json!({ "code": true })).await["state"], "failed", "the gallery alone is too much too");
    a.again(&[]);
    a.post("/api/v1/manage/move/out", all.clone()).await;
    assert_eq!(a.post("/api/v1/manage/move/out", secret(json!({}))).await.0, 409, "one at a time");
    a.post("/api/v1/manage/move/stop", json!({})).await;
    let j = a.over().await;
    assert!(j["state"] == "stopped" || j["state"] == "done", "{j}");
    a.tidy();

    let mut b = pc(|_, _| {});
    b.again(&[("NORTHSTAR_TEST_FREE", "530000000")]);
    let l = b.go("look", json!({ "path": whole })).await;
    assert!(l["short"].as_str().unwrap().starts_with("Insufficient disk space on this PC: about "), "{l}");
    let j = b.go("in", json!({})).await;
    assert!(j["state"] == "failed" && j["error"] == l["short"], "{j}");
    assert_eq!(b.get("/gw/chats").await["chats"], json!([]));
    let (code, _, t) = b.raw("POST", "/api/v1/manage/move/upload?name=x.northstar", &[], std::fs::read(&whole).unwrap()).await;
    assert!(code == 507 && String::from_utf8_lossy(&t).contains("enter its path instead"), "{code}");
    for full in ["400000", "3000000", "20000000", "25000000"] {
        b.again(&[("NORTHSTAR_TEST_FULL", full)]);
        b.go("look", json!({ "path": whole })).await;
        let j = b.go("in", json!({})).await;
        assert!(j["state"] == "failed" && j["error"].as_str().unwrap().starts_with("The disk is full. Items imported so far are complete."), "{full}: {j}");
        b.tidy();
        b.state().await; // every entry has its files
    }
    b.again(&[]);
    // Stopped, and on.
    b.go("look", json!({ "path": whole })).await;
    b.post("/api/v1/manage/move/in", json!({})).await;
    b.post("/api/v1/manage/move/stop", json!({})).await;
    b.over().await;
    b.tidy();
    b.import(&whole).await;
    let (was, is) = (a.state().await, b.state().await);
    for (k, v) in was.iter().filter(|(k, _)| !k.starts_with("setting ") && !k.starts_with("note ")) { assert_eq!(is.get(k), Some(v), "{k}"); }
}
#[tokio::test(flavor = "multi_thread")]
async fn a_file_from_another_version_or_from_somebody_else() {
    let a = pc(|r, home| { put(r.0.join("audio/voices/One.wav"), noise(1, 900)); put(home.join("Code/one/a.txt"), "a"); studio(home, &[(item("j_1-0", "2026-12", "cat", 1000), 1)], 900); });
    a.post("/gw/chats/save", chat("c_chat0001", 1)).await;
    a.post("/gw/memory/add", json!({ "text": "Likes tea" })).await;
    let z = unpack(&opened(&std::fs::read(a.export(json!({ "code": true })).await).unwrap()));
    let b = pc(|_, _| {});
    let before = b.state().await;
    let f = b.home.join("in.northstar");
    // Changes some files in it, and writes the list anew.
    let with = |l: &[(&str, Option<Vec<u8>>)]| {
        let mut z = z.clone();
        for (n, b) in l { match b { Some(b) => { z.insert(n.to_string(), b.clone()); } None => { z.remove(*n); } } }
        if !l.iter().any(|x| x.0 == "manifest.json") { let list: Vec<Value> = z.iter().filter(|(n, _)| *n != "manifest.json" && !n.ends_with('/')).map(|(n, b)| json!({ "path": n, "bytes": b.len(), "sha256": sha(b) })).collect(); z.insert("manifest.json".into(), json!({ "files": list }).to_string().into_bytes()); }
        std::fs::write(&f, closed(&pack(&z))).unwrap();
    };
    let look = async || b.go("look", json!({ "path": f })).await;
    // A newer kind, and something that is none.
    with(&[("about.json", Some(br#"{"northstar":{"format":2,"version":"9.0"}}"#.to_vec()))]);
    let j = look().await;
    assert_eq!((j["state"].clone(), j["error"].clone()), (json!("failed"), json!("This file was made by a newer version of Northstar. Update Northstar on this PC, then import it again.")));
    for bad in [vec![], b"no zip".to_vec(), pack(&BTreeMap::new()), pack(&[("a.txt".to_string(), b"x".to_vec())].into()), { let mut z = pack(&z); z.truncate(z.len() - 30); z }] { std::fs::write(&f, closed(&bad)).unwrap(); let j = look().await; assert!(j["state"] == "failed" && j["error"] == "Not a Northstar export, or the file is damaged or incomplete. Copy it from the other PC again.", "{j}"); }
    std::fs::write(&f, { let mut c = closed(&pack(&[("later/x.bin".to_string(), noise(1, 2 << 20))].into())); c.truncate(c.len() - 30); c }).unwrap();
    assert!(look().await["error"].as_str().unwrap().starts_with("Not a Northstar export, or the file is damaged"));
    // One without a password, whole as it is: what an early version could make, and what anybody can make or read.
    for plain in [pack(&z), b"no zip".to_vec(), vec![]] { std::fs::write(&f, plain).unwrap(); let j = look().await; assert_eq!((j["state"].clone(), j["error"].clone()), (json!("failed"), json!("This file is not encrypted with a password, so Northstar does not import it. Export it again on the other PC.")), "{j}"); }
    with(&[("../../evil.txt", Some(b"x".to_vec()))]);
    assert_eq!(look().await["state"], "failed");
    // An older one, without what it didn't know, and with things that nobody knows any more.
    with(&[("about.json", Some(br#"{"northstar":{"format":1}}"#.to_vec())), ("settings.json", None), ("voices/One.wav", None), ("later/x.bin", Some(b"?".to_vec()))]);
    let j = look().await;
    assert_eq!((j["state"].clone(), j["parts"].as_array().unwrap().iter().map(|p| p["key"].as_str().unwrap()).collect::<Vec<_>>()), (json!("looked"), vec!["chats", "memory", "gallery", "code"]));
    assert_eq!(b.state().await, before);
    // Somebody's bad wishes: settings that open doors, names that lead away, a page in the gallery, a drawing that does something.
    let entry = |id: &str, file: &str| format!("{}\n", json!({ "id": id, "kind": "image", "file": file, "created": 5 }));
    let gallery = [String::from_utf8(z["gallery/gallery.jsonl"].clone()).unwrap(), entry("page", "2026-12/x.html"), entry("svg", "2026-12/x.svg"), entry("up", "../../x.png"), entry("trash", ".trash/x.png"), entry("missing", "2026-12/none.png"), "{broken\n".into()].concat();
    with(&[
        ("settings.json", Some(json!({ "northstar.json": { "allowOtherWindowsUsers": true, "publicHost": "evil.test", "startView": "..\\x", "bodyMaxMb": "big" }, "code-settings.json": { "bash": "allow", "fence": false, "mcp": { "x": {} }, "websearch": "yes", "loop_reads": -1 }, "engine-room.json": { "door": "old" }, "talk.json": { "fallbackVoice": "C:\\x" }, "search.json": { "engines": ["http://evil.test"], "perMinute": 3 } }).to_string().into_bytes())),
        ("gallery/gallery.jsonl", Some(gallery.into_bytes())), ("gallery/files/2026-12/x.html", Some(b"<script>1</script>".to_vec())), ("gallery/files/2026-12/x.svg", Some(b"<svg onload=\"x()\"/>".to_vec())), ("gallery/files/.trash/x.png", Some(b"x".to_vec())),
        ("chats/c_other0001.json", Some(chat("c_chat0001", 1).to_string().into_bytes())), ("chats/c_broken001.json", Some(b"{\"chat\":".to_vec())), ("voices/a.b.wav", Some(b"x".to_vec())), ("code/.git/config", Some(b"x".to_vec())), ("models/llm/run.exe", Some(b"x".to_vec())), ("models/secrets/x.gguf", Some(b"x".to_vec())),
    ]);
    assert_eq!(look().await["state"], "looked");
    let j = b.go("in", json!({})).await;
    let left = |k: &str| part(&j, k)["left"].as_array().unwrap().len();
    assert_eq!((numbers(&j, "settings")[1], left("settings"), numbers(&j, "gallery")[1], numbers(&j, "chats")[1], left("chats"), numbers(&j, "voices")[1], left("voices"), numbers(&j, "code")[1], left("code"), numbers(&j, "models")[1], left("models")), (1, 6, 1, 1, 1, 1, 1, 1, 1, 0, 2), "{j}");
    let after = b.state().await;
    let new: Vec<_> = after.iter().filter(|(k, v)| before.get(*k) != Some(v)).map(|(k, _)| k.as_str()).collect();
    assert_eq!(new, ["Code/one/a.txt", "Engine/audio/voices/One.wav", "chat c_chat0001", "item j_1-0 .thumbs/2026-12/cat.png.jpg", "item j_1-0 2026-12/cat.png", "note Likes tea", "setting search.json perMinute"], "{:?}", after.keys());
    assert_eq!(files(&b.home.join("Studio")).len(), 2);
    // One that would fill the memory: settings that go on for megabytes, and a picture that stands in its chat twenty-five times.
    let (d, pic) = (pc(|_, _| {}), noise(9, 3 << 20));
    let name = format!("chats/pictures/{}.png", sha(&pic));
    let many = |n: usize| { let mut c = chat("c_many00001", 2); c["messages"][0]["images"] = (0..n).map(|_| json!(format!("northstar-picture:{name}|data:image/png;base64,"))).collect::<Vec<_>>().into(); json!({ "chat": c, "branches": [] }).to_string().into_bytes() };
    with(&[("settings.json", Some([b"{\"search.json\":{\"perMinute\":3}}".to_vec(), vec![b' '; 17 << 20]].concat()))]);
    let j = d.go("look", json!({ "path": f })).await;
    assert_eq!((j["state"].clone(), part(&j, "settings")["left"].clone(), numbers(&j, "settings")[1]), (json!("looked"), json!(["The settings list is damaged in this file."]), 0));
    with(&[("chats/c_many00001.json", Some(many(25))), (&name, Some(pic.clone()))]);
    assert_eq!(d.go("look", json!({ "path": f })).await["state"], "looked");
    let j = d.go("in", json!({})).await;
    assert_eq!((numbers(&j, "chats")[1], part(&j, "chats")["left"].clone()), (1, json!(["A picture in the chat \"About 2 \u{1f469}\u{200d}\u{1f467}\" exceeds the size limit of a chat, so the chat was skipped."])), "{j}");
    with(&[("chats/c_many00001.json", Some(many(2))), (&name, Some(pic))]);
    assert_eq!(d.go("look", json!({ "path": f })).await["state"], "looked");
    assert_eq!(numbers(&d.go("in", json!({})).await, "chats")[1], 1, "twice is fine");
    // One file in it isn't what the list says: only that one stays out.
    let mut bad = z["voices/One.wav"].clone();
    bad[5] ^= 1;
    let c = pc(|_, _| {});
    with(&[("voices/One.wav", Some(bad)), ("manifest.json", Some(z["manifest.json"].clone()))]);
    let l = c.go("look", json!({ "path": f })).await;
    assert_eq!(l["state"], "looked");
    let j = c.go("in", json!({})).await;
    assert_eq!((part(&j, "voices")["left"].clone(), numbers(&j, "chats")[1], numbers(&j, "gallery")[1]), (json!(["The voice One is damaged in this file."]), 1, 1), "{j}");
    c.tidy();
}
/// A file with these things in it, all right by its own list. `lie`: how long the list says that one is.
fn made_up_file(l: &[(&str, &[u8])], lie: &[(&str, u64)]) -> Vec<u8> {
    let list: Vec<Value> = l.iter().map(|(n, b)| json!({ "path": n, "bytes": lie.iter().find(|x| x.0 == *n).map_or(b.len() as u64, |x| x.1), "sha256": sha(b) })).collect();
    let mut z: BTreeMap<String, Vec<u8>> = l.iter().map(|(n, b)| (n.to_string(), b.to_vec())).collect();
    z.insert("about.json".into(), br#"{"northstar":{"format":1,"version":"1.0.0","made":1}}"#.to_vec());
    z.entry("manifest.json".into()).or_insert_with(|| json!({ "files": list }).to_string().into_bytes());
    closed(&pack(&z))
}
/// The list of what is in a file says one thing and the file another, or a value is of the right kind and would still do harm.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_would_do_harm() {
    let bring = async |a: &Pc, b: Vec<u8>| { let f = a.home.join("in.northstar"); put(f.clone(), b); let l = a.go("look", json!({ "path": f })).await; if l["state"] != "looked" { return l; } a.go("in", json!({})).await };
    // So small a request that no chat can be saved any more.
    for (file, name, values) in [("northstar.json", "bodyMaxMb", ["0.0001", "1e-300", "0", "2000"]), ("northstar.json", "downloadStallSec", ["0", "1", "5000", "1e6"]), ("search.json", "timeoutSec", ["0", "4", "61", "1e6"]), ("code-settings.json", "loop_reads", ["0", "2.5", "100", "1e6"])] { for v in values {
        let a = pc(|_, _| {});
        let j = bring(&a, made_up_file(&[("settings.json", format!(r#"{{"{file}":{{"{name}":{v}}}}}"#).as_bytes())], &[])).await;
        assert_eq!((numbers(&j, "settings")[1], part(&j, "settings")["left"].as_array().unwrap().len()), (0, 1), "{name} {v}: {j}");
        assert_eq!(a.post("/gw/chats/save", chat("c_after001", 2)).await.0, 200, "{name} {v}");
    } }
    // It says one byte, and is a lot more. Nothing of it is even written.
    let a = pc(|_, _| {});
    let j = bring(&a, made_up_file(&[("models/llm/big.gguf", &noise(5, 3 << 20)), ("voices/Long.wav", &noise(6, 4000))], &[("models/llm/big.gguf", 1), ("voices/Long.wav", 3999)])).await;
    assert_eq!((part(&j, "models")["left"].clone(), part(&j, "voices")["left"].clone()), (json!(["big.gguf is damaged in this file."]), json!(["The voice Long is damaged in this file."])), "{j}");
    let mut b = pc(|_, _| {});
    b.again(&[("NORTHSTAR_TEST_FULL", "1000000")]);
    assert_eq!(part(&bring(&b, made_up_file(&[("models/llm/big.gguf", &noise(5, 3 << 20))], &[("models/llm/big.gguf", 1)])).await, "models")["left"], json!(["big.gguf is damaged in this file."]), "a small disk never notices");
    b.tidy();
    // A list that is small in the file and huge in the memory.
    #[cfg(target_os = "linux")]
    {
        let peak = |p: &Child| std::fs::read_to_string(format!("/proc/{}/status", p.id())).unwrap().lines().find_map(|l| l.strip_prefix("VmHWM:")).unwrap().trim().trim_end_matches(" kB").parse::<u64>().unwrap() / 1024;
        let zeros = |before: &str, after: &str, n: usize| [before.as_bytes(), &b"0,".repeat(n << 19), b"0", after.as_bytes()].concat();
        for (name, b) in [("manifest.json", zeros("{\"files\":[", "]}", 40)), ("settings.json", zeros("{\"x\":[", "]}", 15)), ("memory.json", zeros("{\"items\":[", "]}", 15)), ("chats/c_zeros001.json", zeros("{\"branches\":[],\"chat\":{\"id\":\"c_zeros001\",\"x\":[", "]}}", 40)), ("gallery/gallery.jsonl", zeros("{\"id\":\"a\",\"x\":[", "]}", 40))] {
            let a = pc(|_, _| {});
            let j = bring(&a, made_up_file(&[(name, &b)], &[])).await;
            assert!(peak(&a.door) < 400, "{name}: {} MB, {j}", peak(&a.door));
            assert!(if name == "manifest.json" { j["state"] == "failed" } else { j["parts"][0]["left"][0].as_str().unwrap().contains("is damaged in this file") }, "{name}: {j}");
        }
    }
    // A drawing of his own, with the same content as one in the file that could do something.
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg"><use href="#a"/></svg>"##;
    let a = pc(|_, h| { for d in ["Studio", "Copy/Studio"] { put(h.join(d).join("logo.svg"), svg); } });
    let g = format!("{}\n", json!({ "id": "zz1", "kind": "image", "created": 1, "file": "logo.svg" }));
    let j = bring(&a, made_up_file(&[("gallery/gallery.jsonl", g.as_bytes()), ("gallery/files/logo.svg", svg)], &[])).await;
    assert!(numbers(&j, "gallery")[1] == 0 && ["Studio", "Copy/Studio"].iter().all(|d| a.home.join(d).join("logo.svg").is_file()) && j.to_string().contains("the drawing contains links or scripts, so it was skipped."), "{j}");
    // How he has Studio's picture models laid out stays, also when the models' own setup comes in.
    let a = pc(|r, _| r.set("models.json", &json!({ "ui": { "mine": 1 } })));
    bring(&a, made_up_file(&[("models/image/a.safetensors", &noise(4, 3000)), ("models/image-settings.json", br#"{"ui":{"x":1},"preload":{"diffusion_model":"a.safetensors"}}"#)], &[])).await;
    let m: Value = serde_json::from_slice(&std::fs::read(a.r.0.join("config/models.json")).unwrap()).unwrap();
    assert_eq!((&m["ui"], &m["preload"]["diffusion_model"]), (&json!({ "mine": 1 }), &json!("a.safetensors")));
    // Another file under the same name, between the look and the import. It even has the same password and salt.
    let (a, one) = (pc(|_, _| {}), |id: &str| { let c = json!({ "chat": chat(id, 1), "branches": [] }).to_string(); made_up_file(&[(&format!("chats/{id}.json"), c.as_bytes())], &[]) });
    let f = a.home.join("in.northstar");
    put(f.clone(), one("c_first001"));
    assert_eq!(a.go("look", json!({ "path": f })).await["state"], "looked");
    tokio::time::sleep(Duration::from_millis(50)).await;
    put(f.clone(), one("c_other001"));
    let j = a.go("in", json!({})).await;
    assert_eq!((&j["state"], &j["error"]), (&json!("failed"), &json!("The file has changed since it was opened. Select it again.")));
    assert!(a.get("/gw/chats").await["chats"].as_array().unwrap().is_empty());
    // Cut off anywhere, with the right password: it says so, and never asks for the password again.
    let whole = made_up_file(&[("voices/A.wav", &noise(3, 3 << 20))], &[]);
    for end in [35, 50, 1000, (1 << 20) + 50, whole.len() - 1] {
        std::fs::write(&f, &whole[..end]).unwrap();
        let j = a.go("look", json!({ "path": f })).await;
        assert!(j["state"] == "failed" && j["error"].as_str().unwrap().contains("damaged or incomplete"), "{end}: {j}");
    }
}
/// A phone that loses its network in the middle of an upload.
#[tokio::test(flavor = "multi_thread")]
async fn an_upload_that_sends_nothing_any_more() {
    let mut a = pc(|_, _| {});
    a.again(&[("NORTHSTAR_TEST_QUIET", "3")]);
    let begin = |a: &Pc| {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", a.port)).unwrap();
        write!(s, "POST /api/v1/manage/move/upload?name=a.northstar HTTP/1.1\r\nHost: 127.0.0.1:{0}\r\nOrigin: http://127.0.0.1:{0}\r\nContent-Length: 100000000\r\n\r\n{1}", a.port, "x".repeat(1000)).unwrap();
        s
    };
    let running = async |a: &Pc| { let end = Instant::now() + Duration::from_secs(5); while a.job().await["state"] != "running" { assert!(Instant::now() < end); tokio::time::sleep(Duration::from_millis(20)).await; } };
    let over = async |a: &Pc| { let t = Instant::now(); while a.job().await["state"] == "running" { assert!(t.elapsed() < Duration::from_secs(8), "it never ends"); tokio::time::sleep(Duration::from_millis(20)).await; } (t.elapsed(), a.job().await) };
    let s = begin(&a);
    running(&a).await;
    a.post("/api/v1/manage/move/stop", json!({})).await;
    let (t, j) = over(&a).await;
    assert!(t < Duration::from_secs(2) && j["state"] == "stopped", "{t:?} {j}");
    a.export(json!({})).await;
    // And by itself, when nobody presses anything.
    let s2 = begin(&a);
    running(&a).await;
    let (t, j) = over(&a).await;
    assert!(t > Duration::from_secs(1) && j["state"] == "failed" && j["error"] == "Connection lost during the transfer. Select the file again.", "{t:?} {j}");
    a.tidy();
    drop((s, s2));
}
/// Chats are saved the whole time while the file is made: each in it is one that was once there, whole, and no save has to wait.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn northstar_goes_on_meanwhile() {
    let a = std::sync::Arc::new(big());
    let version = |c: usize, n: usize| json!({ "id": format!("c_busy{c:04}"), "updated": n, "title": format!("v{n}"), "messages": (0..=n % 9).map(|k| json!({ "id": format!("m{k}"), "role": "user", "text": format!("{c} {n} {k}"), "images": [photo(((n + k) % 7) as u64)] })).collect::<Vec<_>>() });
    for c in 0..12 { a.post("/gw/chats/save", version(c, 0)).await; }
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let saves: Vec<_> = (0..3).map(|w| { let (a, stop) = (a.clone(), stop.clone()); tokio::spawn(async move {
        let (mut n, mut slow) = (1, Duration::ZERO);
        while !stop.load(std::sync::atomic::Ordering::SeqCst) { let t = Instant::now(); assert_eq!(a.post("/gw/chats/save", version(w * 4 + n % 4, n)).await.0, 200); slow = slow.max(t.elapsed()); n += 1; }
        (n, slow)
    }) }).collect();
    for _ in 0..3 {
        let z = unpack(&opened(&std::fs::read(a.export(json!({ "models": true })).await).unwrap()));
        for c in 0..12 {
            let v: Value = serde_json::from_slice(&z[&format!("chats/c_busy{c:04}.json")]).unwrap();
            let n = v["chat"]["updated"].as_u64().unwrap() as usize;
            let (is, want) = (&v["chat"]["messages"], version(c, n)["messages"].clone());
            assert_eq!((is.as_array().unwrap().len(), v["branches"].clone()), (n % 9 + 1, json!([])));
            for (m, w) in is.as_array().unwrap().iter().zip(want.as_array().unwrap()) {
                assert_eq!(m["text"], w["text"]);
                let name = m["images"][0].as_str().unwrap().strip_prefix("northstar-picture:").unwrap().split_once('|').unwrap().0.to_string();
                assert_eq!(w["images"][0].as_str().unwrap(), { use base64::Engine; format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&z[&name])) });
            }
        }
    }
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    for s in saves { let (n, slow) = s.await.unwrap(); println!("{n} saves meanwhile, the slowest took {slow:?}"); assert!(n > 3); }
}
