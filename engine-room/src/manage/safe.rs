//! "Safety copy and recovery code": how the store is locked on this computer, the code for paper that opens a copy anywhere, the copy
//! itself, and bringing back from one. The copy and the look into one: data\safe.rs.
//!
//!   GET  safe           { here, ways, notices, recovery, holds, last, job, auto }        POST safe/code      a new recovery code, shown this once
//!   GET  safe/places    { places, need, copies }: the other drives, and what is there    POST safe/confirm   { code }: typed back from the paper
//!   POST safe/place     { path }: the same for a folder that somebody types              POST safe/copy      { to }
//!   POST safe/look      { path, code }: what is in a copy, and what of it is new here     POST safe/back      adds what is missing here
//!   POST safe/drop      { path }: deletes one copy                                       POST safe/stop, safe/close
//!   POST safe/auto      { on, every: day|week|month, to }: "Keep it fresh"
//!
//! All of it but how it stands is only for whoever sits at this computer. The code is in one answer and nowhere else: no log, no file, no
//! error and no news has it. A copy is always a new folder: it is written as "<name>.half" and gets its name when it was opened again and is
//! whole, so whatever has the name of a copy is one. Engine\manage\safe.json knows the last good one, the one that is being written, how
//! to keep it fresh, and which copies Northstar made by itself: of those the last three stay. One that somebody pressed for is never
//! deleted without a press.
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
/// So many of those that were made by themselves stay.
const KEEP: usize = 3;

#[derive(Default)]
pub struct Safe {
    job: Mutex<Option<Arc<Work>>>,
    /// How it stands, or how the last one ended until the page has closed it.
    now: Mutex<Value>,
    looked: Mutex<Option<Arc<Looked>>>,
    /// Asking the security chip takes a moment, and nothing about it changes from one minute to the next.
    ways: Mutex<Option<(Instant, Value)>>,
    /// Why the next one that Northstar makes by itself waits, and until when it doesn't try.
    waits: Mutex<(String, Option<Instant>)>,
    wake: tokio::sync::Notify,
}
struct Looked { dir: PathBuf, them: Data }

/* ---------------- one at a time ---------------- */
/// `alone`: nobody pressed for it. Then what stood there before comes back when it is over.
struct Work { door: Arc<Door>, what: &'static str, alone: Option<Value>, stop: AtomicBool, done: AtomicU64, total: AtomicU64, said: Mutex<(String, Instant)>, _awake: Option<platform::Awake> }
impl Work {
    fn begin(door: &Arc<Door>, what: &'static str, says: &str, alone: bool) -> Result<Arc<Work>, No> {
        let mut j = door.manage.safe.job.lock().map_err(|_| no(500, "Northstar could not do that. Start it again."))?;
        if let Some(j) = &*j { return Err(no(409, match j.what { "copy" => "A safety copy is being made. Wait until it is done, or stop it.", _ => "A safety copy is being read. Wait until that is done, or stop it." })); }
        // Somebody is looking into a copy and hasn't decided yet.
        if alone && door.manage.safe.looked.lock().is_ok_and(|l| l.is_some()) { return Err(no(409, "A safety copy is open.")); }
        let w = Arc::new(Work { door: door.clone(), what, alone: alone.then(|| door.manage.safe.now.lock().map(|n| n.clone()).unwrap_or_default()), stop: AtomicBool::new(false), done: AtomicU64::new(0), total: AtomicU64::new(0), said: Mutex::new((says.into(), Instant::now())), _awake: platform::Awake::new("Northstar is making a safety copy") });
        *j = Some(w.clone());
        drop(j);
        w.tell();
        Ok(w)
    }
    fn tell(&self) {
        let t = self.said.lock().map(|mut s| { s.1 = Instant::now(); s.0.clone() }).unwrap_or_default();
        tell(&self.door, json!({ "do": self.what, "state": "running", "alone": self.alone.is_some(), "text": t, "done": self.done.load(SeqCst), "total": self.total.load(SeqCst) }));
    }
    fn says(&self, t: &str) { if let Ok(mut s) = self.said.lock() { s.0 = t.into(); } self.tell(); }
    fn step(&self, n: u64) -> io::Result<()> {
        if self.stop.load(SeqCst) { return Err(io::Error::other(STOPPED)); }
        self.done.fetch_add(n, SeqCst);
        if self.said.lock().is_ok_and(|s| s.1.elapsed() > Duration::from_millis(400)) { self.tell(); }
        Ok(())
    }
    /// It is over. The last word stays until the page closes it.
    fn end(&self, v: Value) { if let Ok(mut j) = self.door.manage.safe.job.lock() { *j = None; } tell(&self.door, self.alone.clone().unwrap_or(v)); }
    fn failed(&self, e: &Fault, what: &str, kept: &str, full: &str) -> Value {
        if e.0 == STOPPED { return json!({ "do": self.what, "state": "stopped", "text": format!("Stopped. {kept}") }); }
        log::line(&format!("safety copy, {}: {e}", self.what));
        json!({ "do": self.what, "state": "failed", "error": format!("{} {kept}", if disk_is_full(e) { full } else { what }), "details": e.0 })
    }
}
/// Every open page hears that something goes on. What and where only the owner's page may ask for.
fn tell(door: &Door, v: Value) {
    let keys: &[&str] = if v.get("state") == Some(&json!("running")) { &["do", "state", "alone", "text", "done", "total"] } else { &["do", "state"] };
    let news = if v.is_null() { Value::Null } else { Value::Object(keys.iter().filter_map(|k| Some((k.to_string(), v.get(*k)?.clone()))).collect()) };
    if let Ok(mut n) = door.manage.safe.now.lock() { *n = v; }
    door.manage.works(&door.live, "safe", news);
}
fn paper(root: &Path) -> PathBuf { root.join("manage").join("safe.json") }
fn noted(root: &Path) -> Map<String, Value> { read_file(&paper(root)).ok().flatten().and_then(|b| text::read(&b)).and_then(|v| match v.0 { Value::Object(o) => Some(o), _ => None }).unwrap_or_default() }
/// One at a time: a press on the page comes while a copy is being written.
fn change(root: &Path, f: impl FnOnce(&mut Map<String, Value>)) -> Res<()> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut o = noted(root);
    f(&mut o);
    write_whole(&paper(root), text::write(&Value::Object(o)).as_bytes())
}
fn note(root: &Path, k: &str, v: Value) -> Res<()> { change(root, |o| if v.is_null() { o.remove(k); } else { o.insert(k.into(), v); }) }
/// Once at a start: what was cut off. Half a copy goes, and one that got its name in the last moment counts.
pub fn tidy(door: &Door) {
    let root = &door.settings.root;
    if let Some(d) = &door.data { d.look_over(); }
    let Some(g) = noted(root).remove("going") else { return };
    let (to, alone) = (PathBuf::from(text::text(g.get("path"))), g.get("alone") == Some(&json!(true)));
    let good = whole(&to);
    if let Some(v) = &good { let _ = keep(root, &to, v); }
    // The drive isn't there now: the next copy that goes there clears it away.
    let _ = clear_half(&half(&to));
    let _ = note(root, "going", Value::Null);
    if good.is_none() && !alone { tell(door, json!({ "do": "copy", "state": "failed", "error": "Northstar was closed while it made the safety copy. Your data is as it was. Make the copy again." })); }
}

/* ---------------- copies on a drive ---------------- */
/// What a copy says of itself. None: that folder isn't one, or isn't whole. Links are never followed: they can lead anywhere.
fn about(dir: &Path) -> Option<Value> {
    let real = |p: &Path, is: fn(&std::fs::Metadata) -> bool| std::fs::symlink_metadata(p).is_ok_and(|m| is(&m) && !platform::is_link(&m));
    if !dir.file_name()?.to_str()?.starts_with(NAME) || !real(dir, std::fs::Metadata::is_dir) || !real(&dir.join(MARK), |m| m.is_file() && m.len() < 1 << 16) { return None; }
    text::read(&std::fs::read(dir.join(MARK)).ok()?).map(|v| v.0).filter(|v| text::text(v.get("northstar")) == "safety copy")
}
fn whole(dir: &Path) -> Option<Value> { about(dir).filter(|v| v.get("made").and_then(Value::as_i64).is_some() && dir.extension().is_none_or(|e| e != "half")) }
fn last_of(dir: &Path, v: &Value) -> Value { json!({ "path": dir.display().to_string(), "place": place_name(dir), "at": v.get("made"), "code": v.get("code"), "name": key::name(v), "bytes": v.get("bytes"), "chats": v.get("chats") }) }
/// It is there, and good: that is written down before anything else is done.
fn keep(root: &Path, dir: &Path, v: &Value) -> Res<()> {
    let (last, parent) = (last_of(dir, v), dir.parent().unwrap_or(dir).display().to_string());
    change(root, |o| {
        o.insert("last".into(), last);
        if let Some(a) = o.get_mut("auto").and_then(Value::as_object_mut).filter(|a| text::text(a.get("to")) == parent) { for k in ["made", "code"] { a.insert(k.into(), v.get(k).cloned().unwrap_or_default()); } }
        if v.get("alone") == Some(&json!(true)) { let l = o.entry("alone").or_insert_with(|| json!([])); if let Some(l) = l.as_array_mut() { l.push(json!({ "path": dir.display().to_string(), "made": v.get("made") })); } }
    })
}
/// Deletes a copy, or half of one: only a folder with Northstar's own marker in it, and nothing that somebody has put beside it.
fn remove(dir: &Path) -> Result<(), No> {
    if about(dir).is_none() { return Err(no(404, "That is not a safety copy that Northstar made, so it stays.")); }
    if !only_ours(dir)? { return Err(no(409, "There are other files in that folder. Move them out first, then it can be deleted.")); }
    let not = |e: io::Error| no(409, format!("It can't be deleted right now. Is something in it open? {e}"));
    // From here on it is no whole copy any more, however far this comes.
    let away = if dir.extension().is_some_and(|e| e == "half") { dir.to_path_buf() } else { let h = half(dir); rename(dir, &h).map_err(not)?; h };
    if away.join("Data").exists() { std::fs::remove_dir_all(away.join("Data")).map_err(not)?; }
    empty(&away).map_err(not)
}
/// What write_whole (data\chats.rs) had begun and was cut off in counts too.
fn only_ours(dir: &Path) -> Result<bool, No> {
    let ours = |n: &str| ["Data", READ, MARK].contains(&n) || (n.ends_with(".half") && [READ, MARK].iter().any(|o| n.starts_with(o)));
    Ok(list(dir).map_err(|e| no(409, format!("That folder can't be read right now. {e}")))?.iter().all(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(ours)))
}
/// The few files beside Data, the mark last, and then the folder.
fn empty(dir: &Path) -> io::Result<()> {
    let mut l = list(dir).map_err(|e| io::Error::other(e.0))?;
    l.sort_by_key(|p| p.file_name().is_some_and(|n| n == MARK));
    for f in l { std::fs::remove_file(f)?; }
    std::fs::remove_dir(dir)
}
/// Half a copy of this store. Another computer may be writing its own there right now. One that was cut off before it had its mark, or after
/// that was taken away, has no data in it.
fn clear_half(dir: &Path) -> Result<(), No> {
    if about(dir).is_some() { return remove(dir); }
    let real = std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir() && !platform::is_link(&m));
    if real && dir.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(NAME) && n.ends_with(".half")) && !dir.join("Data").exists() && !dir.join(MARK).exists() && only_ours(dir)? { let _ = empty(dir); }
    Ok(())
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
        Some(json!({ "path": p.display().to_string(), "folder": p.file_name()?.to_str()?, "name": key::name(&v), "alone": v.get("alone") == Some(&json!(true)), "made": v.get("made"), "bytes": v.get("bytes"), "chats": v.get("chats"), "computer": v.get("computer"), "code": v.get("code"), "ours": text::text(v.get("store")) == mine }))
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
    // Where copies go, when somebody had typed it.
    for p in set_places(root) { if p.is_dir() && !known.contains(&p.display().to_string()) { l.push(place(d, &p, &p.display().to_string(), 0)); } }
    Ok(json!({ "places": l, "need": d.safety_bytes()? }))
}
/// Where the last one went, and where those go that Northstar makes by itself.
fn set_places(root: &Path) -> Vec<PathBuf> {
    let o = noted(root);
    let mut l: Vec<PathBuf> = o.get("auto").map(|a| PathBuf::from(text::text(a.get("to")))).into_iter().chain(o.get("last").and_then(|v| PathBuf::from(text::text(v.get("path"))).parent().map(Path::to_path_buf))).filter(|p| p.is_absolute()).collect();
    l.dedup();
    l
}
/// A folder that somebody has typed.
fn typed(t: &str) -> Result<PathBuf, No> {
    let t = t.trim().trim_matches('"');
    let p = if t.len() == 2 && t.ends_with(':') { PathBuf::from(format!("{t}\\")) } else { PathBuf::from(t) };
    if !p.is_absolute() || p.components().any(|c| c == std::path::Component::ParentDir) { return Err(no(400, "Write the whole path of the folder. It starts with the drive, for example E:\\, or with \\\\ for another computer.")); }
    platform::no_windows();
    if !p.is_dir() { return Err(no(404, "There is no such folder, or it can't be reached right now. Is the drive plugged in?")); }
    Ok(p)
}

/// Can a copy go there? The folder, and about how big it will be.
fn target(d: &Data, root: &Path, t: &str) -> Result<(PathBuf, u64), No> {
    if key::paper(&d.places, true).map_err(|e| odd(&e))?.is_none() { return Err(no(409, NO_CODE)); }
    let to = typed(t)?;
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.into());
    if [&d.places.data, root].iter().any(|p| real(&to).starts_with(real(p))) { return Err(no(400, "That folder is Northstar's own. Choose another drive.")); }
    if real(&to).ancestors().any(|p| about(p).is_some()) { return Err(no(400, "That folder is a safety copy itself. Choose the folder that it lies in.")); }
    let (need, free) = (d.safety_bytes().map_err(|e| odd(&e))?, free(&to));
    if need > free { return Err(no(507, format!("There is not enough room there: the copy needs about {}, and {} are free.", size(need), size(free)))); }
    Ok((to, need))
}

/* ---------------- making one ---------------- */
const NO_CODE: &str = "Make your recovery code first. On another computer nothing else opens the copy.";
fn make(w: &Work, d: &Data, to: &Path) -> Value {
    let root = w.door.settings.root.clone();
    // What an earlier try has left there, cut off by a power cut or a drive that was pulled out.
    for p in list(to).unwrap_or_default() { if p.extension().is_some_and(|e| e == "half") && about(&p).is_none_or(|v| text::text(v.get("store")) == d.mark()) { let _ = clear_half(&p); } }
    let t = platform::local(now());
    let name = format!("{NAME} {:04}-{:02}-{:02} {:02}{:02}", t.year, t.month, t.day, t.hour, t.minute);
    let Some(dir) = (1..100).map(|k| to.join(if k == 1 { name.clone() } else { format!("{name} ({k})") })).find(|p| !p.exists() && !half(p).exists()) else { return w.failed(&Fault("no name is free".into()), "The copy can't be made there.", "", "") };
    let part = half(&dir);
    let r = (|| -> Res<(Holds, Value)> {
        note(&root, "going", json!({ "path": dir.display().to_string(), "alone": w.alone.is_some() }))?;
        at(&part, std::fs::create_dir(&part))?;
        write_whole(&part.join(MARK), json!({ "northstar": "safety copy", "whole": false, "store": d.mark() }).to_string().as_bytes())?;
        point("safe-begun");
        let h = d.safety_copy(&part.join("Data"), &|t| w.says(t), &|n| w.step(n))?;
        let v = json!({ "northstar": "safety copy", "format": 1, "made": now(), "computer": platform::name(), "version": crate::VERSION, "store": d.mark(), "alone": w.alone.is_some(), "code": h.code.made, "name": h.code.name, "chats": h.chats, "memory": h.memory, "gallery": h.gallery, "pictures": h.pictures, "bytes": h.bytes });
        write_whole(&part.join(READ), read_me(&h).replace('\n', "\r\n").as_bytes())?;
        write_whole(&part.join(MARK), v.to_string().as_bytes())?;
        w.step(0)?;
        point("safe-checked");
        at(&dir, rename(&part, &dir))?;
        point("safe-named");
        keep(&root, &dir, &v)?;
        Ok((h, v))
    })();
    if r.is_err() && let Err((_, e)) = clear_half(&part) && part.exists() { log::line(&format!("safety copy: half of one stays in {}: {e}", part.display())); }
    let _ = note(&root, "going", Value::Null);
    match r {
        Ok((h, v)) => { log::line(&format!("safety copy: {} chats, {}, in {}", h.chats, size(h.bytes), dir.display())); json!({ "do": "copy", "state": "done", "path": dir.display().to_string(), "place": place_name(&dir), "bytes": h.bytes, "chats": h.chats, "memory": h.memory, "gallery": h.gallery, "lost": h.lost, "code": v.get("code"), "name": h.code.name }) }
        Err(e) => w.failed(&e, "The safety copy could not be made.", "Your data is as it was, and no half copy counts.", "That drive is full."),
    }
}
/// Of those that Northstar made by itself at this place only the last three stay. It has to say so twice: in Northstar's own list, and in the copy.
fn clear_old(root: &Path, d: &Data, dir: &Path) {
    let all = noted(root).remove("alone").and_then(|v| v.as_array().cloned()).unwrap_or_default();
    let path = |v: &Value| PathBuf::from(text::text(v.get("path")));
    let (mut here, mut stay): (Vec<Value>, Vec<Value>) = all.into_iter().partition(|v| path(v).parent() == dir.parent());
    // Gone, moved, or another one by now: nothing of this any more.
    here.retain(|v| whole(&path(v)).is_some_and(|c| c.get("alone") == Some(&json!(true)) && text::text(c.get("store")) == d.mark() && c.get("made") == v.get("made")));
    // The one that was checked just now is the newest, whatever the clock said before.
    here.sort_by_key(|v| (path(v) != dir, std::cmp::Reverse(v.get("made").and_then(Value::as_i64))));
    for (i, v) in here.into_iter().enumerate() {
        let p = path(&v);
        if i < KEEP { stay.push(v); continue; }
        match remove(&p) { Ok(()) => log::line(&format!("safety copy: {} was deleted, {KEEP} newer ones are there", p.display())), Err((_, e)) => { log::line(&format!("safety copy: {} stays: {e}", p.display())); stay.push(v); } }
    }
    let _ = note(root, "alone", stay.into());
}

/* ---------------- "Keep it fresh" ---------------- */
/// The tests have short days.
fn a_day() -> u64 { moving::told("NORTHSTAR_TEST_DAY").unwrap_or(86_400_000) }
fn days(every: &str) -> Option<i64> { match every { "day" => Some(1), "week" => Some(7), "month" => Some(30), _ => None } }
/// What was set, with when the next one is due. A new recovery code makes one due at once: what is there opens only with the older one.
fn fresh(root: &Path, code: Option<i64>, now: i64) -> Option<(String, PathBuf, i64)> {
    let a = noted(root).remove("auto").filter(|a| a.get("on") == Some(&json!(true)))?;
    let every = text::text(a.get("every")).to_string();
    let n = |k: &str| a.get(k).and_then(Value::as_i64);
    let had = n("made").filter(|m| *m <= now && n("code") == code);
    Some((text::text(a.get("to")).into(), days(&every)?)).map(|(to, d)| (every, to, had.map_or(now, |m| m.saturating_add(d.saturating_mul(a_day() as i64)))))
}
fn waits(door: &Door, why: &str, rest: Option<Duration>) { if let Ok(mut w) = door.manage.safe.waits.lock() { *w = (why.into(), rest.map(|r| Instant::now() + r)); } }
/// Only while Northstar runs: it looks once a minute.
pub fn begin(door: &Arc<Door>) {
    let door = door.clone();
    let test = moving::told("NORTHSTAR_TEST_DAY").is_some();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(if test { 50 } else { 90_000 })).await;
        loop {
            if super::on(&door) { look(&door).await; }
            tokio::select! { () = tokio::time::sleep(Duration::from_millis(if test { 50 } else { 60_000 })) => {} () = door.manage.safe.wake.notified() => {} }
        }
    });
}
async fn look(door: &Arc<Door>) {
    let s = &door.manage.safe;
    if s.waits.lock().is_ok_and(|w| w.1.is_some_and(|t| Instant::now() < t)) { return; }
    let (Some(d), root) = (door.data.clone(), door.settings.root.clone()) else { return };
    let d2 = d.clone();
    let r = beside(move || {
        let Some((_, to, due)) = fresh(&root, key::paper(&d2.places, true).map_err(|e| odd(&e))?.map(|p| p.made), now()) else { return Ok(None) };
        if due > now() { return Ok(None); }
        platform::no_windows();
        if !to.is_dir() { return Err(no(404, format!("{} isn't there right now. The copy is made as soon as it is.", to.display()))); }
        target(&d2, &root, &to.display().to_string()).map(Some)
    }).await;
    let (to, total) = match r { Ok(Some(t)) => t, Ok(None) => return waits(door, "", None), Err((code, t)) => return waits(door, &t, (code == 507).then(|| Duration::from_millis(a_day() / 24))) };
    if let Some(e) = &door.engines {
        let busy = !e.now().holds.is_empty() || super::renew::busy(&crate::engines::routes::status(door, e).await);
        if busy { return waits(door, "Northstar is making or answering something. The copy is made right after that.", None); }
    }
    let Ok(w) = Work::begin(door, "copy", "Copying your chats", true) else { return }; // one is being made or read: a minute later
    w.total.store(total, SeqCst);
    waits(door, "", None);
    let door = door.clone();
    let _ = tokio::task::spawn_blocking(move || {
        let v = make(&w, &d, &to);
        match text::text(v.get("state")) {
            "done" => clear_old(&door.settings.root, &d, Path::new(text::text(v.get("path")))),
            "stopped" => waits(&door, "You stopped the last one. Northstar tries again in a day.", Some(Duration::from_millis(a_day()))),
            _ => waits(&door, text::text(v.get("error")), Some(Duration::from_millis(a_day() / 24))),
        }
        w.end(v);
    }).await;
}
fn set_fresh(door: &Door, d: &Data, ask: (bool, String, String)) -> Result<(), No> {
    let (root, (on, every, to)) = (&door.settings.root, ask);
    let was = noted(root).remove("auto").unwrap_or_default();
    let old = |k: &str| text::text(was.get(k)).to_string();
    let every = if every.is_empty() { old("every") } else { every };
    let every = if every.is_empty() { "week".into() } else { every };
    if days(&every).is_none() { return Err(no(400, "Every day, every week or every month?")); }
    // The drive may be in a drawer while only the days change.
    let to = if to.is_empty() || to == old("to") { old("to") } else if on { target(d, root, &to)?.0.display().to_string() } else { typed(&to)?.display().to_string() };
    if on && to.is_empty() { return Err(no(400, "Choose first where the copies go.")); }
    if on && key::paper(&d.places, true).map_err(|e| odd(&e))?.is_none() { return Err(no(409, NO_CODE)); }
    // A copy that is there already counts, also one that somebody pressed for.
    let there = if to == old("to") { None } else { copies(d, Path::new(&to)).into_iter().find(|c| c.get("ours") == Some(&json!(true))) };
    change(root, |o| {
        let a = o.entry("auto").or_insert_with(|| json!({}));
        if let Some(a) = a.as_object_mut() {
            if text::text(a.get("to")) != to { for k in ["made", "code"] { a.insert(k.into(), there.as_ref().and_then(|c| c.get(k)).cloned().unwrap_or_default()); } }
            for (k, v) in [("on", on.into()), ("every", every.into()), ("to", to.into())] { a.insert(k.into(), v); }
        }
    }).map_err(|e| odd(&e))?;
    waits(door, "", None);
    door.manage.safe.wake.notify_one();
    Ok(())
}
fn day(ms: i64) -> String { let t = platform::local(ms); format!("{:04}-{:02}-{:02}", t.year, t.month, t.day) }
fn read_me(h: &Holds) -> String {
    let (computer, today) = (platform::name(), day(now()));
    let code = if h.code.name.is_empty() { String::new() } else { format!(" named {}", h.code.name) } + " that you made on " + &day(h.code.made);
    format!("NORTHSTAR SAFETY COPY\n\nMade on {today}, on the computer {computer}.\n\nWhat it is\n  A copy of what Northstar keeps in its store: {} chats with their pictures, {} memory notes,\n  the list of your gallery and the list of your settings. It is locked. Without your recovery code nobody can read it.\n  Not in it: the pictures, videos and songs of your gallery, Code projects, and models.\n\nWhat opens it\n  The recovery code{code} on the computer {computer}.\n  A code that you made later does not open this copy. Keep that paper as long as you keep this folder.\n\nHow to bring it back\n  1. Install Northstar on the computer, or start the one that is there.\n  2. Plug in this drive.\n  3. In Northstar: Settings, Safety copy and recovery code, Bring back from a safety copy.\n  4. Choose this folder and type your recovery code.\n  Northstar adds what is missing. Nothing that is there already is changed.\n\nLeave the files in here as they are, and don't put others beside them.\n", h.chats, h.memory)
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
        if let Some(l) = known.get(&gallery::id(&v)) { if let Some(deleted) = same(l) { p.one(if deleted { Came::Gone } else { Came::Here }, 0); } else { gone += 1; } continue; }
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
    json!({ "do": "back", "state": "looked", "path": l.dir.display().to_string(), "made": v.get("made"), "computer": v.get("computer"), "name": key::name(&v), "parts": told(&parts), "news": parts.iter().any(|p| p.1.new + p.1.beside > 0) })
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
    // From afar only once more what was set up here: a copy to the same place, and the end of it.
    let again = ask.post && matches!(what.as_str(), "copy" | "stop") || (ask.post && what == "close" && door.manage.safe.looked.lock().is_ok_and(|l| l.is_none()));
    if !at_home && !again { return Err(no(403, "That works only at the computer itself: the code and the copy open everything of yours.")); }
    let ok = || Ok(json!({ "ok": true }));
    let s = &door.manage.safe;
    let running = || s.job.lock().is_ok_and(|j| j.is_some());
    match (ask.post, what.as_str()) {
        (false, "places") => beside(move || places(&d, &root).map_err(|e| odd(&e))).await,
        (true, "place") => { let t = ask.text("path").to_string(); beside(move || { let p = typed(&t)?; Ok(place(&d, &p, &p.display().to_string(), 0)) }).await }
        (true, "code") => beside(move || { log::line("a new recovery code was made"); key::new_code(&d.places).and_then(|c| Ok(json!({ "name": key::called(&c)?, "code": c, "computer": platform::name() }))).map_err(|e| odd(&e)) }).await,
        (true, "confirm") => {
            let t = ask.text("code").to_string();
            beside(move || {
                let bad = |e: Fault| if key::is_slip(&e) { no(400, e.0) } else { odd(&e) };
                let name = key::called(&t).map_err(bad)?;
                // The older paper still counts. Typed here it would take the new code away again, and somebody would keep a paper that opens nothing.
                if let (Some(old), Some(new)) = (key::paper(&d.places, true).map_err(bad)?, key::paper(&d.places, false).map_err(bad)?) && name == old.name && name != new.name { return Err(no(403, format!("That is your older code, {name}. Type the new one. Its name is {}.", new.name))); }
                if key::confirm(&d.places, &t).map_err(bad)? { Ok(json!({ "ok": true })) } else { Err(no(403, "That isn't the code that was shown. Compare it with your paper once more, letter by letter.")) }
            }).await
        }
        (true, "copy") => {
            if running() { return Err(no(409, "A safety copy is being made or read. Wait until that is done, or stop it.")); }
            let t = if at_home { ask.text("to").to_string() } else { set_places(&root).first().map(|p| p.display().to_string()).ok_or_else(|| no(409, "Make the first copy at the computer itself. After that it works from here too."))? };
            let (to, total) = { let d = d.clone(); beside(move || target(&d, &root, &t)).await? };
            let w = Work::begin(door, "copy", "Copying your chats", false)?;
            w.total.store(total, SeqCst);
            tokio::task::spawn_blocking(move || { let v = make(&w, &d, &to); w.end(v); });
            ok()
        }
        (true, "auto") => {
            let (o, a) = (door.clone(), (ask.yes("on"), ask.text("every").to_string(), ask.text("to").trim().to_string()));
            beside(move || { set_fresh(&o, &d, a)?; first(&o, &d, true) }).await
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
            let w = Work::begin(door, "back", "Opening the copy", false)?;
            let (o, w2) = (door.clone(), w.clone());
            let door = door.clone();
            // A slip in the code is told right at the field. It goes on by itself: a page that is closed meanwhile takes its question with it,
            // and what had begun would never end.
            tokio::spawn(async move { let r = beside(move || {
                forget(&o);
                let dir = store_in(&typed(&p)?).ok_or_else(|| no(404, "There is no safety copy in that folder. Choose the folder whose name begins with \"Northstar safety copy\"."))?;
                if d.is_here(&dir) { return Err(no(400, "That is the store that Northstar uses right now, not a copy of it.")); }
                let r = d.look_into(&dir, &code, &|n| w2.step(n));
                if !matches!(r, Ok(Some(_))) { d.look_over(); }
                match r {
                    Ok(Some(them)) => Ok(Arc::new(Looked { dir, them })),
                    Ok(None) => Err(no(403, match dir.parent().and_then(about).and_then(|v| Some((v.get("code")?.as_i64()?, key::name(&v)))) { Some((t, n)) => format!("This code doesn't open that copy. It opens with the recovery code{} that you made on {}.", if n.is_empty() { n } else { format!(" named {n}") }, day(t)), None => "This code doesn't open that copy. It opens with the recovery code that counted when it was made.".into() })),
                    Err(e) if key::is_slip(&e) => Err(no(400, e.0)),
                    Err(e) if e.0 == NEWER => Err(no(409, "That copy comes from a newer Northstar. Update Northstar on this computer first.")),
                    Err(e) => { log::line(&format!("safety copy: {e}")); Err(if e.0 == STOPPED { no(409, "Stopped. Nothing was changed.") } else if disk_is_full(&e) { no(507, "There is not enough room on this computer to open that copy.") } else { no(409, "That copy can't be opened: it is damaged or not all there. If you have another one, try that.") }) }
                }
            }).await;
            match r {
                Err(e) => { w.end(Value::Null); Err(e) }
                Ok(l) => {
                    if let Ok(mut n) = door.manage.safe.looked.lock() { *n = Some(l.clone()); }
                    later(&door, &l);
                    let us = data(&door)?;
                    tokio::task::spawn_blocking(move || { let v = looking(&w, &us, &l); drop(l); w.end(v); });
                    Ok(json!({ "ok": true }))
                }
            } }).await.unwrap_or_else(|_| Err(no(500, "Northstar could not do that. Try again.")))
        }
        (true, "back") => {
            let l = s.looked.lock().ok().and_then(|l| l.clone()).ok_or_else(|| no(404, "Choose the copy once more."))?;
            let w = Work::begin(door, "back", "Bringing back what is missing", false)?;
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
    let code = key::paper(&d.places, true).map_err(|e| odd(&e))?;
    let mut ways = ways;
    if let Some(w) = ways.as_object_mut() { w.insert("paper".into(), code.is_some().into()); }
    let mut all = noted(&door.settings.root);
    let mut last = all.remove("last").unwrap_or_default();
    if let Some(o) = last.as_object_mut() { let older = o.get("code").and_then(Value::as_i64) != code.as_ref().map(|c| c.made); o.insert("older".into(), older.into()); }
    let job = s.now.lock().map(|n| n.clone()).unwrap_or_default();
    let (auto, next) = (all.remove("auto").unwrap_or_default(), fresh(&door.settings.root, code.as_ref().map(|c| c.made), now()).map(|f| f.2));
    let why = if next.is_some() { s.waits.lock().map(|w| w.0.clone()).unwrap_or_default() } else { String::new() };
    let auto = json!({ "on": next.is_some(), "every": auto.get("every").unwrap_or(&json!("week")), "to": auto.get("to").unwrap_or(&json!("")), "next": next, "why": why });
    Ok(json!({ "here": at_home, "ways": ways, "notices": d.notices(), "recovery": { "is": c.get("recovery"), "made": code.as_ref().map(|c| c.made), "name": code.map(|c| c.name).unwrap_or_default() }, "holds": { "chats": c.get("chats"), "memory": c.get("memory"), "gallery": c.get("gallery"), "bytes": c.get("bytes") }, "last": last, "job": job, "auto": auto }))
}
#[cfg(test)]
#[path = "safe_test.rs"]
mod tests;
