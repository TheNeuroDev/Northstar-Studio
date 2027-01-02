//! Chats. Today's page sends a whole chat at every save, as one list of messages. In here the messages are a tree: each knows the
//! one before it, and a chat remembers which branch is showing, because the new Chat (1.0) branches where you edit. A save from
//! today's page changes the branch that is showing and leaves every other one alone.
//!
//! Every field of a chat and of a message is kept as it came. Pictures (and other files) inside a message become files of their own, and
//! are put back when the chat is asked for, so what the page gets is what it once sent.
use super::{Data, Fault, HERE, ME, Res, at, json, now, read_file};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use rusqlite::{Connection, OptionalExtension};
use serde_json::Value;
use std::{collections::HashMap, io::Write, path::Path, sync::atomic::{AtomicU64, Ordering::Relaxed}};

/// Stands where a picture was: this, its content's hash, ":" and what came before the content. No page writes such a text; one
/// that starts like it is kept with one more ":".
pub const MARK: &str = "\u{1}ns-file:";
/// Stands where a long text was that the new Chat took out of a file: the store's file that has it.
pub const TEXT: &str = "\u{1}ns-text:";
/// Stands for something that only the new Chat knows (the file itself, pictures of its pages): today's page gets an empty text for it.
pub const KEEP: &str = "\u{1}ns-keep:";
const SMALL: usize = 1024; // shorter ones stay where they are
pub const PLACE: &str = "attachments";

/// c_ and 6 to 40 letters and digits: it is also the name of a file.
/// A private chat's: only the new Chat knows it, and nothing of it reaches the disk.
pub fn private_id(id: &str) -> bool { id.strip_prefix("p_").is_some_and(|r| (6..=40).contains(&r.len()) && r.bytes().all(|b| b.is_ascii_alphanumeric())) }
pub fn good_id(id: &str) -> bool { id.strip_prefix("c_").is_some_and(|r| (6..=40).contains(&r.len()) && r.bytes().all(|b| b.is_ascii_alphanumeric())) }

struct Picture { hash: String, bytes: usize, file: String }
pub struct Message { pub id: Option<String>, role: Option<String>, pub body: String, pictures: Vec<Picture> }
/// A chat ready to be written: its pictures are on the disk already.
pub struct Chat { pub head: Value, listed: bool, preview: String, pub messages: Vec<Message> }

/// In which order requests came in. A save with photos takes longer than the one that follows it: without this the older one would win.
#[derive(Clone, Copy)]
pub struct Turn(u64);
impl Turn { pub fn next() -> Turn { static N: AtomicU64 = AtomicU64::new(1); Turn(N.fetch_add(1, Relaxed)) } }
/// For each chat the newest save and the newest delete.
pub type Turns = HashMap<String, (u64, u64)>;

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
/// What a write left behind that was cut off. Only at a start: nobody else writes then.
pub fn no_halves(dir: &Path) -> Res<()> { for p in super::list(dir)?.iter().filter(|p| p.extension().is_some_and(|e| e == "half")) { let _ = std::fs::remove_file(p); } Ok(()) }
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
    /// Bytes as the store's file of this name (`key.name`), sealed. A private chat's stay in memory.
    pub fn keep_as(&self, file: &str, raw: &[u8]) -> Res<()> {
        if let Some(i) = &self.inside { i.lock().map_err(|_| Fault("the store is not usable any more".into()))?.entry(file.into()).or_insert_with(|| raw.into()); return Ok(()); }
        let (name, size) = (format!("{PLACE}/{file}"), raw.len() + crate::seal::MORE);
        let path = self.places.data.join(&name);
        let whole = || std::fs::metadata(&path).map(|m| m.len()).ok() == Some(size as u64);
        if !whole() { if let Err(e) = self.write_sealed(&name, raw) && !whole() { return Err(e); } } // another save may have written the same one meanwhile
        // Today's date, so that it isn't cleaned away before the chat that takes it is saved.
        else { let _ = std::fs::File::options().write(true).open(&path).and_then(|f| f.set_modified(std::time::SystemTime::now())); }
        Ok(())
    }
    /// What is in it. None: it is not there. The end that its address has in the page (tree.rs: `file_of`) is no part of the name here.
    pub fn bytes_of(&self, file: &str) -> Res<Option<Vec<u8>>> {
        let file = file.split('.').next().unwrap_or_default();
        match &self.inside { Some(i) => Ok(i.lock().ok().and_then(|i| i.get(file).map(|b| b.to_vec()))), None => self.read_sealed(&format!("{PLACE}/{file}")) }
    }
    pub fn prepare(&self, v: Value) -> Res<Chat> {
        let Value::Object(mut head) = v else { return Err(Fault("not a chat".into())) };
        let listed = matches!(head.get("messages"), Some(Value::Array(_)));
        let list = if listed { match head.get_mut("messages").map(Value::take) { Some(Value::Array(a)) => a, _ => Vec::new() } } else { Vec::new() };
        let preview = preview(&list);
        let mut messages = Vec::with_capacity(list.len());
        for mut m in list {
            let mut pictures = Vec::new();
            texts(&mut m, &mut |s| {
                if let Some(t) = escaped(s) { return Ok(Some(t)); }
                let Some((before, b)) = s.strip_prefix("data:").filter(|_| s.len() >= SMALL).and_then(|s| s.split_once(";base64,")).filter(|(b, _)| b.len() < 200) else { return Ok(None) };
                // Only when it comes back letter for letter.
                let Some(raw) = B64.decode(b).ok().filter(|r| B64.encode(r) == b) else { return Ok(None) };
                let hash = crate::sha256_hex(&raw);
                let file = self.key.name(&hash)?; // neither the content's hash nor its kind: a name tells nothing
                self.keep_as(&file, &raw)?;
                let new = format!("{MARK}{file}:data:{before};base64,");
                if !pictures.iter().any(|p: &Picture| p.file == file) { pictures.push(Picture { hash, bytes: raw.len(), file }); }
                Ok(Some(new))
            })?;
            let of = |k: &str| m.get(k).and_then(Value::as_str).map(str::to_string);
            messages.push(Message { id: of("id"), role: of("role"), body: json::write(&m), pictures });
        }
        Ok(Chat { head: Value::Object(head), listed, preview, messages })
    }
    /// The page's save. Only what is different is written: one more message in a long chat is one more row. What the new Chat wrote is never
    /// changed by it, and while that is on nothing is taken out either: a page that didn't know the last messages only makes another branch.
    pub fn put(&self, t: &Connection, id: &str, mut chat: Chat) -> Res<()> {
        let mut updated = json::number(chat.head.get("updated")).unwrap_or_default();
        let mut before = None;
        if self.branching.load(Relaxed) && let Some((at, name, count, preview)) = t.query_row("SELECT updated, CASE WHEN json_extract(more, '$.rough') = ?3 OR EXISTS(SELECT 1 FROM json_each(more, '$.was') WHERE value = ?3) THEN json_extract(head, '$.title') END, count, preview FROM chats WHERE owner = ?1 AND id = ?2", (ME, id, json::text(chat.head.get("title"))), |r| Ok((r.get::<_, f64>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, i64>(2)?, r.get::<_, String>(3)?))).optional()? {
            // It still has the first words or an older name, and the chat has got a better one since.
            if let (Some(name), Some(o)) = (name, chat.head.as_object_mut()) { o.insert("title".into(), name.into()); }
            updated = updated.max(at);
            before = Some((count, preview));
        }
        let (n, shown): (i64, Option<i64>) = t.query_row("INSERT INTO chats(owner, id, device, head, listed, updated, count, preview) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            ON CONFLICT(owner, id) DO UPDATE SET head = excluded.head, listed = excluded.listed, updated = excluded.updated, count = excluded.count, preview = excluded.preview RETURNING n, shown",
            (ME, id, HERE, json::write(&chat.head), chat.listed, updated, chat.messages.len() as i64, &chat.preview), |r| Ok((r.get(0)?, r.get(1)?)))?;
        let old = branch(t, shown)?;
        let same = old.iter().zip(&chat.messages).take_while(|((_, id, _), m)| *id == m.id).count();
        let mut last = None;
        for ((row, _, body), m) in old.iter().zip(&chat.messages).take(same) {
            if *body != m.body && !by_new(body) {
                t.execute("UPDATE messages SET role = ?2, body = ?3 WHERE n = ?1", (row, &m.role, &m.body))?;
                t.execute("DELETE FROM attachments WHERE message = ?1", [row])?;
                belongs(t, *row, m)?;
            }
            last = Some(*row);
        }
        let keeps = self.branching.load(Relaxed);
        // It knew less, and has nothing new: what shows stays.
        if keeps && same == chat.messages.len() && old.len() > same { t.execute("UPDATE chats SET count = ?2 WHERE n = ?1", (n, old.len() as i64))?; return Ok(()); }
        // It still shows an older version: what it has of that one is here already, and is followed as far as it goes.
        let mut known = same;
        if keeps {
            let mut q = t.prepare_cached("SELECT n, body FROM messages WHERE chat = ?1 AND parent IS ?2 AND (id = ?3 OR id IS NULL AND ?3 IS NULL AND body = ?4) ORDER BY n DESC LIMIT 1")?;
            for m in chat.messages.iter().skip(same) {
                let Some((row, body)) = q.query_row((n, last, &m.id, &m.body), |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).optional()? else { break };
                if body != m.body && !by_new(&body) { t.execute("UPDATE messages SET role = ?2, body = ?3 WHERE n = ?1", (row, &m.role, &m.body))?; t.execute("DELETE FROM attachments WHERE message = ?1", [row])?; belongs(t, row, m)?; }
                last = Some(row);
                known += 1;
            }
            if known > same && known == chat.messages.len() && let Some((count, preview)) = before { t.execute("UPDATE chats SET count = ?2, preview = CASE WHEN ?4 THEN preview ELSE ?3 END WHERE n = ?1", (n, count, preview, same > 0))?; return Ok(()); }
        }
        // What the page took out of this branch is gone, except where another branch still hangs on it.
        for (row, _, _) in old.iter().skip(same).rev().filter(|_| !keeps) { t.execute("DELETE FROM messages WHERE n = ?1 AND state IS NULL AND NOT EXISTS(SELECT 1 FROM messages WHERE parent = ?1)", [row])?; }
        for m in chat.messages.iter().skip(known) {
            t.execute("INSERT INTO messages(owner, chat, parent, id, role, body) VALUES(?1, ?2, ?3, ?4, ?5, ?6)", (ME, n, last, &m.id, &m.role, &m.body))?;
            let row = t.last_insert_rowid();
            belongs(t, row, m)?;
            last = Some(row);
        }
        t.execute("UPDATE chats SET shown = ?2 WHERE n = ?1", (n, last))?;
        Ok(())
    }
    pub fn undelete(&self, t: &Connection, id: &str) -> Res<()> { t.execute("DELETE FROM deleted WHERE kind = 'chats' AND item = (SELECT n FROM chats WHERE owner = ?1 AND id = ?2)", (ME, id))?; Ok(()) }
    fn turns(&self) -> Res<std::sync::MutexGuard<'_, Turns>> { self.turns.lock().map_err(|_| Fault("the store is not usable any more".into())) }
    /// What today's page sends at every save. False: that is no chat.
    #[cfg(test)]
    pub fn save_chat(&self, raw: &[u8]) -> Res<bool> { self.save_chat_at(raw, Turn::next()) }
    /// `turn`: when the request came in. The result is as if every save and delete of a chat had waited for the one before it.
    pub fn save_chat_at(&self, raw: &[u8], turn: Turn) -> Res<bool> {
        let Some((v @ Value::Object(_), _)) = json::read(raw) else { return Ok(false) };
        let id = json::text(v.get("id")).to_string();
        if !good_id(&id) { return Ok(false); }
        let chat = self.prepare(v)?;
        let mut c = self.db()?;
        let (saved, gone) = self.turns()?.get(&id).copied().unwrap_or_default();
        if turn.0 < saved { return Ok(true); } // a later one is in already, and it is the whole chat
        let t = c.transaction()?;
        self.put(&t, &id, chat)?;
        if turn.0 > gone { self.undelete(&t, &id)?; } // still open on another device, and saved there again
        self.behind(&t, &format!("chats/{id}"))?;
        t.commit()?;
        let name = format!("chats/{id}");
        self.turns()?.insert(id, (turn.0, gone));
        drop(c);
        self.write_changed(&[name])?;
        Ok(true)
    }
    /// They wait in Recently deleted for 30 days.
    #[cfg(test)]
    pub fn delete_chats(&self, ids: &[String]) -> Res<()> { self.delete_chats_at(ids, Turn::next()) }
    pub fn delete_chats_at(&self, ids: &[String], turn: Turn) -> Res<()> {
        let mut c = self.db()?;
        let ids: Vec<&String> = { let l = self.turns()?; ids.iter().filter(|i| l.get(*i).is_none_or(|(saved, _)| *saved < turn.0)).collect() };
        let t = c.transaction()?;
        for id in &ids { t.execute("DELETE FROM answers WHERE owner = ?1 AND chat = ?2", (ME, id))?; if t.execute("INSERT OR IGNORE INTO deleted(owner, kind, item, at, device) SELECT owner, 'chats', n, ?3, device FROM chats WHERE owner = ?1 AND id = ?2", (ME, id, now()))? > 0 { self.behind(&t, &format!("chats/{id}"))?; } }
        t.commit()?;
        let names: Vec<String> = ids.iter().map(|id| format!("chats/{id}")).collect();
        { let mut l = self.turns()?; for id in ids.into_iter().filter(|i| good_id(i)) { l.entry(id.clone()).or_default().1 = turn.0; } }
        drop(c);
        self.write_changed(&names)
    }
    /// It came back: a slower save from before the delete doesn't delete it again.
    pub fn came_back(&self, id: &str) -> Res<()> { if let Some(t) = self.turns()?.get_mut(id) { t.1 = 0; } Ok(()) }
    /// The list, the newest first. A chat whose date is no date comes last, instead of spoiling the list (review problem 223).
    pub fn chat_list(&self) -> Res<String> {
        let c = self.db()?;
        let mut q = c.prepare_cached("SELECT id, head, count, preview FROM chats c WHERE owner = ?1 AND NOT EXISTS(SELECT 1 FROM deleted WHERE kind = 'chats' AND item = c.n) ORDER BY updated DESC, n DESC")?;
        let l = q.query_map([ME], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, String>(3)?)))?.collect::<Result<Vec<_>, _>>()?;
        let of = |(id, head, count, preview): (String, String, i64, String)| { let h = json::read(head.as_bytes()).map(|v| v.0).unwrap_or_default(); serde_json::json!({ "id": id, "title": json::text(h.get("title")), "created": h.get("created"), "updated": h.get("updated"), "count": count, "preview": preview }) };
        Ok(json::write(&serde_json::json!({ "chats": l.into_iter().map(of).collect::<Vec<_>>() })))
    }
    /// A picture whose file is gone from the store's folder is still in the old chat file: what that holds is written into the folder again.
    fn refill(&self, id: &str) -> Res<()> {
        for p in [self.places.chats.join(format!("{id}.json")), self.places.chats.join(".trash").join(format!("{id}.json"))] { if let Some((v @ Value::Object(_), _)) = read_file(&p)?.and_then(|b| json::read(&b)) { self.prepare(v)?; } }
        Ok(())
    }
    /// A chat as the page sent it. The second: pictures that are gone here and in the old file (their place stays empty). One that only
    /// can't be read right now is an error: the page would save its empty place for good.
    pub fn chat(&self, id: &str, gone_too: bool) -> Res<Option<(Value, Vec<String>)>> { self.chat_with(id, gone_too, true) }
    /// The same as it stands in the old file, which any program can read: of what the new Chat wrote it gets no picture and no file's text.
    /// They are in the store only, and a line says so in their place.
    pub fn chat_for_file(&self, id: &str) -> Res<Option<(Value, Vec<String>)>> { self.chat_with(id, true, false) }
    fn chat_with(&self, id: &str, gone_too: bool, whole: bool) -> Res<Option<(Value, Vec<String>)>> {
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
                if !whole && by_new(body) { without_files(&mut m); }
                texts(&mut m, &mut |s| {
                    if s.starts_with(KEEP) { return Ok(Some(String::new())); }
                    if let Some(file) = s.strip_prefix(TEXT) { return Ok(Some(self.bytes_of(file)?.map_or_else(|| { missing.push(file.to_string()); String::new() }, |b| String::from_utf8_lossy(&b).into_owned()))); }
                    let Some(rest) = s.strip_prefix(MARK) else { return Ok(None) };
                    if let Some(kept) = rest.strip_prefix(':') { return Ok(Some(kept.to_string())); }
                    let Some((file, before)) = rest.split_once(':') else { return Ok(None) };
                    let name = format!("{PLACE}/{file}");
                    let mut b = self.read_sealed(&name)?;
                    if b.is_none() && !looked { looked = true; self.refill(id)?; b = self.read_sealed(&name)?; }
                    match b { Some(b) => { let mut s = String::with_capacity(before.len() + b.len() * 4 / 3 + 4); s.push_str(before); B64.encode_string(b, &mut s); Ok(Some(s)) } None => { missing.push(file.to_string()); Ok(Some(String::new())) } }
                })?;
                list.push(m);
            }
            if let Some(o) = v.as_object_mut() { o.insert("messages".into(), Value::Array(list)); }
        }
        Ok(Some((v, missing)))
    }
}
/// A person's or a model's own text that looks like one of the marks is no mark.
pub fn escaped(s: &str) -> Option<String> { [MARK, TEXT, KEEP].iter().any(|m| s.starts_with(m)).then(|| format!("{MARK}:{s}")) }
pub fn unescaped(s: &str) -> &str { s.strip_prefix(MARK).and_then(|r| r.strip_prefix(':')).unwrap_or(s) }
const ELSEWHERE: &str = "[It is kept in Northstar's store. Open this chat in the new Chat to read it.]";
fn without_files(m: &mut Value) {
    let Some(o) = m.as_object_mut() else { return };
    if let Some(Value::Array(l)) = o.shift_remove("images") {
        let t = format!("{}\n\n[{} here. Open this chat in the new Chat to see {}.]", json::text(o.get("text")), if l.len() == 1 { "A picture was".into() } else { format!("{} pictures were", l.len()) }, if l.len() == 1 { "it" } else { "them" });
        o.insert("text".into(), t.trim_start().into());
    }
    for f in o.get_mut("files").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_object_mut) {
        for k in ["frames", "scans", "sound", "original"] { f.shift_remove(k); }
        f.insert("text".into(), ELSEWHERE.into());
    }
}
/// Was this message written by the new Chat?
pub fn by_new(body: &str) -> bool { body.contains("\"v\":1") && json::read(body.as_bytes()).is_some_and(|(v, _)| v.get("v").and_then(Value::as_i64) == Some(1)) }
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
