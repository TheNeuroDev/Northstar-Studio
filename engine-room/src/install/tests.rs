//! Unpacking with made-up packs, each into a folder of its own that is gone at the end.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

struct Home(PathBuf);
impl Drop for Home { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn home() -> Home {
    static N: AtomicUsize = AtomicUsize::new(0);
    let h = std::env::temp_dir().join(format!("ns-install-{}-{}", std::process::id(), N.fetch_add(1, SeqCst)));
    std::fs::create_dir_all(&h).unwrap();
    Home(h)
}
impl Home {
    fn root(&self) -> PathBuf { self.0.join("Engine") }
    fn put(&self, name: &str, text: &str) { let p = self.root().join(name); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, text).unwrap(); }
    fn read(&self, name: &str) -> Option<String> { std::fs::read_to_string(self.root().join(name)).ok() }
    fn run(&self, files: &[(&str, &str)]) -> Result<Done, String> { self.with(files, &[], false) }
    fn with(&self, files: &[(&str, &str)], gone: &[(&str, &str)], plan: bool) -> Result<Done, String> {
        let gone = gone.iter().map(|(n, was)| (n.to_string(), vec![sha256_hex(was.as_bytes())])).collect();
        install(&self.root(), &pack(files), &gone, ("1.2.3", "abc1234"), plan)
    }
    /// Every file below the folder, as a sorted list of names.
    fn all(&self) -> Vec<String> {
        fn walk(d: &Path, under: &str, out: &mut Vec<String>) { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let n = format!("{under}{}", e.file_name().to_string_lossy()); if e.path().is_dir() { walk(&e.path(), &format!("{n}/"), out); } else { out.push(n); } } }
        let mut out = Vec::new(); walk(&self.root(), "", &mut out); out.sort(); out
    }
}
fn pack(files: &[(&str, &str)]) -> Vec<(String, Vec<u8>)> { files.iter().map(|(n, t)| (n.to_string(), t.as_bytes().to_vec())).collect() }
const V1: &[(&str, &str)] = &[("VERSION", "one"), ("gateway.ps1", "gate 1"), ("web/index.html", "<p>1</p>"), ("web/old/look.css", "a{}"), ("config/models.example.json", "{}")];
const V2: &[(&str, &str)] = &[("VERSION", "two"), ("gateway.ps1", "gate 2"), ("web/index.html", "<p>1</p>"), ("web/frame.js", "go()"), ("config/models.example.json", "{}")];

#[test]
fn the_pack_comes_back_as_it_went_in() {
    let files = vec![("a/b.txt".to_string(), b"one".to_vec()), ("empty".to_string(), Vec::new()), ("bytes.bin".to_string(), vec![0, 255, 10, 13])];
    let z = pack::write(&files).unwrap();
    assert_eq!(pack::read(&z).unwrap(), files);
    assert_eq!(pack::write(&files).unwrap(), z, "the same files make the same pack");
    assert!(pack::read(&z[..z.len() - 9]).is_err(), "a pack that is cut off is refused");
    let mut short = Vec::new();
    std::io::Write::write_all(&mut flate2::write::GzEncoder::new(&mut short, flate2::Compression::fast()), &[0, 9, b'a']).unwrap();
    assert_eq!(pack::read(&short).unwrap_err(), "The files inside this program are cut off.");
}

#[test]
fn an_empty_folder_gets_everything_and_a_list() {
    let h = home();
    let d = h.run(V1).unwrap();
    assert_eq!((d.written.len(), d.same, d.removed.len(), d.kept.len(), d.left.len()), (5, 0, 0, 0, 0));
    assert_eq!(h.all(), ["VERSION", "config/models.example.json", "files.json", "gateway.ps1", "web/index.html", "web/old/look.css"]);
    assert_eq!(h.read("web/old/look.css").unwrap(), "a{}");
    let list: Value = serde_json::from_str(&h.read("files.json").unwrap()).unwrap();
    assert_eq!((list["version"].as_str(), list["commit"].as_str()), (Some("1.2.3"), Some("abc1234")));
    assert_eq!(list["files"].as_object().unwrap().len(), 5);
    assert_eq!(list["files"]["gateway.ps1"], sha256_hex(b"gate 1"));
}

#[test]
fn a_second_run_changes_nothing() {
    let h = home();
    h.run(V1).unwrap();
    let before = std::fs::metadata(h.root().join("gateway.ps1")).unwrap().modified().unwrap();
    let d = h.run(V1).unwrap();
    assert_eq!((d.written.len(), d.same), (0, 5));
    assert_eq!(std::fs::metadata(h.root().join("gateway.ps1")).unwrap().modified().unwrap(), before, "a file that is right is not written again");
}

#[test]
fn an_update_removes_what_the_new_version_no_longer_has() {
    let h = home();
    h.run(V1).unwrap();
    let d = h.run(V2).unwrap();
    assert_eq!(d.written, ["VERSION", "gateway.ps1", "web/frame.js"]);
    assert_eq!((d.same, d.removed.as_slice()), (2, ["web/old/look.css".to_string()].as_slice()));
    assert_eq!(h.all(), ["VERSION", "config/models.example.json", "files.json", "gateway.ps1", "web/frame.js", "web/index.html"], "the folder web/old went with its last file");
    assert_eq!(h.read("gateway.ps1").unwrap(), "gate 2");
}

#[test]
fn what_the_person_changed_is_kept() {
    let h = home();
    h.run(V1).unwrap();
    h.put("gateway.ps1", "gate, my way");       // a file that gets replaced
    h.put("web/old/look.css", "a{color:red}"); // a file that would go
    h.put("web/frame.js", "mine()");           // a file of their own where a new one lands
    let d = h.run(V2).unwrap();
    assert_eq!(d.kept, ["gateway.ps1", "web/frame.js"]);
    assert_eq!(d.left, ["web/old/look.css"]);
    assert!(d.removed.is_empty());
    assert_eq!(h.read("gateway.ps1").unwrap(), "gate 2");
    assert_eq!(h.read("replaced/gateway.ps1").unwrap(), "gate, my way");
    assert_eq!(h.read("replaced/web/frame.js").unwrap(), "mine()");
    assert_eq!(h.read("web/old/look.css").unwrap(), "a{color:red}", "a changed file is never removed");
}

#[test]
fn settings_and_their_own_files_stay() {
    let h = home();
    h.run(V1).unwrap();
    for (n, t) in [("config/northstar.json", "{\"mine\":1}"), ("config/secrets/key.txt", "k"), ("notes.txt", "n"), ("web/theirs.css", "b{}"), ("northstar.exe", "the program")] { h.put(n, t); }
    // A list that someone wrote into: it names a setting, the program and a place outside, each with the right checksum.
    let mut list: Value = serde_json::from_str(&h.read("files.json").unwrap()).unwrap();
    for (n, t) in [("config/northstar.json", "{\"mine\":1}"), ("Config/Secrets/key.txt", "k"), ("northstar.exe", "the program"), ("../outside.txt", "o"), ("notes.txt", "another text")] { list["files"][n] = sha256_hex(t.as_bytes()).into(); }
    h.put("files.json", &list.to_string());
    std::fs::write(h.0.join("outside.txt"), "o").unwrap();
    let d = h.run(V2).unwrap();
    assert_eq!(d.removed, ["web/old/look.css"]);
    assert_eq!(d.left, ["notes.txt"], "listed, but not what the list says: left alone and named");
    for (n, t) in [("config/northstar.json", "{\"mine\":1}"), ("config/secrets/key.txt", "k"), ("notes.txt", "n"), ("web/theirs.css", "b{}"), ("northstar.exe", "the program")] { assert_eq!(h.read(n).as_deref(), Some(t), "{n}"); }
    assert_eq!(std::fs::read_to_string(h.0.join("outside.txt")).unwrap(), "o");
}

#[test]
fn a_run_that_was_cut_off_is_finished_by_the_next() {
    let h = home();
    h.run(V1).unwrap();
    // As if V2 had been stopped after moving one file in: no new list yet, and leftovers beside two files.
    h.put("gateway.ps1", "gate 2");
    h.put("web/index.html.new-northstar", "half a fi");
    h.put("VERSION.new-northstar", "tw");
    let d = h.run(V2).unwrap();
    assert_eq!(d.written, ["VERSION", "web/frame.js"]);
    assert!(d.kept.is_empty(), "the file that was moved in already is the new one, not a change of theirs");
    assert_eq!(h.all(), ["VERSION", "config/models.example.json", "files.json", "gateway.ps1", "web/frame.js", "web/index.html"]);
    assert_eq!(h.read("VERSION").unwrap(), "two");
}

#[test]
fn a_place_outside_the_folder_is_refused_before_anything_is_written() {
    for bad in ["../up.txt", "web/../../up.txt", "/etc/up.txt", "C:/up.txt", "web\\up.txt", "web//up.txt", "web/.", "", "files.json", "replaced/x", "config/northstar.json", "northstar.exe", "web/x.new-northstar", "web/up. "] {
        let h = home();
        let e = h.run(&[("a.txt", "a"), (bad, "x"), ("z.txt", "z")]).unwrap_err();
        assert!(e.ends_with("Nothing was changed."), "{bad}: {e}");
        assert!(h.all().is_empty(), "{bad}: {:?}", h.all());
        assert!(!h.0.join("up.txt").exists(), "{bad}");
    }
    let h = home();
    assert!(install(&h.root(), &[], &BTreeMap::new(), ("1", "a"), false).unwrap_err().contains("carries no files"));
    std::fs::write(h.root(), "a file").unwrap();
    assert!(h.run(V1).unwrap_err().contains("is a file, not a folder"));
}

#[cfg(unix)]
#[test]
fn a_folder_that_is_a_link_is_refused() {
    let h = home();
    h.run(V1).unwrap();
    let away = h.0.join("away");
    std::fs::create_dir_all(&away).unwrap();
    std::fs::remove_dir_all(h.root().join("web")).unwrap();
    std::os::unix::fs::symlink(&away, h.root().join("web")).unwrap();
    let e = h.run(V2).unwrap_err();
    assert!(e.contains("is a link to another place") && e.ends_with("Nothing was changed."), "{e}");
    assert!(std::fs::read_dir(&away).unwrap().next().is_none(), "nothing landed behind the link");
    assert_eq!(h.read("gateway.ps1").unwrap(), "gate 1", "and nothing else was written either");
}

#[test]
fn a_plan_writes_nothing() {
    let h = home();
    h.run(V1).unwrap();
    h.put("gateway.ps1", "gate, my way");
    let before = (h.all(), h.read("files.json"));
    let d = h.with(V2, &[], true).unwrap();
    assert_eq!((d.written.as_slice(), d.kept.as_slice(), d.removed.as_slice(), d.same), (["VERSION", "gateway.ps1", "web/frame.js"].map(String::from).as_slice(), ["gateway.ps1".to_string()].as_slice(), ["web/old/look.css".to_string()].as_slice(), 2));
    assert_eq!((h.all(), h.read("files.json")), before);
    assert_eq!(h.read("gateway.ps1").unwrap(), "gate, my way");
    let fresh = home();
    assert_eq!(fresh.with(V1, &[], true).unwrap().written.len(), 5);
    assert!(!fresh.root().exists(), "a plan for a new place doesn't make the folder");
}

#[test]
fn the_first_update_uses_the_list_of_what_older_versions_had() {
    let h = home();
    // Today's Northstar: copied in by the old installer, no list.
    for (n, t) in [("gateway.ps1", "gate 0"), ("tools/drop-admin.ps1", "old tool"), ("skills/northstar-ops.md", "edited by them"), ("web/app.js", "old page"), ("config/chat-model.json", "{\"their\":\"model\"}")] { h.put(n, t); }
    let gone = [("tools/drop-admin.ps1", "old tool"), ("skills/northstar-ops.md", "as it shipped"), ("web/app.js", "old page"), ("config/chat-model.json", "{\"their\":\"model\"}"), ("tools/never-there.ps1", "x")];
    let d = h.with(V2, &gone, false).unwrap();
    assert_eq!(d.removed, ["tools/drop-admin.ps1", "web/app.js"]);
    assert!(d.kept.is_empty() && d.left.is_empty(), "without a list nobody can say what they changed: replaced without a copy, as the old installer did");
    assert_eq!(h.read("skills/northstar-ops.md").unwrap(), "edited by them", "not what any version shipped: it stays");
    assert_eq!(h.read("config/chat-model.json").unwrap(), "{\"their\":\"model\"}", "a setting stays even when the list names it");
    assert!(!h.root().join("tools").exists());
    assert_eq!(h.read("gateway.ps1").unwrap(), "gate 2");
    // From now on the list counts, not gone.json.
    h.put("tools/drop-admin.ps1", "old tool");
    assert!(h.with(V2, &gone, false).unwrap().removed.is_empty());
}

#[test]
fn the_list_that_ships_names_no_setting_and_nothing_this_version_has() {
    let gone: BTreeMap<String, Vec<String>> = serde_json::from_str(GONE).unwrap();
    let files = pack::read(PACK).unwrap();
    assert!(files.len() > 100, "the pack holds Northstar's files: {}", files.len());
    for name in gone.keys() {
        assert!(may_go(name) && !name.to_ascii_lowercase().starts_with("config/"), "{name}");
        assert!(!files.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)), "{name} is in this version");
        assert!(gone[name].iter().all(|h| h.len() == 64), "{name}");
    }
}
