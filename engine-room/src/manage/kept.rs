//! What is big in a backup: the gallery's files, Code projects, voices, skills, models and engines (safe.rs is the page's side of it).
//!
//!   <place>\Northstar backup files\READ ME.txt, northstar-backup.json      what it is, whose, and how much of each kind
//!     Models\llm, image, voice, music, clip\...    as they are, with their names, and checksums.sha256 as sha256sum writes it
//!     Engines\llama.cpp\...                        the same
//!     Personal\northstar.key                       the store's key, which only the recovery code opens
//!     Personal\ab\ab12...                          one file each, encrypted (lockbox.rs); the name tells nothing
//!     Personal\list-<when>                         which file is what, sealed
//!     Personal\proof                               the SHA-256 of the two lists of checksums above, sealed
//!     Personal\backups\...                         the key, the list and the proof once more: one that is damaged loses nothing
//!   files.json, coming.json in Models and Engines: when each file was made and last read again, and what is being written right now
//!
//! Models and engines can be used without Northstar: they are public files, and encrypting 55 GB would take time for nothing. But an engine is
//! a program that runs later, and somebody could have changed it on that drive: Northstar itself brings back only those whose list is the one
//! that the sealed proof names, so never without the recovery code.
//! Only what is new is copied. Each file is written beside its place, read again, and then gets its name; a model that was cut off goes on
//! where it was. What is gone here: a picture that was deleted goes with the next backup. A model, an engine, a project, a voice or a skill
//! stays there, and so does a whole kind that isn't here any more: that looks like a drive that failed, and the backup is what it was made for.
//! The same with a picture whose file got lost. Nothing old is deleted before the new list was read back.
//! Drives go bad slowly. So each backup reads a share of the older files again, in turn and each at least once a month, and writes the damaged
//! ones anew from what is here. `checked` in the mark: since when every single file was read and was good.
use super::{lockbox::{self, Lock, Unlock}, move_in::{Goes, Source, There}, move_out, moving::{self, Found, half, rename, size}, parts, zip::{good, hex}};
use crate::{Door, data::{Data, Fault, Places, Res, at, chats::write_whole, disk_is_full, json as text, key::{self, Key}, list, now, read_file}, files, log, models::folder, platform};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{collections::{HashMap, HashSet}, fs::File, io::{self, BufReader, Cursor, Read, Seek, SeekFrom, Write}, path::{Path, PathBuf}, time::Duration};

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
const PROOF: &str = "backup/proof";
/// Where the sealed ones lie a second time.
const AGAIN: &str = "backups";
const COMING: &str = "coming.json";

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
    texts: Vec<(String, Vec<u8>)>, /// The gallery's list: how many come before an entry, and the entry.
    rows: Vec<(usize, String)>, lost: Vec<move_out::Lost> }
impl Lot {
    fn of(key: &'static str, n: usize, things: Vec<Thing>) -> Lot { Lot { key, n, things, texts: Vec::new(), rows: Vec::new(), lost: Vec::new() } }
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
    let (mut had, mut rows) = (HashSet::new(), Vec::new());
    for (at, i) in a.items.iter().enumerate() {
        for (rel, path, bytes) in &i.files {
            if !had.insert(rel.to_lowercase()) { continue; } // two entries can share a small picture
            pictures.files.push(Want { name: format!("gallery/files/{rel}"), path: path.clone(), bytes: *bytes, ms: std::fs::metadata(path).and_then(|m| m.modified()).map_or(0, crate::data::ms) });
            pictures.bytes += bytes;
        }
        rows.push((at, text::write(&i.entry)));
    }
    let gallery = Lot { rows, lost: a.lost, ..Lot::of("gallery", a.items.len(), if a.items.is_empty() { Vec::new() } else { vec![pictures] }) };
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
    Ok((vec![gallery, Lot::of("code", n(&code), code), Lot::of("voices", n(&voices), voices), Lot { texts, ..Lot::of("models", n(&models), models) }, Lot::of("engines", engines.iter().filter(|t| t.id != "tools").count(), engines)], shut))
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
struct Line { name: String, bytes: u64, ms: i64, sha256: String, /// When it was last read on that drive, and was good. 0: it has to be looked at.
    seen: i64, /// Where it lies, when it is encrypted.
    at: String }
impl Line {
    fn write(&self) -> Value { let mut v = json!({ "name": self.name, "bytes": self.bytes, "ms": self.ms, "sha256": self.sha256, "seen": self.seen }); if !self.at.is_empty() && let Some(o) = v.as_object_mut() { o.insert("at".into(), self.at.as_str().into()); } v }
    fn read(v: &Value) -> Option<Line> {
        let l = Line { name: text::text(v.get("name")).into(), bytes: v.get("bytes")?.as_u64()?, ms: v.get("ms").and_then(Value::as_i64).unwrap_or(0), sha256: text::text(v.get("sha256")).into(), seen: v.get("seen").and_then(Value::as_i64).unwrap_or(0), at: text::text(v.get("at")).into() };
        (good(&l.name) && sum_like(&l.sha256) && (l.at.is_empty() || place_like(&l.at))).then_some(l)
    }
}
fn sum_like(t: &str) -> bool { t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit()) }
/// ab/ab12...
fn place_like(t: &str) -> bool { t.split_once('/').is_some_and(|(a, b)| a.len() == 2 && sum_like(b) && b.starts_with(a)) }
/// The sealed list of one backup.
#[derive(Default)]
struct Sealed { files: Vec<Line>, folders: Vec<String> }
impl Sealed {
    fn read(k: &Key, b: &[u8]) -> Option<Sealed> {
        let v = text::read(&k.open(LIST, b)?)?.0;
        let l = |n: &str| v.get(n).and_then(Value::as_array).cloned().unwrap_or_default();
        Some(Sealed { files: l("files").iter().filter_map(Line::read).collect(), folders: l("folders").iter().filter_map(Value::as_str).filter(|f| good(f)).map(str::to_string).collect() })
    }
}
/// What is sealed lies there twice. The first that can be read counts.
fn twice<T>(personal: &Path, name: &str, f: impl Fn(&[u8]) -> Option<T>) -> Option<T> { [personal.join(name), personal.join(AGAIN).join(name)].iter().find_map(|p| f(&read_file(p).ok()??)) }
/// Written twice, and both read back.
fn write_twice(personal: &Path, name: &str, b: &[u8]) -> Res<()> {
    for p in [personal.join(AGAIN).join(name), personal.join(name)] { write_whole(&p, b)?; if read_file(&p)?.as_deref() != Some(b) { return Err(Fault(format!("the backup is not good: {name} can't be read again"))); } }
    Ok(())
}
/// The lists that there are, the newest first.
fn lists(personal: &Path) -> Vec<i64> {
    let mut l: Vec<i64> = [personal.to_path_buf(), personal.join(AGAIN)].iter().flat_map(|d| list(d).unwrap_or_default()).filter_map(|p| p.file_name()?.to_str()?.strip_prefix("list-")?.parse().ok()).collect();
    l.sort_by_key(|n| std::cmp::Reverse(*n));
    l.dedup();
    l
}
/// The newest list that can be read. The second: one of them is damaged in both places. What only that one named is unknown now.
fn newest(k: &Key, personal: &Path) -> (Option<Sealed>, bool) {
    let mut l: Vec<Option<Sealed>> = lists(personal).iter().map(|n| twice(personal, &format!("list-{n}"), |b| Sealed::read(k, b))).collect();
    let bad = l.iter().any(Option::is_none);
    (l.iter_mut().find_map(Option::take), bad)
}
fn proofs(k: &Key, personal: &Path) -> Map<String, Value> { twice(personal, "proof", |b| text::read(&k.open(PROOF, b)?)?.0.as_object().cloned()).unwrap_or_default() }
/// Is this list of checksums one that Northstar wrote? Two can be: while a new one is being written, the one before still counts.
fn proven(proof: &Map<String, Value>, dirname: &str, sums: &[u8]) -> bool { let h = crate::sha256_hex(sums); proof.get(dirname).and_then(Value::as_array).is_some_and(|l| l.iter().any(|x| x == h.as_str())) }
/// What is being written in Models or Engines. It is no part of a list yet, and it is Northstar's.
fn begun(base: &Path) -> Vec<String> { read_file(&base.join(COMING)).ok().flatten().and_then(|b| text::read(&b)).and_then(|v| v.0.as_array().map(|l| l.iter().filter_map(Value::as_str).filter(|n| good(n)).map(str::to_string).collect())).unwrap_or_default() }
fn set_begun(base: &Path, l: &[String]) -> Res<()> {
    let p = base.join(COMING);
    if !l.is_empty() { return write_whole(&p, json!(l).to_string().as_bytes()); }
    match std::fs::remove_file(&p) { Err(e) if e.kind() != io::ErrorKind::NotFound => at(&p, Err(e)), _ => Ok(()) }
}
fn listed(base: &Path) -> Vec<Line> { read_file(&base.join("files.json")).ok().flatten().and_then(|b| text::read(&b)).and_then(|v| v.0.as_array().map(|l| l.iter().filter_map(Line::read).filter(|l| l.at.is_empty()).collect())).unwrap_or_default() }
/// A file of Models or Engines by its name in the list. None: it would lie somewhere else, behind a link say.
fn plain_at(dir: &Path, name: &str) -> Option<PathBuf> { let (k, rel) = name.split_once('/')?; files::inside(&dir.join(PLAIN.iter().find(|p| p.0 == k)?.1), rel) }
/// Folders with nothing in them any more, from here up to `base`.
fn prune(base: &Path, p: &Path) { for d in p.ancestors().skip(1).take_while(|d| *d != base && d.starts_with(base)) { if std::fs::remove_dir(d).is_err() { return; } } }
/// What an earlier try had begun and nobody wants any more: half a model, or the first files of an engine.
fn sweep(dir: &Path, wanted: &HashSet<String>) -> Res<()> {
    for (_, dirname) in PLAIN {
        let base = dir.join(dirname);
        let (go, stay): (Vec<String>, Vec<String>) = begun(&base).into_iter().partition(|n| !wanted.contains(n));
        if go.is_empty() { continue; }
        let has: HashSet<String> = listed(&base).into_iter().map(|l| l.name).collect();
        for n in go { if let Some(p) = plain_at(dir, &n) { let _ = std::fs::remove_file(half(&p)); if !has.contains(&n) { let _ = std::fs::remove_file(&p); } prune(&base, &p); } }
        set_begun(&base, &stay)?;
    }
    Ok(())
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
        Some(json!({ "path": p.display().to_string(), "made": made, "code": v.get("code"), "name": key::name(&v), "computer": v.get("computer"), "kinds": v.get("kinds"), "checked": v.get("checked"), "ours": text::text(v.get("store")) == mine }))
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
fn stamp(p: &Path, ms: i64) { let _ = File::options().write(true).open(p).and_then(|f| f.set_modified(std::time::UNIX_EPOCH + Duration::from_millis(ms.max(0).unsigned_abs()))); }
fn cant(name: &str, e: &io::Error) { log::line(&format!("backup: {name}: {e}")); }
/// Is that somebody's Stop? That one counts wherever it comes up.
fn stopped(e: &io::Error) -> bool { e.to_string() == moving::STOPPED }
/// One file as it is. Half of one from an earlier try is compared and goes on. None: this one can't be read here right now.
fn plain(w: &dyn Goes, from: &Want, to: &Path) -> Res<Option<(u64, String)>> {
    let mut f = match File::open(&from.path) { Ok(f) => f, Err(e) => { cant(&from.name, &e); w.step(from.bytes)?; return Ok(None); } };
    if let Some(d) = to.parent() { at(d, std::fs::create_dir_all(d))?; }
    let part = half(to);
    // It lies there already, and no list says so: an earlier try was cut off.
    if std::fs::metadata(to).is_ok_and(|m| m.is_file() && m.len() == from.bytes) && !part.exists() && let Ok(mut old) = File::open(to) {
        let (mut h, mut n, mut b, mut c) = (Sha256::new(), 0u64, vec![0u8; 1 << 20], vec![0u8; 1 << 20]);
        while let (Ok(k), Ok(m)) = (full(&mut f, &mut b), full(&mut old, &mut c)) {
            if k != m || b.get(..k) != c.get(..k) { break; }
            if k == 0 { drop(old); stamp(to, from.ms); return Ok(Some((n, hex(&h.finalize())))); }
            h.update(b.get(..k).unwrap_or_default());
            n += k as u64;
            w.step(k as u64)?;
        }
        if let Err(e) = f.seek(SeekFrom::Start(0)) { cant(&from.name, &e); return Ok(None); }
    }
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
    drop(out);
    stamp(&part, from.ms);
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
    let there = |sum: &str, n: u64| -> Res<Option<String>> { let a = k.name(sum)?; let p = inner(personal, &a)?; Ok((p.is_file() && read_sealed(k, &p).and_then(|mut f| sum_of(w, &mut f, 4)).is_ok_and(|x| x == (n, sum.to_string()))).then_some(a)) };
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
    let to = inner(personal, &a)?;
    if let Some(d) = to.parent() { at(d, std::fs::create_dir_all(d))?; }
    at(&to, rename(&part, &to))?;
    super::swap::point("kept-file");
    Ok(Some((n, sum, a)))
}
/// A place in Personal, unless a link leads it somewhere else.
fn inner(personal: &Path, a: &str) -> Res<PathBuf> { files::inside(personal, a).ok_or_else(|| Fault(format!("{a} is a link"))) }
fn read_sealed(k: &Key, p: &Path) -> io::Result<Unlock<BufReader<File>>> {
    let mut f = BufReader::with_capacity(1 << 20, File::open(p)?);
    let bad = |e: lockbox::Shut| io::Error::new(io::ErrorKind::InvalidData, format!("it can't be opened: {e:?}"));
    let key = lockbox::key_of(&mut f, |salt| k.for_file(salt).map_err(|e| io::Error::other(e.0))).map_err(bad)?;
    Unlock::with_key(f, key).map_err(bad)
}
/// Only for the tests: a file is damaged between writing it and looking at it.
fn spoil(p: &Path) { if cfg!(debug_assertions) && std::env::var("NORTHSTAR_TEST_SPOIL").is_ok_and(|v| v == "file") && let Ok(mut b) = std::fs::read(p) { let m = b.len() / 2; if let Some(x) = b.get_mut(m) { *x ^= 1; } let _ = std::fs::write(p, b); } }

/// What came of it. `left`: what the person should know. `checked`: since when every file there was read again. None: one is damaged.
pub struct Wrote { pub dir: PathBuf, pub new: u64, pub kinds: Value, pub left: Vec<String>, pub checked: Option<i64> }
/// A file that is bigger than the other drive's kind of format allows.
fn too_big(to: &Path, lots: &[Lot]) -> Option<String> {
    let most = moving::told("NORTHSTAR_TEST_LARGEST").or_else(|| platform::largest_file(to))?;
    let f = lots.iter().flat_map(|l| &l.things).flat_map(|t| &t.files).find(|f| f.bytes > most)?;
    Some(format!("The destination drive is formatted with FAT32, which holds files up to 4 GB. {} is {}. Format the drive with exFAT or NTFS, or select another drive.", last_name(&f.name), size(f.bytes)))
}
/// How such an error begins: nothing was written, and trying again changes nothing. Behind it stands how much room it takes, or 0 when room
/// isn't what is missing.
pub const ROOM: &str = "ROOM ";
pub fn no_way(e: &Fault) -> Option<(u64, &str)> { let (n, t) = e.0.strip_prefix(ROOM)?.split_once(' ')?; Some((n.parse().ok()?, t)) }
fn last_name(n: &str) -> &str { n.rsplit('/').next().unwrap_or_default() }
/// How much has to be free on a drive whose files take whole blocks. `l`: what each file takes, what is there of it already, and what goes once
/// it is there.
fn room(l: impl Iterator<Item = (u64, u64, u64)>, block: u64) -> u64 {
    let up = |n: u64| i128::from(n.div_ceil(block.max(1))) * i128::from(block.max(1));
    let (mut used, mut most) = (0i128, 0i128);
    for (takes, had, goes) in l { used += (up(takes) - up(had)).max(0); most = most.max(used); used -= up(goes); }
    u64::try_from(most).unwrap_or(u64::MAX)
}
/// How often every file is read again at least.
fn month() -> i64 { moving::told("NORTHSTAR_TEST_MONTH").and_then(|n| i64::try_from(n).ok()).unwrap_or(30 * 86_400_000) }
/// Whose turn it is to be read again: the ones that were read the longest ago, and so many that none waits longer than a month. `l`: the size
/// of each, and when it was read. `since`: how long ago the last backup was, and so about how long it is to the next one.
fn turn(l: &[(u64, i64)], since: i64, now: i64, month: i64) -> Vec<usize> {
    let since = since.clamp(0, month);
    let share = l.iter().map(|x| i128::from(x.0) + 1).sum::<i128>() * i128::from(since) * 3 / (i128::from(month.max(1)) * 2);
    let mut i: Vec<usize> = (0..l.len()).collect();
    i.sort_by_key(|i| l.get(*i).map(|x| x.1));
    let mut n = 0i128;
    i.into_iter().take_while(|i| l.get(*i).is_some_and(|(bytes, seen)| { let go = n < share || now.saturating_sub(*seen).saturating_add(since) > month; n += i128::from(*bytes) + 1; go })).collect()
}
/// An entry of the gallery whose file got lost here stays in the backup, when that has the file. `old`: what the backup has.
fn lost(l: &mut Lot, old: &dyn Fn(&str) -> Option<Line>, left: &mut Vec<String>) -> Vec<Line> {
    let (mut keep, mut said) = (Vec::new(), Vec::new());
    for x in std::mem::take(&mut l.lost) {
        let (here, gone): (Vec<_>, Vec<_>) = x.files.into_iter().partition(|f| f.1.is_some());
        let Some(name) = gone.iter().find(|f| !f.0.starts_with('.')).or(gone.first()).map(|f| last_name(&f.0).to_string()) else { continue };
        let there: Option<Vec<Line>> = gone.iter().map(|f| old(&format!("gallery/files/{}", f.0))).collect();
        let Some(there) = there else { said.push(format!("{name} is missing on this PC and was never backed up.")); continue };
        keep.extend(there);
        if let Some(t) = l.things.first_mut() {
            for (rel, n) in here { let name = format!("gallery/files/{rel}"); if let Some((path, bytes)) = n && !t.files.iter().any(|f| f.name == name) { t.files.push(Want { name, ms: std::fs::metadata(&path).and_then(|m| m.modified()).map_or(0, crate::data::ms), path, bytes }); } }
        }
        l.rows.push((x.at, text::write(&x.entry)));
        said.push(format!("{name} is missing on this PC. The backup keeps its copy."));
    }
    let more = said.len().saturating_sub(10);
    left.extend(said.into_iter().take(10));
    if more > 0 { left.push(format!("{more} more files of the gallery are missing on this PC.")); }
    l.rows.sort_by_key(|r| r.0);
    keep
}
/// Brings the large part at `to` up to date with what was picked. `free`: what may still be written there. None: there is nothing of it yet,
/// neither here nor there.
pub fn write(w: &dyn Goes, d: &Data, to: &Path, pick: &Pick, free: u64) -> Res<Option<Wrote>> {
    let r = bring(w, d, to, pick, free);
    // The drive is full all the same: then nothing stays of what was begun. One that was pulled out keeps it, and the next try goes on there.
    if r.as_ref().is_err_and(disk_is_full) && let Ok(dir) = own(to, &d.mark()) {
        if about(&dir).is_some_and(|v| v.get("made").is_none_or(Value::is_null)) { let _ = remove(&dir); } else { let _ = std::fs::remove_file(dir.join(PERSONAL).join("new.half")); let _ = sweep(&dir, &HashSet::new()); }
    }
    r
}
fn bring(w: &dyn Goes, d: &Data, to: &Path, pick: &Pick, free: u64) -> Res<Option<Wrote>> {
    let k = d.own_key();
    let (paper, code) = key::for_paper(&d.places, k)?.ok_or_else(|| Fault("there is no recovery code that was checked".into()))?;
    w.says("Reading contents");
    let (all, shut) = lots(w.door(), d)?;
    let mut lots = picked(all, pick);
    let dir = own(to, &d.mark())?;
    let personal = dir.join(PERSONAL);
    for p in [&dir, &personal, &personal.join(AGAIN), &dir.join("Models"), &dir.join("Engines")] { if std::fs::symlink_metadata(p).is_ok_and(|m| platform::is_link(&m)) { return Err(Fault(format!("{ROOM}0 The folder {} is a link to another location. Delete the link, or select another destination.", p.display()))); } }
    let was = about(&dir).unwrap_or_default();
    if was.is_null() && lots.iter().all(|l| l.things.is_empty()) { return Ok(None); }
    let other = was.is_null() && list(to).unwrap_or_default().iter().any(|p| about(p).is_some());
    // Whoever has the new recovery code opens all of it with that one, also when there is no room for anything else.
    let keys = || -> Res<()> { for f in [personal.join("northstar.key"), personal.join(AGAIN).join("northstar.key")] { if read_file(&f)?.as_deref() != Some(&paper[..]) { write_whole(&f, &paper)?; } } Ok(()) };
    if !was.is_null() { keys()?; }
    let (before, blind) = newest(k, &personal);
    let before = before.unwrap_or_default();
    let mut proof = proofs(k, &personal);
    // What the last one knew of the plain files. Of a list that somebody has changed only models that are nothing but data stay in it, and each
    // file is looked at again. One that somebody has deleted there is not missed.
    let mut plains: HashMap<&str, Vec<Line>> = PLAIN.iter().map(|(kind, dirname)| {
        let mut l: Vec<Line> = listed(&dir.join(dirname)).into_iter().filter(|l| l.name.starts_with(&format!("{kind}/")) && plain_at(&dir, &l.name).is_some_and(|p| p.is_file())).collect();
        if !l.is_empty() && !proven(&proof, dirname, sums(&listed(&dir.join(dirname))).as_bytes()) {
            log::line(&format!("backup: the list in {dirname} was changed by somebody else, so each file is looked at again"));
            l.retain(|l| ["models/llm/", "models/image/"].iter().any(|p| l.name.starts_with(p)));
            for l in &mut l { (l.ms, l.seen) = (i64::MIN, 0); }
        }
        (*kind, l)
    }).collect();
    let old: HashMap<String, Line> = before.files.iter().chain(plains.values().flatten()).map(|l| (l.name.clone(), l.clone())).collect();
    let there = |l: &Line| { let (p, n) = if l.at.is_empty() { (plain_at(&dir, &l.name), l.bytes) } else { (files::inside(&personal, &l.at), lockbox::length(l.bytes)) }; p.and_then(|p| std::fs::metadata(p).ok()).is_some_and(|m| m.is_file() && m.len() == n) };
    let same = |f: &Want| old.get(&f.name).filter(|l| l.bytes == f.bytes && l.ms == f.ms && there(l)).cloned();

    let mut left = Vec::new();
    let mut kinds = was.get("kinds").and_then(Value::as_object).cloned().unwrap_or_default();
    let had = |kinds: &Map<String, Value>, key: &str| kinds.get(key).and_then(|k| k.get("n")).and_then(Value::as_u64).unwrap_or(0) > 0;
    let mut stay = Vec::new();
    if let Some(l) = lots.iter_mut().find(|l| l.key == "gallery") {
        if !l.things.is_empty() { stay = lost(l, &|n| old.get(n).filter(|l| there(l)).cloned(), &mut left); } else if !l.lost.is_empty() && !had(&kinds, "gallery") { left.push("Gallery: nothing found on this PC.".into()); }
        if !l.things.is_empty() { l.texts.push(("gallery/gallery.jsonl".into(), l.rows.iter().flat_map(|r| [r.1.as_str(), "\n"]).collect::<String>().into_bytes())); }
    }
    let is_plain = |key: &str| PLAIN.iter().any(|p| p.0 == key);
    let todo: Vec<(&Want, bool)> = lots.iter().flat_map(|l| l.things.iter().flat_map(|t| &t.files).map(|f| (f, is_plain(l.key)))).filter(|(f, _)| same(f).is_none()).collect();
    let new: u64 = todo.iter().map(|(f, _)| f.bytes).sum();
    let block = moving::told("NORTHSTAR_TEST_BLOCK").or_else(|| platform::block(to)).unwrap_or(4096);
    let need = |known: &HashSet<&str>| {
        let takes = |(f, open): &(&Want, bool)| {
            if known.contains(f.name.as_str()) { return (0, 0, 0); }
            if !open { return (lockbox::length(f.bytes), 0, 0); }
            let Some(p) = plain_at(&dir, &f.name) else { return (0, 0, 0) };
            let (m, h) = (std::fs::metadata(&p).ok(), std::fs::metadata(half(&p)).map_or(0, |m| m.len()));
            // An earlier try has written it. FAT32 counts time in steps of two seconds.
            if m.as_ref().is_some_and(|m| m.len() == f.bytes && m.modified().is_ok_and(|t| (crate::data::ms(t) - f.ms).abs() <= 2000)) { return (0, 0, 0); }
            (f.bytes, h.min(f.bytes), m.map_or(0, |m| m.len()))
        };
        let folders = todo.iter().map(|(f, open)| if *open { f.name.rsplit_once('/').map_or("", |x| x.0) } else { f.name.get(f.name.len().saturating_sub(2)..).unwrap_or_default() }).collect::<HashSet<_>>().len() as u64;
        let n = room(todo.iter().map(takes), block) + folders * block;
        n + n / 200 + (16 << 20)
    };
    let mut known = HashSet::new();
    if new > 0 && need(&known) > free && todo.iter().any(|t| !t.1) {
        // It is tight. What an earlier try has written of the encrypted ones is found only by what is in them.
        w.says("Comparing with the backup");
        w.total(todo.iter().filter(|t| !t.1).map(|t| t.0.bytes).sum());
        for (f, _) in todo.iter().filter(|t| !t.1) { let Ok(mut r) = File::open(&f.path) else { continue }; match sum_of(w, &mut r, 1) { Ok((n, sum)) => if std::fs::metadata(personal.join(k.name(&sum)?)).is_ok_and(|m| m.len() == lockbox::length(n)) { known.insert(f.name.as_str()); }, Err(e) if stopped(&e) => return Err(e.into()), Err(_) => {} } }
    }
    let need = need(&known);
    const OTHER: &str = "This drive also holds the backup files of another PC or an earlier installation. If you no longer need them, delete them under Restore points.";
    if new > 0 && need > free { return Err(Fault(format!("{ROOM}{need} Insufficient space on the destination drive: about {} required, {} available. Reduce the selection or select another destination.{}", size(need), size(free), if other { format!(" {OTHER}") } else { String::new() }))); }
    if let Some(t) = too_big(to, &lots) { return Err(Fault(format!("{ROOM}0 {t}"))); }
    if other { left.push(OTHER.into()); }
    if blind { left.push("The list of an earlier backup is damaged. Files that only that backup had stay on the drive, but can't be restored. To free up the space, delete this backup and make a new one.".into()); }

    at(&dir, std::fs::create_dir_all(&personal))?;
    let mark = |made: Option<i64>, kinds: &Value, checked: Option<i64>| super::safe::signed(&d.key, json!({ "northstar": "backup files", "format": 1, "store": d.mark(), "computer": platform::name(), "version": crate::VERSION, "made": made, "checked": checked, "code": code.made, "name": code.name, "engine": w.door().settings.root.display().to_string(), "gpu": gpu(w.door()), "kinds": kinds })).map(|v| v.to_string());
    if was.is_null() { write_whole(&dir.join(MARK), mark(None, &json!({}), None)?.as_bytes())?; }
    write_whole(&dir.join(READ), read_me(&code).replace('\n', "\r\n").as_bytes())?;
    keys()?;
    super::swap::point("kept-begun");
    // What is about to be written is noted first: whatever happens, Northstar knows what of it is its own.
    sweep(&dir, &todo.iter().filter(|t| t.1).map(|t| t.0.name.clone()).collect())?;
    for (kind, dirname) in PLAIN {
        let base = dir.join(dirname);
        let mut l = begun(&base);
        for (f, _) in todo.iter().filter(|t| t.1 && t.0.name.starts_with(&format!("{kind}/"))) { if !l.contains(&f.name) { l.push(f.name.clone()); } }
        if !l.is_empty() { set_begun(&base, &l)?; }
    }
    w.total(new);
    let began = now();
    let copy = |f: &Want, open: bool| -> Res<Option<Line>> {
        if open { let Some(to) = plain_at(&dir, &f.name) else { return Ok(None) }; return Ok(plain(w, f, &to)?.map(|(bytes, sha256)| Line { name: f.name.clone(), bytes, ms: f.ms, sha256, seen: began, at: String::new() })); }
        let path = f.path.clone();
        Ok(sealed(w, k, &f.name, &move || Ok(Box::new(File::open(&path)?)), f.bytes, &personal)?.map(|(bytes, sha256, at)| Line { name: f.name.clone(), bytes, ms: f.ms, sha256, seen: began, at }))
    };
    let (mut now_files, mut folders, mut gone) = (stay, Vec::<String>::new(), Vec::<String>::new());
    let (mut bad, mut here): (usize, HashSet<String>) = (shut, HashSet::new());
    let mut done: HashSet<&str> = HashSet::new();
    for l in &lots {
        let name = KINDS.iter().find(|x| x.0 == l.key).map_or("", |x| x.1);
        let open = PLAIN.iter().find(|p| p.0 == l.key);
        if l.things.is_empty() && had(&kinds, l.key) { left.push(format!("{name}: nothing found on this PC. The earlier backup was kept.")); continue; }
        w.says(&format!("Backing up {}", match l.key { "gallery" => "the gallery", "code" => "Code projects", "voices" => "voices and skills", k => k }));
        for t in &l.things {
            let mut got = Vec::new();
            for f in &t.files {
                let line = if let Some(l) = same(f) { Some(l) } else { copy(f, open.is_some())? };
                // One that can't be read now keeps what was there of it.
                match line { Some(l) => got.push(l), None => { bad += 1; got.extend(old.get(&f.name).cloned()); } }
            }
            if let Some((_, dirname)) = open {
                let list = plains.entry(l.key).or_default();
                let (under, has): (_, HashSet<&str>) = (roots(l.key, &t.id), got.iter().map(|g| g.name.as_str()).collect());
                // What an engine no longer has goes; a model that was named otherwise stays.
                if l.key == "engines" { let mine = |x: &Line| under.iter().any(|u| x.name.starts_with(u.as_str())); gone.extend(list.iter().filter(|x| mine(x) && !has.contains(x.name.as_str())).map(|x| x.name.clone())); list.retain(|x| !mine(x)); } else { list.retain(|x| !has.contains(x.name.as_str())); }
                list.extend(got);
                list.sort_by(|a, b| a.name.cmp(&b.name));
                write_plain(&dir, dirname, list, k, &mut proof)?;
            } else { here.extend(roots(l.key, &t.id)); now_files.extend(got); folders.extend(t.empty.iter().cloned()); }
        }
        for (n, b) in &l.texts {
            if let Some((_, dirname)) = open {
                let Some(to) = plain_at(&dir, n) else { continue };
                write_whole(&to, b)?;
                let list = plains.entry(l.key).or_default();
                list.retain(|x| x.name != *n);
                list.push(Line { name: n.clone(), bytes: b.len() as u64, ms: 0, sha256: crate::sha256_hex(b), seen: began, at: String::new() });
                list.sort_by(|a, b| a.name.cmp(&b.name));
                write_plain(&dir, dirname, list, k, &mut proof)?;
            } else {
                let c = b.clone();
                if let Some((bytes, sha256, at)) = sealed(w, k, n, &move || Ok(Box::new(Cursor::new(c.clone()))), 0, &personal)? { now_files.push(Line { name: n.clone(), bytes, ms: 0, sha256, seen: began, at }); }
            }
        }
        if !l.names() { here.insert("gallery/".into()); }
        done.insert(l.key);
    }
    // What wasn't picked this time, or isn't here any more, stays as it is there.
    let stays = |n: &str| !here.iter().any(|h| n.starts_with(h.as_str()));
    now_files.extend(before.files.iter().filter(|l| stays(&l.name)).cloned());
    folders.extend(before.folders.iter().filter(|f| stays(&format!("{f}/"))).cloned());
    now_files.sort_by(|a, b| a.name.cmp(&b.name));
    let made = now().max(lists(&personal).first().copied().unwrap_or(0) + 1);
    let mut finish = |now_files: &[Line], plains: &HashMap<&str, Vec<Line>>| -> Res<(Value, Option<i64>)> {
        write_twice(&personal, &format!("list-{made}"), &k.seal(LIST, json!({ "format": 1, "files": now_files.iter().map(Line::write).collect::<Vec<_>>(), "folders": folders }).to_string().as_bytes())?)?;
        let good = newest(k, &personal).0.is_some_and(|s| s.files.len() == now_files.len() && s.files.iter().all(|l| l.seen == 0 || there(l)));
        if !good { return Err(Fault("the backup is not good: its list, or a file that it names, can't be read again".into())); }
        let all = || now_files.iter().chain(plains.values().flatten());
        for key in &done { let (n, bytes) = count(key, all()); kinds.insert(key.to_string(), json!({ "n": n, "bytes": bytes, "at": made })); }
        let (kinds, checked) = (Value::Object(kinds.clone()), all().map(|l| l.seen).min().filter(|s| *s > 0));
        write_whole(&dir.join(MARK), mark(Some(made), &kinds, checked)?.as_bytes())?;
        Ok((kinds, checked))
    };
    w.says("Verifying the backup");
    let (mut told, mut checked) = finish(&now_files, &plains)?;
    super::swap::point("kept-listed");
    clear(&personal, k);
    for n in gone { if let Some(p) = plain_at(&dir, &n) { let _ = std::fs::remove_file(&p); prune(&dir.join("Engines"), &p); } }
    for (_, dirname) in PLAIN { set_begun(&dir.join(dirname), &[])?; }

    // The backup is whole now. Some of the files that were there before are read again, and what is damaged is written anew.
    let since = was.get("made").and_then(Value::as_i64).map_or(0, |m| began - m);
    let mut l: Vec<&mut Line> = now_files.iter_mut().chain(plains.values_mut().flatten()).collect();
    for l in &mut l { if l.seen > began { l.seen = 0; } } // the clock was wrong
    let i = turn(&l.iter().map(|l| (l.bytes, l.seen)).collect::<Vec<_>>(), since, began, month());
    if !i.is_empty() {
        let want: HashMap<&str, (&Want, bool)> = lots.iter().flat_map(|l| l.things.iter().flat_map(|t| &t.files).map(|f| (f.name.as_str(), (f, is_plain(l.key))))).collect();
        let mut looked: HashMap<String, bool> = HashMap::new();
        w.says("Verifying earlier files");
        w.total(i.iter().filter_map(|i| l.get(*i)).map(|l| l.bytes).sum());
        for i in i {
            let Some(l) = l.get_mut(i) else { continue };
            if !l.at.is_empty() && looked.get(&l.at) == Some(&true) { l.seen = began; continue; }
            let p = if l.at.is_empty() { plain_at(&dir, &l.name) } else { files::inside(&personal, &l.at) };
            let Some(p) = p else { l.seen = 0; continue };
            let r = if l.at.is_empty() { File::open(&p).and_then(|mut f| sum_of(w, &mut f, 1)) } else { read_sealed(k, &p).and_then(|mut f| sum_of(w, &mut f, 1)) };
            match r {
                Err(e) if stopped(&e) => break, // the backup is there all the same, and these have their turn the next time
                Err(e) if !matches!(e.kind(), io::ErrorKind::InvalidData | io::ErrorKind::NotFound) && (e.kind() == io::ErrorKind::PermissionDenied || e.raw_os_error() == Some(32) || !dir.join(MARK).is_file()) => { at(&dir.join(MARK), File::open(dir.join(MARK)))?; continue; } // it is open elsewhere, or the drive is gone
                Ok(x) if x == (l.bytes, l.sha256.clone()) => l.seen = began,
                r => {
                    log::line(&format!("backup: {} is damaged on the drive{}", l.name, r.err().map(|e| format!(": {e}")).unwrap_or_default()));
                    l.seen = 0;
                    if let Some((f, open)) = want.get(l.name.as_str()) { let _ = std::fs::remove_file(&p); if let Some(new) = copy(f, *open)? { **l = new; } }
                    if l.seen == 0 { left.push(format!("{} is damaged in the backup{}", last_name(&l.name), if l.name.split_once('/').is_some_and(|(a, _)| done.contains(if a == "skills" { "voices" } else { a })) { " and no longer on this PC." } else { ". It was not selected this time, so it was not repaired." })); }
                }
            }
            if !l.at.is_empty() { looked.insert(l.at.clone(), l.seen == began); }
        }
        for (kind, dirname) in PLAIN { if let Some(l) = plains.get(kind).filter(|l| !l.is_empty()) { write_plain(&dir, dirname, l, k, &mut proof)?; } }
        (told, checked) = finish(&now_files, &plains)?;
        clear(&personal, k);
    }
    if bad > 0 { left.push(format!("{bad} {} could not be read. They are listed in the log (front-door.log).", if bad == 1 { "file" } else { "files" })); }
    Ok(Some(Wrote { dir, new, kinds: told, left, checked }))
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
/// The proof first, with the list that lies there now as well: wherever this is cut off, one of the two fits.
fn write_plain(dir: &Path, dirname: &str, l: &[Line], k: &Key, proof: &mut Map<String, Value>) -> Res<()> {
    let (base, new) = (dir.join(dirname), sums(l));
    let old = read_file(&base.join(SUMS))?.filter(|b| b != new.as_bytes() && proven(proof, dirname, b)).map(|b| crate::sha256_hex(&b));
    proof.insert(dirname.into(), std::iter::once(crate::sha256_hex(new.as_bytes())).chain(old).collect::<Vec<_>>().into());
    write_twice(&dir.join(PERSONAL), "proof", &k.seal(PROOF, Value::Object(proof.clone()).to_string().as_bytes())?)?;
    super::swap::point("kept-proof");
    write_whole(&base.join("files.json"), Value::from(l.iter().map(Line::write).collect::<Vec<_>>()).to_string().as_bytes())?;
    write_whole(&base.join(SUMS), new.as_bytes())
}
/// Older lists, and every encrypted file that none of the kept ones names. As long as one list can't be read nothing goes: nobody knows what it
/// named.
fn clear(personal: &Path, k: &Key) {
    let (l, mut used) = (lists(personal), HashSet::new());
    for (i, n) in l.iter().enumerate() { match twice(personal, &format!("list-{n}"), |b| Sealed::read(k, b)) { Some(s) => if i < LARGE { used.extend(s.files.into_iter().map(|l| l.at)); }, None => return } }
    for n in l.iter().skip(LARGE) { for d in [personal.to_path_buf(), personal.join(AGAIN)] { let _ = std::fs::remove_file(d.join(format!("list-{n}"))); } }
    super::swap::point("kept-clearing");
    for d in list(personal).unwrap_or_default() {
        let Some(n) = d.file_name().and_then(|n| n.to_str()).map(str::to_string) else { continue };
        if n.ends_with(".half") { let _ = std::fs::remove_file(&d); continue; }
        if n.len() != 2 || !std::fs::symlink_metadata(&d).is_ok_and(|m| m.is_dir()) { continue; }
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
/// Deletes the large part of a backup: only a folder with Northstar's own mark, and only what Northstar's lists name. How many files of somebody
/// else are still there: those stay, and their folders with them.
pub fn remove(dir: &Path) -> io::Result<usize> {
    if about(dir).is_none() { return Err(io::Error::other("it is not a backup that Northstar made")); }
    let gone = |p: &Path| match std::fs::remove_file(p) { Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e), _ => Ok(()) };
    let real = |p: &Path| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && !platform::is_link(&m));
    let all = |p: &Path| list(p).map_err(|e| io::Error::other(e.0));
    let name = |p: &Path| p.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
    for (kind, dirname) in PLAIN {
        let base = dir.join(dirname);
        if !real(&base) { continue; }
        let sums = read_file(&base.join(SUMS)).map_err(|e| io::Error::other(e.0))?.map(|b| read_sums(kind, &String::from_utf8_lossy(&b))).unwrap_or_default();
        for n in listed(&base).into_iter().map(|l| l.name).chain(sums.into_iter().map(|x| x.0)).chain(begun(&base)) { if let Some(p) = plain_at(dir, &n) { gone(&half(&p))?; gone(&p)?; prune(&base, &p); } }
        for p in all(&base)? { let n = name(&p); if [SUMS, "files.json", COMING].iter().any(|o| n == *o || (n.starts_with(o) && n.ends_with(".half"))) { gone(&p)?; } }
        let _ = std::fs::remove_dir(&base);
    }
    let personal = dir.join(PERSONAL);
    let sealed = |n: &str| ["list-", "proof", "northstar.key"].iter().any(|o| n.starts_with(o)) || n == "new.half";
    if real(&personal) {
        for d in all(&personal)? {
            let n = name(&d);
            if real(&d) { for f in all(&d)? { let x = name(&f); if if n == AGAIN { sealed(&x) } else { n.len() == 2 && sum_like(x.split('.').next().unwrap_or_default()) } { gone(&f)?; } } let _ = std::fs::remove_dir(&d); } else if sealed(&n) { gone(&d)?; }
        }
        let _ = std::fs::remove_dir(&personal);
    }
    let (mut n, mut todo) = (0, vec![dir.to_path_buf()]);
    while let Some(d) = todo.pop() { for p in all(&d)? { if real(&p) { todo.push(p); } else if d != dir || ![READ, MARK].contains(&name(&p).as_str()) { n += 1; } } }
    for f in [READ, MARK] { gone(&dir.join(f))?; }
    let _ = std::fs::remove_dir(dir); // something else in it: the folder stays
    Ok(n)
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
        let (s, bad) = newest(&k, &personal);
        let s = s.ok_or_else(|| Fault("its list can't be read".into()))?;
        let proof = proofs(&k, &personal);
        let mut left = Vec::new();
        if bad { left.push("One list of this backup is damaged. Files that only it named are not shown.".into()); }
        let mut entries: Vec<Entry> = s.files.into_iter().filter(|l| place_like(&l.at)).map(|l| Entry { at: Where::Sealed(personal.join(&l.at)), name: l.name, bytes: l.bytes, ms: l.ms, sha256: l.sha256 }).collect();
        for (kind, dirname) in PLAIN {
            let base = dir.join(dirname);
            let Some(b) = read_file(&base.join(SUMS))? else { continue };
            // A model is only data. A program, and what a Python program loads, is brought back only when this list is one that the sealed proof names.
            let proven = proven(&proof, dirname, &b);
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
