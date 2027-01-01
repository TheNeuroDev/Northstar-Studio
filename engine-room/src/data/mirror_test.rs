//! Going back: the old files say the same as the store after every change, and going forward again finds what the old gateway did.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::{import_test::{chat, picture, pictures}, tests::{Home, home, raw, shut, stuck}, *};
use serde_json::{Value, json};

fn say(l: &[&str]) -> Vec<String> { l.iter().map(|s| s.to_string()).collect() }
/// A home with a chat, notes and three pictures, moved into the store.
fn moved(h: &Home) -> Data {
    let mut c = chat("c_first0001", &["one", "two"]);
    c["messages"][0]["images"] = json!([picture(3000, 1)]);
    h.write("Chats/c_first0001.json", c.to_string());
    h.write("Chats/memory.json", r#"{"enabled":true,"auto":true,"items":[{"id":"m_0123456789ab","text":"One","at":5,"from":"chat","topic":"prefs","mine":1}],"later":{"x":1}}"#);
    for i in 1..=3 { h.write(&format!("Studio/2026-12/p{i}.png"), format!("image {i}")); }
    h.write("Studio/gallery.jsonl", (1..=3).map(|i| json!({ "id": format!("j{i}-0"), "file": format!("2026-12/p{i}.png"), "created": i }).to_string() + "\r\n").collect::<String>());
    import::run(h.places(), false).unwrap();
    let d = h.open();
    d.begin().unwrap();
    d
}
/// Every old file against the store.
fn current(d: &Data) { let (_, off) = d.compare().unwrap(); assert!(off.is_empty(), "{off:?}"); assert_eq!(d.waiting().unwrap(), say(&[])); }

#[test]
fn every_change_is_in_the_old_files_too() {
    let h = home();
    let d = moved(&h);
    current(&d);
    let mut c: Value = serde_json::from_str(&h.read("Chats/c_first0001.json")).unwrap();
    c["messages"].as_array_mut().unwrap().push(json!({ "id": "m2", "role": "user", "text": "three \u{1f600}" }));
    assert!(d.save_chat(c.to_string().as_bytes()).unwrap());
    assert_eq!(serde_json::from_str::<Value>(&h.read("Chats/c_first0001.json")).unwrap(), c);
    d.save_chat(chat("c_second001", &["x"]).to_string().as_bytes()).unwrap();
    d.delete_chats(&say(&["c_first0001"])).unwrap();
    assert!(!h.0.join("Chats/c_first0001.json").exists() && serde_json::from_str::<Value>(&h.read("Chats/.trash/c_first0001.json")).unwrap() == c);
    current(&d);
    d.restore("chats", &say(&["c_first0001"])).unwrap();
    assert!(!h.0.join("Chats/.trash/c_first0001.json").exists());
    current(&d);
    assert!(d.change_memory("add", &json!({ "text": "Two" }), false).unwrap().is_ok());
    let m: Value = serde_json::from_str(&h.read("Chats/memory.json")).unwrap();
    assert_eq!((m["items"][0]["mine"].clone(), m["items"][1]["text"].clone(), m["later"]["x"].clone(), m.as_object().unwrap().keys().take(3).cloned().collect::<Vec<_>>()), (json!(1), json!("Two"), json!(1), say(&["enabled", "auto", "items"])));
    d.delete_items(&say(&["j2-0"])).unwrap();
    assert_eq!((h.read("Studio/gallery.jsonl").lines().count(), h.read("Studio/deleted.jsonl").lines().count()), (2, 1));
    let n: Value = serde_json::from_str(h.read("Studio/deleted.jsonl").trim()).unwrap();
    assert_eq!((n["entry"]["id"].clone(), n["moved"][0].clone()), (json!("j2-0"), json!({ "rel": "2026-12/p2.png", "trash": "2026-12_p2.png" })));
    current(&d);
    d.restore("gallery", &say(&["j2-0"])).unwrap();
    assert_eq!(h.read("Studio/gallery.jsonl").lines().nth(1).unwrap(), r#"{"id":"j2-0","file":"2026-12/p2.png","created":2}"#);
    current(&d);
}
#[test]
fn an_old_file_that_can_not_be_written_now_is_written_later() {
    let h = home();
    let d = moved(&h);
    // A folder stands where the file goes: as if another program held it.
    let (block, older) = (h.0.join("Chats/c_first0001.json"), h.0.join("older"));
    std::fs::rename(&block, &older).unwrap();
    std::fs::create_dir_all(block.join("x")).unwrap();
    let c = chat("c_first0001", &["one", "two", "three"]);
    assert!(d.save_chat(c.to_string().as_bytes()).unwrap(), "the save itself counts");
    assert_eq!((d.waiting().unwrap(), d.counts().unwrap()["behind"].as_i64()), (say(&["chats/c_first0001"]), Some(1)));
    drop(d);
    std::fs::remove_dir_all(&block).unwrap();
    std::fs::rename(&older, &block).unwrap();
    // The next start does it, and doesn't take the older file for a newer one.
    let d = h.open();
    d.begin().unwrap();
    assert_eq!(serde_json::from_str::<Value>(&h.read("Chats/c_first0001.json")).unwrap(), c);
    current(&d);
}
#[test]
fn a_file_that_vanished_or_broke_is_written_again_from_the_store() {
    let h = home();
    let d = moved(&h);
    let was = h.read("Chats/c_first0001.json");
    for how in ["", "{\"id\":\"c_fir"] {
        if how.is_empty() { std::fs::remove_file(h.0.join("Chats/c_first0001.json")).unwrap(); } else { h.write("Chats/c_first0001.json", how); }
        d.begin().unwrap();
        assert_eq!(h.read("Chats/c_first0001.json"), was);
    }
    h.write("Chats/memory.json", "");
    let g = h.read("Studio/gallery.jsonl");
    h.write("Studio/gallery.jsonl", g.lines().take(1).collect::<String>());
    d.begin().unwrap();
    assert!(h.read("Chats/memory.json").contains("\"One\"") && h.read("Studio/gallery.jsonl") == g);
    current(&d);
}
/// The program ended after the store was changed and before the old file was. Then the old gateway went on alone, and forward again.
#[test]
fn both_sides_changed_and_nothing_is_lost() {
    let h = home();
    let d = moved(&h);
    let base: Value = serde_json::from_str(&h.read("Chats/c_first0001.json")).unwrap();
    let with = |id: &str, text: &str| { let mut c = base.clone(); c["messages"].as_array_mut().unwrap().push(json!({ "id": id, "role": "user", "text": text })); c };
    // The store only: as if the program ended right here.
    let only_store = |v: &Value| { let id = v["id"].as_str().unwrap(); let mut c = d.db().unwrap(); let t = c.transaction().unwrap(); d.put(&t, id, d.prepare(v.clone()).unwrap()).unwrap(); d.behind(&t, &format!("chats/{id}")).unwrap(); t.commit().unwrap(); };
    let mut again = chat("c_second001", &["x", "y"]);
    d.save_chat(again.to_string().as_bytes()).unwrap();
    only_store(&with("a", "from the store"));
    h.write("Chats/c_first0001.json", with("b", "from the old gateway").to_string());
    // The same for a second chat, but there the page sent it again to the old gateway: that is no other version.
    again["messages"].as_array_mut().unwrap().push(json!({ "id": "c", "role": "user", "text": "z" }));
    only_store(&again);
    h.write("Chats/c_second001.json", again.to_string());
    // A note on each side.
    { let c = d.db().unwrap(); memory::put_note(&c, &json!({ "id": "m_aaaaaaaaaaaa", "text": "Store", "at": 1, "from": "", "topic": "other" })).unwrap(); d.behind(&c, "memory.json").unwrap(); }
    h.write("Chats/memory.json", r#"{"enabled":true,"auto":true,"items":[{"id":"m_0123456789ab","text":"One","at":5,"from":"chat","topic":"prefs","mine":1},{"id":"m_bbbbbbbbbbbb","text":"Old","at":2,"from":"","topic":"other"}]}"#);
    // A picture deleted in the store and its file moved; the old gateway adds a new one to its own list.
    { let c = d.db().unwrap(); let n: i64 = c.query_row("SELECT n FROM gallery WHERE id = 'j1-0'", [], |r| r.get(0)).unwrap(); gallery::mark_deleted(&c, "gallery", n, now(), &json!({ "moved": [{ "rel": "2026-12/p1.png", "trash": "2026-12_p1.png" }] })).unwrap(); }
    d.settle().unwrap();
    h.write("Studio/2026-12/p9.png", "image 9");
    h.write("Studio/gallery.jsonl", h.read("Studio/gallery.jsonl") + &json!({ "id": "j9-0", "file": "2026-12/p9.png", "created": 9 }).to_string() + "\r\n");
    drop(d);
    let d = h.open();
    d.begin().unwrap();
    assert_eq!(d.chat("c_first0001", false).unwrap().unwrap().0["messages"][2], with("b", "from the old gateway")["messages"][2]);
    assert_eq!(d.chat("c_first0001", false).unwrap().unwrap().0, with("b", "from the old gateway"));
    let list: Value = serde_json::from_str(&d.chat_list().unwrap()).unwrap();
    let other = list["chats"].as_array().unwrap().iter().find(|c| c["title"] == "Made up (other version)").unwrap();
    let other = d.chat(other["id"].as_str().unwrap(), false).unwrap().unwrap().0;
    assert_eq!((other["messages"][2]["text"].clone(), other["messages"][0].clone()), (json!("from the store"), base["messages"][0].clone()));
    assert_eq!(list["chats"].as_array().unwrap().len(), 3);
    assert_eq!(d.notes().unwrap().iter().map(|n| n["text"].as_str().unwrap().to_string()).collect::<Vec<_>>(), ["One", "Store", "Old"]);
    let g: Vec<String> = d.gallery().unwrap().iter().map(|b| serde_json::from_str::<Value>(b).unwrap()["id"].as_str().unwrap().to_string()).collect();
    assert_eq!(g, ["j9-0", "j3-0", "j2-0"]);
    current(&d);
}
/// What the old gateway made while the store was in use is in the old list before the next start hands over to it.
#[test]
fn the_file_of_new_pictures_is_closed_at_a_start() {
    let h = home();
    let d = moved(&h);
    h.write("Studio/2026-12/p4.png", "image 4");
    h.write("Studio/gallery-new.jsonl", json!({ "id": "j4-0", "file": "2026-12/p4.png", "created": 4 }).to_string() + "\r\n");
    d.take_new().unwrap();
    d.delete_items(&say(&["j3-0"])).unwrap();
    drop(d);
    let d = h.open();
    d.begin().unwrap();
    assert!(!h.0.join("Studio/gallery-new.jsonl").exists());
    assert_eq!(h.read("Studio/gallery.jsonl").lines().map(|l| l[7..11].to_string()).collect::<Vec<_>>(), ["j1-0", "j2-0", "j4-0"]);
    current(&d);
    h.write("Studio/2026-12/p5.png", "image 5");
    h.write("Studio/gallery-new.jsonl", json!({ "id": "j5-0", "file": "2026-12/p5.png", "created": 5 }).to_string() + "\r\n");
    assert_eq!((d.take_new().unwrap(), d.gallery().unwrap().len()), (1, 4));
}
#[test]
fn after_thirty_days_the_old_files_forget_it_too() {
    let h = home();
    let d = moved(&h);
    d.delete_items(&say(&["j2-0"])).unwrap();
    d.delete_chats(&say(&["c_first0001"])).unwrap();
    d.db().unwrap().execute("UPDATE deleted SET at = at - ?1", [31 * DAY]).unwrap();
    d.daily().unwrap();
    assert!(!h.0.join("Chats/.trash/c_first0001.json").exists() && !h.0.join("Studio/.trash/2026-12_p2.png").exists() && h.read("Studio/deleted.jsonl").is_empty());
    current(&d);
    d.begin().unwrap();
    assert_eq!((d.gallery().unwrap().len(), d.counts().unwrap()["chats"].as_i64()), (2, Some(0)));
}
/// Many chats at once: each other version gets a number of its own, and the start doesn't fail.
#[test]
fn thirty_chats_that_changed_on_both_sides() {
    let h = home();
    let d = moved(&h);
    for i in 0..30 {
        let id = format!("c_both{i:04}");
        d.save_chat(chat(&id, &["one", "store"]).to_string().as_bytes()).unwrap();
        let mut c = chat(&id, &["one"]);
        c["messages"].as_array_mut().unwrap().push(json!({ "id": "other", "role": "user", "text": "old gateway" }));
        h.write(&format!("Chats/{id}.json"), c.to_string());
    }
    for i in 0..30 { d.behind(&d.db().unwrap(), &format!("chats/c_both{i:04}")).unwrap(); } // as if the program ended before it wrote any of them
    drop(d);
    let d = h.open();
    d.begin().unwrap();
    let list: Value = serde_json::from_str(&d.chat_list().unwrap()).unwrap();
    assert_eq!((list["chats"].as_array().unwrap().len(), list["chats"].as_array().unwrap().iter().filter(|c| c["title"] == "Made up (other version)").count()), (61, 30));
    current(&d);
}
/// A picture nobody uses any more is cleaned away, but not in the moment a new save takes it again.
#[test]
fn a_picture_that_is_taken_again_is_not_cleaned_away() {
    let h = home();
    let d = moved(&h);
    let mut c = chat("c_again00001", &["look"]);
    c["messages"][0]["images"] = json!([picture(3000, 7)]);
    drop(d.prepare(c.clone()).unwrap()); // written, and then nobody took it
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3 * 86_400);
    for a in std::fs::read_dir(h.places().data.join("attachments")).unwrap().flatten() { for f in std::fs::read_dir(a.path()).unwrap().flatten() { std::fs::File::options().write(true).open(f.path()).unwrap().set_modified(old).unwrap(); } }
    let ready = d.prepare(c.clone()).unwrap();
    d.prune().unwrap();
    { let c = d.db().unwrap(); d.put(&c, "c_again00001", ready).unwrap(); }
    assert_eq!(d.chat("c_again00001", false).unwrap().unwrap(), (c, vec![]));
}
/// As if the program ended right after the store was changed, before the old file was written.
fn only_store(d: &Data, v: &Value) { let id = v["id"].as_str().unwrap(); let mut c = d.db().unwrap(); let t = c.transaction().unwrap(); d.put(&t, id, d.prepare(v.clone()).unwrap()).unwrap(); d.behind(&t, &format!("chats/{id}")).unwrap(); t.commit().unwrap(); }
fn and(c: &Value, id: &str, text: &str) -> Value { let mut c = c.clone(); c["messages"].as_array_mut().unwrap().push(json!({ "id": id, "role": "user", "text": text })); c }
fn old(h: &Home, name: &str) -> Value { json::read(h.read(name).as_bytes()).unwrap().0 }
/// Every message in the store, whichever chat or branch it is in.
fn everything(d: &Data) -> String { d.db().unwrap().prepare("SELECT body FROM messages").unwrap().query_map([], |r| r.get::<_, String>(0)).unwrap().map(Result::unwrap).collect::<Vec<_>>().join("\n") }

/// The picture can't be read while the old file is written: the old file stays whole and counts as behind until it can.
#[test]
fn an_old_file_is_never_written_without_its_picture() {
    let h = home();
    let d = moved(&h);
    let c = old(&h, "Chats/c_first0001.json");
    let n = and(&c, "new", "the new message");
    let s = shut(pictures(&h).remove(0));
    only_store(&d, &n);
    d.write_old().unwrap();
    assert_eq!((old(&h, "Chats/c_first0001.json"), d.waiting().unwrap()), (c.clone(), say(&["chats/c_first0001"])));
    drop(s);
    d.write_old().unwrap();
    assert_eq!(old(&h, "Chats/c_first0001.json"), n);
    current(&d);
    // Gone from the store's folder: it comes back from the old file, also when the chat is deleted.
    std::fs::remove_file(pictures(&h).remove(0)).unwrap();
    d.delete_chats(&say(&["c_first0001"])).unwrap();
    assert_eq!(old(&h, "Chats/.trash/c_first0001.json"), n);
    std::fs::remove_file(pictures(&h).remove(0)).unwrap();
    d.restore("chats", &say(&["c_first0001"])).unwrap();
    assert_eq!((old(&h, "Chats/c_first0001.json"), pictures(&h).len()), (n, 1));
    current(&d);
}
#[test]
fn an_answer_that_was_longer_in_the_store_is_kept() {
    let h = home();
    let d = moved(&h);
    let base = chat("c_longer0001", &["question", "a begin"]);
    let longer = |t: &str| { let mut c = base.clone(); c["messages"][1]["text"] = json!(t); c };
    let mut other = chat("c_longer0002", &["question", "a begin"]);
    let mut named = chat("c_longer0003", &["x"]);
    for c in [&base, &other, &named] { d.save_chat(c.to_string().as_bytes()).unwrap(); }
    only_store(&d, &longer("a begin and the whole long answer"));
    h.write("Chats/c_longer0001.json", and(&base, "n", "next").to_string());
    // The other way round it is one answer that went on: no second version.
    only_store(&d, &other);
    other["messages"][1]["text"] = json!("a begin and more");
    h.write("Chats/c_longer0002.json", other.to_string());
    // Only the title is different.
    named["title"] = json!("My title");
    only_store(&d, &named);
    h.write("Chats/c_longer0003.json", and(&chat("c_longer0003", &["x"]), "n", "next").to_string());
    drop(d);
    let d = h.open();
    d.begin().unwrap();
    assert!(everything(&d).contains("whole long answer"));
    let l = d.chat_list().unwrap();
    assert_eq!((l.matches("(other version)").count(), l.contains("My title (other version)")), (2, true), "{l}");
    current(&d);
}
/// A title that ends in half an emoji, on both sides: the list still opens.
#[test]
fn half_an_emoji_in_the_title_and_two_versions() {
    let h = home();
    let d = moved(&h);
    let raw = |id: &str| format!(r#"{{"id":"c_halfemoji1","title":"cut \ud83d","updated":3,"messages":[{{"id":"a","role":"user","text":"x"}},{{"id":"{id}","role":"user","text":"{id}"}}]}}"#);
    d.save_chat(raw("store").as_bytes()).unwrap();
    d.behind(&d.db().unwrap(), "chats/c_halfemoji1").unwrap();
    h.write("Chats/c_halfemoji1.json", raw("old"));
    drop(d);
    let d = h.open();
    d.begin().unwrap();
    assert!(d.chat_list().unwrap().contains(r#""title":"cut \ud83d (other version)""#));
    current(&d);
}
/// The old gateway clears its trash after 30 days. A chat that went that way stays deleted; one whose file only got lost comes back.
#[test]
fn a_chat_deleted_in_the_old_gateway_long_ago_stays_deleted() {
    let h = home();
    let d = moved(&h);
    d.save_chat(chat("c_another001", &["x"]).to_string().as_bytes()).unwrap(); // not every file is gone
    for long in [false, true] {
        std::fs::remove_file(h.0.join("Chats/c_first0001.json")).unwrap();
        if long { settings::set(&d.db().unwrap(), "store", "in use", &json!(now() - 31 * DAY)).unwrap(); }
        d.begin().unwrap();
        assert_eq!((d.chat("c_first0001", false).unwrap().is_none(), h.0.join("Chats/c_first0001.json").exists(), d.chat("c_first0001", true).unwrap().is_some()), (long, !long, true));
        current(&d);
    }
    // It waits in Recently deleted like any other.
    d.restore("chats", &say(&["c_first0001"])).unwrap();
    current(&d);
    // Changed in the store and never written: that is no deleted chat, however long ago.
    only_store(&d, &chat("c_unwritten1", &["x"]));
    settings::set(&d.db().unwrap(), "store", "in use", &json!(now() - 31 * DAY)).unwrap();
    d.begin().unwrap();
    assert!(d.chat("c_unwritten1", false).unwrap().is_some());
    current(&d);
}
#[test]
fn notes_and_switches_that_changed_on_both_sides() {
    let h = home();
    let d = moved(&h);
    let note = |t: &str| json!({ "id": "m_0123456789ab", "text": t, "at": 5, "from": "chat", "topic": "prefs", "mine": 1 });
    { let c = d.db().unwrap(); memory::put_note(&c, &note("Store")).unwrap(); settings::set(&c, "memory", "enabled", &json!(false)).unwrap(); d.behind(&c, "memory.json").unwrap(); }
    h.write("Chats/memory.json", json!({ "enabled": true, "auto": true, "items": [note("Old")] }).to_string());
    d.begin().unwrap();
    let mut t: Vec<String> = d.notes().unwrap().iter().map(|n| n["text"].as_str().unwrap().to_string()).collect();
    t.sort();
    assert_eq!((t, d.memory().unwrap()["enabled"].clone()), (say(&["Old", "Store"]), json!(false)));
    current(&d);
    // The file is lost: the notes are not.
    std::fs::remove_file(h.0.join("Chats/memory.json")).unwrap();
    d.begin().unwrap();
    assert_eq!(old(&h, "Chats/memory.json")["items"].as_array().unwrap().len(), 2);
}
/// A chat deleted in the old gateway while the store still had more of it: both stay deleted.
#[test]
fn deleted_on_one_side_and_changed_on_the_other() {
    let h = home();
    let d = moved(&h);
    let c = old(&h, "Chats/c_first0001.json");
    only_store(&d, &and(&c, "more", "only in the store"));
    std::fs::rename(h.0.join("Chats/c_first0001.json"), h.0.join("Chats/.trash/c_first0001.json")).unwrap();
    d.begin().unwrap();
    assert_eq!((d.chat_list().unwrap().as_str(), d.deleted().unwrap().as_array().unwrap().len()), (r#"{"chats":[]}"#, 2));
    assert!(everything(&d).contains("only in the store"));
    current(&d);
}
/// What a write left behind that was cut off is cleared at a start.
#[test]
fn halves_are_cleared() {
    let h = home();
    let d = moved(&h);
    for f in ["Chats/c_first0001.json.1-1.half", "Chats/.trash/x.half", "Studio/gallery.jsonl.1-2.half"] { h.write(f, "x"); }
    d.begin().unwrap();
    assert!(!h.0.join("Chats/c_first0001.json.1-1.half").exists() && !h.0.join("Chats/.trash/x.half").exists() && !h.0.join("Studio/gallery.jsonl.1-2.half").exists());
}

/// A second chat, a note and a picture that only the old gateway has, after the store changed all three lists and the program ended.
const LINE4: &str = "{\"id\":\"j4-0\",\"file\":\"2026-12/p4.png\",\"created\":4}\r\n";
fn on_the_fallback(h: &Home, d: &Data) -> [Value; 2] {
    let was = old(h, "Chats/c_first0001.json");
    let (ours, theirs) = (and(&was, "a", "from the store"), and(&was, "b", "from the old gateway"));
    only_store(d, &ours);
    { let c = d.db().unwrap(); memory::put_note(&c, &json!({ "id": "m_aaaaaaaaaaaa", "text": "Store", "at": 1, "from": "", "topic": "other" })).unwrap(); d.behind(&c, "memory.json").unwrap(); d.behind(&c, "gallery.jsonl").unwrap(); }
    h.write("Chats/c_first0001.json", theirs.to_string());
    let mut m = old(h, "Chats/memory.json");
    m["items"].as_array_mut().unwrap().push(json!({ "id": "m_bbbbbbbbbbbb", "text": "Old", "at": 2, "from": "", "topic": "other" }));
    h.write("Chats/memory.json", m.to_string());
    h.write("Studio/2026-12/p4.png", "image 4");
    h.write("Studio/gallery.jsonl", h.read("Studio/gallery.jsonl") + LINE4);
    [ours, theirs]
}
/// The old files have what both sides added: the chat as the old gateway left it, the store's version beside it, both notes, the picture.
fn both(h: &Home) {
    let all: String = std::fs::read_dir(h.0.join("Chats")).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_file()).map(|p| std::fs::read_to_string(p).unwrap()).collect();
    for t in ["from the store", "from the old gateway", "\"Store\"", "\"Old\""] { assert!(all.contains(t), "{t} is gone from the old files"); }
    assert_eq!(old(h, "Chats/c_first0001.json")["messages"][2]["text"], "from the old gateway");
    assert!(h.read("Studio/gallery.jsonl").contains(LINE4), "the picture is gone from the old list");
}
/// Whoever writes an old file reads first what somebody else put into it. Not only a start: every single write.
#[test]
fn no_write_goes_over_something_that_was_never_read() {
    let h = home();
    let d = moved(&h);
    on_the_fallback(&h, &d);
    d.write_old().unwrap();
    both(&h);
    current(&d);
    // The same for a save of the page while the store is in use, and for a file in the trash.
    let c = old(&h, "Chats/c_first0001.json");
    h.write("Chats/c_first0001.json", and(&c, "o", "by another program").to_string());
    d.save_chat(and(&c, "p", "by the page").to_string().as_bytes()).unwrap();
    current(&d);
    assert!(everything(&d).contains("by another program") && everything(&d).contains("by the page"));
    d.save_chat(chat("c_second001", &["x"]).to_string().as_bytes()).unwrap();
    d.delete_chats(&say(&["c_second001"])).unwrap();
    let c = old(&h, "Chats/.trash/c_second001.json");
    h.write("Chats/.trash/c_second001.json", and(&c, "t", "in the trash").to_string());
    d.behind(&d.db().unwrap(), "chats/c_second001").unwrap();
    d.write_old().unwrap();
    assert!(h.read("Chats/.trash/c_second001.json").contains("in the trash"));
    current(&d);
}
/// An old file in use holds up the save that meets it first, and no other one. Once a minute it is tried again.
#[test]
fn old_files_in_use_hold_up_no_other_save() {
    let h = home();
    let d = moved(&h);
    let id = |i: usize| format!("c_held{i:05}");
    for i in 0..5 { d.save_chat(chat(&id(i), &["a"]).to_string().as_bytes()).unwrap(); }
    for i in 0..5 { let p = h.0.join(format!("Chats/{}.json", id(i))); std::fs::rename(&p, h.0.join(id(i))).unwrap(); std::fs::create_dir_all(p.join("x")).unwrap(); d.save_chat(chat(&id(i), &["a", "b"]).to_string().as_bytes()).unwrap(); }
    drop(d);
    // A file in use costs a save 700 ms (reading it is tried five times, mod.rs). Only a save that takes that long every time was held up: a slow disk isn't.
    let quick = |what: &str, f: &mut dyn FnMut(usize)| { let mut l = Vec::new(); for n in 0..5 { let t = std::time::Instant::now(); f(n); l.push(t.elapsed().as_millis()); if l[n] < 600 { return; } } panic!("{what}: {l:?} ms"); };
    let mut open = Some(h.open());
    // Not even the first save after a start.
    quick("a chat", &mut |n| { if n > 0 { open = None; open = Some(h.open()); } open.as_ref().unwrap().save_chat(chat(&format!("c_another{n:03}"), &["b"]).to_string().as_bytes()).unwrap(); });
    let d = open.unwrap();
    quick("a note", &mut |n| assert!(d.change_memory("add", &json!({ "text": format!("Two {n}") }), false).unwrap().is_ok()));
    quick("a delete", &mut |n| assert_eq!(d.delete_items(&say(&[["j2-0", "j1-0", "j3-0"][n]])).unwrap().0.len(), 1));
    d.save_chat(chat(&id(1), &["a", "b", "b"]).to_string().as_bytes()).unwrap(); // this one meets its own file, once
    quick("the same chat again", &mut |n| d.save_chat(chat(&id(1), &["a", "b", &format!("c{n}")]).to_string().as_bytes()).map(|_| ()).unwrap());
    assert_eq!(d.waiting().unwrap().len(), 5);
    for i in 0..5 { let p = h.0.join(format!("Chats/{}.json", id(i))); std::fs::remove_dir_all(&p).unwrap(); std::fs::rename(h.0.join(id(i)), &p).unwrap(); }
    d.write_old().unwrap();
    current(&d);
}
/// Many saves of one chat at once: the file that one of them has just written is no other program's, so there is no "(other version)".
#[test]
fn overlapping_saves_are_not_taken_for_another_program() {
    let h = home();
    let d = moved(&h);
    let say: Vec<String> = (0..40).map(|i| format!("{i}")).collect();
    std::thread::scope(|s| for n in 1..=say.len() {
        let (d, l) = (&d, &say[..n]);
        let t = chats::Turn::next(); // the moment it arrived: main.rs takes that before anything is done with it
        s.spawn(move || { d.save_chat_at(chat("c_overlap001", &l.iter().map(String::as_str).collect::<Vec<_>>()).to_string().as_bytes(), t).unwrap(); });
        std::thread::sleep(std::time::Duration::from_millis(2));
    });
    d.write_old().unwrap();
    let list: Value = serde_json::from_str(&d.chat_list().unwrap()).unwrap();
    assert_eq!(list["chats"].as_array().unwrap().len(), 2, "{:?}", d.notices());
    assert_eq!(d.chat("c_overlap001", false).unwrap().unwrap().0["messages"].as_array().unwrap().len(), 40);
    current(&d);
}
/// A chats folder that is suddenly empty is a mishap, not a hundred deletes.
#[test]
fn an_empty_folder_deletes_nothing_however_long_the_store_was_out_of_use() {
    let h = home();
    let d = moved(&h);
    for i in 0..3 { d.save_chat(chat(&format!("c_month0000{i}"), &["a"]).to_string().as_bytes()).unwrap(); }
    let long_ago = |d: &Data| settings::set(&d.db().unwrap(), "store", "in use", &json!(now() - 31 * DAY)).unwrap();
    long_ago(&d);
    drop(d);
    for f in std::fs::read_dir(h.0.join("Chats")).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_file()) { std::fs::remove_file(f).unwrap(); }
    std::fs::remove_file(h.0.join("Studio/gallery.jsonl")).unwrap();
    std::fs::rename(h.0.join("Studio/2026-12"), h.0.join("elsewhere")).unwrap();
    let d = h.open();
    d.begin().unwrap();
    let n = d.counts().unwrap();
    assert_eq!((n["chats"].clone(), n["memory"].clone(), n["gallery"].clone(), n["deleted"].clone()), (json!(4), json!(1), json!(3), json!(0)));
    assert!(["chat", "gallery"].iter().all(|w| d.notices().iter().any(|t| t.contains(w) && t.contains("empty"))), "{:?}", d.notices());
    current(&d);
    // Only some are gone: they were deleted there. That is said too, not only in the log.
    long_ago(&d);
    drop(d);
    std::fs::remove_file(h.0.join("Chats/c_month00001.json")).unwrap();
    let d = h.open();
    d.begin().unwrap();
    assert_eq!(d.counts().unwrap()["chats"], 3);
    assert!(d.notices().iter().any(|t| t.contains("1 chat") && t.contains("Recently deleted")), "{:?}", d.notices());
}

/// Before the way back: every state the store and the old files can be in. Afterwards the old files have everything that both had, when the
/// store can be used, and are exactly as they were when it can't. Never is something newer gone, and the answer says what is true.
#[test]
fn the_way_back_from_every_state() {
    use import::Back::{Current, NoStore, Owed};
    let files = |h: &Home| { let mut l: Vec<(PathBuf, Vec<u8>)> = ["Chats", "Chats/.trash", "Studio"].iter().flat_map(|d| std::fs::read_dir(h.0.join(d)).unwrap().map(|e| e.unwrap().path())).filter(|p| p.is_file()).map(|p| { let b = std::fs::read(&p).unwrap(); (p, b) }).collect(); l.sort(); l };
    for store in ["fine", "damaged", "damaged with every copy", "missing", "from a newer Northstar", "out of reach"] {
        for change in ["none", "store newer", "old files newer", "both", "an old file in use", "a list in use", "an old file that can't be replaced"] {
            let what = format!("store {store}, change {change}");
            let h = home();
            let d = moved(&h);
            let was = old(&h, "Chats/c_first0001.json");
            let mut held = None;
            match change {
                "store newer" => only_store(&d, &and(&was, "a", "from the store")),
                "old files newer" => h.write("Chats/c_first0001.json", and(&was, "b", "from the old gateway").to_string()),
                "both" => { on_the_fallback(&h, &d); }
                "an old file that can't be replaced" => { only_store(&d, &and(&was, "a", "from the store")); held = Some(stuck(h.0.join("Chats/c_first0001.json"))); }
                "an old file in use" | "a list in use" => {
                    only_store(&d, &and(&was, "a", "from the store"));
                    h.write("Chats/c_first0001.json", and(&was, "b", "from the old gateway").to_string());
                    if change == "a list in use" { d.behind(&d.db().unwrap(), "gallery.jsonl").unwrap(); h.write("Studio/gallery.jsonl", h.read("Studio/gallery.jsonl") + LINE4); }
                    held = Some(shut(h.0.join(if change == "a list in use" { "Studio/gallery.jsonl" } else { "Chats/c_first0001.json" })));
                }
                _ => {}
            }
            drop(d);
            let db = h.0.join("Data/northstar.db");
            let copies = || std::fs::read_dir(h.0.join("Data/backups")).unwrap().map(|e| e.unwrap().path());
            let mut away = None;
            match store {
                "damaged" => std::fs::write(&db, "no database at all").unwrap(),
                "damaged with every copy" => { for p in copies() { std::fs::write(p, "no copy either").unwrap(); } std::fs::write(&db, "no database at all").unwrap(); }
                "missing" => std::fs::rename(h.0.join("Data"), h.0.join("elsewhere")).unwrap(),
                "from a newer Northstar" => raw(&h).pragma_update(None, "user_version", 99).unwrap(),
                "out of reach" => away = Some(shut(db.clone())),
                _ => {}
            }
            let stuck = change == "an old file that can't be replaced"; // it only matters when there is something to write
            let in_use = held.is_some() && (!stuck || store == "fine");
            let shown: Vec<_> = if in_use { Vec::new() } else { files(&h) };
            let (text, back) = import::way_back(h.places());
            println!("{what}: {back:?}\n{text}");
            drop((held, away));
            let used = matches!(store, "fine" | "damaged" | "damaged with every copy");
            assert_eq!(back, if in_use { Owed } else if used { Current } else { NoStore }, "{what}: {text}");
            if matches!(change, "old files newer" | "both" | "an old file in use" | "a list in use") { assert!(h.read("Chats/c_first0001.json").contains("from the old gateway"), "{what}: something newer is gone"); }
            if change == "a list in use" { assert!(h.read("Studio/gallery.jsonl").contains(LINE4), "{what}"); }
            if back != Owed { // a full copy of the old files as they were
                let to = std::fs::read_dir(h.0.join("Data/before")).unwrap().map(|e| e.unwrap().path()).max().unwrap();
                for (p, b) in &shown { if !p.ends_with("gallery-new.jsonl") { assert_eq!(&std::fs::read(to.join(p.strip_prefix(&h.0).unwrap())).unwrap(), b, "{what}: {}", p.display()); } }
            }
            match (back, store) {
                (Current, "fine") => {
                    if change == "store newer" { assert!(h.read("Chats/c_first0001.json").contains("from the store")); }
                    if change == "both" { both(&h); }
                    assert!(text.contains("have everything that is in the store"), "{what}: {text}");
                    current(&h.open());
                }
                // The store's own last changes are in the damaged file that was put aside, and that is said.
                (Current, _) => { assert!(text.contains("damaged") && text.contains("may be only in it") && text.contains(h.0.join("Data").join("northstar.damaged-").to_str().unwrap()), "{what}: {text}"); current(&h.open()); }
                (NoStore, _) => { assert_eq!(files(&h), shown, "{what}: an old file was touched"); assert!(text.contains("left as they are"), "{what}: {text}"); assert!(store != "missing" || !db.exists(), "an empty store was made"); }
                (Owed, _) => assert!(text.contains(if change == "a list in use" { "gallery.jsonl" } else { "c_first0001" }), "{what}: {text}"),
            }
            if store == "from a newer Northstar" { assert_eq!(raw(&h).pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0)).unwrap(), 99); }
            // And forward again once the store can be used: what both sides had is still there, also after a way back that could not finish.
            if store == "fine" || store == "out of reach" {
                let d = h.open();
                d.begin().unwrap();
                let all = everything(&d);
                if matches!(change, "store newer" | "both" | "an old file in use" | "a list in use") || stuck { assert!(all.contains("from the store"), "{what}"); }
                if !stuck && !matches!(change, "none" | "store newer") { assert!(all.contains("from the old gateway"), "{what}"); }
                current(&d);
            }
        }
    }
}
/// The old files are on a drive that is off: nothing is switched, because the old gateway would find nothing there either.
#[test]
fn the_way_back_needs_the_old_files() {
    let h = home();
    drop(moved(&h));
    std::fs::rename(h.0.join("Chats"), h.0.join("elsewhere")).unwrap();
    let (text, back) = import::way_back(h.places());
    assert!(back == import::Back::Owed && text.contains("Is its drive on?") && !h.0.join("Chats").exists(), "{text}");
}
/// A memory.json without its list says nothing about the notes. An empty list does: they wait in Recently deleted.
#[test]
fn a_memory_file_without_a_list_deletes_no_note() {
    let h = home();
    let d = moved(&h);
    h.write("Chats/memory.json", r#"{"enabled":true}"#);
    d.catch_up().unwrap();
    assert_eq!((d.notes().unwrap().len(), d.waiting().unwrap()), (1, say(&["memory.json"])));
    d.write_old().unwrap();
    current(&d);
}
/// Forward again reads the old files before it writes them.
#[test]
fn the_move_reads_before_it_writes() {
    let h = home();
    let d = moved(&h);
    on_the_fallback(&h, &d);
    drop(d);
    let (text, ok) = import::run(h.places(), false).unwrap();
    assert!(ok, "{text}");
    both(&h);
    current(&h.open());
}

/// Another program only changed the date of an old file, or the program ended before it had noted its own write. The content says that the
/// store has all of it and more: the newest text stays in its own chat, and there is no "(other version)".
#[test]
fn a_new_date_alone_makes_no_other_version() {
    let h = home();
    let d = moved(&h);
    let c = old(&h, "Chats/c_first0001.json");
    let later = |h: &Home, n: u64| File::options().write(true).open(h.0.join("Chats/c_first0001.json")).unwrap().set_modified(SystemTime::now() + Duration::from_secs(n)).unwrap();
    later(&h, 5);
    let n = and(&c, "n", "the new message");
    d.save_chat(n.to_string().as_bytes()).unwrap();
    current(&d);
    only_store(&d, &and(&n, "o", "one more"));
    later(&h, 9);
    drop(d);
    assert_eq!(import::way_back(h.places()).1, import::Back::Current);
    let d = h.open();
    assert_eq!((old(&h, "Chats/c_first0001.json"), d.counts().unwrap()["chats"].clone()), (and(&n, "o", "one more"), json!(1)));
    // What was taken out in the old gateway afterwards is a change: the file counts, and the store's version is kept beside it.
    let n = old(&h, "Chats/c_first0001.json");
    only_store(&d, &and(&n, "p", "and one more"));
    let mut less = c.clone();
    less["updated"] = json!(json::number(n.get("updated")).unwrap_or_default() + 1.0);
    h.write("Chats/c_first0001.json", less.to_string());
    d.write_old().unwrap();
    assert_eq!((old(&h, "Chats/c_first0001.json"), d.counts().unwrap()["chats"].clone()), (less, json!(2)));
    assert!(everything(&d).contains("and one more"));
    current(&d);
}
/// The time in both is the same, but the old file has another text, another title or one more setting: that is never "nothing new".
#[test]
fn any_difference_in_the_old_file_counts_whatever_its_time_says() {
    for change in ["text", "title", "setting", "message"] {
        let h = home();
        let d = moved(&h);
        let c = old(&h, "Chats/c_first0001.json");
        only_store(&d, &and(&c, "n", "only in the store"));
        let mut f = c.clone();
        match change { "text" => f["messages"][1]["text"] = json!("EDITED THERE"), "title" => f["title"] = json!("EDITED THERE"), "setting" => f["mine"] = json!("EDITED THERE"), _ => f = and(&c, "x", "EDITED THERE") }
        h.write("Chats/c_first0001.json", f.to_string());
        drop(d);
        assert_eq!(import::way_back(h.places()).1, import::Back::Current);
        assert_eq!(old(&h, "Chats/c_first0001.json"), f, "{change}");
        let d = h.open();
        assert!(everything(&d).contains("only in the store"), "{change}");
        current(&d);
    }
}
/// Another save came while the old file was written: the file is still behind, but it is known as our own.
#[test]
fn a_file_written_while_the_next_save_came_is_known_as_ours() {
    let h = home();
    let d = moved(&h);
    let name = "chats/c_first0001";
    d.behind(&d.db().unwrap(), name).unwrap();
    let mark = d.marks.lock().unwrap()[name];
    let seen = |d: &Data| old::seen(&d.db().unwrap(), name).unwrap();
    d.noted(name, mark - 1, vec![(name.into(), "the stamp".into())]).unwrap();
    assert_eq!(seen(&d).as_deref(), Some("the stamp"));
    assert_eq!(d.waiting().unwrap(), say(&[name]));
    d.noted(name, mark, vec![(name.into(), "the next".into())]).unwrap();
    assert_eq!(seen(&d).as_deref(), Some("the next"));
    assert_eq!(d.waiting().unwrap(), say(&[]));
}
/// The database is held for a moment, by a backup for example: the way back waits for it.
#[test]
fn the_way_back_waits_for_a_store_that_is_just_being_read() {
    let h = home();
    drop(moved(&h));
    let s = shut(h.0.join("Data/northstar.db"));
    let t = std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(900)); drop(s); });
    let (text, back) = import::way_back(h.places());
    t.join().unwrap();
    assert_eq!(back, import::Back::Current, "{text}");
}
/// The database opens and then fails: that is a store that can't be used (the gateway alone still works), no file that somebody has to close.
#[test]
fn a_store_that_fails_after_it_was_opened_is_no_store() {
    let h = home();
    drop(moved(&h));
    raw(&h).execute_batch("DROP TABLE settings").unwrap();
    let was = h.read("Chats/c_first0001.json");
    let (text, back) = import::way_back(h.places());
    assert!(back == import::Back::NoStore && text.contains("no such table") && text.contains("Nothing newer"), "{back:?} {text}");
    assert_eq!(h.read("Chats/c_first0001.json"), was);
}
/// Damage that an earlier start found is still said on the way back, with the whole path, for as long as the file is there.
#[test]
fn damage_from_an_earlier_start_is_said_on_every_way_back() {
    let h = home();
    let d = moved(&h);
    only_store(&d, &and(&old(&h, "Chats/c_first0001.json"), "a", "only in the store"));
    drop(d);
    std::fs::write(h.0.join("Data/northstar.db"), "no database at all").unwrap();
    let d = h.open();
    d.begin().unwrap();
    let path = std::fs::read_dir(h.0.join("Data")).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_str().unwrap().contains("damaged-") && p.extension().unwrap() == "db").unwrap();
    assert!(d.notices()[0].contains(path.to_str().unwrap()), "{:?}", d.notices());
    drop(d);
    for _ in 0..2 {
        let (text, back) = import::way_back(h.places());
        assert!(back == import::Back::Current && text.contains(path.to_str().unwrap()) && text.contains("damaged") && text.contains("may be only in it"), "{text}");
    }
    std::fs::remove_file(&path).unwrap();
    assert!(!import::way_back(h.places()).0.contains("damaged"));
}
/// What the new Chat wrote is in the old files without its pictures and the texts of its files. They still count as whole, and nothing in the
/// store is changed by them: not when the move looks again, and not when the old gateway went on with the chat meanwhile.
#[test]
fn files_of_the_new_chat_stay_in_the_store() {
    let h = home();
    let d = moved(&h);
    d.branching.store(true, std::sync::atomic::Ordering::Relaxed);
    let told = |r: super::tree::Told<super::tree::Said>| r.unwrap().unwrap_or_else(|e| panic!("{}", e.2));
    let Ok((file, _)) = d.keep_file(json!({ "kind": "text", "name": "lease.txt", "pages": ["zanzibar"] }).as_object().unwrap()).unwrap() else { panic!() };
    let s = told(d.say(super::tree::Say { chat: "c_first0001".into(), ask: "a_12345678".into(), text: "read it".into(), images: vec![picture(3000, 2)], files: vec![file], keep: Default::default(), beside: None, after: None, how: Default::default() }));
    d.next_answer("c_first0001").unwrap().unwrap();
    assert!(d.write_answer("c_first0001", s.answer, json!({ "id": "a_12345678r", "role": "assistant", "text": "done", "v": 1 }).as_object().unwrap(), true).unwrap());
    current(&d);
    let was = old(&h, "Chats/c_first0001.json");
    let whole = d.chat("c_first0001", false).unwrap().unwrap().0;
    assert!(!was.to_string().contains("zanzibar") && whole.to_string().contains("zanzibar") && was["messages"][0]["images"][0] == json!(picture(3000, 1)) && was["messages"][2].get("images").is_none(), "{was}");
    let all = everything(&d);
    drop(d);
    import::run(h.places(), false).unwrap(); // the move again
    // The old gateway alone for a while: it says one more thing in the chat.
    let mut more = and(&was, "late", "from the old gateway");
    more["updated"] = json!(super::now() + 1000);
    h.write("Chats/c_first0001.json", more.to_string());
    let d = h.open();
    d.begin().unwrap();
    let v = d.chat("c_first0001", false).unwrap().unwrap().0;
    assert_eq!((v["messages"].as_array().unwrap().len(), &v["messages"][2], &v["messages"][4]["text"]), (5, &whole["messages"][2], &json!("from the old gateway")), "{v}");
    assert!(all.lines().all(|l| everything(&d).contains(l)), "nothing in the store is less than it was");
    current(&d);
}
