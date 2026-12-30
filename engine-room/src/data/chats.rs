//! Chats. Today's page sends a whole chat at every save, as one list of messages. In here the messages are a tree: each knows the
//! one before it, and a chat remembers which branch is showing, because the new Chat (1.0) branches where you edit. A save from
//! today's page changes the branch that is showing and leaves every other one alone.
//!
//! Every field of a chat and of a message is kept as it came. Pictures (and other files) inside a message become files of their own, and
//! are put back when the chat is asked for, so what the page gets is what it once sent.
use super::{Data, Fault, HERE, ME, Res, at, json, read_file};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use rusqlite::{Connection, OptionalExtension};
use serde_json::Value;
use std::{io::Write, path::{Path, PathBuf}, sync::atomic::{AtomicU64, Ordering::Relaxed}};

/// Stands where a picture was: this, its content's hash, ":" and what came before the content. No page writes such a text; one
/// that starts like it is kept with one more ":".
const MARK: &str = "\u{1}ns-file:";
const SMALL: usize = 1024; // shorter ones stay where they are
pub const PLACE: &str = "attachments";

/// c_ and 6 to 40 letters and digits: it is also the name of a file.
pub fn good_id(id: &str) -> bool { id.strip_prefix("c_").is_some_and(|r| (6..=40).contains(&r.len()) && r.bytes().all(|b| b.is_ascii_alphanumeric())) }

struct Picture { hash: String, bytes: usize, file: String }
pub struct Message { pub id: Option<String>, role: Option<String>, pub body: String, pictures: Vec<Picture> }
/// A chat ready to be written: its pictures are on the disk already.
pub struct Chat { pub head: Value, listed: bool, preview: String, pub messages: Vec<Message> }

/// Writes a file so that it is either there and whole, or not there at all.
pub fn write_whole(path: &Path, b: &[u8]) -> Res<()> {
    if let Some(d) = path.parent() { at(d, std::fs::create_dir_all(d))?; }
    static N: AtomicU64 = AtomicU64::new(0); // a name for each: two may write the same file at once
    let half = path.with_file_name(format!("{}.{}-{}.half", path.file_name().unwrap_or_default().to_string_lossy(), std::process::id(), N.fetch_add(1, Relaxed)));
    at(&half, std::fs::File::create(&half).and_then(|mut f| { f.write_all(b)?; f.sync_all() }))?;
    // On Windows a file that is just being read (a backup, a virus scanner) can't be replaced: a moment later it can.
    for wait in [20, 50, 100, 200, 400] { if std::fs::rename(&half, path).is_ok() { return Ok(()); } std::thread::sleep(std::time::Duration::from_millis(wait)); }
    at(path, std::fs::rename(&half, path)).inspect_err(|_| { let _ = std::fs::remove_file(&half); })
}
/// Every text in a value, changed where `f` gives another.
fn texts(v: &mut Value, f: &mut impl FnMut(&str) -> Res<Option<String>>) -> Res<()> {
    match v {
        Value::String(s) => if let Some(n) = f(s)? { *s = n; },
        Value::Array(a) => for x in a { texts(x, f)?; },
        Value::Object(o) => for x in o.values_mut() { texts(x, f)?; },
        _ => {}
    }
    Ok(())
}
/// The first 120 letters of the first thing you wrote, for the list. Counted as the page counts, and never half an emoji.
fn preview(messages: &[Value]) -> String {
    let first = messages.iter().find(|m| m.get("role").and_then(Value::as_str) == Some("user")).map_or("", |m| json::text(m.get("text")));
    let (mut left, mut out, mut l) = (120, String::new(), first.chars());
    while let Some(c) = l.next() {
        let half = if c == json::SIGN { l.next() } else { None }; // half an emoji is kept as two characters (json.rs)
        let n = if half.is_some_and(|h| h != json::SIGN) { 1 } else { c.len_utf16() };
        if left < n { break; }
        left -= n;
        out.push(c);
        out.extend(half);
    }
    out
}

impl Data {
    fn picture_file(&self, file: &str) -> PathBuf { self.places.data.join(PLACE).join(file) }
    pub fn prepare(&self, v: Value) -> Res<Chat> {
        let Value::Object(mut head) = v else { return Err(Fault("not a chat".into())) };
        let listed = matches!(head.get("messages"), Some(Value::Array(_)));
        let list = if listed { match head.get_mut("messages").map(Value::take) { Some(Value::Array(a)) => a, _ => Vec::new() } } else { Vec::new() };
        let preview = preview(&list);
        let mut messages = Vec::with_capacity(list.len());
        for mut m in list {
            let mut pictures = Vec::new();
            texts(&mut m, &mut |s| {
                if s.starts_with(MARK) { return Ok(Some(format!("{MARK}:{s}"))); }
                let Some((before, b)) = s.strip_prefix("data:").filter(|_| s.len() >= SMALL).and_then(|s| s.split_once(";base64,")).filter(|(b, _)| b.len() < 200) else { return Ok(None) };
                // Only when it comes back letter for letter.
                let Some(raw) = B64.decode(b).ok().filter(|r| B64.encode(r) == b) else { return Ok(None) };
                let hash = crate::sha256_hex(&raw);
                let end = match before.split(';').next().unwrap_or_default() { "image/png" => "png", "image/jpeg" => "jpg", "image/webp" => "webp", "image/gif" => "gif", _ => "bin" };
                let file = format!("{}/{hash}.{end}", hash.get(..2).unwrap_or_default());
                let path = self.picture_file(&file);
                let whole = || std::fs::metadata(&path).map(|m| m.len()).ok() == Some(raw.len() as u64);
                if !whole() && let Err(e) = write_whole(&path, &raw) && !whole() { return Err(e); } // another save may have written the same one meanwhile
                let new = format!("{MARK}{file}:data:{before};base64,");
                if !pictures.iter().any(|p: &Picture| p.file == file) { pictures.push(Picture { hash, bytes: raw.len(), file }); }
                Ok(Some(new))
            })?;
            let of = |k: &str| m.get(k).and_then(Value::as_str).map(str::to_string);
            messages.push(Message { id: of("id"), role: of("role"), body: json::write(&m), pictures });
        }
        Ok(Chat { head: Value::Object(head), listed, preview, messages })
    }
    /// The page's save. Only what is different is written: one more message in a long chat is one more row.
    pub fn put(&self, t: &Connection, id: &str, chat: Chat) -> Res<()> {
        let updated = json::number(chat.head.get("updated")).unwrap_or_default();
        let (n, shown): (i64, Option<i64>) = t.query_row("INSERT INTO chats(owner, id, device, head, listed, updated, count, preview) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            ON CONFLICT(owner, id) DO UPDATE SET head = excluded.head, listed = excluded.listed, updated = excluded.updated, count = excluded.count, preview = excluded.preview RETURNING n, shown",
            (ME, id, HERE, json::write(&chat.head), chat.listed, updated, chat.messages.len() as i64, &chat.preview), |r| Ok((r.get(0)?, r.get(1)?)))?;
        let old = branch(t, shown)?;
        let same = old.iter().zip(&chat.messages).take_while(|((_, id, _), m)| *id == m.id).count();
        let mut last = None;
        for ((row, _, body), m) in old.iter().zip(&chat.messages).take(same) {
            if *body != m.body {
                t.execute("UPDATE messages SET role = ?2, body = ?3 WHERE n = ?1", (row, &m.role, &m.body))?;
                t.execute("DELETE FROM attachments WHERE message = ?1", [row])?;
                belongs(t, *row, m)?;
            }
            last = Some(*row);
        }
        // What the page took out of this branch is gone, except where another branch still hangs on it.
        for (row, _, _) in old.iter().skip(same).rev() { t.execute("DELETE FROM messages WHERE n = ?1 AND NOT EXISTS(SELECT 1 FROM messages WHERE parent = ?1)", [row])?; }
        for m in chat.messages.iter().skip(same) {
            t.execute("INSERT INTO messages(owner, chat, parent, id, role, body) VALUES(?1, ?2, ?3, ?4, ?5, ?6)", (ME, n, last, &m.id, &m.role, &m.body))?;
            let row = t.last_insert_rowid();
            belongs(t, row, m)?;
            last = Some(row);
        }
        t.execute("UPDATE chats SET shown = ?2 WHERE n = ?1", (n, last))?;
        t.execute("DELETE FROM deleted WHERE kind = 'chats' AND item = ?1", [n])?; // still open on another device, and saved there again
        Ok(())
    }
    /// A picture whose file is gone from the store's folder is still in the old chat file: what that holds is written into the folder again.
    fn refill(&self, id: &str) -> Res<()> {
        for p in [self.places.chats.join(format!("{id}.json")), self.places.chats.join(".trash").join(format!("{id}.json"))] { if let Some((v @ Value::Object(_), _)) = read_file(&p)?.and_then(|b| json::read(&b)) { self.prepare(v)?; } }
        Ok(())
    }
    /// A chat as the page sent it. The second: pictures that are gone here and in the old file (their place stays empty). One that only
    /// can't be read right now is an error: the page would save its empty place for good.
    pub fn chat(&self, id: &str, gone_too: bool) -> Res<Option<(Value, Vec<String>)>> {
        let c = self.db()?;
        let Some((n, head, listed, shown, gone)) = c.query_row("SELECT n, head, listed, shown, EXISTS(SELECT 1 FROM deleted WHERE kind = 'chats' AND item = n) FROM chats WHERE owner = ?1 AND id = ?2", (ME, id), |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, bool>(2)?, r.get::<_, Option<i64>>(3)?, r.get::<_, bool>(4)?))).optional()? else { return Ok(None) };
        if gone && !gone_too { return Ok(None); }
        let rows = branch(&c, shown)?;
        drop(c); // the pictures are read without holding anybody up
        let parse = |t: &str| json::read(t.as_bytes()).map(|v| v.0).ok_or_else(|| Fault(format!("chat {n}: a row that can't be read")));
        let mut v = parse(&head)?;
        let mut missing = Vec::new();
        let mut looked = false;
        if listed {
            let mut list = Vec::with_capacity(rows.len());
            for (_, _, body) in &rows {
                let mut m = parse(body)?;
                texts(&mut m, &mut |s| {
                    let Some(rest) = s.strip_prefix(MARK) else { return Ok(None) };
                    if let Some(kept) = rest.strip_prefix(':') { return Ok(Some(kept.to_string())); }
                    let Some((file, before)) = rest.split_once(':') else { return Ok(None) };
                    let p = self.picture_file(file);
                    let mut b = read_file(&p)?;
                    if b.is_none() && !looked { looked = true; self.refill(id)?; b = read_file(&p)?; }
                    match b { Some(b) => { let mut s = String::with_capacity(before.len() + b.len() * 4 / 3 + 4); s.push_str(before); B64.encode_string(b, &mut s); Ok(Some(s)) } None => { missing.push(file.to_string()); Ok(Some(String::new())) } }
                })?;
                list.push(m);
            }
            if let Some(o) = v.as_object_mut() { o.insert("messages".into(), Value::Array(list)); }
        }
        Ok(Some((v, missing)))
    }
}
fn belongs(t: &Connection, row: i64, m: &Message) -> Res<()> {
    for p in &m.pictures { t.execute("INSERT INTO attachments(owner, message, hash, bytes, device, place, file) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)", (ME, row, &p.hash, p.bytes as i64, HERE, PLACE, &p.file))?; }
    Ok(())
}
/// The messages from the first to this one: (row, the page's own id, body).
#[allow(clippy::type_complexity)]
pub fn branch(c: &Connection, last: Option<i64>) -> Res<Vec<(i64, Option<String>, String)>> {
    let Some(last) = last else { return Ok(Vec::new()) };
    let mut q = c.prepare_cached("WITH RECURSIVE b(n, parent, up) AS (SELECT n, parent, 0 FROM messages WHERE n = ?1 UNION ALL SELECT m.n, m.parent, b.up + 1 FROM messages m JOIN b ON m.n = b.parent) SELECT m.n, m.id, m.body FROM b JOIN messages m ON m.n = b.n ORDER BY b.up DESC")?;
    Ok(q.query_map([last], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?)
}
