//! "Backup" (Settings): how the store is locked on this computer, the recovery code that opens a backup anywhere, the backup itself, and
//! restoring from one. It has two parts. The small one (chats, memory, settings) is a dated folder, and the newest few stay; the copy and the
//! look into one: data\safe.rs. The large one (gallery, projects, voices, models, engines) is one folder that is brought up to date: kept.rs.
//!
//!   GET  safe           { here, ways, notices, recovery, holds, last, job, auto, contents }   POST safe/code      a new recovery code, shown this once
//!   GET  safe/places    { places, need }: the other drives, and what is there                 POST safe/confirm   { code }: typed back
//!   POST safe/place     { path }: the same for a folder that somebody types                   POST safe/copy      { to }: now
//!   POST safe/pick      { pick }: what goes into a backup                                     POST safe/look      { path, code }: what is in one, and what of it is new here
//!   POST safe/auto      { on, every: day|week|month, to }: "Auto Backup"                      POST safe/back      { skip }: adds what is missing here
//!   POST safe/drop      { path }: deletes one                                                 POST safe/stop, safe/close
//!
//! All of it but how it stands is only for whoever sits at this computer. The code is in one answer and nowhere else: no log, no file, no
//! error and no news has it. The small part is always a new folder: it is written as "<name>.half" and gets its name when it was opened again
//! and is whole, so whatever has the name of a backup is one. Engine\manage\safe.json knows the last good one, the one that is being written,
//! what was picked, and which ones Northstar made by itself: of those the newest KEEP stay. One that somebody pressed for is never deleted
//! without a press. It also knows of each destination how its large part stands ("drives"): when it was last whole, and what went wrong since.
//!
//! "Auto Backup" has two dates, one for each part. When the large one fails the small one goes on as it was set. What can't work (a model that is
//! too big for the drive) is not tried again before something has changed; what may pass is tried after 1, 2, 4... hours, at most once a day.
use super::{Ask, No, Said, here, kept::{self, Kept, Pick}, move_in::{self, Goes, In, Part}, moving::{self, half, portable, rename, size}, no, own, swap::point};
use crate::{Door, data::{Data, Fault, Res, at, bring::Came, chats::write_whole, disk_is_full, gallery, json as text, key, list, now, read_file, safe::{Holds, NEWER, store_in}}, files, log, platform};
use serde_json::{Map, Value, json};
use std::{collections::HashSet, io, path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::SeqCst}}, time::{Duration, Instant}};

pub const NAME: &str = "Northstar backup";
const MARK: &str = kept::MARK;
const READ: &str = "READ ME.txt";
const STOPPED: &str = moving::STOPPED;
/// So much stays free on the drive that the copy goes to.
const LEFT: u64 = 20 << 20;
/// A copy that was opened with its code is closed again after an hour that nobody did anything with it.
const OPEN: Duration = Duration::from_secs(3600);
/// How many versions of the small part stay, of those that were made by themselves. Not final: the number is the owner's to decide. (The large
/// part: kept.rs, LARGE.)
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
    /// How often the small part has failed by itself, one after the other.
    fails: AtomicU32,
    /// When the destination was last asked whether the large part would fit now. Asking wakes a drive up.
    asked: Mutex<Option<Instant>>,
    wake: tokio::sync::Notify,
    /// How much there is of each kind, counted beside.
    sizes: Mutex<Sizes>,
}
#[derive(Default)]
struct Sizes { at: Option<Instant>, v: Value, counting: bool }
/// One that was opened with its code: the small part, the large one, or both.
struct Looked { dir: PathBuf, them: Option<Data>, kept: Option<Kept>, /// What can't be brought back, and why.
    left: Vec<String> }

/* ---------------- one at a time ---------------- */
/// `alone`: nobody pressed for it. Then what stood there before comes back when it is over.
struct Work { door: Arc<Door>, what: &'static str, alone: Option<Value>, stop: AtomicBool, done: AtomicU64, total: AtomicU64, said: Mutex<(String, Instant)>, _awake: Option<platform::Awake> }
impl Work {
    fn begin(door: &Arc<Door>, what: &'static str, says: &str, alone: bool) -> Result<Arc<Work>, No> {
        let mut j = door.manage.safe.job.lock().map_err(|_| no(500, "The operation failed. Restart Northstar."))?;
        if let Some(j) = &*j { return Err(no(409, match j.what { "copy" => "A backup is in progress.", _ => "A restore is in progress." })); }
        // Somebody is looking into a copy and hasn't decided yet.
        if alone && door.manage.safe.looked.lock().is_ok_and(|l| l.is_some()) { return Err(no(409, "A backup is open.")); }
        let w = Arc::new(Work { door: door.clone(), what, alone: alone.then(|| door.manage.safe.now.lock().map(|n| n.clone()).unwrap_or_default()), stop: AtomicBool::new(false), done: AtomicU64::new(0), total: AtomicU64::new(0), said: Mutex::new((says.into(), Instant::now())), _awake: platform::Awake::new("Northstar is making a backup") });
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
    fn end(&self, v: Value) {
        let s = &self.door.manage.safe;
        if let Ok(mut s) = s.sizes.lock() { s.at = None; }
        if let Ok(mut j) = s.job.lock() { *j = None; }
        tell(&self.door, self.alone.clone().unwrap_or(v));
    }
    fn failed(&self, e: &Fault, what: &str, kept: &str, full: &str) -> Value {
        if e.0 == STOPPED { return json!({ "do": self.what, "state": "stopped", "text": format!("Stopped. {kept}") }); }
        if let Some((_, t)) = kept::no_way(e) { return json!({ "do": self.what, "state": "failed", "error": t }); }
        log::line(&format!("backup, {}: {e}", self.what));
        json!({ "do": self.what, "state": "failed", "error": format!("{} {kept}", if disk_is_full(e) { full } else { what }), "details": e.0 })
    }
}
impl Goes for Work {
    fn door(&self) -> &Arc<Door> { &self.door }
    fn says(&self, t: &str) { Work::says(self, t) }
    fn step(&self, n: u64) -> io::Result<()> { Work::step(self, n) }
    fn total(&self, n: u64) { self.done.store(0, SeqCst); self.total.store(n, SeqCst); self.tell(); }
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
    kept::tidy(root);
    let Some(g) = noted(root).remove("going") else { return };
    let (to, alone) = (PathBuf::from(text::text(g.get("path"))), g.get("alone") == Some(&json!(true)));
    let good = whole(&to);
    if let Some(v) = &good {
        let _ = keep(root, &to, v);
        let at = to.parent().unwrap_or(&to);
        let _ = fine(root, at, last_of(&to, v));
        // With a large part picked the backup isn't whole yet: that one comes now.
        let pick = Pick::of(&noted(root));
        if pick.large() { let _ = half_done(root, at, &pick, CLOSED, &Fault(String::new()), 0); }
    }
    // The drive isn't there now: the next copy that goes there clears it away.
    let _ = clear_half(&half(&to));
    let _ = note(root, "going", Value::Null);
    if good.is_none() && !alone { tell(door, json!({ "do": "copy", "state": "failed", "error": "Northstar was closed during the backup. No data was changed. Start the backup again." })); }
}

/* ---------------- copies on a drive ---------------- */
/// What a copy says of itself. None: that folder isn't one, or isn't whole. Links are never followed: they can lead anywhere.
fn about(dir: &Path) -> Option<Value> {
    let real = |p: &Path, is: fn(&std::fs::Metadata) -> bool| std::fs::symlink_metadata(p).is_ok_and(|m| is(&m) && !platform::is_link(&m));
    if !dir.file_name()?.to_str()?.starts_with(NAME) || !real(dir, std::fs::Metadata::is_dir) || !real(&dir.join(MARK), |m| m.is_file() && m.len() < 1 << 16) { return None; }
    text::read(&std::fs::read(dir.join(MARK)).ok()?).map(|v| v.0).filter(|v| text::text(v.get("northstar")) == "backup")
}
/// The mark with a seal on it, and whether that seal is right. Everybody can read a mark and write into it; what it says of the date and the
/// computer is shown as true only after the recovery code has opened the key.
pub fn signed(k: &key::Key, mut v: Value) -> Res<Value> { let s = k.sign(&text::write(&v))?; if let Some(o) = v.as_object_mut() { o.insert("seal".into(), s.into()); } Ok(v) }
pub fn is_signed(k: &key::Key, v: &Value) -> bool {
    let mut v = v.clone();
    let Some(Value::String(s)) = v.as_object_mut().and_then(|o| o.shift_remove("seal")) else { return false };
    k.sign(&text::write(&v)).is_ok_and(|t| t == s)
}
fn whole(dir: &Path) -> Option<Value> { about(dir).filter(|v| v.get("made").and_then(Value::as_i64).is_some() && dir.extension().is_none_or(|e| e != "half")) }
fn last_of(dir: &Path, v: &Value) -> Value { json!({ "path": dir.display().to_string(), "place": place_name(dir), "at": v.get("made"), "code": v.get("code"), "name": key::name(v), "bytes": v.get("bytes"), "chats": v.get("chats") }) }
/// It is there, and good: that is written down before anything else is done.
fn keep(root: &Path, dir: &Path, v: &Value) -> Res<()> {
    let last = last_of(dir, v);
    change(root, |o| {
        o.insert("last".into(), last);
        if v.get("alone") == Some(&json!(true)) { let l = o.entry("alone").or_insert_with(|| json!([])); if let Some(l) = l.as_array_mut() { l.push(json!({ "path": dir.display().to_string(), "made": v.get("made") })); } }
    })
}
/// The small part is there: now the next one is due later.
fn fine(root: &Path, to: &Path, last: Value) -> Res<()> {
    let (at, to) = (to, to.display().to_string());
    change(root, |o| {
        know(o, at);
        if let Some(a) = o.get_mut("auto").and_then(Value::as_object_mut).filter(|a| text::text(a.get("to")) == to) { a.insert("made".into(), last.get("at").cloned().unwrap_or_default()); a.insert("code".into(), last.get("code").cloned().unwrap_or_default()); }
        o.insert("last".into(), last);
    })
}
const CLOSED: &str = "Northstar was closed during the backup.";
fn an_hour() -> u64 { a_day() / 24 }
/// How long until the next try: 1, 2, 4, 8, 16 hours, and then a day.
fn later_each_time(tries: u64) -> u64 { (an_hour() << tries.min(5)).min(a_day()) }
/// The large part isn't up to date at this destination, and why. That stays until it is, also over a start. `free`: what is free there now.
fn half_done(root: &Path, to: &Path, pick: &Pick, why: &str, e: &Fault, free: u64) -> Res<()> {
    let no_way = kept::no_way(e).map(|x| x.0).or_else(|| disk_is_full(e).then(|| free + (64 << 20)));
    change(root, |o| drive(o, to, |d| {
        let tries = d.get("half").filter(|h| h.get("pick") == Some(&Value::Object(pick.0.clone()))).and_then(|h| h.get("tries")).and_then(Value::as_u64).unwrap_or(0);
        // One that was cut off goes on as soon as Northstar runs again.
        let (next, until) = if why == CLOSED { (tries, 0) } else if e.0 == STOPPED { (tries, now() + a_day() as i64) } else { (tries + 1, now() + later_each_time(tries) as i64) };
        let kinds: Vec<&str> = kept::KINDS.iter().skip(1).filter(|k| pick.any(k.0)).map(|k| k.1).collect();
        d.insert("half".into(), json!({ "at": now(), "why": why, "kinds": kinds, "pick": pick.0, "stays": no_way.is_some(), "need": no_way.unwrap_or(0), "most": most(to), "tries": next, "until": until }));
    }))
}
/// The large part is up to date there.
fn whole_done(root: &Path, to: &Path, k: &kept::Wrote, m: &Value) -> Res<()> {
    change(root, |o| { know(o, to); drive(o, to, |d| { d.remove("half"); d.insert("large".into(), json!({ "made": m.get("made"), "code": m.get("code"), "checked": k.checked })); }); })
}
fn most(to: &Path) -> Option<u64> { moving::told("NORTHSTAR_TEST_LARGEST").or_else(|| platform::largest_file(to)) }
/// Deletes a copy, or half of one: only a folder with Northstar's own marker in it, and nothing that somebody has put beside it.
fn remove(dir: &Path) -> Result<(), No> {
    if about(dir).is_none() { return Err(no(404, "Not a Northstar backup. Nothing was deleted.")); }
    if !only_ours(dir)? { return Err(no(409, "The folder contains other files. Move them elsewhere first.")); }
    let not = |e: io::Error| no(409, format!("The backup could not be deleted. A file in it may be open. {e}"));
    // From here on it is no whole copy any more, however far this comes.
    let away = if dir.extension().is_some_and(|e| e == "half") { dir.to_path_buf() } else { let h = half(dir); rename(dir, &h).map_err(not)?; h };
    if away.join("Data").exists() { std::fs::remove_dir_all(away.join("Data")).map_err(not)?; }
    empty(&away).map_err(not)
}
/// What write_whole (data\chats.rs) had begun and was cut off in counts too.
fn only_ours(dir: &Path) -> Result<bool, No> {
    let ours = |n: &str| ["Data", READ, MARK].contains(&n) || (n.ends_with(".half") && [READ, MARK].iter().any(|o| n.starts_with(o)));
    Ok(list(dir).map_err(|e| no(409, format!("The folder could not be read. {e}")))?.iter().all(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(ours)))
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
/// The drive's own number. The tests write it into a file there.
fn volume(p: &Path) -> Option<String> {
    if cfg!(debug_assertions) && std::env::var("NORTHSTAR_TEST_DRIVES").is_ok() { return std::fs::read_to_string(p.join(".number")).ok(); }
    platform::volume(p)
}
/// What is remembered of a destination: the drive's number, and its name for the page while it is unplugged.
fn know(o: &mut Map<String, Value>, p: &Path) {
    let (number, label) = (volume(p), drives().iter().find(|d| p.starts_with(&d.path)).map(|d| d.name.clone()));
    drive(o, p, |d| {
        // Another drive: what was known of the large part was about the one before.
        if d.get("volume").is_some_and(|v| v.as_str() != number.as_deref()) { d.clear(); }
        d.insert("volume".into(), number.into());
        d.insert("label".into(), label.into());
    });
}
/// What is remembered of one destination.
fn drive(o: &mut Map<String, Value>, p: &Path, f: impl FnOnce(&mut Map<String, Value>)) {
    let all = o.entry("drives").or_insert_with(|| json!({}));
    if !all.is_object() { *all = json!({}); }
    if let Some(d) = all.as_object_mut().map(|l| l.entry(p.display().to_string()).or_insert_with(|| json!({}))) {
        if !d.is_object() { *d = json!({}); }
        if let Some(d) = d.as_object_mut() { f(d); }
    }
}
fn known(o: &Map<String, Value>, p: &Path, k: &str) -> Option<String> { o.get("drives")?.get(p.display().to_string())?.get(k)?.as_str().map(str::to_string) }
/// The drive that lies at this letter now isn't the one that the backups went to. Nobody would look for them there, and its owner would read the
/// name of this PC on it. Only somebody who picks it makes it the new one.
fn another(root: &Path, to: &Path) -> Result<(), No> {
    let was = known(&noted(root), to, "volume");
    if let (Some(a), Some(b)) = (was, volume(to)) && a != b { return Err(no(409, "A different drive is connected here. Connect the backup drive, or select this one as the new destination.")); }
    Ok(())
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
fn place(d: &Data, p: &Path, name: &str, total: u64) -> Value { json!({ "path": p.display().to_string(), "name": name, "free": free(p), "total": total, "same": same_disk(p, &d.places.data), "most": most(p), "copies": copies(d, p), "files": kept::at_place(p, &d.mark()) }) }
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
    if !p.is_absolute() || p.components().any(|c| c == std::path::Component::ParentDir) { return Err(no(400, "Enter the full path, starting with the drive, for example E:\\, or with \\\\ for a network location.")); }
    platform::no_windows();
    if !p.is_dir() { return Err(no(404, "Folder not found. Check that the drive is connected.")); }
    Ok(p)
}

/// Never on the drive that the data is on: when it fails, both would be gone.
fn elsewhere(d: &Data, to: &Path) -> Result<(), No> { if same_disk(to, &d.places.data) == Some(true) { Err(no(400, "Northstar's data is on this drive. A backup here would be lost together with it. Select another drive.")) } else { Ok(()) } }
/// Can a backup go there? The folder, and about how big the small part will be. The large one is counted when it begins (kept.rs).
fn target(d: &Data, root: &Path, t: &str, picked: bool) -> Result<(PathBuf, u64), No> {
    let pick = Pick::of(&noted(root));
    if !pick.any("store") && !pick.large() { return Err(no(400, "Nothing is selected. Select the contents of the backup first.")); }
    if key::paper(&d.places, true).map_err(|e| odd(&e))?.is_none() { return Err(no(409, NO_CODE)); }
    let to = typed(t)?;
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.into());
    if [&d.places.data, root].iter().any(|p| real(&to).starts_with(real(p))) { return Err(no(400, "This folder belongs to Northstar. Select another drive.")); }
    if real(&to).ancestors().any(|p| about(p).is_some() || kept::about(p).is_some()) { return Err(no(400, "This folder is a backup itself. Select the folder that contains it.")); }
    elsewhere(d, &to)?;
    if !picked { another(root, &to)?; }
    let (need, free) = (if pick.any("store") { d.safety_bytes().map_err(|e| odd(&e))? } else { 0 }, free(&to));
    if need > free { return Err(no(507, format!("Insufficient space: about {} required, {} available.", size(need), size(free)))); }
    Ok((to, need))
}

/* ---------------- making one ---------------- */
const NO_CODE: &str = "A recovery code is required first.";
/// Both parts, as far as they were picked and are wanted now. The small one comes first: it is what matters most, and quick. When the large one
/// fails after it, the small one counts all the same: `"small": true`.
fn make(w: &Work, d: &Data, to: &Path, (first, second): (bool, bool)) -> Value {
    let root = w.door.settings.root.clone();
    let pick = Pick::of(&noted(&root));
    let (first, second) = (first && pick.any("store"), second && pick.large());
    let mut v = json!({ "do": "copy", "state": "done", "place": place_name(&to.join(NAME)), "left": [] });
    let add = |v: &mut Value, l: Value| if let (Some(o), Value::Object(l)) = (v.as_object_mut(), l) { o.extend(l); };
    let write = |r: Res<()>| if let Err(e) = r { log::line(&format!("backup: {e}")); };
    if first {
        let s = small(w, d, to);
        if s.get("state") != Some(&json!("done")) { return s; }
        write(fine(&root, to, noted(&root).remove("last").unwrap_or_default()));
        if w.alone.is_some() && let Some(p) = s.get("path").and_then(Value::as_str) { clear_old(&root, d, Path::new(p)); }
        add(&mut v, s);
        add(&mut v, json!({ "small": true }));
    }
    if second {
        let had = noted(&root).get("drives").and_then(|l| l.get(to.display().to_string())?.get("half").cloned());
        write(half_done(&root, to, &pick, CLOSED, &Fault(String::new()), 0)); // until it is over: nobody can write that down when the power is gone
        match kept::write(w, d, to, &pick, free(to)) {
            Ok(Some(k)) => {
                log::line(&format!("backup: {} new in {}", size(k.new), k.dir.display()));
                let m = kept::about(&k.dir).unwrap_or_default();
                write(whole_done(&root, to, &k, &m));
                if !pick.any("store") { write(note(&root, "last", json!({ "path": k.dir.display().to_string(), "place": place_name(&k.dir), "at": m.get("made"), "code": m.get("code"), "name": key::name(&m) }))); }
                add(&mut v, json!({ "files": { "path": k.dir.display().to_string(), "new": k.new, "kinds": k.kinds }, "left": k.left, "code": m.get("code"), "name": key::name(&m), "checked": k.checked }));
            }
            r => {
                write(change(&root, |o| drive(o, to, |d| { d.remove("half"); if let Some(h) = had { d.insert("half".into(), h); } })));
                let e = match r { Err(e) => e, _ if first => return v, _ => return json!({ "do": "copy", "state": "failed", "error": "The selected contents are empty. No backup was made." }) };
                let mut f = w.failed(&e, "The backup failed.", if first { "Chats, memory and settings were backed up. The rest was not." } else { "No data was changed." }, "The destination drive is full.");
                let why = if e.0 == STOPPED { "The backup was stopped." } else { f.get("error").map_or("", |t| text::text(Some(t))) }.to_string();
                write(half_done(&root, to, &pick, &why.replace(" Chats, memory and settings were backed up. The rest was not.", "").replace(" No data was changed.", ""), &e, free(to)));
                add(&mut f, json!({ "small": first }));
                return f;
            }
        }
    }
    v
}
fn small(w: &Work, d: &Data, to: &Path) -> Value {
    let root = w.door.settings.root.clone();
    w.says("Backing up chats, memory and settings");
    // What an earlier try has left there, cut off by a power cut or a drive that was pulled out.
    for p in list(to).unwrap_or_default() { if p.extension().is_some_and(|e| e == "half") && about(&p).is_none_or(|v| text::text(v.get("store")) == d.mark()) { let _ = clear_half(&p); } }
    let t = platform::local(now());
    let name = format!("{NAME} {:04}-{:02}-{:02} {:02}{:02}", t.year, t.month, t.day, t.hour, t.minute);
    let Some(dir) = (1..100).map(|k| to.join(if k == 1 { name.clone() } else { format!("{name} ({k})") })).find(|p| !p.exists() && !half(p).exists()) else { return w.failed(&Fault("no name is free".into()), "The backup failed.", "", "") };
    let part = half(&dir);
    let r = (|| -> Res<(Holds, Value)> {
        note(&root, "going", json!({ "path": dir.display().to_string(), "alone": w.alone.is_some() }))?;
        at(&part, std::fs::create_dir(&part))?;
        write_whole(&part.join(MARK), json!({ "northstar": "backup", "whole": false, "store": d.mark() }).to_string().as_bytes())?;
        point("safe-begun");
        let h = d.safety_copy(&part.join("Data"), &|t| w.says(t), &|n| w.step(n))?;
        let v = json!({ "northstar": "backup", "format": 1, "made": now(), "computer": platform::name(), "version": crate::VERSION, "store": d.mark(), "alone": w.alone.is_some(), "code": h.code.made, "name": h.code.name, "chats": h.chats, "memory": h.memory, "gallery": h.gallery, "pictures": h.pictures, "bytes": h.bytes });
        let v = signed(&d.key, v)?;
        write_whole(&part.join(READ), read_me(&h).replace('\n', "\r\n").as_bytes())?;
        write_whole(&part.join(MARK), v.to_string().as_bytes())?;
        w.step(0)?;
        point("safe-checked");
        at(&dir, rename(&part, &dir))?;
        point("safe-named");
        keep(&root, &dir, &v)?;
        Ok((h, v))
    })();
    if r.is_err() && let Err((_, e)) = clear_half(&part) && part.exists() { log::line(&format!("backup: half of one stays in {}: {e}", part.display())); }
    let _ = note(&root, "going", Value::Null);
    match r {
        Ok((h, v)) => { log::line(&format!("backup: {} chats, {}, in {}", h.chats, size(h.bytes), dir.display())); json!({ "do": "copy", "state": "done", "path": dir.display().to_string(), "place": place_name(&dir), "bytes": h.bytes, "chats": h.chats, "memory": h.memory, "gallery": h.gallery, "lost": h.lost, "code": v.get("code"), "name": h.code.name }) }
        Err(e) => w.failed(&e, "The backup failed.", "No data was changed, and the incomplete backup was removed.", "The destination drive is full."),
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
        match remove(&p) { Ok(()) => log::line(&format!("backup: {} was deleted, {KEEP} newer ones are there", p.display())), Err((_, e)) => { log::line(&format!("backup: {} stays: {e}", p.display())); stay.push(v); } }
    }
    let _ = note(root, "alone", stay.into());
}

/* ---------------- "Auto Backup" ---------------- */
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
/// When each part is due there. None: it isn't picked.
struct Plan { every: String, to: PathBuf, small: Option<i64>, large: Option<i64>, /// Why the large one waits.
    half: Option<Value> }
impl Plan { fn next(&self) -> i64 { self.small.into_iter().chain(self.large).min().unwrap_or(i64::MAX) } }
fn plan(root: &Path, code: Option<i64>, now: i64) -> Option<Plan> {
    let (every, to, small) = fresh(root, code, now)?;
    let (o, n) = (noted(root), |v: &Value, k: &str| v.get(k).and_then(Value::as_i64));
    let (pick, step) = (Pick::of(&o), days(&every)?.saturating_mul(a_day() as i64));
    let d = o.get("drives").and_then(|l| l.get(to.display().to_string())).cloned().unwrap_or_default();
    let half = d.get("half").filter(|h| h.get("pick") == Some(&Value::Object(pick.0.clone()))).cloned();
    let large = match (&half, d.get("large")) {
        (Some(h), _) if h.get("stays") == Some(&json!(true)) => n(h, "at").filter(|t| *t <= now).map_or(now, |t| t.saturating_add(step)),
        (Some(h), _) => n(h, "until").filter(|t| *t <= now.saturating_add(a_day() as i64)).unwrap_or(now),
        // Picked anew since: what was wrong then may be right now.
        _ if d.get("half").is_some() => now,
        (None, Some(l)) => n(l, "made").filter(|m| *m <= now && n(l, "code") == code).map_or(now, |m| m.saturating_add(step)),
        _ => now,
    };
    Some(Plan { every, to, small: pick.any("store").then_some(small), large: pick.large().then_some(large), half })
}
/// Something has changed at a destination that the large part did not fit on.
fn fits_now(h: &Value, to: &Path) -> bool { match h.get("need").and_then(Value::as_u64) { Some(n) if n > 0 => free(to) >= n, _ => h.get("most").and_then(Value::as_u64) != most(to) } }
fn waits(door: &Door, why: &str, rest: Option<Duration>) { if let Ok(mut w) = door.manage.safe.waits.lock() { *w = (why.into(), rest.map(|r| Instant::now() + r)); } }
/// Somebody has set something: whatever waited is looked at again.
fn anew(door: &Door) { waits(door, "", None); door.manage.safe.fails.store(0, SeqCst); if let Ok(mut a) = door.manage.safe.asked.lock() { *a = None; } }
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
    let (d2, o) = (d.clone(), door.clone());
    let r = beside(move || {
        let t = now();
        let Some(p) = plan(&root, key::paper(&d2.places, true).map_err(|e| odd(&e))?.map(|p| p.made), t) else { return Ok(None) };
        let (small, mut large) = (p.small.is_some_and(|x| x <= t), p.large.is_some_and(|x| x <= t));
        // Both at once when the other one is due soon.
        if small && p.half.is_none() && p.large.is_some_and(|x| x <= t.saturating_add(days(&p.every).unwrap_or(1).saturating_mul(a_day() as i64) / 10)) { large = true; }
        platform::no_windows();
        if !large && let Some(h) = p.half.as_ref().filter(|h| h.get("stays") == Some(&json!(true))) {
            let ask = o.manage.safe.asked.lock().is_ok_and(|mut a| { let go = a.is_none_or(|a| a.elapsed() > Duration::from_millis(an_hour())); if go { *a = Some(Instant::now()); } go });
            large = ask && platform::connected(&p.to) && p.to.is_dir() && another(&root, &p.to).is_ok() && fits_now(h, &p.to);
        }
        if !small && !large { return Ok(None); }
        if !p.to.is_dir() { return Err(no(404, "Drive not connected.")); }
        target(&d2, &root, &p.to.display().to_string(), false).map(|(to, total)| Some((to, total, (small, large))))
    }).await;
    let (to, total, parts) = match r { Ok(Some(t)) => t, Ok(None) => return waits(door, "", None), Err((code, t)) => return waits(door, &t, (code == 507).then(|| Duration::from_millis(an_hour()))) };
    if let Some(e) = &door.engines {
        let busy = !e.now().holds.is_empty() || super::renew::busy(&crate::engines::routes::status(door, e).await);
        if busy { return waits(door, "Waiting for the current job to finish.", None); }
    }
    let Ok(w) = Work::begin(door, "copy", "Starting the backup", true) else { return }; // one is being made or read: a minute later
    w.total.store(total, SeqCst);
    waits(door, "", None);
    let door = door.clone();
    let _ = tokio::task::spawn_blocking(move || {
        let v = make(&w, &d, &to, parts);
        let fails = &door.manage.safe.fails;
        match text::text(v.get("state")) {
            "stopped" => waits(&door, "The last backup was stopped. Next attempt in 24 hours.", Some(Duration::from_millis(a_day()))),
            // When only the large part failed, its own date says when it is tried again.
            "done" => fails.store(0, SeqCst),
            _ if !parts.0 || v.get("small") == Some(&json!(true)) => fails.store(0, SeqCst),
            _ => waits(&door, text::text(v.get("error")), Some(Duration::from_millis(later_each_time(fails.fetch_add(1, SeqCst).into())))),
        }
        w.end(v);
    }).await;
}
fn set_fresh(door: &Door, d: &Data, ask: (bool, String, String, bool)) -> Result<(), No> {
    let (root, (on, every, to, picked)) = (&door.settings.root, ask);
    let was = noted(root).remove("auto").unwrap_or_default();
    let old = |k: &str| text::text(was.get(k)).to_string();
    let every = if every.is_empty() { old("every") } else { every };
    let every = if every.is_empty() { "week".into() } else { every };
    if days(&every).is_none() { return Err(no(400, "Unknown frequency. Use day, week or month.")); }
    // The drive may be in a drawer while only the days change.
    let to = if to.is_empty() || (to == old("to") && !picked) { old("to") } else if on { target(d, root, &to, true)?.0.display().to_string() } else { let p = typed(&to)?; elsewhere(d, &p)?; p.display().to_string() };
    if on && to.is_empty() { return Err(no(400, "Select a destination first.")); }
    if on && key::paper(&d.places, true).map_err(|e| odd(&e))?.is_none() { return Err(no(409, NO_CODE)); }
    // A copy that is there already counts, also one that somebody pressed for.
    let other = picked || to != old("to");
    let there = if !other { None } else { copies(d, Path::new(&to)).into_iter().find(|c| c.get("ours") == Some(&json!(true))) };
    change(root, |o| {
        if other {
            know(o, Path::new(&to));
            // The large part that is there counts too.
            let large = kept::at_place(Path::new(&to), &d.mark()).into_iter().find(|v| v.get("ours") == Some(&json!(true)));
            drive(o, Path::new(&to), |p| {
                p.remove("half");
                match large { Some(l) => p.insert("large".into(), json!({ "made": l.get("made"), "code": l.get("code"), "checked": l.get("checked") })), None => p.remove("large") };
            });
        }
        let a = o.entry("auto").or_insert_with(|| json!({}));
        if let Some(a) = a.as_object_mut() {
            if other { for k in ["made", "code"] { a.insert(k.into(), there.as_ref().and_then(|c| c.get(k)).cloned().unwrap_or_default()); } }
            for (k, v) in [("on", on.into()), ("every", every.into()), ("to", to.into())] { a.insert(k.into(), v); }
        }
    }).map_err(|e| odd(&e))?;
    anew(door);
    door.manage.safe.wake.notify_one();
    Ok(())
}
fn day(ms: i64) -> String { let t = platform::local(ms); format!("{:04}-{:02}-{:02}", t.year, t.month, t.day) }
fn read_me(h: &Holds) -> String {
    let (computer, today) = (platform::name(), day(now()));
    let code = if h.code.name.is_empty() { String::new() } else { format!(" {}", h.code.name) } + " created on " + &day(h.code.made);
    format!("NORTHSTAR BACKUP\n\nCreated on {today} on the PC {computer}.\n\nContents\n  {} chats with their pictures, {} memory notes, the settings, and the list of the gallery. Encrypted.\n  Gallery files, projects, voices, models and engines are in the folder \"{}\" beside this one,\n  if they were selected.\n\nRecovery code\n  Opens only with the recovery code{code} on the PC {computer}.\n  A code created later does not open this backup. Keep the code as long as this folder.\n\nTo restore\n  1. Install Northstar.\n  2. Connect this drive.\n  3. In Northstar: Settings, Backup, Restore.\n  4. Select this folder and enter the recovery code.\n  Items that are missing on the PC are added. Existing items are not changed.\n\nDo not change, rename or add files in this folder.\n", h.chats, h.memory, kept::NAME)
}

/* ---------------- bringing back ---------------- */
type Parts = Vec<(&'static str, Part)>;
/// Each kind after the other. It only ever adds, and whatever it has added is whole. `really`: false only looks what would come.
fn all(w: &Work, us: &Data, them: &Data, skip: &HashSet<String>, really: bool, parts: &mut Parts) -> Res<()> {
    let root = &w.door.settings.root;
    type One = fn(&Work, &Path, &Data, &Data, bool, &mut Part) -> Res<()>;
    const EACH: [(&str, &str, One); 4] = [("settings", "settings", settings), ("memory", "memory notes", notes), ("chats", "chats", talks), ("gallery", "gallery", pictures)];
    for (k, name, f) in EACH {
        if skip.contains(k) { continue; }
        w.says(&format!("{} {name}", if really { "Restoring" } else { "Reading" }));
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
    if full > 0 { p.n += full as u64 - 1; p.not(format!("{full} not added: Memory holds up to 200 notes. Delete some, then restore again.")); }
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
            Ok(Some((c, missing))) => { empty += missing; p.one(us.bring_chat_from(&c, really, "from a backup", missing > 0)?, 0); }
            Ok(None) => {}
            Err(e) if disk_is_full(&e) => return Err(e),
            Err(e) => { log::line(&format!("bring back: {id}: {e}")); p.not("A chat is damaged in this backup.".into()); }
        }
        point("safe-back");
    }
    if empty > 0 { p.left.push(format!("{empty} pictures in chats are missing in this backup.")); }
    w.total.store(0, SeqCst);
    Ok(())
}
/// The list of the gallery, when its files were not picked: an entry comes back when they are still here and no other has them.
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
    if gone > 0 { p.n += gone - 1; p.not(format!("{gone} entries without their files. The gallery was not selected for this backup.")); }
    if really { us.bring_gallery(&ready)?; }
    Ok(())
}
/// The words of an import, for a backup.
fn told(parts: &Parts) -> Vec<Value> {
    let mut l = move_in::told(parts);
    for t in l.iter_mut().filter_map(|p| p.get_mut("left")?.as_array_mut()).flatten() { if let Some(n) = t.as_str().map(|t| t.replace("in this file", "in this backup")) { *t = n.into(); } }
    l
}
const KEPT: &str = "No data was changed.";
/// The large part, as an import reads it.
fn large<'a>(w: &'a Work, us: &Arc<Data>, k: &'a Kept, really: bool) -> In<'a> {
    // Engines are programs: a mark that somebody has changed doesn't say where they fit.
    let t = |n: &str| text::text(k.mark.get(n).filter(|_| is_signed(&k.key, &k.mark))).to_string();
    In { w, d: us.clone(), root: w.door.settings.root.clone(), list: k.list(), names: k.names(), zip: Box::new(k), really, own: true, made_for: (t("engine"), t("gpu")), lively: false }
}
/// Both parts, one after the other. The gallery comes from the large one where that has it: its files come along.
fn both(w: &Work, us: &Arc<Data>, l: &Looked, skip: &HashSet<String>, really: bool, parts: &mut Parts) -> Res<Option<String>> {
    let mut less = skip.clone();
    if l.kept.as_ref().is_some_and(|k| k.has("gallery/")) { less.insert("gallery".into()); }
    if let Some(t) = &l.them { all(w, us, t, &less, really, parts)?; }
    let Some(k) = &l.kept else { return Ok(None) };
    let (mut i, mut own) = (large(w, us, k, really), Vec::new());
    let r = move_in::all(&mut i, skip, &mut own);
    let short = move_in::short_of(&i, &own);
    parts.extend(own.into_iter().filter(|p| p.1.n > 0 || p.1.bytes > 0));
    r.map(|()| short)
}
fn looking(w: &Work, us: &Arc<Data>, l: &Looked) -> Value {
    let mut parts = Vec::new();
    let short = match us.take_new().and_then(|_| both(w, us, l, &HashSet::new(), false, &mut parts)) { Ok(s) => s, Err(e) => return w.failed(&e, "The backup could not be read.", KEPT, "The disk of this PC is full.") };
    let v = l.dir.parent().and_then(about).or_else(|| about(&l.dir)).or_else(|| l.kept.as_ref().map(|k| k.mark.clone())).unwrap_or_default();
    // A store that lies there as a folder (store_in) has no mark of a backup.
    let sure = v.is_null() || l.them.as_ref().map(|t| &t.key).or(l.kept.as_ref().map(|k| &k.key)).is_some_and(|k| is_signed(k, &v)) && l.kept.as_ref().is_none_or(|k| is_signed(&k.key, &k.mark));
    let mut left = l.left.clone();
    if !sure { left.push("The date and PC name of this backup were changed after it was made. Its contents are verified separately.".into()); }
    let of = |k: &str| v.get(k).filter(|_| sure);
    json!({ "do": "back", "state": "looked", "path": l.dir.display().to_string(), "made": of("made"), "computer": of("computer"), "name": key::name(&v), "parts": told(&parts), "news": parts.iter().any(|p| p.1.new + p.1.beside > 0), "short": short, "left": left })
}
fn bring_back(w: &Work, us: &Arc<Data>, l: &Looked, skip: &HashSet<String>) -> Value {
    let (mut plan, mut parts) = (Vec::new(), Vec::new());
    let r = us.take_new().and_then(|_| {
        if let Some(t) = both(w, us, l, skip, false, &mut plan)? { return Err(Fault(format!("{}0 {t}", kept::ROOM))); }
        w.says("Backing up the current data");
        us.back_up_now()?;
        Goes::total(w, plan.iter().map(|p| p.1.bytes).sum());
        both(w, us, l, skip, true, &mut parts).map(|_| ())
    });
    moving::clear(&w.door);
    let mut v = match r { Ok(()) => json!({ "do": "back", "state": "done" }), Err(e) => w.failed(&e, "The restore failed.", "Items restored so far are complete. Existing data is unchanged.", "The disk of this PC is full.") };
    log::line(&format!("restore: {}", told(&parts).iter().map(|p| format!("{} {} new", text::text(p.get("key")), p.get("new").unwrap_or(&Value::Null))).collect::<Vec<_>>().join(", ")));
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
fn data(door: &Door) -> Result<Arc<Data>, No> { door.data.clone().ok_or_else(|| no(503, "The data store is unavailable.")) }
fn odd(e: &Fault) -> No { log::line(&format!("backup: {e}")); if disk_is_full(e) { no(507, "The disk of this PC is full.") } else { no(500, "The key of the data store could not be read or saved. No data was lost. Try again.") } }
/// Off the main loop: a drive that was asleep, or a chip, takes its time.
async fn beside<T: Send + 'static>(f: impl FnOnce() -> Result<T, No> + Send + 'static) -> Result<T, No> { tokio::task::spawn_blocking(f).await.unwrap_or_else(|_| Err(no(500, "The operation failed. Try again."))) }
pub async fn answer(door: &Arc<Door>, ask: &Ask<'_>) -> Said {
    if !own(door, ask.who) { return Err(no(403, "Only the owner of this PC can see that.")); }
    let what = ask.path.strip_prefix("safe").unwrap_or_default().trim_start_matches('/').to_string();
    let (d, root, at_home) = (data(door)?, door.settings.root.clone(), here(ask.who));
    if !ask.post && what.is_empty() { let o = door.clone(); return beside(move || first(&o, &d, at_home)).await; }
    // From afar only once more what was set up here: a copy to the same place, and the end of it.
    let again = ask.post && matches!(what.as_str(), "copy" | "stop") || (ask.post && what == "close" && door.manage.safe.looked.lock().is_ok_and(|l| l.is_none()));
    if !at_home && !again { return Err(no(403, "Available only on the PC that runs Northstar.")); }
    let ok = || Ok(json!({ "ok": true }));
    let s = &door.manage.safe;
    let running = || s.job.lock().is_ok_and(|j| j.is_some());
    match (ask.post, what.as_str()) {
        (false, "places") => beside(move || places(&d, &root).map_err(|e| odd(&e))).await,
        (true, "place") => { let t = ask.text("path").to_string(); beside(move || { let p = typed(&t)?; elsewhere(&d, &p)?; Ok(place(&d, &p, &p.display().to_string(), 0)) }).await }
        (true, "code") => beside(move || { log::line("a new recovery code was made"); key::new_code_for(&d.places, &d.key).and_then(|c| Ok(json!({ "name": key::called(&c)?, "code": c, "computer": platform::name() }))).map_err(|e| odd(&e)) }).await,
        (true, "confirm") => {
            let t = ask.text("code").to_string();
            beside(move || {
                let bad = |e: Fault| if key::is_slip(&e) { no(400, e.0) } else { odd(&e) };
                let name = key::called(&t).map_err(bad)?;
                // The older paper still counts. Typed here it would take the new code away again, and somebody would keep a paper that opens nothing.
                if let (Some(old), Some(new)) = (key::paper(&d.places, true).map_err(bad)?, key::paper(&d.places, false).map_err(bad)?) && name == old.name && name != new.name { return Err(no(403, format!("This is the previous code, {name}. Enter the new one, {}.", new.name))); }
                let before = key::paper(&d.places, true).map_err(bad)?.filter(|o| o.name != name);
                if key::confirm_for(&d.places, &d.key, &t).map_err(bad)? {
                    // Settings > Backup shows it until Northstar is started again: whoever finds a new code that they didn't make should know it before the day they need theirs.
                    if let Some(old) = before { d.notice(format!("A new recovery code, {name}, was created on {}. The previous code, {}, no longer works on this PC. If this wasn't you, change your password and create another code.", day(now()), old.name)); }
                    Ok(json!({ "ok": true }))
                } else { Err(no(403, "The code does not match. Compare it with the saved code.")) }
            }).await
        }
        (true, "copy") => {
            if running() { return Err(no(409, "A backup or restore is in progress.")); }
            let t = if at_home { ask.text("to").to_string() } else { set_places(&root).first().map(|p| p.display().to_string()).ok_or_else(|| no(409, "The first backup must be made on this PC. Later ones can be started remotely."))? };
            let picked = at_home && ask.yes("picked");
            let (to, total) = { let d = d.clone(); beside(move || target(&d, &root, &t, picked)).await? };
            let w = Work::begin(door, "copy", "Starting the backup", false)?;
            w.total.store(total, SeqCst);
            tokio::task::spawn_blocking(move || { let v = make(&w, &d, &to, (true, true)); anew(&w.door); w.end(v); });
            ok()
        }
        (true, "pick") => {
            let p = ask.body.get("pick").and_then(Pick::read).ok_or_else(|| no(400, "Unknown backup contents."))?;
            let o = door.clone();
            beside(move || { note(&root, "pick", Value::Object(p.0)).map_err(|e| odd(&e))?; anew(&o); o.manage.safe.wake.notify_one(); first(&o, &d, true) }).await
        }
        (true, "auto") => {
            let (o, a) = (door.clone(), (ask.yes("on"), ask.text("every").to_string(), ask.text("to").trim().to_string(), ask.yes("picked")));
            beside(move || { set_fresh(&o, &d, a)?; first(&o, &d, true) }).await
        }
        (true, "drop") => {
            if running() { return Err(no(409, "A backup or restore is in progress.")); }
            let p = PathBuf::from(ask.text("path"));
            let o = door.clone();
            beside(move || {
                if o.manage.safe.looked.lock().is_ok_and(|l| l.as_ref().is_some_and(|l| l.dir.starts_with(&p) || l.kept.as_ref().is_some_and(|k| k.dir == p))) { forget(&o); tell(&o, Value::Null); }
                let stay = if kept::about(&p).is_some() { kept::remove(&p).map_err(|e| no(409, format!("The backup could not be deleted. A file in it may be open. {e}")))? } else { remove(&p)?; 0 };
                log::line(&format!("backup: {} was deleted", p.display()));
                // The newest one that is left there is the last one now.
                if noted(&root).get("last").is_some_and(|l| text::text(l.get("path")) == p.display().to_string()) {
                    let next = copies(&d, p.parent().unwrap_or(&p)).into_iter().find(|v| v.get("ours") == Some(&Value::Bool(true))).map(|v| PathBuf::from(text::text(v.get("path"))));
                    note(&root, "last", next.and_then(|n| Some(last_of(&n, &whole(&n)?))).unwrap_or_default()).map_err(|e| odd(&e))?;
                }
                Ok(json!({ "ok": true, "kept": stay }))
            }).await
        }
        (true, "look") => {
            let (p, code) = (ask.text("path").to_string(), ask.text("code").to_string());
            let w = Work::begin(door, "back", "Opening the backup", false)?;
            let (o, w2) = (door.clone(), w.clone());
            let door = door.clone();
            // A slip in the code is told right at the field. It goes on by itself: a page that is closed meanwhile takes its question with it,
            // and what had begun would never end.
            tokio::spawn(async move { let r = beside(move || {
                forget(&o);
                let p = typed(&p)?;
                let opened = |r: Res<bool>| match r {
                    Ok(true) => Ok(()),
                    Ok(false) => Err(no(403, match about(&p).or_else(|| kept::about(&p)).and_then(|v| Some((v.get("code")?.as_i64()?, key::name(&v)))) { Some((t, n)) => format!("This code does not open that backup. It opens with the recovery code{} created on {}.", if n.is_empty() { n } else { format!(" {n}") }, day(t)), None => "This code does not open that backup. It opens with the recovery code that was valid when it was made.".into() })),
                    Err(e) if key::is_slip(&e) => Err(no(400, e.0)),
                    Err(e) if e.0 == NEWER => Err(no(409, "This backup was made by a newer version of Northstar. Update Northstar on this PC first.")),
                    Err(e) => { log::line(&format!("backup: {e}")); Err(if e.0 == STOPPED { no(409, "Stopped. No data was changed.") } else if disk_is_full(&e) { no(507, "Insufficient disk space on this PC to open the backup.") } else { no(409, "The backup could not be opened: it is damaged or incomplete.") }) }
                };
                // The large part alone.
                if kept::about(&p).is_some() {
                    let mut k = None;
                    opened(Kept::open(&p, &code).map(|o| { k = o; k.is_some() }))?;
                    let left = k.as_ref().map(|k| k.left.clone()).unwrap_or_default();
                    return Ok(Arc::new(Looked { dir: p, them: None, kept: k, left }));
                }
                let dir = store_in(&p).ok_or_else(|| no(404, "No backup found in this folder. Select a folder whose name begins with \"Northstar backup\"."))?;
                if d.is_here(&dir) { return Err(no(400, "This is the data store in use, not a backup.")); }
                let mut them = None;
                let r = d.look_into(&dir, &code, &|n| w2.step(n)).map(|o| { them = o; them.is_some() });
                if them.is_none() { d.look_over(); }
                opened(r)?;
                // The large part of the same store lies beside it.
                let store = about(&p).map(|v| text::text(v.get("store")).to_string()).unwrap_or_default();
                let beside = p.parent().and_then(|at| kept::at_place(at, &store).into_iter().find(|v| v.get("ours") == Some(&json!(true)))).map(|v| PathBuf::from(text::text(v.get("path"))));
                let (mut kept, mut left) = (None, Vec::new());
                if let Some(b) = beside { match Kept::open(&b, &code) {
                    Ok(Some(k)) => { left.clone_from(&k.left); kept = Some(k); }
                    Ok(None) => left.push(format!("Gallery, projects, voices, models and engines open with the newer recovery code{}. Restore them from \"{}\".", kept::about(&b).map(|v| key::name(&v)).filter(|n| !n.is_empty()).map(|n| format!(" {n}")).unwrap_or_default(), b.file_name().unwrap_or_default().to_string_lossy())),
                    Err(e) => { log::line(&format!("backup: {e}")); left.push("Gallery, projects, voices, models and engines could not be read in this backup.".into()); }
                } }
                Ok(Arc::new(Looked { dir, them, kept, left }))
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
            } }).await.unwrap_or_else(|_| Err(no(500, "The operation failed. Try again.")))
        }
        (true, "back") => {
            let l = s.looked.lock().ok().and_then(|l| l.clone()).ok_or_else(|| no(404, "Select the backup again."))?;
            let w = Work::begin(door, "back", "Restoring missing items", false)?;
            let (o, rt) = (door.clone(), tokio::runtime::Handle::current());
            let skip: HashSet<String> = ask.body.get("skip").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
            tokio::task::spawn_blocking(move || {
                let v = bring_back(&w, &d, &l, &skip);
                drop(l);
                if v.get("state") == Some(&json!("done")) { forget(&o); }
                // The old gateway reads its settings and models again, and gives the notes to Code.
                rt.spawn(async move { crate::gateway::rules_again(&o); o.tell("/gw/inside/models", &json!({})).await; super::storage::changed(&o); });
                w.end(v);
            });
            ok()
        }
        (true, "stop") => { if let Ok(j) = s.job.lock() && let Some(j) = &*j { j.stop.store(true, SeqCst); } ok() }
        (true, "close") => {
            if running() { return Err(no(409, "Still in progress. Stop it first.")); }
            let o = door.clone();
            beside(move || { forget(&o); tell(&o, Value::Null); Ok(json!({ "ok": true })) }).await
        }
        _ => Err(no(404, "not found")),
    }
}
/// How it stands. No drive is touched for it: one that sleeps would hold the page up.
fn first(door: &Arc<Door>, d: &Arc<Data>, at_home: bool) -> Said {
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
    let label = |all: &Map<String, Value>, p: &str| known(all, Path::new(p), "label");
    if let Some(o) = last.as_object_mut() && let Some(p) = Path::new(text::text(o.get("path"))).parent().map(|p| p.display().to_string()) { if let Some(l) = label(&all, &p) { o.insert("label".into(), l.into()); } o.insert("to".into(), p.into()); }
    let job = s.now.lock().map(|n| n.clone()).unwrap_or_default();
    // What the last one lacks, and since when every file of it was read again. Nothing of it while one is being made.
    let runs = s.job.lock().is_ok_and(|j| j.as_ref().is_some_and(|j| j.what == "copy"));
    if let Some(o) = last.as_object_mut() {
        let d = all.get("drives").and_then(|l| l.get(text::text(o.get("to")))).cloned().unwrap_or_default();
        let half = d.get("half").filter(|_| !runs).map(|h| json!({ "kinds": h.get("kinds"), "why": h.get("why") }));
        let checked = match d.get("large") { Some(l) => l.get("checked").cloned(), None => o.get("at").cloned() };
        o.insert("checked".into(), checked.filter(|_| half.is_none()).unwrap_or_default());
        o.insert("half".into(), half.unwrap_or_default());
    }
    let plan = plan(&door.settings.root, code.as_ref().map(|c| c.made), now());
    let (auto, next) = (all.remove("auto").unwrap_or_default(), plan.as_ref().map(Plan::next));
    let mut why = if next.is_some() { s.waits.lock().map(|w| w.0.clone()).unwrap_or_default() } else { String::new() };
    if why.is_empty() && let Some(h) = plan.as_ref().and_then(|p| p.half.as_ref()) && h.get("stays") == Some(&json!(true)) && !runs { why = format!("{} can't be backed up to this destination at the moment. Auto Backup tries again when the selection or the free space changes.", kinds_of(h)); }
    let auto = json!({ "on": next.is_some(), "every": auto.get("every").unwrap_or(&json!("week")), "to": auto.get("to").unwrap_or(&json!("")), "label": label(&all, text::text(auto.get("to"))), "away": auto.get("to").and_then(Value::as_str).is_some_and(|t| !t.is_empty() && !platform::connected(Path::new(t))), "next": next, "why": why });
    Ok(json!({ "here": at_home, "ways": ways, "notices": d.notices(), "recovery": { "is": c.get("recovery"), "made": code.as_ref().map(|c| c.made), "name": code.map(|c| c.name).unwrap_or_default() }, "holds": { "chats": c.get("chats"), "memory": c.get("memory"), "gallery": c.get("gallery"), "bytes": c.get("bytes") }, "last": last, "job": job, "auto": auto, "contents": contents(door, d, noted(&door.settings.root)) }))
}
fn kinds_of(h: &Value) -> String { h.get("kinds").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ") }
/// How much there is of each kind: counted beside, because the engines alone have tens of thousands of files.
fn contents(door: &Arc<Door>, d: &Arc<Data>, noted: Map<String, Value>) -> Value {
    let (v, counting) = match door.manage.safe.sizes.lock() {
        Ok(mut s) => {
            if !s.counting && s.at.is_none_or(|t| t.elapsed() > Duration::from_secs(300)) {
                s.counting = true;
                let (o, d) = (door.clone(), d.clone());
                std::thread::spawn(move || {
                    let store = json!({ "key": "store", "name": kept::KINDS.first().map(|k| k.1), "n": d.chat_ids().map_or(0, |l| l.len()).max(1), "bytes": d.safety_bytes().unwrap_or(0) });
                    let v = match kept::lots(&o, &d) {
                        Ok((l, _)) => std::iter::once(store).chain(l.iter().map(|l| json!({ "key": l.key, "name": kept::KINDS.iter().find(|k| k.0 == l.key).map(|k| k.1), "n": l.n, "bytes": l.bytes(), "items": if l.key == "gallery" { Value::Null } else { l.things.iter().filter(|t| t.id != "tools").map(|t| json!({ "id": t.id, "name": t.name, "bytes": t.bytes })).collect::<Vec<_>>().into() } }))).collect::<Vec<_>>().into(),
                        Err(e) => { log::line(&format!("backup: {e}")); Value::Null }
                    };
                    if let Ok(mut s) = o.manage.safe.sizes.lock() { *s = Sizes { at: Some(Instant::now()), v, counting: false }; }
                });
            }
            (s.v.clone(), s.counting && s.v.is_null())
        }
        Err(_) => (Value::Null, false),
    };
    json!({ "counting": counting, "kinds": if v.is_null() { json!([]) } else { v }, "pick": Pick::of(&noted).0, "keeps": { "small": KEEP, "large": kept::LARGE } })
}
#[cfg(test)]
#[path = "safe_test.rs"]
mod tests;
