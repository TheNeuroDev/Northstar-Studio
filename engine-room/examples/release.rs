//! A stand-in for the program of a release, for the tests: what Northstar's own update downloads (renew.rs). It answers two things,
//!   <it> version                   northstar <says>
//!   <it> install --root <folder>   places Northstar's files there by the same rules as the real one (src\install, pull request 184)
//! Which files it "carries" and what it says stand in its last line, which a test adds to a copy of it: #release {"says", "from", "gone"}.
//! On a Mac, which minds a changed program, a script calls it with `--as <that line's JSON>` instead. "from" is a folder; a `northstar` in
//! it is placed too (the real one only brings itself). (Not part of Northstar: `cargo build` leaves it out.)
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
use serde_json::{Map, Value, json};
use sha2::Digest;
use std::{fs, path::{Path, PathBuf}, process::exit};

fn sum(b: &[u8]) -> String { sha2::Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect() }
fn all(at: &Path) -> Vec<String> {
    let (mut l, mut todo) = (Vec::new(), vec![at.to_path_buf()]);
    while let Some(d) = todo.pop() { for e in fs::read_dir(d).unwrap() { let p = e.unwrap().path(); if p.is_dir() { todo.push(p); } else { l.push(p.strip_prefix(at).unwrap().to_string_lossy().replace('\\', "/")); } } }
    l.sort();
    l
}
fn put(to: &Path, b: &[u8]) { fs::create_dir_all(to.parent().unwrap()).unwrap(); fs::write(to, b).unwrap(); }
/// config is yours but for the examples, and the program is no file of its own list.
fn may_go(n: &str) -> bool { !(n == "files.json" || n == "northstar" || n == "northstar.exe" || n.starts_with("replaced/") || (n.starts_with("config/") && !n.ends_with(".example.json"))) }
fn install(root: &Path, me: &Value) -> Result<String, String> {
    if me["fail"].is_string() { return Err(me["fail"].as_str().unwrap().into()); }
    let from = PathBuf::from(me["from"].as_str().unwrap());
    let old = fs::read(root.join("files.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| v["files"].as_object().cloned());
    let new: Vec<String> = all(&from);
    let program = |n: &str| n == "northstar" || n == "northstar.exe";
    if let Some(n) = new.iter().find(|n| !may_go(n) && !program(n) && me["any"] != true) { return Err(format!("\"{n}\" is not a file this program may write. Nothing was changed.")); }
    // What goes: on the last list, or without one known from older versions, and only while it is still exactly that.
    let known: Map<String, Value> = old.clone().unwrap_or_else(|| me["gone"].as_object().cloned().unwrap_or_default());
    for (n, h) in &known { if !new.contains(n) && may_go(n) && fs::read(root.join(n)).is_ok_and(|b| *h == sum(&b)) { fs::remove_file(root.join(n)).unwrap(); let _ = fs::remove_dir(root.join(n).parent().unwrap()); } }
    let mut list = Map::new();
    for n in &new {
        let b = fs::read(from.join(n)).unwrap();
        if let (Ok(now), Some(o)) = (fs::read(root.join(n)), &old) && now != b && o.get(n).is_none_or(|h| *h != sum(&now)) { put(&root.join("replaced").join(n), &now); }
        put(&root.join(n), &b);
        #[cfg(unix)]
        if program(n) { fs::set_permissions(root.join(n), fs::metadata(from.join(n)).unwrap().permissions()).unwrap(); }
        if !program(n) { list.insert(n.clone(), sum(&b).into()); }
    }
    put(&root.join("files.json"), format!("{:#}\n", json!({ "version": me["says"], "commit": "made up", "files": list })).as_bytes());
    Ok(format!("{} files written", new.len()))
}
fn main() {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    let text = if a.first().is_some_and(|x| x == "--as") { a.remove(0); a.remove(0) } else {
        let b = fs::read(std::env::current_exe().unwrap()).unwrap();
        let at = b.windows(10).rposition(|w| w == b"\n#release ").expect("a last line");
        String::from_utf8(b[at + 10..].to_vec()).unwrap()
    };
    let me: Value = serde_json::from_str(text.trim()).unwrap();
    match a.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["version"] => println!("northstar {}", me["says"].as_str().unwrap()),
        ["install", "--root", root] => match install(Path::new(root), &me) { Ok(t) => println!("{t}"), Err(t) => { println!("{t}"); exit(1) } },
        _ => { println!("usage: northstar install --root <Northstar's Engine folder>"); exit(2) }
    }
}
