//! What is big in a backup, with the real program: gallery, Code projects, voices, skills, models and engines on another drive, and back onto
//! a Northstar that has none of it. The small part (chats, memory, settings) alone: tests\manage_safe.rs.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
#[path = "manage_room/mod.rs"]
mod manage_room;
use manage_room::{Room, room_with};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::{Path, PathBuf}, time::{Duration, Instant}};

const FILES: &str = "Northstar backup files";
const PLANTED: &str = "PLANTED-PRIVATE";
const EXE: &str = std::env::consts::EXE_SUFFIX;
fn noise(n: u64, len: usize) -> Vec<u8> { let mut x = n.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1; (0..len).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x >> 24) as u8 }).collect() }
fn sha(b: &[u8]) -> String { use sha2::Digest; sha2::Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect() }
fn put(p: PathBuf, b: impl AsRef<[u8]>) { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, b).unwrap(); }
fn files(d: &Path) -> BTreeMap<String, Vec<u8>> {
    let (mut l, mut todo) = (BTreeMap::new(), vec![d.to_path_buf()]);
    while let Some(p) = todo.pop() { for e in std::fs::read_dir(&p).into_iter().flatten().flatten() { if e.file_type().unwrap().is_dir() { todo.push(e.path()); } else { l.insert(e.path().strip_prefix(d).unwrap().to_string_lossy().replace('\\', "/"), std::fs::read(e.path()).unwrap_or_default()); } } }
    l
}
/// On Windows a virus scanner may hold a folder for a moment.
fn gone(p: &Path) { for _ in 0..100 { if !p.exists() || std::fs::remove_dir_all(p).is_ok() { return; } std::thread::sleep(Duration::from_millis(30)); } std::fs::remove_dir_all(p).unwrap(); }
fn part<'a>(j: &'a Value, key: &str) -> &'a Value { static NONE: Value = Value::Null; j["parts"].as_array().unwrap().iter().find(|p| p["key"] == key).unwrap_or(&NONE) }
fn new(j: &Value, key: &str) -> [u64; 3] { let p = part(j, key); ["new", "here", "beside"].map(|k| p[k].as_u64().unwrap_or(0)) }
fn item(id: &str, name: &str, at: u64) -> Value { json!({ "id": id, "kind": "image", "file": format!("2026-12/{name}.png"), "thumb": format!(".thumbs/2026-12/{name}.png.jpg"), "prompt": format!("{PLANTED} a {name}"), "created": at }) }

struct Pc { m: Room, home: PathBuf, stick: PathBuf }
impl std::ops::Deref for Pc { type Target = Room; fn deref(&self) -> &Room { &self.m } }
/// A Northstar, and a drive beside it. `full`: with everything a person can have; else only what the install line brings.
async fn pc(full: bool) -> Pc {
    let m = room_with("new", |r| {
        let home = r.0.parent().unwrap();
        for d in ["models", "image-models", "audio", "llama.cpp", "sd", "tools"] { gone(&r.0.join(d)); }
        for f in ["chat-model.json", "code-model.json", "models.json"] { let _ = std::fs::remove_file(r.0.join("config").join(f)); }
        std::fs::create_dir_all(home.join("Code")).unwrap();
        if full { fill(&r.0, home); }
    }).await;
    let home = m.r.0.parent().unwrap().to_path_buf();
    let stick = home.join("Stick");
    std::fs::create_dir_all(&stick).unwrap();
    let mut p = Pc { m, home, stick };
    p.again(&[]);
    p
}
fn fill(root: &Path, home: &Path) {
    let mut l = String::new();
    for (i, name) in ["cat", "dog", "owl"].iter().enumerate() { let v = item(&format!("j_{i}-0"), name, 1000 + i as u64); put(home.join("Studio").join(v["file"].as_str().unwrap()), noise(i as u64 + 10, 1_500_000)); put(home.join("Studio").join(v["thumb"].as_str().unwrap()), noise(i as u64 + 20, 900)); l.push_str(&format!("{v}\n")); }
    put(home.join("Copy/Studio/gallery.jsonl"), l);
    put(home.join("Code/my game/src/main.js"), format!("// {PLANTED}"));
    put(home.join("Code/my game/.env"), format!("KEY={PLANTED}"));
    std::fs::create_dir_all(home.join("Code/my game/empty")).unwrap();
    put(home.join("Code/my game/node_modules/x/index.js"), "made again");
    put(home.join("Code/second/a.txt"), "a");
    put(root.join("audio/voices/My voice.wav"), [PLANTED.as_bytes(), &noise(1, 50_000)].concat());
    put(root.join("config/skills/my-skill/SKILL.md"), format!("{PLANTED} do it like this"));
    // Chat's models (one in two parts), an image model with how Studio uses it, and the ones that lie in their engines' folders.
    for (f, b) in [("models/big.gguf", noise(5, 7_000_000)), ("models/deep/two-00001-of-00002.gguf", noise(6, 30_000)), ("models/deep/two-00002-of-00002.gguf", noise(7, 20_000)), ("image-models/fast.gguf", noise(8, 40_000)), ("audio/voice/models/en/v.safetensors", noise(9, 9000)), ("audio/voice/models/en/v.safetensors.done", vec![]), ("audio/ace-step/checkpoints/dit/m.safetensors", noise(3, 9000)), ("clip/hf/hub/w.bin", noise(4, 9000))] { put(root.join(f), b); }
    for f in ["models/big.gguf", "models/deep/two-00001-of-00002.gguf", "models/deep/two-00002-of-00002.gguf", "image-models/fast.gguf"] { put(root.join(format!("{f}.done")), ""); }
    put(root.join("config/models.json"), json!({ "profiles": { "fast": { "label": "Fast", "models": { "diffusion_model": "fast.gguf" } } } }).to_string());
    // Engines: made up, and what they keep of a person's work beside their program.
    for (f, b) in [(format!("llama.cpp/llama-server{EXE}"), "an engine"), ("llama.cpp/lib/a.dll".into(), "its library"), (format!("sd/sd-server{EXE}"), "another"), ("audio/voice/.venv/pyvenv.cfg".into(), "home = here"), ("audio/voice/.venv/Lib/a.py".into(), "x"), ("audio/voice/.venv/Lib/__pycache__/a.pyc".into(), "made again"), ("audio/stt/m.onnx".into(), "hears"), ("audio/ace-step/.venv/pyvenv.cfg".into(), "home"), ("audio/ace-step/acestep/a.py".into(), "x"), ("clip/.venv/pyvenv.cfg".into(), "home"), ("clip/home/config.json".into(), "{}"), ("tools/python/cpython/python.exe".into(), "python"), ("tools/ffmpeg/bin/ffmpeg".into(), "ffmpeg"), ("tools/uv/uv.exe".into(), "uv")] { put(root.join(f), b); }
    for f in ["clip/home/autoclip.db", "clip/home/media/a.mp4", "audio/ace-step/.cache/acestep/song.txt", "audio/ace-step/gradio_outputs/a.wav", "clip/home/work/x.log"] { put(root.join(f), PLANTED); }
}
const ALL: [&str; 6] = ["store", "gallery", "code", "voices", "models", "engines"];
fn everything() -> Value { json!({ "pick": ALL.iter().map(|k| (k.to_string(), json!(true))).collect::<serde_json::Map<_, _>>() }) }
impl Pc {
    fn again(&mut self, more: &[(&'static str, &str)]) {
        self.m.kill();
        self.m.env = vec![("NORTHSTAR_TEST_DRIVES", format!("Stick={}", self.stick.display()))];
        self.m.env.extend(more.iter().map(|(k, v)| (*k, v.to_string())));
        self.m.start();
    }
    fn root(&self) -> &Path { &self.m.r.0 }
    fn kept(&self) -> PathBuf { self.stick.join(FILES) }
    async fn code(&self) -> String {
        let (c, v) = self.post("safe/code", json!({})).await;
        assert_eq!(c, 200, "{v}");
        let code = v["code"].as_str().unwrap().to_string();
        assert_eq!(self.post("safe/confirm", json!({ "code": code })).await.0, 200);
        code
    }
    async fn pick(&self, v: Value) { let (c, a) = self.post("safe/pick", v).await; assert_eq!(c, 200, "{a}"); }
    async fn over(&self) -> Value {
        let end = Instant::now() + Duration::from_secs(90);
        loop { let j = self.get("safe").await.1["job"].clone(); if j["state"] != "running" { return j; } assert!(Instant::now() < end, "it never ends: {j}"); tokio::time::sleep(Duration::from_millis(15)).await; }
    }
    async fn backup(&self) -> Value { let (c, v) = self.post("safe/copy", json!({ "to": self.stick })).await; assert_eq!(c, 200, "{v}"); self.over().await }
    async fn good(&self) -> Value { let j = self.backup().await; assert_eq!(j["state"], "done", "{j}\n{}", self.log()); j }
    fn log(&self) -> String { std::fs::read_to_string(self.root().join("logs/front-door.log")).unwrap_or_default() }
    async fn look(&self, p: &Path, code: &str) -> Value { let (c, v) = self.post("safe/look", json!({ "path": p, "code": code })).await; assert_eq!(c, 200, "{v}"); let j = self.over().await; assert_eq!(j["state"], "looked", "{j}\n{}", self.log()); j }
    async fn back(&self, skip: &[&str]) -> Value { assert_eq!(self.post("safe/back", json!({ "skip": skip })).await.0, 200); let j = self.over().await; assert_eq!(j["state"], "done", "{j}\n{}", self.log()); j }
    async fn contents(&self) -> Value { let v = self.until("safe", |v| v["contents"]["counting"] == false).await; v["contents"].clone() }
    /// The newest dated folder of the small part.
    fn dated(&self) -> PathBuf { let mut l: Vec<PathBuf> = std::fs::read_dir(&self.stick).unwrap().flatten().map(|e| e.path()).filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("Northstar backup 2")).collect(); l.sort(); l.pop().unwrap() }
    async fn gallery(&self) -> Vec<String> { self.ask_as(&[], "GET", "/gw/gallery", Value::Null).await.1["items"].as_array().unwrap().iter().map(|i| i["file"].as_str().unwrap().to_string()).collect() }
    /// What a person can have, apart from what Northstar writes for itself.
    fn mine(&self) -> BTreeMap<String, String> {
        ["Studio", "Code", "Engine/models", "Engine/image-models", "Engine/audio", "Engine/clip", "Engine/llama.cpp", "Engine/sd", "Engine/tools", "Engine/config/skills"].iter().flat_map(|d| files(&self.home.join(d)).into_iter().map(move |(n, b)| (format!("{d}/{n}"), sha(&b)))).filter(|(n, _)| !["node_modules", "__pycache__", "gallery.jsonl", "clip/home/autoclip", "clip/home/media", "clip/home/work", "ace-step/.cache", "gradio_outputs"].iter().any(|x| n.contains(x))).collect()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn everything_comes_back_after_the_drive_has_failed() {
    let mut a = pc(true).await;
    a.ask_as(&[], "POST", "/gw/chats/save", json!({ "id": "c_chat0001", "title": PLANTED, "created": 1, "updated": 2, "messages": [{ "id": "u1", "role": "user", "text": "Hello" }] })).await;
    let c = a.contents().await;
    assert_eq!(c["kinds"].as_array().unwrap().iter().map(|k| (k["key"].as_str().unwrap(), k["n"].as_u64().unwrap())).collect::<Vec<_>>(), [("store", 1), ("gallery", 3), ("code", 2), ("voices", 2), ("models", 6), ("engines", 5)], "{c}");
    assert_eq!(c["pick"], json!({ "store": true, "gallery": true, "code": true, "voices": true, "models": false, "engines": false }), "what can't be had again is picked at first");
    let bytes = |k: &str| c["kinds"].as_array().unwrap().iter().find(|x| x["key"] == k).unwrap()["bytes"].as_u64().unwrap();
    assert!(bytes("models") == 7_000_000 + 50_000 + 40_000 + 27_000 && bytes("gallery") == 3 * 1_500_900, "{c}");
    let code = a.code().await;
    a.pick(everything()).await;
    let was = a.mine();
    let j = a.good().await;
    assert_eq!((j["left"].clone(), j["files"]["kinds"]["models"]["n"].clone(), j["files"]["kinds"]["engines"]["n"].clone()), (json!([]), json!(6), json!(5)), "{j}");
    assert_eq!(a.mine(), was, "a backup changes nothing here");

    // Models and engines as they are, with a list that sha256sum reads. Nothing of the person in readable text, in no name either.
    let f = files(&a.kept());
    assert!(f["Models/llm/big.gguf"] == noise(5, 7_000_000) && f["Models/image/fast.gguf"] == noise(8, 40_000) && f["Engines/llama.cpp/lib/a.dll"] == b"its library" && f["Models/voice/en/v.safetensors"] == noise(9, 9000));
    for d in ["Models", "Engines"] {
        let l = String::from_utf8(f[&format!("{d}/checksums.sha256")].clone()).unwrap();
        let named: BTreeMap<&str, &str> = l.lines().map(|l| l.split_once(" *").unwrap()).map(|(s, n)| (n, s)).collect();
        let there: Vec<_> = f.iter().filter_map(|(n, b)| Some((n.strip_prefix(&format!("{d}/"))?, b))).filter(|(n, _)| !["checksums.sha256", "files.json"].contains(n)).collect();
        assert!(named.len() == there.len() && there.iter().all(|(n, b)| named[n] == sha(b)), "{d}: {l}");
    }
    for (n, b) in files(&a.stick) { for bad in [PLANTED, "my game", "My voice", "my-skill", "cat.png", "__pycache__"] { assert!(!n.contains(bad) && !b.windows(bad.len()).any(|w| w == bad.as_bytes()), "{bad} is in {n}"); } }
    assert!(String::from_utf8_lossy(&f["READ ME.txt"]).contains("can be used without Northstar"));

    // The drive of the PC has failed: all of it is gone, and Northstar is there anew, in the same place, with nothing in it.
    a.m.kill();
    for d in ["Studio", "Code", "Copy", "Engine/models", "Engine/image-models", "Engine/audio", "Engine/clip", "Engine/llama.cpp", "Engine/sd", "Engine/tools", "Engine/config/skills", "Engine/manage"] { gone(&a.home.join(d)); }
    let _ = std::fs::remove_file(a.root().join("config/models.json"));
    for d in ["Copy/Chats", "Copy/Studio", "Studio/.trash", "Code"] { std::fs::create_dir_all(a.home.join(d)).unwrap(); }
    a.again(&[]);
    assert!(a.mine().is_empty() && a.gallery().await.is_empty());
    let j = a.look(&a.dated(), &code).await;
    assert_eq!(["chats", "gallery", "code", "voices", "skills", "models", "engines"].map(|k| new(&j, k)), [[1, 0, 0], [3, 0, 0], [2, 0, 0], [1, 0, 0], [1, 0, 0], [7, 0, 0], [5, 0, 0]], "{j}");
    assert!(a.mine().is_empty(), "a look changes nothing");
    let j = a.back(&[]).await;
    assert!(j["parts"].as_array().unwrap().iter().all(|p| p["left"] == json!([])), "{j}");
    assert_eq!(a.mine(), was, "every file is back, in its place");
    assert!(a.home.join("Code/my game/empty").is_dir() && a.gallery().await.len() == 3);
    assert_eq!(serde_json::from_slice::<Value>(&std::fs::read(a.root().join("config/models.json")).unwrap()).unwrap()["profiles"]["fast"]["models"]["diffusion_model"], "fast.gguf", "Studio knows how to use its model");
    // Once more: nothing is new.
    let j = a.look(&a.dated(), &code).await;
    assert_eq!(j["news"], false, "{j}");
}
/// The way back to a model when nothing else is left: another PC, another folder, another kind of card.
#[tokio::test(flavor = "multi_thread")]
async fn a_model_comes_back_on_another_pc_and_without_northstar() {
    let a = pc(true).await;
    let code = a.code().await;
    a.pick(json!({ "pick": { "models": ["llm/big.gguf", "image/fast.gguf"], "engines": ["llm", "voice"] } })).await;
    let j = a.good().await;
    assert!(j["path"].is_null() && !a.stick.read_dir().unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with("Northstar backup 2")), "no chats were picked, so there is no dated folder: {j}");
    let f = files(&a.kept());
    assert!(f.contains_key("Models/llm/big.gguf") && !f.keys().any(|n| n.contains("two-0") || n.contains("ace-step") || n.starts_with("Engines/sd/")) && f.contains_key("Engines/tools/python/cpython/python.exe"), "only what was picked, with the tools that Voice needs: {:?}", f.keys());
    let b = pc(false).await;
    // By hand, as the READ ME says: the file is the model.
    put(b.root().join("models/by-hand.gguf"), std::fs::read(a.kept().join("Models/llm/big.gguf")).unwrap());
    assert_eq!(sha(&std::fs::read(b.root().join("models/by-hand.gguf")).unwrap()), sha(&noise(5, 7_000_000)));
    let j = b.look(&a.kept(), &code).await;
    assert_eq!((new(&j, "models"), new(&j, "engines"), part(&j, "engines")["left"].clone()), ([2, 0, 0], [1, 0, 0], json!(["Voice: built for another PC or folder. Install it in Features."])), "{j}");
    b.back(&[]).await;
    assert!(std::fs::read(b.root().join("models/big.gguf")).unwrap() == noise(5, 7_000_000) && b.root().join("models/big.gguf.done").is_file() && std::fs::read(b.root().join(format!("llama.cpp/llama-server{EXE}"))).unwrap() == b"an engine" && !b.root().join("audio/voice/.venv").exists());
}
#[tokio::test(flavor = "multi_thread")]
async fn the_second_time_only_what_is_new() {
    let a = pc(true).await;
    let code = a.code().await;
    a.pick(everything()).await;
    a.good().await;
    let when = |n: &str| std::fs::metadata(a.kept().join(n)).unwrap().modified().unwrap();
    let first = files(&a.kept());
    let sealed = |f: &BTreeMap<String, Vec<u8>>| f.keys().filter(|n| n.starts_with("Personal/") && n.split('/').nth(1).unwrap().len() == 2).cloned().collect::<Vec<_>>();
    let j = a.good().await;
    assert_eq!(j["files"]["new"], 0, "{j}");
    let second = files(&a.kept());
    assert_eq!((sealed(&second), second.keys().filter(|n| n.starts_with("Personal/list-")).count()), (sealed(&first), 1), "the older list goes, the files are the same ones");
    // One picture is deleted and one is new, a model is gone, a project has one file less and is changed, a whole project is gone.
    assert_eq!(a.ask_as(&[], "POST", "/gw/delete", json!({ "ids": ["j_0-0"] })).await.1["removed"], 1);
    std::fs::remove_file(a.root().join("models/big.gguf")).unwrap();
    std::fs::remove_file(a.home.join("Code/my game/.env")).unwrap();
    put(a.home.join("Code/my game/src/main.js"), "changed");
    gone(&a.home.join("Code/second"));
    let old = when("Models/image/fast.gguf");
    let j = a.good().await;
    assert_eq!(j["files"]["new"], 7, "only the changed file: {j}");
    assert_eq!(when("Models/image/fast.gguf"), old);
    assert!(a.kept().join("Models/llm/big.gguf").is_file(), "a model that is gone here is what the backup is for");
    let b = pc(false).await;
    let j = b.look(&a.kept(), &code).await;
    assert_eq!((new(&j, "gallery"), new(&j, "code"), new(&j, "models")), ([2, 0, 0], [2, 0, 0], [7, 0, 0]), "{j}");
    b.back(&["engines"]).await;
    assert!(!b.home.join("Code/my game/.env").exists() && std::fs::read(b.home.join("Code/my game/src/main.js")).unwrap() == b"changed" && b.home.join("Code/second/a.txt").is_file() && !b.root().join("llama.cpp").join(format!("llama-server{EXE}")).exists());
    // The folder with the gallery isn't there: that is a drive that failed, and no wish to lose the backup too.
    std::fs::rename(a.home.join("Studio"), a.home.join("Away")).unwrap();
    std::fs::create_dir_all(a.home.join("Studio")).unwrap();
    let j = a.good().await;
    assert_eq!(j["left"], json!(["Gallery: nothing found on this PC. The earlier backup was kept."]), "{j}");
    let c = pc(false).await;
    assert_eq!(new(&c.look(&a.kept(), &code).await, "gallery"), [2, 0, 0]);
}
#[tokio::test(flavor = "multi_thread")]
async fn what_does_not_fit_is_refused_before_anything_is_written() {
    let mut a = pc(true).await;
    a.code().await;
    a.pick(json!({ "pick": { "models": true } })).await;
    a.again(&[("NORTHSTAR_TEST_FREE", "24000000")]); // 20 MB always stay free
    let j = a.backup().await;
    assert!(j["state"] == "failed" && j["error"].as_str().unwrap().starts_with("Insufficient space on the destination drive: about 24 MB required, ") && j["error"].as_str().unwrap().ends_with("Reduce the selection or select another destination."), "{j}");
    assert!(files(&a.stick).is_empty(), "{:?}", files(&a.stick).keys());
    // A stick as it comes from the shop holds no file over 4 GB (here: 5 MB).
    a.again(&[("NORTHSTAR_TEST_LARGEST", "5000000")]);
    let j = a.backup().await;
    assert!(j["state"] == "failed" && j["error"].as_str().unwrap().contains("formatted with FAT32") && j["error"].as_str().unwrap().contains("big.gguf is 7 MB"), "{j}");
    assert!(files(&a.stick).is_empty());
    // The drive that Northstar is on.
    let (c, v) = a.post("safe/copy", json!({ "to": a.home })).await;
    assert_eq!((c, v), (400, json!({ "error": "Northstar's data is on this drive. A backup here would be lost together with it. Select another drive." })));
    let (c, v) = a.post("safe/place", json!({ "path": a.home })).await;
    assert_eq!(c, 400, "{v}");
    // What can be picked.
    for bad in [json!({ "pick": { "secrets": true } }), json!({ "pick": { "models": "all" } }), json!({ "pick": [] }), json!({})] { assert_eq!(a.post("safe/pick", bad.clone()).await.0, 400, "{bad}"); }
    a.pick(json!({ "pick": { "models": [], "code": ["second"] } })).await;
    assert_eq!(a.get("safe").await.1["contents"]["pick"], json!({ "store": false, "gallery": false, "code": ["second"], "voices": false, "models": false, "engines": false }));
    a.pick(json!({ "pick": {} })).await;
    let (c, v) = a.post("safe/copy", json!({ "to": a.stick })).await;
    assert_eq!((c, v["error"].as_str().unwrap()), (400, "Nothing is selected. Select the contents of the backup first."));
}
#[tokio::test(flavor = "multi_thread")]
async fn cut_off_it_goes_on_and_what_was_there_stays_good() {
    let mut a = pc(true).await;
    let code = a.code().await;
    a.pick(everything()).await;
    a.good().await;
    let was = files(&a.kept());
    let b = pc(false).await;
    for at in ["kept-begun", "kept-file", "kept-proof", "kept-listed", "kept-clearing"] {
        put(a.home.join("Code/second/a.txt"), format!("now {at}"));
        put(a.root().join("models/big.gguf"), noise(at.len() as u64, 7_000_000));
        a.again(&[("NORTHSTAR_TEST_DIE", at)]);
        let _ = a.post("safe/copy", json!({ "to": a.stick })).await;
        let end = Instant::now() + Duration::from_secs(60);
        while a.m.door.try_wait().unwrap().is_none() { assert!(Instant::now() < end, "{at}: it did not end"); tokio::time::sleep(Duration::from_millis(20)).await; }
        // Whatever was in the last whole one can still be had.
        let j = b.look(&a.kept(), &code).await;
        assert_eq!((new(&j, "gallery"), new(&j, "code"), new(&j, "models"), j["left"].clone()), ([3, 0, 0], [2, 0, 0], [7, 0, 0], json!([])), "{at}: {j}");
        b.post("safe/close", json!({})).await;
        a.again(&[]);
        a.good().await;
        let f = files(&a.kept());
        assert!(f["Models/llm/big.gguf"] == noise(at.len() as u64, 7_000_000) && !f.keys().any(|n| n.ends_with(".half")) && f.len() == was.len(), "{at}: {:?}", f.keys());
    }
    // By force at any moment of a big model, and on from there: the first megabytes are not written once more.
    put(a.root().join("models/huge.gguf"), noise(77, 60_000_000));
    let part = a.kept().join("Models/llm/huge.gguf.half");
    let _ = a.post("safe/copy", json!({ "to": a.stick })).await;
    let end = Instant::now() + Duration::from_secs(60);
    while std::fs::metadata(&part).map_or(0, |m| m.len()) < 5_000_000 { assert!(Instant::now() < end && !a.kept().join("Models/llm/huge.gguf").exists(), "too fast to be cut off"); }
    a.m.kill();
    let had = std::fs::metadata(&part).unwrap().len();
    a.again(&[("NORTHSTAR_TEST_FULL", &(60_000_000 - had + 1_000_000).to_string())]); // room only for the rest
    let j = a.backup().await;
    assert_eq!(j["state"], "done", "{had} were there: {j}");
    assert!(std::fs::read(a.kept().join("Models/llm/huge.gguf")).unwrap() == noise(77, 60_000_000));
}
#[tokio::test(flavor = "multi_thread")]
async fn a_damaged_or_changed_backup_brings_back_no_false_file() {
    let mut a = pc(true).await;
    let code = a.code().await;
    a.pick(everything()).await;
    a.again(&[("NORTHSTAR_TEST_SPOIL", "file")]);
    let j = a.backup().await;
    assert!(j["state"] == "failed" && j["details"].as_str().unwrap().contains("is not good"), "read again right after it was written: {j}");
    a.again(&[]);
    a.good().await;
    let k = a.kept();
    // One model is damaged, one was deleted there by hand, and one file of the person is damaged.
    let mut m = std::fs::read(k.join("Models/llm/big.gguf")).unwrap();
    m[3_000_000] ^= 1;
    std::fs::write(k.join("Models/llm/big.gguf"), m).unwrap();
    std::fs::remove_file(k.join("Models/image/fast.gguf")).unwrap();
    let big = files(&k).into_iter().filter(|(n, b)| n.starts_with("Personal/") && b.len() > 1_400_000).map(|x| x.0).next().unwrap();
    let mut p = std::fs::read(k.join(&big)).unwrap();
    p[1_200_000] ^= 1;
    std::fs::write(k.join(&big), p).unwrap();
    let b = pc(false).await;
    b.look(&k, &code).await;
    let j = b.back(&[]).await;
    assert_eq!((new(&j, "models")[0], part(&j, "models")["left"].clone(), new(&j, "gallery")[0], part(&j, "gallery")["left"].as_array().unwrap().len()), (5, json!(["big.gguf is damaged in this backup."]), 2, 1), "{j}");
    assert!(!b.root().join("models/big.gguf").exists());
    // Somebody has put another program into the engine, and its checksum into the list: none of them comes in.
    let c = pc(false).await;
    let evil = format!("Engines/llama.cpp/llama-server{EXE}");
    let l = std::fs::read_to_string(k.join("Engines/checksums.sha256")).unwrap();
    std::fs::write(k.join(&evil), "evil").unwrap();
    let j = c.look(&k, &code).await;
    assert_eq!(new(&j, "engines")[0], 2, "llama.cpp and sd: {j}");
    let j = c.back(&[]).await;
    assert!(part(&j, "engines")["left"].as_array().unwrap().iter().any(|t| t == "Chat is damaged in this backup. Install it in Features.") && !c.root().join("llama.cpp").exists() && c.root().join(format!("sd/sd-server{EXE}")).is_file(), "{j}");
    std::fs::write(k.join("Engines/checksums.sha256"), l.replace(&sha(b"an engine"), &sha(b"evil"))).unwrap();
    gone(&c.root().join("sd"));
    let j = c.look(&k, &code).await;
    assert_eq!((new(&j, "engines"), j["left"].clone()), ([0, 0, 0], json!(["Engines: the checksum list does not match this backup, so no engine is restored. Install them in Features."])), "{j}");
    // The next backup doesn't take that list for its own.
    a.good().await;
    assert_eq!(std::fs::read(k.join(&evil)).unwrap(), b"an engine");
    // Another code opens nothing of it, and a folder without a code isn't asked for models either.
    let other = c.code().await;
    let (s, v) = c.post("safe/look", json!({ "path": k, "code": other })).await;
    assert!(s == 403 && v["error"].as_str().unwrap().starts_with("This code does not open that backup."), "{v}");
}
/// What you have here stays as it is, also where a backup has another version of it.
#[tokio::test(flavor = "multi_thread")]
async fn nothing_here_is_ever_replaced() {
    let a = pc(true).await;
    let code = a.code().await;
    a.pick(everything()).await;
    a.good().await;
    let b = pc(false).await;
    put(b.home.join("Code/my game/src/main.js"), "mine");
    put(b.root().join("models/big.gguf"), "mine");
    put(b.root().join("audio/voices/My voice.wav"), "mine");
    put(b.root().join("config/skills/my-skill/SKILL.md"), "mine");
    put(b.root().join(format!("llama.cpp/llama-server{EXE}")), "mine");
    let was = b.mine();
    b.look(&a.kept(), &code).await;
    let j = b.back(&[]).await;
    let now = b.mine();
    for (n, s) in &was { assert_eq!(now.get(n), Some(s), "{n}"); }
    assert!(b.home.join("Code/my game-from-a-backup/src/main.js").is_file() && b.root().join("config/skills/my-skill-from-a-backup/SKILL.md").is_file() && b.root().join("audio/voices/My voice from a backup.wav").is_file(), "{j}");
    assert_eq!(new(&j, "engines"), [1, 1, 0], "{j}");
}
/// Files of one person never end up in the folder of another store on the same drive.
#[tokio::test(flavor = "multi_thread")]
async fn two_pcs_on_one_drive() {
    let a = pc(true).await;
    let mut b = pc(true).await;
    b.stick = a.stick.clone();
    b.again(&[]);
    let (x, y) = (a.code().await, b.code().await);
    for p in [&a, &b] { p.pick(json!({ "pick": { "code": true } })).await; p.good().await; }
    assert!(a.stick.join(format!("{FILES} (2)")).is_dir());
    let c = pc(false).await;
    assert_eq!(c.post("safe/look", json!({ "path": a.kept(), "code": y })).await.0, 403);
    c.look(&a.stick.join(format!("{FILES} (2)")), &y).await;
    c.look(&a.kept(), &x).await;
    // Deleting: only a folder with Northstar's mark, and only what Northstar has put there.
    put(a.kept().join("my own.txt"), "mine");
    assert_eq!(a.post("safe/drop", json!({ "path": a.kept() })).await.0, 200);
    assert_eq!(files(&a.kept()).into_keys().collect::<Vec<_>>(), ["my own.txt"]);
    assert_eq!(a.post("safe/drop", json!({ "path": a.home.join("Code") })).await.0, 404);
}

/* ---------------- the second check: N1 to N12 ---------------- */
fn dated(p: &Path) -> usize { std::fs::read_dir(p).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("Northstar backup 2")).count() }
fn tries(a: &Pc) -> usize { a.log().matches("backup, copy: ").count() }
/// Flips one bit in the middle of a file.
fn flip(p: &Path) { let mut b = std::fs::read(p).unwrap(); let m = b.len() / 2; b[m] ^= 1; std::fs::write(p, b).unwrap(); }
fn personal(k: &Path, more_than: usize) -> String { files(k).into_iter().filter(|(n, b)| n.starts_with("Personal/") && n.split('/').count() == 3 && !n.contains("backups") && b.len() > more_than).map(|x| x.0).next().unwrap() }
/// N1. A model that can't go onto the drive: one try, one small backup for each week, and nothing of the model there. It goes on by itself
/// once something has changed.
#[tokio::test(flavor = "multi_thread")]
async fn a_model_that_never_fits_is_tried_once() {
    for (env, says) in [(("NORTHSTAR_TEST_LARGEST", "5000000"), "formatted with FAT32"), (("NORTHSTAR_TEST_FREE", "26000000"), "Insufficient space on the destination drive")] {
        let mut a = pc(true).await;
        a.code().await;
        a.pick(json!({ "pick": { "store": true, "models": true } })).await;
        a.post("safe/auto", json!({ "on": true, "every": "week", "to": a.stick })).await;
        a.over().await;
        a.m.kill();
        gone(&a.stick); std::fs::create_dir_all(&a.stick).unwrap();
        let _ = std::fs::remove_file(a.root().join("manage/safe.json"));
        let day = ("NORTHSTAR_TEST_DAY", "12000"); // an hour: half a second, a week: 84 s
        a.again(&[env, day]);
        a.pick(json!({ "pick": { "store": true, "models": true } })).await;
        a.post("safe/auto", json!({ "on": true, "every": "week", "to": a.stick })).await;
        tokio::time::sleep(Duration::from_millis(3000)).await;
        assert_eq!(dated(&a.stick), 1, "{says}: one small backup in a week");
        assert!(!files(&a.stick).keys().any(|n| n.ends_with(".half") || n.ends_with(".gguf")), "{says}: nothing of it stays");
        let g = a.get("safe").await.1;
        assert!(g["last"]["half"]["why"].as_str().is_some_and(|w| w.contains(says)) && g["last"]["half"]["kinds"] == json!(["Models"]), "{says}: {}", g["last"]);
        assert!(g["auto"]["next"].as_i64().unwrap() > g["last"]["at"].as_i64().unwrap() + 6 * 12000, "{says}: {g}");
        // The same after a start.
        a.again(&[env, day]);
        tokio::time::sleep(Duration::from_millis(1500)).await;
        assert_eq!(dated(&a.stick), 1, "{says}: a start is no reason to try again");
        if env.0 == "NORTHSTAR_TEST_FREE" { a.again(&[day]); } else { a.pick(json!({ "pick": { "store": true, "models": ["image/fast.gguf"] } })).await; }
        let g = a.until("safe", |v| v["job"].is_null() && v["last"]["half"].is_null()).await;
        assert!(a.kept().join("Models/image/fast.gguf").is_file() && dated(&a.stick) == 1, "{says}: only what was missing: {g}");
    }
}
/// N1. What may pass by itself is tried again, later each time and at most once a day, and only the part that is missing.
#[tokio::test(flavor = "multi_thread")]
async fn what_may_pass_is_tried_later_each_time() {
    let mut a = pc(true).await;
    a.code().await;
    a.pick(json!({ "pick": { "store": true, "models": true } })).await;
    a.again(&[("NORTHSTAR_TEST_SPOIL", "file"), ("NORTHSTAR_TEST_DAY", "4800")]); // an hour: 200 ms
    a.post("safe/auto", json!({ "on": true, "every": "week", "to": a.stick })).await;
    tokio::time::sleep(Duration::from_millis(5000)).await;
    let n = tries(&a);
    assert!((3..=7).contains(&n), "after 1, 2, 4, 8, 16 and then every 24 hours: {n}");
    assert_eq!(dated(&a.stick), 1);
    a.again(&[("NORTHSTAR_TEST_DAY", "4800")]);
    a.until("safe", |v| v["job"].is_null() && v["last"]["half"].is_null()).await;
    assert!(a.kept().join("Models/llm/big.gguf").is_file() && dated(&a.stick) == 1);
}
/// N2. Damage on the drive is found by a later backup, and repaired from what is here. What can't be repaired is named.
#[tokio::test(flavor = "multi_thread")]
async fn damage_on_the_drive_is_found_and_repaired() {
    let mut a = pc(true).await;
    let code = a.code().await;
    a.pick(everything()).await;
    a.good().await;
    let k = a.kept();
    let was = files(&k);
    let (cat, old) = (personal(&k, 1_400_000), a.get("safe").await.1["last"]["checked"].as_i64());
    for f in [cat.as_str(), "Models/llm/big.gguf", "Models/image/fast.gguf", "Engines/llama.cpp/lib/a.dll"] { flip(&k.join(f)); }
    std::fs::remove_file(a.root().join("image-models/fast.gguf")).unwrap(); // this one can't be had again
    a.again(&[("NORTHSTAR_TEST_MONTH", "1")]);
    let j = a.good().await;
    let now = files(&k);
    assert!(now["Models/llm/big.gguf"] == was["Models/llm/big.gguf"] && now["Engines/llama.cpp/lib/a.dll"] == was["Engines/llama.cpp/lib/a.dll"], "repaired");
    assert_eq!(j["left"], json!(["fast.gguf is damaged in the backup and no longer on this PC."]), "{j}");
    let last = a.get("safe").await.1["last"].clone();
    assert!(old.is_some() && last["checked"].is_null(), "what is damaged was not verified: {last}");
    std::fs::remove_file(k.join("Models/image/fast.gguf")).unwrap();
    a.good().await;
    assert!(a.get("safe").await.1["last"]["checked"].as_i64() > old);
    let b = pc(false).await;
    assert_eq!(new(&b.look(&k, &code).await, "gallery"), [3, 0, 0]);
    assert_eq!(part(&b.back(&[]).await, "gallery")["left"], json!([]));
}
/// N3. One damaged list changes nothing. When both are, nothing is deleted, and it is said.
#[tokio::test(flavor = "multi_thread")]
async fn a_damaged_list_loses_nothing() {
    let a = pc(true).await;
    let code = a.code().await;
    a.pick(everything()).await;
    a.good().await;
    let k = a.kept();
    gone(&a.home.join("Code/second")); // it is only in the backup now
    let lists = || files(&k).into_keys().filter(|n| n.starts_with("Personal/") && n.contains("/list-")).collect::<Vec<_>>();
    let b = pc(false).await;
    flip(&k.join(&lists()[0]));
    assert_eq!(new(&b.look(&k, &code).await, "code"), [2, 0, 0], "{:?}", lists());
    b.post("safe/close", json!({})).await;
    assert_eq!(a.good().await["left"], json!([]));
    assert_eq!(new(&b.look(&k, &code).await, "code"), [2, 0, 0]);
    b.post("safe/close", json!({})).await;
    let sealed = files(&k).into_keys().filter(|n| n.starts_with("Personal/") && n.split('/').nth(1).unwrap().len() == 2).collect::<Vec<_>>();
    for l in lists() { flip(&k.join(l)); }
    for _ in 0..2 {
        let j = a.good().await;
        assert!(j["left"].to_string().contains("The list of an earlier backup is damaged"), "{j}");
        for s in &sealed { assert!(k.join(s).is_file(), "{s} was deleted"); }
    }
}
/// N4. A picture whose file got lost here is what a backup is for: it stays there, and it is named. One that was deleted goes.
#[tokio::test(flavor = "multi_thread")]
async fn a_picture_that_got_lost_stays_in_the_backup() {
    let a = pc(true).await;
    let code = a.code().await;
    a.pick(everything()).await;
    a.good().await;
    std::fs::remove_file(a.home.join("Studio/2026-12/dog.png")).unwrap();
    assert_eq!(a.ask_as(&[], "POST", "/gw/delete", json!({ "ids": ["j_0-0"] })).await.1["removed"], 1);
    for _ in 0..2 { assert_eq!(a.good().await["left"], json!(["dog.png is missing on this PC. The backup keeps its copy."])); }
    let b = pc(false).await;
    assert_eq!(new(&b.look(&a.kept(), &code).await, "gallery"), [2, 0, 0]);
    b.back(&[]).await;
    assert!(std::fs::read(b.home.join("Studio/2026-12/dog.png")).unwrap() == noise(11, 1_500_000));
    // Lost before it was ever backed up.
    put(a.home.join("Away/x"), "");
    std::fs::remove_file(a.home.join("Studio/2026-12/owl.png")).unwrap();
    gone(&a.kept());
    assert_eq!(a.backup().await["left"], json!(["Gallery: nothing found on this PC."]), "nothing of it is anywhere");
}
/// N5. Cut off between two models: room is asked for only for what is missing, and what is there can be restored at once.
#[tokio::test(flavor = "multi_thread")]
async fn cut_off_between_two_models() {
    let mut a = pc(true).await;
    let code = a.code().await;
    a.pick(everything()).await;
    a.good().await;
    put(a.root().join("models/a-new.gguf"), noise(70, 3_000_000));
    put(a.root().join("models/huge.gguf"), noise(77, 60_000_000));
    let _ = a.post("safe/copy", json!({ "to": a.stick })).await;
    let (part_, end) = (a.kept().join("Models/llm/huge.gguf.half"), Instant::now() + Duration::from_secs(60));
    while std::fs::metadata(&part_).map_or(0, |m| m.len()) < 5_000_000 { assert!(Instant::now() < end && !a.kept().join("Models/llm/huge.gguf").exists(), "too fast to be cut off"); }
    a.m.kill();
    assert!(a.kept().join("Models/llm/a-new.gguf").is_file());
    let b = pc(false).await;
    let j = b.look(&a.kept(), &code).await;
    assert_eq!((new(&j, "models"), new(&j, "engines"), j["left"].clone()), ([8, 0, 0], [2, 0, 0], json!([])), "{j}"); // the other engines are made for the other folder
    // 55 MB are missing. 20 MB always stay free, and 16 MB are kept for what Northstar writes itself.
    a.again(&[("NORTHSTAR_TEST_FREE", "96000000")]);
    let j = a.good().await;
    assert!(j["files"]["new"].as_u64().unwrap() <= 60_000_000 && std::fs::read(a.kept().join("Models/llm/huge.gguf")).unwrap() == noise(77, 60_000_000), "{j}");
}
/// N6. A backup that only half worked says so until there is a whole one.
#[tokio::test(flavor = "multi_thread")]
async fn half_a_backup_says_so() {
    let mut a = pc(true).await;
    a.code().await;
    a.pick(json!({ "pick": { "store": true, "gallery": true, "models": true } })).await;
    a.again(&[("NORTHSTAR_TEST_LARGEST", "5000000")]);
    assert_eq!(a.backup().await["state"], "failed");
    a.post("safe/close", json!({})).await;
    for _ in 0..2 {
        let l = a.get("safe").await.1["last"].clone();
        assert!(l["half"]["kinds"] == json!(["Gallery", "Models"]) && l["half"]["why"].as_str().unwrap().contains("FAT32") && l["at"].is_i64(), "{l}");
        a.again(&[]);
    }
    a.again(&[("NORTHSTAR_TEST_DIE", "kept-file")]);
    let _ = a.post("safe/copy", json!({ "to": a.stick })).await;
    while a.m.door.try_wait().unwrap().is_none() { tokio::time::sleep(Duration::from_millis(20)).await; }
    a.again(&[]);
    let l = a.get("safe").await.1["last"].clone();
    assert!(l["half"]["why"].as_str().unwrap().contains("Northstar was closed"), "{l}");
    a.good().await;
    assert!(a.get("safe").await.1["last"]["half"].is_null());
}
/// N7. What a person has put into the folder stays there, whatever it is called.
#[tokio::test(flavor = "multi_thread")]
async fn deleting_a_backup_leaves_what_is_not_ours() {
    let a = pc(true).await;
    a.code().await;
    a.pick(everything()).await;
    a.good().await;
    for f in ["Models/llm/mine.gguf", "Models/notes.txt", "Engines/llama.cpp/own.cfg", "Personal/diary.txt"] { put(a.kept().join(f), "mine"); }
    let (c, v) = a.post("safe/drop", json!({ "path": a.kept() })).await;
    assert_eq!((c, v["kept"].clone()), (200, json!(4)), "{v}");
    assert_eq!(files(&a.kept()).into_keys().collect::<Vec<_>>(), ["Engines/llama.cpp/own.cfg", "Models/llm/mine.gguf", "Models/notes.txt", "Personal/diary.txt"]);
}
/// N8. A small file takes a whole block of the drive.
#[tokio::test(flavor = "multi_thread")]
async fn room_is_counted_in_blocks() {
    let mut a = pc(true).await;
    a.code().await;
    a.pick(json!({ "pick": { "code": true } })).await;
    for i in 0..300 { put(a.home.join(format!("Code/second/f{i}.txt")), "small"); }
    a.again(&[("NORTHSTAR_TEST_BLOCK", "131072"), ("NORTHSTAR_TEST_FREE", "50000000")]);
    let j = a.backup().await;
    assert!(j["state"] == "failed" && j["error"].as_str().unwrap().starts_with("Insufficient space on the destination drive: about 5"), "{j}");
}
/// N9, N10, N11: half a model that nobody wants any more, files that an engine no longer has, and a link on the drive.
#[tokio::test(flavor = "multi_thread")]
async fn nothing_useless_stays_and_no_link_is_followed() {
    let mut a = pc(true).await;
    a.code().await;
    a.pick(everything()).await;
    a.good().await;
    std::fs::remove_file(a.root().join("llama.cpp/lib/a.dll")).unwrap();
    put(a.root().join("models/huge.gguf"), noise(77, 60_000_000));
    let _ = a.post("safe/copy", json!({ "to": a.stick })).await;
    let (part_, end) = (a.kept().join("Models/llm/huge.gguf.half"), Instant::now() + Duration::from_secs(60));
    while std::fs::metadata(&part_).map_or(0, |m| m.len()) < 5_000_000 { assert!(Instant::now() < end, "too fast to be cut off"); }
    a.post("safe/stop", json!({})).await;
    assert_eq!(a.over().await["state"], "stopped");
    a.pick(json!({ "pick": { "gallery": true, "engines": true } })).await;
    a.good().await;
    assert!(!part_.exists(), "half a model that isn't picked any more");
    assert!(!a.kept().join("Engines/llama.cpp/lib/a.dll").exists(), "an engine has it no longer");
    #[cfg(unix)] {
        let other = a.home.join("Other");
        std::fs::create_dir_all(&other).unwrap();
        gone(&a.kept().join("Models"));
        std::os::unix::fs::symlink(&other, a.kept().join("Models")).unwrap();
        a.pick(json!({ "pick": { "models": true } })).await;
        let j = a.backup().await;
        assert!(j["state"] == "failed" && j["error"].as_str().unwrap().contains("link") && files(&other).is_empty(), "{j} {:?}", files(&other).keys());
    }
    a.again(&[]);
}
/// N12. After a restore onto a new PC the drive gets a second large folder: that is said once.
#[tokio::test(flavor = "multi_thread")]
async fn a_second_large_folder_is_told() {
    let a = pc(true).await;
    let mut b = pc(true).await;
    b.stick = a.stick.clone();
    b.again(&[]);
    for p in [&a, &b] { p.code().await; p.pick(json!({ "pick": { "models": true } })).await; }
    assert_eq!(a.good().await["left"], json!([]));
    assert!(b.good().await["left"].to_string().contains("also holds the backup files of another PC or an earlier installation"));
    assert_eq!(b.good().await["left"], json!([]));
}
/// N16. Each kind is read again right after it was written, each on its own.
#[tokio::test(flavor = "multi_thread")]
async fn both_kinds_are_read_again() {
    for k in ["models", "code"] {
        let mut a = pc(true).await;
        a.code().await;
        a.pick(json!({ "pick": { k: true } })).await;
        a.again(&[("NORTHSTAR_TEST_SPOIL", "file")]);
        let j = a.backup().await;
        assert!(j["state"] == "failed" && j["details"].as_str().unwrap().contains("is not good"), "{k}: {j}");
    }
}
