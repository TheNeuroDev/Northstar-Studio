#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::*;

struct Dir(PathBuf);
impl Drop for Dir { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn dir(name: &str) -> Dir { let d = Dir(std::env::temp_dir().join(format!("ns-safe-{name}-{}", std::process::id()))); let _ = std::fs::remove_dir_all(&d.0); std::fs::create_dir_all(&d.0).unwrap(); d }
fn put(p: PathBuf, t: &str) { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, t).unwrap(); }
fn a_copy(d: &Dir, name: &str, made: Value) -> PathBuf { let p = d.0.join(name); put(p.join("Data/northstar.db"), "x"); put(p.join(READ), "x"); put(p.join(MARK), &json!({ "northstar": "safety copy", "made": made }).to_string()); p }

#[test]
fn the_next_one_is_due_when_its_days_are_over() {
    let d = dir("due");
    let set = |v: Value| note(&d.0, "auto", v).unwrap();
    let due = |code: i64, now: i64| fresh(&d.0, Some(code), now).map(|f| f.2);
    const DAY: i64 = 86_400_000;
    assert_eq!(due(7, 100), None, "never set");
    for (every, n) in [("day", 1), ("week", 7), ("month", 30)] { set(json!({ "on": true, "every": every, "to": "/x", "made": 1000, "code": 7 })); assert_eq!(due(7, 2000), Some(1000 + n * DAY), "{every}"); }
    assert_eq!(due(8, 2000), Some(2000), "a new code: what is there opens only with the older paper");
    assert_eq!(due(7, 500), Some(500), "the clock was wrong when it was made");
    assert_eq!(fresh(&d.0, None, 2000).map(|f| f.2), Some(2000));
    set(json!({ "on": true, "every": "day", "to": "/x" }));
    assert_eq!(due(7, 2000), Some(2000), "none was made yet");
    for v in [json!({ "on": false, "every": "day" }), json!({ "on": true, "every": "hour" }), json!({ "on": "yes", "every": "day" }), json!([])] { set(v.clone()); assert_eq!(due(7, 2000), None, "{v}"); }
}
/// A name alone, or a mark alone, makes no copy.
#[test]
fn only_a_folder_with_the_mark_is_a_copy() {
    let d = dir("mark");
    let good = a_copy(&d, "Northstar safety copy 2026-12-31 2210", json!(5));
    assert!(whole(&good).is_some());
    for (name, made) in [("Northstar safety copy a.half", json!(5)), ("Northstar safety copy b", json!(null)), ("My copy", json!(5))] { assert!(whole(&a_copy(&d, name, made)).is_none(), "{name}"); }
    put(d.0.join("Northstar safety copy c").join(MARK), "{\"northstar\":\"something else\",\"made\":5}");
    put(d.0.join("Northstar safety copy d").join(MARK), "no list at all");
    for n in ["c", "d"] { assert_eq!(remove(&d.0.join(format!("Northstar safety copy {n}"))).unwrap_err().0, 404); }
    remove(&good).unwrap();
    assert!(!good.exists());
}
/// Whatever a crash has left of half a copy goes, and nothing that could be somebody's.
#[test]
fn half_a_copy_is_cleared_away_at_every_stage() {
    let d = dir("half");
    let h = |n: &str| d.0.join(format!("Northstar safety copy {n}.half"));
    std::fs::create_dir(h("empty")).unwrap();
    put(h("begun").join(format!("{MARK}.77-0.half")), "{");
    put(h("text").join(format!("{READ}.77-3.half")), "N");
    put(h("text").join(MARK), r#"{"northstar":"safety copy","whole":false}"#);
    put(h("text").join("Data/backups/x.half"), "x");
    for n in ["empty", "begun", "text"] { clear_half(&h(n)).unwrap(); assert!(!h(n).exists(), "{n}"); }
    put(h("mine").join("Data/mine.txt"), "mine");
    put(h("photos").join("photo.jpg"), "mine");
    put(d.0.join("Northstar safety copy/x"), "mine");
    for p in [h("mine"), h("photos"), d.0.join("Northstar safety copy")] { let _ = clear_half(&p); assert!(p.is_dir(), "{}", p.display()); }
}
#[test]
fn places_as_a_person_types_them() {
    assert!(typed("").is_err() && typed("Backup").is_err() && typed("/tmp/../etc").is_err());
    let d = dir("typed");
    assert_eq!(typed(&format!(" \"{}\" ", d.0.display())).unwrap(), d.0);
    assert_eq!((place_name(Path::new("/media/Stick/Northstar safety copy")), place_name(Path::new("e:\\x\\y"))), ("/media/Stick".into(), "E:".into()));
    assert!(["day", "week", "month"].iter().all(|e| days(e).is_some()) && days("").is_none());
}
#[test]
fn the_paper_beside_a_copy_says_which_code() {
    let t = read_me(&Holds { chats: 3, code: key::Paper { made: 0, name: "K7QF".into() }, ..Holds::default() });
    assert!(t.contains("The recovery code named K7QF that you made on 19") && t.contains("Not in it") && !t.contains('\u{2014}'), "{t}");
}
