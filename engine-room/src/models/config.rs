//! Writes the settings files that say which model is used (config\*.json). A file is written whole beside the old one and then takes
//! its place, so a power cut leaves the old one or the new one, never half of one or an empty one.
use super::{fit::{self, Room, Runs}, folder, gguf, notes, place};
use crate::{data::{json, read_file}, engines::{card::Card, spec}, log, platform};
use serde_json::{Map, Value};
use std::{io::Write, path::{Path, PathBuf}, sync::Mutex};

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
    let mut m = match read_file(&p).map_err(|e| format!("config\\{name} could not be read ({e})."))? {
        None => Map::new(),
        Some(b) => match json::read(&b) { Some((Value::Object(o), _)) => o, _ => return Err(format!("config\\{name} is not valid JSON. Correct or delete the file, then retry.")) },
    };
    let before = m.clone();
    f(&mut m)?;
    if m == before && p.exists() { return Ok(()); }
    let text = serde_json::to_string_pretty(&Value::Object(m)).map_err(|e| e.to_string())?;
    write_whole(&p, json::give_halves_back(text).as_bytes()).map_err(|e| format!("config\\{name} could not be written: {e}"))
}
const BASE: [&str; 2] = ["acestep-v15-turbo", "acestep-5hz-lm-1.7b"];
/// Does a settings file name this model file? Then it is in use, and nothing that cleans up may delete it.
pub fn named(root: &Path, kind: &str, rel: &str) -> bool {
    let says = |p: PathBuf| match read_file(&p) { Ok(None) => None, Ok(Some(b)) => Some(String::from_utf8_lossy(&b).to_lowercase()), Err(_) => Some("*".into()) };
    if matches!(kind, "music" | "voice") {
        // These settings name a folder, not its files.
        let top = rel.split(['/', '\\']).next().unwrap_or(rel).to_lowercase();
        let l: Vec<String> = [root.join("config").join(format!("{kind}.json")), root.join("audio").join("ace-step").join(".env")].into_iter().take(if kind == "music" { 2 } else { 1 }).filter_map(says).collect();
        // ACE-Step looks for all folders of its main repo at its start, whichever model is in use.
        let base = kind == "music" && (!top.starts_with("acestep-") || BASE.contains(&top.as_str()));
        return !l.is_empty() && (base || l.iter().any(|t| t == "*" || t.split(|c: char| !(c.is_alphanumeric() || "-_.".contains(c))).any(|w| w == top)));
    }
    let name = rel.rsplit(['/', '\\']).next().unwrap_or(rel).to_lowercase();
    // One that can't be read might name it.
    ["chat-model.json", "code-model.json", "freefall-model.json", "models.json"].iter().any(|f| match read_file(&root.join("config").join(f)) { Ok(None) => false, Ok(Some(b)) => String::from_utf8_lossy(&b).to_lowercase().contains(&name), Err(_) => true })
}

// ---- Chat's and Code's model
pub const ROLES: [&str; 3] = ["chat", "code", "freefall"];
/// Two names for the same file? Windows doesn't tell A from a.
pub fn same(a: &Path, b: &Path) -> bool {
    let t = |p: &Path| p.to_string_lossy().replace('\\', "/").to_lowercase();
    t(a) == t(b) || (a.file_name() == b.file_name() && std::fs::canonicalize(a).ok().zip(std::fs::canonicalize(b).ok()).is_some_and(|(a, b)| a == b))
}
/// "Some model-00001-of-00003.gguf" is called Some model.
pub fn stem(file: &str) -> String { let s = file.rsplit_once('.').map_or(file, |(s, _)| s); s.split_once("-00001-of-").filter(|(_, n)| n.len() == 5 && n.bytes().all(|b| b.is_ascii_digit())).map_or(s, |(s, _)| s).to_string() }
/// Is this the file that lets a model see pictures, and no model itself?
pub fn is_eyes(p: &Path) -> bool { p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().contains("mmproj")) || (p.extension().is_some_and(|e| e.eq_ignore_ascii_case("gguf")) && gguf::arch(p).as_deref() == Some("clip")) }
/// The file for pictures that belongs to a model: named after it, or the one beside it that shares the most of its name (16 letters at least).
pub(super) fn eyes_of(model: &Path) -> Option<PathBuf> {
    let file = model.file_name()?.to_string_lossy().into_owned();
    let stem = stem(&file).to_lowercase();
    let mut best = (15, None);
    for p in crate::data::list(model.parent()?).ok()? {
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if name == file || !name.to_lowercase().ends_with(".gguf") || !is_eyes(&p) { continue; }
        let own = name.to_lowercase().strip_prefix(&stem).map(|r| r.trim_start_matches(['-', '_', '.', ' ', '(']).to_string()).is_some_and(|r| r.starts_with("mmproj") || r.starts_with("vision"));
        let n = if own { 1000 } else { name.chars().zip(file.chars()).take_while(|(a, b)| a == b).count() };
        if n > best.0 { best = (n, Some(p)); }
    }
    best.1
}
/// Makes a model Chat's or Code's. Its file for pictures comes along; what was tuned for the model before it goes. Picking the model that the
/// other of the two has takes over all that it is started with, so both share one running engine and going between them loads nothing.
fn shorter(room: Room, model: &Path, set: u64) -> Option<u64> { shorter_of(room, model, &gguf::read(model).ok()?, set) }
fn shorter_of(room: Room, model: &Path, h: &gguf::Head, set: u64) -> Option<u64> {
    let eyes = eyes_of(model).and_then(|e| std::fs::metadata(e).ok()).map_or(0, |m| m.len());
    if fit::chat(room, h, eyes, fit::Way::usual(set)).runs != Runs::No { return None; }
    fit::contexts(room, h, eyes).into_iter().find(|c| c.best && c.fits.runs != Runs::No && c.ctx < set).map(|c| c.ctx)
}
/// The length that this model has as the Chat model, or would get when it is picked (use_model below).
pub fn length(root: &Path, card: &Card, room: Option<Room>, model: &Path, h: Option<&gguf::Head>) -> Option<i64> {
    let of = |role| spec::model(root, card, role).ok();
    let chat = of("chat");
    if let Some(m) = chat.iter().chain(&of("code")).find(|m| same(&m.gguf, model)) { return Some(m.ctx); }
    let set = chat.map_or(32_768, |m| m.ctx).max(1);
    Some(shorter_of(room?, model, h?, set as u64).map_or(set, |n| n as i64))
}
pub fn use_model(root: &Path, card: &Card, roles: &[&str], rel: &str, ctx: Option<u64>) -> Result<String, String> {
    let full = place(root, "llm", rel).ok_or("Invalid file name.")?;
    let file = full.file_name().unwrap_or_default().to_string_lossy().into_owned();
    for p in gguf::parts(&file) { if !full.with_file_name(&p).is_file() { return Err(if p == file { format!("{file} no longer exists.") } else { format!("Missing model part: {p}. Download the model again.") }); } }
    if is_eyes(&full) { return Err("This file is a vision component, not a model.".into()); }
    let shown = |p: &Path| Value::String(p.display().to_string());
    let name = stem(&file);
    // The length that the person set for this model (Manage) goes wherever the model goes.
    let set_for = notes::Notes::read(root).of("llm", rel).ctx;
    for role in roles.iter().filter(|r| ROLES.contains(r)) {
        let other = if *role == "code" { "chat" } else { "code" };
        let other = spec::model(root, card, other).ok().filter(|o| same(&o.gguf, &full));
        let before = spec::model(root, card, role).ok().filter(|m| same(&m.gguf, &full));
        change(root, &format!("{role}-model.json"), |c| {
            let mut put = |k: &str, v: Value| { c.insert(k.into(), v); };
            put("gguf", shown(&full));
            if let Some(o) = &other {
                for (k, v) in [("name", o.name.as_str().into()), ("mmproj", o.mmproj.as_deref().map_or("".into(), shown)), ("ctx", o.ctx.into()), ("cpu_moe", o.cpu_moe.into()), ("kv_type", o.kv.as_str().into()), ("extra_args", o.extra.as_str().into()), ("server", shown(&o.server))] { put(k, v); }
            } else if before.is_none() {
                put("name", name.as_str().into());
                put("mmproj", eyes_of(&full).as_deref().map_or("".into(), shown));
                // Nobody has tuned it for this card yet: llama.cpp places it.
                put("cpu_moe", (-1).into());
                c.shift_remove("extra_args");
            }
            // Nobody chose a length: the one that is set stays, if the model runs with it here. Manage's label is about the longest that does.
            let set = c.get("ctx").and_then(Value::as_u64).filter(|n| *n > 0).unwrap_or(32_768);
            let ctx = ctx.or_else(|| if other.is_some() { None } else { set_for }).or_else(|| if other.is_some() { None } else { shorter(Room::of(card, platform::ram().map_or(0, |r| r.1), "chat")?, &full, set) });
            if let Some(n) = ctx { c.insert("ctx".into(), n.into()); }
            Ok(())
        })?;
        log::line(&format!("{role} now has {file}"));
    }
    Ok(name)
}
/// How much Chat's or Code's model reads at once, wherever one of them is this file.
pub fn set_length(root: &Path, card: &Card, model: &Path, ctx: u64) -> Result<(), String> {
    for role in ["chat", "code"] {
        if spec::model(root, card, role).is_ok_and(|m| same(&m.gguf, model)) { change(root, &format!("{role}-model.json"), |c| { c.insert("ctx".into(), ctx.into()); Ok(()) })?; log::line(&format!("{role} now reads {ctx} tokens at once")); }
    }
    Ok(())
}
/// Your own upscaler, or one from before: a file right in upscale_models. The engine takes only one with the mark of a whole file. One that you
/// copied in yourself has none, so it gets it here, unless a half of it lies beside it.
pub fn use_upscaler(root: &Path, rel: &str) -> Result<String, (u16, String)> {
    let no = || (404, "Upscaler not found. A complete .pth or .safetensors file in the upscale_models folder is required.".to_string());
    let end = Path::new(rel).extension().is_some_and(|e| ["pth", "safetensors"].iter().any(|x| e.eq_ignore_ascii_case(x)));
    let name = rel.strip_prefix("upscale_models/").filter(|n| end && !n.contains('/')).map(stem).ok_or_else(no)?;
    let full = super::place(root, "image", rel).filter(|p| p.is_file()).ok_or_else(no)?;
    let (mark, half) = (super::done(&full), super::beside(&full, "part"));
    if !mark.exists() {
        if half.exists() { return Err(no()); }
        write_whole(&mark, b"").map_err(|e| (500, e.to_string()))?;
    }
    super::setup::carry_out(root, &serde_json::json!({ "do": "upscale", "name": name })).map_err(|e| (409, e))?;
    log::line(&format!("Upscale now has {name}"));
    Ok(name)
}
/// After a file got another name: every setting that names it says the new one.
pub fn renamed(root: &Path, kind: &str, old: &str, new: &str) -> Result<(), String> {
    if kind == "llm" {
        let (Some(was), Some(is)) = (place(root, kind, old), place(root, kind, new)) else { return Ok(()) };
        let leaf = |p: &Path| stem(&p.file_name().unwrap_or_default().to_string_lossy());
        for role in ROLES {
            let f = format!("{role}-model.json");
            if !root.join("config").join(&f).exists() { continue; }
            change(root, &f, |c| {
                for k in ["gguf", "mmproj"] { if same(&root.join(json::text(c.get(k)).trim()), &was) && !json::text(c.get(k)).trim().is_empty() { c.insert(k.into(), is.display().to_string().into()); if k == "gguf" && json::text(c.get("name")) == leaf(&was) { c.insert("name".into(), leaf(&is).into()); } } }
                Ok(())
            })?;
        }
        return Ok(());
    }
    if kind != "image" || !root.join("config").join("models.json").exists() { return Ok(()); }
    fn walk(v: &mut Value, old: &str, new: &str) { match v { Value::String(s) if s.replace('\\', "/") == old => *s = new.into(), Value::Array(a) => a.iter_mut().for_each(|v| walk(v, old, new)), Value::Object(o) => o.values_mut().for_each(|v| walk(v, old, new)), _ => {} } }
    change(root, "models.json", |c| {
        for v in c.values_mut() { walk(v, old, new); }
        // The upscaler is named without its folder and its end.
        if let (Some(a), Some(b), Some(Value::Object(ui))) = (old.strip_prefix("upscale_models/"), new.strip_prefix("upscale_models/"), c.get_mut("ui")) && json::text(ui.get("upscaler")) == stem(a) { ui.insert("upscaler".into(), stem(b).into()); }
        Ok(())
    })
}
/// A pick for something that was skipped in setup brings it back.
pub fn not_skipped(root: &Path, feature: &str) -> Result<(), String> {
    let f = root.join("config").join("northstar.json");
    if feature.is_empty() || !f.exists() { return Ok(()); }
    change(root, "northstar.json", |c| { if let Some(Value::Array(l)) = c.get_mut("skipped") { l.retain(|s| s != feature); } Ok(()) })
}
/// Takes llmfit out of the zip that was fetched, and deletes that.
pub fn tool(root: &Path, zip: &str) -> Result<(), String> {
    let at = place(root, "tool", zip).ok_or("Invalid file name.")?;
    let exe = root.join("tools").join("llmfit").join("llmfit.exe");
    let Some(b) = read_file(&at).map_err(|e| e.0)? else { return if exe.is_file() { Ok(()) } else { Err("The downloaded file is missing. Start the download again.".into()) } };
    let b = unzip(&b, "llmfit.exe").ok_or("The llmfit archive does not contain llmfit.exe.")?;
    write_whole(&exe, &b).map_err(|e| format!("llmfit could not be saved: {e}"))?;
    for p in [super::done(&at), at] { let _ = std::fs::remove_file(p); }
    Ok(())
}
/// One file out of a zip, by its own name, wherever in there it lies. Only as big as a program can be.
fn unzip(b: &[u8], name: &str) -> Option<Vec<u8>> {
    use std::io::Read;
    const MOST: u64 = 200 << 20;
    let n = |at: usize, len: usize| b.get(at..at.checked_add(len)?).map(|x| x.iter().rev().fold(0usize, |a, c| a << 8 | usize::from(*c)));
    // The list of contents stands at the end.
    let end = (0..b.len().saturating_sub(21)).rev().take(66_000).find(|i| b.get(*i..i + 4) == Some(b"PK\x05\x06"))?;
    let (count, mut at) = (n(end + 10, 2)?, n(end + 16, 4)?);
    for _ in 0..count {
        if b.get(at..at + 4)? != b"PK\x01\x02" { return None; }
        let (how, sum, packed, size, len, more, note, from) = (n(at + 10, 2)?, n(at + 16, 4)?, n(at + 20, 4)?, n(at + 24, 4)?, n(at + 28, 2)?, n(at + 30, 2)?, n(at + 32, 2)?, n(at + 42, 4)?);
        let whole = String::from_utf8_lossy(b.get(at + 46..at + 46 + len)?).into_owned();
        if whole.rsplit(['/', '\\']).next() == Some(name) {
            let start = from + 30 + n(from + 26, 2)? + n(from + 28, 2)?;
            let data = b.get(start..start.checked_add(packed)?)?;
            let mut out = Vec::new();
            match how { 0 => out.extend_from_slice(data), 8 => { flate2::read::DeflateDecoder::new(data).take(MOST).read_to_end(&mut out).ok()?; } _ => return None }
            let mut c = flate2::Crc::new();
            c.update(&out);
            return (out.len() == size && c.sum() as usize == sum).then_some(out);
        }
        at += 46 + len + more + note;
    }
    None
}
/// The folder that a kind of model is in, for a name inside it.
pub fn rel(root: &Path, kind: &str, p: &Path) -> Option<String> { Some(p.strip_prefix(folder(root, kind)?).ok()?.to_string_lossy().replace('\\', "/")) }
#[cfg(test)]
#[path = "config_test.rs"]
pub mod tests;
