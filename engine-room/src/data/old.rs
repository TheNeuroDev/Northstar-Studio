//! The old files: Chats\c_*.json, Chats\memory.json, Studio\gallery.jsonl and Studio\deleted.jsonl, with their .trash folders. This
//! reads in whatever changed in them since the last look. The first look is the import; a later one finds what the old gateway did
//! while it was in charge again. Nothing in here writes to them (mirror.rs
//! does), and nothing in the store is dropped because a file is missing.
use super::{Data, Fault, ME, Res, at, chats, gallery, json, memory, ms, now, settings};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{Value, json};
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}};

/// What a look found. For each kind: how many there are, how many came in new or changed, and what to know about.
#[derive(Default, Debug)]
pub struct Look { pub parts: Vec<Part> }
#[derive(Default, Debug)]
pub struct Part { pub what: &'static str, pub found: usize, pub taken: usize, pub problems: Vec<String> }

pub fn stamp(p: &Path) -> Option<String> {
    let m = std::fs::metadata(p).ok()?;
    Some(format!("{}-{}", m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos(), m.len()))
}
fn seen(c: &Connection, name: &str) -> Res<Option<String>> { Ok(c.query_row("SELECT stamp FROM old_files WHERE name = ?1", [name], |r| r.get(0)).optional()?) }
pub fn saw(c: &Connection, name: &str, stamp: &str) -> Res<()> { c.execute("INSERT INTO old_files(name, stamp) VALUES(?1, ?2) ON CONFLICT(name) DO UPDATE SET stamp = excluded.stamp, stale = 0", (name, stamp))?; Ok(()) }

/// c_*.json in a folder: (id, path, stamp), by name.
fn chat_files(dir: &Path) -> Vec<(String, PathBuf, String)> {
    let mut l: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| { let p = e.path(); let id = p.file_name()?.to_str()?.strip_suffix(".json")?.to_string(); if !chats::good_id(&id) { return None; } let s = stamp(&p)?; Some((id, p, s)) }).collect();
    l.sort();
    l
}
/// One JSON value per line. A line that was cut off by a power cut can have the next one glued to it: that one is found again.
/// The second: what could not be read.
pub fn lines(b: &[u8]) -> (Vec<Value>, Vec<String>) {
    let (mut good, mut bad) = (Vec::new(), Vec::new());
    for l in b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(b).split(|c| *c == b'\n') {
        let l = l.trim_ascii();
        if l.iter().all(|c| *c == 0) { continue; } // nothing, or the empty block that a power cut can leave
        if let Some((v @ Value::Object(_), _)) = json::read(l) { good.push(v); continue; }
        let t = String::from_utf8_lossy(l).into_owned();
        match t.match_indices("{\"").skip(1).find_map(|(i, _)| Some((i, json::read(t.get(i..)?.as_bytes())?.0)).filter(|(_, v)| v.get("id").is_some() || v.get("entry").is_some())) {
            Some((i, v)) => { bad.push(t.get(..i).unwrap_or_default().to_string()); good.push(v); }
            None => bad.push(t),
        }
    }
    (good, bad)
}

/// Chats, messages, letters, pictures.
fn add(to: &mut [usize; 4], chat: &Value) {
    let list = chat.get("messages").and_then(Value::as_array);
    let letters = list.into_iter().flatten().map(|m| json::text(m.get("text")).chars().count()).sum();
    for (t, n) in to.iter_mut().zip([1, list.map_or(0, Vec::len), letters, json::write(chat).matches(";base64,").count()]) { *t += n; }
}

impl Data {
    /// Keeps what can't be read, so that it is never lost with the old file.
    fn set_aside(&self, name: &str, b: &[u8]) -> Res<()> { chats::write_whole(&self.places.data.join("unreadable").join(format!("{}-{name}", crate::sha256_hex(b).get(..12).unwrap_or_default())), b) }

    pub fn catch_up(&self) -> Res<Look> {
        let p = &self.places;
        for d in [&p.chats, &p.studio] { if !d.is_dir() { return Err(Fault(format!("{} is not there. Is its drive on?", d.display()))); } }
        Ok(Look { parts: vec![self.look_at_chats()?, self.look_at_memory()?, self.look_at_gallery()?] })
    }
    fn look_at_chats(&self) -> Res<Part> {
        let mut r = Part { what: "chats", ..Part::default() };
        let trash = self.places.chats.join(".trash");
        let (live, gone) = (chat_files(&self.places.chats), chat_files(&trash));
        r.found = live.len() + gone.len();
        let ids: HashSet<&str> = live.iter().map(|f| f.0.as_str()).collect();
        let mut c = self.db()?;
        let t = c.transaction()?;
        for (id, path, stamp, deleted) in live.iter().map(|(i, p, s)| (i, p, s, false)).chain(gone.iter().map(|(i, p, s)| (i, p, s, true))) {
            if deleted && ids.contains(id.as_str()) { r.problems.push(format!("{id}: an older copy of it is in the trash too. The chat itself was taken, the copy stays where it is.")); continue; }
            let name = format!("chats/{id}{}", if deleted { " deleted" } else { "" });
            if seen(&t, &name)?.as_deref() == Some(stamp) { continue; }
            let b = at(path, std::fs::read(path))?;
            let Some((v @ Value::Object(_), garbled)) = json::read(&b) else {
                self.set_aside(&format!("{id}.json"), &b)?;
                let have = t.query_row("SELECT 1 FROM chats WHERE owner = ?1 AND id = ?2", (ME, id), |_| Ok(())).optional()?.is_some();
                if have { self.behind(&t, &format!("chats/{id}"))?; }
                r.problems.push(format!("{id}: the file is broken and can't be read ({} bytes). {}", b.len(), if have { "The store still has the chat as it was." } else { "It stays where it is, and a copy is in the store's folder \"unreadable\"." }));
                continue;
            };
            if garbled { r.problems.push(format!("{id}: some letters in the file were no letters any more. They show as \u{fffd}.")); }
            if v.get("id").and_then(Value::as_str) != Some(id) { r.problems.push(format!("{id}: the chat inside calls itself something else. It was taken under the file's name.")); }
            let behind = t.query_row("SELECT 1 FROM old_files WHERE name = ?1 AND stale = 1", [format!("chats/{id}")], |_| Ok(())).optional()?.is_some();
            if behind { self.keep_other_version(&t, id, &v)?; }
            let chat = self.prepare(v)?;
            self.put(&t, id, chat)?;
            if deleted { let n: i64 = t.query_row("SELECT n FROM chats WHERE owner = ?1 AND id = ?2", (ME, id), |r| r.get(0))?; gallery::mark_deleted(&t, "chats", n, std::fs::metadata(path).and_then(|m| m.modified()).map_or_else(|_| now(), ms), &json!({}))?; }
            t.execute("DELETE FROM old_files WHERE name IN (?1, ?1 || ' deleted')", [format!("chats/{id}")])?;
            saw(&t, &name, stamp)?;
            r.taken += 1;
        }
        // In the store, but its file is nowhere: the store has it, so the file is written again.
        let there: HashSet<&str> = live.iter().chain(&gone).map(|f| f.0.as_str()).collect();
        let lost: Vec<String> = t.prepare("SELECT id FROM chats c WHERE owner = ?1 AND NOT EXISTS(SELECT 1 FROM deleted WHERE kind = 'chats' AND item = c.n)")?.query_map([ME], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?.into_iter().filter(|i| !there.contains(i.as_str())).collect();
        for id in lost { self.behind(&t, &format!("chats/{id}"))?; }
        t.commit()?;
        Ok(r)
    }
    fn look_at_memory(&self) -> Res<Part> {
        let mut r = Part { what: "memory notes", ..Part::default() };
        let path = self.places.chats.join("memory.json");
        let Some(stamp) = stamp(&path) else { return Ok(r) };
        let mut c = self.db()?;
        let t = c.transaction()?;
        let behind = t.query_row("SELECT 1 FROM old_files WHERE name = 'memory.json' AND stale = 1", [], |_| Ok(())).optional()?.is_some();
        if seen(&t, "memory.json")?.as_deref() == Some(&stamp) { r.found = memory::notes(&t)?.len(); return Ok(r); }
        let b = at(&path, std::fs::read(&path))?;
        let Some((Value::Object(o), _)) = json::read(&b) else {
            self.set_aside("memory.json", &b)?;
            if !memory::notes(&t)?.is_empty() { self.behind(&t, "memory.json")?; t.commit()?; }
            r.problems.push("memory.json can't be read. The notes in the store stay as they are, and a copy of the file is in the store's folder \"unreadable\".".into());
            return Ok(r);
        };
        for (k, v) in &o { if k != "items" { settings::set(&t, "memory", k, v)?; } }
        let had = memory::notes(&t)?;
        let mut there = HashSet::new();
        for i in o.get("items").and_then(Value::as_array).into_iter().flatten() {
            r.found += 1;
            let Some(n) = memory::note(i) else { self.set_aside("memory-note.json", json::write(i).as_bytes())?; r.problems.push("a note without a text or a number was left out. A copy is in the store's folder \"unreadable\".".into()); continue };
            if !there.insert(json::text(n.get("id")).to_string()) { r.problems.push(format!("two notes have the number {}. The last one was taken.", json::text(n.get("id")))); }
            if !had.iter().any(|h| h.1 == n) { memory::put_note(&t, &n)?; r.taken += 1; }
        }
        // Not in the file any more: deleted there. They wait in Recently deleted, in case the file was emptied by a mistake (review problem 33).
        for (row, n) in &had { if !behind && !there.contains(json::text(n.get("id"))) { gallery::mark_deleted(&t, "memory", *row, now(), &json!({}))?; } }
        saw(&t, "memory.json", &stamp)?;
        if behind { self.behind(&t, "memory.json")?; } // both had something new: now they have all of it
        t.commit()?;
        Ok(r)
    }
    fn look_at_gallery(&self) -> Res<Part> {
        let mut r = Part { what: "gallery entries", ..Part::default() };
        let names = ["gallery.jsonl", "deleted.jsonl"];
        let now_stamps = names.map(|n| stamp(&self.places.studio.join(n)).unwrap_or_default());
        let mut c = self.db()?;
        let t = c.transaction()?;
        let mut same = true;
        for (n, s) in names.iter().zip(&now_stamps) { same &= seen(&t, n)?.unwrap_or_default() == *s; }
        let rows = gallery::rows(&t)?;
        if same { r.found = rows.len(); return Ok(r); }
        let [(live, bad_live), (notes, bad_notes)] = names.map(|n| lines(&std::fs::read(self.places.studio.join(n)).unwrap_or_default()));
        for (n, bad) in names.iter().zip([bad_live, bad_notes]) { for b in bad { self.set_aside(&format!("{n}.txt"), b.as_bytes())?; r.problems.push(format!("{n}: a line can't be read ({} letters). A copy is in the store's folder \"unreadable\".", b.chars().count())); } }
        r.found = live.len() + notes.len();
        // Which row is which entry: the same content first, then the same number with a changed content.
        let mut by: HashMap<&str, Vec<&gallery::Row>> = HashMap::new();
        for row in &rows { by.entry(&row.id).or_default().push(row); }
        let mut used = HashSet::new();
        let mut row_of = |v: &Value, id: &str| -> Option<(i64, bool, bool)> {
            let h = gallery::hash(v);
            let l = by.get(id)?;
            let w = l.iter().find(|w| w.hash == h && !used.contains(&w.n)).or_else(|| l.iter().find(|w| !used.contains(&w.n)))?;
            used.insert(w.n);
            Some((w.n, w.gone, w.hash == h))
        };
        for v in &live {
            match row_of(v, &gallery::id(v)) {
                // Deleted in the store, and its file is in the trash: the program ended before this list was written again.
                Some((_, true, _)) if v.get("file").and_then(Value::as_str).is_some_and(|f| !self.has_file(f)) => { self.behind(&t, "gallery.jsonl")?; continue; }
                Some((n, gone, same)) => {
                    if !same { t.execute("UPDATE gallery SET body = ?2, hash = ?3 WHERE n = ?1", (n, json::write(v), gallery::hash(v)))?; }
                    if gone { t.execute("DELETE FROM deleted WHERE kind = 'gallery' AND item = ?1", [n])?; }
                    r.taken += usize::from(!same || gone);
                }
                None => { gallery::add(&t, v)?; r.taken += 1; }
            }
            if let Some(f) = v.get("file").and_then(Value::as_str) && !self.has_file(f) { r.problems.push(format!("{}: its file is missing ({f}). The entry stays in the list.", gallery::id(v))); }
        }
        for note in &notes {
            let Some(v) = note.get("entry").filter(|v| v.is_object()) else { continue };
            let row = row_of(v, &gallery::id(v));
            if let Some((_, true, _)) = row { continue; }
            let n = match row { Some((n, ..)) => n, None => gallery::add(&t, v)? };
            gallery::mark_deleted(&t, "gallery", n, json::number(note.get("at")).map_or_else(now, |a| a as i64), &json!({ "moved": note.get("moved") }))?;
            r.taken += 1;
        }
        // In the store, but in neither file: a line that got lost, or something deleted so long ago that its note is gone too.
        let mut again = false;
        for w in rows.iter().filter(|w| !w.gone && !used.contains(&w.n)) {
            let body: String = t.query_row("SELECT body FROM gallery WHERE n = ?1", [w.n], |r| r.get(0))?;
            let there = json::read(body.as_bytes()).is_some_and(|v| v.0.get("file").and_then(Value::as_str).is_some_and(|f| self.has_file(f)));
            if there { again = true; r.problems.push(format!("{}: missing in gallery.jsonl, but its file is there. It stays in the list.", w.id)); }
            else { gallery::mark_deleted(&t, "gallery", w.n, now(), &json!({}))?; r.taken += 1; }
        }
        let behind = again || t.query_row("SELECT 1 FROM old_files WHERE name = 'gallery.jsonl' AND stale = 1", [], |_| Ok(())).optional()?.is_some();
        for (n, s) in names.iter().zip(&now_stamps) { saw(&t, n, s)?; }
        if behind { self.behind(&t, "gallery.jsonl")?; }
        t.commit()?;
        Ok(r)
    }
    fn has_file(&self, rel: &str) -> bool { crate::files::inside(&self.places.pictures, rel).is_some_and(|p| p.is_file()) }

    /// Reads every old file once more and holds it against what the store gives back. Empty: everything matches, item by item.
    pub fn compare(&self) -> Res<(Value, Vec<String>)> {
        let mut off = Vec::new();
        let (mut files, mut store) = ([0; 4], [0; 4]);
        let live = chat_files(&self.places.chats);
        let ids: HashSet<&str> = live.iter().map(|f| f.0.as_str()).collect();
        for (id, path, _) in live.iter().chain(chat_files(&self.places.chats.join(".trash")).iter().filter(|f| !ids.contains(f.0.as_str()))) {
            let Some((was, _)) = json::read(&at(path, std::fs::read(path))?).filter(|v| v.0.is_object()) else { continue };
            add(&mut files, &was);
            match self.chat(id, true)? {
                Some((is, missing)) if is == was && json::write(&is) == json::write(&was) && missing.is_empty() => add(&mut store, &is),
                Some((is, _)) => { add(&mut store, &is); off.push(format!("chat {id} is not the same")); }
                None => off.push(format!("chat {id} is missing")),
            }
        }
        for ((what, a), b) in ["chats", "messages", "letters", "pictures in chats"].iter().zip(files).zip(store) { if a != b { off.push(format!("{what}: {a} in the files, {b} in the store")); } }
        let mem = std::fs::read(self.places.chats.join("memory.json")).ok().and_then(|b| json::read(&b)).map(|v| v.0).unwrap_or(Value::Null);
        let mut was: Vec<Value> = Vec::new();
        for n in mem.get("items").and_then(Value::as_array).into_iter().flatten().filter_map(memory::note) { if let Some(o) = was.iter_mut().find(|o| o.get("id") == n.get("id")) { *o = n; } else { was.push(n); } }
        let is = self.notes()?;
        if was != is { off.push(format!("memory notes are not the same ({} in the file, {} in the store)", was.len(), is.len())); }
        let read = |n: &str| lines(&std::fs::read(self.places.studio.join(n)).unwrap_or_default()).0;
        let mut was: Vec<String> = read("gallery.jsonl").iter().map(json::write).collect();
        was.reverse();
        let is = self.gallery()?;
        if was != is { let i = was.iter().zip(&is).take_while(|(a, b)| a == b).count(); off.push(format!("the gallery's list is not the same ({} in the file, {} in the store, the first difference is at {})", was.len(), is.len(), i + 1)); }
        let c = self.db()?;
        let notes = read("deleted.jsonl");
        let mut gone = 0;
        for note in &notes {
            let Some(v) = note.get("entry").filter(|v| v.is_object()) else { continue };
            let at = json::number(note.get("at")).unwrap_or_default() as i64;
            if c.query_row("SELECT 1 FROM gallery g JOIN deleted d ON d.kind = 'gallery' AND d.item = g.n WHERE g.id = ?1 AND g.hash = ?2 AND d.at = ?3", (gallery::id(v), gallery::hash(v), at), |_| Ok(())).optional()?.is_some() { gone += 1; } else { off.push(format!("the deleted item {} or its date is not the same", gallery::id(v))); }
        }
        let [chats, messages, letters, pictures] = files;
        Ok((json!({ "chats": chats, "messages": messages, "letters": letters, "pictures in chats": pictures, "memory notes": self.notes_len(&c)?, "gallery entries": is.len(), "deleted gallery entries": gone }), off))
    }
    fn notes_len(&self, c: &Connection) -> Res<usize> { Ok(memory::notes(c)?.len()) }
}
