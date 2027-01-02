//! Your data in one safe place: chats, memory notes, settings and the gallery's list in one database (SQLite), with a check
//! at every start and a copy of it every day. Pictures inside chats are files beside it.
//!
//!   Data\northstar.db            the database
//!   Data\attachments\ab\ab12...  pictures that belong to a chat, named after their content
//!   Data\backups\                a copy for each of the last seven days it was used
//!   Data\northstar.key          the key to all of it, sealed (key.rs)
//!
//! All of it is encrypted: the database with its log and copies, the pictures, and what could not be read. Not yet: the old files beside
//! it, and the full copies of them (Data\before). Those are what going back needs, until 1.0 is out.
//!
//! The old files stay current beside it (mirror.rs), so going back loses nothing.
//!
//! Every row has an owner, so separate profiles can come later. Every row that names a file also names the device that has it and
//! which folder is meant, never a whole path: a second computer only adds rows, and a folder can move.
pub mod answers;
pub mod chats;
pub mod downloads;
pub mod gallery;
pub mod import;
pub mod jobs;
pub mod json;
pub mod key;
pub mod memory;
mod mirror;
pub mod old;
pub mod power;
pub mod routes;
pub mod settings;
pub mod tree;
#[cfg(test)]
pub mod tests;
#[cfg(test)]
mod key_test;
#[cfg(test)]
mod import_test;
#[cfg(test)]
mod gallery_test;
#[cfg(test)]
mod mirror_test;
#[cfg(test)]
mod jobs_test;
#[cfg(test)]
mod power_test;

use crate::{log, platform};
use rusqlite::{Connection, OptionalExtension};
use std::{fs::File, path::{Path, PathBuf}, sync::{Arc, Mutex, MutexGuard}, time::{Duration, SystemTime, UNIX_EPOCH}};

/// The one person of 1.0, and this computer.
pub const ME: i64 = 1;
pub const HERE: i64 = 1;
const DAY: i64 = 86_400_000;
const COPIES: usize = 7;

/// Why the store isn't used although it should be, in words for the person. Not there: it is used, or nobody asked for it.
pub static OFF: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// What went wrong, in words for the log.
#[derive(Debug)]
pub struct Fault(pub String);
impl std::fmt::Display for Fault { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str(&self.0) } }
impl From<rusqlite::Error> for Fault { fn from(e: rusqlite::Error) -> Self { Fault(format!("database: {e}")) } }
impl From<std::io::Error> for Fault { fn from(e: std::io::Error) -> Self { Fault(e.to_string()) } }
pub type Res<T> = Result<T, Fault>;
pub fn disk_is_full(e: &Fault) -> bool { ["disk is full", "No space left", "not enough space", "os error 112"].iter().any(|t| e.0.contains(t)) }
pub fn at<T>(p: &Path, r: std::io::Result<T>) -> Res<T> { r.map_err(|e| Fault(format!("{}: {e}", p.display()))) }
/// None: it is not there. A file that can't be read now (a backup, a virus scanner, a drive that is waking up) is tried again for a moment,
/// and is an error after that. It never counts as empty: something would then be written over it.
pub fn there<T>(p: &Path, r: impl Fn(&Path) -> std::io::Result<T>) -> Res<Option<T>> {
    for wait in [20, 80, 200, 400] { match r(p) { Ok(v) => return Ok(Some(v)), Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None), Err(_) => std::thread::sleep(Duration::from_millis(wait)) } }
    match r(p) { Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None), r => at(p, r).map(Some) }
}
pub fn read_file(p: &Path) -> Res<Option<Vec<u8>>> { there(p, |p| std::fs::read(p)) }
/// What is in a folder, by name. A folder that isn't there is empty, one that can't be listed is an error.
pub fn list(dir: &Path) -> Res<Vec<PathBuf>> {
    let mut l = there(dir, |d| std::fs::read_dir(d)?.map(|e| e.map(|e| e.path())).collect::<std::io::Result<Vec<_>>>())?.unwrap_or_default();
    l.sort();
    Ok(l)
}

pub fn ms(t: SystemTime) -> i64 { t.duration_since(UNIX_EPOCH).ok().and_then(|d| i64::try_from(d.as_millis()).ok()).unwrap_or_default() }
pub fn now() -> i64 { ms(SystemTime::now()) }

/// Where things are.
#[derive(Clone, Debug)]
pub struct Places {
    pub data: PathBuf,
    pub config: PathBuf,
    /// The old chat files and memory.json.
    pub chats: PathBuf,
    /// The old lists of the gallery, and its trash.
    pub studio: PathBuf,
    /// The pictures, videos and songs themselves. The same folder as `studio`, except in a test copy.
    pub pictures: PathBuf,
    /// Where the old gateway writes a line for each new picture, video or song.
    pub feed: PathBuf,
    /// Voices you cloned.
    pub voices: PathBuf,
}
impl Places {
    /// A test copy: the store and the old lists are in a folder of their own, the pictures are the real ones and are never moved.
    /// The old gateway's cost history. A test copy has its own.
    pub fn ledger(&self) -> PathBuf { if self.studio == self.pictures { self.config.parent().unwrap_or(&self.config).join("energy").join("ledger.json") } else { self.data.join("ledger.json") } }
    pub fn copy(self, to: &Path) -> Places { Places { feed: self.pictures.join("gallery.jsonl"), data: to.into(), chats: to.join("Chats"), studio: to.join("Studio"), ..self } }
    fn db(&self) -> PathBuf { self.data.join("northstar.db") }
    fn backups(&self) -> PathBuf { self.data.join("backups") }
}

pub struct Data {
    pub places: Places,
    key: key::Key,
    db: Mutex<Connection>,
    /// What the person should know: a broken file that was replaced, a chat that can't be read.
    notices: Mutex<Vec<String>>,
    /// How far `feed` was read.
    fed: Mutex<u64>,
    /// Which old file is behind, and how often it became so. One writer at a time.
    marks: Mutex<mirror::Marks>,
    writing: Mutex<()>,
    /// Old files that could not be written a moment ago. No save waits for them again: the look once a minute does.
    held: Mutex<std::collections::HashSet<String>>,
    turns: Mutex<chats::Turns>,
    /// The new Chat is on: a save from today's page never takes a message out, it only makes another branch.
    pub branching: std::sync::atomic::AtomicBool,
    /// 0 in Connected, otherwise which time in Offline first this is. network.rs says which; what Chat's web search is follows it (`web_in`).
    pub offline: std::sync::atomic::AtomicI64,
    /// Held while this program runs, so that a second one never writes into the same database.
    _mine: Option<File>,
    /// A private chat's store: nothing of it is ever on the disk. Its files, by their names.
    inside: Option<Mutex<std::collections::HashMap<String, Arc<[u8]>>>>,
}

/// One step per version, never changed once it is out. A new version adds a step.
const STEPS: [&str; 6] = ["
    CREATE TABLE owners(id INTEGER PRIMARY KEY, name TEXT NOT NULL, created INTEGER NOT NULL);
    CREATE TABLE devices(id INTEGER PRIMARY KEY, owner INTEGER NOT NULL REFERENCES owners, name TEXT NOT NULL, key_hash TEXT, folders TEXT NOT NULL DEFAULT '[]', seen INTEGER, off INTEGER NOT NULL DEFAULT 0);
    CREATE TABLE chats(n INTEGER PRIMARY KEY, owner INTEGER NOT NULL REFERENCES owners, id TEXT NOT NULL, device INTEGER NOT NULL REFERENCES devices,
        head TEXT NOT NULL, listed INTEGER NOT NULL, updated REAL NOT NULL, count INTEGER NOT NULL, preview TEXT NOT NULL, shown INTEGER, UNIQUE(owner, id));
    CREATE TABLE messages(n INTEGER PRIMARY KEY, owner INTEGER NOT NULL REFERENCES owners, chat INTEGER NOT NULL REFERENCES chats ON DELETE CASCADE, parent INTEGER REFERENCES messages, id TEXT, role TEXT, body TEXT NOT NULL);
    CREATE INDEX messages_chat ON messages(chat);
    CREATE INDEX messages_parent ON messages(parent);
    CREATE TABLE attachments(owner INTEGER NOT NULL REFERENCES owners, message INTEGER NOT NULL REFERENCES messages ON DELETE CASCADE, hash TEXT NOT NULL, bytes INTEGER NOT NULL,
        device INTEGER NOT NULL REFERENCES devices, place TEXT NOT NULL, file TEXT NOT NULL, PRIMARY KEY(message, file)) WITHOUT ROWID;
    CREATE INDEX attachments_hash ON attachments(hash);
    CREATE TABLE memory(n INTEGER PRIMARY KEY, owner INTEGER NOT NULL REFERENCES owners, id TEXT NOT NULL, body TEXT NOT NULL, UNIQUE(owner, id));
    CREATE TABLE settings(n INTEGER PRIMARY KEY, owner INTEGER NOT NULL REFERENCES owners, file TEXT NOT NULL, name TEXT NOT NULL, value TEXT NOT NULL, known INTEGER NOT NULL, changed INTEGER NOT NULL, UNIQUE(owner, file, name));
    CREATE TABLE gallery(n INTEGER PRIMARY KEY AUTOINCREMENT, owner INTEGER NOT NULL REFERENCES owners, id TEXT NOT NULL, hash TEXT NOT NULL, created REAL NOT NULL, device INTEGER NOT NULL REFERENCES devices, place TEXT NOT NULL, body TEXT NOT NULL);
    CREATE INDEX gallery_id ON gallery(owner, id);
    CREATE TABLE jobs(n INTEGER PRIMARY KEY, owner INTEGER NOT NULL REFERENCES owners, device INTEGER NOT NULL REFERENCES devices, id TEXT NOT NULL, kind TEXT NOT NULL, state TEXT NOT NULL, asked INTEGER NOT NULL, changed INTEGER NOT NULL, body TEXT NOT NULL, UNIQUE(owner, id));
    CREATE TABLE connections(n INTEGER PRIMARY KEY, owner INTEGER NOT NULL REFERENCES owners, at INTEGER NOT NULL, host TEXT NOT NULL, why TEXT NOT NULL);
    CREATE TABLE deleted(owner INTEGER NOT NULL REFERENCES owners, kind TEXT NOT NULL, item INTEGER NOT NULL, at INTEGER NOT NULL, device INTEGER NOT NULL REFERENCES devices, note TEXT NOT NULL DEFAULT '{}', PRIMARY KEY(kind, item)) WITHOUT ROWID;
    CREATE TABLE old_files(name TEXT PRIMARY KEY, stamp TEXT NOT NULL DEFAULT '', stale INTEGER NOT NULL DEFAULT 0) WITHOUT ROWID;
", "
    ALTER TABLE jobs ADD COLUMN place REAL NOT NULL DEFAULT 0;
    ALTER TABLE jobs ADD COLUMN ask TEXT NOT NULL DEFAULT '{}';
    CREATE INDEX jobs_state ON jobs(state);
", "
    CREATE TABLE answers(n INTEGER PRIMARY KEY, owner INTEGER NOT NULL REFERENCES owners, id TEXT NOT NULL, chat TEXT NOT NULL, asked INTEGER NOT NULL, ended INTEGER, body TEXT NOT NULL DEFAULT '', UNIQUE(owner, id));
", "
    CREATE TABLE power(n INTEGER PRIMARY KEY, owner INTEGER NOT NULL REFERENCES owners, day TEXT NOT NULL, kind TEXT NOT NULL, item TEXT NOT NULL, sub TEXT NOT NULL, wh REAL NOT NULL, ms INTEGER NOT NULL, first INTEGER NOT NULL, last INTEGER NOT NULL, UNIQUE(owner, day, kind, item));
    CREATE INDEX power_item ON power(owner, item);
    CREATE TABLE power_old(n INTEGER PRIMARY KEY, owner INTEGER NOT NULL REFERENCES owners, name TEXT NOT NULL, kind TEXT NOT NULL, old REAL NOT NULL DEFAULT 0, given REAL NOT NULL DEFAULT 0, want REAL NOT NULL DEFAULT 0, body TEXT NOT NULL DEFAULT '{}', UNIQUE(owner, name, kind));
", "
    CREATE TABLE downloads(n INTEGER PRIMARY KEY, owner INTEGER NOT NULL REFERENCES owners, device INTEGER NOT NULL REFERENCES devices, id TEXT NOT NULL, state TEXT NOT NULL, asked INTEGER NOT NULL, changed INTEGER NOT NULL, body TEXT NOT NULL, UNIQUE(owner, id));
", "
    ALTER TABLE chats ADD COLUMN more TEXT NOT NULL DEFAULT '{}';
    ALTER TABLE messages ADD COLUMN state TEXT;
    CREATE INDEX messages_state ON messages(chat) WHERE state IS NOT NULL;
    CREATE TABLE files(n INTEGER PRIMARY KEY, owner INTEGER NOT NULL REFERENCES owners, id TEXT NOT NULL, made INTEGER NOT NULL, body TEXT NOT NULL, UNIQUE(owner, id));
    CREATE VIRTUAL TABLE words USING fts5(text, content = '', contentless_delete = 1, tokenize = 'unicode61 remove_diacritics 2');
    INSERT INTO words(rowid, text) SELECT n, coalesce(json_extract(body, '$.text'), '') FROM messages WHERE json_valid(body);
    CREATE TRIGGER words_in AFTER INSERT ON messages WHEN new.state IS NULL AND json_valid(new.body) BEGIN INSERT INTO words(rowid, text) VALUES(new.n, coalesce(json_extract(new.body, '$.text'), '')); END;
    CREATE TRIGGER words_new AFTER UPDATE OF body, state ON messages WHEN new.state IS NULL AND json_valid(new.body) BEGIN DELETE FROM words WHERE rowid = old.n; INSERT INTO words(rowid, text) VALUES(new.n, coalesce(json_extract(new.body, '$.text'), '')); END;
    CREATE TRIGGER words_out AFTER DELETE ON messages BEGIN DELETE FROM words WHERE rowid = old.n; END;
"];

/// Why a database can't be used. Only the first is damage: a full disk or a busy file passes, and then the good database is still there.
enum Bad { Damaged(String), Now(Fault) }
impl From<rusqlite::Error> for Bad {
    fn from(e: rusqlite::Error) -> Self { match e.sqlite_error_code() { Some(rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase) => Bad::Damaged(e.to_string()), _ => Bad::Now(e.into()) } }
}
fn connect(p: &Path, k: &key::Key) -> rusqlite::Result<Connection> {
    let mut c = Connection::open(p)?;
    // Before anything else: until then nothing in it can be read. An error says what went wrong and never the words that were sent: the key is in them.
    c.execute_batch(&k.pragma()).map_err(|e| rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(e.sqlite_error().map_or(rusqlite::ffi::SQLITE_ERROR, |e| e.extended_code.into())), Some("the key was not taken".into())))?;
    // Every transaction here writes. One that only finds that out halfway is refused at once when another program writes, without the wait.
    c.set_transaction_behavior(rusqlite::TransactionBehavior::Immediate);
    c.busy_timeout(Duration::from_secs(5))?;
    // FULL: what was saved is still there after a power cut, not only whole.
    c.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = FULL; PRAGMA foreign_keys = ON; PRAGMA temp_store = MEMORY;")?;
    Ok(c)
}
/// SQLite's own look at every page, and at rows that point to nothing.
fn check(c: &Connection) -> Result<(), Bad> {
    let said: String = c.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
    if said != "ok" { return Err(Bad::Damaged(said)); }
    if let Some(t) = c.query_row("PRAGMA foreign_key_check", [], |r| r.get::<_, String>(0)).optional()? { return Err(Bad::Damaged(format!("a row in {t} points to nothing"))); }
    Ok(())
}
/// Every step that it has not had yet, and who and where we are.
fn grow(c: &mut Connection) -> Res<()> {
    for (i, step) in STEPS.iter().enumerate().skip(version(c)?) {
        let t = c.transaction()?;
        t.execute_batch(step)?;
        t.pragma_update(None, "user_version", (i + 1) as i64)?;
        t.commit()?;
    }
    c.execute("INSERT OR IGNORE INTO owners VALUES(?1, 'owner', ?2)", (ME, now()))?;
    c.execute("INSERT INTO devices(id, owner, name, seen) VALUES(?1, ?2, ?3, ?4) ON CONFLICT(id) DO UPDATE SET name = excluded.name, seen = excluded.seen", (HERE, ME, platform::name(), now()))?;
    Ok(())
}
fn version(c: &Connection) -> rusqlite::Result<usize> { Ok(c.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))? as usize) }

impl Data {
    /// Opens the store, or makes it. A database that is damaged is put aside, never deleted, and the newest good copy takes its place.
    pub fn open(places: Places) -> Res<Data> {
        at(&places.data, std::fs::create_dir_all(&places.data))?;
        let lock = places.data.join("in-use");
        let mine = at(&lock, File::options().create(true).truncate(false).write(true).open(&lock))?;
        // At a restart the one before may still be closing.
        let free = (0..60).any(|i| { if i > 0 { std::thread::sleep(Duration::from_millis(50)); } mine.try_lock().is_ok() });
        if !free { return Err(Fault(format!("{} is in use by another Northstar", places.data.display()))); }
        let mut notices = Vec::new();
        let key = key::get(&places)?; // a key that can't be opened now is no damage: nothing below is reached then
        let all = copies(&places)?;
        let good = |p: &Path| -> Result<Connection, Bad> {
            let c = connect(p, &key)?;
            check(&c)?;
            if version(&c)? > STEPS.len() { return Err(Bad::Now(Fault("this database comes from a newer Northstar".into()))); }
            if version(&c)? == 0 && !all.is_empty() { return Err(Bad::Damaged("it is empty".into())); } // there are copies, so there was one
            Ok(c)
        };
        let db = places.db();
        let mut c = match good(&db) {
            Ok(c) => c,
            Err(Bad::Now(e)) => return Err(e),
            Err(Bad::Damaged(e)) => {
                // The good copy is ready before anything is moved. One that can't be looked at now is no reason to go on without it.
                let mut copy = None;
                for p in all.iter().rev() { match good(p) { Ok(_) => { copy = Some(p); break; } Err(Bad::Damaged(_)) => {} Err(Bad::Now(e)) => return Err(e) } }
                if copy.is_none() { match key::whose(&key, &db)? {
                    key::Whose::Other => return Err(Fault(format!("{} was made with another key, or its beginning is damaged, and there is no good copy. Nothing was changed. If its own northstar.key turns up, put it beside it.", db.display()))),
                    key::Whose::Plain => return Err(key::before_that(&db)),
                    key::Whose::Ours | key::Whose::Broken => {}
                } }
                let half = db.with_extension("half");
                if let Some(p) = copy { at(p, std::fs::copy(p, &half).and_then(|_| File::options().write(true).open(&half)?.sync_all()))?; }
                let aside = format!("northstar.damaged-{}.db", now());
                for end in ["", "-wal", "-shm"] { let from = places.data.join(format!("northstar.db{end}")); if from.exists() { at(&from, std::fs::rename(&from, places.data.join(format!("{aside}{end}"))))?; } }
                if copy.is_some() { at(&half, std::fs::rename(&half, &db))?; }
                notices.push(format!("The database was damaged ({e}). It was put aside as {}, and {}.", places.data.join(&aside).display(), copy.map_or("a new one was started".into(), |p| format!("the copy {} took its place", p.file_name().unwrap_or_default().display()))));
                if copy.is_none() { connect(&db, &key)? } else { match good(&db) { Ok(c) => c, Err(Bad::Now(e)) => return Err(e), Err(Bad::Damaged(e)) => return Err(Fault(format!("database: {e}"))) } }
            }
        };
        if let 1.. = version(&c)? && version(&c)? < STEPS.len() { copy_of(&c, &places)?; } // before anything in it is changed
        grow(&mut c)?;
        for n in &notices { log::line(n); }
        Ok(Data { places, key, db: Mutex::new(c), notices: Mutex::new(notices), fed: Mutex::default(), marks: Mutex::default(), writing: Mutex::default(), held: Mutex::default(), turns: Mutex::default(), branching: std::sync::atomic::AtomicBool::new(false), offline: std::sync::atomic::AtomicI64::new(0), _mine: Some(mine), inside: None })
    }
    /// A store that is only in this program's memory, for one private chat. Gone with it.
    pub fn private() -> Res<Data> {
        let mut c = Connection::open_in_memory()?;
        c.execute_batch("PRAGMA foreign_keys = ON; PRAGMA temp_store = MEMORY;")?;
        grow(&mut c)?;
        let no = PathBuf::new;
        Ok(Data { places: Places { data: no(), config: no(), chats: no(), studio: no(), pictures: no(), feed: no(), voices: no() }, key: key::Key::fresh()?, db: Mutex::new(c), notices: Mutex::default(), fed: Mutex::default(), marks: Mutex::default(), writing: Mutex::default(), held: Mutex::default(), turns: Mutex::default(), branching: std::sync::atomic::AtomicBool::new(true), offline: std::sync::atomic::AtomicI64::new(0), _mine: None, inside: Some(Mutex::default()) })
    }
    pub fn is_private(&self) -> bool { self.inside.is_some() }
    /// Before the first answer: what changed in the old files, what was left half done, what is over 30 days old, and the day's copy.
    pub fn begin(&self) -> Res<()> { self.bring_together()?; self.daily() }
    /// The store and the old files have the same afterwards. The old files are read first, always: what the old gateway wrote while it was
    /// alone is newer than what the store still owes them.
    pub fn bring_together(&self) -> Res<()> {
        for d in [self.places.chats.clone(), self.places.chats.join(".trash"), self.places.studio.clone(), self.places.data.clone(), self.places.backups(), self.places.data.join("unreadable")] { chats::no_halves(&d)?; }
        for p in self.catch_up()?.parts { for t in p.problems { log::line(&format!("{}: {t}", p.what)); } }
        self.settle()?;
        self.take_new()?;
        self.write_old()?;
        self.close_feed()?;
        settings::set(&*self.db()?, "store", "in use", &serde_json::json!(now()))
    }
    pub fn daily(&self) -> Res<()> { settings::set(&*self.db()?, "store", "in use", &serde_json::json!(now()))?; let n = self.prune()?; self.write_old()?; self.prune_jobs()?; self.prune_answers()?; self.prune_power()?; self.prune_downloads()?; self.prune_files()?; if n > 0 { log::line(&format!("{n} deleted things were older than 30 days and are gone")); } self.back_up()?; Ok(()) }
    /// The key's locks are looked over: not at the start itself, a security chip takes its time.
    pub fn upkeep(&self, signed_in: bool) -> Res<()> { for n in key::upkeep(&self.places, &self.key, signed_in)? { self.notice(n); } Ok(()) }
    pub fn db(&self) -> Res<MutexGuard<'_, Connection>> { self.db.lock().map_err(|_| Fault("the store is not usable any more".into())) }
    pub fn notice(&self, text: String) { log::line(&text); if let Ok(mut n) = self.notices.lock() && !n.contains(&text) { n.push(text); } }
    pub fn notices(&self) -> Vec<String> { self.notices.lock().map(|n| n.clone()).unwrap_or_default() }

    /// A copy a day, the last seven. True when it made one.
    pub fn back_up(&self) -> Res<bool> {
        let newest = copies(&self.places)?.last().and_then(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok()).map_or(0, ms);
        if (0..DAY * 5 / 6).contains(&(now() - newest)) { return Ok(false); }
        copy_of(&connect(&self.places.db(), &self.key)?, &self.places)?; // its own connection: saving goes on meanwhile
        Ok(true)
    }
    /// Writes a file of the store. `name`: where it is, from the store's folder. Nobody else can read it.
    pub fn write_sealed(&self, name: &str, b: &[u8]) -> Res<()> { chats::write_whole(&self.places.data.join(name), &self.key.seal(name, b)?) }
    /// A readable copy of one of them, for a person. It only looks: nothing is put aside, whatever name was typed.
    pub fn take_out(&self, name: &str) -> Res<Vec<u8>> {
        let ours = ["unreadable/", "attachments/"].iter().any(|d| name.starts_with(d)) && !name.split('/').any(|p| p == "..");
        if !ours { return Err(Fault(format!("{name}: only files in the store's folders unreadable and attachments are sealed one by one"))); }
        let b = read_file(&self.places.data.join(name))?.ok_or_else(|| Fault(format!("{name} is not there")))?;
        self.key.open(name, &b).ok_or_else(|| Fault(format!("{name} can't be opened: it is damaged, or was moved here from another place")))
    }
    /// None: it is not there. One that was changed or damaged is put aside and counts as not there: it is never shown as something else.
    pub fn read_sealed(&self, name: &str) -> Res<Option<Vec<u8>>> {
        let p = self.places.data.join(name);
        let Some(b) = read_file(&p)? else { return Ok(None) };
        let open = self.key.open(name, &b);
        if open.is_none() { log::line(&format!("{} is damaged, and was put aside", p.display())); at(&p, std::fs::rename(&p, p.with_extension("damaged")))?; }
        Ok(open)
    }
    /// How much is in it.
    pub fn counts(&self) -> Res<serde_json::Value> {
        let c = self.db()?;
        let n = |q: &str| -> Res<i64> { Ok(c.query_row(q, [], |r| r.get(0))?) };
        let live = |t: &str| n(&format!("SELECT count(*) FROM {t} t WHERE NOT EXISTS(SELECT 1 FROM deleted d WHERE d.kind = '{t}' AND d.item = t.n)"));
        Ok(serde_json::json!({ "chats": live("chats")?, "messages": n("SELECT count(*) FROM messages")?, "pictures": n("SELECT count(DISTINCT hash) FROM attachments")?, "memory": live("memory")?, "gallery": live("gallery")?, "settings": n("SELECT count(*) FROM settings")?, "deleted": n("SELECT count(*) FROM deleted")?, "bytes": std::fs::metadata(self.places.db()).map_or(0, |m| m.len()), "copies": copies(&self.places)?.len(), "behind": n("SELECT count(*) FROM old_files WHERE stale = 1")?, "recovery": key::recovery(&self.places)?, "notices": self.notices() }))
    }
}
/// Oldest first.
fn copies(p: &Places) -> Res<Vec<PathBuf>> { Ok(list(&p.backups())?.into_iter().filter(|p| p.extension().is_some_and(|e| e == "db")).collect()) }
fn copy_of(c: &Connection, p: &Places) -> Res<()> {
    let dir = p.backups();
    at(&dir, std::fs::create_dir_all(&dir))?;
    let to = dir.join(format!("northstar-{}.db", now()));
    let half = to.with_extension("half"); // counts as a copy only once it is whole
    let _ = std::fs::remove_file(&half);
    c.execute("VACUUM INTO ?1", [half.to_str().ok_or_else(|| Fault(format!("{}: a folder name that can't be written", half.display())))?])?;
    at(&half, File::options().write(true).open(&half).and_then(|f| f.sync_all()))?;
    at(&to, std::fs::rename(&half, &to))?;
    let all = copies(p)?;
    for old in all.iter().take(all.len().saturating_sub(COPIES)) { let _ = std::fs::remove_file(old); }
    Ok(())
}
