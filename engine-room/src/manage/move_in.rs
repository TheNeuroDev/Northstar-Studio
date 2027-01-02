//! "Import from another PC" (Settings, Transfer to another PC): first a look (what is in the file, what of it is new here), then it comes in. It only ever adds: what is here
//! stays as it is, byte for byte, and the same file taken in twice changes nothing the second time. Every single thing is whole or not
//! there at all, so a stop, a full disk or a power cut at any moment costs nothing: the next try goes on from there.
//!
//! The file can come from anywhere, so nothing in it is believed: its names (zip.rs), its settings (moving.rs, PORTABLE), its contents
//! (each has to have the SHA-256 that the file's own list says).
use super::{Ask, No, Said, kept, lockbox::{Key, Shut, Unlock, locked}, move_out::in_place, moving::{self, Disk, FORMAT, KINDS, Looked, STOPPED, Work, half, incoming, nest, note, portable, put_back, rename, room, size}, no, zip::{Reader, good, hex}};
use crate::{Door, access::Caller, data::{Data, Fault, Res, at, bring::{Came, Whole}, chats, gallery, json as text}, engines::{routes::say, spec}, fetch::routes::ENDS, files, log, models::{beside, config, done, place}};
use axum::{body::Body, http::{Request, Response}};
use http_body_util::BodyExt;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{collections::{BTreeMap, HashMap, HashSet}, io::{Read, Seek, SeekFrom}, path::{Path, PathBuf}, sync::Arc, time::{Duration, Instant}};
use tokio::io::AsyncWriteExt;

const NEWER: &str = "This file was made by a newer version of Northstar. Update Northstar on this PC, then import it again.";
const NOT_OURS: &str = "Not a Northstar export, or the file is damaged or incomplete. Copy it from the other PC again.";
const WRONG: &str = "Incorrect password.";
/// Every export has a password. A file without one was never made by a version that was released, and anybody could have read or changed it.
const PLAIN: &str = "This file is not encrypted with a password, so Northstar does not import it. Export it again on the other PC.";
/// What is read into the memory whole: a list of everything or of the gallery, one chat without its pictures, and the small ones. A file can
/// pack a thousand times as much as it is big, so more than that is not even unpacked.
const LIST: u64 = 256 << 20;
const CHAT: u64 = 128 << 20;
const SMALL: u64 = 16 << 20;
/// One chat with its pictures. The same picture can stand in it a thousand times. (The tests: less.)
const WHOLE: u64 = if cfg!(debug_assertions) { 64 << 20 } else { 512 << 20 };

pub trait Both: Read + Seek + Send {}
impl<T: Read + Seek + Send> Both for T {}
type Zip = Reader<Box<dyn Both>>;
enum Open { It(Zip, Key), Password, Not(&'static str, String) }
enum Pass<'a> { None, Word(&'a str), Key(Key) }
fn open(p: &Path, pass: Pass) -> Res<Open> {
    let mut f = at(p, std::fs::File::open(p))?;
    let shut = locked(&mut f)?;
    f.seek(SeekFrom::Start(0))?;
    if !shut { return Ok(Open::Not(PLAIN, String::new())); }
    let u = match pass { Pass::None => return Ok(Open::Password), Pass::Word(w) => Unlock::with_password(f, w), Pass::Key(k) => Unlock::with_key(f, k) };
    let u = match u { Ok(u) => u, Err(Shut::Wrong) => return Ok(Open::Not(WRONG, String::new())), Err(Shut::Newer) => return Ok(Open::Not(NEWER, String::new())), Err(Shut::Damaged) => return Ok(Open::Not(NOT_OURS, "the encrypted file is cut off or damaged".into())) };
    let key = u.key();
    let r: Box<dyn Both> = Box::new(u);
    Ok(match Reader::open(r) { Ok(z) => Open::It(z, key), Err(e) => Open::Not(NOT_OURS, e.to_string()) })
}
/// What the file says of itself, once it is known to be one of ours.
fn about(z: &mut Zip) -> Result<Value, (&'static str, String)> {
    let bad = |e: std::io::Error| (NOT_OURS, e.to_string());
    let v = z.find("about.json").map(|i| z.json(i, 1 << 20)).transpose().map_err(bad)?.unwrap_or_default();
    let Some(format) = v.get("northstar").and_then(|n| n.get("format")).and_then(Value::as_u64) else { return Err((NOT_OURS, "about.json is missing".into())) };
    if format > FORMAT { return Err((NEWER, format!("format {format}, this Northstar knows {FORMAT}"))); }
    Ok(v)
}
/// Right after it was made: does it open, and is everything in it that should be?
pub fn check(p: &Path, password: &str) -> Res<Value> {
    let mut z = match open(p, Pass::Word(password))? { Open::It(z, _) => z, Open::Not(_, e) => return Err(Fault(format!("the file that was made can't be opened again: {e}"))), Open::Password => return Err(Fault("the file that was made has a password that nobody gave".into())) };
    let v = about(&mut z).map_err(|e| Fault(format!("the file that was made can't be read again: {}", e.1)))?;
    let list = list(&mut z)?;
    if list.values().any(|f| f.at == NOWHERE) { return Err(Fault("the file that was made isn't whole".into())); }
    Ok(v)
}
/// How many values one text may hold, once it is taken apart. Each takes a hundred bytes of memory and only two in the text, so a small file could
/// fill all of it. No chat and no setting of anybody comes near.
const VALUES: usize = 1_000_000;
/// The text as a value. None: it can't be read, or there is more in it than `most`, which is counted before anything is taken apart.
fn parsed(b: &[u8], most: usize) -> Option<(Value, bool)> {
    let (mut n, mut inside, mut skip) = (0usize, false, false);
    for c in b {
        if skip { skip = false; continue; }
        match c { b'"' => inside = !inside, b'\\' if inside => skip = true, b',' | b'[' | b'{' | b':' if !inside => { n += 1; if n > most { return None; } } _ => {} }
    }
    text::read(b)
}
pub struct There { pub at: usize, pub bytes: u64, pub sha256: String }
/// Every file that was whole when it was put in, by its name.
fn list(z: &mut Zip) -> Res<HashMap<String, There>> {
    let b = z.find("manifest.json").map(|i| Reader::whole(z, i, LIST)).transpose()?.unwrap_or_default();
    // Each file in it is one thing with three values. A list of a million zeros is none of ours.
    let v = parsed(&b, 1000 + 8 * z.entries.len()).unwrap_or_default().0;
    let at: HashMap<String, usize> = z.entries.iter().enumerate().map(|(i, e)| (e.name.clone(), i)).collect();
    let l = v.get("files").and_then(Value::as_array).ok_or_else(|| Fault("its list of files is missing".into()))?;
    // One that the list names and that isn't there is found out where it is wanted. So is one that isn't as long as the list says: it has no place
    // to be read from (NOWHERE), so nothing of it is ever written. It could be a thousand times as long.
    Ok(l.iter().filter_map(|f| { let (n, bytes) = (text::text(f.get("path")), f.get("bytes")?.as_u64()?); let i = *at.get(n)?; Some((n.to_string(), There { at: if z.entries.get(i).is_some_and(|e| e.bytes == bytes) { i } else { NOWHERE }, bytes, sha256: text::text(f.get("sha256")).into() })) }).collect())
}
const NOWHERE: usize = usize::MAX;

/* ---------------- one kind after the other ---------------- */
/// What became of everything of one kind.
#[derive(Default)]
pub struct Part { pub n: u64, pub new: u64, here: u64, gone: u64, pub beside: u64, pub bytes: u64, pub left: Vec<String> }
impl Part {
    pub fn one(&mut self, c: Came, bytes: u64) { self.n += 1; match c { Came::New => self.new += 1, Came::Here => self.here += 1, Came::Gone => self.gone += 1, Came::Beside => self.beside += 1 } if matches!(c, Came::New | Came::Beside) { self.bytes += bytes; } }
    pub fn not(&mut self, why: String) { self.n += 1; if self.left.len() < 100 && !self.left.contains(&why) { self.left.push(why); } }
    pub fn json(&self, key: &str) -> Value { json!({ "key": key, "name": KINDS.iter().find(|k| k.0 == key).map(|k| k.1), "n": self.n, "new": self.new, "here": self.here, "gone": self.gone, "beside": self.beside, "bytes": self.bytes, "left": self.left }) }
}
/// Where the files come from: an export (a ZIP file), or the large part of a backup (kept.rs).
pub trait Source {
    /// The content of one, piece by piece.
    fn read(&mut self, at: usize) -> std::io::Result<Box<dyn Read + '_>>;
    fn whole(&mut self, at: usize, most: u64) -> std::io::Result<Vec<u8>>;
    fn ms(&self, at: usize) -> i64;
    /// Folders with nothing in them.
    fn folders(&self) -> Vec<String>;
}
impl Source for Zip {
    fn read(&mut self, at: usize) -> std::io::Result<Box<dyn Read + '_>> { Reader::read(self, at).map(|r| Box::new(r) as Box<dyn Read>) }
    fn whole(&mut self, at: usize, most: u64) -> std::io::Result<Vec<u8>> { Reader::whole(self, at, most) }
    fn ms(&self, at: usize) -> i64 { self.entries.get(at).map_or(0, |e| e.ms) }
    fn folders(&self) -> Vec<String> { self.entries.iter().filter_map(|e| e.name.strip_suffix('/')).map(str::to_string).collect() }
}
/// Who does the work: it says how far it is, and hears of a Stop.
pub trait Goes { fn door(&self) -> &Arc<Door>; fn says(&self, t: &str); fn step(&self, n: u64) -> std::io::Result<()>; fn total(&self, n: u64); }
impl Goes for Work { fn door(&self) -> &Arc<Door> { &self.door } fn says(&self, t: &str) { Work::says(self, t) } fn step(&self, n: u64) -> std::io::Result<()> { Work::step(self, n) } fn total(&self, n: u64) { Work::total(self, n) } }
pub struct In<'a> { pub w: &'a dyn Goes, pub d: Arc<Data>, pub root: PathBuf, pub zip: Box<dyn Source + 'a>, pub list: HashMap<String, There>, /// The names of the list, as they lie in the file.
    pub names: Vec<String>, pub really: bool, /// It comes from a backup of one's own, and the recovery code has opened it: then engines may come too.
    pub own: bool, /// The Engine folder and the kind of graphics card that the engines in it were made for.
    pub made_for: (String, String), /// The last picture stayed out because it is a drawing that could do something.
    pub lively: bool }
/// Is this very content there already?
fn same(p: &Path, t: &There) -> bool {
    if !std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() == t.bytes) { return false; }
    let Ok(mut f) = std::fs::File::open(p) else { return false };
    let (mut h, mut b) = (Sha256::new(), vec![0u8; 1 << 18]);
    loop { match f.read(&mut b) { Ok(0) => return hex(&h.finalize()) == t.sha256, Ok(n) => h.update(b.get(..n).unwrap_or_default()), Err(_) => return false } }
}
const DAMAGED: &str = "is damaged in this file";
impl In<'_> {
    /// What stands behind the name of something whose own name is taken.
    fn from(&self) -> &'static str { if self.own { "a backup" } else { "another PC" } }
    fn dashed(&self) -> &'static str { if self.own { "-from-a-backup" } else { "-from-another-PC" } }
    fn under(&self, dir: &str) -> Vec<String> { self.names.iter().filter(|n| n.starts_with(dir)).cloned().collect() }
    /// Damaged, or not there: Ok(None). Only somebody's Stop is an error.
    fn text(&mut self, name: &str, most: u64) -> Option<Vec<u8>> {
        let t = self.list.get(name)?;
        let b = self.zip.whole(t.at, most).ok()?;
        (crate::sha256_hex(&b) == t.sha256).then_some(b)
    }
    fn json(&mut self, name: &str, most: u64) -> Option<Value> { parsed(&self.text(name, most)?, VALUES).filter(|v| !v.1).map(|v| v.0) }
    /// Writes one file beside its place, holds it against the list, and gives it its name. False: it is damaged, and nothing was left behind.
    fn file(&mut self, name: &str, beside: &Path, to: &Path) -> Res<bool> {
        let Some(t) = self.list.get(name) else { return Ok(false) };
        if let Some(d) = beside.parent() { at(d, std::fs::create_dir_all(d))?; }
        let ms = self.zip.ms(t.at);
        let mut out = Disk(at(beside, std::fs::File::create(beside))?);
        let r = (|| -> Res<bool> {
            let (mut h, mut b, mut n) = (Sha256::new(), vec![0u8; 1 << 18], 0u64);
            let Ok(mut from) = self.zip.read(t.at) else { return Ok(false) };
            loop {
                let got = match from.read(&mut b) { Ok(0) => break, Ok(n) => n, Err(e) => { log::line(&format!("import: {name}: {e}")); return Ok(false); } };
                let p = b.get(..got).unwrap_or_default();
                h.update(p);
                at(beside, std::io::Write::write_all(&mut out, p))?;
                n += got as u64;
                self.w.step(got as u64)?;
            }
            if n != t.bytes || hex(&h.finalize()) != t.sha256 { return Ok(false); }
            // On the disk before it has its name: after a power cut a file with a name is a whole one.
            at(beside, out.0.sync_all())?;
            if ms > 0 { let _ = out.0.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_millis(ms.unsigned_abs())); }
            Ok(true)
        })();
        drop(out);
        if !matches!(r, Ok(true)) { let _ = std::fs::remove_file(beside); return r; }
        if beside != to { if let Some(d) = to.parent() { at(d, std::fs::create_dir_all(d))?; } at(to, rename(beside, to))?; }
        Ok(true)
    }

    fn settings(&mut self, p: &mut Part) -> Res<()> {
        if !self.list.contains_key("settings.json") { return Ok(()); }
        let Some(all) = self.json("settings.json", SMALL) else { p.not(format!("The settings list {DAMAGED}.")); return Ok(()) };
        for c in portable() {
            let Some(v) = all.get(c.file).and_then(|f| f.get(c.name)) else { continue };
            if !c.fits(v) { p.not(format!("{}: unknown value.", c.label)); continue; }
            if self.really { self.w.step(0)?; }
            c.bring(&self.root, &self.d, v, self.really, p)?;
        }
        if self.really && p.new > 0 { self.d.read_settings(false)?; }
        Ok(())
    }
    fn memory(&mut self, p: &mut Part) -> Res<()> {
        if !self.list.contains_key("memory.json") { return Ok(()); }
        let Some(l) = self.json("memory.json", SMALL).and_then(|mut v| v.get_mut("items").map(Value::take)).and_then(|v| match v { Value::Array(l) => Some(l), _ => None }) else { p.not(format!("The memory list {DAMAGED}.")); return Ok(()) };
        let (came, full) = self.d.bring_notes(&l, self.really)?;
        for (c, v) in came.iter().zip(&l) { p.one(*c, text::write(v).len() as u64); }
        if full > 0 { p.not(format!("{full} not added: Memory holds up to 200 notes. Delete some, then import the file again.")); p.n += full as u64 - 1; }
        Ok(())
    }
    fn chats(&mut self, p: &mut Part) -> Res<()> {
        for name in self.under("chats/") {
            let Some(id) = name.strip_prefix("chats/").and_then(|n| n.strip_suffix(".json")).filter(|i| chats::good_id(i)) else { continue };
            let bytes = self.list.get(&name).map_or(0, |t| t.bytes);
            self.w.step(if self.really { bytes } else { 0 })?;
            // The look only opens those that could be here already: by their number, or because they were a second chat there (bring_chat).
            if !self.really && id.len() != 26 && !self.d.has_chat(id)? { p.one(Came::New, bytes); continue; }
            let c = self.json(&name, CHAT).and_then(Whole::read).filter(|w| w.id() == id);
            let Some(mut c) = c else { p.not(format!("A chat {DAMAGED}.")); continue };
            let mut left = WHOLE.saturating_sub(bytes);
            let mut get = |n: &str| {
                left = self.list.get(n).map_or(Some(left), |t| left.checked_sub(t.bytes / 3 * 4)).ok_or_else(|| Fault("exceeds the size limit of a chat".into()))?;
                let b = self.text(n, WHOLE).ok_or_else(|| Fault(DAMAGED.into()))?;
                self.w.step(if self.really { b.len() as u64 } else { 0 })?;
                Ok(b)
            };
            let r = put_back(&mut c.chat, &mut get).and_then(|()| c.branches.iter_mut().flat_map(|b| &mut b.1).try_for_each(|m| put_back(m, &mut get)));
            if let Err(e) = r { if e.0 == STOPPED { return Err(e); } p.not(format!("A picture in the chat \"{}\" {e}, so the chat was skipped.", short(text::text(c.chat.get("title"))))); continue; }
            moving::wrote(if self.really { bytes as usize } else { 0 })?;
            p.one(self.d.bring_chat(&c, self.really)?, bytes);
        }
        for n in self.under("chats/pictures/") { p.bytes += self.list.get(&n).map_or(0, |t| t.bytes) * u64::from(p.new + p.beside > 0); }
        Ok(())
    }
    fn voices(&mut self, p: &mut Part) -> Res<()> {
        let dir = self.d.places.voices.clone();
        for name in self.under("voices/") {
            let Some(v) = name.strip_prefix("voices/").and_then(|n| n.strip_suffix(".wav")).filter(|v| (1..=40).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_alphanumeric() || b" _-".contains(&b))) else { p.not("A voice with an invalid name.".into()); continue };
            let Some(t) = self.list.get(&name) else { continue };
            // The same recording under any name.
            if crate::data::list(&dir)?.iter().any(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("wav")) && same(f, t)) { p.one(Came::Here, 0); continue; }
            let from = self.from();
            let base = v.get(..v.len().min(20)).unwrap_or_default().trim();
            let tries = std::iter::once(v.to_string()).chain((1..100).map(|k| if k == 1 { format!("{base} from {from}") } else { format!("{base} from {from} {k}") }));
            let (mut to, mut came, bytes) = (None, Came::New, t.bytes);
            for n in tries { let f = dir.join(format!("{n}.wav")); if !f.exists() { to = Some(f); break; } came = Came::Beside; }
            if let Some(to) = to.filter(|_| self.really) && !self.file(&name, &nest(&dir).join("voice"), &to)? { p.not(format!("The voice {v} {DAMAGED}.")); continue; }
            p.one(came, bytes);
        }
        Ok(())
    }
    fn gallery(&mut self, p: &mut Part) -> Res<()> {
        // Those whose files are here go into the list, also when a later one can't be written.
        let mut ready = Vec::new();
        let r = self.entries(p, &mut ready);
        self.d.bring_gallery(&ready).and(r)
    }
    fn entries(&mut self, p: &mut Part, ready: &mut Vec<Value>) -> Res<()> {
        if !self.list.contains_key("gallery/gallery.jsonl") { return Ok(()); }
        let Some(b) = self.text("gallery/gallery.jsonl", LIST) else { p.not(format!("The gallery list {DAMAGED}.")); return Ok(()) };
        let (known, mut used) = self.d.gallery_known()?;
        // An entry got another number here when its own was taken: what was made from it follows.
        let mut other: HashMap<String, String> = HashMap::new();
        for l in b.split(|c| *c == b'\n').filter(|l| !l.is_empty()) {
            let Some((mut v @ Value::Object(_), _)) = parsed(l, VALUES) else { p.not(format!("An entry of the gallery {DAMAGED}.")); continue };
            let id = gallery::id(&v);
            let mark = gallery::hash(&v);
            // The same number made at the same moment is the same thing, whatever its files are called here.
            let when = |v: &Value| (text::number(v.get("created")), v.get("kind").cloned());
            let bare = |v: &Value| { let mut o = v.as_object().cloned().unwrap_or_default(); for k in ["file", "thumb", "mesh", "files", "parent"] { o.shift_remove(k); } o };
            // One that had to take another number there may be the thing itself here.
            let one = if known.contains_key(&id) { id.as_str() } else { id.rsplit_once('-').filter(|(_, m)| m.len() == 12).map_or("", |(i, _)| i) };
            let there = known.get(one).and_then(|l| l.iter().filter(|(k, _)| if when(&v).0.is_some() { when(k) == when(&v) } else { bare(k) == bare(&v) }).map(|k| k.1).min());
            if let Some(gone) = there { p.one(if gone { Came::Gone } else { Came::Here }, 0); continue; }
            let mut came = Came::New;
            if known.contains_key(&id) || id.is_empty() {
                let new = format!("{}-{}", if id.is_empty() { "from-another-pc" } else { &id }, mark.get(..12).unwrap_or_default());
                if let Some(l) = known.get(&new) { p.one(if l.iter().all(|k| k.1) { Came::Gone } else { Came::Here }, 0); continue; }
                if let Some(o) = v.as_object_mut() { o.insert("id".into(), new.as_str().into()); }
                other.insert(id, new);
                came = Came::Beside;
            }
            if let Some(o) = v.as_object_mut() && let Some(new) = o.get("parent").and_then(Value::as_str).and_then(|p| other.get(p)).cloned() { o.insert("parent".into(), new.into()); }
            let what = short(["title", "prompt", "text", "file"].iter().map(|k| text::text(v.get(k))).find(|t| !t.is_empty()).unwrap_or_default());
            let files = gallery::files(&v);
            let names: Vec<(String, String)> = files.iter().map(|f| (f.clone(), f.replace('\\', "/"))).collect();
            if names.is_empty() || names.iter().any(|(_, n)| !fine(n) || !self.list.contains_key(&format!("gallery/files/{n}"))) { p.not(format!("\"{what}\": a file is missing or of an unsupported type.")); continue; }
            let bytes = names.iter().filter_map(|(_, n)| self.list.get(&format!("gallery/files/{n}"))).map(|t| t.bytes).sum();
            if self.really {
                let (mut to, mut whole) = (HashMap::new(), true);
                for (was, n) in names { match self.picture(&n, &mut used)? { Some(new) => { to.insert(was, new); } None => { whole = false; break; } } }
                if !whole { p.not(if std::mem::take(&mut self.lively) { format!("\"{what}\": the drawing contains links or scripts, so it was skipped.") } else { format!("\"{what}\" {DAMAGED}.") }); continue; }
                renamed(&mut v, &to);
                ready.push(v);
                if ready.len() >= 50 { self.d.bring_gallery(&std::mem::take(ready))?; }
            }
            p.one(came, bytes);
        }
        Ok(())
    }
    /// One file of the gallery into the Studio folder, under its own name when that is free. A file that is there with the very same content and
    /// that nothing here uses is what an earlier try has left: then that one it is.
    fn picture(&mut self, rel: &str, used: &mut HashSet<String>) -> Res<Option<String>> {
        let name = format!("gallery/files/{rel}");
        let base = self.d.places.pictures.clone();
        let (stem, end) = rel.rsplit_once('.').unwrap_or((rel, ""));
        for k in 1..10_000 {
            let new = if k == 1 { rel.to_string() } else { format!("{stem}-{k}.{end}") };
            if used.contains(&new.to_lowercase()) { continue; }
            let Some(to) = files::inside(&base, &new) else { return Ok(None) };
            let Some(t) = self.list.get(&name) else { return Ok(None) };
            let was = to.exists();
            if was { if !same(&to, t) { continue; } self.w.step(t.bytes)?; } else if !self.file(&name, &nest(&base).join("file"), &to)? { return Ok(None); }
            // Drawings are text, and could do something when they are opened. One that was there before is not this import's to remove.
            if new.to_lowercase().ends_with(".svg") && std::fs::read(&to).is_ok_and(|b| lively(&String::from_utf8_lossy(&b))) { if !was { let _ = std::fs::remove_file(&to); } self.lively = true; return Ok(None); }
            used.insert(new.to_lowercase());
            return Ok(Some(new));
        }
        Ok(None)
    }
    fn code(&mut self, p: &mut Part) -> Res<()> {
        let Some(dir) = self.w.door().settings.code() else { return Ok(()) };
        let mut all: BTreeMap<String, (Vec<String>, Vec<String>)> = BTreeMap::new();
        for n in self.under("code/") { if let Some((name, _)) = n.strip_prefix("code/").and_then(|r| r.split_once('/')) { all.entry(name.into()).or_default().0.push(n); } }
        for e in self.zip.folders() { if let Some(r) = e.strip_prefix("code/") { let (name, d) = r.split_once('/').unwrap_or((r, "")); all.entry(name.into()).or_default().1.push(d.into()); } }
        for (name, (l, empty)) in all {
            if name.starts_with('.') { p.not(format!("Project {name}: invalid name.")); continue; }
            let bytes = l.iter().filter_map(|n| self.list.get(n)).map(|t| t.bytes).sum();
            let rel = |n: &str| n.get("code/".len() + name.len() + 1..).unwrap_or_default().to_string();
            let mut to = None;
            // The very same project: nothing in it was changed since.
            let whole = |i: &In, at: &Path| -> Res<bool> { for n in &l { i.w.step(0)?; if !i.list.get(n).is_some_and(|t| files::inside(at, &rel(n)).is_some_and(|f| same(&f, t))) { return Ok(false); } } Ok(true) };
            // One that had to take another name there may be the project itself here.
            if let Some((n, _)) = name.split_once("-from-another-PC").or_else(|| name.split_once("-from-a-backup")) && dir.join(n).exists() && !n.is_empty() && whole(self, &dir.join(n))? { to = Some((dir.join(n), Came::Here)); }
            for k in 0..100 {
                if to.is_some() { break; }
                let new = match k { 0 => name.clone(), 1 => format!("{name}{}", self.dashed()), k => format!("{name}{}-{k}", self.dashed()) };
                let at = dir.join(&new);
                if !at.exists() { to = Some((at, if k == 0 { Came::New } else { Came::Beside })); break; }
                if whole(self, &at)? { to = Some((at, Came::Here)); }
            }
            let Some((to, came)) = to else { p.not(format!("Project {name}: too many projects with this name exist.")); continue };
            if came == Came::Here || !self.really { p.one(came, bytes); continue; }
            // It gets its name once all of it is here. Code clears folders with this beginning away at its start.
            let part = dir.join(format!("{}{name}", moving::PROJECT));
            if part.exists() { at(&part, std::fs::remove_dir_all(&part))?; }
            at(&part, std::fs::create_dir_all(&part))?;
            let r = (|| -> Res<bool> {
                for n in &l { let Some(f) = files::inside(&part, &rel(n)) else { return Ok(false) }; if !self.file(n, &f, &f)? { return Ok(false); } }
                for e in empty.iter().filter(|e| !e.is_empty()) { if let Some(f) = files::inside(&part, e) { at(&f, std::fs::create_dir_all(&f))?; } }
                at(&to, rename(&part, &to)).map(|()| true)
            })();
            if !matches!(r, Ok(true)) { let _ = std::fs::remove_dir_all(&part); }
            if r? { p.one(came, bytes); } else { p.not(format!("Project {name} {DAMAGED}, so it was skipped.")); }
        }
        Ok(())
    }
    /// Your own skills for Code: a folder each. One that was changed since stays, and the other comes beside it.
    fn skills(&mut self, p: &mut Part) -> Res<()> {
        let dir = self.root.join("config").join("skills");
        let mut all: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for n in self.under("skills/") { if let Some((name, _)) = n.strip_prefix("skills/").and_then(|r| r.split_once('/')) { all.entry(name.into()).or_default().push(n); } }
        for (name, l) in all {
            // As the gateway names them (llm-config.ps1, Test-SkillName).
            if !(1..=60).contains(&name.len()) || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b)) || name.starts_with(['_', '-']) || !self.list.contains_key(&format!("skills/{name}/SKILL.md")) { p.not(format!("Skill {name}: invalid name.")); continue; }
            let bytes = l.iter().filter_map(|n| self.list.get(n)).map(|t| t.bytes).sum();
            let rel = |n: &str| n.get("skills/".len() + name.len() + 1..).unwrap_or_default().to_string();
            let whole = |i: &In, at: &Path| l.iter().all(|n| i.list.get(n).is_some_and(|t| files::inside(at, &rel(n)).is_some_and(|f| same(&f, t))));
            let (mut to, mut came) = (dir.join(&name), Came::New);
            if to.exists() { if whole(self, &to) { p.one(Came::Here, 0); continue; } to = dir.join(format!("{}{}", name.get(..name.len().min(40)).unwrap_or_default(), self.dashed())); came = Came::Beside; }
            if to.exists() { if whole(self, &to) { p.one(Came::Here, 0); } else { p.not(format!("Skill {name}: a different version exists on this PC and was kept.")); } continue; }
            if self.really && !self.folder(&l, &rel, &moving::nest(&dir).join(&name), &to)? { p.not(format!("Skill {name} {DAMAGED}, so it was skipped.")); continue; }
            p.one(came, bytes);
        }
        Ok(())
    }
    /// A whole folder, which gets its name once all of it is here.
    fn folder(&mut self, l: &[String], rel: &dyn Fn(&str) -> String, part: &Path, to: &Path) -> Res<bool> {
        if part.exists() { at(part, std::fs::remove_dir_all(part))?; }
        at(part, std::fs::create_dir_all(part))?;
        let r = (|| -> Res<bool> { for n in l { let Some(f) = files::inside(part, &rel(n)) else { return Ok(false) }; if !self.file(n, &f, &f)? { return Ok(false); } } at(to, rename(part, to)).map(|()| true) })();
        if !matches!(r, Ok(true)) { let _ = std::fs::remove_dir_all(part); }
        r
    }
    /// Models that lie in a folder of their engine: each file that isn't here yet.
    fn sets(&mut self, p: &mut Part) -> Res<()> {
        for (kind, label) in kept::SETS {
            let (Some(base), l) = (kept::set_folder(&self.root, kind), self.under(&format!("models/{kind}/"))) else { continue };
            if l.is_empty() { continue; }
            let (mut bytes, mut other, mut bad) = (0, 0, false);
            for n in l {
                let (Some(to), Some(t)) = (files::inside(&base, n.get("models/".len() + kind.len() + 1..).unwrap_or_default()), self.list.get(&n).map(|t| t.bytes)) else { bad = true; continue };
                if let Ok(m) = std::fs::metadata(&to) { other += usize::from(m.len() != t); continue; }
                bytes += t;
                if self.really && !self.file(&n, &moving::half(&to), &to)? { bad = true; }
            }
            if bad { p.not(format!("{label}: a file {DAMAGED}.")); continue; }
            if other > 0 { p.left.push(format!("{label}: {other} files differ on this PC and were kept.")); }
            p.one(if bytes > 0 { Came::New } else { Came::Here }, bytes);
        }
        Ok(())
    }
    /// Engines: only from a backup of one's own, only where the feature isn't installed, and only where they can run.
    fn engines(&mut self, p: &mut Part) -> Res<()> {
        if !self.own { return Ok(()); }
        let mark = self.made_for.clone();
        for e in &kept::ENGINES {
            // The build for this PC's card. What has only one build takes all its folders.
            let build = self.w.door().engines.as_ref().map_or("", |x| x.card.vendor.folder());
            let dirs: Vec<&str> = if e.moves { e.dirs.iter().copied().filter(|d| d.ends_with("-vulkan") != build.is_empty()).collect() } else { e.dirs.to_vec() };
            let any = e.dirs.iter().any(|d| !self.under(&format!("engines/{d}/")).is_empty());
            let l: Vec<(String, Vec<String>)> = dirs.iter().map(|d| (d.to_string(), self.under(&format!("engines/{d}/")))).filter(|x| !x.1.is_empty()).collect();
            if !any { continue; }
            let name = e.name();
            if kept::installed(&self.root, e, build) { if e.key != "tools" { p.one(Came::Here, 0); } continue; }
            if l.is_empty() { p.not(format!("{name}: built for another GPU type. Install it in Features.")); continue; }
            if !e.moves && (mark.0 != self.root.display().to_string() || mark.1 != kept::gpu(self.w.door())) { if e.key != "tools" { p.not(format!("{name}: built for another PC or folder. Install it in Features.")); } continue; }
            let bytes = l.iter().flat_map(|x| &x.1).filter_map(|n| self.list.get(n)).map(|t| t.bytes).sum();
            if self.really {
                let mut whole = true;
                for (d, names) in &l {
                    let to = self.root.join(d);
                    if e.key == "tools" && to.exists() { continue; }
                    let part = kept::coming(&to);
                    if part.exists() { at(&part, std::fs::remove_dir_all(&part))?; }
                    for n in names { let Some(f) = files::inside(&part, n.get("engines/".len() + d.len() + 1..).unwrap_or_default()) else { whole = false; break }; if !self.file(n, &f, &f)? { whole = false; break; } crate::platform::runnable(&f); }
                    if !whole { break; }
                }
                // All of its folders are here before the first gets its name: half an engine would look installed.
                if whole { for (d, _) in &l { let to = self.root.join(d); if e.key != "tools" || !to.exists() { kept::place(&kept::coming(&to), &to)?; } } }
                for (d, _) in &l { let _ = std::fs::remove_dir_all(kept::coming(&self.root.join(d))); }
                if !whole { p.not(format!("{name} {DAMAGED}. Install it in Features.")); continue; }
            }
            if e.key == "tools" { p.bytes += bytes; } else { p.one(Came::New, bytes); }
        }
        Ok(())
    }
    fn models(&mut self, p: &mut Part) -> Res<()> {
        if self.own { self.sets(p)?; }
        for name in self.under("models/") {
            if name == "models/image-settings.json" || (self.own && kept::SETS.iter().any(|(k, _)| name.starts_with(&format!("models/{k}/")))) { continue; }
            let Some((kind, rel)) = name.strip_prefix("models/").and_then(|r| r.split_once('/')).map(|(k, r)| (k.to_string(), r.to_string())) else { continue };
            let (Some(to), true) = (place(&self.root, &kind, &rel).filter(|_| matches!(kind.as_str(), "llm" | "image")), ENDS.iter().any(|e| rel.to_ascii_lowercase().ends_with(&format!(".{e}")))) else { p.not(format!("{rel}: not a model file.")); continue };
            let bytes = self.list.get(&name).map_or(0, |t| t.bytes);
            if beside(&to, "part").exists() { p.not(format!("{rel}: currently downloading on this PC.")); continue; }
            if let Ok(m) = std::fs::metadata(&to) { if m.len() == bytes { p.one(Came::Here, 0); } else { p.not(format!("{rel}: a different model with this name exists on this PC and was kept.")); } continue; }
            if self.really {
                if !self.file(&name, &beside(&to, "upload"), &to)? { p.not(format!("{rel} {DAMAGED}.")); continue; }
                at(&to, std::fs::File::create(done(&to)))?;
            }
            p.one(Came::New, bytes);
        }
        if self.really && p.new > 0 { self.w.door().shelf.changed(); self.pictures_setup()?; }
        Ok(())
    }
    /// How Studio uses its picture models: only where nothing is set up yet, and only when every file it names is here.
    fn pictures_setup(&mut self) -> Res<()> {
        let Some(Value::Object(m)) = self.json("models/image-settings.json", SMALL) else { return Ok(()) };
        if spec::settings(&self.root, "models.json").is_ok_and(|n| n.is_some_and(|n| ["profiles", "preload"].iter().any(|k| n.get(*k).and_then(Value::as_object).is_some_and(|o| !o.is_empty())))) { return Ok(()); }
        let named = |v: Option<&Value>| v.and_then(Value::as_object).is_some_and(|o| o.values().filter_map(Value::as_str).all(|f| place(&self.root, "image", f).is_some_and(|p| p.is_file())));
        let mut o = Map::new();
        for (k, v) in m.into_iter().filter(|(_, v)| in_place(v)) { match (k.as_str(), v) {
            ("profiles", Value::Object(l)) => { let l: Map<String, Value> = l.into_iter().filter(|(_, p)| named(p.get("models"))).collect(); if !l.is_empty() { o.insert(k, l.into()); } }
            ("preload", v) if named(Some(&v)) => { o.insert(k, v); }
            ("ui", v @ Value::Object(_)) => { o.insert(k, v); }
            _ => {}
        } }
        if !o.contains_key("profiles") && !o.contains_key("preload") { return Ok(()); }
        // What was chosen for Studio's page on this PC stays.
        config::change(&self.root, "models.json", |n| { if n.get("ui").and_then(Value::as_object).is_some_and(|u| !u.is_empty()) { o.remove("ui"); } n.extend(o); Ok(()) }).map_err(Fault)
    }
}
fn short(t: &str) -> String { let s: String = t.chars().filter(|c| !c.is_control()).take(60).collect(); if t.chars().count() > 60 { format!("{s}\u{2026}") } else { s } }
/// A place in the Studio folder, and a kind of file that Northstar makes. A page or a script would run as Northstar's own when it is opened.
fn fine(rel: &str) -> bool { good(rel) && !rel.to_lowercase().starts_with(".trash") && !["html", "htm", "xhtml", "xht", "xml", "js", "mjs", "css", "svgz", "exe", "dll", "bat", "cmd", "ps1", "vbs", "lnk", "msi", "scr", "jsonl"].contains(&rel.rsplit('.').next().unwrap_or_default().to_lowercase().as_str()) && rel.rsplit('/').next().is_some_and(|n| n.contains('.')) }
/// A drawing with more than lines in it.
fn lively(svg: &str) -> bool { regex_lite::Regex::new(r#"(?i)<\s*(script|foreignobject|iframe|embed|object|use|image|a\b|animate|set\b)|\son\w+\s*=|javascript:|<!entity|<\?xml-stylesheet|@import"#).map_or(true, |r| r.is_match(svg)) }
fn renamed(v: &mut Value, to: &HashMap<String, String>) {
    let new = |x: &mut Value| if let Some(n) = x.as_str().and_then(|f| to.get(f)) { *x = n.as_str().into(); };
    for k in ["file", "thumb", "mesh"] { if let Some(x) = v.get_mut(k) { new(x); } }
    for x in v.get_mut("files").and_then(Value::as_object_mut).into_iter().flat_map(Map::values_mut) { new(x); }
}

/* ---------------- the look, and taking it in ---------------- */
pub type Parts = Vec<(&'static str, Part)>;
/// What is worth most and smallest comes first. What was already done when something goes wrong is told too.
pub fn all(i: &mut In, skip: &HashSet<String>, parts: &mut Parts) -> Res<()> {
    type One<'a> = (&'static str, &'static str, fn(&mut In<'a>, &mut Part) -> Res<()>);
    fn each<'a>() -> [One<'a>; 9] { [("settings", "settings", In::settings), ("memory", "memory notes", In::memory), ("chats", "chats", In::chats), ("voices", "voices", In::voices), ("skills", "skills", In::skills), ("gallery", "gallery", In::gallery), ("code", "projects", In::code), ("models", "models", In::models), ("engines", "engines", In::engines)] }
    for (k, name, f) in each() {
        if skip.contains(k) { continue; }
        i.w.says(&if i.really { format!("{} {name}", if i.own { "Restoring" } else { "Importing" }) } else { format!("Reading {name}") });
        let mut p = Part::default();
        let r = f(i, &mut p);
        parts.push((k, p));
        r?;
    }
    Ok(())
}
pub fn told(parts: &Parts) -> Vec<Value> { KINDS.iter().filter_map(|(k, _)| parts.iter().find(|p| p.0 == *k)).filter(|p| p.1.n > 0).map(|(k, p)| p.json(k)).collect() }
fn prepare<'a>(w: &'a Work, l: &Looked, really: bool) -> Result<(In<'a>, Value), Value> {
    let not = |t: &str, more: String| json!({ "do": "in", "state": "failed", "name": l.name, "error": t, "details": more });
    let fault = |e: Fault| w.failed(&e, "The file could not be read.", "No data was changed.");
    if l.changed() { return Err(not("The file has changed since it was opened. Select it again.", String::new())); }
    let pass = l.key.clone().map_or(Pass::None, Pass::Key);
    let mut zip = match open(&l.file, pass).map_err(fault)? { Open::It(z, _) => z, Open::Not(t, more) => return Err(not(t, more)), Open::Password => return Err(json!({ "do": "in", "state": "password", "name": l.name })) };
    let v = about(&mut zip).map_err(|(t, more)| not(t, more))?;
    let list = list(&mut zip).map_err(|e| not(NOT_OURS, e.0))?;
    let names = zip.entries.iter().filter(|e| list.contains_key(&e.name)).map(|e| e.name.clone()).collect();
    let d = w.door.data.clone().ok_or_else(|| not("The data store is unavailable.", String::new()))?;
    Ok((In { w, d, root: w.door.settings.root.clone(), zip: Box::new(zip), list, names, really, own: false, made_for: Default::default(), lively: false }, v))
}
/// Which disk gets how much, and what is missing there.
pub fn short_of(i: &In, parts: &Parts) -> Option<String> {
    let door = i.w.door();
    let mut disks: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    for (k, p) in parts {
        let at = match *k { "gallery" => i.d.places.pictures.clone(), "code" => door.settings.code().unwrap_or_default(), "models" | "voices" | "engines" | "skills" => i.root.clone(), _ => i.d.places.data.clone() };
        // A chat lies in the store and in its old file.
        let (disk, free) = room(&at);
        let d = disks.entry(disk).or_insert((0, free));
        d.0 += p.bytes * if *k == "chats" { 3 } else { 1 };
    }
    disks.into_iter().find(|(_, (need, free))| *need > 0 && need > free).map(|(_, (need, free))| format!("Insufficient disk space on this PC: about {} required, {} available. Free up space, or exclude the models or projects.", size(need), size(free)))
}
fn looking(w: &Work, l: &Looked) -> Value {
    let (mut i, about) = match prepare(w, l, false) { Ok(x) => x, Err(v) => return v };
    let mut parts = Vec::new();
    if let Err(e) = i.d.take_new().and_then(|_| all(&mut i, &HashSet::new(), &mut parts)) { return w.failed(&e, "The file could not be read.", "No data was changed."); }
    let n = about.get("northstar").cloned().unwrap_or_default();
    json!({ "do": "in", "state": "looked", "name": l.name, "bytes": std::fs::metadata(&l.file).map_or(0, |m| m.len()), "made": n.get("made"), "version": n.get("version"), "parts": told(&parts), "short": short_of(&i, &parts), "left": about.get("left out") })
}
/// Looks at a file that is on this computer, or tries a password on the one that was brought here.
pub async fn look(door: &Arc<Door>, ask: &Ask<'_>, here: bool) -> Said {
    let (path, word) = (ask.text("path").trim().trim_matches('"').to_string(), ask.text("password").to_string());
    let l = if path.is_empty() { door.manage.moving.looked.lock().ok().and_then(|l| l.clone()).ok_or_else(|| no(404, "Select the file again."))? } else {
        if !here { return Err(no(403, "A file path can be entered only on the PC that runs Northstar. Select the file instead.")); }
        let p = PathBuf::from(&path);
        if !p.is_absolute() || !tokio::fs::metadata(&p).await.is_ok_and(|m| m.is_file()) { return Err(no(404, "File not found. Enter the full path, including the drive, for example D:\\.")); }
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        Looked::new(p, name, false)
    };
    let w = Work::begin(door, "in", "Opening the file")?;
    let (tx, rx) = tokio::sync::oneshot::channel();
    tokio::task::spawn_blocking(move || {
        let mut l = l;
        // The password is tried before the answer: a slip in it is told right at the field.
        if !word.is_empty() {
            match open(&l.file, Pass::Word(&word)) {
                Ok(Open::Not(WRONG, _)) => { w.end(json!({ "do": "in", "state": "password", "name": l.name })); let _ = tx.send(Err(no(403, WRONG))); return; }
                Ok(Open::It(_, k)) => l.key = Some(k),
                // The password is right, and what it opened is damaged or something else: asked for a password again, nobody would find that out.
                Ok(Open::Not(t, more)) => { let _ = tx.send(Ok(json!({ "ok": true }))); w.end(json!({ "do": "in", "state": "failed", "name": l.name, "error": t, "details": more })); return; }
                Ok(Open::Password) => {} // told by the look itself
                Err(e) => { let _ = tx.send(Ok(json!({ "ok": true }))); w.end(w.failed(&e, "The file could not be read.", "No data was changed.")); return; }
            }
        }
        if let Ok(mut n) = w.door.manage.moving.looked.lock() && let Some(was) = n.replace(l.clone()) && was.ours && was.file != l.file { let _ = std::fs::remove_file(was.file); }
        let _ = tx.send(Ok(json!({ "ok": true })));
        w.end(looking(&w, &l));
    });
    rx.await.unwrap_or_else(|_| Err(no(500, "The file could not be opened.")))
}
pub fn start(door: &Arc<Door>, ask: &Ask) -> Result<(), No> {
    let l = door.manage.moving.looked.lock().ok().and_then(|l| l.clone()).ok_or_else(|| no(404, "Select the file again."))?;
    let skip: HashSet<String> = ask.body.get("skip").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
    let w = Work::begin(door, "in", "Opening the file")?;
    let rt = tokio::runtime::Handle::current();
    tokio::task::spawn_blocking(move || {
        let v = take(&w, &l, &skip);
        let door = w.door.clone();
        if v.get("state") == Some(&json!("done")) { moving::forget(&door); }
        // The old gateway reads its settings and models again, and gives the notes to Code.
        rt.spawn(async move { crate::gateway::rules_again(&door); door.tell("/gw/inside/models", &json!({})).await; });
        w.end(v);
    });
    Ok(())
}
fn take(w: &Work, l: &Looked, skip: &HashSet<String>) -> Value {
    const KEPT: &str = "Items imported so far are complete. Existing data is unchanged.";
    let (mut i, _) = match prepare(w, l, false) { Ok(x) => x, Err(v) => return v };
    let (mut plan, mut parts) = (Vec::new(), Vec::new());
    let r = (|| -> Res<Option<String>> {
        i.d.take_new()?;
        all(&mut i, skip, &mut plan)?;
        if let Some(t) = short_of(&i, &plan) { return Ok(Some(t)); }
        let new = plan.iter().map(|p| p.1.new + p.1.beside).sum::<u64>();
        w.total(plan.iter().map(|p| p.1.bytes).sum());
        if new > 0 {
            let _ = note(&i.root, "going", json!({ "do": "in", "file": l.file.display().to_string(), "name": l.name, "ours": l.ours }));
            w.says("Backing up the current data");
            i.d.back_up_now()?;
        }
        i.really = true;
        all(&mut i, skip, &mut parts)?;
        Ok(None)
    })();
    moving::clear(&w.door);
    log::line(&format!("import of {}: {}", l.name, told(&parts).iter().map(|p| format!("{} {} new", p.get("key").and_then(Value::as_str).unwrap_or_default(), p.get("new").unwrap_or(&Value::Null))).collect::<Vec<_>>().join(", ")));
    let mut v = match r {
        Ok(None) => json!({ "do": "in", "state": "done" }),
        Ok(Some(t)) => json!({ "do": "in", "state": "failed", "error": t }),
        Err(e) => w.failed(&e, "The import failed.", KEPT),
    };
    if let Some(o) = v.as_object_mut() { o.insert("name".into(), l.name.as_str().into()); o.insert("parts".into(), told(&parts).into()); }
    v
}

/* ---------------- a file from a page ---------------- */
/// The file as it comes, straight to the disk: it can be many gigabytes. Then the look at it begins by itself.
pub async fn upload(door: &Arc<Door>, who: &Caller, req: Request<Body>) -> Response<Body> {
    if !super::own(door, who) { return files::problem(403, "Only the owner of this PC can do that."); }
    let (head, mut body) = req.into_parts();
    let q = head.uri.query().unwrap_or_default();
    let name = q.split('&').find_map(|p| p.strip_prefix("name=")).and_then(|v| files::decode(&v.replace('+', " "))).map(|n| crate::fetch::routes::safe_name(&n)).filter(|n| !n.is_empty()).unwrap_or_else(|| "your file".into());
    let says: u64 = head.headers.get("content-length").and_then(|v| v.to_str().ok()?.parse().ok()).unwrap_or(0);
    let r = match Work::begin(door, "in", "Transferring the file") {
        Err(e) => Err((e, None)),
        Ok(w) => { w.total(says); bring(&w, &mut body, &name, says).await.map_err(|e| (e, Some(w))) }
    };
    match r {
        Ok(()) => say(200, &json!({ "ok": true })),
        Err(((c, t), w)) => {
            if let Some(w) = w { w.end(if t == STOPPED { json!({ "do": "in", "state": "stopped", "text": "Stopped. No data was changed." }) } else { json!({ "do": "in", "state": "failed", "name": name, "error": t }) }); }
            // The rest is still on its way. Unread, it would break the connection before the page has the reason.
            tokio::spawn(async move { while let Ok(Some(Ok(_))) = tokio::time::timeout(quiet(), body.frame()).await {} });
            files::problem(c, &t)
        }
    }
}
/// So long may an upload send nothing: a phone that loses its network says nothing about it, and this PC would stay awake for it.
fn quiet() -> Duration { Duration::from_secs(moving::told("NORTHSTAR_TEST_QUIET").unwrap_or(60)) }
/// The next piece of an upload. Stop is heard also while nothing comes.
async fn next(w: &Work, body: &mut Body) -> std::io::Result<Option<Result<hyper::body::Frame<axum::body::Bytes>, axum::Error>>> {
    let since = Instant::now();
    loop {
        if let Ok(b) = tokio::time::timeout(Duration::from_millis(300), body.frame()).await { return Ok(b); }
        w.step(0)?;
        if since.elapsed() > quiet() { return Ok(Some(Err(axum::Error::new(std::io::Error::other("nothing came any more"))))); }
    }
}
async fn bring(w: &Arc<Work>, body: &mut Body, name: &str, says: u64) -> Result<(), No> {
    let e = |e: std::io::Error| { let f = Fault(e.to_string()); if crate::data::disk_is_full(&f) { no(507, "Insufficient disk space on this PC for this file.") } else if f.0 == STOPPED { no(409, STOPPED) } else { log::line(&format!("import: {e}")); no(500, "The file could not be saved on this PC.") } };
    let root = w.door.settings.root.clone();
    let dir = incoming(&root);
    let (_, free) = room(&dir);
    if says > free { return Err(no(507, format!("Insufficient disk space on this PC: the file is {}, {} available. Connect a drive that holds the file, and enter its path instead.", size(says), size(free)))); }
    tokio::fs::create_dir_all(&dir).await.map_err(e)?;
    let to = dir.join(format!("{}.northstar", crate::data::now()));
    let part = half(&to);
    let r = async {
        let mut f = tokio::io::BufWriter::with_capacity(4 << 20, tokio::fs::File::create(&part).await.map_err(e)?);
        let mut n = 0u64;
        while let Some(b) = next(w, body).await.map_err(e)? {
            let Ok(b) = b.map_err(|_| no(400, "Connection lost during the transfer. Select the file again."))?.into_data() else { continue };
            n += b.len() as u64;
            if n > free { return Err(no(507, "Insufficient disk space on this PC for this file.")); }
            moving::wrote(b.len()).map_err(e)?;
            f.write_all(&b).await.map_err(e)?;
            w.step(b.len() as u64).map_err(e)?;
        }
        if n == 0 || (says > 0 && n != says) { return Err(no(400, "Connection lost during the transfer. Select the file again.")); }
        f.flush().await.map_err(e)?;
        f.get_ref().sync_all().await.map_err(e)?;
        drop(f);
        tokio::fs::rename(&part, &to).await.map_err(e)
    }.await;
    if let Err(e) = r { let _ = tokio::fs::remove_file(&part).await; return Err(e); }
    let l = Looked::new(to, name.into(), true);
    let w = w.clone();
    tokio::task::spawn_blocking(move || {
        if let Ok(mut n) = w.door.manage.moving.looked.lock() && let Some(was) = n.replace(l.clone()) && was.ours { let _ = std::fs::remove_file(was.file); }
        w.total(0);
        w.end(looking(&w, &l));
    });
    Ok(())
}
#[cfg(test)]
#[path = "move_in_test.rs"]
mod tests;
