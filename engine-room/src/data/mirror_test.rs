//! Going back: the old files say the same as the store after every change, and going forward again finds what the old gateway did.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::{import_test::{chat, picture}, tests::{Home, home}, *};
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
    // A folder stands where the half-written file goes: as if another program held it.
    let block = h.0.join("Chats/c_first0001.json.half");
    std::fs::create_dir(&block).unwrap();
    let c = chat("c_first0001", &["one", "two", "three"]);
    assert!(d.save_chat(c.to_string().as_bytes()).unwrap(), "the save itself counts");
    assert_eq!((d.waiting().unwrap(), d.counts().unwrap()["behind"].as_i64()), (say(&["chats/c_first0001"]), Some(1)));
    drop(d);
    std::fs::remove_dir(&block).unwrap();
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
