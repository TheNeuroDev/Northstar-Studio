//! `northstar install`, as the install line runs it: the real program unpacks the real files it carries into an empty folder.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::{BTreeMap, BTreeSet}, path::{Path, PathBuf}, process::Command};

fn sum(b: &[u8]) -> String { Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect() }
struct Home(PathBuf);
impl Drop for Home { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn home(name: &str) -> Home { let h = std::env::temp_dir().join(format!("ns-install-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&h); std::fs::create_dir_all(&h).unwrap(); Home(h) }
fn northstar(args: &[&str], root: &Path) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_northstar")).args(args).arg("--root").arg(root).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).into_owned())
}
/// Every file under `dir`, with `/` between folders.
fn under(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(d: &Path, at: &str, out: &mut BTreeMap<String, Vec<u8>>) { for e in std::fs::read_dir(d).unwrap().map(Result::unwrap) { let n = format!("{at}{}", e.file_name().to_string_lossy()); if e.path().is_dir() { walk(&e.path(), &format!("{n}/"), out); } else { out.insert(n, std::fs::read(e.path()).unwrap()); } } }
    let mut out = BTreeMap::new(); walk(dir, "", &mut out); out
}

#[test]
fn the_program_unpacks_its_own_files() {
    let (h, source) = (home("real"), under(Path::new("../desktop")));
    let root = h.0.join("Engine");
    let (code, said) = northstar(&["install", "--plan"], &root);
    assert!(code == 0 && said.contains("would go to") && said.contains("Nothing was changed."), "{code} {said}");
    assert!(!root.exists(), "a plan makes nothing");

    let (code, said) = northstar(&["install"], &root);
    assert!(code == 0 && said.contains(&format!("{} files written, 0 were right already", source.len())), "{code} {said}");
    let mut got = under(&root);
    let list: Value = serde_json::from_slice(&got.remove("files.json").unwrap()).unwrap();
    assert_eq!(got.keys().collect::<Vec<_>>(), source.keys().collect::<Vec<_>>(), "exactly the files of desktop/, and the list");
    for (name, bytes) in &got {
        assert_eq!(list["files"][name.as_str()], sum(bytes), "{name}");
        if name != "VERSION" { assert!(source[name] == *bytes, "{name} is not the file in desktop/"); }
    }
    assert_eq!(list["files"].as_object().unwrap().len(), source.len());
    // The version file says which Northstar this is, in the form gw\setup.ps1 reads: "<commit> (tag: v<version>)".
    let version = String::from_utf8(got["VERSION"].clone()).unwrap();
    assert!(version.ends_with(&format!(" (tag: v{})\n", env!("CARGO_PKG_VERSION"))) && !version.contains("$Format"), "{version}");
    assert_eq!(list["version"], env!("CARGO_PKG_VERSION"));
    for must in ["gateway.ps1", "web/index.html", "gw/setup.ps1", "config/northstar.example.json"] { assert!(got.contains_key(must), "{must}"); }
    // Windows and a Mac's usual disk take "Web/App.js" and "web/app.js" for one file.
    assert_eq!(got.keys().map(|n| n.to_lowercase()).collect::<BTreeSet<_>>().len(), got.len(), "two names differ only by upper and lower case");

    let (code, said) = northstar(&["install"], &root);
    assert!(code == 0 && said.contains(&format!("0 files written, {} were right already", source.len())), "{code} {said}");
    // Their own settings beside the examples are not Northstar's to touch.
    std::fs::write(root.join("config/northstar.json"), "{\"name\":\"mine\"}").unwrap();
    std::fs::write(root.join("web/index.html"), "changed by me").unwrap();
    let (code, said) = northstar(&["install"], &root);
    assert!(code == 0 && said.contains("1 files written") && said.contains("You had changed 1 of Northstar's files. Your version is kept in the folder \"replaced\": web/index.html"), "{code} {said}");
    assert_eq!(std::fs::read_to_string(root.join("config/northstar.json")).unwrap(), "{\"name\":\"mine\"}");
    assert_eq!(std::fs::read_to_string(root.join("replaced/web/index.html")).unwrap(), "changed by me");
    assert!(std::fs::read(root.join("web/index.html")).unwrap() == source["web/index.html"]);
}

#[test]
fn asked_the_wrong_way_it_says_how() {
    let h = home("usage");
    for args in [&["install", "--force"][..], &["install", "--plan", "more"][..]] {
        let (code, said) = northstar(args, &h.0.join("Engine"));
        assert!(code == 2 && said.starts_with("usage: northstar install"), "{args:?}: {code} {said}");
    }
    let o = Command::new(env!("CARGO_BIN_EXE_northstar")).arg("install").output().unwrap();
    assert_eq!(o.status.code(), Some(2), "without --root");
    assert!(!h.0.join("Engine").exists());
}

/// Run this before a release, in a clone with the whole history:  cargo test --test install -- --ignored
/// It rewrites src/install/gone.json: every file that a version of Northstar once had under desktop/ and that is gone now, with
/// the checksum of each version it ever had, with Unix and with Windows line endings. Settings (config/) are never in it.
#[test]
#[ignore = "rewrites src/install/gone.json from the git history"]
fn make_the_list_of_what_older_versions_had() {
    let git = |a: &[&str]| { let o = Command::new("git").args(a).current_dir("..").output().unwrap(); assert!(o.status.success(), "git {a:?}: {}", String::from_utf8_lossy(&o.stderr)); o.stdout };
    assert_eq!(String::from_utf8_lossy(&git(&["rev-parse", "--is-shallow-repository"])).trim(), "false", "this clone doesn't have the whole history");
    let log = String::from_utf8(git(&["log", "--full-history", "-m", "--no-renames", "--raw", "--no-abbrev", "--pretty=format:", "--", "desktop"])).unwrap();
    let mut blobs: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for line in log.lines() {
        // :100644 100644 <blob before> <blob after> M<tab>desktop/web/app.js
        let Some((head, path)) = line.split_once('\t') else { continue };
        let (Some(after), Some(name)) = (head.split(' ').nth(3), path.strip_prefix("desktop/")) else { continue };
        if after.chars().any(|c| c != '0') { blobs.entry(name.to_string()).or_default().insert(after.to_string()); }
    }
    let mut gone = serde_json::Map::new();
    for (name, ids) in blobs {
        if Path::new("../desktop").join(&name).exists() || name.to_ascii_lowercase().starts_with("config/") { continue; }
        let mut sums = BTreeSet::new();
        for id in ids {
            let bytes = git(&["cat-file", "blob", &id]);
            sums.insert(sum(&bytes));
            if !bytes.contains(&0) {
                let unix: Vec<u8> = bytes.iter().enumerate().filter(|(i, b)| !(**b == b'\r' && bytes.get(i + 1) == Some(&b'\n'))).map(|(_, b)| *b).collect();
                sums.insert(sum(&unix));
                sums.insert(sum(&unix.iter().flat_map(|b| if *b == b'\n' { vec![b'\r', b'\n'] } else { vec![*b] }).collect::<Vec<u8>>()));
            }
        }
        gone.insert(name, sums.into_iter().map(Value::from).collect());
    }
    std::fs::write("src/install/gone.json", format!("{:#}\n", Value::Object(gone))).unwrap();
}
