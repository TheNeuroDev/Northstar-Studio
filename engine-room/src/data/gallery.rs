//! The gallery's list. The pictures, videos and songs stay where they are: a row says which device has the file, in which folder.
//! A deleted entry's files wait in Studio\.trash. The store always writes down first what it is about to move, so when the program
//! ends in the middle, the next start finishes it.
use super::{Data, Fault, HERE, ME, Res, chats, json, now, old};
use crate::{files as disk, log};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{Value, json};
use std::{io::{Read, Seek, SeekFrom}, path::Path, time::{Duration, SystemTime}};

pub const PLACE: &str = "studio";
/// How long deleted things wait: 30 days.
pub const KEEP: i64 = 30 * 86_400_000;
pub struct Row { pub n: i64, pub id: String, pub hash: String, pub gone: bool }
pub fn hash(v: &Value) -> String { crate::sha256_hex(json::write(v).as_bytes()) }
pub fn id(v: &Value) -> String { v.get("id").map(|i| i.as_str().map_or_else(|| i.to_string(), str::to_string)).unwrap_or_default() }
/// The files that belong to an entry, as paths inside the Studio folder: the thing itself, its small picture, a model's parts.
pub fn files(v: &Value) -> Vec<String> {
    let mut l: Vec<String> = Vec::new();
    let one = ["file", "thumb", "mesh"].into_iter().filter_map(|k| v.get(k));
    for f in one.chain(v.get("files").and_then(Value::as_object).into_iter().flat_map(|o| o.values())).filter_map(Value::as_str).filter(|f| !f.is_empty()) { if !l.iter().any(|x| x == f) { l.push(f.to_string()); } }
    l
}
pub fn rows(c: &Connection) -> Res<Vec<Row>> {
    let mut q = c.prepare_cached("SELECT n, id, hash, EXISTS(SELECT 1 FROM deleted WHERE kind = 'gallery' AND item = n) FROM gallery WHERE owner = ?1 ORDER BY n")?;
    Ok(q.query_map([ME], |r| Ok(Row { n: r.get(0)?, id: r.get(1)?, hash: r.get(2)?, gone: r.get(3)? }))?.collect::<Result<_, _>>()?)
}
pub fn add(t: &Connection, v: &Value) -> Res<i64> {
    t.execute("INSERT INTO gallery(owner, id, hash, created, device, place, body) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)", (ME, id(v), hash(v), json::number(v.get("created")).unwrap_or_default(), HERE, PLACE, json::write(v)))?;
    Ok(t.last_insert_rowid())
}
pub fn mark_deleted(t: &Connection, kind: &str, row: i64, at: i64, note: &Value) -> Res<()> {
    t.execute("INSERT INTO deleted(owner, kind, item, at, device, note) VALUES(?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT(kind, item) DO UPDATE SET at = excluded.at, note = excluded.note", (ME, kind, row, at, HERE, json::write(note)))?;
    Ok(())
}
/// A move that waits a moment for a file that is just being read.
fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(d) = to.parent() { std::fs::create_dir_all(d)?; }
    for wait in [20, 80, 200] { if std::fs::rename(from, to).is_ok() { return Ok(()); } std::thread::sleep(Duration::from_millis(wait)); }
    std::fs::rename(from, to)
}
/// (a path inside Studio, a name in its trash) for each file of a deleted entry.
fn moved(note: &Value) -> Vec<(String, String)> { note.get("moved").and_then(Value::as_array).into_iter().flatten().filter_map(|m| Some((m.get("rel")?.as_str()?.to_string(), m.get("trash")?.as_str()?.to_string()))).collect() }

impl Data {
    /// Both places of a file that moves. None for a name that would lead out of the folder.
    fn ends(&self, rel: &str, trash: &str) -> Option<(std::path::PathBuf, std::path::PathBuf)> { Some((disk::inside(&self.places.studio, rel)?, disk::inside(&self.places.studio.join(".trash"), trash)?)) }

    /// What the old gateway made since the last look: it writes each new picture, video or song as a line into a file of its own.
    pub fn take_new(&self) -> Res<usize> { self.take_new_to(false) }
    /// `end`: at a start, before the old gateway runs. Then the last line is as whole as it will ever be.
    pub fn take_new_to(&self, end: bool) -> Res<usize> {
        let mut from = self.fed.lock().map_err(|_| Fault("the store is not usable any more".into()))?;
        let Some(mut f) = super::there(&self.places.feed, |p| std::fs::File::open(p))? else { *from = 0; return Ok(0) };
        let len = f.metadata()?.len();
        if len < *from { *from = 0; } // written anew
        if len == *from { return Ok(0); }
        f.seek(SeekFrom::Start(*from))?;
        let mut b = Vec::new();
        f.take(len - *from).read_to_end(&mut b)?;
        if !end { b.truncate(b.iter().rposition(|c| *c == b'\n').map_or(0, |i| i + 1)); } // the last line may not be whole yet
        let (new, bad) = old::lines(&b);
        for l in bad { self.set_aside("gallery-new.jsonl.txt", l.as_bytes())?; self.notice(format!("A new line of the gallery's list can't be read ({} letters). A copy is in the store's folder \"unreadable\".", l.chars().count())); }
        let mut c = self.db()?;
        let t = c.transaction()?;
        let mut n = 0;
        for v in &new {
            let have = t.prepare_cached("SELECT hash, body FROM gallery WHERE owner = ?1 AND id = ?2")?.query_map((ME, id(v)), |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?.collect::<Result<Vec<_>, _>>()?;
            if have.iter().any(|(h, body)| *h == hash(v) || v.get("file").is_some_and(|f| json::read(body.as_bytes()).is_some_and(|(w, _)| w.get("file") == Some(f)))) { continue; }
            let here = v.get("file").and_then(Value::as_str).is_some_and(|f| self.has_file(f));
            // An old line without its file: deleted, and gone for good since.
            if !here && json::number(v.get("created")).is_some_and(|c| (c as i64) < now() - KEEP) { continue; }
            add(&t, v)?;
            n += 1;
        }
        t.commit()?;
        *from += b.len() as u64;
        Ok(n)
    }
    /// Every entry as it was written, newest first.
    pub fn gallery(&self) -> Res<Vec<String>> {
        let c = self.db()?;
        let mut q = c.prepare_cached("SELECT body FROM gallery g WHERE owner = ?1 AND NOT EXISTS(SELECT 1 FROM deleted WHERE kind = 'gallery' AND item = g.n) ORDER BY n DESC")?;
        Ok(q.query_map([ME], |r| r.get(0))?.collect::<Result<_, _>>()?)
    }
    pub fn gallery_entry(&self, want: &str) -> Res<Option<Value>> {
        let t: Option<String> = self.db()?.query_row("SELECT body FROM gallery g WHERE owner = ?1 AND id = ?2 AND NOT EXISTS(SELECT 1 FROM deleted WHERE kind = 'gallery' AND item = g.n) ORDER BY n DESC LIMIT 1", (ME, want), |r| r.get(0)).optional()?;
        Ok(t.and_then(|t| json::read(t.as_bytes())).map(|v| v.0))
    }
    pub fn gallery_count(&self) -> Res<i64> { Ok(self.db()?.query_row("SELECT count(*) FROM gallery g WHERE owner = ?1 AND NOT EXISTS(SELECT 1 FROM deleted WHERE kind = 'gallery' AND item = g.n)", [ME], |r| r.get(0))?) }
    /// Each one is all or nothing: when one of its files can't be moved, that entry stays whole and the others still go (review
    /// problem 34). The numbers of those that went, and why the others didn't.
    pub fn delete_items(&self, ids: &[String]) -> Res<(Vec<String>, Vec<Value>)> {
        let (mut gone, mut stay) = (Vec::new(), Vec::new());
        for want in ids {
            let mut c = self.db()?;
            let Some((n, body)) = c.query_row("SELECT n, body FROM gallery g WHERE owner = ?1 AND id = ?2 AND NOT EXISTS(SELECT 1 FROM deleted WHERE kind = 'gallery' AND item = g.n) ORDER BY n DESC LIMIT 1", (ME, want), |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).optional()? else { continue };
            let v = json::read(body.as_bytes()).map(|v| v.0).unwrap_or_default();
            let mut list = Vec::new();
            for rel in files(&v) {
                let mut name = rel.replace(['/', '\\'], "_");
                if self.ends(&rel, &name).is_some_and(|(_, t)| t.exists()) { name = format!("{n}-{name}"); } // another deleted file has that name
                if self.ends(&rel, &name).is_some_and(|(f, _)| f.is_file()) { list.push(json!({ "rel": rel, "trash": name })); }
            }
            let note = json!({ "moved": list });
            let t = c.transaction()?;
            mark_deleted(&t, "gallery", n, now(), &note)?;
            self.behind(&t, "gallery.jsonl")?;
            t.commit()?;
            if let Err((rel, e)) = self.to_trash(&note) {
                for (rel, name) in moved(&note) { if let Some((f, t)) = self.ends(&rel, &name) && t.exists() && !f.exists() { let _ = move_file(&t, &f); } }
                c.execute("DELETE FROM deleted WHERE kind = 'gallery' AND item = ?1", [n])?;
                log::line(&format!("{want} stays: {rel}: {e}"));
                stay.push(json!({ "id": want, "error": "Another program is using this file. Close it and delete it again." }));
                continue;
            }
            gone.push(want.clone());
        }
        self.write_changed(&["gallery.jsonl".into()])?;
        Ok((gone, stay))
    }
    /// Its files into the trash, with today's date. Those that are there already are fine.
    fn to_trash(&self, note: &Value) -> Result<(), (String, std::io::Error)> {
        for (rel, name) in moved(note) {
            let Some((from, to)) = self.ends(&rel, &name) else { continue };
            if !from.exists() { continue; }
            move_file(&from, &to).map_err(|e| (rel, e))?;
            let _ = std::fs::File::options().write(true).open(&to).and_then(|f| f.set_modified(SystemTime::now()));
        }
        Ok(())
    }
    /// Undo, and "restore" in Recently deleted. Every entry goes back to its old place in the list. The ones that came back.
    pub fn restore(&self, kind: &str, ids: &[String]) -> Res<Vec<String>> {
        let table = match kind { "gallery" | "chats" | "memory" => kind, _ => return Ok(Vec::new()) };
        let (mut back, mut names) = (Vec::new(), Vec::new());
        for want in ids {
            let mut c = self.db()?;
            let live = c.query_row(&format!("SELECT 1 FROM {table} g WHERE owner = ?1 AND id = ?2 AND NOT EXISTS(SELECT 1 FROM deleted WHERE kind = '{table}' AND item = g.n)"), (ME, want), |_| Ok(())).optional()?.is_some();
            let row = c.query_row(&format!("SELECT d.item, d.note FROM {table} g JOIN deleted d ON d.kind = '{table}' AND d.item = g.n WHERE g.owner = ?1 AND g.id = ?2 ORDER BY d.at DESC, g.n DESC LIMIT 1"), (ME, want), |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).optional()?;
            let Some((n, note)) = row.filter(|_| !live) else { continue };
            let list: Vec<_> = moved(&json::read(note.as_bytes()).map(|v| v.0).unwrap_or_default()).iter().filter_map(|(r, t)| self.ends(r, t)).collect();
            if list.iter().any(|(f, t)| !f.exists() && !t.exists()) { log::line(&format!("{want} can't come back: its file is gone")); continue; }
            // The files first: until the last step below, a start would put them into the trash again.
            for (f, t) in &list { if t.exists() && !f.exists() { move_file(t, f)?; } }
            let t = c.transaction()?;
            t.execute("DELETE FROM deleted WHERE kind = ?1 AND item = ?2", (kind, n))?;
            let name = match kind { "chats" => format!("chats/{want}"), "memory" => "memory.json".into(), _ => "gallery.jsonl".into() };
            self.behind(&t, &name)?;
            names.push(name);
            t.commit()?;
            if kind == "chats" { self.came_back(want)?; }
            back.push(want.clone());
        }
        self.write_changed(&names)?;
        Ok(back)
    }
    /// What waits in Recently deleted, the newest first.
    pub fn deleted(&self) -> Res<Value> {
        let c = self.db()?;
        let mut q = c.prepare("SELECT d.kind, d.at, coalesce(g.id, c.id, m.id), coalesce(g.body, c.head, m.body) FROM deleted d LEFT JOIN gallery g ON d.kind = 'gallery' AND g.n = d.item LEFT JOIN chats c ON d.kind = 'chats' AND c.n = d.item LEFT JOIN memory m ON d.kind = 'memory' AND m.n = d.item WHERE d.owner = ?1 ORDER BY d.at DESC")?;
        let l = q.query_map([ME], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))?.collect::<Result<Vec<_>, _>>()?;
        Ok(l.into_iter().map(|(kind, at, id, body)| { let v = json::read(body.as_bytes()).map(|v| v.0).unwrap_or_default(); let name = ["title", "prompt", "text"].iter().map(|k| json::text(v.get(k))).find(|t| !t.is_empty()).unwrap_or_default().to_string(); json!({ "kind": kind, "id": id, "at": at, "until": at + KEEP, "name": name }) }).collect())
    }
    /// A start after the program was ended in the middle of a delete: the files of everything that is deleted are in the trash.
    pub fn settle(&self) -> Res<()> {
        let notes: Vec<String> = self.db()?.prepare("SELECT note FROM deleted WHERE kind = 'gallery'")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
        for n in notes { if let Err((rel, e)) = self.to_trash(&json::read(n.as_bytes()).map(|v| v.0).unwrap_or_default()) { log::line(&format!("{rel} belongs in the trash: {e}")); } }
        Ok(())
    }
    /// After 30 days a deleted thing is gone for good, with its files. Then the pictures that no chat uses any more.
    pub fn prune(&self) -> Res<usize> { self.forget(now() - KEEP) }
    /// The person doesn't want to wait for that: all of it now. How much was gone, and how much stays because another program uses it.
    pub fn empty_deleted(&self) -> Res<(usize, usize)> {
        let had = self.forget(now() + 1)?;
        self.write_old()?;
        let stays: i64 = self.db()?.query_row("SELECT count(*) FROM deleted", [], |r| r.get(0))?;
        Ok((had.saturating_sub(stays as usize), stays as usize))
    }
    fn forget(&self, until: i64) -> Res<usize> {
        let mut c = self.db()?;
        let t = c.transaction()?;
        let old = t.prepare("SELECT kind, item, note FROM deleted WHERE at < ?1")?.query_map([until], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?)))?.collect::<Result<Vec<_>, _>>()?;
        for (kind, n, note) in &old {
            let list = moved(&json::read(note.as_bytes()).map(|v| v.0).unwrap_or_default());
            let left = list.iter().filter_map(|(rel, name)| self.ends(rel, name)).filter(|(_, p)| p.exists() && std::fs::remove_file(p).is_err()).count();
            if left > 0 { continue; } // in use: tomorrow
            match kind.as_str() { "chats" => if let Some(id) = t.query_row("SELECT id FROM chats WHERE n = ?1", [n], |r| r.get::<_, String>(0)).optional()? { self.behind(&t, &format!("chats/{id}"))?; }, "memory" => {} _ => self.behind(&t, "gallery.jsonl")? }
            t.execute(&format!("DELETE FROM {} WHERE n = ?1", match kind.as_str() { "chats" => "chats", "memory" => "memory", _ => "gallery" }), [n])?;
            t.execute("DELETE FROM deleted WHERE kind = ?1 AND item = ?2", (kind, n))?;
        }
        t.commit()?;
        let older = |p: &Path, than: i64| std::fs::metadata(p).and_then(|m| m.modified()).is_ok_and(|m| super::ms(m) < than);
        for d in [self.places.studio.join(".trash"), self.places.chats.join(".trash")] { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { if e.path().is_file() && older(&e.path(), until) { let _ = std::fs::remove_file(e.path()); } } }
        for d in std::fs::read_dir(self.places.data.join(chats::PLACE)).into_iter().flatten().flatten() { for e in std::fs::read_dir(d.path()).into_iter().flatten().flatten() {
            let name = format!("{}/{}", d.file_name().to_string_lossy(), e.file_name().to_string_lossy());
            // A day old: one that was just written may belong to a save that is still under way.
            // The second look is slow and rarely needed: a picture is only thrown away when no message says its name either.
            if older(&e.path(), now() - super::DAY) && c.query_row("SELECT 1 FROM attachments WHERE file = ?1", [&name], |_| Ok(())).optional()?.is_none() && c.query_row("SELECT 1 FROM messages WHERE instr(body, ?1) LIMIT 1", [&name], |_| Ok(())).optional()?.is_none() { let _ = std::fs::remove_file(e.path()); }
        } }
        Ok(old.len())
    }
}
