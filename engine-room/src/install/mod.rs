//! `northstar install --root <Northstar's Engine folder>`: the program unpacks its own files (everything under `desktop/`,
//! which it carries inside itself) and takes away what an older version left there and this one no longer has.
//!
//! - Every place is checked before anything is written: inside the folder, and no link to somewhere else on the way.
//! - New files are all written beside their place first and then moved in, and `files.json` (this version's own list, with a
//!   checksum for each file) is written last. So a run that was cut off is finished by the next one.
//! - An old file goes only while it is still exactly what the last list says. Without a list, `gone.json` says what older
//!   versions had. A file of Northstar's that the person changed is copied to `replaced/` before the new one takes its place.
//! - Settings, chats, creations, models and engines are in no list, so nothing here can touch them.
mod pack;
#[cfg(test)]
mod tests;

use crate::sha256_hex;
use serde_json::{Map, Value, json};
use std::{collections::BTreeMap, path::{Path, PathBuf}, process::ExitCode};

const PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/desktop.pack"));
/// Files that older versions had under `desktop/` and that are gone since, each with the checksum of every version it ever had
/// (`tests/install.rs` makes it from the git history). Only for a Northstar that has no `files.json` yet.
const GONE: &str = include_str!("gone.json");
const LIST: &str = "files.json";
const NEW: &str = ".new-northstar";
const KEPT: &str = "replaced";

/// What a run did, or with `plan` what it would do. Names are as in the pack: `web/index.html`.
#[derive(Debug, Default, PartialEq)]
pub struct Done { pub written: Vec<String>, pub same: usize, pub removed: Vec<String>, pub kept: Vec<String>, pub left: Vec<String> }

/// Where a name out of a pack or a list lands: plain names below the folder and nothing else.
fn place(root: &Path, name: &str) -> Result<PathBuf, String> {
    let plain = |p: &str| !p.is_empty() && p != "." && p != ".." && !p.ends_with(['.', ' ']);
    if name.contains(['\\', ':', '\0']) || name.ends_with(NEW) || !name.split('/').all(plain) {
        return Err(format!("\"{name}\" is not a place inside Northstar's folder. Nothing was changed."));
    }
    Ok(name.split('/').fold(root.to_path_buf(), |to, p| to.join(p)))
}

/// No folder on the way may be a link to another place, and neither may the file: what is written would land outside.
fn no_links(root: &Path, to: &Path) -> Result<(), String> {
    let mut at = root.to_path_buf();
    for part in to.strip_prefix(root).map_err(|_| format!("{} is not inside Northstar's folder. Nothing was changed.", to.display()))?.components() {
        at.push(part);
        match std::fs::symlink_metadata(&at) {
            Ok(m) if m.file_type().is_symlink() => return Err(format!("{} is a link to another place. Nothing was changed.", at.display())),
            Ok(_) => {}
            Err(_) => break,
        }
    }
    Ok(())
}

/// What may never be taken away, whatever a list says: the list, the program, kept copies, and every setting.
fn may_go(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    !(n == LIST || n == "northstar.exe" || n == "northstar" || n.starts_with("replaced/") || (n.starts_with("config/") && !n.ends_with(".example.json")))
}

fn beside(to: &Path) -> PathBuf {
    let mut name = to.file_name().unwrap_or_default().to_os_string();
    name.push(NEW);
    to.with_file_name(name)
}

/// The list the last version left: name and checksum of each of its files.
fn old_list(root: &Path) -> Option<BTreeMap<String, String>> {
    let v: Value = serde_json::from_slice(&std::fs::read(root.join(LIST)).ok()?).ok()?;
    Some(v.get("files")?.as_object()?.iter().filter_map(|(k, h)| Some((k.clone(), h.as_str()?.to_string()))).collect())
}

fn write(to: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{} can't be made: {e}", dir.display()))?;
    }
    std::fs::write(to, bytes).map_err(|e| format!("{} can't be written: {e}", to.display()))
}

/// `about` is this version and its commit, for the list.
pub fn install(root: &Path, files: &[(String, Vec<u8>)], gone: &BTreeMap<String, Vec<String>>, about: (&str, &str), plan: bool) -> Result<Done, String> {
    if files.is_empty() {
        return Err("This build of northstar carries no files, so there is nothing to install.".into());
    }
    if root.is_file() {
        return Err(format!("{} is a file, not a folder. Nothing was changed.", root.display()));
    }
    let old = old_list(root);

    // 1. Every place, before anything is written.
    let mut new = BTreeMap::new();
    for (name, bytes) in files {
        let to = place(root, name)?;
        if !may_go(name) {
            return Err(format!("\"{name}\" is not a file this program may write. Nothing was changed."));
        }
        no_links(root, &to)?;
        new.insert(name.as_str(), (to, sha256_hex(bytes), bytes.as_slice()));
    }

    // 2. What goes: what the last version listed, or without a list what older versions are known to have had, and this one
    //    doesn't have. Only while the file is still exactly that.
    let known: Vec<(&str, Vec<&str>)> = match &old {
        Some(o) => o.iter().map(|(n, h)| (n.as_str(), vec![h.as_str()])).collect(),
        None => gone.iter().map(|(n, h)| (n.as_str(), h.iter().map(String::as_str).collect())).collect(),
    };
    let (mut go, mut done) = (Vec::new(), Done::default());
    for (name, sums) in known {
        if new.contains_key(name) || !may_go(name) { continue; }
        let Ok(to) = place(root, name) else { continue };
        if no_links(root, &to).is_err() { continue; }
        let Ok(now) = std::fs::read(&to) else { continue };
        if sums.contains(&sha256_hex(&now).as_str()) { go.push((name.to_string(), to)); } else if old.is_some() { done.left.push(name.to_string()); }
    }

    // 3. What comes. A file that is right already stays as it is. One that the person changed, or put there themselves, is kept.
    let mut come = Vec::new();
    for (name, (to, sum, bytes)) in &new {
        match std::fs::read(to) {
            Ok(now) if sha256_hex(&now) == *sum => done.same += 1,
            Ok(now) => {
                let theirs = old.as_ref().is_some_and(|o| o.get(*name).is_none_or(|was| *was != sha256_hex(&now)));
                come.push((*name, to, *bytes, theirs.then_some(now)));
            }
            Err(_) => come.push((*name, to, *bytes, None)),
        }
    }
    if plan {
        done.written = come.iter().map(|c| c.0.to_string()).collect();
        done.kept = come.iter().filter(|c| c.3.is_some()).map(|c| c.0.to_string()).collect();
        done.removed = go.into_iter().map(|g| g.0).collect();
        return Ok(done);
    }

    // 4. All of them beside their place first. What an earlier run left there goes.
    for (to, ..) in new.values() {
        let _ = std::fs::remove_file(beside(to));
    }
    for (i, (_, to, bytes, _)) in come.iter().enumerate() {
        if let Err(e) = write(&beside(to), bytes) {
            for (_, to, ..) in come.iter().take(i + 1) {
                let _ = std::fs::remove_file(beside(to));
            }
            return Err(format!("{e}. Nothing was changed."));
        }
    }
    // 5. In. From here on a run that is cut off is finished by the next one: the list is only written at the end.
    for (name, to, _, theirs) in &come {
        if let Some(now) = theirs {
            write(&place(&root.join(KEPT), name)?, now)?;
            done.kept.push(name.to_string());
        }
        std::fs::rename(beside(to), to).map_err(|e| format!("{} can't be replaced: {e}. Close what has it open and run this again.", to.display()))?;
        done.written.push(name.to_string());
    }
    // 6. Out, with the folders that are empty now.
    for (name, to) in go {
        if std::fs::remove_file(&to).is_err() { done.left.push(name); continue; }
        let mut dir = to.parent();
        while let Some(d) = dir.filter(|d| *d != root) {
            if std::fs::remove_dir(d).is_err() { break; }
            dir = d.parent();
        }
        done.removed.push(name);
    }
    // 7. This version's own list.
    let list = json!({ "version": about.0, "commit": about.1, "files": new.iter().map(|(n, (_, sum, _))| (n.to_string(), Value::from(sum.as_str()))).collect::<Map<String, Value>>() });
    let to = root.join(LIST);
    write(&beside(&to), format!("{list:#}\n").as_bytes())?;
    std::fs::rename(beside(&to), &to).map_err(|e| format!("{} can't be written: {e}", to.display()))?;
    Ok(done)
}

/// In plain sentences, for a person or the install line.
fn say(root: &Path, d: &Done, about: (&str, &str), plan: bool) -> String {
    let names = |v: &[String]| v.join(", ");
    let mut t = if plan {
        format!("Northstar {} ({}) would go to {}: {} files to write, {} are right already. Nothing was changed.", about.0, about.1, root.display(), d.written.len(), d.same)
    } else {
        format!("Northstar {} ({}) is in {}: {} files written, {} were right already.", about.0, about.1, root.display(), d.written.len(), d.same)
    };
    if !d.removed.is_empty() {
        t += &format!("\n{} {} files that this version no longer has: {}", if plan { "Would remove" } else { "Removed" }, d.removed.len(), names(&d.removed));
    }
    if !d.kept.is_empty() {
        t += &format!("\nYou had changed {} of Northstar's files. Your version {} in the folder \"{KEPT}\": {}", d.kept.len(), if plan { "would be kept" } else { "is kept" }, names(&d.kept));
    }
    if !d.left.is_empty() {
        t += &format!("\nOld files left alone, because they are not what the last version put there: {}", names(&d.left));
    }
    t
}

/// 0: done. 1: it could not be done, and the line says why. 2: asked for the wrong way.
pub fn command() -> ExitCode {
    let mut a: Vec<String> = std::env::args().skip(2).collect();
    let root = a.iter().position(|x| x == "--root").and_then(|i| { a.remove(i); (i < a.len()).then(|| a.remove(i)) });
    let (Some(root), Some(plan)) = (root, match a.iter().map(String::as_str).collect::<Vec<_>>()[..] { [] => Some(false), ["--plan"] => Some(true), _ => None }) else {
        println!("usage: northstar install [--plan] --root <Northstar's Engine folder>");
        return ExitCode::from(2);
    };
    let (root, about) = (PathBuf::from(root), (crate::VERSION, crate::COMMIT));
    let gone: BTreeMap<String, Vec<String>> = serde_json::from_str(GONE).unwrap_or_default();
    match pack::read(PACK).and_then(|files| install(&root, &files, &gone, about, plan)) {
        Ok(d) => { println!("{}", say(&root, &d, about, plan)); ExitCode::SUCCESS }
        Err(e) => { println!("{e}"); ExitCode::from(1) }
    }
}
