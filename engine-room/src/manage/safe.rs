//! "Safety copy and recovery code": how the store is locked on this computer, the code for paper that opens a copy anywhere, the copy
//! itself, and bringing back from one. The copy and the look into one: data\safe.rs.
//!
//!   GET  safe           { here, open, ways, notices, recovery, holds, last, job }       POST safe/code      a new recovery code, shown this once
//!   GET  safe/places    { places, need, copies }: the other drives, and what is there    POST safe/confirm   { code }: typed back from the paper
//!   POST safe/place     { path }: the same for a folder that somebody types              POST safe/copy      { to }
//!   POST safe/look      { path, code }: what is in a copy, and what of it is new here     POST safe/back      adds what is missing here
//!   POST safe/drop      { path }: deletes one copy                                       POST safe/stop, safe/close
//!
//! All of it but how it stands is only for whoever sits at this computer. The code is in one answer and nowhere else: no log, no file, no
//! error and no news has it. A copy is always a new folder: it is written as "<name>.half" and gets its name when it was opened again and is
//! whole, so whatever has the name of a copy is one. Engine\manage\safe.json knows the last good one, and the one that is being written.
use super::{Ask, No, Said, here, move_in::Part, moving::{self, half, portable, rename, size}, no, own, swap::point};
use crate::{Door, data::{Data, Fault, Res, at, bring::Came, chats::write_whole, disk_is_full, gallery, json as text, key, list, now, read_file, safe::{Holds, NEWER, store_in}}, files, log, platform};
use serde_json::{Map, Value, json};
use std::{io, path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU64, Ordering::SeqCst}}, time::{Duration, Instant}};

pub const NAME: &str = "Northstar safety copy";
const MARK: &str = "northstar-safety-copy.json";
const READ: &str = "READ ME.txt";
const STOPPED: &str = moving::STOPPED;
/// So much stays free on the drive that the copy goes to.
const LEFT: u64 = 20 << 20;
/// A copy that was opened with its code is closed again after an hour that nobody did anything with it.
const OPEN: Duration = Duration::from_secs(3600);

#[derive(Default)]
pub struct Safe {
    job: Mutex<Option<Arc<Work>>>,
    /// How it stands, or how the last one ended until the page has closed it.
    now: Mutex<Value>,
    looked: Mutex<Option<Arc<Looked>>>,
    /// Asking the security chip takes a moment, and nothing about it changes from one minute to the next.
    ways: Mutex<Option<(Instant, Value)>>,
}
struct Looked { dir: PathBuf, them: Data }

/* ---------------- one at a time ---------------- */
struct Work { door: Arc<Door>, what: &'static str, stop: AtomicBool, done: AtomicU64, total: AtomicU64, said: Mutex<(String, Instant)>, _awake: Option<platform::Awake> }
impl Work {
    fn begin(door: &Arc<Door>, what: &'static str, says: &str) -> Result<Arc<Work>, No> {
        let mut j = door.manage.safe.job.lock().map_err(|_| no(500, "Northstar could not do that. Start it again."))?;
        if let Some(j) = &*j { return Err(no(409, match j.what { "copy" => "A safety copy is being made. Wait until it is done, or stop it.", _ => "A safety copy is being read. Wait until that is done, or stop it." })); }
        let w = Arc::new(Work { door: door.clone(), what, stop: AtomicBool::new(false), done: AtomicU64::new(0), total: AtomicU64::new(0), said: Mutex::new((says.into(), Instant::now())), _awake: platform::Awake::new("Northstar is making a safety copy") });
        *j = Some(w.clone());
        drop(j);
        w.tell();
        Ok(w)
    }
    fn tell(&self) {
        let t = self.said.lock().map(|mut s| { s.1 = Instant::now(); s.0.clone() }).unwrap_or_default();
        tell(&self.door, json!({ "do": self.what, "state": "running", "text": t, "done": self.done.load(SeqCst), "total": self.total.load(SeqCst) }));
    }
    fn says(&self, t: &str) { if let Ok(mut s) = self.said.lock() { s.0 = t.into(); } self.tell(); }
    fn step(&self, n: u64) -> io::Result<()> {
        if self.stop.load(SeqCst) { return Err(io::Error::other(STOPPED)); }
        self.done.fetch_add(n, SeqCst);
        if self.said.lock().is_ok_and(|s| s.1.elapsed() > Duration::from_millis(400)) { self.tell(); }
        Ok(())
    }
    /// It is over. The last word stays until the page closes it.
    fn end(&self, v: Value) { if let Ok(mut j) = self.door.manage.safe.job.lock() { *j = None; } tell(&self.door, v); }
    fn failed(&self, e: &Fault, what: &str, kept: &str, full: &str) -> Value {
        if e.0 == STOPPED { return json!({ "do": self.what, "state": "stopped", "text": format!("Stopped. {kept}") }); }
        log::line(&format!("safety copy, {}: {e}", self.what));
        json!({ "do": self.what, "state": "failed", "error": format!("{} {kept}", if disk_is_full(e) { full } else { what }), "details": e.0 })
    }
}
/// Every open page hears that something goes on. What and where only the owner's page may ask for.
fn tell(door: &Door, v: Value) {
    let keys: &[&str] = if v.get("state") == Some(&json!("running")) { &["do", "state", "text", "done", "total"] } else { &["do", "state"] };
    let news = if v.is_null() { Value::Null } else { Value::Object(keys.iter().filter_map(|k| Some((k.to_string(), v.get(*k)?.clone()))).collect()) };
    if let Ok(mut n) = door.manage.safe.now.lock() { *n = v; }
    door.manage.works(&door.live, "safe", news);
}
fn paper(root: &Path) -> PathBuf { root.join("manage").join("safe.json") }
fn noted(root: &Path) -> Map<String, Value> { read_file(&paper(root)).ok().flatten().and_then(|b| text::read(&b)).and_then(|v| match v.0 { Value::Object(o) => Some(o), _ => None }).unwrap_or_default() }
fn note(root: &Path, k: &str, v: Value) -> Res<()> {
    let mut o = noted(root);
    if v.is_null() { o.remove(k); } else { o.insert(k.into(), v); }
    write_whole(&paper(root), text::write(&Value::Object(o)).as_bytes())
}
/// Once at a start: what was cut off. Half a copy goes, and one that got its name in the last moment counts.
pub fn tidy(door: &Door) {
    let root = &door.settings.root;
    if let Some(d) = &door.data { d.look_over(); }
    let Some(to) = noted(root).get("going").map(|g| PathBuf::from(text::text(Some(g)))) else { return };
    let whole = to.is_dir().then(|| about(&to)).flatten();
    if let Some(v) = &whole { let _ = note(root, "last", last_of(&to, v)); }
    // The drive isn't there now: the next copy that goes there clears it away.
    let _ = remove(&half(&to));
    let _ = note(root, "going", Value::Null);
    if whole.is_none() { tell(door, json!({ "do": "copy", "state": "failed", "error": "Northstar was closed while it made the safety copy. Your data is as it was. Make the copy again." })); }
}

/* ---------------- copies on a drive ---------------- */
/// What a copy says of itself. None: that folder isn't one, or isn't whole. Links are never followed: they can lead anywhere.
fn about(dir: &Path) -> Option<Value> {
    let real = |p: &Path, is: fn(&std::fs::Metadata) -> bool| std::fs::symlink_metadata(p).is_ok_and(|m| is(&m) && !platform::is_link(&m));
    if !dir.file_name()?.to_str()?.starts_with(NAME) || !real(dir, std::fs::Metadata::is_dir) || !real(&dir.join(MARK), |m| m.is_file() && m.len() < 1 << 16) { return None; }
    text::read(&std::fs::read(dir.join(MARK)).ok()?).map(|v| v.0).filter(|v| text::text(v.get("northstar")) == "safety copy")
}
fn whole(dir: &Path) -> Option<Value> { about(dir).filter(|v| v.get("made").and_then(Value::as_i64).is_some() && dir.extension().is_none_or(|e| e != "half")) }
fn last_of(dir: &Path, v: &Value) -> Value { json!({ "path": dir.display().to_string(), "place": place_name(dir), "at": v.get("made"), "code": v.get("code"), "bytes": v.get("bytes"), "chats": v.get("chats") }) }
/// Deletes a copy, or half of one: only a folder with Northstar's own marker in it, and nothing that somebody has put beside it.
fn remove(dir: &Path) -> Result<(), No> {
    if about(dir).is_none() { return Err(no(404, "That is not a safety copy that Northstar made, so it stays.")); }
    let ours = ["Data", READ, MARK];
    if list(dir).map_err(|e| no(409, format!("That folder can't be read right now. {e}")))?.iter().any(|p| !p.file_name().is_some_and(|n| ours.iter().any(|o| n == *o))) { return Err(no(409, "There are other files in that folder. Move them out first, then it can be deleted.")); }
    let not = |e: io::Error| no(409, format!("It can't be deleted right now. Is something in it open? {e}"));
    // From here on it is no whole copy any more, however far this comes.
    let away = if dir.extension().is_some_and(|e| e == "half") { dir.to_path_buf() } else { let h = half(dir); rename(dir, &h).map_err(not)?; h };
    if away.join("Data").exists() { std::fs::remove_dir_all(away.join("Data")).map_err(not)?; }
    for f in [READ, MARK] { match std::fs::remove_file(away.join(f)) { Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(not(e)), _ => {} } }
    std::fs::remove_dir(&away).map_err(not)
}
/// "E:", a share in the network, or the folder where the drive hangs.
fn place_name(p: &Path) -> String {
    let t = p.display().to_string();
    match t.as_bytes() { [d, b':', ..] if d.is_ascii_alphabetic() => t.get(..2).unwrap_or_default().to_uppercase(), _ => p.parent().unwrap_or(p).display().to_string() }
}
/// The other drives. The tests bring their own: a name and a folder in each line.
fn drives() -> Vec<platform::Drive> {
    if cfg!(debug_assertions) && let Ok(t) = std::env::var("NORTHSTAR_TEST_DRIVES") { return t.lines().filter_map(|l| l.split_once('=')).filter_map(|(n, p)| { let (_, free, total) = platform::disk(Path::new(p))?; Some(platform::Drive { path: p.into(), name: n.into(), free, total }) }).collect(); }
    platform::drives()
}
/// Do both lie on the same disk? Two letters can be two parts of one. None: the system can't tell.
fn same_disk(a: &Path, b: &Path) -> Option<bool> {
    if cfg!(debug_assertions) && let Ok(t) = std::env::var("NORTHSTAR_TEST_DRIVES") { return Some(!t.lines().filter_map(|l| l.split_once('=')).any(|(_, p)| a.starts_with(p) != b.starts_with(p))); }
    let (x, y) = (platform::pieces(a), platform::pieces(b));
    if x.is_empty() || y.is_empty() { None } else { Some(x.iter().any(|p| y.contains(p))) }
}
fn free(p: &Path) -> u64 { moving::told("NORTHSTAR_TEST_FREE").unwrap_or_else(|| platform::space(p).map_or(0, |d| d.1)).saturating_sub(LEFT) }
fn copies(d: &Data, dir: &Path) -> Vec<Value> {
    let mine = d.mark();
    let mut l: Vec<Value> = list(dir).unwrap_or_default().iter().filter_map(|p| {
        let v = whole(p)?;
        Some(json!({ "path": p.display().to_string(), "name": p.file_name()?.to_str()?, "made": v.get("made"), "bytes": v.get("bytes"), "chats": v.get("chats"), "computer": v.get("computer"), "code": v.get("code"), "ours": text::text(v.get("store")) == mine }))
    }).collect();
    l.sort_by_key(|v| std::cmp::Reverse(v.get("made").and_then(Value::as_i64)));
    l
}
/// One place where a copy can lie.
fn place(d: &Data, p: &Path, name: &str, total: u64) -> Value { json!({ "path": p.display().to_string(), "name": name, "free": free(p), "total": total, "same": same_disk(p, &d.places.data), "copies": copies(d, p) }) }
fn places(d: &Data, root: &Path) -> Res<Value> {
    // A part of the disk that the data is on helps nobody when that disk breaks. What the system can't tell apart is said to be so.
    let mut l: Vec<Value> = drives().iter().filter(|x| same_disk(&x.path, &d.places.data) != Some(true)).map(|x| place(d, &x.path, &x.name, x.total)).collect();
    let known: Vec<String> = l.iter().map(|v| text::text(v.get("path")).to_string()).collect();
    // Where a copy went before, when somebody had typed it.
    if let Some(p) = noted(root).get("last").and_then(|v| PathBuf::from(text::text(v.get("path"))).parent().map(Path::to_path_buf)).filter(|p| p.is_dir() && !known.contains(&p.display().to_string())) { l.push(place(d, &p, &p.display().to_string(), 0)); }
    Ok(json!({ "places": l, "need": d.safety_bytes()? }))
}
/// A folder that somebody has typed.
fn typed(t: &str) -> Result<PathBuf, No> {
    let t = t.trim().trim_matches('"');
    let p = if t.len() == 2 && t.ends_with(':') { PathBuf::from(format!("{t}\\")) } else { PathBuf::from(t) };
    if !p.is_absolute() || p.components().any(|c| c == std::path::Component::ParentDir) { return Err(no(400, "Write the whole path of the folder. It starts with the drive, for example E:\\, or with \\\\ for another computer.")); }
    if !p.is_dir() { return Err(no(404, "There is no such folder, or it can't be reached right now. Is the drive plugged in?")); }
    Ok(p)
}

/* ---------------- making one ---------------- */
const NO_CODE: &str = "Make your recovery code first. On another computer nothing else opens the copy.";
fn make(w: &Work, d: &Data, to: &Path) -> Value {
    let root = w.door.settings.root.clone();
    // What an earlier try has left there, cut off by a power cut or a drive that was pulled out.
    for p in list(to).unwrap_or_default() { if p.extension().is_some_and(|e| e == "half") { let _ = remove(&p); } }
    let t = platform::local(now());
    let name = format!("{NAME} {:04}-{:02}-{:02} {:02}{:02}", t.year, t.month, t.day, t.hour, t.minute);
    let Some(dir) = (1..100).map(|k| to.join(if k == 1 { name.clone() } else { format!("{name} ({k})") })).find(|p| !p.exists() && !half(p).exists()) else { return w.failed(&Fault("no name is free".into()), "The copy can't be made there.", "", "") };
    let part = half(&dir);
    let r = (|| -> Res<(Holds, Value)> {
        note(&root, "going", dir.display().to_string().into())?;
        at(&part, std::fs::create_dir(&part))?;
        write_whole(&part.join(MARK), json!({ "northstar": "safety copy", "whole": false }).to_string().as_bytes())?;
        point("safe-begun");
        let h = d.safety_copy(&part.join("Data"), &|t| w.says(t), &|n| w.step(n))?;
        let v = json!({ "northstar": "safety copy", "format": 1, "made": now(), "computer": platform::name(), "version": crate::VERSION, "store": d.mark(), "code": h.code, "chats": h.chats, "memory": h.memory, "gallery": h.gallery, "pictures": h.pictures, "bytes": h.bytes });
        write_whole(&part.join(READ), read_me(&h).replace('\n', "\r\n").as_bytes())?;
        write_whole(&part.join(MARK), v.to_string().as_bytes())?;
        w.step(0)?;
        point("safe-checked");
        at(&dir, rename(&part, &dir))?;
        point("safe-named");
        note(&root, "last", last_of(&dir, &v))?;
        Ok((h, v))
    })();
    if r.is_err() && let Err((_, e)) = remove(&part) && part.exists() { log::line(&format!("safety copy: half of one stays in {}: {e}", part.display())); }
    let _ = note(&root, "going", Value::Null);
    match r {
        Ok((h, v)) => { log::line(&format!("safety copy: {} chats, {}, in {}", h.chats, size(h.bytes), dir.display())); json!({ "do": "copy", "state": "done", "path": dir.display().to_string(), "place": place_name(&dir), "bytes": h.bytes, "chats": h.chats, "memory": h.memory, "gallery": h.gallery, "lost": h.lost, "code": v.get("code") }) }
        Err(e) => w.failed(&e, "The safety copy could not be made.", "Your data is as it was, and no half copy counts.", "That drive is full."),
    }
}
fn day(ms: i64) -> String { let t = platform::local(ms); format!("{:04}-{:02}-{:02}", t.year, t.month, t.day) }
fn read_me(h: &Holds) -> String {
    let (computer, today, code) = (platform::name(), day(now()), day(h.code));
    format!("NORTHSTAR SAFETY COPY\n\nMade on {today}, on the computer {computer}.\n\nWhat it is\n  A copy of what Northstar keeps in its store: {} chats with their pictures, {} memory notes,\n  the list of your gallery and the list of your settings. It is locked. Without your recovery code nobody can read it.\n  Not in it: the pictures, videos and songs of your gallery, Code projects, and models.\n\nWhat opens it\n  The recovery code that you made on {code} on the computer {computer}.\n  A code that you made later does not open this copy. Keep that paper as long as you keep this folder.\n\nHow to bring it back\n  1. Install Northstar on the computer, or start the one that is there.\n  2. Plug in this drive.\n  3. In Northstar: Manage, Safety copy and recovery code, Bring back from a safety copy.\n  4. Choose this folder and type your recovery code.\n  Northstar adds what is missing. Nothing that is there already is changed.\n\nLeave the files in here as they are, and don't put others beside them.\n", h.chats, h.memory)
}

/* ---------------- bringing back ---------------- */
type Parts = Vec<(&'static str, Part)>;
/// Each kind after the other. It only ever adds, and whatever it has added is whole. `really`: false only looks what would come.
fn all(w: &Work, us: &Data, them: &Data, really: bool, parts: &mut Parts) -> Res<()> {
    let root = &w.door.settings.root;
    type One = fn(&Work, &Path, &Data, &Data, bool, &mut Part) -> Res<()>;
    const EACH: [(&str, &str, One); 4] = [("settings", "settings", settings), ("memory", "memory notes", notes), ("chats", "chats", talks), ("gallery", "gallery", pictures)];
    for (k, name, f) in EACH {
        w.says(&if really { format!("Bringing back your {name}") } else { format!("Looking at your {name}") });
        let mut p = Part::default();
        let r = f(w, root, us, them, really, &mut p);
        parts.push((k, p));
        r?;
    }
    Ok(())
}
fn settings(w: &Work, root: &Path, us: &Data, them: &Data, really: bool, p: &mut Part) -> Res<()> {
    let all = them.settings()?;
    let there = |f: &str, n: &str| all.as_array().into_iter().flatten().find(|s| text::text(s.get("file")) == f && text::text(s.get("name")) == n).and_then(|s| s.get("value")).filter(|v| !v.is_null()).cloned();
    for c in portable() {
        w.step(0)?;
        let v = if c.file == "memory" { them.memory()?.get(c.name).cloned() } else { there(c.file, c.name) };
        let Some(v) = v.filter(|v| c.fits(v) && !c.untouched(Some(v))) else { continue };
        c.bring(root, us, &v, really, p)?;
    }
    if really && p.new > 0 { us.read_settings(false)?; }
    Ok(())
}
fn notes(_: &Work, _: &Path, us: &Data, them: &Data, really: bool, p: &mut Part) -> Res<()> {
    let v = them.memory()?;
    let l = v.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
    let (came, full) = us.bring_notes(&l, really)?;
    for c in came { p.one(c, 0); }
    if full > 0 { p.n += full as u64 - 1; p.not(format!("{full} had no room: Memory holds 200 notes. Delete some and bring back once more.")); }
    Ok(())
}
fn talks(w: &Work, _: &Path, us: &Data, them: &Data, really: bool, p: &mut Part) -> Res<()> {
    let l = them.chat_ids()?;
    w.done.store(0, SeqCst);
    w.total.store(l.len() as u64, SeqCst);
    let mut empty = 0;
    for id in l {
        w.step(1)?;
        if !really && !us.has_chat(&id)? { p.one(Came::New, 0); continue; }
        match them.chat_whole(&id, false) {
            Ok(Some((c, missing))) => { empty += missing; p.one(us.bring_chat_from(&c, really, "from a safety copy")?, 0); }
            Ok(None) => {}
            Err(e) if disk_is_full(&e) => return Err(e),
            Err(e) => { log::line(&format!("bring back: {id}: {e}")); p.not("A chat can't be read in this copy.".into()); }
        }
        point("safe-back");
    }
    if empty > 0 { p.left.push(format!("{empty} pictures in chats are missing in this copy. The chats come without them.")); }
    w.total.store(0, SeqCst);
    Ok(())
}
/// The list of the gallery. The pictures themselves are not in the copy: an entry comes back when its files are still here and no other has them.
fn pictures(w: &Work, _: &Path, us: &Data, them: &Data, really: bool, p: &mut Part) -> Res<()> {
    let (known, mut used) = us.gallery_known()?;
    let base = &us.places.pictures;
    let (mut ready, mut gone) = (Vec::new(), 0);
    for b in them.gallery()?.iter().rev() {
        w.step(0)?;
        let Some((v, _)) = text::read(b.as_bytes()) else { continue };
        // The same number made at the same moment is the same thing. Another thing with this number is somebody else's, and its files aren't here.
        let same = |l: &Vec<(Value, bool)>| l.iter().filter(|k| k.0.get("created") == v.get("created")).map(|k| k.1).min();
        match known.get(&gallery::id(&v)) { Some(l) => { if let Some(deleted) = same(l) { p.one(if deleted { Came::Gone } else { Came::Here }, 0); } else { gone += 1; } continue; } None => {} }
        let names: Vec<String> = gallery::files(&v).into_iter().map(|f| f.replace('\\', "/")).collect();
        if names.is_empty() || names.iter().any(|n| used.contains(&n.to_lowercase()) || !files::inside(base, n).is_some_and(|f| f.is_file())) { gone += 1; continue; }
        used.extend(names.iter().map(|n| n.to_lowercase()));
        p.one(Came::New, 0);
        ready.push(v);
    }
    if gone > 0 { p.n += gone - 1; p.not(format!("{gone} entries whose pictures, videos or songs are not on this computer. A safety copy holds only the list of them.")); }
    if really { us.bring_gallery(&ready)?; }
    Ok(())
}
fn told(parts: &Parts) -> Vec<Value> { ["chats", "memory", "settings", "gallery"].iter().filter_map(|k| parts.iter().find(|p| p.0 == *k)).filter(|p| p.1.n > 0).map(|(k, p)| p.json(k)).collect() }
const KEPT: &str = "Nothing was changed.";
fn looking(w: &Work, us: &Data, l: &Looked) -> Value {
    let mut parts = Vec::new();
    if let Err(e) = us.take_new().and_then(|_| all(w, us, &l.them, false, &mut parts)) { return w.failed(&e, "That copy can't be looked at.", KEPT, "The disk of this computer is full."); }
    let v = l.dir.parent().and_then(about).or_else(|| about(&l.dir)).unwrap_or_default();
    json!({ "do": "back", "state": "looked", "path": l.dir.display().to_string(), "made": v.get("made"), "computer": v.get("computer"), "parts": told(&parts), "news": parts.iter().any(|p| p.1.new + p.1.beside > 0) })
}
fn bring_back(w: &Work, us: &Data, l: &Looked) -> Value {
    let mut parts = Vec::new();
    let r = us.take_new().and_then(|_| {
        w.says("Making a copy of what is here first");
        us.back_up_now()?;
        all(w, us, &l.them, true, &mut parts)
    });
    let mut v = match r { Ok(()) => json!({ "do": "back", "state": "done" }), Err(e) => w.failed(&e, "Bringing back stopped.", "What has come back so far is whole, and what was here before is as it was.", "The disk of this computer is full.") };
    log::line(&format!("bring back: {}", told(&parts).iter().map(|p| format!("{} {} new", text::text(p.get("key")), p.get("new").unwrap_or(&Value::Null))).collect::<Vec<_>>().join(", ")));
    if let Some(o) = v.as_object_mut() { o.insert("parts".into(), told(&parts).into()); }
    v
}
/// The copy that was opened is closed again, and its key forgotten.
fn forget(door: &Door) {
    let l = door.manage.safe.looked.lock().ok().and_then(|mut l| l.take());
    if let (Some(l), Some(d)) = (l, &door.data) { drop(l); d.look_over(); }
}
fn later(door: &Arc<Door>, l: &Arc<Looked>) {
    let (door, l) = (door.clone(), Arc::downgrade(l));
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(OPEN).await;
            if l.upgrade().is_none() { return; }
            if door.manage.safe.job.lock().is_ok_and(|j| j.is_none()) { break; }
        }
        let _ = tokio::task::spawn_blocking(move || { forget(&door); tell(&door, Value::Null); }).await;
    });
}

/* ---------------- the addresses ---------------- */
fn data(door: &Door) -> Result<Arc<Data>, No> { door.data.clone().ok_or_else(|| no(503, "Your data can't be reached right now.")) }
fn odd(e: &Fault) -> No { log::line(&format!("safety copy: {e}")); if disk_is_full(e) { no(507, "Your computer's disk is full, so this could not be saved.") } else { no(500, "Northstar could not read or save the key of your data right now. Nothing was lost. Try again.") } }
/// Off the main loop: a drive that was asleep, or a chip, takes its time.
async fn beside<T: Send + 'static>(f: impl FnOnce() -> Result<T, No> + Send + 'static) -> Result<T, No> { tokio::task::spawn_blocking(f).await.unwrap_or_else(|_| Err(no(500, "Northstar could not do that. Try again."))) }
pub async fn answer(door: &Arc<Door>, ask: &Ask<'_>) -> Said {
    if !own(door, ask.who) { return Err(no(403, "Only the owner of this computer can see that.")); }
    let what = ask.path.strip_prefix("safe").unwrap_or_default().trim_start_matches('/').to_string();
    let (d, root, at_home) = (data(door)?, door.settings.root.clone(), here(ask.who));
    if !ask.post && what.is_empty() { let o = door.clone(); return beside(move || first(&o, &d, at_home)).await; }
    if !at_home { return Err(no(403, "That works only at the computer itself: the code and the copy open everything of yours.")); }
    let ok = || Ok(json!({ "ok": true }));
    let s = &door.manage.safe;
    let running = || s.job.lock().is_ok_and(|j| j.is_some());
    match (ask.post, what.as_str()) {
        (false, "places") => beside(move || places(&d, &root).map_err(|e| odd(&e))).await,
        (true, "place") => { let t = ask.text("path").to_string(); beside(move || { let p = typed(&t)?; Ok(place(&d, &p, &p.display().to_string(), 0)) }).await }
        (true, "code") => beside(move || { log::line("a new recovery code was made"); key::new_code(&d.places).map(|c| json!({ "code": c, "computer": platform::name() })).map_err(|e| odd(&e)) }).await,
        (true, "confirm") => {
            let t = ask.text("code").to_string();
            let r = beside(move || key::confirm(&d.places, &t).map_err(|e| if key::is_slip(&e) { no(400, e.0) } else { odd(&e) })).await?;
            if r { ok() } else { Err(no(403, "That isn't the code that was shown. Compare it with your paper once more, letter by letter.")) }
        }
        (true, "copy") => {
            if running() { return Err(no(409, "A safety copy is being made or read. Wait until that is done, or stop it.")); }
            let t = ask.text("to").to_string();
            let (to, total) = { let d = d.clone(); beside(move || {
                if key::paper(&d.places).map_err(|e| odd(&e))?.is_none() { return Err(no(409, NO_CODE)); }
                let to = typed(&t)?;
                let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.into());
                if [&d.places.data, &root].iter().any(|p| real(&to).starts_with(real(p))) { return Err(no(400, "That folder is Northstar's own. Choose another drive.")); }
                let (need, free) = (d.safety_bytes().map_err(|e| odd(&e))?, free(&to));
                if need > free { return Err(no(507, format!("There is not enough room there: the copy needs about {}, and {} are free.", size(need), size(free)))); }
                Ok((to, need))
            }).await? };
            let w = Work::begin(door, "copy", "Copying your chats")?;
            w.total.store(total, SeqCst);
            tokio::task::spawn_blocking(move || { let v = make(&w, &d, &to); w.end(v); });
            ok()
        }
        (true, "drop") => {
            if running() { return Err(no(409, "A safety copy is being made or read. Wait until that is done, or stop it.")); }
            let p = PathBuf::from(ask.text("path"));
            let o = door.clone();
            beside(move || {
                if o.manage.safe.looked.lock().is_ok_and(|l| l.as_ref().is_some_and(|l| l.dir.starts_with(&p))) { forget(&o); tell(&o, Value::Null); }
                remove(&p)?;
                log::line(&format!("safety copy: {} was deleted", p.display()));
                // The newest one that is left there is the last one now.
                if noted(&root).get("last").is_some_and(|l| text::text(l.get("path")) == p.display().to_string()) {
                    let next = copies(&d, p.parent().unwrap_or(&p)).into_iter().find(|v| v.get("ours") == Some(&Value::Bool(true))).map(|v| PathBuf::from(text::text(v.get("path"))));
                    note(&root, "last", next.and_then(|n| Some(last_of(&n, &whole(&n)?))).unwrap_or_default()).map_err(|e| odd(&e))?;
                }
                Ok(json!({ "ok": true }))
            }).await
        }
        (true, "look") => {
            let (p, code) = (ask.text("path").to_string(), ask.text("code").to_string());
            let w = Work::begin(door, "back", "Opening the copy")?;
            let (o, w2) = (door.clone(), w.clone());
            // A slip in the code is told right at the field.
            let r = beside(move || {
                forget(&o);
                let dir = store_in(&typed(&p)?).ok_or_else(|| no(404, "There is no safety copy in that folder. Choose the folder whose name begins with \"Northstar safety copy\"."))?;
                if d.is_here(&dir) { return Err(no(400, "That is the store that Northstar uses right now, not a copy of it.")); }
                let r = d.look_into(&dir, &code, &|n| w2.step(n));
                if !matches!(r, Ok(Some(_))) { d.look_over(); }
                match r {
                    Ok(Some(them)) => Ok(Arc::new(Looked { dir, them })),
                    Ok(None) => Err(no(403, match dir.parent().and_then(about).and_then(|v| v.get("code")?.as_i64()) { Some(t) => format!("This code doesn't open that copy. It opens with the recovery code that you made on {}.", day(t)), None => "This code doesn't open that copy. It opens with the recovery code that counted when it was made.".into() })),
                    Err(e) if key::is_slip(&e) => Err(no(400, e.0)),
                    Err(e) if e.0 == NEWER => Err(no(409, "That copy comes from a newer Northstar. Update Northstar on this computer first.")),
                    Err(e) => { log::line(&format!("safety copy: {e}")); Err(if e.0 == STOPPED { no(409, "Stopped. Nothing was changed.") } else if disk_is_full(&e) { no(507, "There is not enough room on this computer to open that copy.") } else { no(409, "That copy can't be opened: it is damaged or not all there. If you have another one, try that.") }) }
                }
            }).await;
            match r {
                Err(e) => { w.end(Value::Null); Err(e) }
                Ok(l) => {
                    if let Ok(mut n) = s.looked.lock() { *n = Some(l.clone()); }
                    later(door, &l);
                    let us = data(door)?;
                    tokio::task::spawn_blocking(move || { let v = looking(&w, &us, &l); drop(l); w.end(v); });
                    ok()
                }
            }
        }
        (true, "back") => {
            let l = s.looked.lock().ok().and_then(|l| l.clone()).ok_or_else(|| no(404, "Choose the copy once more."))?;
            let w = Work::begin(door, "back", "Bringing back what is missing")?;
            let (o, rt) = (door.clone(), tokio::runtime::Handle::current());
            tokio::task::spawn_blocking(move || {
                let v = bring_back(&w, &d, &l);
                drop(l);
                if v.get("state") == Some(&json!("done")) { forget(&o); }
                // The old gateway reads its settings again, and gives the notes to Code.
                rt.spawn(async move { crate::gateway::rules_again(&o); });
                w.end(v);
            });
            ok()
        }
        (true, "stop") => { if let Ok(j) = s.job.lock() && let Some(j) = &*j { j.stop.store(true, SeqCst); } ok() }
        (true, "close") => {
            if running() { return Err(no(409, "It is still running. Stop it first.")); }
            let o = door.clone();
            beside(move || { forget(&o); tell(&o, Value::Null); Ok(json!({ "ok": true })) }).await
        }
        _ => Err(no(404, "not found")),
    }
}
/// How it stands. No drive is touched for it: one that sleeps would hold the page up.
fn first(door: &Door, d: &Data, at_home: bool) -> Said {
    let s = &door.manage.safe;
    let had = s.ways.lock().ok().and_then(|w| w.clone()).filter(|(t, _)| t.elapsed() < Duration::from_secs(300)).map(|w| w.1);
    let ways = match had { Some(v) => v, None => {
        let v = Value::Object(key::ways(&d.places).map_err(|e| odd(&e))?.into_iter().map(|(k, how)| (k.to_string(), (how == "yes").into())).collect());
        if let Ok(mut w) = s.ways.lock() { *w = Some((Instant::now(), v.clone())); }
        v
    } };
    let c = d.counts().map_err(|e| odd(&e))?;
    let code = key::paper(&d.places).map_err(|e| odd(&e))?;
    let mut last = noted(&door.settings.root).remove("last").unwrap_or_default();
    if let Some(o) = last.as_object_mut() { let older = o.get("code").and_then(Value::as_i64) != code; o.insert("older".into(), older.into()); }
    let job = s.now.lock().map(|n| n.clone()).unwrap_or_default();
    Ok(json!({ "here": at_home, "ways": ways, "notices": d.notices(), "recovery": { "is": c.get("recovery"), "made": code }, "holds": { "chats": c.get("chats"), "memory": c.get("memory"), "gallery": c.get("gallery"), "bytes": c.get("bytes") }, "last": last, "job": job }))
}
#[cfg(test)]
#[path = "safe_test.rs"]
mod tests;
