//! The old files: Chats\c_*.json, Chats\memory.json, Studio\gallery.jsonl and Studio\deleted.jsonl, with their .trash folders. This
//! reads in whatever changed in them since the last look. The first look is the import; a later one finds what the old gateway did
//! while it was in charge again. Nothing in here writes to them (mirror.rs
//! does), and nothing in the store is dropped because a file is missing: at most it waits in Recently deleted.
//! A file that can't be read is an error, never an empty file (super::there).
use super::{Data, Fault, ME, Res, at, chats, gallery, json, list, memory, ms, now, read_file, settings, there};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{Value, json};
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}};

/// What a look found. For each kind: how many there are, how many came in new or changed, and what to know about.
#[derive(Default, Debug)]
pub struct Look { pub parts: Vec<Part> }
#[derive(Default, Debug)]
pub struct Part { pub what: &'static str, pub found: usize, pub taken: usize, pub problems: Vec<String>,
    /// Files that lie there too and that Northstar can't open: copies of a sync program, for example. The report names them.
    pub left: Vec<String> }

/// Date and size. None: it is not there.
pub fn stamp(p: &Path) -> Res<Option<String>> {
    let Some(m) = there(p, |p| std::fs::metadata(p))? else { return Ok(None) };
    let date = match at(p, m.modified())?.duration_since(std::time::UNIX_EPOCH) { Ok(d) => d.as_nanos().to_string(), Err(e) => format!("-{}", e.duration().as_nanos()) }; // before 1970: a wrong clock
    Ok(Some(format!("{date}-{}", m.len())))
}
pub fn seen(c: &Connection, name: &str) -> Res<Option<String>> { Ok(c.query_row("SELECT stamp FROM old_files WHERE name = ?1", [name], |r| r.get(0)).optional()?) }
pub fn saw(c: &Connection, name: &str, stamp: &str) -> Res<()> { c.execute("INSERT INTO old_files(name, stamp) VALUES(?1, ?2) ON CONFLICT(name) DO UPDATE SET stamp = excluded.stamp, stale = 0", (name, stamp))?; Ok(()) }

/// What this file looks like now, when it is still behind: it was read, or we wrote it.
pub fn ours(c: &Connection, name: &str, stamp: &str) -> Res<()> { c.execute("INSERT INTO old_files(name, stamp) VALUES(?1, ?2) ON CONFLICT(name) DO UPDATE SET stamp = excluded.stamp", (name, stamp))?; Ok(()) }

/// c_*.json in a folder: (id, path, stamp), by name. The second: everything else in it.
type Files = Vec<(String, PathBuf, String)>;
fn chat_files(dir: &Path) -> Res<(Files, Vec<String>)> {
    let (mut l, mut other) = (Vec::new(), Vec::new());
    for p in list(dir)? {
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        match name.strip_suffix(".json").filter(|i| chats::good_id(i)) {
            Some(id) => if let Some(s) = stamp(&p)? { l.push((id.to_string(), p, s)); },
            None => if !matches!(name.as_str(), "memory.json" | ".trash") { other.push(name); },
        }
    }
    Ok((l, other))
}
/// A chat as its file has it, under the file's own name. A copied file still says the number of the original inside: opened and
/// saved, it would be written over that one.
fn named(mut v: Value, id: &str) -> Value { if let Some(o) = v.as_object_mut() { o.insert("id".into(), id.into()); } v }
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
    pub fn set_aside(&self, name: &str, b: &[u8]) -> Res<()> { chats::write_whole(&self.places.data.join("unreadable").join(format!("{}-{name}", crate::sha256_hex(b).get(..12).unwrap_or_default())), b) }

    pub fn catch_up(&self) -> Res<Look> {
        let p = &self.places;
        for d in [&p.chats, &p.studio] { if !d.is_dir() { return Err(Fault(format!("{} is not there. Is its drive on?", d.display()))); } }
        Ok(Look { parts: vec![self.look_at_chats()?, self.look_at_memory()?, self.look_at_gallery()?] })
    }
    pub fn look_at_chats(&self) -> Res<Part> {
        let mut r = Part { what: "chats", ..Part::default() };
        let trash = self.places.chats.join(".trash");
        let ((live, other), (gone, other_gone)) = (chat_files(&self.places.chats)?, chat_files(&trash)?);
        r.found = live.len() + gone.len();
        r.left = other.into_iter().map(|n| format!("Chats\\{n}")).chain(other_gone.into_iter().map(|n| format!("Chats\\.trash\\{n}"))).collect();
        let ids: HashSet<&str> = live.iter().map(|f| f.0.as_str()).collect();
        let mut c = self.db()?;
        let t = c.transaction()?;
        for (id, path, stamp, deleted) in live.iter().map(|(i, p, s)| (i, p, s, false)).chain(gone.iter().map(|(i, p, s)| (i, p, s, true))) {
            if deleted && ids.contains(id.as_str()) { r.problems.push(format!("{id}: an older copy of it is in the trash too. The chat itself was taken, the copy stays where it is.")); continue; }
            let name = format!("chats/{id}{}", if deleted { " deleted" } else { "" });
            if seen(&t, &name)?.as_deref() == Some(stamp) { continue; }
            let Some(b) = read_file(path)? else { continue };
            let Some((v @ Value::Object(_), garbled)) = json::read(&b) else {
                self.set_aside(&format!("{id}.json"), &b)?;
                let have = t.query_row("SELECT 1 FROM chats WHERE owner = ?1 AND id = ?2", (ME, id), |_| Ok(())).optional()?.is_some();
                if have { self.behind(&t, &format!("chats/{id}"))?; }
                r.problems.push(format!("{id}: the file is broken and can't be read ({} bytes). {}", b.len(), if have { "The store still has the chat as it was." } else { "It stays where it is, and a copy is in the store's folder \"unreadable\"." }));
                continue;
            };
            if garbled { r.problems.push(format!("{id}: some letters in the file were no letters any more. They show as \u{fffd}.")); }
            let other_name = v.get("id").and_then(Value::as_str) != Some(id);
            if other_name { r.problems.push(format!("{id}: the chat inside calls itself something else. It was taken under the file's name.")); }
            let v = named(v, id);
            let behind = t.query_row("SELECT 1 FROM old_files WHERE name = ?1 AND stale = 1", [format!("chats/{id}")], |_| Ok(())).optional()?.is_some();
            // Only its date is new, or it is older: the store has all of it. It stays behind, and is written again.
            if behind && !deleted && self.has_all_of(&t, id, &v)? { ours(&t, &name, stamp)?; continue; }
            if behind { self.keep_other_version(&t, id, &v, deleted)?; }
            let chat = self.prepare(v)?;
            self.put(&t, id, chat)?;
            self.undelete(&t, id)?;
            if deleted { let n: i64 = t.query_row("SELECT n FROM chats WHERE owner = ?1 AND id = ?2", (ME, id), |r| r.get(0))?; gallery::mark_deleted(&t, "chats", n, std::fs::metadata(path).and_then(|m| m.modified()).map_or_else(|_| now(), ms), &json!({}))?; }
            t.execute("DELETE FROM old_files WHERE name IN (?1, ?1 || ' deleted')", [format!("chats/{id}")])?;
            saw(&t, &name, stamp)?;
            if other_name { self.behind(&t, &format!("chats/{id}"))?; } // its file gets the right number too
            r.taken += 1;
        }
        // In the store, but its file is nowhere. The old gateway clears its trash after 30 days: when the store was out of use that long, the
        // chat was deleted there. Otherwise the file got lost, and is written again.
        let long = settings::get(&t, "store", "in use")?.and_then(|v| v.as_i64()).is_some_and(|a| now() - a >= gallery::KEEP);
        let there: HashSet<&str> = live.iter().chain(&gone).map(|f| f.0.as_str()).collect();
        let lost: Vec<String> = t.prepare("SELECT id FROM chats c WHERE owner = ?1 AND NOT EXISTS(SELECT 1 FROM deleted WHERE kind = 'chats' AND item = c.n)")?.query_map([ME], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?.into_iter().filter(|i| !there.contains(i.as_str())).collect();
        // Not one file left, not in the trash either: a mishap (an emptied folder, another drive). Nobody's hundred chats are deleted for that.
        let all_gone = there.is_empty() && !lost.is_empty();
        if all_gone { self.notice(format!("The chats folder was empty ({}). Its {} chat files were written again from the store.", self.places.chats.display(), lost.len())); }
        let mut deleted = 0;
        for id in lost {
            let waits = t.query_row("SELECT 1 FROM old_files WHERE name = ?1 AND stale = 1", [format!("chats/{id}")], |_| Ok(())).optional()?.is_some();
            if long && !waits && !all_gone {
                deleted += 1;
                let n: i64 = t.query_row("SELECT n FROM chats WHERE owner = ?1 AND id = ?2", (ME, &id), |r| r.get(0))?;
                gallery::mark_deleted(&t, "chats", n, now(), &json!({}))?;
                r.problems.push(format!("{id}: deleted while the store was out of use. It waits in Recently deleted for 30 days."));
            }
            self.behind(&t, &format!("chats/{id}"))?;
        }
        if deleted > 0 { self.notice(format!("{deleted} chat{} deleted while the store was out of use. They wait in Recently deleted for 30 days.", if deleted == 1 { " was" } else { "s were" })); }
        t.commit()?;
        Ok(r)
    }
    pub fn look_at_memory(&self) -> Res<Part> {
        let mut r = Part { what: "memory notes", ..Part::default() };
        let path = self.places.chats.join("memory.json");
        let stamp = stamp(&path)?;
        let mut c = self.db()?;
        let t = c.transaction()?;
        let Some(stamp) = stamp else {
            if !memory::notes(&t)?.is_empty() { self.behind(&t, "memory.json")?; t.commit()?; } // nobody deletes that file: it got lost
            return Ok(r);
        };
        let behind = t.query_row("SELECT 1 FROM old_files WHERE name = 'memory.json' AND stale = 1", [], |_| Ok(())).optional()?.is_some();
        if seen(&t, "memory.json")?.as_deref() == Some(&stamp) { r.found = memory::notes(&t)?.len(); return Ok(r); }
        let Some(b) = read_file(&path)? else { return Ok(r) };
        let Some((Value::Object(o), _)) = json::read(&b) else {
            self.set_aside("memory.json", &b)?;
            if !memory::notes(&t)?.is_empty() { self.behind(&t, "memory.json")?; t.commit()?; }
            r.problems.push("memory.json can't be read. The notes in the store stay as they are, and a copy of the file is in the store's folder \"unreadable\".".into());
            return Ok(r);
        };
        for (k, v) in &o {
            if k == "items" { continue; }
            // Turned off on one side only, and both have something new: off, because that can be turned on again.
            let off = behind && matches!(k.as_str(), "enabled" | "auto") && settings::get(&t, "memory", k)?.is_some_and(|w| !json::yes(Some(&w)));
            settings::set(&t, "memory", k, if off { &Value::Bool(false) } else { v })?;
        }
        let had = memory::notes(&t)?;
        let mut there = HashSet::new();
        for i in o.get("items").and_then(Value::as_array).into_iter().flatten() {
            r.found += 1;
            let Some(n) = memory::note(i) else { self.set_aside("memory-note.json", json::write(i).as_bytes())?; r.problems.push("a note without a text or a number was left out. A copy is in the store's folder \"unreadable\".".into()); continue };
            if !there.insert(json::text(n.get("id")).to_string()) { r.problems.push(format!("two notes have the number {}. The last one was taken.", json::text(n.get("id")))); }
            if had.iter().any(|h| h.1 == n) { continue; }
            // Changed on both sides: the file's counts, and the store's stays as a note of its own.
            if behind && let Some((_, ours)) = had.iter().find(|h| h.1.get("id") == n.get("id") && h.1.get("text") != n.get("text")) {
                let mut ours = ours.clone();
                if let Some(o) = ours.as_object_mut() { o.insert("id".into(), memory::new_id()?.into()); }
                memory::put_note(&t, &ours)?;
            }
            memory::put_note(&t, &n)?;
            r.taken += 1;
        }
        // Not in the file any more: deleted there. They wait in Recently deleted, in case the file was emptied by a mistake (review problem 33).
        let listed = o.get("items").is_some_and(Value::is_array); // no list at all is not an empty one
        for (row, n) in &had { if !behind && listed && !there.contains(json::text(n.get("id"))) { gallery::mark_deleted(&t, "memory", *row, now(), &json!({}))?; } }
        saw(&t, "memory.json", &stamp)?;
        if behind || !listed { self.behind(&t, "memory.json")?; } // both had something new: now they have all of it
        t.commit()?;
        Ok(r)
    }
    pub fn look_at_gallery(&self) -> Res<Part> {
        let mut r = Part { what: "gallery entries", ..Part::default() };
        let names = ["gallery.jsonl", "deleted.jsonl"];
        let mut now_stamps = [String::new(), String::new()];
        for (n, s) in names.iter().zip(&mut now_stamps) { *s = stamp(&self.places.studio.join(n))?.unwrap_or_default(); }
        r.left = list(&self.places.studio)?.iter().filter_map(|p| p.file_name()?.to_str()).filter(|n| n.contains(".jsonl") && !matches!(*n, "gallery.jsonl" | "deleted.jsonl" | "gallery-new.jsonl")).map(|n| format!("Studio\\{n}")).collect();
        let mut c = self.db()?;
        let t = c.transaction()?;
        let mut same = true;
        for (n, s) in names.iter().zip(&now_stamps) { same &= seen(&t, n)?.unwrap_or_default() == *s; }
        let rows = gallery::rows(&t)?;
        if same { r.found = rows.len(); return Ok(r); }
        let read = |n: &str| Ok::<_, Fault>(lines(&read_file(&self.places.studio.join(n))?.unwrap_or_default()));
        let ((live, bad_live), (notes, bad_notes)) = (read("gallery.jsonl")?, read("deleted.jsonl")?);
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
            let Some(v) = note.get("entry").filter(|v| v.is_object()) else { self.set_aside("deleted.jsonl.txt", json::write(note).as_bytes())?; r.problems.push("deleted.jsonl: a line without its entry. A copy is in the store's folder \"unreadable\".".into()); continue };
            let row = row_of(v, &gallery::id(v));
            if let Some((_, true, _)) = row { continue; }
            let n = match row { Some((n, ..)) => n, None => gallery::add(&t, v)? };
            gallery::mark_deleted(&t, "gallery", n, json::number(note.get("at")).map_or_else(now, |a| a as i64), &json!({ "moved": note.get("moved") }))?;
            r.taken += 1;
        }
        // In the store, but in neither file: a line that got lost, or something deleted so long ago that its note is gone too.
        let mut again = false;
        // Both lists empty and every picture gone: a mishap as above, no deletes.
        let mut lost = Vec::new();
        for w in rows.iter().filter(|w| !w.gone && !used.contains(&w.n)) {
            let body: String = t.query_row("SELECT body FROM gallery WHERE n = ?1", [w.n], |r| r.get(0))?;
            let there = json::read(body.as_bytes()).is_some_and(|v| v.0.get("file").and_then(Value::as_str).is_some_and(|f| self.has_file(f)));
            if there { again = true; r.problems.push(format!("{}: missing in gallery.jsonl, but its file is there. It stays in the list.", w.id)); }
            else { lost.push(w.n); }
        }
        if live.is_empty() && notes.is_empty() && !again && !lost.is_empty() { again = true; self.notice(format!("The gallery's list was empty, and so was its folder ({}). The {} entries stay in the store's list.", self.places.studio.display(), lost.len())); }
        else { for n in lost { gallery::mark_deleted(&t, "gallery", n, now(), &json!({}))?; r.taken += 1; } }
        let behind = again || t.query_row("SELECT 1 FROM old_files WHERE name = 'gallery.jsonl' AND stale = 1", [], |_| Ok(())).optional()?.is_some();
        for (n, s) in names.iter().zip(&now_stamps) { saw(&t, n, s)?; }
        if behind { self.behind(&t, "gallery.jsonl")?; }
        t.commit()?;
        Ok(r)
    }
    /// Only a file that is surely not there counts as missing.
    pub fn has_file(&self, rel: &str) -> bool { crate::files::inside(&self.places.pictures, rel).is_some_and(|p| match std::fs::metadata(p) { Ok(m) => m.is_file(), Err(e) => e.kind() != std::io::ErrorKind::NotFound }) }

    /// Reads every old file once more and holds it against what the store gives back. Empty: everything that can be read matches, item by
    /// item: chats, notes, memory's switches, the gallery's list, what was deleted, and the settings.
    pub fn compare(&self) -> Res<(Value, Vec<String>)> {
        let mut off = Vec::new();
        let (mut files, mut store) = ([0; 4], [0; 4]);
        let (live, gone) = (chat_files(&self.places.chats)?.0, chat_files(&self.places.chats.join(".trash"))?.0);
        let ids: HashSet<&str> = live.iter().map(|f| f.0.as_str()).collect();
        for (id, path, _) in live.iter().chain(gone.iter().filter(|f| !ids.contains(f.0.as_str()))) {
            let Some((was, _)) = read_file(path)?.and_then(|b| json::read(&b)).filter(|v| v.0.is_object()) else { continue };
            let was = named(was, id);
            add(&mut files, &was);
            match self.chat(id, true)? {
                Some((is, missing)) if is == was && json::write(&is) == json::write(&was) && missing.is_empty() => add(&mut store, &is),
                Some((is, _)) => { add(&mut store, &is); off.push(format!("chat {id} is not the same")); }
                None => off.push(format!("chat {id} is missing")),
            }
        }
        for ((what, a), b) in ["chats", "messages", "letters", "pictures in chats"].iter().zip(files).zip(store) { if a != b { off.push(format!("{what}: {a} in the files, {b} in the store")); } }
        // Nothing in the store that has no file, except what still waits to be written.
        let waits = self.waiting()?;
        let known: HashSet<&str> = live.iter().chain(&gone).map(|f| f.0.as_str()).collect();
        let ours = self.db()?.prepare("SELECT id FROM chats WHERE owner = ?1 ORDER BY n")?.query_map([ME], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?;
        for id in ours.iter().filter(|i| !known.contains(i.as_str()) && !waits.contains(&format!("chats/{i}"))) { off.push(format!("chat {id} is in the store and has no file")); }
        let mem = read_file(&self.places.chats.join("memory.json"))?.and_then(|b| json::read(&b)).map(|v| v.0).unwrap_or(Value::Null);
        let same = |off: &mut Vec<String>, what: &str, was: &serde_json::Map<String, Value>, is: &serde_json::Map<String, Value>| {
            for k in was.keys().chain(is.keys().filter(|k| !was.contains_key(*k))) { if was.get(k).map(json::write) != is.get(k).map(json::write) { off.push(format!("the setting {k} in {what} is not the same")); } }
        };
        if let Some(o) = mem.as_object() { let mut o = o.clone(); o.shift_remove("items"); let mut is = settings::last_good(&*self.db()?, "memory")?; for k in ["enabled", "auto"] { if o.contains_key(k) && !is.contains_key(k) { is.insert(k.into(), Value::Bool(true)); } } same(&mut off, "memory.json", &o, &is); }
        for (n, p) in self.settings_files()? { if let Some((Value::Object(o), false)) = read_file(&p)?.and_then(|b| json::read(&b)) { let is = settings::last_good(&*self.db()?, &n)?; same(&mut off, &n, &o, &is); } }
        let mut was: Vec<Value> = Vec::new();
        for n in mem.get("items").and_then(Value::as_array).into_iter().flatten().filter_map(memory::note) { if let Some(o) = was.iter_mut().find(|o| o.get("id") == n.get("id")) { *o = n; } else { was.push(n); } }
        let is = self.notes()?;
        if was != is { off.push(format!("memory notes are not the same ({} in the file, {} in the store)", was.len(), is.len())); }
        let read = |n: &str| Ok::<_, Fault>(lines(&read_file(&self.places.studio.join(n))?.unwrap_or_default()).0);
        let mut was: Vec<String> = read("gallery.jsonl")?.iter().map(json::write).collect();
        was.reverse();
        let is = self.gallery()?;
        if was != is { let i = was.iter().zip(&is).take_while(|(a, b)| a == b).count(); off.push(format!("the gallery's list is not the same ({} in the file, {} in the store, the first difference is at {})", was.len(), is.len(), i + 1)); }
        let c = self.db()?;
        let notes = read("deleted.jsonl")?;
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
