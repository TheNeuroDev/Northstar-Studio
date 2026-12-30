//! Writes the settings files that say which model is used (config\*.json). A file is written whole beside the old one and then takes
//! its place, so a power cut leaves the old one or the new one, never half of one or an empty one.
use crate::data::{json, read_file};
use serde_json::{Map, Value};
use std::{io::Write, path::Path, sync::Mutex};

/// One change at a time: two downloads can end in the same moment.
static ONE: Mutex<()> = Mutex::new(());

pub fn write_whole(p: &Path, b: &[u8]) -> std::io::Result<()> {
    if let Some(d) = p.parent() { std::fs::create_dir_all(d)?; }
    let t = super::beside(p, "new");
    let mut f = std::fs::File::create(&t)?;
    f.write_all(b)?;
    f.sync_all()?;
    drop(f);
    // A virus scanner or a reader can hold the old one for a moment.
    for wait in [20, 80, 200, 400, 800] { match std::fs::rename(&t, p) { Ok(()) => return Ok(()), Err(_) => std::thread::sleep(std::time::Duration::from_millis(wait)) } }
    std::fs::rename(&t, p)
}
/// Changes one settings file and keeps everything else in it, also what this version doesn't know. A file that can't be read is left alone.
pub fn change(root: &Path, name: &str, f: impl FnOnce(&mut Map<String, Value>) -> Result<(), String>) -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let p = root.join("config").join(name);
    let mut m = match read_file(&p).map_err(|e| format!("config\\{name} can't be read right now ({e})."))? {
        None => Map::new(),
        Some(b) => match json::read(&b) { Some((Value::Object(o), _)) => o, _ => return Err(format!("config\\{name} can't be read: it is not written the way a settings file is. Fix or delete that file, then try again.")) },
    };
    let before = m.clone();
    f(&mut m)?;
    if m == before && p.exists() { return Ok(()); }
    let text = serde_json::to_string_pretty(&Value::Object(m)).map_err(|e| e.to_string())?;
    write_whole(&p, json::give_halves_back(text).as_bytes()).map_err(|e| format!("config\\{name} can't be written: {e}"))
}
/// Does a settings file name this model file? Then it is in use, and nothing that cleans up may delete it.
pub fn named(root: &Path, rel: &str) -> bool {
    let name = rel.rsplit(['/', '\\']).next().unwrap_or(rel).to_lowercase();
    // One that can't be read might name it.
    ["chat-model.json", "code-model.json", "freefall-model.json", "models.json"].iter().any(|f| match read_file(&root.join("config").join(f)) { Ok(None) => false, Ok(Some(b)) => String::from_utf8_lossy(&b).to_lowercase().contains(&name), Err(_) => true })
}
