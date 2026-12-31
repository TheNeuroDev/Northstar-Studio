//! The key and the recovery code. Losing the key is losing every chat, so this is tried hardest.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::{chats::no_halves, key::{self, Whose}, settings, tests::{Home, home}, *};
use serde_json::{Value, json};

const SAID: &str = "The heron keeps nine blue buttons.";
fn store(h: &Home) { let d = h.open(); settings::set(&d.db().unwrap(), "x.json", "said", &json!(SAID)).unwrap(); }
fn said(h: &Home) -> Option<Value> { settings::get(&h.open().db().unwrap(), "x.json", "said").unwrap() }
fn file(h: &Home, name: &str) -> Value { serde_json::from_str(&h.read(name)).unwrap() }
const FILES: [&str; 2] = ["Data/northstar.key", "Data/backups/northstar.key"];
/// As if this folder now lay on another computer: no lock of the system opens anything here.
fn elsewhere(h: &Home) { for f in FILES { let mut v = file(h, f); for l in v["locks"].as_array_mut().unwrap() { if l["kind"] != "recovery" { l["sealed"] = json!("AAAA"); } } h.write(f, v.to_string()); } }
fn shut_out(h: &Home) -> String { let e = Data::open(h.places()).err().unwrap(); assert!(key::is_locked(&e), "{e}"); e.0 }

#[test]
fn a_start_needs_nothing_from_anyone_and_the_key_lies_there_twice() {
    let h = home();
    store(&h);
    assert_eq!(said(&h), Some(json!(SAID)));
    assert_eq!(h.read(FILES[0]), h.read(FILES[1]));
    // Either of the two is enough, however it went, and the other one is made again.
    for (gone, how) in [(0, None), (1, None), (0, Some("")), (0, Some("{\"id\":")), (1, Some("\0\0\0\0")), (0, Some("{\"version\":1,\"id\":\"x\",\"locks\":[]}"))] {
        match how { None => std::fs::remove_file(h.0.join(FILES[gone])).unwrap(), Some(t) => h.write(FILES[gone], t) }
        assert_eq!(said(&h), Some(json!(SAID)), "{gone} {how:?}");
        assert_eq!(h.read(FILES[0]), h.read(FILES[1]), "{gone} {how:?}");
    }
}
#[test]
fn the_database_is_never_replaced_because_its_key_is_missing_or_locked() {
    let h = home();
    store(&h);
    h.open().back_up().unwrap();
    let all = |h: &Home| { let mut l: Vec<_> = list(&h.0.join("Data")).unwrap().into_iter().chain(list(&h.0.join("Data/backups")).unwrap()).filter(|p| p.extension().is_some_and(|e| e == "db")).map(|p| (p.clone(), std::fs::read(p).unwrap())).collect(); l.sort(); l };
    let was = all(&h);
    let keys = FILES.map(|f| h.read(f));
    for f in FILES { std::fs::remove_file(h.0.join(f)).unwrap(); }
    for _ in 0..2 { let e = Data::open(h.places()).err().unwrap().0; assert!(e.contains("northstar.key is missing or broken") && e.contains("Nothing was changed"), "{e}"); }
    assert!(FILES.iter().all(|f| !h.0.join(f).exists()) && all(&h) == was);
    // Only the copies of the database are left: still no new key.
    std::fs::rename(h.0.join("Data/northstar.db"), h.0.join("away.db")).unwrap();
    assert!(Data::open(h.places()).is_err() && FILES.iter().all(|f| !h.0.join(f).exists()));
    std::fs::rename(h.0.join("away.db"), h.0.join("Data/northstar.db")).unwrap();
    for (f, k) in FILES.iter().zip(&keys) { h.write(f, k); }
    elsewhere(&h);
    for _ in 0..2 { let e = shut_out(&h); assert!(e.contains("recovery code"), "{e}"); }
    assert_eq!(all(&h), was, "nothing was put aside or made");
    let (text, back) = import::way_back(h.places());
    assert!(back == import::Back::NoStore && text.contains("left as they are"), "{text}");
    assert_eq!(all(&h), was);
}
#[test]
fn the_recovery_code_opens_the_store_on_another_computer() {
    let h = home();
    store(&h);
    let p = h.places();
    assert_eq!(key::recovery(&p).unwrap(), "none");
    let code = key::new_code(&p).unwrap();
    assert_eq!((code.len(), key::recovery(&p).unwrap()), (34, "unchecked"));
    assert!(key::confirm(&p, &code).unwrap() && key::recovery(&p).unwrap() == "checked");
    // Only the folder comes along, and the code on paper.
    let to = home();
    std::fs::remove_dir_all(to.0.join("Data")).ok();
    copy_all(&h.0.join("Data"), &to.0.join("Data"));
    elsewhere(&to);
    shut_out(&to);
    // As a person types it.
    let typed = format!("  {} ", code.to_lowercase().replace('-', " ").replace('0', "o").replace('1', "l"));
    assert!(key::recover(&to.places(), &typed).unwrap());
    assert_eq!(said(&to), Some(json!(SAID)));
    assert_eq!(said(&to), Some(json!(SAID)), "and from now on without the code");
    // The code still counts there, and the first computer's own lock is not thrown away.
    assert!(file(&to, FILES[0])["locks"].as_array().unwrap().len() >= 3 && key::confirm(&to.places(), &code).unwrap());
    assert_eq!(said(&h), Some(json!(SAID)));
}
fn copy_all(from: &Path, to: &Path) { std::fs::create_dir_all(to).unwrap(); for p in list(from).unwrap() { let n = to.join(p.file_name().unwrap()); if p.is_dir() { copy_all(&p, &n) } else { std::fs::copy(p, n).unwrap(); } } }
#[test]
fn a_wrong_code_and_a_slip_of_the_pen_open_nothing_and_change_nothing() {
    let h = home();
    let other = home();
    store(&h);
    store(&other);
    let code = key::new_code(&h.places()).unwrap();
    let wrong = key::new_code(&other.places()).unwrap();
    elsewhere(&h);
    let was = FILES.map(|f| h.read(f));
    assert!(!key::recover(&h.places(), &wrong).unwrap() && !key::confirm(&h.places(), &wrong).unwrap());
    // Every single letter that is wrong, and every two neighbours that changed places, are seen as a slip or open nothing.
    let l: Vec<char> = code.chars().collect();
    let mut seen = 0;
    for i in (0..l.len()).filter(|i| l[*i] != '-') {
        for c in "0123456789ABCDEFGHJKMNPQRSTVWXYZ".chars().filter(|c| *c != l[i]) { let mut t = l.clone(); t[i] = c; match key::recover(&h.places(), &t.iter().collect::<String>()) { Ok(o) => assert!(!o), Err(_) => seen += 1 } }
    }
    assert!(seen > 850, "{seen} of 868");
    for bad in ["", " ", "ABCD", &code[..33], &format!("{code}A"), &code.replace('-', "U"), "пароль"] { assert!(key::recover(&h.places(), bad).err().unwrap().0.contains("28 letters"), "{bad}"); }
    assert_eq!(FILES.map(|f| h.read(f)), was);
    assert!(key::recover(&h.places(), &code).unwrap());
}
/// The code on paper always opens the store, wherever the making of a new one was cut off.
#[test]
fn a_new_code_takes_over_only_after_it_was_typed_back() {
    let h = home();
    store(&h);
    let p = h.places();
    let first = key::new_code(&p).unwrap();
    assert!(key::confirm(&p, &first).unwrap());
    let before = h.read(FILES[0]);
    let second = key::new_code(&p).unwrap(); // shown, and then the light went out
    let third = key::new_code(&p).unwrap(); // the second was never checked: it is gone
    assert_eq!(key::recovery(&p).unwrap(), "checked");
    let opens = |c: &str| { let t = home(); copy_all(&h.0.join("Data"), &t.0.join("Data")); elsewhere(&t); let o = key::recover(&t.places(), c).unwrap(); assert!(!o || said(&t) == Some(json!(SAID))); o };
    assert_eq!([&first, &second, &third].map(|c| opens(c)), [true, false, true]);
    // Cut off between the two files: the older one is in the copy, and the start makes them the same.
    h.write(FILES[1], before);
    assert!(opens(&first) && opens(&third));
    h.open();
    assert_eq!(h.read(FILES[0]), h.read(FILES[1]));
    assert!(key::confirm(&p, &third).unwrap());
    assert_eq!([&first, &second, &third].map(|c| opens(c)), [false, false, true]);
}
#[test]
fn a_lock_of_a_kind_from_a_later_version_stays() {
    let h = home();
    store(&h);
    let mut v = file(&h, FILES[0]);
    v["later"] = json!({ "a": 1 });
    v["locks"].as_array_mut().unwrap().insert(0, json!({ "kind": "password", "salt": "x", "sealed": "AAAA" }));
    for f in FILES { h.write(f, v.to_string()); }
    let code = key::new_code(&h.places()).unwrap();
    assert!(key::confirm(&h.places(), &code).unwrap());
    elsewhere(&h);
    assert!(key::recover(&h.places(), &code).unwrap() && said(&h) == Some(json!(SAID)));
    let n = file(&h, FILES[0]);
    assert!(n["later"] == v["later"] && n["locks"].as_array().unwrap().contains(&json!({ "kind": "password", "salt": "x", "sealed": "AAAA" })), "{n}");
}
/// A database of another key is not damaged, only not ours. With no good copy at hand nothing is put in its place.
#[test]
fn a_database_of_another_key_is_left_alone() {
    let (h, other) = (home(), home());
    store(&h);
    store(&other);
    let theirs = std::fs::read(other.0.join("Data/northstar.db")).unwrap();
    h.write("Data/northstar.db", &theirs);
    let e = Data::open(h.places()).err().unwrap().0;
    assert!(e.contains("another key") && std::fs::read(h.0.join("Data/northstar.db")).unwrap() == theirs, "{e}");
    // Readable by anyone: that is not taken over in silence either.
    std::fs::remove_file(h.0.join("Data/northstar.db")).unwrap();
    rusqlite::Connection::open(h.0.join("Data/northstar.db")).unwrap().execute_batch("CREATE TABLE owners(id)").unwrap();
    let e = Data::open(h.places()).err().unwrap().0;
    assert!(e.contains("before the store was encrypted"), "{e}");
    // The key file that belongs to the database counts, not the one that lies nearer.
    h.write("Data/northstar.db", &theirs);
    h.write(FILES[1], other.read(FILES[0]));
    assert_eq!(said(&h), Some(json!(SAID)));
    assert_eq!(h.read(FILES[0]), other.read(FILES[0]));
}
#[test]
fn the_mark_tells_whose_a_database_is() {
    let h = home();
    store(&h);
    let k = key::get(&h.places()).unwrap();
    let is = |name: &str, b: &[u8]| { h.write(name, b); key::whose(&k, &h.0.join(name)).unwrap() };
    assert_eq!(key::whose(&k, &h.places().db()).unwrap(), Whose::Ours);
    assert_eq!([is("a", b""), is("b", b"gone"), is("c", &[0; 8192]), is("d", &[7; 8192]), is("e", &[7; 8193])], [Whose::Broken, Whose::Broken, Whose::Broken, Whose::Other, Whose::Broken]);
}
/// Every place a key file can be cut off at while it is written: the start after it finds a whole one.
#[test]
fn a_key_file_that_was_cut_off_anywhere_loses_nothing() {
    let h = home();
    store(&h);
    let code = key::new_code(&h.places()).unwrap();
    key::confirm(&h.places(), &code).unwrap();
    let whole = std::fs::read(h.0.join(FILES[0])).unwrap();
    for n in (0..whole.len()).step_by(37) {
        h.write(FILES[n % 2], &whole[..n]);
        h.write("Data/northstar.key.1-1.half", &whole[..n]);
        assert_eq!(said(&h), Some(json!(SAID)), "cut at {n}");
        assert!(key::confirm(&h.places(), &code).unwrap());
    }
    h.open().begin().unwrap();
    no_halves(&h.0.join("Data")).unwrap();
    assert!(list(&h.0.join("Data")).unwrap().iter().all(|p| p.extension().is_none_or(|e| e != "half")));
}
/// A lock that the system couldn't give when the store was made comes the next day, and one that opens is not made twice.
#[test]
fn a_missing_lock_is_made_later() {
    let h = home();
    store(&h);
    let n = file(&h, FILES[0])["locks"].as_array().unwrap().len();
    h.open().daily().unwrap();
    assert_eq!(file(&h, FILES[0])["locks"].as_array().unwrap().len(), n, "one of each kind");
    assert_eq!(key::ways(&h.places()).unwrap().iter().filter(|w| w.1).count(), n);
    let d = h.open(); // it runs, and then the lock is of no use any more
    elsewhere(&h);
    d.daily().unwrap();
    drop(d);
    assert_eq!(said(&h), Some(json!(SAID)));
}
/// GitHub's Windows has no security chip. The same calls, with Windows' own software in the chip's place.
#[cfg(windows)]
#[test]
fn the_way_of_the_chip_works() {
    use crate::platform::keep::windows::with_key;
    let soft = windows::Win32::Security::Cryptography::MS_KEY_STORAGE_PROVIDER;
    let b = with_key(soft, &[7; 32], true).unwrap();
    assert_eq!(with_key(soft, &b, false).unwrap(), [7; 32]);
    assert!(b.len() == 256 && with_key(soft, &[7; 256], false).is_err());
}
