//! The key of the store. Everything the store writes is sealed with one random key: the database with its log and its copies
//! (SQLCipher does that), and the files beside it.
//!
//!   Data\northstar.key            the key, sealed several times over. Each lock opens it by itself
//!   Data\backups\northstar.key    the same file once more: without the key nothing in here can ever be read again
//!
//! A lock is one of the system's own (platform\keep.rs: nobody types anything at a start) or the recovery code, a paper key for the
//! day when Windows was reset or the folder lies on another computer. A lock of a kind that this version doesn't know is kept as it is.
//!
//! "Password locks files too" (login\): then your password is a lock, and the system's own are gone, so nobody reads anything after a start
//! before it was typed. The file says so itself ("closed"), and the paper stays the other way in. Turning it on and off writes the new lock,
//! opens the key with it from the disk, and only then takes the old ones away: whenever it is cut off, something still opens it.
//!
//! No key is ever made while a database, or a copy of one, lies there without its key: that would only hide what is lost.
//! A key that can't be opened is no damage. The database stays where it is, untouched, until it can.
use super::{Fault, Places, Res, at, chats::write_whole, copies, list, now, read_file};
use crate::{log, login::password::Way, platform::keep::KEEPERS, seal};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use serde_json::{Value, json};
use std::{fs::File, io::Read, path::{Path, PathBuf}, sync::Mutex};

const NAME: &str = "northstar.key";
const RECOVERY: &str = "recovery";
/// How a message begins when the key is there and can't be opened now.
const LOCKED: &str = "The store is locked. ";
const PASSWORD: &str = "password";
/// Whatever opens the key with nobody there, on any system: this folder may have come from another one.
const BY_ITSELF: [&str; 4] = ["windows", "chip", "keychain", "none"];
/// No I, L, O or U: they look like 1, 0 and V.
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// A code that nobody can have been given: a slip of the pen. The words say which.
pub fn is_slip(f: &Fault) -> bool { f.0.starts_with(SLIP) }
const SLIP: &str = "That can't be the code";
pub fn is_locked(f: &Fault) -> bool { f.0.starts_with(LOCKED) }

pub struct Key { raw: [u8; 32], database: [u8; 32], files: [u8; 32], names: [u8; 32], id: [u8; 16],
    /// The key file as it is while only the password opens it: if it vanishes, it can't be made again without that password.
    closed: Mutex<Option<Value>> }
impl Key {
    fn new(raw: [u8; 32]) -> Res<Key> {
        let of = |what: &str| seal::derive(&raw, what.as_bytes()).map_err(Fault);
        let mut id = [0u8; 16];
        for (i, b) in id.iter_mut().zip(of("id")?) { *i = b; }
        Ok(Key { database: of("database")?, files: of("files")?, names: of("names")?, id, raw, closed: Mutex::default() })
    }
    /// The first thing said on every connection. The database's first 16 bytes are the key's own mark: they tell whose database it is
    /// without opening it, and nothing else.
    pub fn pragma(&self) -> String { format!("PRAGMA cipher_log_level = NONE; PRAGMA key = \"x'{}{}'\";", hex(&self.database), hex(&self.id)) }
    /// The name of a file, made from what is in it. Only this key gives this name, so nobody can look whether a certain picture is here.
    pub fn name(&self, hash: &str) -> Res<String> { let n = hex(&seal::derive(&self.names, hash.as_bytes()).map_err(Fault)?); Ok(format!("{}/{n}", n.get(..2).unwrap_or_default())) }
    /// `about`: where the file is, from the store's folder. It opens only there.
    pub fn seal(&self, about: &str, b: &[u8]) -> Res<Vec<u8>> { seal::seal(&self.files, about, b).map_err(Fault) }
    pub fn open(&self, about: &str, b: &[u8]) -> Option<Vec<u8>> { seal::open(&self.files, about, b) }
    /// A mark that only this store can make: what is readable beside a backup (manage\safe.rs) was written by it, and not changed since.
    pub fn sign(&self, t: &str) -> Res<String> { let k = seal::derive(&self.files, b"backup mark").map_err(Fault)?; seal::derive(&k, t.as_bytes()).map(|b| hex(&b)).map_err(Fault) }
    /// A key for one big file in a backup (manage\kept.rs): each has its own, made from 16 bytes that stand at its beginning.
    pub fn for_file(&self, salt: &[u8; 16]) -> Res<[u8; 32]> { seal::derive(&self.files, &[b"backup file ".as_slice(), salt].concat()).map_err(Fault) }
}
fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }

const PLAIN: &[u8] = b"SQLite format 3\0";
fn whose_mark(p: &Path) -> Res<Option<Vec<u8>>> { super::there(p, |p| { let mut b = Vec::new(); File::open(p)?.take(16).read_to_end(&mut b)?; Ok(b) }) }
pub fn before_that(db: &Path) -> Fault { Fault(format!("{} is from before the store was encrypted. Nothing was changed. Move it out of that folder, then your data can be moved in again (northstar data import).", db.display())) }

/// What a database file is, by its beginning.
#[derive(Debug, PartialEq, Eq)]
pub enum Whose { Ours, /// Too short, or empty where the mark should be: it was cut off.
    Broken, /// Readable by anyone: from before the store was encrypted.
    Plain, /// Another key's, or its beginning is damaged. The two can't be told apart.
    Other }
pub fn whose(k: &Key, p: &Path) -> Res<Whose> {
    let Some((b, n)) = super::there(p, |p| { let f = File::open(p)?; let n = f.metadata()?.len(); let mut b = Vec::new(); f.take(16).read_to_end(&mut b)?; Ok((b, n)) })? else { return Ok(Whose::Broken) };
    Ok(if b == k.id { Whose::Ours } else if b == PLAIN { Whose::Plain } else if n < 4096 || n % 4096 != 0 || b.iter().all(|b| *b == 0) { Whose::Broken } else { Whose::Other })
}

/// One at a time: a start, and a new recovery code that is made meanwhile.
fn alone(p: &Places) -> Res<File> { let l = p.data.join("key-in-use"); let f = at(&l, File::options().create(true).truncate(false).write(true).open(&l))?; at(&l, f.lock())?; Ok(f) }
fn both(p: &Places) -> [PathBuf; 2] { [p.data.join(NAME), p.backups().join(NAME)] }
/// The key files that can be read, the one that belongs to the database first.
fn files(p: &Places) -> Res<Vec<Value>> {
    let (mut l, mut trouble) = (Vec::new(), None);
    for f in both(p) {
        let good = |v: &Value| v.get("id").and_then(Value::as_str).is_some_and(|i| i.len() == 32) && !locks(v).is_empty();
        match read_file(&f) {
            Ok(Some(b)) => match serde_json::from_slice::<Value>(&b) { Ok(v) if good(&v) => l.push(v), _ => log::line(&format!("{} can't be read", f.display())) },
            Ok(None) => {}
            Err(e) => trouble = Some(e), // held by another program for a moment: the other file is enough
        }
    }
    if let Some(e) = trouble.filter(|_| l.is_empty()) { return Err(e); }
    let mark = whose_mark(&p.db())?.map(|b| hex(&b));
    l.sort_by_key(|v| v.get("id").and_then(Value::as_str) != mark.as_deref()); // stable: else the one in the store's folder
    Ok(l)
}
fn locks(v: &Value) -> &[Value] { v.get("locks").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default() }
fn kind(l: &Value) -> &str { l.get("kind").and_then(Value::as_str).unwrap_or_default() }
fn sealed(l: &Value) -> Option<Vec<u8>> { B64.decode(l.get("sealed")?.as_str()?).ok() }
/// The key that a lock gave, when it is the one this file is about.
fn right(v: &Value, b: Vec<u8>) -> Option<Key> { Key::new(b.try_into().ok()?).ok().filter(|k| v.get("id").and_then(Value::as_str) == Some(&hex(&k.id))) }

fn is_shut(v: &Value) -> bool { v.get("closed") == Some(&Value::Bool(true)) }
/// Does only the password (or the paper) open it? When the two files don't agree the change was cut off, and the open one counts.
fn shut(l: &[Value]) -> bool { let mut same = l.iter().filter(|v| v.get("id") == l.first().and_then(|f| f.get("id"))).peekable(); same.peek().is_some() && same.all(is_shut) }
pub fn closed(p: &Places) -> Res<bool> { Ok(shut(&files(p)?)) }

/// With the system's own locks. The words: why each one didn't open.
fn by_system(v: &Value) -> Result<Key, String> {
    let mut why = Vec::new();
    for k in KEEPERS { for l in locks(v).iter().filter(|l| kind(l) == k.kind).take(k.keep) {
        match sealed(l).ok_or_else(|| "it is broken".to_string()).and_then(|b| (k.open)(&b)) { Ok(b) => match right(v, b) { Some(k) => return Ok(k), None => why.push(format!("{}: another key", k.kind)) }, Err(e) => why.push(format!("{}: {e}", k.kind)) }
    } }
    Err(if why.is_empty() { "there is no lock of this system".into() } else { why.join("; ") })
}
#[cfg(test)]
thread_local! { /// How many key files are still written.
    pub static CUT: std::cell::Cell<i32> = const { std::cell::Cell::new(i32::MAX) }; }
/// Writes both key files, and reads each one back. The first is good before the second is touched.
fn write(p: &Places, v: &Value) -> Res<()> {
    let b = serde_json::to_vec_pretty(v).map_err(|e| Fault(e.to_string()))?;
    for f in both(p) {
        #[cfg(test)]
        if CUT.with(|c| { c.set(c.get() - 1); c.get() < 0 }) { return Err(Fault("cut off".into())); } // the light goes out before this file
        write_whole(&f, &b)?;
        if read_file(&f)?.as_deref() != Some(&b) { return Err(Fault(format!("{} was not written as it should be", f.display()))); }
    }
    Ok(())
}
/// A lock of each kind that the system can give now and that doesn't open the key yet. Each one is tried before it counts. The kinds
/// that are new, and whether there was one before that has stopped working. Older ones stay behind it: this folder may have been on
/// another computer, and may go back there.
fn lock_here(v: &mut Value, k: &Key, signed_in: bool) -> Vec<(&'static str, bool)> {
    let (mut new, mut say) = (Vec::new(), Vec::new());
    for s in KEEPERS.iter().filter(|s| signed_in || !s.sign_in) {
        let mut old = locks(v).iter().filter(|l| kind(l) == s.kind).take(s.keep).peekable();
        let had = old.peek().is_some();
        if old.any(|l| sealed(l).and_then(|b| (s.open)(&b).ok()).is_some_and(|b| b == k.raw)) { continue; }
        match (s.seal)(&k.raw).and_then(|b| (s.open)(&b).map(|o| (b, o == k.raw))) {
            Ok((b, true)) => { say.push((s.kind, had)); new.push(json!({ "kind": s.kind, "made": now(), "sealed": B64.encode(b) })); }
            Ok(_) => log::line(&format!("the key of the store has no lock with {}: it gave something else back", s.kind)),
            Err(e) => log::line(&format!("the key of the store has no lock with {}: {e}", s.kind)),
        }
    }
    if let Some(l) = v.get_mut("locks").and_then(Value::as_array_mut) {
        for n in new { l.insert(0, n); }
        for s in KEEPERS { let mut n = 0; l.retain(|x| { n += usize::from(kind(x) == s.kind); kind(x) != s.kind || n <= s.keep }); }
    }
    say
}

/// The key of this store. A new one only where there is nothing yet that would need the old one.
pub fn get(p: &Places) -> Res<Key> {
    let _one = alone(p)?;
    let l = files(p)?;
    let Some(first) = l.first() else {
        if whose_mark(&p.db())?.as_deref() == Some(PLAIN) { return Err(before_that(&p.db())); }
        let there = both(p).iter().any(|f| f.exists());
        let whole = |f: &PathBuf| std::fs::metadata(f).map_or(true, |m| m.len() > 0);
        if there || (p.db().exists() && whole(&p.db())) || !copies(p)?.is_empty() || list(&p.data)?.iter().any(|f| f.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("northstar.damaged-"))) {
            return Err(Fault(format!("{} is missing or broken, and so is its copy in the folder backups. Without it nobody can open the database that lies there. Put one of the two back from a copy of your own. Nothing was changed.", both(p).first().map(|f| f.display().to_string()).unwrap_or_default())));
        }
        return new(p);
    };
    if shut(&l) { return Err(Fault("The store is locked with your password. Start Northstar and type it there. If you forgot it, your recovery code opens the store: northstar data recover".into())); }
    // Either file will do: the locks in one of them can be broken although it can be read.
    let mut why = None;
    let open = l.iter().filter(|v| v.get("id") == first.get("id")).find_map(|v| match by_system(v) { Ok(k) => Some((v, k)), Err(e) => { why.get_or_insert(e); None } });
    let (v, k) = open.map(|(v, k)| {
        // The file that can't be opened may be the newer one: a recovery code that only it knows is not lost.
        let mut v = v.clone();
        if v != *first && let Some(l) = v.get_mut("locks").and_then(Value::as_array_mut) { for x in locks(first).iter().filter(|x| kind(x) == RECOVERY) { if !l.contains(x) { l.push(x.clone()); } } }
        open_up(&mut v); // a password that was about to become the only way in, and didn't
        (v, k)
    }).ok_or_else(|| why.unwrap_or_default()).map_err(|e| Fault(format!("{LOCKED}Its key can't be opened by this account right now ({e}). Before you have signed in to this computer that is normal on one without a security chip: Northstar opens it by itself after that. On another computer, or after Windows was reset, your recovery code opens it: northstar data recover")))?;
    let b = serde_json::to_vec_pretty(&v).map_err(|e| Fault(e.to_string()))?;
    let mut same = true;
    for f in both(p) { same &= read_file(&f).ok().flatten().as_deref() == Some(&b); }
    // The key is open: a copy that can't be written now is no reason to stay closed.
    if !same && let Err(e) = write(p, &v) { log::line(&format!("the two key files are not the same yet: {e}")); }
    Ok(k)
}
fn blank(k: &Key) -> Value { json!({ "about": "The key of Northstar's store, sealed. Keep this file with the database: without it nothing in there can be read.", "version": 1, "id": hex(&k.id), "locks": [] }) }
fn new(p: &Places) -> Res<Key> {
    let mut raw = [0u8; 32];
    getrandom::fill(&mut raw).map_err(|e| Fault(e.to_string()))?;
    let k = Key::new(raw)?;
    let mut v = blank(&k);
    if lock_here(&mut v, &k, true).is_empty() { return Err(Fault("This computer can't keep a key for your account right now. Sign in and try again. Nothing was made.".into())); }
    write(p, &v)?;
    // It counts only once it was read back from the disk and opened.
    let v = files(p)?;
    v.first().and_then(|v| by_system(v).ok()).filter(|n| n.raw == raw).ok_or_else(|| Fault("The new key can't be opened again. Nothing was made with it.".into()))
}
/// Soon after a start and once a day: a lock that the system couldn't give before, or that has stopped working. What a person should know
/// about it. Nothing is lost by any of this: the key was open when it is called.
/// `signed_in`: whether the user is, at this computer. Before that Windows would refuse a good lock of its own.
pub fn upkeep(p: &Places, k: &Key, signed_in: bool) -> Res<Vec<String>> {
    let _one = alone(p)?;
    let Some(mut v) = files(p)?.into_iter().next() else {
        // The key is still open here: it is written again, unless the database is another one by now.
        if let Some(v) = k.closed.lock().ok().and_then(|c| c.clone()).filter(|_| whose(k, &p.db()).is_ok_and(|w| w == Whose::Ours)) {
            write(p, &v)?;
            return Ok(vec!["The key file of the store was gone from the disk. Northstar wrote it again as it was, and nothing is lost.".into()]);
        }
        let mut v = blank(k);
        if whose(k, &p.db())? != Whose::Ours || lock_here(&mut v, k, signed_in).is_empty() { return Ok(vec!["The key file of the store is gone from the disk. Northstar has the key open and works on. Restart it only after a copy of northstar.key is back in its place.".into()]); }
        write(p, &v)?;
        return Ok(vec!["The key file of the store was gone from the disk. Northstar wrote it again, and nothing is lost. The recovery code on your paper no longer opens the store on this computer, only copies of its folder that were made before now: make a new recovery code, then a new copy, then throw the old paper away.".into()]);
    };
    if right(&v, k.raw.to_vec()).is_none() { return Ok(Vec::new()); }
    if closed(p)? { if let Ok(mut c) = k.closed.lock() { *c = Some(v); } return Ok(Vec::new()); } // nothing may open it by itself
    let half = is_shut(&v); // the other file is open: closing it was cut off
    if half { open_up(&mut v); }
    let new = lock_here(&mut v, k, signed_in);
    if half || !new.is_empty() { write(p, &v)?; }
    Ok(new.iter().filter(|(_, had)| *had).map(|(kind, _)| match *kind {
        "chip" => "The computer's security chip no longer had Northstar's key: it was cleared, updated or replaced. It has it again. Nothing is lost.",
        "windows" => "Windows could no longer open Northstar's key for your account, as after a new password from an administrator. It has it again. Nothing is lost.",
        _ => "This computer could no longer open Northstar's key by itself. It has it again. Nothing is lost.",
    }.to_string()).collect())
}

/// The system's own locks: "yes", or why one doesn't open the key now. Without a store: whether each one would work here.
pub fn ways(p: &Places) -> Res<Vec<(&'static str, String)>> {
    let l = files(p)?;
    let Some(v) = l.first() else { return Ok(KEEPERS.iter().map(|s| (s.kind, match (s.seal)(&[7; 32]).and_then(|b| (s.open)(&b)) { Ok(b) if b == [7; 32] => "it would".into(), Ok(_) => "no".into(), Err(e) => format!("no ({e})") })).collect()) };
    Ok(KEEPERS.iter().map(|s| {
        let mut why = "no (it has no such lock yet)".to_string(); // only looking: nothing is made for this
        for l in locks(v).iter().filter(|l| kind(l) == s.kind).take(s.keep) { match (s.open)(&sealed(l).unwrap_or_default()) { Ok(b) if right(v, b.clone()).is_some() => { why = "yes".into(); break; } Ok(_) => {} Err(e) => why = format!("no ({e})") } }
        (s.kind, why)
    }).chain(closed(p)?.then(|| ("your password", "yes, once it was typed".to_string()))).collect())
}
/// "none", "unchecked" (made, and never typed back) or "checked".
pub fn recovery(p: &Places) -> Res<&'static str> {
    let l = files(p)?;
    let all = l.first().map(locks).unwrap_or_default();
    let of = |checked: bool| all.iter().any(|l| kind(l) == RECOVERY && l.get("checked").is_some() == checked);
    Ok(if of(true) { "checked" } else if of(false) { "unchecked" } else { "none" })
}
fn from_code(code: &[u8; 16]) -> Res<[u8; 32]> { seal::derive(code, b"recovery code").map_err(Fault) }
fn by_code(v: &Value, code: &[u8; 16]) -> Res<Option<(Key, usize)>> {
    let with = from_code(code)?;
    Ok(locks(v).iter().enumerate().filter(|(_, l)| kind(l) == RECOVERY).find_map(|(i, l)| Some((right(v, seal::open(&with, RECOVERY, &sealed(l)?)?)?, i))))
}
/// Seven groups of four letters. The last two letters are made from the others, so a slip of the pen is told apart from a wrong code.
fn write_code(c: &[u8; 16]) -> String {
    let n = (u128::from_be_bytes(*c), u128::from(check(c)));
    let letter = |n: u128| char::from(LETTERS.get((n & 31) as usize).copied().unwrap_or_default());
    let all: Vec<char> = (0..26).rev().map(|i| letter(n.0 >> (5 * i))).chain([letter(n.1 >> 5), letter(n.1)]).collect();
    all.chunks(4).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join("-")
}
fn check(c: &[u8; 16]) -> u16 { use sha2::Digest; let h = sha2::Sha256::digest(c); h.iter().take(2).fold(0, |n, b| n << 8 | u16::from(*b)) & 1023 }
/// What a code is called: four letters worked out from it, so that it can be said which paper opens which copy. They are made one way and
/// stand in the open. Whoever has them still has 108 bits of the code to guess.
fn name_of(c: &[u8; 16]) -> Res<String> { Ok(seal::derive(c, b"the name of a recovery code").map_err(Fault)?.iter().take(4).filter_map(|b| LETTERS.get(usize::from(b & 31))).map(|l| char::from(*l)).collect()) }
/// The same for a code as it is written.
pub fn called(code: &str) -> Res<String> { name_of(&read_code(code)?) }
/// A name that stands in a file. "": it has none, as a code from before there were names, or it is something else.
pub fn name(l: &Value) -> String { l.get("name").and_then(Value::as_str).filter(|n| n.len() == 4 && n.bytes().all(|b| LETTERS.contains(&b))).unwrap_or_default().into() }
/// As a person types it: small letters, spaces, an O for a 0.
fn read_code(t: &str) -> Res<[u8; 16]> {
    let slip = |t: &str| Fault(format!("{SLIP}: {t}. It has 28 letters and digits, in seven groups of four."));
    let mut v = Vec::new();
    for c in t.chars().filter(|c| !c.is_whitespace() && !matches!(c, '-' | '\u{2010}'..='\u{2015}' | '.' | '_' | '\u{feff}')) {
        let c = match c.to_ascii_uppercase() { 'O' => '0', 'I' | 'L' => '1', c => c };
        v.push(LETTERS.iter().position(|l| char::from(*l) == c).ok_or_else(|| slip(&format!("\"{c}\" is in no code")))? as u128);
    }
    if v.len() != 28 { return Err(slip(&format!("it has {}", v.len()))); }
    let part = |l: &[u128]| l.iter().fold(0u128, |n, d| n << 5 | d);
    let (body, last) = v.split_at(26);
    let c = part(body).to_be_bytes();
    if body.first().is_some_and(|f| *f > 7) || part(last) != u128::from(check(&c)) { return Err(slip("one of the letters is wrong")); }
    Ok(c)
}
/// A new recovery code. It counts at once, and so does the one before it, until this one was typed back (`confirm`): nobody is ever
/// left with a code on paper that opens nothing, and none in hand.
pub fn new_code(p: &Places) -> Res<String> { let k = get(p)?; new_code_for(p, &k) }
/// The same while the store is open. This computer needn't be able to open it by itself: the password may lock the files.
pub fn new_code_for(p: &Places, k: &Key) -> Res<String> {
    let _one = alone(p)?;
    let mut code = [0u8; 16];
    getrandom::fill(&mut code).map_err(|e| Fault(e.to_string()))?;
    let mut v = mine(p, k)?;
    let new = json!({ "kind": RECOVERY, "made": now(), "name": name_of(&code)?, "sealed": B64.encode(seal::seal(&from_code(&code)?, RECOVERY, &k.raw).map_err(Fault)?) });
    if let Some(l) = v.get_mut("locks").and_then(Value::as_array_mut) { l.retain(|l| kind(l) != RECOVERY || l.get("checked").is_some()); l.push(new); }
    write(p, &v)?;
    k.follow(&v);
    // Both files, as they are on the disk, open with it.
    let good = |f: &PathBuf| Ok::<_, Fault>(read_file(f)?.and_then(|b| serde_json::from_slice(&b).ok()).map(|v: Value| by_code(&v, &code)).transpose()?.flatten().is_some_and(|(n, _)| n.raw == k.raw));
    for f in both(p) { if !good(&f)? { return Err(Fault(format!("The new code doesn't open {}. The one before still counts.", f.display()))); } }
    Ok(write_code(&code))
}
/// The code as the person wrote it down. When it opens the key it is the only one from now on.
pub fn confirm(p: &Places, code: &str) -> Res<bool> {
    let c = read_code(code)?;
    let _one = alone(p)?;
    let mut v = files(p)?.into_iter().next().ok_or_else(|| Fault("There is no key file here.".into()))?;
    let Some((_, i)) = by_code(&v, &c)? else { return Ok(false) };
    let mut n = 0;
    if let Some(l) = v.get_mut("locks").and_then(Value::as_array_mut) {
        if let Some(o) = l.get_mut(i).and_then(Value::as_object_mut) { o.insert("checked".into(), now().into()); o.insert("name".into(), name_of(&c)?.into()); }
        l.retain(|l| { n += 1; kind(l) != RECOVERY || n == i + 1 });
    }
    write(p, &v)?;
    Ok(true)
}
/// The same while the store is open: what is kept of a locked key file (`upkeep`) knows the new code too.
pub fn confirm_for(p: &Places, k: &Key, code: &str) -> Res<bool> { let is = confirm(p, code)?; if is { let _one = alone(p)?; k.follow(&mine(p, k)?); } Ok(is) }
/// On another computer, or after Windows was reset: the code opens the key, and this computer gets a lock of its own for it.
pub fn recover(p: &Places, code: &str) -> Res<bool> {
    let c = read_code(code)?;
    if !p.data.is_dir() { return Err(Fault(format!("There is no store in {}. Put the folder there first.", p.data.display()))); }
    let _one = alone(p)?;
    let l = files(p)?;
    if l.is_empty() { return Err(Fault(format!("There is no key file in {} or in its folder backups. The code opens that file, not the database by itself.", p.data.display()))); }
    for mut v in l {
        let Some((k, _)) = by_code(&v, &c)? else { continue };
        if p.db().exists() && whose(&k, &p.db())? == Whose::Other { return Err(Fault("The code is right for this key file, but the database beside it was made with another key. Nothing was changed.".into())); }
        if by_system(&v).is_err() && lock_here(&mut v, &k, true).is_empty() { return Err(Fault("The code is right, but this computer can't keep a key for your account right now. Sign in and try again.".into())); }
        open_up(&mut v);
        write(p, &v)?;
        return Ok(true);
    }
    Ok(false)
}

/* ---- a safety copy on another disk (safe.rs) ---- */
/// A recovery code: when it was made, and what it is called.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Paper { pub made: i64, pub name: String }
impl Paper { fn of(l: &Value) -> Paper { Paper { made: l.get("made").and_then(Value::as_i64).unwrap_or_default(), name: name(l) } } }
/// The code that counts, or the one that was made and never typed back. None: there is no such one.
pub fn paper(p: &Places, checked: bool) -> Res<Option<Paper>> { Ok(files(p)?.first().map(locks).unwrap_or_default().iter().find(|l| kind(l) == RECOVERY && l.get("checked").is_some() == checked).map(Paper::of)) }
/// The key file for a copy: only the checked recovery code opens it, wherever it lies. The locks of this computer would be of no use there.
/// The second: which code that is. None: there is no such code, and nobody could ever open the copy.
pub fn for_paper(p: &Places, k: &Key) -> Res<Option<(Vec<u8>, Paper)>> {
    let Some(first) = files(p)?.into_iter().next().filter(|v| v.get("id").and_then(Value::as_str) == Some(&hex(&k.id))) else { return Ok(None) };
    let Some(l) = locks(&first).iter().find(|l| kind(l) == RECOVERY && l.get("checked").is_some()) else { return Ok(None) };
    let mut v = blank(k);
    if let Some(o) = v.as_object_mut() { o.insert("locks".into(), json!([l])); }
    Ok(Some((serde_json::to_vec_pretty(&v).map_err(|e| Fault(e.to_string()))?, Paper::of(l))))
}
/// The key of a copy, with the code from the paper. It only reads. None: that code doesn't open it.
pub fn by_paper(p: &Places, code: &str) -> Res<Option<Key>> {
    let c = read_code(code)?;
    for v in files(p)? { if let Some((k, _)) = by_code(&v, &c)? { return Ok(Some(k)); } }
    Ok(None)
}
impl Key {
    /// The key file was changed while a password locks it: this is the one to write again when both files are gone.
    fn follow(&self, v: &Value) { if let Ok(mut c) = self.closed.lock() && c.is_some() { *c = Some(v.clone()); } }
    /// The mark at the beginning of the database: whose it is.
    pub fn mark(&self) -> String { hex(&self.id) } }
/// Is this the paper that belongs to this store? Only looks.
pub fn knows_code(p: &Places, code: &str) -> Res<bool> {
    let c = read_code(code)?;
    for v in files(p)? { if let Some((_, i)) = by_code(&v, &c)? { return Ok(locks(&v).get(i).is_some_and(|l| l.get("checked").is_some())); } }
    Ok(false)
}

/// The password is no lock any more.
fn open_up(v: &mut Value) {
    if let Some(o) = v.as_object_mut() { o.remove("closed"); }
    if let Some(l) = v.get_mut("locks").and_then(Value::as_array_mut) { l.retain(|l| kind(l) != PASSWORD); }
}
fn by_lock(v: &Value, l: &Value, with: &[u8; 32]) -> Option<Key> { right(v, seal::open(with, PASSWORD, &sealed(l)?)?) }
/// The key, opened with the password after a start. What came of the work on it goes along: the sign-in checks the same password.
/// There can be two such locks when a new password was cut off. The one that was typed counts from now on.
pub fn by_password(p: &Places, password: &str) -> Res<Option<(Key, Way, crate::login::password::Root)>> {
    let _one = alone(p)?;
    let mut done: Vec<(Way, crate::login::password::Root)> = Vec::new(); // both files have the same ones: no work is done twice
    for mut v in files(p)? {
        for l in locks(&v).iter().filter(|l| kind(l) == PASSWORD).cloned().collect::<Vec<_>>() {
            let Some(way) = Way::read(&l) else { continue };
            let root = match done.iter().position(|(w, _)| *w == way) { Some(i) => done.swap_remove(i).1, None => way.work(password).map_err(Fault)? };
            let Some(k) = by_lock(&v, &l, &root.files().map_err(Fault)?) else { done.push((way, root)); continue };
            if let Some(a) = v.get_mut("locks").and_then(Value::as_array_mut) { a.retain(|x| kind(x) != PASSWORD || *x == l); }
            let b = serde_json::to_vec_pretty(&v).map_err(|e| Fault(e.to_string()))?;
            if !both(p).iter().all(|f| read_file(f).ok().flatten().as_deref() == Some(&b)) && let Err(e) = write(p, &v) { log::line(&format!("the two key files are not the same yet: {e}")); }
            if let Ok(mut c) = k.closed.lock() { *c = Some(v); }
            return Ok(Some((k, way, root)));
        }
    }
    Ok(None)
}
/// The key file that is open here, for a change of its locks.
fn mine(p: &Places, k: &Key) -> Res<Value> { files(p)?.into_iter().find(|v| right(v, k.raw.to_vec()).is_some()).ok_or_else(|| Fault("The key file on the disk is not the one of this store.".into())) }
/// One more lock: this password. Both files are read again and opened with it before anything else happens.
fn add(p: &Places, k: &Key, way: &Way, with: &[u8; 32]) -> Res<Value> {
    let mut v = mine(p, k)?;
    let mut new = way.write();
    if let Some(o) = new.as_object_mut() { o.insert("kind".into(), PASSWORD.into()); o.insert("made".into(), now().into()); o.insert("sealed".into(), B64.encode(seal::seal(with, PASSWORD, &k.raw).map_err(Fault)?).into()); }
    if let Some(l) = v.get_mut("locks").and_then(Value::as_array_mut) { l.push(new.clone()); }
    write(p, &v)?;
    for f in both(p) {
        let read = read_file(&f)?.and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        if !read.is_some_and(|v| locks(&v).contains(&new) && by_lock(&v, &new, with).is_some_and(|n| n.raw == k.raw)) { return Err(Fault(format!("{} does not open with the password. Nothing was changed.", f.display()))); }
    }
    Ok(v)
}
/// From now on only this password and the paper open the store. Not without a paper that was checked.
pub fn close(p: &Places, k: &Key, way: &Way, with: &[u8; 32]) -> Res<()> {
    if recovery(p)? != "checked" { return Err(Fault("Make a recovery code first, and type it in once.".into())); }
    let _one = alone(p)?;
    let before = mine(p, k)?;
    let mut v = add(p, k, way, with)?;
    if let Some(l) = v.get_mut("locks").and_then(Value::as_array_mut) { l.retain(|l| !BY_ITSELF.contains(&kind(l)) && (kind(l) != PASSWORD || Way::read(l).as_ref() == Some(way))); }
    if let Some(o) = v.as_object_mut() { o.insert("closed".into(), true.into()); }
    if let Err(e) = write(p, &v) { let _ = write(p, &before); return Err(e); }
    if let Ok(mut c) = k.closed.lock() { *c = Some(v); }
    Ok(())
}
/// A new password for a store that is closed: both open it until `only` says that the new one is kept everywhere.
pub fn also(p: &Places, k: &Key, way: &Way, with: &[u8; 32]) -> Res<()> { let _one = alone(p)?; add(p, k, way, with).map(|v| { if let Ok(mut c) = k.closed.lock() { *c = Some(v); } }) }
pub fn only(p: &Places, k: &Key, way: &Way) -> Res<()> {
    let _one = alone(p)?;
    let mut v = mine(p, k)?;
    if !locks(&v).iter().any(|l| Way::read(l).as_ref() == Some(way)) { return Err(Fault("The new password is no lock of the store.".into())); }
    if let Some(l) = v.get_mut("locks").and_then(Value::as_array_mut) { l.retain(|l| kind(l) != PASSWORD || Way::read(l).as_ref() == Some(way)); }
    write(p, &v)?;
    if let Ok(mut c) = k.closed.lock() { *c = Some(v); }
    Ok(())
}
/// The system opens the store by itself again. It stays closed when the system can't keep a key right now.
pub fn reopen(p: &Places, k: &Key) -> Res<()> {
    let _one = alone(p)?;
    let mut v = mine(p, k)?;
    if lock_here(&mut v, k, true).is_empty() && by_system(&v).is_err() { return Err(Fault("This computer can't keep a key for your account right now. Sign in to Windows and try again. Your files are still locked with your password.".into())); }
    open_up(&mut v);
    write(p, &v)?;
    if let Ok(mut c) = k.closed.lock() { *c = None; }
    Ok(())
}
/// The chats, notes and lists that lie readable beside the store until 1.0 is out: while they do, no lock on the store keeps anybody from reading them.
pub fn readable(p: &Places) -> bool {
    let has = |d: &Path, want: &dyn Fn(&str) -> bool| list(d).map_or(true, |l| l.iter().any(|f| f.file_name().and_then(|n| n.to_str()).is_some_and(want)));
    has(&p.chats, &|n| (n.starts_with("c_") && n.ends_with(".json")) || n == "memory.json") || has(&p.studio, &|n| n.starts_with("gallery") && n.contains(".jsonl")) || has(&p.data.join("before"), &|_| true)
}
