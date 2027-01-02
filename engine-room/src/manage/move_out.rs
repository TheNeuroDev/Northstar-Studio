//! "Export to another PC": everything of yours in one file, a plain ZIP (zip.rs), with a password if you want one (lockbox.rs).
//!
//!   chats\c_*.json  chats\pictures\<content>.png  memory.json  settings.json  voices\*.wav  gallery\gallery.jsonl  gallery\files\...
//!   code\<project>\...  models\llm\...  models\image\...  models\image-settings.json  about.json  manifest.json (each file with its SHA-256)
//!
//! Northstar goes on meanwhile: every chat is read as it is at one moment, through the store's own functions. The file has another name
//! until it is whole and was opened once.
use super::{No, lockbox::Lock, move_in, moving::{self, Disk, FORMAT, Found, KINDS, Work, below, half, lift, note, portable, room, size, today}, no, zip::{Put, Writer}};
use crate::{Door, data::{Data, Fault, Res, at, gallery, json as text}, engines::spec, fetch::routes::ENDS, files, models::{beside, done, folder}, platform};
use serde_json::{Map, Value, json};
use std::{collections::{BTreeMap, HashSet}, io::{BufWriter, Write}, path::{Path, PathBuf}, sync::Arc};

/// What never goes along. The page says it before anything is made, and the file says it too.
pub const LEFT: [&str; 6] = [
    "Sign-ins and keys: the Hugging Face token, the Code sign-in, the Voice Control key and the keys of Code add-ons. Enter them again on the other PC.",
    "Settings of this PC: network address, allowed users, folders, GPU settings and selected models.",
    "Code agent permissions: shell commands without approval, additional folders and add-ons. Set them again on the other PC.",
    "Chats in Code. Projects can be included; their chats stay on this PC.",
    "Recently deleted items, the power and cost history, and the connection log.",
    "Models of Voice, Music and Clip. They are installed with these features on the other PC.",
];
/// Folders in a project that its tools make again. They can be bigger than everything else, and don't work in another place.
fn made_again(p: &Path) -> bool {
    let n = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    matches!(n.as_str(), "node_modules" | ".venv" | "__pycache__" | ".pytest_cache" | ".mypy_cache" | ".ruff_cache") || p.join("pyvenv.cfg").is_file() || p.join("CACHEDIR.TAG").is_file()
}

pub enum Pick { All, These(HashSet<String>) }
impl Pick {
    fn read(v: Option<&Value>) -> Pick { match v { Some(Value::Bool(true)) => Pick::All, Some(Value::Array(l)) => Pick::These(l.iter().filter_map(Value::as_str).map(str::to_string).collect()), _ => Pick::These(HashSet::new()) } }
    fn has(&self, n: &str) -> bool { match self { Pick::All => true, Pick::These(l) => l.contains(n) } }
}
/// The fewest characters of a password on an export.
const LEAST: usize = 12;
/// The password is never left out: the file holds everything, and whoever finds it could read it. The page asks for it, and here it is refused.
pub struct Wanted { models: Pick, code: Pick, password: String }
impl Wanted {
    pub fn read(o: &Map<String, Value>) -> Result<Wanted, No> {
        let password = text::text(o.get("password")).to_string();
        if password.is_empty() { return Err(no(400, "Enter a file password.")); }
        if password.len() > 1000 { return Err(no(400, "The file password is too long.")); }
        // Whoever has the file can try for years, on many computers.
        if password.chars().count() < LEAST { return Err(no(400, "The file password needs at least 12 characters.")); }
        Ok(Wanted { models: Pick::read(o.get("models")), code: Pick::read(o.get("code")), password })
    }
}

/* ---------------- what there is ---------------- */
/// One project or one model: all its files.
pub struct Group { pub id: String, pub name: String, pub kind: &'static str, pub files: Vec<Found>, pub empty: Vec<String>, pub bytes: u64 }
/// An entry of the gallery with a file that isn't there. `at`: how many of the whole ones come before it. None: that file is missing.
pub struct Lost { pub at: usize, pub entry: Value, pub files: Vec<(String, Option<(PathBuf, u64)>)> }
pub struct Item { pub entry: Value, pub files: Vec<(String, PathBuf, u64)> }
pub struct All { chats: Vec<String>, chat_bytes: u64, notes: Vec<Value>, settings: Map<String, Value>, pub voices: Vec<Found>, /// Your own skills for Code, each a folder.
    pub skills: Vec<Group>, pub items: Vec<Item>, /// Entries of the gallery without their file.
    pub lost: Vec<Lost>, pub code: Vec<Group>, pub models: Vec<Group>, /// How Studio uses the picture models.
    pub models_setup: Option<Vec<u8>>, /// Files that can't be read.
    pub shut: usize }
fn sum(l: &[Found]) -> u64 { l.iter().map(|f| f.bytes).sum() }
pub fn gather(door: &Door, d: &Data) -> Res<All> {
    let root = &door.settings.root;
    d.take_new()?;
    let mut settings: BTreeMap<&str, Map<String, Value>> = BTreeMap::new();
    // A settings file that can't be read stays out. Northstar says so at other places.
    for c in portable() { if let Ok(Some(v)) = c.now(root, d) && !c.untouched(Some(&v)) && c.fits(&v) { settings.entry(c.file).or_default().insert(c.name.into(), v); } }
    let (mut items, mut lost) = (Vec::new(), Vec::new());
    for b in d.gallery()?.iter().rev() {
        let Some((entry, _)) = text::read(b.as_bytes()) else { continue };
        let files: Option<Vec<_>> = gallery::files(&entry).into_iter().map(|f| { let rel = f.replace('\\', "/"); let p = files::inside(&d.places.pictures, &rel).filter(|_| super::zip::good(&rel))?; let n = std::fs::metadata(&p).ok().filter(std::fs::Metadata::is_file).map(|m| (p, m.len())); Some((rel, n)) }).collect();
        let files = files.unwrap_or_default();
        if !files.is_empty() && files.iter().all(|f| f.1.is_some()) { items.push(Item { entry, files: files.into_iter().filter_map(|(rel, n)| n.map(|(p, n)| (rel, p, n))).collect() }); } else { lost.push(Lost { at: items.len(), entry, files }); }
    }
    let voices = below(&d.places.voices, &|_| true).0.into_iter().filter(|f| f.rel.to_lowercase().ends_with(".wav")).collect();
    let mut shut = 0;
    let mut code = Vec::new();
    if let Some(dir) = door.settings.code() { for p in crate::data::list(&dir).unwrap_or_default() {
        let Some(name) = p.file_name().and_then(|n| n.to_str()).filter(|n| !n.starts_with('.') && super::zip::good(n)) else { continue };
        if !std::fs::symlink_metadata(&p).is_ok_and(|m| m.is_dir() && !platform::is_link(&m)) { continue; }
        let (files, empty, bad) = below(&p, &made_again);
        shut += bad;
        code.push(Group { id: name.into(), name: name.into(), kind: "", bytes: sum(&files), files, empty });
    } }
    let mut skills = Vec::new();
    for p in crate::data::list(&root.join("config").join("skills")).unwrap_or_default() {
        let Some(name) = p.file_name().and_then(|n| n.to_str()).filter(|n| super::zip::good(n)) else { continue };
        if !p.join("SKILL.md").is_file() || std::fs::symlink_metadata(&p).is_ok_and(|m| platform::is_link(&m)) { continue; }
        let (files, empty, bad) = below(&p, &made_again);
        shut += bad;
        skills.push(Group { id: name.into(), name: name.into(), kind: "", bytes: sum(&files), files, empty });
    }
    let mut models: Vec<Group> = Vec::new();
    for kind in ["llm", "image"] {
        let Some(dir) = folder(root, kind) else { continue };
        for f in below(&dir, &|_| false).0 {
            let end = f.rel.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
            // One that is still arriving isn't one yet.
            if !ENDS.contains(&end.as_str()) || (!done(&f.path).exists() && beside(&f.path, "part").exists()) { continue; }
            // The parts of a split one belong together: name-00002-of-00005.gguf.
            let id = format!("{kind}/{}", f.rel.strip_suffix(".gguf").and_then(|n| n.rsplit_once("-of-")).and_then(|(a, of)| Some((a.rsplit_once('-').filter(|(_, n)| n.len() == 5 && of.len() == 5)?.0, of))).map_or_else(|| f.rel.clone(), |(a, _)| format!("{a}.gguf")));
            match models.last_mut().filter(|m| m.id == id) { Some(m) => { m.bytes += f.bytes; m.files.push(f); } None => models.push(Group { name: id.rsplit('/').next().unwrap_or_default().into(), id, kind, bytes: f.bytes, files: vec![f], empty: Vec::new() }) }
        }
    }
    // Only the names inside their own folder: a whole path means nothing elsewhere.
    let models_setup = spec::settings(root, "models.json").ok().flatten().map(|m| m.into_iter().filter(|(k, v)| matches!(k.as_str(), "profiles" | "preload" | "ui") && in_place(v)).collect::<Map<_, _>>()).filter(|m| !m.is_empty() && models.iter().any(|g| g.kind == "image")).map(|m| text::write(&Value::Object(m)).into_bytes());
    Ok(All { chats: d.chat_ids()?, chat_bytes: d.chat_bytes()?, notes: d.notes()?, settings: settings.into_iter().map(|(k, v)| (k.to_string(), Value::Object(v))).collect(), voices, skills, items, lost, code, models, models_setup, shut })
}
impl All {
    fn kinds(&self) -> Vec<(usize, u64)> {
        let g = |l: &[Group]| (l.len(), l.iter().map(|g| g.bytes).sum());
        let settings = self.settings.values().filter_map(Value::as_object).map(Map::len).sum();
        vec![(self.chats.len(), self.chat_bytes), (self.notes.len(), text::write(&json!(self.notes)).len() as u64), (settings, 0), (self.voices.len(), sum(&self.voices)), (self.items.len(), self.items.iter().flat_map(|i| &i.files).map(|f| f.2).sum()), g(&self.code), g(&self.models), g(&self.skills)]
    }
}
fn table(l: &[(usize, u64)]) -> Vec<Value> { KINDS.iter().zip(l).map(|((k, name), (n, b))| json!({ "key": k, "name": name, "n": n, "bytes": b })).collect() }
/// For the page: how much there is of everything, and where the file would go.
pub fn count(door: &Door, d: &Data) -> Res<Value> {
    let a = gather(door, d)?;
    let l = |g: &[Group]| g.iter().map(|g| json!({ "id": g.id, "name": g.name, "bytes": g.bytes })).collect::<Vec<_>>();
    let to = folders(door).into_iter().map(|p| { let (_, free) = room(&p); json!({ "path": p.display().to_string(), "free": free }) }).collect::<Vec<_>>();
    Ok(json!({ "kinds": table(&a.kinds()), "models": l(&a.models), "code": l(&a.code), "to": to }))
}

/* ---------------- making the file ---------------- */
/// Where the file may go: where a browser would put it, unless that folder is copied to somebody's cloud, else beside Studio.
pub fn folders(door: &Door) -> Vec<PathBuf> {
    let set = if cfg!(debug_assertions) { std::env::var_os("NORTHSTAR_TEST_DOWNLOADS").map(PathBuf::from) } else { None };
    let usual = set.or_else(platform::downloads).filter(|p| !p.to_string_lossy().to_lowercase().contains("onedrive"));
    usual.into_iter().chain(door.settings.studio().and_then(|s| Some(s.parent()?.join("Exports")))).collect()
}
pub fn start(door: &Arc<Door>, want: Wanted) -> Result<(), No> {
    let w = Work::begin(door, "out", "Reading contents")?;
    tokio::task::spawn_blocking(move || {
        let root = w.door.settings.root.clone();
        let end = match make(&w, &want) { Ok(v) => v, Err(e) if e.0.starts_with("ROOM ") => json!({ "do": "out", "state": "failed", "error": e.0.trim_start_matches("ROOM ") }), Err(e) => w.failed(&e, "The export failed.", "No data was changed.") };
        let _ = note(&root, "going", Value::Null);
        w.end(end);
    });
    Ok(())
}
fn make(w: &Work, want: &Wanted) -> Res<Value> {
    let door = &w.door;
    let root = &door.settings.root;
    let d = door.data.clone().ok_or_else(|| Fault("your data can't be reached right now".into()))?;
    let mut a = gather(door, &d)?;
    a.code.retain(|g| want.code.has(&g.id));
    a.models.retain(|g| want.models.has(&g.id));
    let kinds = a.kinds();
    let total: u64 = kinds.iter().map(|k| k.1).sum();
    let need = total + total / 200 + (16 << 20);
    let all = folders(door);
    let Some(dir) = all.iter().find(|p| room(p).1 >= need) else {
        let best = all.iter().map(|p| (room(p).1, p)).max();
        return Err(Fault(format!("ROOM Insufficient disk space: about {} required, {}. Free up space or exclude the models.", size(need), best.map_or("no folder available".into(), |(free, p)| format!("{} available in {}", size(free), p.display())))));
    };
    at(dir, std::fs::create_dir_all(dir))?;
    // Never over one that is there.
    let name = |n: usize| if n == 1 { format!("Northstar {}.northstar", today()) } else { format!("Northstar {} ({n}).northstar", today()) };
    let to = (1..1000).map(|n| dir.join(name(n))).find(|p| !p.exists() && !half(p).exists()).ok_or_else(|| Fault("too many files of today".into()))?;
    let part = half(&to);
    let _ = note(root, "going", json!({ "do": "out", "file": to.display().to_string() })); // for the next start, in case this one is cut off
    w.total(total);
    let r = (|| -> Res<Value> {
        let f = BufWriter::with_capacity(1 << 20, Disk(at(&part, std::fs::File::create_new(&part))?));
        let (z, left) = fill(w, &d, &a, Writer::new(Lock::new(f, &want.password)?))?;
        let f = z.end()?.end()?;
        let Disk(f) = f.into_inner().map_err(|e| Fault(e.error().to_string()))?;
        f.sync_all()?;
        let bytes = f.metadata()?.len();
        drop(f);
        // Opened once as the other computer will open it, before it gets its name.
        w.says("Verifying the file");
        let about = move_in::check(&part, &want.password)?;
        w.step(0)?;
        at(&to, moving::rename(&part, &to))?;
        Ok(json!({ "do": "out", "state": "done", "path": to.display().to_string(), "name": to.file_name().unwrap_or_default().to_string_lossy(), "bytes": bytes, "at": crate::data::now(), "in": about.get("in"), "left": left }))
    })();
    match r {
        Ok(v) => { crate::log::line(&format!("everything was exported to {} ({})", to.display(), size(v.get("bytes").and_then(Value::as_u64).unwrap_or(0)))); note(root, "last", json!({ "path": v.get("path"), "name": v.get("name"), "bytes": v.get("bytes"), "at": v.get("at") }))
            .unwrap_or_else(|e| crate::log::line(&format!("export: {e}"))); Ok(v) }
        Err(e) => { let _ = std::fs::remove_file(&part); Err(e) }
    }
}
/// The file while it grows, and the list of what is whole in it.
struct Out<'a, W: Write> { w: &'a Work, z: Writer<W>, list: Vec<Value>, shut: usize }
impl<W: Write> Out<'_, W> {
    fn noted(&mut self, name: &str, p: Put) -> bool {
        if let Some(e) = p.broken { crate::log::line(&format!("export: {name}: {e}")); self.shut += 1; return false; }
        self.list.push(json!({ "path": name, "bytes": p.bytes, "sha256": p.sha256 }));
        true
    }
    fn text(&mut self, name: &str, t: &[u8]) -> Res<()> { let p = self.z.text(name, crate::data::now(), t)?; self.noted(name, p); Ok(()) }
    /// False: it can't be read right now, so it isn't in there.
    fn file(&mut self, name: &str, p: &Path, bytes: u64, ms: i64, pack: bool) -> Res<bool> {
        let mut f = match std::fs::File::open(p) { Ok(f) => f, Err(e) => { crate::log::line(&format!("export: {}: {e}", p.display())); self.shut += 1; self.w.step(bytes)?; return Ok(false); } };
        let w = self.w;
        let put = self.z.add(name, ms, pack, bytes, &mut f, &mut |n| w.step(n))?;
        Ok(self.noted(name, put))
    }
}
/// Worth packing? Pictures, music, models and archives are packed already.
fn packs(name: &str, bytes: u64) -> bool { bytes < 64 << 20 && !["png", "jpg", "jpeg", "webp", "gif", "webm", "mp4", "mp3", "ogg", "opus", "flac", "zip", "gz", "7z", "xz", "whl", "3mf", "gguf", "safetensors"].contains(&name.rsplit('.').next().unwrap_or_default().to_lowercase().as_str()) }
fn fill<W: Write>(w: &Work, d: &Data, a: &All, z: Writer<W>) -> Res<(Writer<W>, Vec<String>)> {
    let mut o = Out { w, z, list: Vec::new(), shut: 0 };
    let mut kinds = a.kinds();
    let mut left = Vec::new();
    // Never the plural for one.
    let many = |n: usize, one: &str, more: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {more}") };
    w.says("Exporting chats");
    let (mut have, mut chats, mut bad, mut gone) = (HashSet::new(), 0, 0, 0);
    let each = a.chat_bytes / (a.chats.len() as u64).max(1);
    for id in &a.chats {
        w.step(each)?;
        let (mut c, missing) = match d.chat_whole(id, false) { Ok(Some(c)) => c, Ok(None) => continue, Err(e) => { crate::log::line(&format!("export: {id}: {e}")); bad += 1; continue; } }; // None: deleted since
        gone += missing;
        let mut put = |name: &str, b: &[u8]| -> Res<()> { if have.insert(name.to_string()) { let p = o.z.add(name, crate::data::now(), false, b.len() as u64, &mut { b }, &mut |_| Ok(()))?; o.noted(name, p); } Ok(()) };
        lift(&mut c.chat, &mut put)?;
        for m in c.branches.iter_mut().flat_map(|b| &mut b.1) { lift(m, &mut put)?; }
        o.text(&format!("chats/{id}.json"), c.write().as_bytes())?;
        chats += 1;
    }
    if bad > 0 { left.push(format!("{} could not be read.", many(bad, "chat", "chats"))); }
    if gone > 0 { left.push(format!("{} in chats had no file.", many(gone, "picture", "pictures"))); }
    o.text("memory.json", text::write(&json!({ "items": a.notes })).as_bytes())?;
    o.text("settings.json", text::write(&Value::Object(a.settings.clone())).as_bytes())?;
    w.says("Exporting voices");
    let mut voices = 0;
    for f in &a.voices { voices += usize::from(o.file(&format!("voices/{}", f.rel), &f.path, f.bytes, f.ms, true)?); }
    for g in &a.skills { for f in &g.files { o.file(&format!("skills/{}/{}", g.id, f.rel), &f.path, f.bytes, f.ms, true)?; } }
    w.says("Exporting the gallery");
    let mut lines = String::new();
    let (mut had, mut items) = (HashSet::new(), 0);
    for i in &a.items {
        let mut whole = true;
        for (rel, p, bytes) in &i.files {
            let name = format!("gallery/files/{rel}");
            if !had.insert(name.to_lowercase()) { continue; } // two entries can share a small picture
            let ms = std::fs::metadata(p).and_then(|m| m.modified()).map_or(0, crate::data::ms);
            whole &= o.file(&name, p, *bytes, ms, packs(rel, *bytes))?;
        }
        if whole { lines.push_str(&text::write(&i.entry)); lines.push('\n'); items += 1; }
    }
    o.text("gallery/gallery.jsonl", lines.as_bytes())?;
    if !a.lost.is_empty() { left.push(format!("{} of the gallery had no file.", many(a.lost.len(), "entry", "entries"))); }
    for g in &a.code {
        w.says("Exporting Code projects");
        for f in &g.files { o.file(&format!("code/{}/{}", g.id, f.rel), &f.path, f.bytes, f.ms, packs(&f.rel, f.bytes))?; }
        for e in g.empty.iter().map(|e| format!("{}/{e}", g.id)).chain(g.files.is_empty().then(|| g.id.clone())) { o.z.folder(&format!("code/{e}"), crate::data::now())?; }
    }
    for g in &a.models {
        w.says("Exporting models");
        for f in &g.files { o.file(&format!("models/{}/{}", g.kind, f.rel), &f.path, f.bytes, f.ms, false)?; }
    }
    if a.models.iter().any(|g| g.kind == "image") && let Some(b) = &a.models_setup { o.text("models/image-settings.json", b)?; }
    if o.shut + a.shut > 0 { left.push(format!("{} could not be read. They are listed in the log (front-door.log).", many(o.shut + a.shut, "file", "files"))); }
    w.says("Completing the file");
    for (i, n) in [(0, chats), (3, voices), (4, items)] { if let Some(k) = kinds.get_mut(i) { k.0 = n; } }
    let about = json!({ "northstar": { "format": FORMAT, "version": crate::VERSION, "made": crate::data::now() },
        "what": "A Northstar export. To import it on another PC: Settings, Transfer to another PC, Import.",
        "in": table(&kinds), "left out": LEFT.iter().map(|t| Value::from(*t)).chain(left.iter().map(|t| Value::from(t.as_str()))).collect::<Vec<_>>() });
    o.z.text("about.json", crate::data::now(), serde_json::to_string_pretty(&about).unwrap_or_default().as_bytes())?;
    let list = format!("{{\"files\":[\n{}\n]}}", o.list.iter().map(Value::to_string).collect::<Vec<_>>().join(",\n"));
    o.z.text("manifest.json", crate::data::now(), list.as_bytes())?;
    Ok((o.z, left))
}
/// No whole path and no way out of a folder in any of its texts.
pub fn in_place(v: &Value) -> bool {
    match v { Value::String(s) => !s.contains(":\\") && !s.contains(":/") && !s.starts_with(['/', '\\']) && !s.contains(".."), Value::Array(l) => l.iter().all(in_place), Value::Object(o) => o.iter().all(|(k, v)| in_place(&Value::from(k.as_str())) && in_place(v)), _ => true }
}
