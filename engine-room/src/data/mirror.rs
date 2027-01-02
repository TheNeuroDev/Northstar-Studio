//! The old files, kept current: whatever the store saves is also written the old way, before the page gets its answer. So going
//! back is one word in a settings file, and nothing from the days in between is missing.
//!
//! What has to be written again is noted in the same step that changes the store. If the program ends in between, or a file is in use,
//! the note is still there, and the next start (or the next minute) catches up.
use super::{Data, Fault, ME, Res, at, chats::write_whole, json, log, memory, now, old};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// chats/<id>, memory.json, gallery.jsonl (with deleted.jsonl).
pub type Marks = HashMap<String, u64>;

/// How long ago a deleted thing's file was put away: the old gateway counts its 30 days from the file's date.
fn date(p: &std::path::Path, at: i64) { let _ = std::fs::File::options().write(true).open(p).and_then(|f| f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_millis(at.max(0) as u64))); }

impl Data {
    /// Inside the step that changes the store: this old file is behind now.
    pub fn behind(&self, t: &Connection, name: &str) -> Res<()> {
        if self.is_private() { return Ok(()); }
        *self.marks.lock().map_err(|_| Fault("the store is not usable any more".into()))?.entry(name.into()).or_default() += 1;
        t.execute("INSERT INTO old_files(name, stale) VALUES(?1, 1) ON CONFLICT(name) DO UPDATE SET stale = 1 WHERE stale <> 1", [name])?;
        Ok(())
    }
    pub fn waiting(&self) -> Res<Vec<String>> { Ok(self.db()?.prepare_cached("SELECT name FROM old_files WHERE stale = 1 ORDER BY name")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?) }

    /// Writes every old file that is behind. One that can't be written now is tried again later; the store has it in any case.
    pub fn write_old(&self) -> Res<()> { self.held()?.clear(); self.write_these(None) }
    /// After a change: only what it changed. What else is behind waits for the next look (once a minute), and so does one of these that was in
    /// use a moment ago: no save is held up by an old file that has nothing to do with it, or twice by the same one.
    pub fn write_changed(&self, names: &[String]) -> Res<()> { if self.is_private() { Ok(()) } else { self.write_these(Some(names)) } }
    fn held(&self) -> Res<std::sync::MutexGuard<'_, std::collections::HashSet<String>>> { self.held.lock().map_err(|_| Fault("the store is not usable any more".into())) }
    fn write_these(&self, mut only: Option<&[String]>) -> Res<()> {
        for _ in 0..2 { // a second time when reading one brought up another
            let mut read = false;
            for name in self.waiting()? {
                if only.is_some_and(|l| !l.contains(&name)) || self.held()?.contains(&name) { continue; }
                let _one = self.writing.lock().map_err(|_| Fault("the store is not usable any more".into()))?; // never an older version over a newer one
                match self.write_one(&name) {
                    Ok(r) => read |= r,
                    Err(e) => { self.held()?.insert(name.clone()); log::line(&format!("the old file for {name} could not be written now, it is tried again: {e}")); }
                }
            }
            if !read { break; }
            only = None;
        }
        Ok(())
    }
    /// True: somebody else had written to it, so it was read in first.
    fn write_one(&self, name: &str) -> Res<bool> {
        let read = self.not_read_yet(name)?;
        if read {
            let part = if name.starts_with("chats/") { self.look_at_chats()? } else if name == "memory.json" { self.look_at_memory()? } else { self.look_at_gallery()? };
            for t in part.problems { log::line(&format!("{}: {t}", part.what)); }
        }
        if !self.waiting()?.iter().any(|n| n == name) { return Ok(read); }
        let before = self.marks.lock().map(|m| m.get(name).copied().unwrap_or_default()).unwrap_or_default();
        let stamps = match name.strip_prefix("chats/") { Some(id) => self.write_chat(id), None if name == "memory.json" => self.write_memory(), None => self.write_gallery() }?;
        self.noted(name, before, stamps)?;
        Ok(read)
    }
    /// After an old file was written: what it looks like now, and that it is no longer behind.
    pub fn noted(&self, name: &str, before: u64, stamps: Vec<(String, String)>) -> Res<()> {
        let c = self.db()?;
        if self.marks.lock().map(|m| m.get(name).copied().unwrap_or_default()).unwrap_or_default() != before { // changed meanwhile: whoever changed it writes it again, and has to know that this file is ours
            for (n, s) in stamps { old::ours(&c, &n, &s)?; }
            return Ok(());
        }
        for (n, s) in stamps { old::saw(&c, &n, &s)?; }
        c.execute("UPDATE old_files SET stale = 0 WHERE name = ?1", [name])?;
        Ok(())
    }
    /// This old file is not as the store last read or wrote it: what is new in it must come in before anything is written over it.
    fn not_read_yet(&self, name: &str) -> Res<bool> {
        let (chats, studio) = (&self.places.chats, &self.places.studio);
        let files = match name.strip_prefix("chats/") {
            Some(id) => { let live = chats.join(format!("{id}.json")); if old::stamp(&live)?.is_some() { vec![(name.to_string(), live)] } else { vec![(format!("{name} deleted"), chats.join(".trash").join(format!("{id}.json")))] } }
            None if name == "memory.json" => vec![(name.to_string(), chats.join(name))],
            None => ["gallery.jsonl", "deleted.jsonl"].iter().map(|n| (n.to_string(), studio.join(n))).collect(),
        };
        for (n, p) in files { if let Some(s) = old::stamp(&p)? && old::seen(&*self.db()?, &n)?.as_deref() != Some(&s) { return Ok(true); } }
        Ok(false)
    }
    fn write_chat(&self, id: &str) -> Res<Vec<(String, String)>> {
        let (live, trash) = (self.places.chats.join(format!("{id}.json")), self.places.chats.join(".trash").join(format!("{id}.json")));
        let (name, gone_name) = (format!("chats/{id}"), format!("chats/{id} deleted"));
        let (gone, ours): (Option<i64>, bool) = { let c = self.db()?; (c.query_row("SELECT d.at FROM deleted d JOIN chats c ON c.n = d.item WHERE d.kind = 'chats' AND c.owner = ?1 AND c.id = ?2", (ME, id), |r| r.get(0)).optional()?, c.query_row("SELECT 1 FROM old_files WHERE name = ?1", [&gone_name], |_| Ok(())).optional()?.is_some()) };
        let Some((v, _)) = self.chat_for_file(id)? else { // gone for good
            if ours && trash.exists() { at(&trash, std::fs::remove_file(&trash))?; }
            self.db()?.execute("DELETE FROM old_files WHERE name = ?1", [&gone_name])?;
            return Ok(Vec::new());
        };
        let to = if gone.is_some() { &trash } else { &live };
        write_whole(to, json::write(&v).as_bytes())?; // a picture that can't be read is an error above, and then the old file stays as it is
        if let Some(t) = gone { date(to, t); if live.exists() { at(&live, std::fs::remove_file(&live))?; } } else if ours && trash.exists() { at(&trash, std::fs::remove_file(&trash))?; }
        self.db()?.execute("DELETE FROM old_files WHERE name = ?1 AND stale = 0", [if gone.is_some() { &name } else { &gone_name }])?;
        Ok(vec![(if gone.is_some() { gone_name } else { name }, old::stamp(to)?.unwrap_or_default())])
    }
    fn write_memory(&self) -> Res<Vec<(String, String)>> {
        let path = self.places.chats.join("memory.json");
        let v = { let c = self.db()?; let mut v = memory::all(&c)?; if let Some(o) = v.as_object_mut() { for (k, x) in more(&c)? { if !o.contains_key(&k) { o.insert(k, x); } } } v };
        write_whole(&path, json::write(&v).as_bytes())?;
        Ok(vec![("memory.json".into(), old::stamp(&path)?.unwrap_or_default())])
    }
    fn write_gallery(&self) -> Res<Vec<(String, String)>> {
        let mut list = self.gallery()?;
        list.reverse(); // the oldest first
        let notes: Vec<String> = {
            let c = self.db()?;
            let l = c.prepare_cached("SELECT d.at, d.note, g.body FROM deleted d JOIN gallery g ON g.n = d.item WHERE d.kind = 'gallery' AND d.owner = ?1 ORDER BY d.at, g.n")?.query_map([ME], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?.collect::<Result<Vec<_>, _>>()?;
            let of = |t: &str| json::read(t.as_bytes()).map(|v| v.0).unwrap_or_default();
            l.into_iter().map(|(at, note, body)| json::write(&json!({ "at": at, "pos": 0, "entry": of(&body), "moved": of(&note).get("moved").filter(|m| m.is_array()).cloned().unwrap_or_else(|| json!([])) }))).collect()
        };
        // Its notes first: between the two an entry is in both lists, never in neither.
        [("deleted.jsonl", notes), ("gallery.jsonl", list)].into_iter().map(|(n, l)| {
            let p = self.places.studio.join(n);
            write_whole(&p, l.iter().flat_map(|x| [x.as_str(), "\r\n"]).collect::<String>().as_bytes())?;
            Ok((n.to_string(), old::stamp(&p)?.unwrap_or_default()))
        }).collect()
    }
    /// At a start, before the old gateway runs: its file of new things is in gallery.jsonl now, so it can begin an empty one.
    pub fn close_feed(&self) -> Res<()> {
        if self.places.studio != self.places.pictures || !self.places.feed.exists() { return Ok(()); }
        self.take_new_to(true)?; // with a last line that was cut off: it is set aside, not thrown away
        self.behind(&*self.db()?, "gallery.jsonl")?;
        self.write_old()?;
        if self.waiting()?.iter().all(|n| n != "gallery.jsonl") { at(&self.places.feed, std::fs::remove_file(&self.places.feed))?; *self.fed.lock().map_err(|_| Fault("the store is not usable any more".into()))? = 0; }
        Ok(())
    }
    /// This old file has nothing that the store lacks, and it isn't newer by its own word (the page sets "updated" at every save, so a file
    /// from which something was taken out says a later time).
    pub fn has_all_of(&self, t: &Connection, id: &str, file: &Value) -> Res<bool> {
        let Some((shown, head)) = t.query_row("SELECT shown, head FROM chats WHERE owner = ?1 AND id = ?2", (ME, id), |r| Ok((r.get(0)?, r.get::<_, String>(1)?))).optional()? else { return Ok(false) };
        let Some((head, _)) = json::read(head.as_bytes()) else { return Err(Fault(format!("chat {id}: a row that can't be read"))) };
        let theirs = self.prepare(file.clone())?;
        let ours = super::chats::branch(t, shown)?;
        let when = |v: &Value| json::number(v.get("updated")).unwrap_or_default();
        let rest = |v: &Value| { let mut o = v.as_object().cloned().unwrap_or_default(); o.shift_remove("updated"); o.shift_remove("messages"); o };
        Ok(when(&theirs.head) <= when(&head) && rest(&theirs.head) == rest(&head) && theirs.messages.len() <= ours.len()
            && theirs.messages.iter().zip(&ours).all(|(m, (_, id, body))| m.id == *id && (m.body == *body || super::chats::by_new(body) || grew(&m.body, body))))
    }
    /// The old file and the store both have something new (the program ended before the old file was written, and then the old gateway went
    /// on alone). The old file was last, so it counts; when the store has anything that it lacks, that stays as a chat of its own.
    pub fn keep_other_version(&self, t: &Connection, id: &str, file: &Value, deleted: bool) -> Res<bool> {
        let Some((row, shown, head)) = t.query_row("SELECT n, shown, head FROM chats WHERE owner = ?1 AND id = ?2", (ME, id), |r| Ok((r.get::<_, i64>(0)?, r.get(1)?, r.get::<_, String>(2)?))).optional()? else { return Ok(false) };
        let Some((mut head, _)) = json::read(head.as_bytes()) else { return Err(Fault(format!("chat {id}: a row that can't be read"))) };
        let theirs = self.prepare(file.clone())?;
        let ours = super::chats::branch(t, shown)?;
        let same_head = head.as_object().is_some_and(|o| o.iter().all(|(k, v)| k == "updated" || k == "messages" || theirs.head.get(k) == Some(v)));
        let there = ours.iter().enumerate().all(|(i, (_, id, body))| {
            let m = if id.is_some() { theirs.messages.iter().find(|m| m.id == *id) } else { theirs.messages.get(i) };
            m.is_some_and(|m| m.body == *body || super::chats::by_new(body) || grew(body, &m.body))
        });
        if same_head && there { return Ok(false); }
        let other = format!("c_kept{:x}r{row}", now()); // many can come in the same millisecond
        if let Some(o) = head.as_object_mut() { let title = format!("{} (other version)", json::text(o.get("title"))); o.insert("id".into(), other.as_str().into()); o.insert("title".into(), title.into()); }
        t.execute("UPDATE chats SET id = ?2, head = ?3 WHERE n = ?1", (row, &other, json::write(&head)))?;
        if deleted { super::gallery::mark_deleted(t, "chats", row, now(), &json!({}))?; }
        self.behind(t, &format!("chats/{other}"))?;
        self.notice(format!("{id} was changed in two places at once. Both are kept: the other one is called \"(other version)\"."));
        Ok(true)
    }
}
/// An answer that went on: the same message, with more text at its end.
fn grew(from: &str, to: &str) -> bool {
    let (Some((a, _)), Some((b, _))) = (json::read(from.as_bytes()), json::read(to.as_bytes())) else { return false };
    a.as_object().is_some_and(|a| a.iter().all(|(k, v)| if k == "text" { v.as_str().zip(b.get(k).and_then(Value::as_str)).is_some_and(|(v, w)| w.starts_with(v)) } else { b.get(k) == Some(v) }))
}
/// What else was in memory.json.
fn more(c: &Connection) -> Res<Map<String, Value>> { super::settings::last_good(c, "memory") }
