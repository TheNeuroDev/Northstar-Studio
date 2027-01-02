#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::*;

#[test]
fn what_can_be_picked() {
    let p = |v: Value| Pick::read(&v).map(|p| Value::Object(p.0));
    assert_eq!(p(json!({ "models": ["a"], "gallery": true })), Some(json!({ "store": false, "gallery": true, "code": false, "voices": false, "models": ["a"], "engines": false })));
    assert_eq!(p(json!({ "models": [], "store": ["x"] })).unwrap()["store"], false);
    for bad in [json!([]), json!({ "other": true }), json!({ "code": "all" }), json!({ "code": [1] }), json!({ "code": ["x".repeat(1001)] })] { assert!(p(bad.clone()).is_none(), "{bad}"); }
    let first = Pick::of(&Map::new());
    assert!(first.any("store") && first.has("gallery", "gallery") && !first.any("models") && !first.any("engines") && first.large());
    assert!(!Pick::read(&json!({ "store": true })).unwrap().large());
}
/// What an engine keeps of a person's work in its own folder never goes along in readable text.
#[test]
fn what_is_private_in_an_engines_folder() {
    for yes in ["clip/home/autoclip.db", "clip/home/media", "clip/home/work", "audio/ace-step/.cache", "audio/ace-step/gradio_outputs", "audio/ace-step/outputs", "llama.cpp/x.log", "cad/.venv/Lib/__pycache__", "Clip/Home/exports"] { assert!(private(yes), "{yes}"); }
    for no in ["clip/home", "clip/home/config.json", "clip/home/models", "clip/home/models/face.onnx", "clip/src/home/a.py", "audio/ace-step/acestep/output.py", "audio/ace-step/.venv", "llama.cpp/llama-server.exe"] { assert!(!private(no), "{no}"); }
}
#[test]
fn a_list_of_checksums_as_others_write_it() {
    let s = "ab".repeat(32);
    let t = format!("\u{feff}{s} *llm/a b.gguf\r\n{} llm/sub\\c.gguf\n{s} *../../evil\nnot a line\n{s} *C:/x\n", s.to_uppercase());
    assert_eq!(read_sums("models", &t), [("models/llm/a b.gguf".to_string(), s.clone()), ("models/llm/sub/c.gguf".into(), s)]);
}
/// Nothing from a made-up sealed list leads out of its folder.
#[test]
fn names_and_places_in_a_list() {
    let s = "0a".repeat(32);
    let ok = |name: &str, at: &str| Line::read(&json!({ "name": name, "bytes": 1, "ms": 1, "sha256": s, "at": at })).is_some();
    assert!(ok("code/a/b.txt", &format!("0a/{s}")) && ok("models/llm/a.gguf", ""));
    for (n, a) in [("../a", ""), ("code/../../a", ""), ("C:/a", ""), ("code/a", "0a/../../x"), ("code/a", &format!("ff/{s}")), ("", "")] { assert!(!ok(n, a), "{n} {a}"); }
}
#[test]
fn how_much_of_each_kind_is_in_a_list() {
    let l: Vec<Line> = ["gallery/gallery.jsonl", "gallery/files/2026-12/a.png", "gallery/files/.thumbs/2026-12/a.png.jpg", "code/one/a", "code/one/b", "code/two/a", "voices/v.wav", "skills/s/SKILL.md", "skills/s/more.md", "models/llm/a-00001-of-00002.gguf", "models/llm/a-00002-of-00002.gguf", "models/voice/x/1", "models/voice/x/2", "models/image-settings.json", "engines/sd/sd-server", "engines/sd/a.dll", "engines/tools/uv/uv"].iter().map(|n| Line { name: n.to_string(), bytes: 10, ms: 0, sha256: String::new(), seen: 0, at: String::new() }).collect();
    assert_eq!(["gallery", "code", "voices", "models", "engines"].map(|k| count(k, l.iter())), [(1, 30), (2, 30), (2, 30), (2, 50), (1, 30)]);
}
#[test]
fn a_backup_on_a_drive_that_has_the_name_already() {
    let d = std::env::temp_dir().join(format!("ns-kept-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join(NAME)).unwrap();
    assert_eq!(own(&d, "me").unwrap(), d.join(NAME), "an empty folder: cut off before it had its mark");
    std::fs::write(d.join(NAME).join(MARK), json!({ "northstar": "backup files", "store": "you" }).to_string()).unwrap();
    assert_eq!(own(&d, "me").unwrap(), d.join(format!("{NAME} (2)")));
    assert_eq!(own(&d, "you").unwrap(), d.join(NAME));
    std::fs::remove_dir_all(&d).unwrap();
}

/// Whatever somebody has set, no file waits longer than a month to be read again, and a backup that follows right after another reads nothing.
#[test]
fn every_file_has_its_turn_within_a_month() {
    const DAY: i64 = 86_400_000;
    for sizes in [vec![100u64; 50], vec![1, 1, 1, 1_000_000, 1, 1], vec![0, 0, 0], (1..40).map(|n| n * n * 1000).collect()] {
        for step in [1, 2, 7, 10, 14, 16, 19, 20, 29, 30] {
            let (mut l, mut now, mut most) = (sizes.iter().map(|n| (*n, 0i64)).collect::<Vec<_>>(), 0, 0);
            for _ in 0..120 / step + 2 {
                now += step * DAY;
                assert!(l.iter().all(|x| now - x.1 <= 30 * DAY), "every {step} days: {l:?}");
                let i = turn(&l, step * DAY, now, 30 * DAY);
                most = most.max(i.len());
                for i in i { l[i].1 = now; }
            }
            if step == 1 && sizes.len() == 50 { assert!(most < 10, "a day's share is small: {most}"); }
        }
        assert!(turn(&sizes.iter().map(|n| (*n, 1000)).collect::<Vec<_>>(), 0, 2000, 30 * DAY).is_empty());
        assert_eq!(turn(&[(5, 900), (5, 0), (5, 950)], 0, 1000, 30 * DAY).len(), 0);
        assert_eq!(turn(&[(5, 40 * DAY), (5, 0), (5, 40 * DAY)], 0, 41 * DAY, 30 * DAY), [1], "one that was never read, or was damaged");
    }
}
#[test]
fn how_much_has_to_be_free() {
    assert_eq!(room([(5, 0, 0), (4097, 0, 0)].into_iter(), 4096), 3 * 4096, "whole blocks");
    assert_eq!(room([(100, 60, 0)].into_iter(), 1), 40, "half of it is there");
    assert_eq!(room([(100, 0, 90), (100, 0, 90)].into_iter(), 1), 110, "the old one goes only when the new one is there");
    assert_eq!(room(std::iter::empty(), 4096), 0);
}
