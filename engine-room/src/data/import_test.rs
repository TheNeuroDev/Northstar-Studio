//! The move into the store, on made-up data that is as untidy as real data gets.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::{tests::{Home, home, shut}, *};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use serde_json::{Value, json};

pub fn picture(n: usize, seed: u8) -> String { format!("data:image/png;base64,{}", B64.encode((0..n).map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed)).collect::<Vec<u8>>())) }
pub fn chat(id: &str, texts: &[&str]) -> Value { json!({ "id": id, "title": "Made up", "created": 1, "updated": 2, "temp": 0.7, "messages": texts.iter().enumerate().map(|(i, t)| json!({ "id": format!("m{i}"), "role": if i % 2 == 0 { "user" } else { "assistant" }, "text": t, "at": i })).collect::<Vec<_>>(), "extra": { "kept": [1, null, true] } }) }
const ODD: [&str; 8] = ["hello", "é ß 漢字 العربية עברית", "👩‍👩‍👧‍👦 🏳️‍🌈", "a\u{0}b\u{1f}\u{7f}", "\u{202e}right to left\u{202c}", "x\u{0301}\u{0323} ﷽", "\\ \" / </script> \r\n\t", "\u{feff}\u{fffd}\u{2028}"];
/// 1,000 chats, three pictures of 6 MB, notes, a gallery with deleted items, unknown settings, and broken files.
fn untidy(h: &Home, chats: usize) {
    for i in 0..chats {
        let n = i % 12;
        let texts: Vec<String> = (0..n).map(|k| format!("{} {i} {}", ODD[(i + k) % ODD.len()], "word ".repeat(k * 7))).collect();
        let mut c = chat(&format!("c_made{i:06}"), &texts.iter().map(String::as_str).collect::<Vec<_>>());
        if i % 50 == 1 { c["messages"][0]["images"] = json!([picture(2000 + i, i as u8), picture(3000, 7)]); } // the second one is the same in many chats
        if i % 400 == 1 { c["messages"][0]["images"] = json!([picture(4_500_000, i as u8)]); } // 6 MB as text
        if i % 97 == 0 { c["updated"] = json!("not a date"); }
        let mut t = c.to_string();
        if i % 31 == 0 { t = t.replacen("\"title\":\"Made up\"", "\"title\":\"cut \\ud83d\"", 1); }
        h.write(&format!("Chats/c_made{i:06}.json"), t);
    }
    h.write("Chats/c_broken01.json", "{\"id\":\"c_broken01\",\"messages\":[{\"role\":\"us");
    h.write("Chats/c_broken02.json", "");
    h.write("Chats/c_broken03.json", [0u8; 4096]);
    h.write("Chats/c_garbled1.json", b"{\"id\":\"c_garbled1\",\"title\":\"\xff\xfe\",\"messages\":[]}");
    h.write("Chats/c_nolist01.json", r#"{"id":"c_nolist01","messages":null}"#);
    h.write("Chats/.trash/c_deleted1.json", chat("c_deleted1", &["bye"]).to_string());
    h.write("Chats/.trash/c_made000001.json", chat("c_made000001", &["an older copy"]).to_string());
    h.write("Chats/memory.json", r#"{"enabled":true,"auto":false,"items":[{"id":"m_0123456789ab","text":"Likes short answers","at":5,"from":"chat","topic":"prefs","mine":1},{"text":"no number"},{"id":"m_0123456789ac","text":"é漢","at":6,"from":"code","topic":"odd"}],"later":{"x":1}}"#);
    let line = |i: usize| json!({ "id": format!("job_{i}-0"), "kind": "image", "file": format!("2026-12/p{i}.png"), "thumb": format!(".thumbs/2026-12/p{i}.png.jpg"), "prompt": ODD[i % ODD.len()], "duration": 2.50, "created": 1000 + i }).to_string();
    let mut g: Vec<String> = (0..40).map(line).collect();
    for i in 0..39 { h.write(&format!("Studio/2026-12/p{i}.png"), format!("picture {i}")); } // the last one's file is missing
    g[7] = format!("{}{}", &line(100)[..60], line(7)); // cut off by a power cut, with the next one glued to it
    g.push(line(5)); // the same number twice
    h.write("Studio/gallery.jsonl", g.join("\r\n") + "\r\n\r\n");
    h.write("Studio/.trash/2026-12_p50.png", "deleted");
    h.write("Studio/deleted.jsonl", format!("{}\r\nbroken\r\n", json!({ "at": 1_766_000_000_000i64, "pos": 3, "entry": serde_json::from_str::<Value>(&line(50)).unwrap(), "moved": [{ "rel": "2026-12/p50.png", "trash": "2026-12_p50.png" }] })));
    h.write("Engine/config/northstar.json", r#"{"publicHost":"studio.example.test","myOwn":true}"#);
    h.write("Engine/config/talk.json", "{broken");
    h.write("Engine/audio/voices/made up.wav", "voice");
}
/// Every file with its content and date.
fn all(dir: &Path) -> Vec<(PathBuf, String, SystemTime)> {
    let mut l = Vec::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() { let p = e.path(); if p.is_dir() { l.extend(all(&p)); } else { l.push((p.clone(), crate::sha256_hex(&std::fs::read(&p).unwrap()), e.metadata().unwrap().modified().unwrap())); } }
    l.sort();
    l
}
fn old(h: &Home) -> Vec<(PathBuf, String, SystemTime)> { ["Chats", "Studio", "Engine"].iter().flat_map(|d| all(&h.0.join(d))).collect() }

#[test]
fn a_thousand_chats_and_everything_else_come_over_and_are_the_same() {
    let h = home();
    untidy(&h, 1000);
    let before = old(&h);
    // The trial: a report, and nothing else.
    let (text, ok) = import::run(h.places(), true).unwrap();
    assert!(ok, "{text}");
    assert!(!h.0.join("Data").exists() && old(&h) == before && std::fs::read_dir(&h.0).unwrap().count() == 3, "a trial leaves nothing behind");
    // One that was ended in the middle left its folder. The next trial clears it, but no newer one and nothing of anybody else.
    let left = ["Northstar-trial-1700000000000".to_string(), format!("Northstar-trial-{}", now() - 60_000), "Northstar-trial-mine".to_string(), "Northstar-trial-2".to_string(), "Northstar-trial-1600000000000".to_string()];
    for f in &left { std::fs::create_dir_all(h.0.join(f).join("backups")).unwrap(); if !f.ends_with("1600000000000") { h.write(&format!("{f}/in-use"), ""); } }
    import::run(h.places(), true).unwrap();
    assert_eq!(left.each_ref().map(|f| h.0.join(f).exists()), [false, true, true, true, true]);
    // The move.
    let t = std::time::Instant::now();
    let (text, ok) = import::run(h.places(), false).unwrap();
    println!("{text}\n{:?}", t.elapsed());
    assert!(ok && old(&h) == before, "{text}");
    for part in ["1003", "everything that can be read is the same", "Chat files found, with the deleted ones: 1007.", "c_broken01: the file is broken", "c_broken02", "c_broken03", "c_garbled1: some letters", "c_made000001: an older copy", "a note without a text", "job_39-0: its file is missing", "gallery.jsonl: a line can't be read (60 letters)", "deleted.jsonl: a line can't be read", "myOwn in northstar.json", "config\\talk.json can't be read"] { assert!(text.contains(part), "{part}: {text}"); }
    // The full copy, byte by byte, with the cloned voices.
    let copy = std::fs::read_dir(h.0.join("Data/before")).unwrap().next().unwrap().unwrap().path();
    let same = |a: &str, b: &str| all(&h.0.join(a)).into_iter().map(|x| x.1).collect::<Vec<_>>() == all(&copy.join(b)).into_iter().map(|x| x.1).collect::<Vec<_>>();
    assert!(same("Chats", "Chats") && same("Engine/audio/voices", "cloned voices") && copy.join("Studio/deleted.jsonl").exists() && !copy.join("Studio/2026-12").exists() && copy.join("config/talk.json").exists());
    let d = h.open();
    assert!(import::done(&d).unwrap());
    let c = d.counts().unwrap();
    assert_eq!((c["chats"].as_i64(), c["memory"].as_i64(), c["gallery"].as_i64(), c["deleted"].as_i64()), (Some(1002), Some(2), Some(41), Some(2)));
    // The same picture in twenty chats is one file.
    let shared = crate::sha256_hex(&B64.decode(picture(3000, 7).split(',').nth(1).unwrap()).unwrap());
    let n: (i64, i64) = d.db().unwrap().query_row("SELECT count(*), count(DISTINCT file) FROM attachments WHERE hash = ?1", [&shared], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert!(n.0 > 10 && n.1 == 1, "{n:?}");
    // A chat that was deleted keeps its date, and what could not be read is kept too.
    let when: i64 = d.db().unwrap().query_row("SELECT at FROM deleted WHERE kind = 'chats'", [], |r| r.get(0)).unwrap();
    assert_eq!(when, ms(std::fs::metadata(h.0.join("Chats/.trash/c_deleted1.json")).unwrap().modified().unwrap()));
    assert_eq!(std::fs::read_dir(h.0.join("Data/unreadable")).unwrap().count(), 6);
    drop(d);
    // Once more: no doubles, and a full copy of its own, with one of the store.
    let (text, ok) = import::run(h.places(), false).unwrap();
    let d = h.open();
    let mut again = d.counts().unwrap();
    for k in ["bytes", "copies"] { again[k] = c[k].clone(); }
    assert!(ok && again == c, "{text}");
    assert_eq!((std::fs::read_dir(h.0.join("Data/before")).unwrap().count(), copies(&d.places).unwrap().len()), (2, 1));
}
#[test]
fn a_chat_with_a_literal_mark_or_a_strange_picture_comes_back_as_it_was() {
    let h = home();
    let d = h.open();
    let odd = json!({ "id": "c_marks001", "messages": [{ "text": "\u{1}ns-file:ab/x.png:data:", "a": ["\u{1}ns-file::y", { "b": picture(700, 1) }] }, { "text": format!("data:image/png;base64,{}=", "A".repeat(2000)), "c": format!("data:text/plain,{}", "x".repeat(2000)), "d": picture(1500, 2) }, 5, "text", null, [1]] });
    d.put(&d.db().unwrap(), "c_marks001", d.prepare(odd.clone()).unwrap()).unwrap();
    assert_eq!(d.chat("c_marks001", false).unwrap().unwrap(), (odd, vec![]));
    assert_eq!(d.counts().unwrap()["pictures"], 1);
}
#[test]
fn it_says_so_when_something_does_not_match_or_is_not_there() {
    let h = home();
    untidy(&h, 3);
    import::run(h.places(), false).unwrap();
    let d = h.open();
    d.db().unwrap().execute("UPDATE messages SET body = replace(body, 'word', 'wort') WHERE n = (SELECT min(n) FROM messages WHERE body LIKE '%word%')", []).unwrap();
    d.db().unwrap().execute("DELETE FROM gallery WHERE id = 'job_3-0'", []).unwrap();
    let off = d.compare().unwrap().1;
    assert!(off.len() == 2 && off[0].contains("chat c_made0") && off[1].contains("40 in the store, the first difference is at 38"), "{off:?}");
    drop(d);
    std::fs::remove_dir_all(h.0.join("Chats")).unwrap();
    assert!(import::run(h.places(), true).err().unwrap().0.contains("Is its drive on?"));
    h.write("Engine/config/paths.json", r#"{"chats":"D:\Chats"}"#);
    std::fs::create_dir(h.0.join("Chats")).unwrap();
    assert!(import::run(h.places(), true).err().unwrap().0.contains("Mend that file first"));
}
/// What the old gateway did while it was in charge again comes over at the next look.
#[test]
fn a_later_look_takes_over_what_changed_in_the_old_files() {
    let h = home();
    untidy(&h, 12);
    import::run(h.places(), false).unwrap();
    let d = h.open();
    // One chat goes on, a new one, one deleted, one that breaks.
    let mut c: Value = serde_json::from_str(&h.read("Chats/c_made000005.json")).unwrap();
    c["messages"].as_array_mut().unwrap().push(json!({ "id": "new", "role": "user", "text": "more" }));
    h.write("Chats/c_made000005.json", c.to_string());
    h.write("Chats/c_brandnew1.json", chat("c_brandnew1", &["new"]).to_string());
    std::fs::rename(h.0.join("Chats/c_made000006.json"), h.0.join("Chats/.trash/c_made000006.json")).unwrap();
    std::fs::rename(h.0.join("Chats/.trash/c_deleted1.json"), h.0.join("Chats/c_deleted1.json")).unwrap(); // and one put back
    let whole = h.read("Chats/c_made000007.json");
    h.write("Chats/c_made000007.json", &whole[..40]);
    // A note is taken out and one comes in; the switch is turned.
    h.write("Chats/memory.json", r#"{"enabled":false,"auto":false,"items":[{"id":"m_0123456789ac","text":"é漢","at":6,"from":"code","topic":"other"},{"id":"m_aaaaaaaaaaaa","text":"New","at":7,"from":"","topic":"about"}]}"#);
    // Two pictures: one deleted, one put back.
    let g = h.read("Studio/gallery.jsonl");
    let del = h.read("Studio/deleted.jsonl");
    let gone = g.lines().nth(2).unwrap();
    std::fs::rename(h.0.join("Studio/.trash/2026-12_p50.png"), h.0.join("Studio/2026-12/p50.png")).unwrap();
    let back: Value = serde_json::from_str(del.lines().next().unwrap()).unwrap();
    h.write("Studio/gallery.jsonl", g.lines().filter(|l| *l != gone).collect::<Vec<_>>().join("\r\n") + &back["entry"].to_string() + "\r\n");
    h.write("Studio/deleted.jsonl", json!({ "at": 1_766_000_000_001i64, "pos": 2, "entry": serde_json::from_str::<Value>(gone).unwrap(), "moved": [] }).to_string());
    let look = d.catch_up().unwrap();
    assert_eq!(d.chat("c_made000005", false).unwrap().unwrap().0, c);
    assert!(d.chat("c_deleted1", false).unwrap().is_some());
    assert!(d.chat("c_brandnew1", false).unwrap().is_some() && d.chat("c_made000006", false).unwrap().is_none() && d.chat("c_made000006", true).unwrap().is_some());
    assert_eq!(json::write(&d.chat("c_made000007", false).unwrap().unwrap().0), json::write(&json::read(whole.as_bytes()).unwrap().0));
    assert!(look.parts[0].problems.iter().any(|p| p.contains("c_made000007") && p.contains("still has the chat")), "{look:?}");
    assert_eq!(d.notes().unwrap().iter().map(|n| n["text"].as_str().unwrap().to_string()).collect::<Vec<_>>(), ["é漢", "New"]);
    assert_eq!(settings::get(&d.db().unwrap(), "memory", "enabled").unwrap(), Some(json!(false)));
    let ids: Vec<String> = d.gallery().unwrap().iter().map(|b| serde_json::from_str::<Value>(b).unwrap()["id"].as_str().unwrap().to_string()).collect();
    assert!(!ids.contains(&"job_2-0".to_string()) && ids.contains(&"job_50-0".to_string()) && ids.len() == 41, "{ids:?}");
    // Nothing changed since: nothing is read again.
    assert!(d.catch_up().unwrap().parts.iter().all(|p| p.taken == 0));
}
/// Review problem 33: a memory file that is empty for a moment must not take the notes with it for good.
#[test]
fn an_emptied_memory_file_leaves_the_notes_in_recently_deleted() {
    let h = home();
    untidy(&h, 1);
    import::run(h.places(), false).unwrap();
    let d = h.open();
    h.write("Chats/memory.json", "{\"enab");
    d.begin().unwrap();
    assert_eq!(d.notes().unwrap().len(), 2, "a file that can't be read changes nothing");
    h.write("Chats/memory.json", r#"{"enabled":true,"auto":true,"items":[]}"#);
    d.catch_up().unwrap();
    assert_eq!((d.notes().unwrap().len(), d.db().unwrap().query_row("SELECT count(*) FROM deleted WHERE kind = 'memory'", [], |r| r.get::<_, i64>(0)).unwrap()), (0, 2));
}
/// The page sends the whole chat at every save. Only what is new is written, and another branch is never touched.
#[test]
fn a_save_changes_only_the_branch_that_is_showing() {
    let h = home();
    let d = h.open();
    let save = |v: &Value| d.put(&d.db().unwrap(), "c_tree0001", d.prepare(v.clone()).unwrap()).unwrap();
    let rows = || d.db().unwrap().prepare("SELECT n, id FROM messages ORDER BY n").unwrap().query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).unwrap().map(Result::unwrap).collect::<Vec<_>>();
    let mut c = chat("c_tree0001", &["one", "two", "three", "four"]);
    save(&c);
    let first = rows();
    // An answer that grows: the same row.
    c["messages"][3]["text"] = json!("four and more");
    save(&c);
    assert_eq!(rows(), first);
    // A branch that the new Chat made at the second message.
    d.db().unwrap().execute("INSERT INTO messages(owner, chat, parent, id, role, body) SELECT owner, chat, parent, 'other', role, '{\"id\":\"other\"}' FROM messages WHERE id = 'm2'", []).unwrap();
    // "Try again" in today's page: the last two are replaced.
    c["messages"].as_array_mut().unwrap().truncate(2);
    c["messages"].as_array_mut().unwrap().push(json!({ "id": "m9", "role": "user", "text": "again" }));
    save(&c);
    assert_eq!(d.chat("c_tree0001", false).unwrap().unwrap().0, c);
    assert_eq!(rows().into_iter().map(|r| r.1).collect::<Vec<_>>(), ["m0", "m1", "other", "m9"]);
    // Emptied by the page: the other branch and what it hangs on are still there.
    c["messages"] = json!([]);
    save(&c);
    assert_eq!(rows().into_iter().map(|r| r.1).collect::<Vec<_>>(), ["m0", "m1", "other"]);
}
pub fn pictures(h: &Home) -> Vec<PathBuf> { list(&h.0.join("Data/attachments")).unwrap().iter().flat_map(|d| list(d).unwrap()).collect() }
/// Older than a day, so that the clean-up may take them.
pub fn age(h: &Home) { for p in pictures(h) { File::options().write(true).open(p).unwrap().set_modified(SystemTime::now() - Duration::from_secs(2 * 86_400)).unwrap(); } }
fn with_picture(id: &str, p: Value) -> Value { let mut c = chat(id, &["one", "two"]); c["messages"][0]["images"] = p; c }
fn put(d: &Data, c: &Value) { d.put(&d.db().unwrap(), c["id"].as_str().unwrap(), d.prepare(c.clone()).unwrap()).unwrap(); }

/// Each part of the comparison, taken out, makes this fail.
#[test]
fn the_comparison_sees_every_kind_of_difference() {
    let h = home();
    untidy(&h, 60);
    import::run(h.places(), false).unwrap();
    let d = h.open();
    assert_eq!(d.compare().unwrap().1, Vec::<String>::new());
    let sees = |change: &str, undo: &str, says: &str| {
        assert_eq!(d.db().unwrap().execute(change, []).unwrap(), 1, "{change}");
        let off = d.compare().unwrap().1;
        assert!(off.len() == 1 && off[0].contains(says), "{change}: {off:?}");
        d.db().unwrap().execute(undo, []).unwrap();
        assert_eq!(d.compare().unwrap().1, Vec::<String>::new());
    };
    sees("UPDATE memory SET body = replace(body, 'short', 'long') WHERE n = 1", "UPDATE memory SET body = replace(body, 'long', 'short') WHERE n = 1", "memory notes are not the same");
    sees("UPDATE memory SET owner = 1, id = 'x', body = replace(body, '0123456789ac', '0123456789ad') WHERE n = 2", "UPDATE memory SET body = replace(body, '0123456789ad', '0123456789ac') WHERE n = 2", "memory notes are not the same");
    sees("UPDATE deleted SET at = at + 1 WHERE kind = 'gallery'", "UPDATE deleted SET at = at - 1 WHERE kind = 'gallery'", "the deleted item job_50-0 or its date");
    sees("UPDATE gallery SET hash = 'x' || hash WHERE id = 'job_50-0'", "UPDATE gallery SET hash = substr(hash, 2) WHERE id = 'job_50-0'", "the deleted item job_50-0");
    sees("UPDATE gallery SET body = replace(body, 'image', 'video') WHERE id = 'job_3-0'", "UPDATE gallery SET body = replace(body, 'video', 'image') WHERE id = 'job_3-0'", "the gallery's list is not the same");
    sees("UPDATE settings SET value = 'false' WHERE name = 'myOwn'", "UPDATE settings SET value = 'true' WHERE name = 'myOwn'", "the setting myOwn in northstar.json");
    sees("UPDATE settings SET value = 'true' WHERE file = 'memory' AND name = 'auto'", "UPDATE settings SET value = 'false' WHERE file = 'memory' AND name = 'auto'", "the setting auto in memory.json");
    sees("UPDATE settings SET value = '{}' WHERE file = 'memory' AND name = 'later'", "UPDATE settings SET value = '{\"x\":1}' WHERE file = 'memory' AND name = 'later'", "the setting later in memory.json");
    // One letter of a picture in the store: the disk changed it, and the old file still has it as it was. It comes back from there.
    let p = pictures(&h).remove(0);
    let was = std::fs::read(&p).unwrap();
    let mut b = was.clone();
    b[100] ^= 1;
    std::fs::write(&p, &b).unwrap();
    assert!(d.compare().unwrap().1.is_empty() && std::fs::read(p.with_extension("damaged")).unwrap() == b && std::fs::read(&p).unwrap().len() == b.len());
    // Another picture in its place, sealed as it should be.
    let name = p.strip_prefix(h.0.join("Data")).unwrap().to_str().unwrap().replace('\\', "/");
    let content = d.read_sealed(&name).unwrap().unwrap();
    let mut b = content.clone();
    b[100] ^= 1;
    d.write_sealed(&name, &b).unwrap();
    assert!(d.compare().unwrap().1.iter().any(|l| l.starts_with("chat c_made")));
    std::fs::write(&p, &was).unwrap();
    // A picture that is gone from the store comes back from the old file. If that can't be written, nothing is called the same.
    std::fs::remove_file(&p).unwrap();
    assert!(d.compare().unwrap().1.is_empty() && d.read_sealed(&name).unwrap().unwrap() == content);
    std::fs::remove_file(&p).unwrap();
    std::fs::create_dir_all(p.join("in the way")).unwrap();
    assert!(d.compare().is_err());
    std::fs::remove_dir_all(&p).unwrap();
    // A chat that no file knows.
    put(&d, &chat("c_nofile001", &["x"]));
    assert!(d.compare().unwrap().1[0].contains("c_nofile001 is in the store and has no file"));
}
/// Nothing is passed over in silence, and what can't be listed is no empty folder.
#[test]
fn the_report_names_what_it_does_not_take() {
    let h = home();
    h.write("Chats/c_normal0001.json", chat("c_normal0001", &["a"]).to_string());
    h.write("Chats/c_normal0001.sync-conflict-20261212-101010-ABCDEFG.json", "{}");
    h.write("Chats/.trash/c_normal0001 (1).json", "{}");
    h.write("Studio/gallery.sync-conflict-20261212-101010-ABCDEFG.jsonl", "{}");
    File::options().write(true).open(h.0.join("Chats/c_normal0001.json")).unwrap().set_modified(UNIX_EPOCH - Duration::from_secs(100_000)).unwrap(); // a wrong clock
    let (t, ok) = import::run(h.places(), true).unwrap();
    for part in ["Not taken over (3)", "Chats\\c_normal0001.sync-conflict-2026", "Chats\\.trash\\c_normal0001 (1).json", "Studio\\gallery.sync-conflict", "the deleted ones: 1."] { assert!(ok && t.contains(part), "{part}: {t}"); }
    import::run(h.places(), false).unwrap();
    let copy = list(&h.0.join("Data/before")).unwrap().remove(0);
    for f in ["Chats/c_normal0001.sync-conflict-20261212-101010-ABCDEFG.json", "Chats/.trash/c_normal0001 (1).json", "Studio/gallery.sync-conflict-20261212-101010-ABCDEFG.jsonl"] { assert!(copy.join(f).exists(), "{f}"); }
    let s = shut(h.0.join("Chats/c_normal0001.json"));
    assert!(import::run(h.places(), true).is_err());
    drop(s);
    #[cfg(unix)]
    { let _s = shut(h.0.join("Chats")); assert!(import::run(h.places(), true).is_err()); }
}
#[test]
fn a_picture_that_can_not_be_read_now_is_an_error_and_never_empty() {
    let h = home();
    let c = with_picture("c_moment001", json!([picture(3000, 1)]));
    h.write("Chats/c_moment001.json", c.to_string());
    import::run(h.places(), false).unwrap();
    let d = h.open();
    let s = shut(pictures(&h).remove(0));
    assert!(d.chat("c_moment001", false).is_err());
    drop(s);
    // Gone from the store's folder: the old file has it.
    std::fs::remove_file(pictures(&h).remove(0)).unwrap();
    assert_eq!((d.chat("c_moment001", false).unwrap().unwrap(), pictures(&h).len()), ((c, vec![]), 1));
    // Gone on both sides: the chat still opens, and says so.
    std::fs::remove_file(pictures(&h).remove(0)).unwrap();
    std::fs::remove_file(h.0.join("Chats/c_moment001.json")).unwrap();
    let (v, missing) = d.chat("c_moment001", false).unwrap().unwrap();
    assert_eq!((v["messages"][0]["images"][0].as_str(), missing.len()), (Some(""), 1));
}
#[test]
fn a_copied_chat_file_never_writes_over_the_original() {
    let h = home();
    h.write("Chats/c_first00001.json", chat("c_first00001", &["the original", "with", "more"]).to_string());
    h.write("Chats/c_first00001copy.json", chat("c_first00001", &["an early copy"]).to_string());
    h.write("Chats/c_nonumber01.json", r#"{"title":"no number at all","messages":[]}"#);
    let (t, ok) = import::run(h.places(), false).unwrap();
    assert!(ok, "{t}");
    let d = h.open();
    assert_eq!((d.chat("c_first00001copy", false).unwrap().unwrap().0["id"].clone(), d.chat("c_nonumber01", false).unwrap().unwrap().0["id"].clone()), (json!("c_first00001copy"), json!("c_nonumber01")));
}
#[test]
fn a_list_that_can_not_be_read_now_is_no_empty_list() {
    let h = home();
    untidy(&h, 3);
    import::run(h.places(), false).unwrap();
    for f in ["Studio/gallery.jsonl", "Studio/deleted.jsonl", "Chats/memory.json"] {
        let d = h.open();
        h.write(f, h.read(f) + "\r\n");
        let s = shut(h.0.join(f));
        assert!(d.catch_up().is_err() && d.compare().is_err(), "{f}");
        drop(s);
        d.catch_up().unwrap();
        assert_eq!(d.compare().unwrap().1, Vec::<String>::new());
    }
}
#[test]
fn the_same_new_picture_written_twice_at_once() {
    let h = home();
    let d = h.open();
    for i in 0..60u8 {
        let c = with_picture("c_twice00001", json!([picture(400_000, i)]));
        let b = std::sync::Barrier::new(4);
        std::thread::scope(|s| for _ in 0..4 { s.spawn(|| { b.wait(); d.prepare(c.clone()).unwrap(); }); });
        put(&d, &c);
        assert_eq!(d.chat("c_twice00001", false).unwrap().unwrap(), (c, vec![]));
    }
}

/// A file that a backup or a virus scanner holds for a moment is waited for; the full copy doesn't give up at once.
#[test]
fn the_full_copy_waits_for_a_file_that_is_just_being_read() {
    let h = home();
    h.write("Chats/c_moment0001.json", chat("c_moment0001", &["a"]).to_string());
    let s = shut(h.0.join("Chats/c_moment0001.json"));
    let t = std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(200)); drop(s); });
    let r = import::run(h.places(), false);
    t.join().unwrap();
    assert!(r.unwrap().1);
}
