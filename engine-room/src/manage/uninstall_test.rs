#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
use super::*;
use std::sync::atomic::AtomicUsize;

/// A made-up computer: <home>/Engine, Studio, Chats, Data, Code, and an account's own folder beside it.
struct Pc(PathBuf);
impl Drop for Pc { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
impl Pc {
    fn new() -> Pc { static N: AtomicUsize = AtomicUsize::new(0); let d = std::env::temp_dir().join(format!("ns-end-{}-{}", std::process::id(), N.fetch_add(1, SeqCst))); std::fs::create_dir_all(d.join("Northstar/Engine/config")).unwrap(); Pc(d) }
    fn put(&self, rel: &str, bytes: usize) -> &Pc { let p = self.0.join(rel); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, vec![b'x'; bytes]).unwrap(); self }
    fn at(&self) -> Place { let h = self.0.join("Northstar"); Place { root: h.join("Engine"), studio: h.join("Studio"), chats: h.join("Chats"), data: h.join("Data"), code: h.join("Code"), hub: self.0.join("me/hub"), profile: self.0.join("me"), remote: false } }
}
fn keys(v: &Value, l: &str) -> Vec<String> { v[l].as_array().unwrap().iter().map(|x| x["key"].as_str().unwrap().to_string()).collect() }
fn text(v: &Value, l: &str, k: &str) -> String { v[l].as_array().unwrap().iter().find(|x| x["key"] == k).map(|x| x["text"].as_str().unwrap().to_string()).unwrap_or_default() }

#[test]
fn the_list_is_the_one_of_the_uninstaller() {
    let t = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../desktop/tools/uninstall.ps1")).unwrap();
    let l = t.lines().find_map(|l| l.strip_prefix("$Ours = ")).unwrap();
    assert_eq!(l.split(", ").map(|n| n.trim().trim_matches('\'')).collect::<Vec<_>>(), OURS);
    for y in ["Audio", "config", "llama.cpp.before", "sd.was", "clip.new-1.2.3", "cad.bad", "cad.bad2", "northstar.exe", "northstar-try.exe", "northstar.old-20260101120000.exe", "northstar.exe.before"] { assert!(ours(y), "{y}"); }
    for n in ["mesh", "my notes.txt", "audio-books", "config.txt", "models.before", "image-models.was", "sd.badly", "clip.new-", "northstar.old-.exe", "northstar.old-mine.exe", "northstar.exe.txt", "northstar-notes.exe", ""] { assert!(!ours(n), "{n}"); }
    // Everything that comes with Northstar is on it.
    for e in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../desktop")).unwrap() { let n = e.unwrap().file_name().into_string().unwrap(); assert!(ours(&n), "{n}"); }
    // And what comes later: a program folder of each feature, the version before an update, and the licenses that an update brings along.
    for n in super::super::parts::ALL.iter().flat_map(|f| f.dirs).filter_map(|d| d.split('/').next()).chain(["before", "THIRD-PARTY-NOTICES.md", "sd-vulkan"]) { assert!(ours(n), "{n}"); }
}
#[test]
fn a_fresh_one_names_only_what_is_there() {
    let v = lists(&Pc::new().at(), None);
    assert_eq!((keys(&v, "removed"), keys(&v, "stays")), (vec!["app".to_string(), "start".into()], vec![]));
    assert_eq!((&v["models"]["any"], &v["models"]["bytes"], &v["removed"][0]["bytes"], v["keep"].as_array().unwrap().len()), (&json!(false), &Value::Null, &Value::Null, 0));
}
#[test]
fn both_lists_say_what_is_on_this_computer() {
    let pc = Pc::new();
    for (f, n) in [("llama.cpp/llama-server.exe", 1000), ("sd/sd-server.exe", 500), ("audio/voice/.venv/x", 200), ("audio/voices/mine.wav", 40), ("audio/voices/two.WAV", 40), ("audio/ace-step/checkpoints/a/m.safetensors", 7000), ("models/a.gguf", 30_000), ("models/a.gguf.done", 0), ("web/index.html", 60), ("config/northstar.json", 2), ("secrets/github-token.txt", 10), ("config/agent-sandbox.json", 2), ("config/skills/mine/SKILL.md", 9), ("config/skills/half/notes.md", 9), ("config/agent-profile.md", 9), ("agent/home/data/opencode/opencode.db", 99), ("mesh/own/a.py", 5), ("my notes.txt", 5)] { pc.put(&format!("Northstar/Engine/{f}"), n); }
    for f in ["Studio/2026/a.png", "Chats/c_1.json", "Data/northstar.db", "Code/demo/a.txt", "Code/other/a.txt", "Code/.opencode/x"] { pc.put(&format!("Northstar/{f}"), 5); }
    pc.put("me/hub/models--ResembleAI--chatterbox/blobs/x", 3000).put("me/hub/models--somebody--else/x", 9_000_000);
    pc.put("me/AppData/Local/Northstar/Window/EBWebView/x", 5);
    let p = Place { remote: true, ..pc.at() };
    let s = count(&p);
    assert_eq!((s.engines, s.models, s.count), (1700, 40_000, 4), "the models and the voices of an engine don't count as the engine: {s:?}");
    assert!(s.app >= 60 && s.app < 300, "{s:?}");
    let v = lists(&p, Some(s));
    assert_eq!(keys(&v, "removed"), ["app", "engines", "keys", "agent", "window", "start", "remote"]);
    assert_eq!(keys(&v, "stays"), ["studio", "chats", "code", "code-chats", "voices", "skills", "profile", "others"]);
    assert_eq!((text(&v, "removed", "engines").as_str(), text(&v, "stays", "voices").as_str(), text(&v, "stays", "skills").as_str(), text(&v, "stays", "code").as_str()), ("Engines downloaded for Chat, Image and video and Voice", "2 voices you cloned", "1 skill for Code that you wrote", "Your 2 Code projects"));
    assert_eq!(v["stays"].as_array().unwrap().last().unwrap()["more"], "mesh and my notes.txt");
    let home = pc.0.join("Northstar");
    let kept: Vec<String> = v["keep"].as_array().unwrap().iter().chain(v["models"]["keep"].as_array().unwrap()).map(|k| k["path"].as_str().unwrap().to_string()).collect();
    for k in ["Studio", "Chats", "Data", "Code", "voices-kept", "code-skills-kept", "code-chats-kept", "models-kept"] { assert!(kept.contains(&home.join(k).display().to_string()), "{k}: {kept:?}"); }
    assert!(kept.iter().any(|k| k.ends_with("chatterbox")) && !kept.iter().any(|k| k.contains("somebody")));
    // Not one word that only a programmer or the script would say.
    let all = v["removed"].as_array().unwrap().iter().chain(v["stays"].as_array().unwrap()).map(|x| x["text"].as_str().unwrap().to_string()).collect::<Vec<_>>().join(" ");
    for bad in ["you made", "creations", "plan", "llama", "scheduled", "NorthstarAgent", "\\", "firewall", "cache", "—"] { assert!(!all.contains(bad), "{bad}: {all}"); }
}
#[test]
fn names_of_the_script_and_the_page_are_the_same() {
    // Where the page says something will be is where the script puts it.
    let t = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../desktop/tools/uninstall.ps1")).unwrap();
    for (from, to) in [(r"$eng\audio\voices", "voices-kept"), (r"$eng\config\skills", "code-skills-kept"), (r"$eng\config\agent-profile.md", "agent-profile-kept.md"), (r"$eng\agent\home\data\opencode", "code-chats-kept"), (r"$eng\models", "models-kept"), (r"$eng\image-models", r"models-kept\image-models"), (r"$eng\audio\ace-step\checkpoints", r"models-kept\music"), (r"$eng\audio\voice\models", r"models-kept\voice")] { assert!(t.contains(&format!("@(\"{from}\", '{to}'")), "{from}"); }
}
#[test]
#[cfg(unix)]
fn a_link_is_not_counted_and_not_followed() {
    let pc = Pc::new();
    pc.put("big/a.gguf", 1_000_000).put("Northstar/Engine/models/x.gguf", 10);
    std::os::unix::fs::symlink(pc.0.join("big"), pc.0.join("Northstar/Engine/models/there")).unwrap();
    assert_eq!(count(&pc.at()).models, 10);
}
#[test]
fn a_word_starts_it_once_and_not_for_long() {
    let e = End::default();
    let (a, b) = (e.word().unwrap(), e.word().unwrap());
    assert!(a != b && a.len() == 32 && !e.used("") && !e.used(&a[1..]));
    assert!(e.used(&a), "another page that asked since takes nothing away");
    assert!(!e.used(&a) && !e.used(&b), "once, and then no older one either");
    let c = e.word().unwrap();
    e.words.lock().unwrap()[0].0 = Instant::now().checked_sub(WORD).unwrap();
    assert!(!e.used(&c), "too old");
    for _ in 0..100 { e.word().unwrap(); }
    assert!(e.words.lock().unwrap().len() <= 32);
}
#[test]
fn what_the_window_says_becomes_what_the_page_shows() {
    let is = |s: &str, w: &str| { let (v, c) = read(s, w); (v["state"].as_str().unwrap().to_string(), c) };
    assert_eq!(is("", ""), ("asking".into(), false));
    assert_eq!(is("", "open\nasking\n"), ("asking".into(), false));
    assert_eq!(is("", "open\n"), ("waiting".into(), false));
    assert_eq!(is("", "open\nwaiting\n"), ("waiting".into(), false), "it counts down before anything begins");
    assert_eq!(is("", "open\nwaiting\nno\nclosed\n"), ("no".into(), true), "canceled");
    assert_eq!(is("", "open\r\nasking\r\nno\r\n"), ("no".into(), false));
    assert_eq!(is("", "open\nasking\nno\nclosed\n"), ("no".into(), true));
    assert_eq!(is("", "open\nasking\nno\nasking\nrunning\nclosed\n"), ("running".into(), true), "the window may be closed while it goes on");
    let s = "{\"plan\":[{\"key\":\"stop\",\"text\":\"It stops\"},{\"key\":\"files\",\"text\":\"The files\"}]}\n{\"step\":\"stop\",\"is\":\"now\"}\n{\"step\":\"stop\",\"is\":\"done\"}\n{\"step\":\"files\",\"is\":\"now\"}\n{\"step\":\"files\",\"is\":\"do";
    let (v, _) = read(s, "open\nasking\nrunning\n");
    assert_eq!(v, json!({ "state": "running", "parts": [{ "key": "stop", "text": "It stops", "is": "done" }, { "key": "files", "text": "The files", "is": "now" }] }), "a half written line waits");
    assert_eq!(read(&format!("{}\n{{\"end\":\"good\"}}\n", s.rsplit_once('\n').unwrap().0), "running\n").0["good"], true);
    assert_eq!(is("{\"end\":\"no\",\"why\":\"x\"}\n", "asking\nrunning\n").0, "no");
}
