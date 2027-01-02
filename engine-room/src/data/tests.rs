//! The store itself. Everything in here is made up.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::*;
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

/// A Northstar folder of its own, gone at the end.
pub struct Home(pub PathBuf);
impl Drop for Home { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
pub fn home() -> Home {
    static N: AtomicUsize = AtomicUsize::new(0);
    let h = std::env::temp_dir().join(format!("ns-data-{}-{}", std::process::id(), N.fetch_add(1, SeqCst)));
    for d in ["Engine/config", "Chats/.trash", "Studio/.trash"] { std::fs::create_dir_all(h.join(d)).unwrap(); }
    Home(h)
}
impl Home {
    pub fn places(&self) -> Places { Places { data: self.0.join("Data"), config: self.0.join("Engine/config"), chats: self.0.join("Chats"), studio: self.0.join("Studio"), pictures: self.0.join("Studio"), feed: self.0.join("Studio/gallery-new.jsonl"), voices: self.0.join("Engine/audio/voices") } }
    pub fn open(&self) -> Data { Data::open(self.places()).unwrap() }
    pub fn write(&self, name: &str, text: impl AsRef<[u8]>) { let p = self.0.join(name); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, text).unwrap(); }
    pub fn read(&self, name: &str) -> String { std::fs::read_to_string(self.0.join(name)).unwrap() }
}

/// The database without the rest of the store: what another program does that knows the key.
pub fn raw(h: &Home) -> Connection { connect(&h.places().db(), &key::get(&h.places()).unwrap()).unwrap() }

/// A file that nobody can read while this lives: what a virus scanner or a backup does. (Run the tests as an ordinary user: root reads all.)
pub struct Shut { #[cfg(unix)] path: PathBuf, #[cfg(windows)] _open: File }
pub fn shut(path: PathBuf) -> Shut {
    #[cfg(unix)]
    let s = { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o0)).unwrap(); Shut { path: path.clone() } };
    #[cfg(windows)]
    let s = { use std::os::windows::fs::OpenOptionsExt; Shut { _open: File::options().read(true).share_mode(0).open(&path).unwrap() } };
    assert!(std::fs::read(&path).is_err(), "it can still be read");
    s
}
/// A file that can be read, but not replaced: another program has it open.
pub fn stuck(path: PathBuf) -> Shut {
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; let dir = path.parent().unwrap().to_path_buf(); std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap(); Shut { path: dir } }
    #[cfg(windows)]
    { use std::os::windows::fs::OpenOptionsExt; Shut { _open: File::options().read(true).share_mode(1).open(&path).unwrap() } }
}
#[cfg(unix)]
impl Drop for Shut { fn drop(&mut self) { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&self.path, std::fs::Permissions::from_mode(0o755)); } }

#[test]
fn a_new_store_has_an_owner_and_this_computer() {
    let h = home();
    let d = h.open();
    let c = d.db().unwrap();
    let n: String = c.query_row("SELECT d.name FROM devices d JOIN owners o ON o.id = d.owner WHERE d.id = 1 AND d.off = 0 AND d.key_hash IS NULL", [], |r| r.get(0)).unwrap();
    assert_eq!(n, crate::platform::name());
    assert_eq!(c.query_row("PRAGMA synchronous", [], |r| r.get::<_, i64>(0)).unwrap(), 2);
    drop(c);
    // A second Northstar can't write into it at the same time; after the first one ends it can.
    assert!(Data::open(h.places()).err().unwrap().0.contains("in use by another"));
    drop(d);
    h.open();
}
#[test]
fn every_row_has_an_owner_and_every_file_a_device() {
    let h = home();
    let d = h.open();
    let c = d.db().unwrap();
    let tables: Vec<String> = c.prepare("SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name NOT LIKE 'words%'").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
    for t in ["owners", "devices", "chats", "messages", "attachments", "memory", "settings", "gallery", "jobs", "connections", "deleted"] { assert!(tables.contains(&t.to_string()), "{t}"); }
    let has = |t: &str, col: &str| c.query_row("SELECT count(*) FROM pragma_table_info(?1) WHERE name = ?2", (t, col), |r| r.get::<_, i64>(0)).unwrap() == 1;
    for t in tables.iter().filter(|t| !matches!(t.as_str(), "owners" | "old_files")) { assert!(has(t, "owner"), "{t}"); }
    for t in ["chats", "attachments", "gallery", "jobs", "deleted"] { assert!(has(t, "device"), "{t}"); }
}
#[test]
fn a_damaged_database_is_put_aside_and_the_newest_good_copy_comes_back() {
    let h = home();
    let d = h.open();
    settings::set(&d.db().unwrap(), "x.json", "kept", &json!("yes")).unwrap();
    assert!(d.back_up().unwrap() && !d.back_up().unwrap(), "one copy a day");
    drop(d);
    // A newer copy that is broken itself is passed over.
    h.write("Data/backups/northstar-9999999999999.db", "no database at all");
    let mut b = std::fs::read(h.0.join("Data/northstar.db")).unwrap();
    let n = b.len();
    b[4096..n].fill(7);
    h.write("Data/northstar.db", b);
    let d = h.open();
    assert_eq!(settings::get(&d.db().unwrap(), "x.json", "kept").unwrap(), Some(json!("yes")));
    assert!(d.notices()[0].contains("took its place"), "{:?}", d.notices());
    assert!(std::fs::read_dir(h.0.join("Data")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with("northstar.damaged-")));
    drop(d);
    // No copy at all: a new one, and the damaged file is still there.
    std::fs::remove_dir_all(h.0.join("Data/backups")).unwrap();
    h.write("Data/northstar.db", "gone");
    assert!(h.open().notices()[0].contains("a new one was started"));
    // Every copy is damaged as well: the same, and the start after that finds nothing wrong.
    h.write("Data/backups/northstar-9999999999999.db", "no database at all");
    h.write("Data/northstar.db", "gone");
    assert!(h.open().notices()[0].contains("a new one was started") && h.open().notices().is_empty());
}
#[test]
fn the_last_seven_copies_stay_and_a_newer_database_is_left_alone() {
    let h = home();
    let d = h.open();
    for _ in 0..9 { copy_of(&d.db().unwrap(), &d.places).unwrap(); std::thread::sleep(Duration::from_millis(3)); }
    assert_eq!(copies(&d.places).unwrap().len(), 7);
    d.db().unwrap().pragma_update(None, "user_version", 99).unwrap();
    drop(d);
    assert!(Data::open(h.places()).err().unwrap().0.contains("newer Northstar"));
    assert!(!std::fs::read_dir(h.0.join("Data")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains("damaged")));
}
#[test]
fn settings_are_one_list_and_unknown_ones_are_kept() {
    let h = home();
    h.write("Engine/config/northstar.json", "\u{feff}{\"publicHost\":\"studio.example.test\",\"myOwn\":{\"b\":1.10,\"a\":[1,2]},\"_readme\":\"x\"}");
    h.write("Engine/config/paths.json", r#"{"chats":"D:\\Chats"}"#);
    h.write("Engine/config/agent-sandbox.json", r#"{"sid":"S-1"}"#);
    h.write("Engine/config/models.example.txt", "x");
    let d = h.open();
    assert!(d.read_settings(true).unwrap().is_empty());
    let l = d.settings().unwrap();
    let of = |n: &str| l.as_array().unwrap().iter().find(|s| s["name"] == n).cloned();
    assert_eq!((of("publicHost").unwrap()["known"].clone(), of("_readme").unwrap()["known"].clone(), of("myOwn").unwrap()["known"].clone()), (json!(true), json!(true), json!(false)));
    assert_eq!(json::write(&of("myOwn").unwrap()["value"]), r#"{"b":1.10,"a":[1,2]}"#);
    assert_eq!(of("chats").unwrap()["value"], "D:\\Chats");
    assert!(of("sid").is_none());
    // It follows the file: a setting that was taken out is gone, and so is a file.
    h.write("Engine/config/northstar.json", r#"{"publicHost":"other.example.test"}"#);
    std::fs::remove_file(h.0.join("Engine/config/paths.json")).unwrap();
    d.read_settings(true).unwrap();
    assert_eq!(d.settings().unwrap().as_array().unwrap().iter().map(|s| s["value"].clone()).collect::<Vec<_>>(), vec![json!("other.example.test")]);
}
/// Review problem 106: one slip in paths.json, and Northstar opened empty without a word.
#[test]
fn a_broken_settings_file_gets_its_last_good_content_back() {
    let h = home();
    h.write("Engine/config/paths.json", r#"{"studio":"D:\\Studio","chats":"D:\\Chats"}"#);
    h.write("Engine/config/talk.json", "{never good");
    let d = h.open();
    assert_eq!(d.read_settings(true).unwrap(), vec!["talk.json".to_string()]);
    let slip = r#"{"studio":"D:\Studio","chats":"D:\\Chats"}"#;
    h.write("Engine/config/paths.json", slip);
    d.read_settings(false).unwrap();
    assert_eq!(h.read("Engine/config/paths.json"), slip, "only a start mends it");
    d.read_settings(true).unwrap();
    assert_eq!(json::read(h.read("Engine/config/paths.json").as_bytes()).unwrap().0, json!({ "studio": "D:\\Studio", "chats": "D:\\Chats" }));
    let aside = std::fs::read_dir(h.0.join("Engine/config")).unwrap().flatten().find(|e| e.file_name().to_string_lossy().starts_with("paths.json.broken-")).unwrap();
    assert_eq!(std::fs::read_to_string(aside.path()).unwrap(), slip);
    assert!(d.notices()[0].contains("last good settings are back"), "{:?}", d.notices());
}
/// A full disk, a busy file: the good database stays where it is. Only real damage puts it aside.
#[test]
fn trouble_that_passes_is_no_damage() {
    let of = |code: i32| matches!(Bad::from(rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(code), None)), Bad::Damaged(_));
    use rusqlite::ffi::*;
    assert_eq!([SQLITE_CORRUPT, SQLITE_NOTADB, SQLITE_FULL, SQLITE_BUSY, SQLITE_LOCKED, SQLITE_IOERR, SQLITE_CANTOPEN, SQLITE_READONLY, SQLITE_PERM, SQLITE_NOMEM].map(of), [true, true, false, false, false, false, false, false, false, false]);
    let h = home();
    let d = h.open();
    settings::set(&d.db().unwrap(), "x.json", "kept", &json!("yes")).unwrap();
    d.back_up().unwrap();
    settings::set(&d.db().unwrap(), "x.json", "kept", &json!("newer than the copy")).unwrap();
    drop(d);
    let o = raw(&h);
    o.execute_batch("PRAGMA locking_mode = EXCLUSIVE; BEGIN EXCLUSIVE; UPDATE owners SET name = 'x';").unwrap();
    assert!(Data::open(h.places()).err().unwrap().0.contains("locked"));
    drop(o);
    let d = h.open();
    assert_eq!((settings::get(&d.db().unwrap(), "x.json", "kept").unwrap(), d.notices().len()), (Some(json!("newer than the copy")), 0));
}
/// An empty file where a database was (it was cut off, or is gone): the copy comes back, not an empty store.
#[test]
fn an_empty_database_beside_its_copies_is_damage() {
    for gone in [false, true] {
        let h = home();
        let d = h.open();
        settings::set(&d.db().unwrap(), "x.json", "kept", &json!("yes")).unwrap();
        d.back_up().unwrap();
        drop(d);
        if gone { std::fs::remove_file(h.0.join("Data/northstar.db")).unwrap(); } else { h.write("Data/northstar.db", ""); }
        assert_eq!(settings::get(&h.open().db().unwrap(), "x.json", "kept").unwrap(), Some(json!("yes")));
    }
}
#[test]
fn a_store_that_is_just_being_closed_is_waited_for() {
    let h = home();
    let d = h.open();
    let t = std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(300)); drop(d); });
    h.open();
    t.join().unwrap();
}
/// It is good, only locked: nothing older is put in its place.
#[test]
fn a_settings_file_that_is_locked_is_not_mended() {
    let h = home();
    h.write("Engine/config/talk.json", r#"{"fallback":"old"}"#);
    let d = h.open();
    d.read_settings(true).unwrap();
    h.write("Engine/config/talk.json", r#"{"fallback":"new"}"#);
    let s = shut(h.0.join("Engine/config/talk.json"));
    assert_eq!(d.read_settings(true).unwrap(), vec!["talk.json".to_string()]);
    drop(s);
    assert_eq!((h.read("Engine/config/talk.json").as_str(), std::fs::read_dir(h.0.join("Engine/config")).unwrap().count()), (r#"{"fallback":"new"}"#, 1));
}
/// Code's agent reads only what you wrote or kept (mode.ps1). A note that the model saved by itself becomes yours when you type the same, or change it.
#[test]
fn a_note_of_the_models_own_becomes_yours() {
    let h = home();
    let d = h.open();
    let change = |what: &str, v: serde_json::Value, agent: bool| d.change_memory(what, &v, agent).unwrap().unwrap_or_else(|e| panic!("{}", e.1))["item"].clone();
    let n = change("add", json!({ "text": "Likes tea", "from": "auto" }), false);
    assert_eq!((&n["from"], &change("add", json!({ "text": "likes TEA", "from": "auto" }), false)["from"], &change("add", json!({ "text": "Likes tea" }), true)["from"]), (&json!("auto"), &json!("auto"), &json!("auto")));
    let y = change("add", json!({ "text": "likes tea", "from": "you" }), false);
    assert_eq!((&y["id"], &y["from"], d.notes().unwrap().len(), &d.notes().unwrap()[0]["from"]), (&n["id"], &json!("you"), 1, &json!("you")));
    let n = change("add", json!({ "text": "Has a boat", "from": "auto" }), false);
    assert_eq!(change("edit", json!({ "id": n["id"], "topic": "about" }), false)["from"], "auto");
    assert_eq!(change("edit", json!({ "id": n["id"], "text": "Has two boats" }), false)["from"], "you");
}
