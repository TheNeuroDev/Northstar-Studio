//! Deleting and restoring, with files that are in use, and what the old gateway makes meanwhile.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::{import_test::{age, chat, picture, pictures}, tests::{Home, home}, *};
use serde_json::{Value, json};

fn line(i: usize) -> Value { json!({ "id": format!("j{i}-0"), "kind": "image", "file": format!("2026-12/p{i}.png"), "thumb": format!(".thumbs/2026-12/p{i}.jpg"), "prompt": format!("picture {i}"), "created": now() + i as i64 }) }
fn five(h: &Home) -> Data {
    for i in 1..=5 { h.write(&format!("Studio/2026-12/p{i}.png"), format!("image {i}")); h.write(&format!("Studio/.thumbs/2026-12/p{i}.jpg"), format!("thumb {i}")); }
    h.write("Studio/gallery.jsonl", (1..=5).map(|i| line(i).to_string() + "\r\n").collect::<String>());
    let d = h.open();
    d.begin().unwrap();
    d
}
fn ids(d: &Data) -> String { d.gallery().unwrap().iter().map(|b| serde_json::from_str::<Value>(b).unwrap()["id"].as_str().unwrap()[1..2].to_string()).collect() }
fn say(l: &[&str]) -> Vec<String> { l.iter().map(|s| s.to_string()).collect() }

#[test]
fn delete_and_undo_put_everything_where_it_was() {
    let h = home();
    let d = five(&h);
    let (gone, stay) = d.delete_items(&say(&["j2-0", "nope", "j4-0"])).unwrap();
    assert_eq!((gone, stay.len(), ids(&d).as_str()), (say(&["j2-0", "j4-0"]), 0, "531"));
    assert!(!h.0.join("Studio/2026-12/p2.png").exists() && h.read("Studio/.trash/2026-12_p2.png") == "image 2" && h.read("Studio/.trash/.thumbs_2026-12_p2.jpg") == "thumb 2");
    let l = d.deleted().unwrap();
    assert_eq!((l.as_array().unwrap().len(), l[0]["name"].as_str().unwrap().starts_with("picture"), l[0]["until"].as_i64().unwrap() - l[0]["at"].as_i64().unwrap()), (2, true, 30 * DAY));
    assert_eq!(d.restore("gallery", &say(&["j2-0", "j1-0", "nope"])).unwrap(), say(&["j2-0"]));
    assert_eq!((ids(&d).as_str(), h.read("Studio/2026-12/p2.png").as_str(), h.read("Studio/.thumbs/2026-12/p2.jpg").as_str()), ("5321", "image 2", "thumb 2"));
    assert_eq!(d.restore("sqlite_schema", &say(&["x"])).unwrap(), say(&[]));
}
/// Review problem 34: one file in use, and the others were lost without Undo.
#[test]
fn a_file_in_use_keeps_only_its_own_entry() {
    let h = home();
    let d = five(&h);
    // A folder where the trash wants to put the small picture: the move fails like one of a file in use, after the first file was moved.
    std::fs::create_dir_all(h.0.join("Studio/.trash/.thumbs_2026-12_p3.jpg/x")).unwrap();
    let n: i64 = d.db().unwrap().query_row("SELECT n FROM gallery WHERE id = 'j3-0'", [], |r| r.get(0)).unwrap();
    std::fs::create_dir_all(h.0.join(format!("Studio/.trash/{n}-.thumbs_2026-12_p3.jpg/x"))).unwrap();
    let (gone, stay) = d.delete_items(&say(&["j2-0", "j3-0", "j4-0"])).unwrap();
    assert_eq!((gone, stay.len(), stay[0]["id"].as_str(), ids(&d).as_str()), (say(&["j2-0", "j4-0"]), 1, Some("j3-0"), "531"));
    assert_eq!((h.read("Studio/2026-12/p3.png").as_str(), h.read("Studio/.thumbs/2026-12/p3.jpg").as_str()), ("image 3", "thumb 3"));
    assert_eq!(d.restore("gallery", &say(&["j2-0", "j4-0"])).unwrap().len(), 2);
}
#[test]
fn a_start_finishes_what_was_left_half_done() {
    let h = home();
    let d = five(&h);
    let c = d.db().unwrap();
    // Written down, and the program ended before the files moved.
    let n: i64 = c.query_row("SELECT n FROM gallery WHERE id = 'j1-0'", [], |r| r.get(0)).unwrap();
    gallery::mark_deleted(&c, "gallery", n, now(), &json!({ "moved": [{ "rel": "2026-12/p1.png", "trash": "2026-12_p1.png" }, { "rel": "../../x", "trash": "y" }] })).unwrap();
    drop(c);
    drop(d);
    let d = h.open();
    d.begin().unwrap();
    assert!(!h.0.join("Studio/2026-12/p1.png").exists() && h.0.join("Studio/.trash/2026-12_p1.png").exists() && ids(&d) == "5432");
}
#[test]
fn after_thirty_days_it_is_gone_for_good_and_so_are_its_pictures() {
    let h = home();
    let d = five(&h);
    let shared = super::import_test::picture(5000, 1);
    for (id, own) in [("c_goodbye01", 2), ("c_staying01", 3)] { let mut c = super::import_test::chat(id, &["x"]); c["messages"][0]["images"] = json!([shared, super::import_test::picture(6000, own)]); assert!(d.save_chat(c.to_string().as_bytes()).unwrap()); }
    d.delete_items(&say(&["j2-0", "j3-0"])).unwrap();
    d.delete_chats(&say(&["c_goodbye01"])).unwrap();
    assert_eq!(d.prune().unwrap(), 0);
    d.db().unwrap().execute("UPDATE deleted SET at = at - ?1 WHERE item <> (SELECT n FROM gallery WHERE id = 'j3-0') OR kind = 'chats'", [31 * DAY]).unwrap();
    for f in std::fs::read_dir(h.0.join("Data/attachments")).unwrap().flatten().flat_map(|d| std::fs::read_dir(d.path()).unwrap().flatten()) { File::options().write(true).open(f.path()).unwrap().set_modified(SystemTime::now() - Duration::from_secs(2 * 86_400)).unwrap(); }
    assert_eq!(d.prune().unwrap(), 2);
    assert!(!h.0.join("Studio/.trash/2026-12_p2.png").exists() && h.0.join("Studio/.trash/2026-12_p3.png").exists());
    assert_eq!((d.counts().unwrap()["pictures"].as_i64(), std::fs::read_dir(h.0.join("Data/attachments")).unwrap().flatten().flat_map(|d| std::fs::read_dir(d.path()).unwrap().flatten()).count()), (Some(2), 2));
    assert!(d.chat("c_goodbye01", true).unwrap().is_none() && d.chat("c_staying01", false).unwrap().unwrap().1.is_empty());
}
/// The old gateway still makes the pictures. It writes one line for each; the store picks them up, once.
#[test]
fn new_pictures_come_in_as_the_old_gateway_makes_them() {
    let h = home();
    let d = five(&h);
    h.write("Studio/2026-12/p6.png", "image 6");
    h.write("Studio/gallery-new.jsonl", line(6).to_string() + "\r\n" + &line(7).to_string()[..30]);
    assert_eq!((d.take_new().unwrap(), d.take_new().unwrap(), ids(&d).as_str()), (1, 0, "654321"));
    h.write("Studio/gallery-new.jsonl", line(6).to_string() + "\r\n" + &line(7).to_string() + "\r\n");
    assert_eq!((d.take_new().unwrap(), ids(&d).as_str()), (1, "7654321"));
    d.delete_items(&say(&["j6-0"])).unwrap();
    // Read from the start again after a restart: no doubles, and what was deleted stays deleted.
    drop(d);
    let d = h.open();
    d.begin().unwrap();
    assert_eq!(ids(&d), "754321");
}
/// The same picture sent as PNG and as JPEG in one message is one file, and each comes back as it was sent.
#[test]
fn the_same_bytes_under_two_types_survive_the_clean_up() {
    let h = home();
    let d = h.open();
    let a = picture(3000, 1);
    let mut c = chat("c_twotypes1", &["x"]);
    c["messages"][0]["images"] = json!([a, a.replace("image/png", "image/jpeg")]);
    d.save_chat(c.to_string().as_bytes()).unwrap();
    age(&h);
    d.prune().unwrap();
    assert_eq!((pictures(&h).len(), d.chat("c_twotypes1", false).unwrap().unwrap()), (1, (c, vec![])));
    assert_eq!(d.db().unwrap().query_row("SELECT count(*) FROM attachments", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
    // A picture that only the text of a message still names is kept as well.
    d.db().unwrap().execute("DELETE FROM attachments", []).unwrap();
    d.prune().unwrap();
    assert_eq!(pictures(&h).len(), 1);
}
/// A line that can't be read is kept, and what you wrote isn't in the log.
#[test]
fn a_broken_line_from_the_old_gateway_is_set_aside() {
    let h = home();
    let d = five(&h);
    let bad = r#"{"id":"j6-0","file":"2026-12/p6.png","prompt":"my private words","x":nul}"#;
    h.write("Studio/2026-12/p7.png", "image 7");
    h.write("Studio/gallery-new.jsonl", format!("{bad}\r\n{}\r\n{}", line(7), &line(8).to_string()[..30]));
    d.take_new().unwrap();
    assert!(ids(&d) == "754321" && d.notices().len() == 1 && !d.notices()[0].contains("private"), "{:?}", d.notices());
    drop(d);
    let d = h.open();
    d.begin().unwrap();
    let kept: Vec<String> = list(&h.0.join("Data/unreadable")).unwrap().iter().map(|p| String::from_utf8(d.read_sealed(&format!("unreadable/{}", p.file_name().unwrap().to_str().unwrap())).unwrap().unwrap()).unwrap()).collect();
    assert!(kept.contains(&bad.to_string()) && kept.contains(&line(8).to_string()[..30].to_string()), "{kept:?}");
    assert!(!h.0.join("Studio/gallery-new.jsonl").exists() && ids(&d) == "754321");
}
/// Its last line has no end, and is whole: it counts at a start.
#[test]
fn the_last_line_counts_at_a_start() {
    let h = home();
    let d = five(&h);
    h.write("Studio/2026-12/p6.png", "image 6");
    h.write("Studio/gallery-new.jsonl", line(6).to_string());
    assert_eq!(d.take_new().unwrap(), 0);
    d.begin().unwrap();
    assert_eq!(ids(&d), "654321");
}
#[test]
fn saves_and_deletes_count_in_the_order_they_came_in() {
    use chats::Turn;
    let h = home();
    let d = h.open();
    let v = |t: &str| chat("c_order0001", &[t]).to_string();
    let now = || d.chat("c_order0001", false).unwrap().map(|c| c.0["messages"][0]["text"].as_str().unwrap().to_string());
    let turns: Vec<Turn> = (0..9).map(|_| Turn::next()).collect();
    assert!(d.save_chat_at(v("second").as_bytes(), turns[1]).unwrap() && d.save_chat_at(v("first").as_bytes(), turns[0]).unwrap());
    assert_eq!(now().as_deref(), Some("second"));
    // Deleted after a save that is still on its way: that one doesn't bring it back, but its content is what an Undo gives.
    d.delete_chats_at(&say(&["c_order0001"]), turns[3]).unwrap();
    d.save_chat_at(v("third").as_bytes(), turns[2]).unwrap();
    assert_eq!(now(), None);
    d.restore("chats", &say(&["c_order0001"])).unwrap();
    assert_eq!(now().as_deref(), Some("third"));
    // Saved again after a delete that arrives late: it stays.
    d.save_chat_at(v("last").as_bytes(), turns[5]).unwrap();
    d.delete_chats_at(&say(&["c_order0001"]), turns[4]).unwrap();
    assert_eq!(now().as_deref(), Some("last"));
}
