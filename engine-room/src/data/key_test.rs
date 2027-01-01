//! The key and the recovery code. Losing the key is losing every chat, so this is tried hardest.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::{key::{self, Whose}, settings, tests::{Home, home}, *};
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
    v["locks"].as_array_mut().unwrap().insert(0, json!({ "kind": "of a later version", "salt": "x", "sealed": "AAAA" }));
    for f in FILES { h.write(f, v.to_string()); }
    let code = key::new_code(&h.places()).unwrap();
    assert!(key::confirm(&h.places(), &code).unwrap());
    elsewhere(&h);
    assert!(key::recover(&h.places(), &code).unwrap() && said(&h) == Some(json!(SAID)));
    let n = file(&h, FILES[0]);
    assert!(n["later"] == v["later"] && n["locks"].as_array().unwrap().contains(&json!({ "kind": "of a later version", "salt": "x", "sealed": "AAAA" })), "{n}");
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
        for f in FILES { h.write(&format!("{f}.1-1.half"), &whole[..n]); }
        assert_eq!(said(&h), Some(json!(SAID)), "cut at {n}");
        assert!(key::confirm(&h.places(), &code).unwrap());
    }
    h.open().begin().unwrap();
    assert!(list(&h.0.join("Data")).unwrap().iter().chain(&list(&h.0.join("Data/backups")).unwrap()).all(|p| p.extension().is_none_or(|e| e != "half")));
}
/// The key is good, and only its copy can't be written now: the store opens all the same.
#[test]
fn a_copy_of_the_key_that_can_not_be_written_keeps_nobody_out() {
    let h = home();
    store(&h);
    std::fs::remove_file(h.0.join(FILES[1])).unwrap();
    std::fs::create_dir_all(h.0.join(FILES[1]).join("in the way")).unwrap();
    let e = Data::open(h.places()).err();
    std::fs::remove_dir_all(h.0.join(FILES[1])).unwrap();
    assert!(e.is_none(), "{e:?}");
    assert_eq!((said(&h), h.read(FILES[0])), (Some(json!(SAID)), h.read(FILES[1])));
    assert!(key::recover(&home().places(), "ABCD").is_err());
}
/// A lock that the system couldn't give when the store was made comes later, and one that opens is not made twice.
#[test]
fn a_missing_or_dead_lock_is_made_again() {
    let h = home();
    store(&h);
    let locks = |h: &Home| file(h, FILES[0])["locks"].as_array().unwrap().len();
    let n = locks(&h);
    let d = h.open();
    d.upkeep(true).unwrap();
    assert!(locks(&h) == n && d.notices().is_empty(), "one of each kind");
    assert_eq!(key::ways(&h.places()).unwrap().iter().filter(|w| w.1 == "yes").count(), n);
    // It runs, and then the lock is of no use any more: a cleared chip, a new password from an administrator.
    elsewhere(&h);
    let of = |h: &Home, kind: &str| file(h, FILES[0])["locks"].as_array().unwrap().iter().filter(|l| l["kind"] == kind).count();
    let (own, before) = (crate::platform::keep::KEEPERS.iter().filter(|k| k.sign_in).map(|k| k.kind).collect::<Vec<_>>(), file(&h, FILES[0]));
    if !own.is_empty() { // before the sign-in a good one doesn't open either
        d.upkeep(false).unwrap();
        assert!(own.iter().all(|k| of(&h, k) == before["locks"].as_array().unwrap().iter().filter(|l| l["kind"] == *k).count()));
    }
    d.upkeep(true).unwrap();
    assert!(d.notices().len() == n && d.notices()[0].contains("Nothing is lost"), "{:?}", d.notices());
    d.upkeep(true).unwrap();
    assert_eq!(d.notices().len(), n);
    drop(d);
    assert_eq!(said(&h), Some(json!(SAID)));
    // It never grows without end.
    for _ in 0..6 { let d = h.open(); elsewhere(&h); d.upkeep(true).unwrap(); }
    assert!(locks(&h) <= 5, "{}", locks(&h));
    // A lock that can't be opened again is none.
    assert!(!h.read(FILES[0]).contains("one that lies"));
    // Both key files gone while it runs: the same key is written again, and the paper needs a new code.
    let d = h.open();
    for f in FILES { std::fs::remove_file(h.0.join(f)).unwrap(); }
    d.upkeep(true).unwrap();
    assert!(d.notices().last().unwrap().contains("new recovery code") && key::recovery(&h.places()).unwrap() == "none", "{:?}", d.notices());
    drop(d);
    assert_eq!(said(&h), Some(json!(SAID)));
    if cfg!(windows) { return; } // there an open database can't be swapped
    // But never beside a database that isn't its own.
    let (d, other) = (h.open(), home());
    store(&other);
    for f in FILES { std::fs::remove_file(h.0.join(f)).unwrap(); }
    std::fs::copy(other.0.join("Data/northstar.db"), h.0.join("Data/northstar.db")).unwrap();
    d.upkeep(true).unwrap();
    assert!(FILES.iter().all(|f| !h.0.join(f).exists()) && d.notices().last().unwrap().contains("gone from the disk"), "{:?}", d.notices());
}
/// A store that has no copy of its database yet, and one whose only database was put aside as damaged.
#[test]
fn a_lone_database_counts_and_so_does_a_damaged_one() {
    let h = home();
    store(&h);
    std::fs::remove_dir_all(h.0.join("Data/backups")).unwrap();
    std::fs::remove_file(h.0.join(FILES[0])).unwrap();
    let no = |h: &Home| Data::open(h.places()).err().is_some_and(|e| e.0.contains("missing or broken")) && !h.0.join(FILES[0]).exists();
    assert!(no(&h));
    std::fs::rename(h.0.join("Data/northstar.db"), h.0.join("Data/northstar.damaged-1.db")).unwrap();
    assert!(no(&h));
}
/// A lock that gives a key, but another store's: it is not taken, whatever the database looks like.
#[test]
fn a_lock_with_another_key_in_it_opens_nothing() {
    let (h, other) = (home(), home());
    store(&h);
    store(&other);
    let theirs = file(&other, FILES[0])["locks"].clone();
    for f in FILES { let mut v = file(&h, f); v["locks"] = theirs.clone(); h.write(f, v.to_string()); }
    assert!(shut_out(&h).contains("another key"));
}
/// Neither the content's hash nor its first letters: whoever has the same picture could look whether it is here.
#[test]
fn a_file_name_tells_nothing_about_what_is_in_it() {
    let h = home();
    let d = h.open();
    let raw = vec![9u8; 5000];
    let hash = crate::sha256_hex(&raw);
    d.save_chat(json!({ "id": "c_names0001", "messages": [{ "images": [format!("data:image/png;base64,{}", base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &raw))] }] }).to_string().as_bytes()).unwrap();
    d.set_aside("x.json", &raw).unwrap();
    let mut n = 0;
    for dir in ["attachments", "unreadable"] { for p in list(&h.0.join("Data").join(dir)).unwrap() { for f in if p.is_dir() { list(&p).unwrap() } else { vec![p] } { n += 1; let name = f.display().to_string(); assert!((0..hash.len() - 7).all(|i| !name.contains(&hash[i..i + 8])) && std::fs::read(&f).unwrap().len() == raw.len() + crate::seal::MORE, "{f:?}"); } } }
    assert_eq!(n, 2);
}
/// Two sealed files that changed places: neither is taken for the other, and both are still there.
#[test]
fn a_sealed_file_opens_only_in_its_own_place() {
    let h = home();
    let d = h.open();
    for (n, b) in [("unreadable/a", "one"), ("unreadable/b", "two")] { d.write_sealed(n, b.as_bytes()).unwrap(); }
    std::fs::rename(h.0.join("Data/unreadable/a"), h.0.join("Data/unreadable/c")).unwrap();
    std::fs::copy(h.0.join("Data/unreadable/b"), h.0.join("Data/unreadable/a")).unwrap();
    assert_eq!([d.read_sealed("unreadable/a").unwrap(), d.read_sealed("unreadable/b").unwrap()], [None, Some(b"two".to_vec())]);
    assert!(h.0.join("Data/unreadable/a.damaged").exists() && !h.0.join("Data/unreadable/a").exists());
    // The same content twice doesn't look the same.
    d.write_sealed("unreadable/b", b"two").unwrap();
    assert_ne!(std::fs::read(h.0.join("Data/unreadable/b")).unwrap(), std::fs::read(h.0.join("Data/unreadable/a.damaged")).unwrap());
}
/// The code belongs to the key file, and the database beside it to another one: said, not hidden behind a lock that opens nothing.
#[test]
fn recovering_beside_the_database_of_another_store_says_so() {
    let (h, other) = (home(), home());
    store(&h);
    store(&other);
    let code = key::new_code(&h.places()).unwrap();
    std::fs::copy(other.0.join("Data/northstar.db"), h.0.join("Data/northstar.db")).unwrap();
    elsewhere(&h);
    let was = h.read(FILES[0]);
    assert!(key::recover(&h.places(), &code).err().unwrap().0.contains("another key"));
    assert_eq!(h.read(FILES[0]), was);
}
/// GitHub's Windows has no security chip: the same calls, with Windows' own software in the chip's place.
#[cfg(windows)]
#[test]
#[ignore = "one at a time, and with accounts of its own: tests\\data_chip_test.ps1 runs it"]
fn the_way_of_the_chip() {
    use crate::platform::{keep::windows::{open_as_other, open_to_all, open_with, seal_with}, own_user};
    let soft = windows::Win32::Security::Cryptography::MS_KEY_STORAGE_PROVIDER;
    let file = std::path::PathBuf::from(std::env::var("NS_CHIP_FILE").unwrap());
    let owner = file.with_extension("owner");
    match std::env::var("NS_CHIP").unwrap().as_str() {
        "seal" => { std::fs::write(file, seal_with(soft, &[7; 32]).unwrap()).unwrap(); std::fs::write(owner, own_user().unwrap()).unwrap(); }
        "open" => assert_eq!(open_with(soft, &std::fs::read(file).unwrap()).unwrap(), [7; 32]),
        "refused" => println!("refused: {}", open_with(soft, &std::fs::read(file).unwrap()).unwrap_err()),
        "as-owner" => println!("refused: {}", open_as_other(soft, &std::fs::read_to_string(owner).unwrap(), &std::fs::read(file).unwrap()).unwrap_err()),
        // Somebody made a key under our name that everybody may use: it is replaced, not used.
        "foreign" => { open_to_all(soft).unwrap(); let b = seal_with(soft, &[7; 32]).unwrap(); assert_eq!(open_with(soft, &b).unwrap(), [7; 32]); std::fs::write(file, b).unwrap(); }
        // What a cleared chip leaves behind: a lock that no key opens any more. Sealing again makes a new one.
        "lost" => { open_to_all(soft).unwrap(); /* a new key under the old name */ assert!(open_with(soft, &std::fs::read(&file).unwrap()).is_err()); std::fs::write(file, seal_with(soft, &[7; 32]).unwrap()).unwrap(); }
        x => panic!("{x}"),
    }
}
/// The first file can be read, but its locks are broken: the second one opens the store and mends the first.
#[test]
fn a_key_file_with_dead_locks_does_not_hide_the_good_one() {
    let h = home();
    store(&h);
    let good = h.read(FILES[0]);
    for bad in FILES {
        elsewhere(&h);
        let dead = h.read(FILES[0]);
        for f in FILES { h.write(f, if f == bad { &dead } else { &good }); }
        assert_eq!(said(&h), Some(json!(SAID)), "{bad}");
        assert!(h.read(FILES[0]) == h.read(FILES[1]) && !h.read(FILES[0]).contains("AAAA\""), "{bad}");
    }
}
/// The newer file has dead locks, and only it knows the code on the paper.
#[test]
fn a_code_that_only_the_dead_key_file_knows_is_kept() {
    let h = home();
    store(&h);
    let p = h.places();
    let older = h.read(FILES[1]);
    let code = key::new_code(&p).unwrap();
    assert!(key::confirm(&p, &code).unwrap());
    elsewhere(&h);
    h.write(FILES[1], &older);
    assert_eq!(said(&h), Some(json!(SAID)));
    elsewhere(&h);
    assert!(key::recover(&p, &code).unwrap());
    assert_eq!(said(&h), Some(json!(SAID)));
}
/// The second key file opens, but it belongs to another store: it is no help, and it is not written over the right one.
#[test]
fn a_second_key_file_of_another_store_does_not_count() {
    let (h, other) = (home(), home());
    store(&h);
    store(&other);
    elsewhere(&h);
    h.write(FILES[1], other.read(FILES[0]));
    let was = FILES.map(|f| h.read(f));
    shut_out(&h);
    assert_eq!(FILES.map(|f| h.read(f)), was);
}
/// A store from before the encryption has no key file, and nobody should look for one.
#[test]
fn a_readable_store_is_called_that() {
    let h = home();
    std::fs::create_dir_all(h.0.join("Data")).unwrap();
    rusqlite::Connection::open(h.0.join("Data/northstar.db")).unwrap().execute_batch("CREATE TABLE a (b); PRAGMA user_version = 1;").unwrap();
    let e = Data::open(h.places()).err().unwrap().0;
    assert!(e.contains("before the store was encrypted") && !h.0.join(FILES[0]).exists(), "{e}");
}
/// Another program of Northstar's changes the key file at the same time, as it should: it waits, and it is waited for.
#[test]
fn two_who_write_the_key_file_wait_for_each_other() {
    let h = home();
    store(&h);
    let p = h.places();
    let wait = h.0.join("Data/key-in-use");
    let other = std::thread::spawn({ let (p, wait) = (p.clone(), wait.clone()); move || for i in 0..40 {
        let l = std::fs::File::options().write(true).open(&wait).unwrap();
        l.lock().unwrap();
        let mut v: Value = serde_json::from_slice(&std::fs::read(p.data.join("northstar.key")).unwrap()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(3));
        v["locks"].as_array_mut().unwrap().push(json!({ "kind": format!("later {i}"), "sealed": "AAAA" }));
        for f in ["northstar.key", "backups/northstar.key"] { chats::write_whole(&p.data.join(f), v.to_string().as_bytes()).unwrap(); }
        drop(l);
        std::thread::sleep(std::time::Duration::from_millis(1));
    } });
    let mut n = 0;
    while !other.is_finished() || n < 5 { let c = key::new_code(&p).unwrap(); assert!(key::confirm(&p, &c).unwrap(), "code {n} was lost"); n += 1; }
    other.join().unwrap();
    let v = file(&h, FILES[0]);
    for i in 0..40 { assert!(v["locks"].as_array().unwrap().iter().any(|l| l["kind"] == format!("later {i}")), "{i} was lost"); }
    // The others wait too.
    let (d, code) = (h.open(), key::new_code(&p).unwrap());
    let l = std::fs::File::options().write(true).open(&wait).unwrap();
    l.lock().unwrap();
    std::thread::scope(|s| {
        let all = [s.spawn(|| { d.upkeep(true).unwrap(); }), s.spawn(|| { key::recover(&p, &code).unwrap(); }), s.spawn(|| { key::get(&p).unwrap(); })];
        std::thread::sleep(std::time::Duration::from_millis(400));
        let early = all.iter().map(|t| t.is_finished()).collect::<Vec<_>>();
        drop(l);
        assert_eq!(early, [false; 3]);
    });
}
/// What a chip says when it only can't answer now. Its key is still in there, so no new one is made.
#[test]
fn a_busy_chip_has_lost_nothing() {
    use crate::platform::keep::passing;
    for c in ["0x80280921", "0x80280922", "0x80280908", "0x80284008", "0x80090030", "0x800706BA"] { assert!(passing(&format!("finding the key: {c} words")), "{c}"); }
    for c in ["finding the key: 0x80090016 Keyset does not exist", "0x8009000B", "0x8028001F", "another account may use the key", "it gave something else back"] { assert!(!passing(c), "{c}"); }
}
/// The name of a code says which paper it is, stands beside its lock, and gives nothing of the code away.
#[test]
fn a_code_has_a_name_that_says_nothing_about_it() {
    let h = home();
    store(&h);
    let p = h.places();
    assert!(key::paper(&p, true).unwrap().is_none() && key::paper(&p, false).unwrap().is_none());
    let (a, b) = (key::new_code(&p).unwrap(), key::new_code(&p).unwrap());
    let (x, y) = (key::called(&a).unwrap(), key::called(&b.to_lowercase().replace('-', "  ")).unwrap());
    assert!([&x, &y].iter().all(|n| n.len() == 4 && n.bytes().all(|c| b"0123456789ABCDEFGHJKMNPQRSTVWXYZ".contains(&c))) && x != y, "{x} {y}");
    assert!(key::paper(&p, true).unwrap().is_none() && key::paper(&p, false).unwrap().unwrap().name == y);
    assert!(key::confirm(&p, &b).unwrap() && key::paper(&p, true).unwrap().unwrap().name == y);
    assert!(!a.replace('-', "").contains(&x) || !b.replace('-', "").contains(&y), "it is no piece of the code");
    assert!(FILES.iter().all(|f| file(&h, f)["locks"].as_array().unwrap().iter().any(|l| l["name"] == y.as_str())));
    // One from before there were names gets its name when it is typed the next time. What is no name isn't shown.
    for (had, shown) in [(json!(null), ""), (json!("<b>x"), ""), (json!("K7QFK7QF"), ""), (json!("K7QF"), "K7QF")] {
        for f in FILES { let mut v = file(&h, f); for l in v["locks"].as_array_mut().unwrap() { if l["kind"] == "recovery" { l["name"] = had.clone(); } } h.write(f, v.to_string()); }
        assert_eq!(key::paper(&p, true).unwrap().unwrap().name, shown);
    }
    assert!(key::confirm(&p, &b).unwrap() && key::paper(&p, true).unwrap().unwrap().name == y);
    assert!(key::called("AB").is_err_and(|e| key::is_slip(&e)));
}

/* ---------------- "Password locks files too" ---------------- */
use crate::login::password::Way;
const WORD: &str = "seven blue herons";
fn with(word: &str) -> (Way, [u8; 32]) { let w = Way::new().unwrap(); let f = w.work(word).unwrap().files().unwrap(); (w, f) }
fn paper(h: &Home) -> String { let c = key::new_code(&h.places()).unwrap(); assert!(key::confirm(&h.places(), &c).unwrap()); c }
fn kinds(h: &Home, f: &str) -> Vec<String> { file(h, f)["locks"].as_array().unwrap().iter().map(|l| l["kind"].as_str().unwrap().into()).collect() }
/// Whether the system opens it by itself again, each system in its own way (or two), with the paper beside that and no password.
fn by_itself(h: &Home) -> bool { let (own, rest): (Vec<_>, Vec<_>) = kinds(h, FILES[0]).into_iter().partition(|k| crate::platform::keep::KEEPERS.iter().any(|s| s.kind == k.as_str())); !own.is_empty() && rest == ["recovery"] }
/// What a start does: by itself when it can, else with this password.
fn starts(h: &Home, word: &str) -> Option<Data> {
    if !key::closed(&h.places()).unwrap() { return Some(h.open()); }
    let e = Data::open(h.places()).err().unwrap(); assert!(e.0.contains("locked with your password") && !key::is_locked(&e), "{e}");
    key::by_password(&h.places(), word).unwrap().map(|(k, ..)| Data::open_with(h.places(), Some(k)).unwrap())
}
fn reads(d: &Data) -> bool { settings::get(&d.db().unwrap(), "x.json", "said").unwrap() == Some(json!(SAID)) }
fn cut<T>(after: i32, f: impl FnOnce() -> T) -> T { key::CUT.with(|c| c.set(after)); let r = f(); key::CUT.with(|c| c.set(i32::MAX)); r }

#[test]
fn a_closed_store_opens_with_the_password_or_the_paper_and_nothing_else() {
    let h = home();
    store(&h);
    let (way, k) = with(WORD);
    { let d = h.open(); assert!(key::close(&h.places(), &d.key, &way, &k).err().unwrap().0.contains("recovery code first")); }
    let none = key::new_code(&h.places()).unwrap(); // made, but nobody typed it back
    { let d = h.open(); assert!(key::close(&h.places(), &d.key, &way, &k).is_err()); }
    assert!(!key::closed(&h.places()).unwrap() && key::confirm(&h.places(), &none).unwrap());
    { let d = h.open(); key::close(&h.places(), &d.key, &way, &k).unwrap(); assert!(reads(&d), "what is open stays open"); d.upkeep(true).unwrap(); }
    for f in FILES { assert_eq!(kinds(&h, f), ["recovery", "password"]); }
    assert!(key::closed(&h.places()).unwrap() && !h.read(FILES[0]).contains("heron"));
    for bad in ["", "seven blue heron", "Seven blue herons", "seven blue herons "] { assert!(starts(&h, bad).is_none(), "{bad}"); }
    { let d = starts(&h, WORD).unwrap(); assert!(reads(&d)); d.upkeep(true).unwrap(); d.daily().unwrap(); }
    assert_eq!(kinds(&h, FILES[0]), ["recovery", "password"], "the daily look made no other way in");
    // One key file is enough, and a key file that vanishes while it is open comes back as it was.
    std::fs::remove_file(h.0.join(FILES[0])).unwrap();
    { let d = starts(&h, WORD).unwrap(); assert!(reads(&d) && h.read(FILES[0]) == h.read(FILES[1])); for f in FILES { std::fs::remove_file(h.0.join(f)).unwrap(); } d.upkeep(true).unwrap(); }
    assert_eq!(kinds(&h, FILES[1]), ["recovery", "password"]);
    assert!(reads(&starts(&h, WORD).unwrap()));
    // The paper opens it, and then the system does by itself again.
    assert!(key::knows_code(&h.places(), &none).unwrap() && key::recover(&h.places(), &none).unwrap() && !key::closed(&h.places()).unwrap());
    assert!(said(&h) == Some(json!(SAID)) && by_itself(&h), "{:?}", kinds(&h, FILES[0]));
}
#[test]
fn the_password_is_changed_and_the_store_opened_up_again() {
    let h = home();
    store(&h);
    paper(&h);
    let ((w1, k1), (w2, k2)) = (with(WORD), with("another sentence"));
    { let d = h.open(); key::close(&h.places(), &d.key, &w1, &k1).unwrap(); key::also(&h.places(), &d.key, &w2, &k2).unwrap(); }
    for w in [WORD, "another sentence"] { let t = home(); std::fs::remove_dir_all(t.0.join("Data")).ok(); copy_all(&h.0.join("Data"), &t.0.join("Data")); assert!(reads(&starts(&t, w).unwrap()), "{w}"); assert_eq!(kinds(&t, FILES[1]), ["recovery", "password"], "the one that was typed counts"); }
    { let d = starts(&h, WORD).unwrap(); assert!(key::only(&h.places(), &d.key, &w2).is_err(), "it was dropped"); key::also(&h.places(), &d.key, &w2, &k2).unwrap(); key::only(&h.places(), &d.key, &w2).unwrap(); }
    assert!(starts(&h, WORD).is_none());
    { let d = starts(&h, "another sentence").unwrap(); key::reopen(&h.places(), &d.key).unwrap(); d.upkeep(true).unwrap(); }
    assert!(said(&h) == Some(json!(SAID)) && by_itself(&h), "{:?}", kinds(&h, FILES[0]));
}
/// The light goes out before any of the files is written: something that the person has always opens the store, and nothing in it is lost.
#[test]
fn cut_off_anywhere_it_still_opens() {
    let mut states = Vec::new();
    for n in 0..5 {
        let h = home();
        store(&h);
        let code = paper(&h);
        let ((w1, k1), (w2, k2)) = (with(WORD), with("another sentence"));
        { let d = h.open(); assert_eq!(cut(n, || key::close(&h.places(), &d.key, &w1, &k1)).is_ok(), n == 4, "{n}"); }
        states.push(key::closed(&h.places()).unwrap());
        assert!(reads(&starts(&h, WORD).unwrap()), "closing, {n}");
        assert_eq!(kinds(&h, FILES[0]).contains(&"password".to_string()), n == 4, "nothing half done is left, {n}");
        { let d = starts(&h, WORD).unwrap(); if n < 4 { key::close(&h.places(), &d.key, &w1, &k1).unwrap(); } assert_eq!(cut(n, || key::also(&h.places(), &d.key, &w2, &k2)).is_ok(), n >= 2, "{n}"); }
        assert!(key::closed(&h.places()).unwrap() && reads(&starts(&h, WORD).unwrap()), "another password, {n}");
        { let d = starts(&h, WORD).unwrap(); key::also(&h.places(), &d.key, &w2, &k2).unwrap(); let _ = cut(n, || key::only(&h.places(), &d.key, &w2)); }
        assert!(reads(&starts(&h, "another sentence").unwrap()), "only the new one, {n}");
        { let d = starts(&h, "another sentence").unwrap(); let _ = cut(n, || key::reopen(&h.places(), &d.key)); }
        assert_eq!(key::closed(&h.places()).unwrap(), n == 0);
        assert!(reads(&starts(&h, "another sentence").unwrap()), "opened up, {n}");
        assert!(key::knows_code(&h.places(), &code).unwrap(), "the paper counts all the time, {n}");
    }
    assert_eq!(states, [false, false, false, false, true]);
}
#[test]
fn what_lies_readable_beside_it() {
    let h = home();
    std::fs::remove_dir_all(h.places().chats).ok(); std::fs::remove_dir_all(h.places().studio).ok();
    let p = h.places();
    assert!(!key::readable(&p));
    for f in [p.chats.join("c_abc.json"), p.chats.join("memory.json"), p.studio.join("gallery.jsonl"), p.data.join("before/x")] {
        std::fs::create_dir_all(f.parent().unwrap()).unwrap(); std::fs::write(&f, "x").unwrap();
        assert!(key::readable(&p), "{}", f.display());
        std::fs::remove_file(&f).unwrap(); assert!(!key::readable(&p));
    }
}
