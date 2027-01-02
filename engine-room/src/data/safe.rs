//! A safety copy of the store on another disk, and the look into one (manage/safe.rs is the page's side of it).
//!
//!   <folder>\Data\northstar.db               a consistent copy of the database, whole at one moment, sealed as here
//!   <folder>\Data\northstar.key              its key, which only the recovery code opens. Once more in Data\backups
//!   <folder>\Data\attachments, unreadable    the sealed files beside it
//!
//! Nobody waits meanwhile: the database is copied through a connection of its own. The files go first and once more after the database, so
//! that every picture the copied database knows is there, also one that came or went in the middle.
//! It counts only after it was opened again where it lies: every page of the database, every file, and how much is in it.
use super::{Data, Fault, Places, Res, STEPS, at, check, chats::{self, PLACE}, connect, key, list, read_file, version, Bad};
use rusqlite::{Connection, OpenFlags};
use std::{fs::File, io::Write, path::{Path, PathBuf}, sync::{Mutex, atomic::{AtomicBool, Ordering::SeqCst}}, time::Duration};

/// So many more bytes are done. An error stops everything.
pub type Step<'a> = &'a (dyn Fn(u64) -> std::io::Result<()> + Sync);
const BESIDE: [&str; 2] = [PLACE, "unreadable"];
/// What the page says about it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Holds { pub chats: i64, pub memory: i64, pub gallery: i64, pub pictures: u64, /// Sealed files that were damaged here already. They are not in the copy.
    pub lost: u64, pub bytes: u64, /// The recovery code that opens it.
    pub code: key::Paper }

/// How many rows each list has.
fn rows(c: &Connection) -> Res<Vec<i64>> { ["chats", "messages", "attachments", "memory", "settings", "gallery", "deleted"].iter().map(|t| Ok(c.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0))?)).collect() }
/// Opens a database only to look at it: nothing is written beside it.
fn looks(f: &Path, k: &key::Key) -> Res<Connection> {
    let c = Connection::open_with_flags(f, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    c.execute_batch(&k.pragma()).map_err(|_| Fault("the key was not taken".into()))?;
    Ok(c)
}
/// Every sealed file beside a database, from its folder: attachments/ab/ab12.
fn sealed(data: &Path) -> Res<Vec<(String, u64)>> {
    let (mut l, mut todo) = (Vec::new(), BESIDE.map(String::from).to_vec());
    while let Some(d) = todo.pop() {
        for p in list(&data.join(&d))? {
            let (Ok(m), Some(n)) = (std::fs::symlink_metadata(&p), p.file_name().and_then(|n| n.to_str())) else { continue };
            let n = format!("{d}/{n}");
            // Half a file, or one that was put aside, is none of them.
            if m.is_dir() { todo.push(n); } else if m.is_file() && !["half", "damaged"].iter().any(|e| p.extension().is_some_and(|x| x == *e)) { l.push((n, m.len())); }
        }
    }
    l.sort();
    Ok(l)
}
fn sync(f: &Path) -> Res<()> { at(f, File::options().write(true).open(f).and_then(|f| f.sync_all())) }

impl Data {
    /// Whose store it is. It says nothing else.
    pub fn mark(&self) -> String { self.key.mark() }
    /// For what is encrypted beside the store in a backup (manage\kept.rs).
    pub fn own_key(&self) -> &key::Key { &self.key }
    /// About how many bytes a copy has.
    pub fn safety_bytes(&self) -> Res<u64> {
        let n = |e: &str| std::fs::metadata(self.places.db().with_extension(e)).map_or(0, |m| m.len());
        Ok(n("db") + n("db-wal") + sealed(&self.places.data)?.iter().map(|f| f.1).sum::<u64>())
    }
    /// A copy for `to`, a folder that is empty. When this is over the copy has been opened again, and is good.
    pub fn safety_copy(&self, to: &Path, says: &dyn Fn(&str), step: Step) -> Res<Holds> {
        let (paper, code) = key::for_paper(&self.places, &self.key)?.ok_or_else(|| Fault("there is no recovery code that was checked".into()))?;
        at(to, std::fs::create_dir_all(to.join("backups")))?;
        let mut lost = Vec::new();
        self.beside(to, &mut lost, step)?;
        crate::manage::swap::point("safe-files");
        let there = self.database(&to.join("northstar.db"), step)?;
        crate::manage::swap::point("safe-database");
        self.beside(to, &mut lost, step)?;
        for f in [to.join("northstar.key"), to.join("backups").join("northstar.key")] { chats::write_whole(&f, &paper)?; }
        spoil(to);
        says("Checking the copy");
        self.good(to, &paper, there, &lost, step).map(|h| Holds { code, ..h })
    }
    /// The sealed files that aren't there yet. Each is opened first: a copy of a damaged one helps nobody.
    fn beside(&self, to: &Path, lost: &mut Vec<String>, step: Step) -> Res<()> {
        for (n, bytes) in sealed(&self.places.data)? {
            let new = to.join(&n);
            if std::fs::metadata(&new).is_ok_and(|m| m.len() == bytes) || lost.contains(&n) { continue; }
            let Some(b) = read_file(&self.places.data.join(&n))? else { continue }; // gone meanwhile: nothing needs it any more
            if self.key.open(&n, &b).is_none() { lost.push(n); step(bytes)?; continue; }
            if let Some(d) = new.parent() { at(d, std::fs::create_dir_all(d))?; }
            crate::manage::moving::wrote(b.len())?;
            at(&new, File::create(&new).and_then(|mut f| { f.write_all(&b)?; f.sync_all() }))?;
            step(bytes)?;
        }
        Ok(())
    }
    /// The database as it is at one moment. The answer: how many rows its lists had right before and right after.
    fn database(&self, to: &Path, step: Step) -> Res<[Vec<i64>; 2]> {
        let c = connect(&self.places.db(), &self.key)?;
        let name = to.to_str().ok_or_else(|| Fault(format!("{}: a folder name that can't be written", to.display())))?;
        let (stop, over, why) = (c.get_interrupt_handle(), AtomicBool::new(false), Mutex::new(None));
        let before = rows(&c)?;
        // How far it is shows in how big the new file is. A press on Stop ends it from outside.
        let r = std::thread::scope(|s| {
            let watch = s.spawn(|| {
                let mut told = 0;
                loop {
                    let last = over.load(SeqCst);
                    let now = std::fs::metadata(to).map_or(0, |m| m.len());
                    if let Err(e) = step(now.saturating_sub(told)) { if let Ok(mut w) = why.lock() { *w = Some(e.to_string()); } stop.interrupt(); return; }
                    told = told.max(now);
                    if last { return; }
                    std::thread::park_timeout(Duration::from_millis(100));
                }
            });
            let r = c.execute("VACUUM INTO ?1", [name]);
            over.store(true, SeqCst);
            watch.thread().unpark();
            r
        });
        if let Some(w) = why.into_inner().ok().flatten() { return Err(Fault(w)); }
        r?;
        crate::manage::moving::wrote(std::fs::metadata(to).map_or(0, |m| m.len() as usize))?;
        sync(to)?;
        Ok([before, rows(&c)?])
    }
    /// Opens it where it lies. Anything that isn't as it should be is an error, and then nobody calls it a copy.
    fn good(&self, dir: &Path, paper: &[u8], [before, after]: [Vec<i64>; 2], lost: &[String], step: Step) -> Res<Holds> {
        let no = |t: String| Fault(format!("the copy is not good: {t}"));
        for f in [dir.join("northstar.key"), dir.join("backups").join("northstar.key")] { if read_file(&f)?.as_deref() != Some(paper) { return Err(no(format!("{} is not what was written", f.display()))); } }
        let db = dir.join("northstar.db");
        if key::whose(&self.key, &db)? != key::Whose::Ours { return Err(no("its database has another key".into())); }
        let c = looks(&db, &self.key)?;
        check(&c).map_err(|e| no(match e { Bad::Damaged(t) => t, Bad::Now(e) => e.0 }))?;
        if version(&c)? != STEPS.len() { return Err(no("its database is of another version".into())); }
        let has = rows(&c)?;
        // Something can be saved while it is copied: then the copy has what was there at a moment in between.
        if has.len() != before.len() || has.iter().zip(before.iter().zip(&after)).any(|(n, (a, b))| n < a.min(b) || n > a.max(b)) { return Err(no(format!("it holds {has:?}, and here were {before:?} and then {after:?}"))); }
        let mut h = Holds { lost: lost.len() as u64, bytes: std::fs::metadata(&db).map_or(0, |m| m.len()), ..Holds::default() };
        for (n, bytes) in sealed(dir)? {
            let b = read_file(&dir.join(&n))?.ok_or_else(|| no(format!("{n} is gone")))?;
            if self.key.open(&n, &b).is_none() { return Err(no(format!("{n} is damaged"))); }
            h.bytes += bytes;
            h.pictures += u64::from(n.starts_with(PLACE));
            step(0)?;
        }
        // Every picture that a message shows, except one that is missing here too.
        for n in c.prepare("SELECT DISTINCT file FROM attachments")?.query_map([], |r| r.get::<_, String>(0))? {
            let n = format!("{PLACE}/{}", n?);
            if !dir.join(&n).is_file() && !lost.contains(&n) { if self.places.data.join(&n).is_file() { return Err(no(format!("{n} is missing"))); } h.lost += 1; }
        }
        let live = |t: &str| -> Res<i64> { Ok(c.query_row(&format!("SELECT count(*) FROM {t} t WHERE NOT EXISTS(SELECT 1 FROM deleted d WHERE d.kind = '{t}' AND d.item = t.n)"), [], |r| r.get(0))?) };
        (h.chats, h.memory, h.gallery) = (live("chats")?, live("memory")?, live("gallery")?);
        Ok(h)
    }

    /* ---- the look into one ---- */
    /// Is this the store that is in use?
    pub fn is_here(&self, dir: &Path) -> bool { matches!((std::fs::canonicalize(dir), std::fs::canonicalize(&self.places.data)), (Ok(a), Ok(b)) if a == b) }
    /// A copy, opened with the code of its paper, to read what is in it. Nothing in its folder is changed: the database is read from a second
    /// copy, in this store's own folder, sealed as it is. None: the code doesn't open it.
    pub fn look_into(&self, dir: &Path, code: &str, step: Step) -> Res<Option<Data>> {
        let own = self.places.data.join(LOOK);
        let places = Places { data: dir.into(), config: own.join("none"), chats: own.join("none"), studio: own.join("none"), pictures: own.join("none"), feed: own.join("none"), voices: own.join("none") };
        let Some(k) = key::by_paper(&places, code)? else { return Ok(None) };
        self.look_over();
        at(&own, std::fs::create_dir_all(&own))?;
        let mine = at(&own, File::create(own.join("in-use")))?;
        // A copy that somebody made by hand can have the database's log beside it.
        for e in ["northstar.db", "northstar.db-wal"] {
            let from = dir.join(e);
            if !from.is_file() { if e.ends_with("db") { return Err(Fault(format!("{} is missing", from.display()))); } continue; }
            step(0)?;
            let to = own.join(e);
            at(&from, std::fs::copy(&from, &to))?;
            // Off a disk that can only be read, the new file can't be written either.
            #[allow(clippy::permissions_set_readonly_false)]
            if let Ok(m) = std::fs::metadata(&to) && m.permissions().readonly() { let mut r = m.permissions(); r.set_readonly(false); at(&to, std::fs::set_permissions(&to, r))?; }
        }
        let db = own.join("northstar.db");
        if key::whose(&k, &db)? != key::Whose::Ours { return Err(Fault("the database in it was made with another key, or its beginning is damaged".into())); }
        let mut c = connect(&db, &k)?;
        check(&c).map_err(|e| match e { Bad::Damaged(t) => Fault(format!("the database in it is damaged: {t}")), Bad::Now(e) => e })?;
        if version(&c)? > STEPS.len() { return Err(Fault(NEWER.into())); }
        super::up_to_date(&mut c)?;
        Ok(Some(Data { places, key: k, db: Mutex::new(c), notices: Mutex::default(), fed: Mutex::default(), marks: Mutex::default(), writing: Mutex::default(), held: Mutex::default(), turns: Mutex::default(), looks: true, _mine: mine }))
    }
    /// What a look has left behind.
    pub fn look_over(&self) { let _ = std::fs::remove_dir_all(self.places.data.join(LOOK)); }
}
const LOOK: &str = "from-a-copy";
/// The words of a copy that this version can't read.
pub const NEWER: &str = "it comes from a newer Northstar";
/// Where the store lies in the folder that somebody has picked: in Data, or right there when a person has made the copy.
pub fn store_in(dir: &Path) -> Option<PathBuf> { [dir.join("Data"), dir.to_path_buf()].into_iter().find(|d| d.join("northstar.db").is_file() && (d.join("northstar.key").is_file() || d.join("backups").join("northstar.key").is_file())) }
/// Only for the tests: something in the copy is damaged between writing it and looking at it (NORTHSTAR_TEST_SPOIL).
fn spoil(dir: &Path) {
    let Some(what) = std::env::var("NORTHSTAR_TEST_SPOIL").ok().filter(|_| cfg!(debug_assertions)) else { return };
    let f = match what.as_str() { "database" => dir.join("northstar.db"), "key" => dir.join("backups").join("northstar.key"), _ => match sealed(dir).ok().and_then(|l| l.into_iter().next()) { Some((n, _)) => dir.join(n), None => return } };
    if what == "gone" { let _ = std::fs::remove_file(&f); return; }
    if let Ok(mut b) = std::fs::read(&f) { let m = b.len() / 2; if let Some(x) = b.get_mut(m) { *x ^= 1; } let _ = std::fs::write(&f, b); }
}
