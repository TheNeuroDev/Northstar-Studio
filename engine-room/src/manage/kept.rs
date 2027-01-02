//! What is big in a backup: the gallery's files, Code projects, voices, skills, models and engines (safe.rs is the page's side of it).
//!
//!   <place>\Northstar backup files\READ ME.txt, northstar-backup.json      what it is, whose, and how much of each kind
//!     Models\llm, image, voice, music, clip\...    as they are, with their names, and checksums.sha256 as sha256sum writes it
//!     Engines\llama.cpp\...                        the same
//!     Personal\northstar.key                       the store's key, which only the recovery code opens
//!     Personal\ab\ab12...                          one file each, encrypted (lockbox.rs); the name tells nothing
//!     Personal\list-<when>                         which file is what, sealed. It also names the two lists of checksums above
//!
//! Models and engines can be used without Northstar: they are public files, and encrypting 55 GB would take time for nothing. But an engine is
//! a program that runs later, and somebody could have changed it on that drive: Northstar itself brings back only those whose list is the one
//! that the sealed list names, so never without the recovery code.
//! Only what is new is copied. Each file is written beside its place, read again, and then gets its name; a model that was cut off goes on
//! where it was. What is gone here: a picture that was deleted goes with the next backup. A model, an engine, a project, a voice or a skill
//! stays there, and so does a whole kind that isn't here any more: that looks like a drive that failed, and the backup is what it was made for.
use super::{lockbox::{self, Lock, Unlock}, move_in::{Goes, Source, There}, move_out, moving::{self, Found, half, rename, size}, parts, zip::{good, hex}};
use crate::{Door, data::{Data, Fault, Places, Res, at, chats::write_whole, json as text, key::{self, Key}, list, now, read_file}, files, log, models::folder, platform};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{collections::{HashMap, HashSet}, fs::File, io::{self, BufReader, Cursor, Read, Seek, SeekFrom, Write}, path::{Path, PathBuf}};

pub const NAME: &str = "Northstar backup files";
pub const MARK: &str = "northstar-backup.json";
const READ: &str = "READ ME.txt";
const SUMS: &str = "checksums.sha256";
/// How many versions of the large part are kept. Not final: the number is the owner's to decide. (The small part: safe.rs, KEEP.)
pub const LARGE: usize = 1;
/// What can be picked. "store" is the small part, which safe.rs copies.
pub const KINDS: [(&str, &str); 6] = [("store", "Chats, memory and settings"), ("gallery", "Gallery"), ("code", "Code projects"), ("voices", "Voices and skills"), ("models", "Models"), ("engines", "Engines")];
/// The two folders that anybody can use.
const PLAIN: [(&str, &str); 2] = [("models", "Models"), ("engines", "Engines")];
const PERSONAL: &str = "Personal";
const LIST: &str = "backup/list";

/* ---------------- what there is ---------------- */
/// The folders of a feature's engine. `moves`: it also runs in another folder. The others are Python environments, which know where they lie.
pub struct Engine { pub key: &'static str, pub dirs: &'static [&'static str], pub moves: bool, /// It is installed when this is there.
    pub shows: &'static str }
/// Not Code's: it has a Windows account of its own, which only its installer makes.
pub const ENGINES: [Engine; 7] = [
    Engine { key: "tools", dirs: &["tools/python", "tools/ffmpeg", "tools/uv"], moves: false, shows: "" },
    Engine { key: "llm", dirs: &["llama.cpp", "llama.cpp-vulkan"], moves: true, shows: "llama-server" },
    Engine { key: "image", dirs: &["sd", "sd-vulkan"], moves: true, shows: "sd-server" },
    Engine { key: "voice", dirs: &["audio/voice", "audio/speech", "audio/stt", "audio/tts"], moves: false, shows: "audio/voice/.venv" },
    Engine { key: "music", dirs: &["audio/ace-step"], moves: false, shows: "audio/ace-step/.venv" },
    Engine { key: "clip", dirs: &["clip"], moves: false, shows: "clip/.venv" },
    Engine { key: "cad", dirs: &["cad"], moves: false, shows: "cad/.venv" },
];
impl Engine {
    pub fn name(&self) -> &'static str { parts::ALL.iter().find(|f| f.key == self.key).map_or("Shared tools", |f| f.name) }
}
/// Models that lie in a folder of their engine, each folder as one.
pub const SETS: [(&str, &str); 3] = [("voice", "Voice models"), ("music", "Music models"), ("clip", "Clip models")];
pub fn set_folder(root: &Path, kind: &str) -> Option<PathBuf> { if kind == "clip" { Some(root.join("clip").join("hf")) } else { folder(root, kind) } }
/// What an engine keeps of your work in its own folder. It is readable there, so it never goes along.
fn private(rel: &str) -> bool {
    let low = rel.to_lowercase();
    let own = low.strip_prefix("clip/home/").is_some_and(|r| r != "config.json" && r != "models" && !r.starts_with("models/"));
    own || low.strip_prefix("audio/ace-step/").is_some_and(|r| [".cache", "outputs", "output", "gradio_outputs", "logs", "tmp", "temp", "datasets", "lora_output"].contains(&r.split('/').next().unwrap_or_default())) || low.ends_with(".log") || low.ends_with("/__pycache__")
}

/// One file of this computer: its name in the backup, and where it is.
struct Want { name: String, path: PathBuf, bytes: u64, ms: i64 }
/// What can be picked one by one.
pub struct Thing { pub id: String, pub name: String, pub bytes: u64, files: Vec<Want>, empty: Vec<String> }
pub struct Lot { pub key: &'static str, pub n: usize, pub things: Vec<Thing>, /// What isn't a file here.
    texts: Vec<(String, Vec<u8>)> }
impl Lot {
    pub fn bytes(&self) -> u64 { self.things.iter().map(|t| t.bytes).sum() }
    fn names(&self) -> bool { self.key != "gallery" }
}
fn thing(id: String, name: String, under: &str, l: Vec<Found>, empty: Vec<String>) -> Thing {
    Thing { id, name, bytes: l.iter().map(|f| f.bytes).sum(), files: l.into_iter().map(|f| Want { name: format!("{under}/{}", f.rel), path: f.path, bytes: f.bytes, ms: f.ms }).collect(), empty: empty.into_iter().map(|e| format!("{under}/{e}")).collect() }
}
/// Every file below a folder of Northstar's own. Here links count, as long as they stay inside: Python's own folder has some, and so has the
/// store of Clip's models. On the other drive each is a file of its own.
fn every(root: &Path, base: &Path, skip: &dyn Fn(&str) -> bool) -> (Vec<Found>, usize) {
    let (mut l, mut lost, mut todo) = (Vec::new(), 0, vec![(base.to_path_buf(), String::new())]);
    let Ok(home) = std::fs::canonicalize(root) else { return (l, 0) };
    while let Some((dir, rel)) = todo.pop() {
        let Ok(all) = std::fs::read_dir(&dir) else { lost += usize::from(dir.exists()); continue };
        for e in all.flatten() {
            let p = e.path();
            let Some(rel) = e.file_name().to_str().map(|n| if rel.is_empty() { n.to_string() } else { format!("{rel}/{n}") }).filter(|r| good(r)) else { lost += 1; continue };
            let whole = p.strip_prefix(root).ok().and_then(Path::to_str).map(|t| t.replace('\\', "/")).unwrap_or_default();
            if skip(&whole) { continue; }
            let Ok(mut m) = std::fs::symlink_metadata(&p) else { lost += 1; continue };
            if platform::is_link(&m) {
                let (Ok(to), Ok(real)) = (std::fs::canonicalize(&p), std::fs::metadata(&p)) else { continue }; // it leads nowhere
                // One that leads out, or up to where it lies itself, is left out.
                if !to.starts_with(&home) || std::fs::canonicalize(&dir).is_ok_and(|d| d.starts_with(&to)) { continue; }
                m = real;
            }
            if m.is_dir() { todo.push((p, rel)); } else { l.push(Found { rel, path: p, bytes: m.len(), ms: m.modified().map_or(0, crate::data::ms) }); }
        }
    }
    l.sort_by(|a, b| a.rel.cmp(&b.rel));
    (l, lost)
}
/// Everything that could go along, and how many files could not even be looked at.
pub fn lots(door: &Door, d: &Data) -> Res<(Vec<Lot>, usize)> {
    let root = &door.settings.root;
    let a = move_out::gather(door, d)?;
    let mut shut = a.shut;
    let group = |g: move_out::Group, under: String| Thing { id: g.id, ..thing(String::new(), g.name, &under, g.files, g.empty) };
    let mut pictures = Thing { id: "gallery".into(), name: "Gallery".into(), bytes: 0, files: Vec::new(), empty: Vec::new() };
    let (mut had, mut lines) = (HashSet::new(), String::new());
    for i in &a.items {
        for (rel, path, bytes) in &i.files {
            if !had.insert(rel.to_lowercase()) { continue; } // two entries can share a small picture
            pictures.files.push(Want { name: format!("gallery/files/{rel}"), path: path.clone(), bytes: *bytes, ms: std::fs::metadata(path).and_then(|m| m.modified()).map_or(0, crate::data::ms) });
            pictures.bytes += bytes;
        }
        lines.push_str(&text::write(&i.entry));
        lines.push('\n');
    }
    let gallery = Lot { key: "gallery", n: a.items.len(), things: if a.items.is_empty() { Vec::new() } else { vec![pictures] }, texts: if a.items.is_empty() { Vec::new() } else { vec![("gallery/gallery.jsonl".into(), lines.into_bytes())] } };
    let code: Vec<Thing> = a.code.into_iter().map(|g| { let u = format!("code/{}", g.id); let mut t = group(g, u.clone()); if t.files.is_empty() && t.empty.is_empty() { t.empty.push(u); } t }).collect();
    let voices: Vec<Thing> = a.voices.into_iter().map(|f| thing(format!("voices/{}", f.rel), f.rel.trim_end_matches(".wav").into(), "voices", vec![f], Vec::new())).chain(a.skills.into_iter().map(|g| { let u = format!("skills/{}", g.id); Thing { id: u.clone(), ..group(g, u) } })).collect();
    let mut models: Vec<Thing> = a.models.into_iter().map(|g| { let u = format!("models/{}", g.kind); group(g, u) }).collect();
    for (kind, name) in SETS {
        let (l, lost) = set_folder(root, kind).map(|b| every(root, &b, &|r| private(r))).unwrap_or_default();
        shut += lost;
        if !l.is_empty() { models.push(thing(kind.into(), name.into(), &format!("models/{kind}"), l, Vec::new())); }
    }
    let sets: Vec<String> = SETS.iter().filter_map(|(k, _)| set_folder(root, k)?.strip_prefix(root).ok()?.to_str().map(|t| t.replace('\\', "/"))).collect();
    let mut engines = Vec::new();
    for e in &ENGINES {
        let mut t = Thing { id: e.key.into(), name: e.name().into(), bytes: 0, files: Vec::new(), empty: Vec::new() };
        for dir in e.dirs {
            let (l, lost) = every(root, &root.join(dir), &|r| private(r) || sets.iter().any(|s| s == r));
            shut += lost;
            t.bytes += l.iter().map(|f| f.bytes).sum::<u64>();
            t.files.extend(l.into_iter().map(|f| Want { name: format!("engines/{dir}/{}", f.rel), path: f.path, bytes: f.bytes, ms: f.ms }));
        }
        if !t.files.is_empty() { engines.push(t); }
    }
    // Shared tools alone are of no use.
    if engines.iter().all(|t| t.id == "tools") { engines.clear(); }
    let n = |l: &[Thing]| l.len();
    let texts = if let Some(b) = a.models_setup { vec![("models/image-settings.json".to_string(), b)] } else { Vec::new() };
    Ok((vec![gallery, Lot { key: "code", n: n(&code), things: code, texts: Vec::new() }, Lot { key: "voices", n: n(&voices), things: voices, texts: Vec::new() }, Lot { key: "models", n: n(&models), things: models, texts },
        Lot { key: "engines", n: engines.iter().filter(|t| t.id != "tools").count(), things: engines, texts: Vec::new() }], shut))
}

/* ---------------- what was picked ---------------- */
/// For each kind: all of it, also what comes later, or these ones.
#[derive(Clone, Debug, PartialEq)]
pub struct Pick(pub Map<String, Value>);
impl Pick {
    /// What is yours and can't be had again. Models and engines can, so they are for you to add.
    pub fn first() -> Pick { Pick(KINDS.iter().map(|(k, _)| (k.to_string(), (!["models", "engines"].contains(k)).into())).collect()) }
    /// None: not something that can be picked.
    pub fn read(v: &Value) -> Option<Pick> {
        let o = v.as_object()?;
        let fine = |v: &Value| match v { Value::Bool(_) => true, Value::Array(l) => l.len() <= 5000 && l.iter().all(|s| s.as_str().is_some_and(|s| s.len() <= 1000)), _ => false };
        if !KINDS.iter().all(|(k, _)| o.get(*k).is_none_or(fine)) || o.keys().any(|k| !KINDS.iter().any(|x| x.0 == k)) { return None; }
        Some(Pick(KINDS.iter().map(|(k, _)| (k.to_string(), match o.get(*k) { Some(Value::Array(l)) if l.is_empty() || *k == "store" || *k == "gallery" => false.into(), Some(v) => v.clone(), None => false.into() })).collect()))
    }
    pub fn of(noted: &Map<String, Value>) -> Pick { noted.get("pick").and_then(Pick::read).unwrap_or_else(Pick::first) }
    pub fn any(&self, k: &str) -> bool { self.0.get(k).is_some_and(|v| v != &Value::Bool(false)) }
    pub fn has(&self, k: &str, id: &str) -> bool { match self.0.get(k) { Some(Value::Bool(b)) => *b, Some(Value::Array(l)) => l.iter().any(|v| v == id), _ => false } }
    pub fn large(&self) -> bool { KINDS.iter().skip(1).any(|(k, _)| self.any(k)) }
}
/// Only what was picked. The shared tools come with whatever needs them.
fn picked(lots: Vec<Lot>, pick: &Pick) -> Vec<Lot> {
    lots.into_iter().filter(|l| pick.any(l.key)).map(|mut l| {
        let tools = l.key == "engines" && ENGINES.iter().any(|e| e.key != "tools" && !e.moves && pick.has("engines", e.key));
        l.things.retain(|t| if t.id == "tools" { tools } else { pick.has(l.key, &t.id) });
        l
    }).collect()
}

/* ---------------- the lists ---------------- */
/// One file in a backup.
#[derive(Clone, Debug)]
struct Line { name: String, bytes: u64, ms: i64, sha256: String, /// Where it lies, when it is encrypted.
    at: String }
impl Line {
    fn write(&self) -> Value { let mut v = json!({ "name": self.name, "bytes": self.bytes, "ms": self.ms, "sha256": self.sha256 }); if !self.at.is_empty() && let Some(o) = v.as_object_mut() { o.insert("at".into(), self.at.as_str().into()); } v }
    fn read(v: &Value) -> Option<Line> {
        let l = Line { name: text::text(v.get("name")).into(), bytes: v.get("bytes")?.as_u64()?, ms: v.get("ms").and_then(Value::as_i64).unwrap_or(0), sha256: text::text(v.get("sha256")).into(), at: text::text(v.get("at")).into() };
        (good(&l.name) && sum_like(&l.sha256) && (l.at.is_empty() || place_like(&l.at))).then_some(l)
    }
}
fn sum_like(t: &str) -> bool { t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit()) }
/// ab/ab12...
fn place_like(t: &str) -> bool { t.split_once('/').is_some_and(|(a, b)| a.len() == 2 && sum_like(b) && b.starts_with(a)) }
/// The sealed list of one backup.
#[derive(Default)]
struct Sealed { files: Vec<Line>, folders: Vec<String>, /// The SHA-256 of Models\checksums.sha256 and Engines\checksums.sha256.
    plain: Map<String, Value> }
impl Sealed {
    fn read(k: &Key, b: &[u8]) -> Option<Sealed> {
        let v = text::read(&k.open(LIST, b)?)?.0;
        let l = |n: &str| v.get(n).and_then(Value::as_array).cloned().unwrap_or_default();
        Some(Sealed { files: l("files").iter().filter_map(Line::read).collect(), folders: l("folders").iter().filter_map(Value::as_str).filter(|f| good(f)).map(str::to_string).collect(), plain: v.get("plain").and_then(Value::as_object).cloned().unwrap_or_default() })
    }
}
/// The newest first.
fn lists(personal: &Path) -> Vec<PathBuf> {
    let when = |p: &PathBuf| p.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_prefix("list-")).and_then(|n| n.parse::<i64>().ok());
    let mut l: Vec<(i64, PathBuf)> = list(personal).unwrap_or_default().into_iter().filter_map(|p| Some((when(&p)?, p))).collect();
    l.sort_by_key(|x| std::cmp::Reverse(x.0));
    l.into_iter().map(|x| x.1).collect()
}
fn sums(l: &[Line]) -> String { l.iter().map(|f| format!("{} *{}\n", f.sha256, f.name.split_once('/').map_or(f.name.as_str(), |x| x.1))).collect() }
/// As sha256sum wrote it, or a person who knows that.
fn read_sums(kind: &str, t: &str) -> Vec<(String, String)> { t.lines().filter_map(|l| { let (sum, name) = l.trim_start_matches('\u{feff}').split_once([' ', '\t'])?; let name = name.trim_start().trim_start_matches('*').trim_end().replace('\\', "/"); (sum_like(sum) && good(&name)).then(|| (format!("{kind}/{name}"), sum.to_lowercase())) }).collect() }
/// What a folder with a backup's large part says of itself. None: it isn't one. Links are never followed.
pub fn about(dir: &Path) -> Option<Value> {
    let real = |p: &Path, is: fn(&std::fs::Metadata) -> bool| std::fs::symlink_metadata(p).is_ok_and(|m| is(&m) && !platform::is_link(&m));
    if !dir.file_name()?.to_str()?.starts_with(NAME) || !real(dir, std::fs::Metadata::is_dir) || !real(&dir.join(MARK), |m| m.is_file() && m.len() < 1 << 16) { return None; }
    text::read(&std::fs::read(dir.join(MARK)).ok()?).map(|v| v.0).filter(|v| text::text(v.get("northstar")) == "backup files")
}
/// The large parts at a place. One that was never finished has no `made`.
pub fn at_place(place: &Path, mine: &str) -> Vec<Value> {
    list(place).unwrap_or_default().iter().filter_map(|p| {
        let v = about(p)?;
        let made = v.get("made").filter(|m| m.as_i64().is_some())?;
        Some(json!({ "path": p.display().to_string(), "made": made, "code": v.get("code"), "name": key::name(&v), "computer": v.get("computer"), "kinds": v.get("kinds"), "ours": text::text(v.get("store")) == mine }))
    }).collect()
}
/// This store's own folder at a place, or the name for a new one.
fn own(place: &Path, mine: &str) -> Res<PathBuf> {
    for k in 1..100 {
        let p = place.join(if k == 1 { NAME.to_string() } else { format!("{NAME} ({k})") });
        if !p.exists() || about(&p).is_some_and(|v| text::text(v.get("store")) == mine) || list(&p).is_ok_and(|l| l.is_empty()) { return Ok(p); }
    }
    Err(Fault("no name is free there".into()))
}

/* ---------------- copying ---------------- */
/// Reads one of ours while it goes on: an error there is about that file, one on the other drive ends everything.
fn piece(f: &mut dyn Read, b: &mut [u8]) -> io::Result<usize> { loop { match f.read(b) { Err(e) if e.kind() == io::ErrorKind::Interrupted => {} r => return r } } }
/// As much as there is, up to all of b: what was written before is compared piece by piece.
fn full(f: &mut dyn Read, b: &mut [u8]) -> io::Result<usize> { let mut n = 0; while let Some(rest) = b.get_mut(n..).filter(|r| !r.is_empty()) { match piece(f, rest)? { 0 => break, k => n += k } } Ok(n) }
fn sum_of(w: &dyn Goes, f: &mut dyn Read, each: u64) -> io::Result<(u64, String)> {
    let (mut h, mut b, mut n) = (Sha256::new(), vec![0u8; 1 << 20], 0u64);
    loop { let k = piece(f, &mut b)?; if k == 0 { return Ok((n, hex(&h.finalize()))); } h.update(b.get(..k).unwrap_or_default()); n += k as u64; w.step(k as u64 / each.max(1))?; }
}
fn cant(name: &str, e: &io::Error) { log::line(&format!("backup: {name}: {e}")); }
/// Is that somebody's Stop? That one counts wherever it comes up.
fn stopped(e: &io::Error) -> bool { e.to_string() == moving::STOPPED }
/// One file as it is. Half of one from an earlier try is compared and goes on. None: this one can't be read here right now.
fn plain(w: &dyn Goes, from: &Want, to: &Path) -> Res<Option<(u64, String)>> {
    let mut f = match File::open(&from.path) { Ok(f) => f, Err(e) => { cant(&from.name, &e); w.step(from.bytes)?; return Ok(None); } };
    if let Some(d) = to.parent() { at(d, std::fs::create_dir_all(d))?; }
    let part = half(to);
    let mut out = at(&part, File::options().read(true).write(true).create(true).truncate(false).open(&part))?;
    let had = at(&part, out.metadata())?.len();
    let (mut h, mut b, mut c, mut n, mut same) = (Sha256::new(), vec![0u8; 1 << 20], vec![0u8; if had > 0 { 1 << 20 } else { 0 }], 0u64, had > 0);
    loop {
        let k = match full(&mut f, &mut b) { Ok(0) => break, Ok(k) => k, Err(e) => { cant(&from.name, &e); drop(out); let _ = std::fs::remove_file(&part); return Ok(None); } };
        let new = b.get(..k).unwrap_or_default();
        h.update(new);
        if same {
            let old = c.get_mut(..k).unwrap_or_default();
            same = n + k as u64 <= had && at(&part, full(&mut out, old))? == k && old == new;
            if !same { at(&part, out.seek(SeekFrom::Start(n)))?; }
        }
        if !same { moving::wrote(k)?; at(&part, out.write_all(new))?; }
        n += k as u64;
        w.step(k as u64 / 2)?;
    }
    at(&part, out.set_len(n).and_then(|()| out.sync_all()))?;
    let _ = out.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_millis(from.ms.max(0).unsigned_abs()));
    drop(out);
    let sum = hex(&h.finalize());
    spoil(&part);
    if at(&part, File::open(&part).and_then(|mut f| sum_of(w, &mut f, 2)))? != (n, sum.clone()) { let _ = std::fs::remove_file(&part); return Err(Fault(format!("the copy of {} is not good", from.name))); }
    at(to, rename(&part, to))?;
    super::swap::point("kept-file");
    Ok(Some((n, sum)))
}
/// Encrypted, under a name that tells nothing. The same content is there once, whatever it is called.
fn sealed(w: &dyn Goes, k: &Key, name: &str, open: &dyn Fn() -> io::Result<Box<dyn Read>>, bytes: u64, personal: &Path) -> Res<Option<(u64, String, String)>> {
    let missing = |e: io::Error| -> Res<Option<(u64, String, String)>> { if stopped(&e) { return Err(e.into()); } cant(name, &e); Ok(None) };
    let (n, sum) = match open().and_then(|mut f| sum_of(w, &mut f, 4)) { Ok(x) => x, Err(e) => { w.step(bytes)?; return missing(e); } };
    let there = |sum: &str, n: u64| -> Res<Option<String>> { let a = k.name(sum)?; let p = personal.join(&a); Ok((p.is_file() && read_sealed(k, &p).and_then(|mut f| sum_of(w, &mut f, 4)).is_ok_and(|x| x == (n, sum.to_string()))).then_some(a)) };
    if let Some(a) = there(&sum, n)? { w.step(n / 2)?; return Ok(Some((n, sum, a))); }
    let part = personal.join("new.half");
    let mut f = match open() { Ok(f) => f, Err(e) => return missing(e) };
    let mut out = at(&part, File::create(&part).and_then(|f| Lock::with(moving::Disk(f), |salt| k.for_file(salt).map_err(|e| io::Error::other(e.0)))))?;
    let (mut h, mut b, mut n) = (Sha256::new(), vec![0u8; 1 << 20], 0u64);
    loop {
        let m = match piece(&mut f, &mut b) { Ok(0) => break, Ok(m) => m, Err(e) => { drop(out); let _ = std::fs::remove_file(&part); return missing(e); } };
        let new = b.get(..m).unwrap_or_default();
        h.update(new);
        at(&part, out.write_all(new))?;
        n += m as u64;
        w.step(m as u64 / 4)?;
    }
    at(&part, out.end().and_then(|d| d.0.sync_all()))?;
    let sum = hex(&h.finalize()); // it may have been changed since the first look: what was written counts
    spoil(&part);
    let again = match read_sealed(k, &part).and_then(|mut f| sum_of(w, &mut f, 4)) { Err(e) if e.kind() == io::ErrorKind::InvalidData => None, r => Some(at(&part, r)?) };
    if again != Some((n, sum.clone())) { let _ = std::fs::remove_file(&part); return Err(Fault(format!("the copy of {name} is not good"))); }
    let a = k.name(&sum)?;
    let to = personal.join(&a);
    if let Some(d) = to.parent() { at(d, std::fs::create_dir_all(d))?; }
    at(&to, rename(&part, &to))?;
    super::swap::point("kept-file");
    Ok(Some((n, sum, a)))
}
fn read_sealed(k: &Key, p: &Path) -> io::Result<Unlock<BufReader<File>>> {
    let mut f = BufReader::with_capacity(1 << 20, File::open(p)?);
    let bad = |e: lockbox::Shut| io::Error::new(io::ErrorKind::InvalidData, format!("it can't be opened: {e:?}"));
    let key = lockbox::key_of(&mut f, |salt| k.for_file(salt).map_err(|e| io::Error::other(e.0))).map_err(bad)?;
    Unlock::with_key(f, key).map_err(bad)
}
/// Only for the tests: a file is damaged between writing it and looking at it.
fn spoil(p: &Path) { if cfg!(debug_assertions) && std::env::var("NORTHSTAR_TEST_SPOIL").is_ok_and(|v| v == "file") && let Ok(mut b) = std::fs::read(p) { let m = b.len() / 2; if let Some(x) = b.get_mut(m) { *x ^= 1; } let _ = std::fs::write(p, b); } }

/// What came of it. `left`: what the person should know.
pub struct Wrote { pub dir: PathBuf, pub new: u64, pub kinds: Value, pub left: Vec<String> }
/// A file that is bigger than the other drive's kind of format allows.
fn too_big(to: &Path, lots: &[Lot]) -> Option<String> {
    let most = moving::told("NORTHSTAR_TEST_LARGEST").or_else(|| platform::largest_file(to))?;
    let f = lots.iter().flat_map(|l| &l.things).flat_map(|t| &t.files).find(|f| f.bytes > most)?;
    Some(format!("The destination drive is formatted with FAT32, which holds files up to 4 GB. {} is {}. Format the drive with exFAT or NTFS, or select another drive.", f.name.rsplit('/').next().unwrap_or_default(), size(f.bytes)))
}
pub const ROOM: &str = "ROOM ";
/// Brings the large part at `to` up to date with what was picked. `free`: what may still be written there. None: there is nothing of it yet,
/// neither here nor there.
pub fn write(w: &dyn Goes, d: &Data, to: &Path, pick: &Pick, free: u64) -> Res<Option<Wrote>> {
    let k = d.own_key();
    let (paper, code) = key::for_paper(&d.places, k)?.ok_or_else(|| Fault("there is no recovery code that was checked".into()))?;
    w.says("Reading contents");
    let (all, shut) = lots(w.door(), d)?;
    let lots = picked(all, pick);
    let dir = own(to, &d.mark())?;
    let personal = dir.join(PERSONAL);
    let was = about(&dir).unwrap_or_default();
    if was.is_null() && lots.iter().all(|l| l.things.is_empty()) { return Ok(None); }
    let before = lists(&personal).first().and_then(|p| read_file(p).ok()?).and_then(|b| Sealed::read(k, &b)).unwrap_or_default();
    // What the last one knew of a plain file, unless somebody has changed the lists since.
    let knew = |kind: &str, dirname: &str| -> Vec<Line> {
        let l: Vec<Line> = read_file(&dir.join(dirname).join("files.json")).ok().flatten().and_then(|b| text::read(&b)).and_then(|v| v.0.as_array().map(|l| l.iter().filter_map(Line::read).filter(|l| l.at.is_empty() && l.name.starts_with(&format!("{kind}/"))).collect())).unwrap_or_default();
        if before.plain.get(dirname).and_then(Value::as_str) == Some(&crate::sha256_hex(sums(&l).as_bytes())) { l } else { if !l.is_empty() { log::line(&format!("backup: the list in {dirname} was changed by somebody else, so each file is looked at again")); } Vec::new() }
    };
    let mut plains: HashMap<&str, Vec<Line>> = PLAIN.iter().map(|(k, n)| (*k, knew(k, n))).collect();
    let old: HashMap<String, Line> = before.files.iter().chain(plains.values().flatten()).map(|l| (l.name.clone(), l.clone())).collect();
    let where_plain = |name: &str| -> Option<PathBuf> { let (k, rel) = name.split_once('/')?; files::inside(&dir.join(PLAIN.iter().find(|p| p.0 == k)?.1), rel) };
    let same = |f: &Want| old.get(&f.name).filter(|l| l.bytes == f.bytes && l.ms == f.ms).filter(|l| {
        let (p, n) = if l.at.is_empty() { (where_plain(&l.name), l.bytes) } else { (Some(personal.join(&l.at)), lockbox::length(l.bytes)) };
        p.and_then(|p| std::fs::metadata(p).ok()).is_some_and(|m| m.is_file() && m.len() == n)
    }).cloned();
    let new: u64 = lots.iter().flat_map(|l| &l.things).flat_map(|t| &t.files).filter(|f| same(f).is_none()).map(|f| f.bytes).sum();
    let need = new + new / 200 + (16 << 20);
    if new > 0 && need > free { return Err(Fault(format!("{ROOM}Insufficient space on the destination drive: about {} required, {} available. Reduce the selection or select another destination.", size(need), size(free)))); }
    if let Some(t) = too_big(to, &lots) { return Err(Fault(format!("{ROOM}{t}"))); }

    at(&dir, std::fs::create_dir_all(&personal))?;
    let mark = |made: Option<i64>, kinds: &Value| json!({ "northstar": "backup files", "format": 1, "store": d.mark(), "computer": platform::name(), "version": crate::VERSION, "made": made, "code": code.made, "name": code.name, "engine": w.door().settings.root.display().to_string(), "gpu": gpu(w.door()), "kinds": kinds });
    let mark = |made: Option<i64>, kinds: &Value| super::safe::signed(&d.key, mark(made, kinds)).map(|v| v.to_string());
    if was.is_null() { write_whole(&dir.join(MARK), mark(None, &json!({}))?.as_bytes())?; }
    write_whole(&dir.join(READ), read_me(&code).replace('\n', "\r\n").as_bytes())?;
    // Whoever has the new recovery code opens all of it with that one.
    for f in [personal.join("northstar.key"), personal.join("backups").join("northstar.key")] { if read_file(&f)?.as_deref() != Some(&paper[..]) { write_whole(&f, &paper)?; } }
    super::swap::point("kept-begun");
    w.total(new);
    let (mut now_files, mut folders, mut left) = (Vec::<Line>::new(), Vec::<String>::new(), Vec::new());
    let (mut bad, mut here): (usize, HashSet<String>) = (shut, HashSet::new());
    let mut kinds = was.get("kinds").and_then(Value::as_object).cloned().unwrap_or_default();
    let mut done: HashSet<&str> = HashSet::new();
    for l in &lots {
        let name = KINDS.iter().find(|x| x.0 == l.key).map_or("", |x| x.1);
        let open = PLAIN.iter().find(|p| p.0 == l.key);
        if l.things.is_empty() && kinds.get(l.key).and_then(|k| k.get("n")).and_then(Value::as_u64).unwrap_or(0) > 0 { left.push(format!("{name}: nothing found on this PC. The earlier backup was kept.")); continue; }
        w.says(&format!("Backing up {}", match l.key { "gallery" => "the gallery", "code" => "Code projects", "voices" => "voices and skills", k => k }));
        for t in &l.things {
            let mut got = Vec::new();
            for f in &t.files {
                let line = if let Some(l) = same(f) { Some(l) } else if open.is_some() {
                    let Some(to) = where_plain(&f.name) else { bad += 1; continue };
                    plain(w, f, &to)?.map(|(bytes, sha256)| Line { name: f.name.clone(), bytes, ms: f.ms, sha256, at: String::new() })
                } else {
                    let path = f.path.clone();
                    sealed(w, k, &f.name, &move || Ok(Box::new(File::open(&path)?)), f.bytes, &personal)?.map(|(bytes, sha256, at)| Line { name: f.name.clone(), bytes, ms: f.ms, sha256, at })
                };
                // One that can't be read now keeps what was there of it.
                match line { Some(l) => got.push(l), None => { bad += 1; got.extend(old.get(&f.name).cloned()); } }
            }
            if let Some((_, dirname)) = open {
                let list = plains.entry(l.key).or_default();
                let under = roots(l.key, &t.id);
                // What an engine no longer has goes; a model that was named otherwise stays.
                if l.key == "engines" { list.retain(|x| !under.iter().any(|u| x.name.starts_with(u.as_str()))); } else { let has: HashSet<&str> = got.iter().map(|g| g.name.as_str()).collect(); list.retain(|x| !has.contains(x.name.as_str())); }
                list.extend(got);
                list.sort_by(|a, b| a.name.cmp(&b.name));
                write_plain(&dir.join(dirname), list)?;
            } else { here.extend(roots(l.key, &t.id)); now_files.extend(got); folders.extend(t.empty.iter().cloned()); }
        }
        for (n, b) in &l.texts {
            if let Some((_, dirname)) = open {
                let Some(to) = where_plain(n) else { continue };
                write_whole(&to, b)?;
                let list = plains.entry(l.key).or_default();
                list.retain(|x| x.name != *n);
                list.push(Line { name: n.clone(), bytes: b.len() as u64, ms: 0, sha256: crate::sha256_hex(b), at: String::new() });
                list.sort_by(|a, b| a.name.cmp(&b.name));
                write_plain(&dir.join(dirname), list)?;
            } else {
                let c = b.clone();
                if let Some((bytes, sha256, at)) = sealed(w, k, n, &move || Ok(Box::new(Cursor::new(c.clone()))), 0, &personal)? { now_files.push(Line { name: n.clone(), bytes, ms: 0, sha256, at }); }
            }
        }
        if !l.names() { here.insert("gallery/".into()); }
        done.insert(l.key);
    }
    // What wasn't picked this time, or isn't here any more, stays as it is there.
    let stays = |n: &str| !here.iter().any(|h| n.starts_with(h.as_str()));
    now_files.extend(before.files.iter().filter(|l| stays(&l.name)).cloned());
    folders.extend(before.folders.iter().filter(|f| stays(&format!("{f}/"))).cloned());
    let mut proof = before.plain.clone();
    for (key, dirname) in PLAIN { if done.contains(key) { proof.insert(dirname.into(), crate::sha256_hex(sums(plains.get(key).map_or(&[][..], Vec::as_slice)).as_bytes()).into()); } }
    let made = now().max(lists(&personal).first().and_then(|p| p.file_name()?.to_str()?.strip_prefix("list-")?.parse::<i64>().ok()).unwrap_or(0) + 1);
    now_files.sort_by(|a, b| a.name.cmp(&b.name));
    w.says("Verifying the backup");
    let f = personal.join(format!("list-{made}"));
    write_whole(&f, &k.seal(LIST, json!({ "format": 1, "files": now_files.iter().map(Line::write).collect::<Vec<_>>(), "folders": folders, "plain": proof }).to_string().as_bytes())?)?;
    let good = read_file(&f)?.and_then(|b| Sealed::read(k, &b)).is_some_and(|s| s.files.len() == now_files.len() && s.files.iter().all(|l| std::fs::metadata(personal.join(&l.at)).is_ok_and(|m| m.len() == lockbox::length(l.bytes))));
    if !good { let _ = std::fs::remove_file(&f); return Err(Fault("the backup is not good: its list, or a file that it names, can't be read again".into())); }
    super::swap::point("kept-listed");
    for key in &done { let (n, bytes) = count(key, now_files.iter().chain(plains.values().flatten())); kinds.insert(key.to_string(), json!({ "n": n, "bytes": bytes, "at": made })); }
    let kinds = Value::Object(kinds);
    write_whole(&dir.join(MARK), mark(Some(made), &kinds)?.as_bytes())?;
    clear(&personal, k);
    if bad > 0 { left.push(format!("{bad} {} could not be read. They are listed in the log (front-door.log).", if bad == 1 { "file" } else { "files" })); }
    Ok(Some(Wrote { dir, new, kinds, left }))
}
/// How much of one kind is in these: a project, a skill or an engine counts as one.
fn count<'a>(kind: &str, l: impl Iterator<Item = &'a Line>) -> (usize, u64) {
    let (mut n, mut bytes) = (HashSet::new(), 0);
    for f in l {
        let p: Vec<&str> = f.name.split('/').collect();
        let (Some(a), b) = (p.first(), p.get(1).copied().unwrap_or_default()) else { continue };
        let one = match (kind, *a) { ("gallery", "gallery") => if f.name.starts_with("gallery/files/.") { None } else { Some(f.name.clone()).filter(|n| n != "gallery/gallery.jsonl") }, ("code", "code") | ("voices", "skills") => Some(format!("{a}/{b}")), ("voices", "voices") => Some(f.name.clone()),
            ("models", "models") => if SETS.iter().any(|s| s.0 == b) { Some(b.to_string()) } else if p.len() > 2 { Some(one_of(&f.name)) } else { None }, ("engines", "engines") => ENGINES.iter().find(|e| e.dirs.iter().any(|d| f.name.starts_with(&format!("engines/{d}/")))).map(|e| e.key.to_string()).filter(|k| k != "tools"), _ => continue };
        bytes += f.bytes;
        n.extend(one);
    }
    (n.len(), bytes)
}
/// The parts of a split model are one: name-00002-of-00005.gguf.
fn one_of(n: &str) -> String { n.strip_suffix(".gguf").and_then(|t| t.rsplit_once("-of-")).filter(|(_, of)| of.len() == 5).and_then(|(a, _)| a.rsplit_once('-')).filter(|(_, k)| k.len() == 5).map_or_else(|| n.to_string(), |(a, _)| format!("{a}.gguf")) }
/// How the names of one thing begin.
fn roots(kind: &str, id: &str) -> Vec<String> {
    match kind { "engines" => ENGINES.iter().find(|e| e.key == id).map(|e| e.dirs.iter().map(|d| format!("engines/{d}/")).collect()).unwrap_or_default(), "code" => vec![format!("code/{id}/")], "voices" if id.starts_with("skills/") => vec![format!("{id}/")], "voices" => vec![id.to_string()], _ => vec!["gallery/".into()] }
}
fn write_plain(dir: &Path, l: &[Line]) -> Res<()> {
    write_whole(&dir.join("files.json"), Value::from(l.iter().map(Line::write).collect::<Vec<_>>()).to_string().as_bytes())?;
    write_whole(&dir.join(SUMS), sums(l).as_bytes())
}
/// Older lists, and every encrypted file that none of the kept ones names.
fn clear(personal: &Path, k: &Key) {
    let l = lists(personal);
    let (stay, go) = l.split_at(LARGE.min(l.len()));
    let mut used = HashSet::new();
    for p in stay { match read_file(p).ok().flatten().and_then(|b| Sealed::read(k, &b)) { Some(s) => used.extend(s.files.into_iter().map(|l| l.at)), None => return } } // one that can't be read now: nothing is taken away
    for p in go { let _ = std::fs::remove_file(p); }
    super::swap::point("kept-clearing");
    for d in list(personal).unwrap_or_default() {
        let Some(n) = d.file_name().and_then(|n| n.to_str()).map(str::to_string) else { continue };
        if n.ends_with(".half") { let _ = std::fs::remove_file(&d); continue; }
        if n.len() != 2 || !d.is_dir() { continue; }
        for f in list(&d).unwrap_or_default() { if let Some(x) = f.file_name().and_then(|x| x.to_str()) && (x.ends_with(".half") || (sum_like(x) && !used.contains(&format!("{n}/{x}")))) { let _ = std::fs::remove_file(&f); } }
        let _ = std::fs::remove_dir(&d); // only when nothing is left in it
    }
}
/// Is this engine installed? The same look as Features has (parts.rs). Shared tools: every one that there is.
pub fn installed(root: &Path, e: &Engine, build: &str) -> bool {
    match e.key { "tools" => e.dirs.iter().all(|d| root.join(d).exists()), "llm" | "image" => e.dirs.iter().find(|d| d.ends_with("-vulkan") != build.is_empty()).is_some_and(|d| root.join(d).join(format!("{}{}", e.shows, std::env::consts::EXE_SUFFIX)).is_file()), _ => root.join(e.shows).is_dir() }
}
/// An engine on its way in lies beside its place.
pub fn coming(to: &Path) -> PathBuf { let mut n = to.file_name().unwrap_or_default().to_os_string(); n.push(".restoring"); to.with_file_name(n) }
/// It gets its name. What is there already (its models, say) stays, and its environment comes last: that is what makes it count as installed.
pub fn place(part: &Path, to: &Path) -> Res<()> {
    if !to.exists() { return at(to, rename(part, to)); }
    let mut l = list(part)?;
    l.sort_by_key(|p| p.file_name().is_some_and(|n| n == ".venv"));
    for p in l { let new = to.join(p.file_name().unwrap_or_default()); if !new.exists() { at(&new, rename(&p, &new))?; } else if new.is_dir() && p.is_dir() { place(&p, &new)?; } }
    Ok(())
}
/// Once at a start: an engine that was cut off on its way in.
pub fn tidy(root: &Path) { for d in ENGINES.iter().flat_map(|e| e.dirs) { let p = coming(&root.join(d)); if p.exists() { let _ = std::fs::remove_dir_all(p); } } }
pub fn gpu(door: &Door) -> &'static str { door.engines.as_ref().map_or("none", |e| e.card.vendor.word()) }
fn read_me(code: &key::Paper) -> String {
    let t = platform::local(now());
    format!("NORTHSTAR BACKUP FILES\n\nLast updated {:04}-{:02}-{:02} from the PC {}.\n\nModels, Engines\n  Unencrypted copies with their original names. They can be used without Northstar: copy a model\n  file to the models folder of any application that reads it. {SUMS} lists the SHA-256 of\n  each file. To verify one in Windows:\n    certutil -hashfile \"file name\" SHA256\n\nPersonal\n  Gallery files, Code projects, voices and skills, encrypted. They can be read only in Northstar,\n  with the recovery code{}.\n\nTo restore\n  1. Install Northstar.\n  2. Connect this drive.\n  3. In Northstar: Settings, Backup, Restore. Enter the recovery code.\n  Items that are missing on the PC are added. Existing items are not changed.\n\nDo not rename or edit files in Personal. Files in Models and Engines can be deleted to free up space.\n",
        t.year, t.month, t.day, platform::name(), if code.name.is_empty() { String::new() } else { format!(" {}", code.name) })
}
/// Deletes the large part of a backup: only a folder with Northstar's own mark, and only what Northstar has put there.
pub fn remove(dir: &Path) -> io::Result<()> {
    if about(dir).is_none() { return Err(io::Error::other("it is not a backup that Northstar made")); }
    for n in [PERSONAL, "Engines", "Models"] { let p = dir.join(n); if std::fs::symlink_metadata(&p).is_ok_and(|m| m.is_dir() && !platform::is_link(&m)) { std::fs::remove_dir_all(&p)?; } }
    for n in [READ, MARK] { match std::fs::remove_file(dir.join(n)) { Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e), _ => {} } }
    let _ = std::fs::remove_dir(dir); // something else in it: the folder stays
    Ok(())
}

/* ---------------- reading one ---------------- */
enum Where { Plain(PathBuf), Sealed(PathBuf) }
struct Entry { name: String, bytes: u64, ms: i64, sha256: String, at: Where }
/// A large part that somebody wants to bring back from.
pub struct Kept { pub dir: PathBuf, pub mark: Value, pub key: Key, entries: Vec<Entry>, folders: Vec<String>, /// What Northstar won't bring back, and why.
    pub left: Vec<String> }
impl Kept {
    /// None: that code doesn't open it.
    pub fn open(dir: &Path, code: &str) -> Res<Option<Kept>> {
        let mark = about(dir).ok_or_else(|| Fault("it is not a backup that Northstar made".into()))?;
        let personal = dir.join(PERSONAL);
        let none = personal.join("none");
        let places = Places { data: personal.clone(), config: none.clone(), chats: none.clone(), studio: none.clone(), pictures: none.clone(), feed: none.clone(), voices: none };
        let Some(k) = key::by_paper(&places, code)? else { return Ok(None) };
        let s = lists(&personal).iter().find_map(|p| Sealed::read(&k, &read_file(p).ok()??)).ok_or_else(|| Fault("its list can't be read".into()))?;
        let mut left = Vec::new();
        let mut entries: Vec<Entry> = s.files.into_iter().filter(|l| place_like(&l.at)).map(|l| Entry { at: Where::Sealed(personal.join(&l.at)), name: l.name, bytes: l.bytes, ms: l.ms, sha256: l.sha256 }).collect();
        for (kind, dirname) in PLAIN {
            let base = dir.join(dirname);
            let Some(b) = read_file(&base.join(SUMS))? else { continue };
            // A model is only data. A program, and what a Python program loads, is brought back only when this list is the one that the sealed list names.
            let proven = s.plain.get(dirname).and_then(Value::as_str) == Some(&crate::sha256_hex(&b));
            if !proven { left.push(if kind == "engines" { "Engines: the checksum list does not match this backup, so no engine is restored. Install them in Features.".into() } else { "Models: the checksum list does not match this backup. Only Chat, Code and image models are restored.".into() }); }
            for (name, sha256) in read_sums(kind, &String::from_utf8_lossy(&b)) {
                if !proven && !["models/llm/", "models/image/"].iter().any(|p| name.starts_with(p)) { continue; }
                let Some(p) = name.split_once('/').and_then(|(_, rel)| files::inside(&base, rel)) else { continue };
                let Ok(m) = std::fs::metadata(&p) else { continue }; // somebody has deleted it there
                entries.push(Entry { name, bytes: m.len(), ms: m.modified().map_or(0, crate::data::ms), sha256, at: Where::Plain(p) });
            }
        }
        Ok(Some(Kept { dir: dir.into(), mark, key: k, entries, folders: s.folders, left }))
    }
    pub fn has(&self, under: &str) -> bool { self.entries.iter().any(|e| e.name.starts_with(under)) }
    pub fn list(&self) -> HashMap<String, There> { self.entries.iter().enumerate().map(|(at, e)| (e.name.clone(), There { at, bytes: e.bytes, sha256: e.sha256.clone() })).collect() }
    pub fn names(&self) -> Vec<String> { self.entries.iter().map(|e| e.name.clone()).collect() }
}
impl Source for &Kept {
    fn read(&mut self, at: usize) -> io::Result<Box<dyn Read + '_>> {
        let e = self.entries.get(at).ok_or_else(|| io::Error::other("not in there"))?;
        Ok(match &e.at { Where::Plain(p) => Box::new(File::open(p)?), Where::Sealed(p) => Box::new(read_sealed(&self.key, p)?) })
    }
    fn whole(&mut self, at: usize, most: u64) -> io::Result<Vec<u8>> {
        let mut b = Vec::new();
        self.read(at)?.take(most + 1).read_to_end(&mut b)?;
        if b.len() as u64 > most { return Err(io::Error::other("too big")); }
        Ok(b)
    }
    fn ms(&self, at: usize) -> i64 { self.entries.get(at).map_or(0, |e| e.ms) }
    fn folders(&self) -> Vec<String> { self.folders.clone() }
}

#[cfg(test)]
#[path = "kept_test.rs"]
mod tests;
