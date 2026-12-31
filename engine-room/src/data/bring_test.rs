//! What comes in from another computer: every branch, and never anything twice. Everything in here is made up.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::{bring::*, tests::*, *};
use serde_json::{Value, json};

fn m(id: &str, text: &str) -> Value { json!({ "id": id, "role": if id.starts_with('u') { "user" } else { "assistant" }, "text": text }) }
fn photo(n: usize) -> String { format!("data:image/png;base64,{}", "QUJD".repeat(500 + n)) }
/// A chat with three branches: u1 a1 u2 a2 shows; u1 a1 u3 a3 u4 and u1 a4 hang beside it.
fn whole(id: &str) -> Whole {
    let mut first = m("u1", "\u{e9}\u{6f22}\u{1f469}\u{200d}\u{1f467}");
    first["images"] = json!([photo(1)]);
    let mut other = m("u3", "another way");
    other["images"] = json!([photo(2), photo(1)]);
    Whole { chat: json!({ "id": id, "title": "T", "updated": 1.50, "messages": [first, m("a1", "one"), m("u2", "two"), m("a2", "three")], "extra": { "b": null } }), branches: vec![(Some(1), vec![other, m("a3", "yes"), m("u4", "end")]), (Some(0), vec![m("a4", "again")])] }
}
#[test]
fn a_chat_goes_and_comes_with_every_branch() {
    let (a, b) = (home(), home());
    let (da, db) = (a.open(), b.open());
    let w = whole("c_tree0001");
    assert_eq!(da.bring_chat(&w, false).unwrap(), Came::New);
    assert!(da.chat_ids().unwrap().is_empty(), "only looked");
    assert_eq!(da.bring_chat(&w, true).unwrap(), Came::New);
    let (is, missing) = da.chat_whole("c_tree0001", false).unwrap().unwrap();
    assert_eq!((&is, missing), (&w, 0));
    // Over the file and into another store: the same, with the same branch showing, and in the old file too.
    let half = json::read(format!(r#"{{"id":"c_half0001","title":"cut \ud83d","n":1e-7,"messages":[{{"text":"{}"}}]}}"#, "\u{1}ns-file:x").as_bytes());
    assert!(half.is_none(), "a raw mark is no JSON");
    let text = w.write();
    let r = Whole::read(json::read(text.as_bytes()).unwrap().0).unwrap();
    assert_eq!(r.write(), text);
    assert_eq!(db.bring_chat(&r, true).unwrap(), Came::New);
    assert_eq!(db.chat_whole("c_tree0001", false).unwrap().unwrap().0, w);
    assert_eq!(serde_json::from_str::<Value>(&b.read("Chats/c_tree0001.json")).unwrap(), w.chat);
    for _ in 0..2 { assert_eq!(db.bring_chat(&r, true).unwrap(), Came::Here); }
    let n = db.counts().unwrap();
    assert_eq!((n["chats"].clone(), n["messages"].clone(), n["pictures"].clone(), n["behind"].clone()), (json!(1), json!(8), json!(2), json!(0)));
    assert_eq!(db.chat_bytes().unwrap(), da.chat_bytes().unwrap());
    // The branch that shows can be a piece of another one, or nothing at all.
    for (id, chat, branches) in [("c_tree0002", json!([m("u1", "x")]), vec![(Some(0), vec![m("a1", "y")])]), ("c_tree0003", json!([]), vec![(None, vec![m("u1", "x")]), (None, vec![m("u9", "z")])]), ("c_tree0004", Value::Null, vec![])] {
        let mut c = json!({ "id": id });
        if !chat.is_null() { c["messages"] = chat; }
        let w = Whole { chat: c, branches };
        assert_eq!(db.bring_chat(&w, true).unwrap(), Came::New);
        assert_eq!(db.chat_whole(id, false).unwrap().unwrap().0, w);
    }
}
#[test]
fn halves_marks_and_numbers_come_out_as_they_were() {
    let (a, b) = (home(), home());
    let (da, db) = (a.open(), b.open());
    let raw = r#"{"id":"c_half0001","title":"cut \ud83d","n":1e-7,"created":1.50,"messages":[{"text":"\u0001ns-file:x and \udbfd\udfff"},{"text":"\ude00"}]}"#;
    assert!(da.save_chat(raw.as_bytes()).unwrap());
    let (w, _) = da.chat_whole("c_half0001", false).unwrap().unwrap();
    db.bring_chat(&Whole::read(json::read(w.write().as_bytes()).unwrap().0).unwrap(), true).unwrap();
    assert_eq!(json::write(&db.chat("c_half0001", false).unwrap().unwrap().0), json::write(&json::read(raw.as_bytes()).unwrap().0));
}
#[test]
fn another_version_comes_in_beside_and_only_once() {
    let h = home();
    let d = h.open();
    let w = whole("c_tree0001");
    d.bring_chat(&w, true).unwrap();
    // It went on here: whatever the file has is here already.
    let mut on = w.chat.clone();
    on["messages"].as_array_mut().unwrap().push(m("u5", "more"));
    on["title"] = json!("a new name");
    d.save_chat(json::write(&on).as_bytes()).unwrap();
    assert_eq!(d.bring_chat(&w, true).unwrap(), Came::Here);
    // It went on there, another way.
    let mut there = w.clone();
    there.chat["messages"].as_array_mut().unwrap().push(m("u5", "something else"));
    let before = json::write(&d.chat("c_tree0001", false).unwrap().unwrap().0);
    assert_eq!((d.bring_chat(&there, false).unwrap(), d.chat_ids().unwrap().len()), (Came::Beside, 1));
    assert_eq!(d.bring_chat(&there, true).unwrap(), Came::Beside);
    assert_eq!(json::write(&d.chat("c_tree0001", false).unwrap().unwrap().0), before);
    let second = d.chat_ids().unwrap()[1].clone();
    let v = d.chat_whole(&second, false).unwrap().unwrap().0;
    assert_eq!((&v.chat["title"], v.chat["id"].as_str().unwrap(), v.chat["messages"].as_array().unwrap().len(), v.branches.len()), (&json!("T (from another PC)"), second.as_str(), 5, 2));
    for _ in 0..2 { assert_eq!((d.bring_chat(&there, true).unwrap(), d.chat_ids().unwrap().len()), (Came::Here, 2)); }
    // Back on the other computer, where that is the chat itself.
    let o = home();
    let o = o.open();
    o.bring_chat(&there, true).unwrap();
    assert_eq!((o.bring_chat(&v, true).unwrap(), o.chat_ids().unwrap().len()), (Came::Here, 1));
    // Deleted here: it stays deleted, and so does the second one.
    d.delete_chats(&["c_tree0001".into(), second]).unwrap();
    assert_eq!((d.bring_chat(&w, true).unwrap(), d.bring_chat(&there, true).unwrap(), d.chat_ids().unwrap().len()), (Came::Gone, Came::Gone, 0));
}
#[test]
fn what_is_no_chat_is_refused() {
    for bad in [json!(5), json!({}), json!({ "chat": 5 }), json!({ "chat": { "id": "../x" } }), json!({ "chat": { "id": "c_fine00001", "messages": [{}] }, "branches": [{ "after": 1, "messages": [{}] }] }), json!({ "chat": { "id": "c_fine00001" }, "branches": [{ "after": -1, "messages": [{}] }] }), json!({ "chat": { "id": "c_fine00001" }, "branches": [{ "after": null }] })] { assert!(Whole::read(bad.clone()).is_none(), "{bad}"); }
}
#[test]
fn notes_come_once_and_never_over_one_that_is_here() {
    let h = home();
    let d = h.open();
    let add = |t: &str| d.change_memory("add", &json!({ "text": t, "topic": "prefs" }), false).unwrap().unwrap_or_else(|_| panic!())["item"].clone();
    let (one, two) = (add("Likes short answers"), add("Deleted one"));
    let Ok(_) = d.change_memory("delete", &json!({ "ids": [two["id"]] }), false).unwrap() else { panic!() };
    let l = [json!({ "id": "m_00000000000a", "text": "likes  SHORT answers", "at": 1 }), json!({ "id": one["id"], "text": "Another with that number", "at": 5, "topic": "about", "more": 1 }), json!({ "id": "m_00000000000b", "text": "deleted ONE" }), json!({ "id": "m_00000000000c", "text": "New" }), json!({ "id": "m_00000000000d", "text": "new" }), json!({ "text": "" }), json!(7)];
    let want = (vec![Came::Here, Came::New, Came::Gone, Came::New, Came::Here], 0);
    assert_eq!((d.bring_notes(&l, false).unwrap(), d.notes().unwrap().len()), (want.clone(), 1));
    assert_eq!(d.bring_notes(&l, true).unwrap(), want);
    let n = d.notes().unwrap();
    assert_eq!((n.len(), &n[0], &n[1]["at"], &n[1]["more"], n[1]["id"] == one["id"], &n[2]["id"]), (3, &one, &json!(5), &json!(1), false, &json!("m_00000000000c")));
    assert!(d.bring_notes(&l, true).unwrap().0.iter().all(|c| *c != Came::New));
    assert_eq!(serde_json::from_str::<Value>(&h.read("Chats/memory.json")).unwrap()["items"], json!(n));
    let many: Vec<Value> = (0..250).map(|i| json!({ "id": format!("m_{i:012x}"), "text": format!("note {i}") })).collect();
    let (came, full) = d.bring_notes(&many, true).unwrap();
    assert_eq!((came.len(), full, d.notes().unwrap().len()), (197, 53, 200));
}
#[test]
fn a_copy_is_made_whenever_it_is_asked_for() {
    let h = home();
    let d = h.open();
    assert!(d.back_up().unwrap() && !d.back_up().unwrap());
    let n = list(&h.0.join("Data/backups")).unwrap().len();
    d.back_up_now().unwrap();
    assert_eq!(list(&h.0.join("Data/backups")).unwrap().len(), n + 1);
}
