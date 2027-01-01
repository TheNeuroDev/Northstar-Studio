//! What is known of a model file here that the file doesn't say itself: censored or uncensored, who said so, how long a context the person
//! wants it to have, and that they brought it. Kept in config\model-notes.json under "llm/<file>" or "image/<folder>/<file>".
use super::config::change;
use crate::data::{json, read_file};
use serde_json::{Map, Value, json};
use std::path::Path;

const FILE: &str = "model-notes.json";
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Note { /// Some(false): censored. Some(true): uncensored. None: not labeled.
    pub open: Option<bool>, /// The label is the person's own word, not the maker's.
    pub own_word: bool, pub ctx: Option<u64>, /// The person brought this file.
    pub own: bool }
#[derive(Default)]
pub struct Notes(Map<String, Value>);
fn key(kind: &str, rel: &str) -> String { format!("{kind}/{}", rel.replace('\\', "/")) }
/// Windows doesn't tell A from a.
fn find<'a>(m: &'a Map<String, Value>, k: &str) -> Option<&'a String> { m.keys().find(|x| *x == k).or_else(|| m.keys().find(|x| x.to_lowercase() == k.to_lowercase())) }
impl Notes {
    pub fn read(root: &Path) -> Notes { Notes(read_file(&root.join("config").join(FILE)).ok().flatten().and_then(|b| json::read(&b)).and_then(|(v, _)| if let Value::Object(o) = v { Some(o) } else { None }).unwrap_or_default()) }
    pub fn of(&self, kind: &str, rel: &str) -> Note {
        let Some(n) = find(&self.0, &key(kind, rel)).and_then(|k| self.0.get(k)) else { return Note::default() };
        Note { open: n.get("open").and_then(Value::as_bool), own_word: json::yes(n.get("own_word")), ctx: n.get("ctx").and_then(Value::as_u64).filter(|n| *n > 0), own: json::yes(n.get("own")) }
    }
}
/// Changes what is noted of one file. Nothing left to say: the line goes.
fn note(root: &Path, kind: &str, rel: &str, f: impl FnOnce(&mut Map<String, Value>)) -> Result<(), String> {
    change(root, FILE, |m| {
        let k = find(m, &key(kind, rel)).cloned().unwrap_or_else(|| key(kind, rel));
        let mut n = match m.get(&k) { Some(Value::Object(o)) => o.clone(), _ => Map::new() };
        f(&mut n);
        if n.is_empty() { m.shift_remove(&k); } else { m.insert(k, Value::Object(n)); }
        Ok(())
    })
}
fn put(m: &mut Map<String, Value>, k: &str, v: Option<Value>) { match v { Some(v) => { m.insert(k.into(), v); } None => { m.shift_remove(k); } } }
/// The person's own word. None takes the label off.
pub fn label(root: &Path, kind: &str, rel: &str, open: Option<bool>) -> Result<(), String> { note(root, kind, rel, |n| { put(n, "open", open.map(Value::from)); put(n, "own_word", open.map(|_| true.into())); }) }
pub fn length(root: &Path, rel: &str, ctx: Option<u64>) -> Result<(), String> { note(root, "llm", rel, |n| put(n, "ctx", ctx.map(Value::from))) }
/// The person brought this file: whatever an older one of its name had is gone.
pub fn brought(root: &Path, kind: &str, rel: &str) -> Result<(), String> { note(root, kind, rel, |n| { n.clear(); put(n, "own", Some(true.into())); }) }
/// A file was downloaded, with what the page of its maker says. The person's own word stays.
pub fn came(root: &Path, kind: &str, rel: &str, open: Option<bool>) -> Result<(), String> {
    let was = Notes::read(root).of(kind, rel);
    if was.own_word || (open.is_none() && was == Note::default()) { return Ok(()); }
    note(root, kind, rel, |n| { put(n, "own", None); put(n, "open", open.map(Value::from)); })
}
pub fn renamed(root: &Path, kind: &str, old: &str, new: &str) -> Result<(), String> {
    if !root.join("config").join(FILE).exists() { return Ok(()); }
    change(root, FILE, |m| { if let Some(k) = find(m, &key(kind, old)).cloned() && let Some(v) = m.shift_remove(&k) { m.insert(key(kind, new), v); } Ok(()) })
}
pub fn gone(root: &Path, kind: &str, rel: &str) -> Result<(), String> { if root.join("config").join(FILE).exists() { note(root, kind, rel, Map::clear) } else { Ok(()) } }
pub fn word(open: Option<bool>) -> Value { open.map_or_else(|| json!(""), |o| if o { "uncensored" } else { "censored" }.into()) }

#[cfg(test)]
#[path = "notes_test.rs"]
mod tests;
