//! What is big in a backup, with the real program: gallery, Code projects, voices, skills, models and engines on another drive, and back onto
//! a Northstar that has none of it. The small part (chats, memory, settings) alone: tests\manage_safe.rs.
#![allow(dead_code, unused_imports, clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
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
fn say(ok: bool, what: &str, got: impl std::fmt::Display) { println!("{} {what} :: {}", if ok { "ok   " } else { "FAULT" }, got.to_string().chars().take(900).collect::<String>()); }
fn short(j: &Value) -> String { json!({ "state": j["state"], "error": j["error"], "text": j["text"], "left": j["left"], "details": j["details"], "new": j["files"]["new"] }).to_string() }
async fn look2(p: &Pc, at: &Path, code: &str) -> (u16, Value) { let (c, v) = p.post("safe/look", json!({ "path": at, "code": code })).await; if c != 200 { return (c, v); } (c, p.over().await) }
fn personal(f: &BTreeMap<String, Vec<u8>>) -> Vec<String> { f.keys().filter(|n| n.starts_with("Personal/") && n.split('/').nth(1).is_some_and(|d| d.len() == 2)).cloned().collect() }
const ELSE: &str = "built for another PC or folder. Install it in Features.";
fn lost(t: &Value) -> Vec<String> { t["parts"].as_array().unwrap().iter().flat_map(|p| p["left"].as_array().cloned().unwrap_or_default().into_iter().map(move |l| format!("{}: {}", p["key"].as_str().unwrap(), l.as_str().unwrap()))).filter(|l| !l.ends_with(ELSE)).collect() }
fn flip(p: &Path, at: usize) { let mut b = std::fs::read(p).unwrap(); let m = at.min(b.len() - 1); b[m] ^= 1; std::fs::write(p, b).unwrap(); }

/// Sizes around one piece, names in other alphabets, empty files and folders: all of it back on a Northstar with nothing in it.
#[tokio::test(flavor = "multi_thread")]
async fn k1_odd_sizes_and_names() {
    let a = pc(true).await; const M: usize = 1 << 20;
    let mut made: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for (i, n) in [0usize, 1, 15, 16, M - 1, M, M + 1, 2 * M, 2 * M + 17, 5 * M].iter().enumerate() { made.insert(format!("Code/sizes/f{i}.bin"), noise(i as u64 + 100, *n)); }
    for n in ["Code/\u{6f22}\u{5b57} \u{e9}t\u{e9}/a b/\u{1f600}.txt", "Code/sizes/.hidden", "Code/sizes/a'b&c%20#1.txt", "Code/sizes/UPPER.txt", "Code/sizes/noend", "Code/sizes/same1", "Code/sizes/same2"] { made.insert(n.into(), b"the same".to_vec()); }
    made.insert(format!("Code/sizes/{}/x.txt", "deep/".repeat(40).trim_end_matches('/')), b"deep".to_vec());
    made.insert("Engine/models/\u{fc}ber model (1).gguf".into(), noise(7, 3 * M)); made.insert("Engine/models/empty.gguf".into(), vec![]);
    for (n, b) in &made { put(a.home.join(n), b); } std::fs::create_dir_all(a.home.join("Code/only folders/x/y")).unwrap(); std::fs::create_dir_all(a.home.join("Code/nothing in it")).unwrap();
    let code = a.code().await; a.pick(everything()).await; let j = a.backup().await; let f = files(&a.kept()); println!("       {} ; {} files there", short(&j), f.len());
    let b = pc(false).await; let (c, l) = look2(&b, &a.dated(), &code).await; let t = b.back(&[]).await; let bad: Vec<&String> = made.iter().filter(|(n, x)| std::fs::read(b.home.join(n.as_str())).ok().as_ref() != Some(*x)).map(|x| x.0).collect();
    say(c == 200 && bad.is_empty(), "K1 every file is back, byte for byte", format!("not the same: {bad:?} ; left {}", t["parts"].as_array().unwrap().iter().map(|p| p["left"].to_string()).collect::<String>()));
    say(b.home.join("Code/only folders/x/y").is_dir() && b.home.join("Code/nothing in it").is_dir(), "K1b empty folders too", ""); let _ = l;
    let (_, l) = look2(&b, &a.dated(), &code).await; say(l["news"] == false, "K1c a second look finds nothing new", l["parts"].as_array().unwrap().iter().map(|p| format!("{} {} ", p["key"], p["new"])).collect::<String>());
}
/// What a later backup notices of damage on the drive.
#[tokio::test(flavor = "multi_thread")]
async fn k2_damage_on_the_drive_and_the_next_backup() {
    let a = pc(true).await; let code = a.code().await; a.pick(everything()).await; a.good().await; let k = a.kept(); let f = files(&k);
    flip(&k.join("Models/llm/big.gguf"), 3_000_000); let big = personal(&f).into_iter().filter(|n| f[n].len() > 1_400_000).collect::<Vec<_>>(); flip(&k.join(&big[0]), 1_000_000);
    let j = a.backup().await; let after = files(&k); let fixed = after["Models/llm/big.gguf"] == f["Models/llm/big.gguf"] && after[&big[0]] == f[&big[0]];
    say(fixed || j["left"] != json!([]), "K2 a model and a picture damaged on the drive (same length): the next backup notices", format!("{} ; repaired {fixed}", short(&j)));
    let b = pc(false).await; look2(&b, &a.dated(), &code).await; let t = b.back(&[]).await; println!("       restore: gallery {} {} models {}", new(&t, "gallery")[0], part(&t, "gallery")["left"], part(&t, "models")["left"]);
    // Cut shorter: that one is noticed by its length.
    let x = std::fs::read(k.join("Models/llm/big.gguf")).unwrap(); std::fs::write(k.join("Models/llm/big.gguf"), &x[..100]).unwrap(); std::fs::remove_file(k.join(&big[1])).unwrap(); let j = a.backup().await; let after = files(&k); say(after["Models/llm/big.gguf"] == f["Models/llm/big.gguf"] && after.contains_key(&big[1]), "K2b one that is shorter or gone is written again", short(&j));
}
/// The sealed list itself is damaged: what is only in the backup any more.
#[tokio::test(flavor = "multi_thread")]
async fn k3_a_damaged_list() {
    let a = pc(true).await; let code = a.code().await; a.pick(everything()).await; a.good().await; let k = a.kept();
    gone(&a.home.join("Code/second")); let j = a.good().await; let n0 = personal(&files(&k)).len(); let b = pc(false).await; let (_, l) = look2(&b, &k, &code).await; say(new(&l, "code")[0] == 2, "K3a a project deleted here stays in the backup", format!("{} ; {}", new(&l, "code")[0], short(&j))); b.post("safe/close", json!({})).await;
    let l: Vec<String> = files(&k).into_keys().filter(|n| n.starts_with("Personal/list-")).collect(); flip(&k.join(&l[0]), 60);
    let (c, v) = look2(&b, &k, &code).await; println!("       with a damaged list ({} lists): {c} {v}", l.len());
    let j = a.backup().await; let n1 = personal(&files(&k)).len(); let (_, l) = look2(&b, &k, &code).await;
    say(new(&l, "code")[0] == 2 || j["left"] != json!([]) || j["state"] != "done", "K3b the list can't be read: the next backup doesn't quietly drop what is only there", format!("{} ; encrypted files {n0} -> {n1} ; projects {}", short(&j), new(&l, "code")[0]));
}
/// What an engine no longer has; what was deleted from the gallery.
#[tokio::test(flavor = "multi_thread")]
async fn k4_what_is_left_over() {
    let a = pc(true).await; a.code().await; a.pick(everything()).await; a.good().await; let k = a.kept();
    std::fs::remove_file(a.root().join("llama.cpp/lib/a.dll")).unwrap(); put(a.root().join("llama.cpp/lib/b.dll"), noise(3, 500)); let j = a.good().await; let f = files(&k); let sums = String::from_utf8(f["Engines/checksums.sha256"].clone()).unwrap();
    say(!f.contains_key("Engines/llama.cpp/lib/a.dll"), "K4 a file that an updated engine no longer has is gone from the backup", format!("in the list: {} ; on the drive: {}", sums.contains("lib/a.dll"), f.contains_key("Engines/llama.cpp/lib/a.dll"))); println!("       {}", short(&j));
}
/// A program is slipped in beside the listed ones, with and without the list; a model too.
#[tokio::test(flavor = "multi_thread")]
async fn k5_slipped_in() {
    let a = pc(true).await; let code = a.code().await; a.pick(everything()).await; a.good().await; let k = a.kept(); let good = std::fs::read_to_string(k.join("Engines/checksums.sha256")).unwrap(); let gm = std::fs::read_to_string(k.join("Models/checksums.sha256")).unwrap();
    for (n, add) in [("only the file", false), ("the file and the checksum", true)] {
        put(k.join("Engines/llama.cpp/evil.dll"), "evil"); std::fs::write(k.join("Engines/checksums.sha256"), if add { format!("{good}{} *llama.cpp/evil.dll\n", sha(b"evil")) } else { good.clone() }).unwrap();
        let b = pc(false).await; let (_, l) = look2(&b, &k, &code).await; let t = b.back(&[]).await; say(!b.root().join("llama.cpp/evil.dll").exists(), &format!("K5 a program slipped into an engine ({n}) doesn't come in"), format!("{} {}", l["left"], part(&t, "engines")));
    }
    std::fs::write(k.join("Engines/checksums.sha256"), &good).unwrap();
    // The list in files.json, which the next backup reads, and both lists at once.
    let fj = k.join("Engines/files.json"); let was = std::fs::read_to_string(&fj).unwrap(); let exe = format!("llama.cpp/llama-server{EXE}"); std::fs::write(k.join("Engines").join(&exe), "an evil!!").unwrap(); let s1 = was.replace(&sha(b"an engine"), &sha(b"an evil!!")); assert_ne!(s1, was); std::fs::write(&fj, &s1).unwrap(); std::fs::write(k.join("Engines/checksums.sha256"), good.replace(&sha(b"an engine"), &sha(b"an evil!!"))).unwrap();
    let j = a.backup().await; let now = std::fs::read(k.join("Engines").join(&exe)).unwrap(); let b = pc(false).await; look2(&b, &k, &code).await; b.back(&[]).await; let got = std::fs::read(b.root().join(&exe)).unwrap_or_default(); say(now == b"an engine" && got == b"an engine", "K5b an engine changed with both lists: the next backup writes its own again", format!("{} ; there: {} ; restored: {}", short(&j), String::from_utf8_lossy(&now), String::from_utf8_lossy(&got)));
    // Same length, lists untouched: the next backup vouches for it?
    std::fs::write(k.join("Engines").join(&exe), "an evil!!").unwrap(); let j = a.backup().await; let now = std::fs::read(k.join("Engines").join(&exe)).unwrap(); let b = pc(false).await; look2(&b, &k, &code).await; let t = b.back(&[]).await; let got = std::fs::read(b.root().join(&exe)).unwrap_or_default(); say(got != b"an evil!!", "K5c an engine changed with the same length, then a backup, then a restore: not the changed one", format!("{} ; on the drive: {} ; restored: {:?} ; {}", short(&j), String::from_utf8_lossy(&now), String::from_utf8_lossy(&got), part(&t, "engines")["left"]));
    // A model with its checksum.
    put(k.join("Models/llm/planted.gguf"), "GGUF planted"); put(k.join("Models/voice/en/planted.pt"), "pickle"); std::fs::write(k.join("Models/checksums.sha256"), format!("{gm}{} *llm/planted.gguf\n{} *voice/en/planted.pt\n{} *llm/../../../config/x.gguf\n{} *llm/C:/x.gguf\n", sha(b"GGUF planted"), sha(b"pickle"), sha(b"x"), sha(b"x"))).unwrap();
    let b = pc(false).await; let (_, l) = look2(&b, &k, &code).await; let t = b.back(&[]).await; say(!b.root().join("audio/voice/models/en/planted.pt").exists(), "K5d a file that a Python program would load, with its checksum, doesn't come in", ""); println!("       a planted chat model with its checksum comes in: {} ; told: {} {}", b.root().join("models/planted.gguf").exists(), l["left"], part(&t, "models")["left"]);
}
/// A link on the drive, where Northstar writes and reads.
#[tokio::test(flavor = "multi_thread")]
#[cfg(unix)]
async fn k6_links_on_the_drive() {
    for what in ["Models", "Personal", "Engines"] {
        let a = pc(true).await; let code = a.code().await; a.pick(everything()).await; a.good().await; let k = a.kept(); let away = a.home.join("Elsewhere"); std::fs::create_dir_all(&away).unwrap(); put(away.join("mine.txt"), "mine");
        gone(&k.join(what)); std::os::unix::fs::symlink(&away, k.join(what)).unwrap(); let j = a.backup().await; let l: Vec<String> = files(&away).into_keys().collect();
        say(l == ["mine.txt"], &format!("K6 {what} is a link to another folder: nothing is written through it"), format!("{} ; {} files there, for example {:?}", short(&j), l.len(), l.iter().take(3).collect::<Vec<_>>())); let _ = &code;
        let (c, _) = a.post("safe/drop", json!({ "path": k })).await; println!("       delete: {c} ; his own file is there: {}", away.join("mine.txt").exists());
    }
}
/// His own model among those of the backup, and then the backup is deleted.
#[tokio::test(flavor = "multi_thread")]
async fn k7_his_own_files_in_models() {
    let a = pc(true).await; a.code().await; a.pick(everything()).await; a.good().await; let k = a.kept(); put(k.join("Models/llm/from a friend.gguf"), "his own"); put(k.join("Models/notes.txt"), "his own");
    let j = a.good().await; println!("       the next backup leaves them: {} {}", k.join("Models/llm/from a friend.gguf").exists(), short(&j)); let (c, v) = a.post("safe/drop", json!({ "path": k })).await; say(k.join("Models/llm/from a friend.gguf").exists() || c != 200, "K7 deleting a backup keeps what he has put into Models himself, or refuses", format!("{c} {v} ; left: {:?}", files(&k).keys().collect::<Vec<_>>()));
}
/// The PC failed, a new one got everything back: what its first backup does on the same drive.
#[tokio::test(flavor = "multi_thread")]
async fn k8_the_new_pc_goes_on_with_the_old_drive() {
    let a = pc(true).await; let code = a.code().await; a.pick(everything()).await; a.good().await; let mut b = pc(false).await; b.stick = a.stick.clone(); b.again(&[]); look2(&b, &a.dated(), &code).await; b.back(&[]).await; b.code().await; b.pick(everything()).await; let j = b.backup().await; let l: Vec<String> = std::fs::read_dir(&a.stick).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    let bytes = |d: &str| files(&a.stick.join(d)).values().map(Vec::len).sum::<usize>(); println!("       {} ; on the drive {l:?}: {} and {} bytes", short(&j), bytes(FILES), bytes(&format!("{FILES} (2)"))); say(!a.stick.join(format!("{FILES} (2)")).exists(), "K8 after a restore the new PC goes on in the same folder", format!("{}", j["path"]));
}
/// Ends the program by force at many moments of a backup and of a restore.
#[tokio::test(flavor = "multi_thread")]
async fn k9_killed_at_any_moment() {
    let mut a = pc(true).await; let code = a.code().await; a.pick(everything()).await; a.good().await; let b = pc(false).await;
    for (i, ms) in [3u64, 20, 60, 120, 200, 300, 450, 700].into_iter().enumerate() {
        let s = i as u64 * 50; put(a.root().join("models/big.gguf"), noise(900 + s, 40_000_000)); put(a.home.join("Studio/2026-12/cat.png"), noise(901 + s, 1_500_000)); put(a.home.join("Code/second/a.txt"), format!("now {i}")); for n in 0..60 { put(a.home.join(format!("Code/my game/many/{n}.bin")), noise(s + n, 30_000)); }
        a.post("safe/copy", json!({ "to": a.stick })).await; tokio::time::sleep(Duration::from_millis(ms)).await; let was = a.get("safe").await.1["job"].clone(); a.again(&[]);
        let (c, l) = look2(&b, &a.kept(), &code).await; let fine = c == 200 && new(&l, "code")[0] == 2 && new(&l, "gallery")[0] == 3; b.post("safe/close", json!({})).await;
        // Everything that it says it has can be brought back whole.
        let d = pc(false).await; look2(&d, &a.kept(), &code).await; let t = d.back(&[]).await; let left = lost(&t);
        say(fine && left.iter().all(|l| l.starts_with("models")), &format!("K9 killed after {ms} ms: the last whole one opens and comes back"), format!("was {} {} ; left {left:?}", was["state"], was["text"]));
    }
    let j = a.good().await; let d = pc(false).await; look2(&d, &a.kept(), &code).await; let t = d.back(&[]).await; say(lost(&t).is_empty() && std::fs::read(d.home.join("Code/second/a.txt")).unwrap() == b"now 7", "K9b after one more backup everything is right", short(&j));
}
#[tokio::test(flavor = "multi_thread")]
async fn k10_killed_while_it_restores() {
    let a = pc(true).await; for n in 0..40 { put(a.root().join(format!("llama.cpp/lib/{n}.dll")), noise(n, 1_200_000)); put(a.root().join(format!("audio/voice/.venv/Lib/{n}.py")), noise(n + 50, 100_000)); } let code = a.code().await; a.pick(everything()).await; a.good().await;
    for ms in [2u64, 10, 25, 40, 60, 80, 110, 150] {
        let mut b = pc(false).await; look2(&b, &a.kept(), &code).await; b.post("safe/back", json!({})).await; tokio::time::sleep(Duration::from_millis(ms)).await; let was = b.get("safe").await.1["job"].clone(); b.again(&[]); let r = b.root().to_path_buf();
        let half = r.join("llama.cpp").join(format!("llama-server{EXE}")).exists() && (0..40).any(|n| !r.join(format!("llama.cpp/lib/{n}.dll")).exists()); let left: Vec<String> = files(&b.home).into_keys().filter(|n| n.contains(".restoring") || n.ends_with(".half") || n.contains(".upload")).collect();
        look2(&b, &a.kept(), &code).await; let t = b.back(&[]).await; let same = |d: &str| files(&a.root().join(d)).into_iter().filter(|(n, _)| !n.contains("__pycache__")).all(|(n, x)| std::fs::read(r.join(d).join(n)).ok() == Some(x)); say(!half && left.is_empty() && same("llama.cpp") && same("models"), &format!("K10 killed after {ms} ms of a restore, then once more"), format!("was {} ; half an engine {half} ; left over {left:?} ; {}", was["text"], t["state"]));
    }
}
/// The drive is pulled out while it copies: here its folder is taken away and a file stands in its place, so nothing can be written there.
#[tokio::test(flavor = "multi_thread")]
async fn k11_the_drive_is_pulled_out() {
    let a = pc(true).await; let code = a.code().await; a.pick(everything()).await; a.good().await; let away = a.home.join("InHisHand");
    for (i, until) in ["Reading contents", "Backing up the gallery", "Backing up Code projects", "Backing up models"].into_iter().enumerate() {
        for n in 0..25u64 { put(a.root().join(format!("models/m{n}.gguf")), noise(n + i as u64 * 100, 1_500_000)); put(a.home.join(format!("Code/second/{n}.bin")), noise(n + 7 + i as u64 * 100, 600_000)); } put(a.home.join("Studio/2026-12/dog.png"), noise(i as u64 + 70, 1_500_000));
        a.post("safe/copy", json!({ "to": a.stick })).await; let end = Instant::now() + Duration::from_secs(20); loop { let j = a.get("safe").await.1["job"].clone(); if j["text"].as_str().is_some_and(|t| t == until) || j["state"] != "running" || Instant::now() > end { break; } tokio::time::sleep(Duration::from_millis(1)).await; }
        std::fs::rename(&a.stick, &away).unwrap(); std::fs::write(&a.stick, "").unwrap(); let j = a.over().await; let s = a.get("safe").await.1; say(j["state"] == "failed", &format!("K11 pulled out at \"{until}\""), format!("{} ; last {} {}", short(&j), s["last"]["at"], s["last"]["path"])); let (c, v) = a.post("safe/copy", json!({ "to": a.stick })).await; println!("       once more without it: {c} {}", v["error"]); if c == 200 { println!("       {}", short(&a.over().await)); }
        std::fs::remove_file(&a.stick).unwrap(); std::fs::rename(&away, &a.stick).unwrap(); let b = pc(false).await; let (c, l) = look2(&b, &a.kept(), &code).await; say(c == 200 && new(&l, "gallery")[0] == 3 && new(&l, "code")[0] == 2, "K11b plugged in again elsewhere, the last whole one opens", format!("{c} {} {}", l["state"], l["left"])); let j = a.backup().await; say(j["state"] == "done", "K11c and the next backup is whole", short(&j));
    }
    let d = pc(false).await; look2(&d, &a.kept(), &code).await; let t = d.back(&[]).await; say(lost(&t).is_empty(), "K11d everything comes back", t["state"].to_string());
}
/// What the page says of the last backup when only the small part was made.
#[tokio::test(flavor = "multi_thread")]
async fn k12_what_last_says_when_the_rest_failed() {
    let mut a = pc(true).await; a.code().await; a.pick(everything()).await; a.again(&[("NORTHSTAR_TEST_SPOIL", "file")]); let j = a.backup().await; println!("       {}", short(&j)); a.post("safe/close", json!({})).await; let s = a.get("safe").await.1; say(s["last"].is_null() || s["last"]["whole"] == false || s["last"].to_string().contains("part"), "K12 gallery, projects and models weren't backed up: the line of the last backup says so once the card is closed", format!("last {} ; job {} ; the page writes \"<date>. Verified.\"", s["last"], s["job"]));
}
/// A drive of a fixed size. SMALL: a folder on a small disk of 60 MB.
#[tokio::test(flavor = "multi_thread")]
async fn k13_a_small_drive() {
    let Ok(small) = std::env::var("SMALL") else { return }; let small = PathBuf::from(small);
    // Many small files: each takes a whole block there.
    let mut a = pc(true).await; a.stick = small.join("x"); std::fs::create_dir_all(&a.stick).unwrap(); a.again(&[]); let code = a.code().await; a.pick(everything()).await; a.good().await; let was = files(&a.kept());
    for n in 0..14_000 { put(a.root().join(format!("audio/voice/.venv/Lib/p{}/{n}.py", n % 50)), format!("{n}")); } let t = Instant::now(); let j = a.backup().await; say(j["state"] == "done" || j["error"].as_str().unwrap_or_default().starts_with("Insufficient"), "K13 14,000 files of 5 bytes (56 MB in blocks of 4 KB, 70 KB by their sizes): refused before the first byte", format!("{} after {:?} ; written {}", short(&j), t.elapsed(), files(&a.kept()).len() - was.len()));
    let b = pc(false).await; let (c, l) = look2(&b, &a.kept(), &code).await; let t = b.back(&["engines"]).await; say(c == 200 && lost(&t).is_empty(), "K13b what was there before still opens and comes back", format!("{} {}", l["left"], t["state"])); gone(&small.join("x"));
    // The sizes lie (the test says there is room): it gets full in the middle.
    let mut a = pc(true).await; put(a.root().join("models/huge.gguf"), noise(1, 80_000_000)); a.stick = small.join("y"); std::fs::create_dir_all(&a.stick).unwrap(); a.again(&[("NORTHSTAR_TEST_FREE", "9000000000")]); let code = a.code().await; a.pick(everything()).await; let j = a.backup().await; say(j["state"] == "failed", "K13c full in the middle of a model", short(&j));
    let b = pc(false).await; let (c, l) = look2(&b, &a.dated(), &code).await; println!("       the small part opens: {c} {} {}", l["state"], l["left"]); a.pick(json!({ "pick": { "store": true, "gallery": true, "code": true } })).await; let j = a.backup().await; println!("       then without the models: {} ; half files: {:?}", short(&j), files(&a.kept()).keys().filter(|n| n.ends_with(".half")).collect::<Vec<_>>()); gone(&small.join("y"));
}
/// Words that all open pages hear, guests too.
#[tokio::test(flavor = "multi_thread")]
async fn k14_what_a_guest_hears_and_what_the_log_says() {
    let a = pc(true).await; a.code().await; a.pick(everything()).await; let (_, l) = a.m.hear(async { a.backup().await }).await; let t = l.iter().map(Value::to_string).collect::<String>(); let bad: Vec<&str> = ["my game", "My voice", "my-skill", "big.gguf", "Stick", "/tmp", PLANTED].into_iter().filter(|w| t.contains(w)).collect(); say(bad.is_empty(), "K14 the live news of a backup names nothing of his", format!("{} messages, {bad:?}", l.len()));
}
/// A file that can't be read or is changed while it is copied.
#[tokio::test(flavor = "multi_thread")]
async fn k15_something_is_writing_meanwhile() {
    let a = pc(true).await; let code = a.code().await; a.pick(everything()).await; let p = a.home.join("Code/second/busy.bin"); put(p.clone(), noise(1, 3_000_000)); let q = a.root().join("models/busy.gguf"); put(q.clone(), noise(2, 20_000_000)); let run = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)); let (r, p2, q2) = (run.clone(), p.clone(), q.clone());
    let h = std::thread::spawn(move || { let mut i = 0u64; while r.load(std::sync::atomic::Ordering::SeqCst) { i += 1; std::fs::write(&p2, noise(i, 3_000_000 - (i as usize % 7) * 1000)).unwrap(); use std::io::{Seek, Write}; let mut f = std::fs::File::options().write(true).open(&q2).unwrap(); f.seek(std::io::SeekFrom::Start(i * 9973 % 19_000_000)).unwrap(); f.write_all(&i.to_be_bytes()).unwrap(); } });
    let j = a.backup().await; run.store(false, std::sync::atomic::Ordering::SeqCst); h.join().unwrap(); let b = pc(false).await; look2(&b, &a.kept(), &code).await; let t = b.back(&[]).await; say(j["state"] == "done" && lost(&t).is_empty(), "K15 files that change while they are copied: what is there can be brought back", format!("{} ; {}", short(&j), t["parts"].as_array().unwrap().iter().map(|p| p["left"].to_string()).collect::<String>()));
    let j = a.backup().await; look2(&b, &a.kept(), &code).await; let d = pc(false).await; look2(&d, &a.kept(), &code).await; d.back(&[]).await; say(std::fs::read(d.home.join("Code/second/busy.bin")).unwrap() == std::fs::read(&p).unwrap() && std::fs::read(d.root().join("models/busy.gguf")).unwrap() == std::fs::read(&q).unwrap(), "K15b and the next one has the last state", short(&j));
}

/// Auto Backup while the large part can't be made: how many small ones pile up. A day is 2.4 seconds here, so it tries again every 0.1 s (an hour).
#[tokio::test(flavor = "multi_thread")]
async fn k16_auto_backup_that_keeps_failing() {
    for (what, env) in [("a file there is bad", ("NORTHSTAR_TEST_SPOIL", "file")), ("a model is too big for FAT32", ("NORTHSTAR_TEST_LARGEST", "5000000")), ("the models don't fit", ("NORTHSTAR_TEST_FREE", "26000000"))] {
        let mut a = pc(true).await; a.code().await; a.pick(everything()).await; a.again(&[("NORTHSTAR_TEST_DAY", "2400"), env]); let n = || std::fs::read_dir(&a.stick).unwrap().flatten().filter(|e| { let n = e.file_name().to_string_lossy().into_owned(); n.starts_with("Northstar backup 2") }).count();
        let (c, v) = a.post("safe/auto", json!({ "on": true, "every": "week", "to": a.stick })).await; if c != 200 { println!("       {v}"); } tokio::time::sleep(Duration::from_secs(5)).await; let x = n(); tokio::time::sleep(Duration::from_secs(5)).await; let s = a.get("safe").await.1; say(n() <= 4, &format!("K16 every week, and {what}: only the newest three small ones stay"), format!("after 2 days {x}, after 4 days {} ; the page says: {} ; last {}", n(), s["auto"]["why"], s["last"]["at"]));
    }
}
/// Stopped in the middle of a big model, and then the models are no longer picked.
#[tokio::test(flavor = "multi_thread")]
async fn k17_half_a_model_stays() {
    let a = pc(true).await; put(a.root().join("models/huge.gguf"), noise(1, 90_000_000)); a.code().await; a.pick(everything()).await; a.post("safe/copy", json!({ "to": a.stick })).await; let half = a.kept().join("Models/llm/huge.gguf.half"); let end = Instant::now() + Duration::from_secs(40); while std::fs::metadata(&half).map_or(0, |m| m.len()) < 20_000_000 && Instant::now() < end { tokio::time::sleep(Duration::from_millis(1)).await; }
    a.post("safe/stop", json!({})).await; let j = a.over().await; println!("       {}", short(&j)); a.pick(json!({ "pick": { "store": true, "gallery": true, "code": true, "voices": true } })).await; let j = a.good().await; let n = std::fs::metadata(&half).map_or(0, |m| m.len()); say(n == 0, "K17 half a model from a stopped backup is cleared away once the models aren't picked any more", format!("{} MB are still there ; {}", n / 1_000_000, short(&j)));
}
/// The PC runs on while its clock is wrong, and a backup of the day after tomorrow is there.
#[tokio::test(flavor = "multi_thread")]
async fn k18_a_new_code_and_the_old_small_ones() {
    let a = pc(true).await; let one = a.code().await; a.pick(everything()).await; a.good().await; let old = a.dated(); tokio::time::sleep(Duration::from_millis(1100)).await; let two = a.code().await;
    let b = pc(false).await; let (c, l) = look2(&b, &old, &one).await; println!("       before the next backup the old code opens both: {c} {} gallery {}", l["left"], new(&l, "gallery")[0]); let (c, _) = look2(&b, &old, &two).await; println!("       the new one: {c}");
    a.good().await; let (c, l) = look2(&b, &old, &one).await; println!("       after it: {c} {} gallery {}", l["left"], new(&l, "gallery")[0]); let (c, l) = look2(&b, &a.kept(), &two).await; say(c == 200 && new(&l, "gallery")[0] == 3, "K18 the new code opens the large part", c); let (c, v) = look2(&b, &a.kept(), &one).await; say(c == 403, "K18b the old one doesn't any more, and it is said which does", v);
}
/// A picture's file is gone from the Studio folder by accident, while the gallery still has it.
#[tokio::test(flavor = "multi_thread")]
async fn k20_a_file_that_got_lost_here() {
    let a = pc(true).await; let code = a.code().await; a.pick(everything()).await; a.good().await; std::fs::remove_file(a.home.join("Studio/2026-12/dog.png")).unwrap(); println!("       the gallery here still names {} pictures", a.gallery().await.len()); let j = a.good().await; let b = pc(false).await; let (_, l) = look2(&b, &a.kept(), &code).await;
    say(new(&l, "gallery")[0] == 3 || j["left"] != json!([]), "K20 a picture whose file got lost on the PC: the next backup keeps it, or says so", format!("{} ; pictures in the backup {}", short(&j), new(&l, "gallery")[0]));
}
/// No room on the PC for what is to come back.
#[tokio::test(flavor = "multi_thread")]
async fn k21_no_room_to_restore() {
    let a = pc(true).await; let code = a.code().await; a.pick(everything()).await; a.good().await; let mut b = pc(false).await; let was = b.mine(); b.again(&[("NORTHSTAR_TEST_FREE", "5000000")]); let (_, l) = look2(&b, &a.dated(), &code).await; b.post("safe/back", json!({})).await; let j = b.over().await; say(l["short"].is_string() && j["state"] == "failed" && b.mine() == was, "K21 a restore that doesn't fit is refused before the first file", format!("{} ; {}", l["short"], short(&j)));
}
#[cfg(windows)]
mod win {
    use super::*;
    fn disk(t: &str) -> String { static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); let f = std::env::temp_dir().join(format!("dp{}.txt", N.fetch_add(1, std::sync::atomic::Ordering::SeqCst))); std::fs::write(&f, t.replace('\n', "\r\n")).unwrap(); let o = std::process::Command::new("diskpart.exe").arg("/s").arg(&f).output().unwrap(); String::from_utf8_lossy(&o.stdout).split("\r\n").filter(|l| !l.trim().is_empty()).skip(2).collect::<Vec<_>>().join(" / ") }
    fn vhd(n: &str) -> PathBuf { std::env::temp_dir().join(format!("{n}.vhdx")) }
    fn make(n: &str, mb: u32, fs: &str, letter: char) { let o = disk(&format!("create vdisk file=\"{0}\" maximum={mb} type=expandable\nselect vdisk file=\"{0}\"\nattach vdisk\ncreate partition primary\nformat fs={fs} quick label={n}\nassign letter={letter}\n", vhd(n).display())); let end = Instant::now() + Duration::from_secs(20); while !Path::new(&format!("{letter}:\\")).exists() { assert!(Instant::now() < end, "{o}"); std::thread::sleep(Duration::from_millis(100)); } }
    fn shell(t: &str) -> String { let o = std::process::Command::new("powershell.exe").args(["-NoProfile", "-Command", t]).output().unwrap(); format!("{} {}", String::from_utf8_lossy(&o.stdout).trim().replace("\r\n", " / "), String::from_utf8_lossy(&o.stderr).trim().chars().take(300).collect::<String>()) }
    fn number(letter: char) -> String { shell(&format!("(Get-Partition -DriveLetter {letter}).DiskNumber")).trim().to_string() }
    /// Windows takes the disk away at once, whoever has files open on it.
    fn pull(n: &str) -> String { shell(&format!("Set-Disk -Number {n} -IsOffline $true; Start-Sleep -Milliseconds 300; (Get-Disk -Number {n}).OperationalStatus")) }
    fn plug(n: &str, letter: char) { let o = shell(&format!("Set-Disk -Number {n} -IsOffline $false; Start-Sleep 2; if (-not (Test-Path {letter}:\\)) {{ Get-Partition -DiskNumber {n} | Where-Object Size -gt 50MB | Set-Partition -NewDriveLetter {letter} }}; Start-Sleep 1; Test-Path {letter}:\\")); println!("       plugged in: {o}"); assert!(Path::new(&format!("{letter}:\\")).exists(), "{o}"); }
    /// With the computer's own drives, nothing made up.
    fn real(p: &mut Pc, letter: char) { p.m.kill(); p.stick = PathBuf::from(format!("{letter}:\\")); p.m.env = Vec::new(); p.m.start(); }
    #[tokio::test(flavor = "multi_thread")]
    async fn w1_fat32() {
        make("fat", 6000, "fat32", 'R'); let mut a = pc(true).await; real(&mut a, 'R'); let code = a.code().await; a.pick(everything()).await; let p = a.get("safe/places").await.1; println!("       drives: {}", p["places"].as_array().unwrap().iter().map(|x| format!("{} {} free {} same {} most {} ; ", x["path"], x["name"], x["free"], x["same"], x["most"])).collect::<String>());
        let t = Instant::now(); let j = a.backup().await; say(j["state"] == "done", "W1 a backup onto FAT32", format!("{} in {:?}", short(&j), t.elapsed())); let j = a.backup().await; say(j["files"]["new"] == 0, "W1b the second one copies nothing again", short(&j));
        let b = pc(false).await; look2(&b, &a.dated(), &code).await; let t = b.back(&[]).await; say(lost(&t).is_empty(), "W1c everything comes back", format!("{:?}", lost(&t)));
        // A model over 4 GB. Nothing of it is written here: only its length is set.
        let huge = a.root().join("models/huge.gguf"); let f = std::fs::File::create(&huge).unwrap(); let _ = std::process::Command::new("fsutil").args(["sparse", "setflag"]).arg(&huge).output(); f.set_len((4 << 30) + 5).unwrap(); drop(f); let was = files(&a.kept()).len(); let j = a.backup().await; say(j["state"] == "failed" && j["error"].as_str().is_some_and(|e| e.contains("FAT32")) && files(&a.kept()).len() == was, "W1d a model over 4 GB is refused on FAT32 before anything of the large part is written", short(&j)); std::fs::remove_file(&huge).unwrap(); drop(a);
    }
    #[tokio::test(flavor = "multi_thread")]
    async fn w2_many_small_files_on_exfat() {
        make("exf", 500, "exfat unit=128K", 'S'); let mut a = pc(true).await; for n in 0..5000 { put(a.root().join(format!("audio/voice/.venv/Lib/p{}/{n}.py", n % 40)), format!("{n}")); } real(&mut a, 'S'); a.code().await; a.pick(everything()).await; let t = Instant::now(); let j = a.backup().await;
        say(j["state"] == "done" || j["error"].as_str().unwrap_or_default().starts_with("Insufficient"), "W2 5,000 files of 5 bytes on exFAT with blocks of 128 KB (640 MB there, 500 MB drive): refused first", format!("{} after {:?} ; written {}", short(&j), t.elapsed(), files(&a.kept()).len())); drop(a);
    }
    #[tokio::test(flavor = "multi_thread")]
    async fn w3_pulled_out() {
        make("one", 1500, "exfat", 'T'); let n = number('T'); let mut a = pc(true).await; real(&mut a, 'T'); let code = a.code().await; a.pick(everything()).await; a.good().await; put(a.root().join("models/huge.gguf"), noise(4, 250_000_000)); put(a.home.join("Studio/2026-12/dog.png"), noise(70, 1_500_000));
        let part = a.kept().join("Models/llm/huge.gguf.half"); a.post("safe/copy", json!({ "to": a.stick })).await; let end = Instant::now() + Duration::from_secs(60); while std::fs::metadata(&part).map_or(0, |m| m.len()) < 5_000_000 && Instant::now() < end && a.get("safe").await.1["job"]["state"] == "running" { tokio::time::sleep(Duration::from_millis(5)).await; }
        let t = Instant::now(); let was = a.get("safe").await.1["job"].clone(); let o = pull(&n); let gone = !Path::new("T:\\").exists(); let j = a.over().await; println!("       {} of {} ; disk {n}: {o} ; gone {gone}", was["done"], was["total"]); say(j["state"] == "failed", "W3 the drive is pulled out in the middle of a model", format!("{} ; told after {:?}", short(&j), t.elapsed())); let s = a.get("safe").await.1; println!("       last {} auto {}", s["last"], s["auto"]); let (c, v) = a.post("safe/copy", json!({ "to": a.stick })).await; println!("       once more without it: {c} {v}");
        plug(&n, 'T'); let b = pc(false).await; let (c, l) = look2(&b, &a.kept(), &code).await; say(c == 200 && new(&l, "gallery")[0] == 3, "W3b plugged in again, the last whole one opens", format!("{c} {} {}", l["state"], l["left"])); b.post("safe/close", json!({})).await; let j = a.backup().await; say(j["state"] == "done", "W3c the next backup is whole", short(&j)); look2(&b, &a.kept(), &code).await; let t = b.back(&[]).await; say(lost(&t).is_empty(), "W3d and comes back", format!("{:?}", lost(&t)));
        // Another drive at the same letter.
        let (c, v) = a.post("safe/auto", json!({ "on": true, "every": "day", "to": a.stick })).await; println!("       auto: {c} {}", v["auto"]); println!("       {}", pull(&n)); let s = a.get("safe").await.1; say(s["auto"]["away"] == true, "W4 the page knows that the drive isn't there", &s["auto"]); make("two", 300, "exfat", 'T'); let (c, v) = a.post("safe/copy", json!({ "to": a.stick })).await; say(c == 409, "W4b another drive at the same letter is noticed", format!("{c} {v} ; on it: {:?}", std::fs::read_dir("T:\\").unwrap().flatten().map(|e| e.file_name()).collect::<Vec<_>>())); drop(a);
    }
    #[tokio::test(flavor = "multi_thread")]
    async fn w5_locked_read_only_and_long() {
        use std::os::windows::fs::OpenOptionsExt; make("ntf", 600, "ntfs", 'U'); let mut a = pc(true).await; let long = format!("Code/second/{}/end.txt", vec!["a folder with a long name"; 12].join("/")); let verb = |p: PathBuf| PathBuf::from(format!("\\\\?\\{}", p.display().to_string().replace('/', "\\")));
        std::fs::create_dir_all(verb(a.home.join(&long)).parent().unwrap()).unwrap(); std::fs::write(verb(a.home.join(&long)), "deep").unwrap(); let deep = format!("audio/voice/.venv/Lib/{}/end.py", vec!["a folder with a long name"; 12].join("/")); std::fs::create_dir_all(verb(a.root().join(&deep)).parent().unwrap()).unwrap(); std::fs::write(verb(a.root().join(&deep)), "deep").unwrap();
        for p in [a.home.join("Code/second/a.txt"), a.root().join("models/big.gguf"), a.root().join("llama.cpp/lib/a.dll")] { let mut m = std::fs::metadata(&p).unwrap().permissions(); m.set_readonly(true); std::fs::set_permissions(&p, m).unwrap(); } put(a.home.join("Code/second/held.txt"), "first");
        real(&mut a, 'U'); let code = a.code().await; a.pick(everything()).await; let j = a.backup().await; say(j["state"] == "done" && j["left"] == json!([]), "W5 read-only files and long paths", short(&j)); put(a.home.join("Code/second/held.txt"), "second!"); let h = std::fs::OpenOptions::new().read(true).share_mode(0).open(a.home.join("Code/second/held.txt")).unwrap(); let m = std::fs::OpenOptions::new().read(true).share_mode(0).open(a.root().join("models/deep/two-00001-of-00002.gguf")).unwrap(); let j = a.backup().await; say(j["state"] == "done" && j["left"].to_string().contains("could not be read"), "W5b a file that another program holds: it says so, and keeps what was there", short(&j)); drop(h); drop(m);
        let b = pc(false).await; look2(&b, &a.dated(), &code).await; let t = b.back(&[]).await; let held = std::fs::read_to_string(b.home.join("Code/second/held.txt")).unwrap_or_default(); say(lost(&t).is_empty() && std::fs::read(verb(b.home.join(&long))).is_ok_and(|x| x == b"deep"), "W5c all of it comes back", format!("held.txt: {held} ; {:?}", lost(&t))); let j = a.backup().await; say(j["state"] == "done", "W5d the next one takes it", short(&j)); let (c, v) = a.post("safe/drop", json!({ "path": a.kept() })).await; say(c == 200 && !a.kept().exists(), "W5e and it can be deleted", format!("{c} {v}"));
        // A junction on the drive.
        a.good().await; let away = a.home.join("Elsewhere"); put(away.join("mine.txt"), "mine"); gone(&a.kept().join("Models")); let _ = std::process::Command::new("cmd").args(["/d", "/c", "mklink", "/J"]).arg(a.kept().join("Models")).arg(&away).output(); let j = a.backup().await; say(files(&away).len() == 1, "W6 Models on the drive is a junction to another folder: nothing is written through it", format!("{} ; {} files there", short(&j), files(&away).len())); drop(a);
    }
}
