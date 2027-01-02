//! What goes to another computer and what comes in from one (manage/move_out.rs, manage/move_in.rs): whole chats with every branch, memory
//! notes and entries of the gallery. Bringing in only ever adds: nothing that is here is changed or replaced, and the same thing is never
//! there twice. `really`: false only looks what would happen.
use super::{Data, Fault, ME, Res, chats, gallery, json, memory};
use rusqlite::OptionalExtension;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

/// What became of one thing that came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Came { New, /// It is here already.
    Here, /// It is here, in Recently deleted, and stays there.
    Gone, /// Another version of it is here. This one came in beside it.
    Beside }

/// In a chat that came in beside another: the number that it had. When it goes back to where it came from, it is known there.
const FROM: &str = "versionOf";

/// The entries of the gallery by their number, and whether each is deleted.
pub type Known = HashMap<String, Vec<(Value, bool)>>;

/// A chat with every branch.
#[derive(Clone, Debug, PartialEq)]
pub struct Whole {
    /// As the page has it: the branch that is showing.
    pub chat: Value,
    /// The other branches: which message each goes on from (counted over the showing ones, then over these; none: from the beginning), and
    /// its own messages.
    pub branches: Vec<(Option<usize>, Vec<Value>)>,
}
fn shown(chat: &Value) -> &[Value] { chat.get("messages").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default() }
impl Whole {
    pub fn write(&self) -> String { json::write(&json!({ "chat": self.chat, "branches": self.branches.iter().map(|(a, l)| json!({ "after": a, "messages": l })).collect::<Vec<_>>() })) }
    /// None: that is no chat. Whatever a file says is looked at: a branch can only go on from a message that is there.
    pub fn read(mut v: Value) -> Option<Whole> {
        let chat = v.get_mut("chat").map(Value::take).filter(|c| c.is_object() && chats::good_id(json::text(c.get("id"))))?;
        let mut n = shown(&chat).len();
        let mut branches = Vec::new();
        for mut b in match v.get_mut("branches").map(Value::take) { Some(Value::Array(l)) => l, _ => Vec::new() } {
            let after = match b.get("after") { None | Some(Value::Null) => None, Some(a) => Some(usize::try_from(a.as_u64()?).ok().filter(|a| *a < n)?) };
            let Some(Value::Array(l)) = b.get_mut("messages").map(Value::take) else { return None };
            if l.is_empty() { continue; }
            n += l.len();
            branches.push((after, l));
        }
        Some(Whole { chat, branches })
    }
    pub fn id(&self) -> &str { json::text(self.chat.get("id")) }
    /// Every message with the one before it.
    fn nodes(&self) -> Vec<(Option<usize>, &Value)> {
        let mut l: Vec<(Option<usize>, &Value)> = shown(&self.chat).iter().enumerate().map(|(i, m)| (i.checked_sub(1), m)).collect();
        for (after, b) in &self.branches { for (i, m) in b.iter().enumerate() { l.push((if i == 0 { *after } else { l.len().checked_sub(1) }, m)); } }
        l
    }
    /// A mark for each message that stands for it and for everything before it.
    fn marks(&self) -> Vec<String> {
        let mut l: Vec<String> = Vec::new();
        for (up, m) in self.nodes() { let before = up.and_then(|u| l.get(u)).cloned().unwrap_or_default(); l.push(crate::sha256_hex(format!("{before} {}", json::write(m)).as_bytes())); }
        l
    }
    /// Has this one every message of the other, at its place?
    pub fn has(&self, o: &Whole) -> bool { let l: HashSet<String> = self.marks().into_iter().collect(); o.marks().iter().all(|m| l.contains(m)) }
    /// The same without its pictures: one that is damaged in a backup stands there as an empty text.
    fn bare(&self) -> Res<Whole> {
        let mut w = self.clone();
        let mut none = |s: &str| Ok(s.starts_with("data:").then(String::new));
        chats::texts(&mut w.chat, &mut none)?;
        for m in w.branches.iter_mut().flat_map(|b| &mut b.1) { chats::texts(m, &mut none)?; }
        Ok(w)
    }
    fn part(&self, l: Vec<Value>) -> Value { let mut c = self.chat.clone(); if let Some(o) = c.as_object_mut() && (o.contains_key("messages") || !l.is_empty()) { o.insert("messages".into(), l.into()); } c }
}

impl Data {
    pub fn chat_ids(&self) -> Res<Vec<String>> { Ok(self.db()?.prepare("SELECT id FROM chats c WHERE owner = ?1 AND NOT EXISTS(SELECT 1 FROM deleted WHERE kind = 'chats' AND item = c.n) ORDER BY n")?.query_map([ME], |r| r.get(0))?.collect::<Result<_, _>>()?) }
    pub fn has_chat(&self, id: &str) -> Res<bool> { Ok(self.db()?.query_row("SELECT 1 FROM chats WHERE owner = ?1 AND id = ?2", (ME, id), |_| Ok(())).optional()?.is_some()) }
    /// About how many bytes all chats are, with their pictures.
    pub fn chat_bytes(&self) -> Res<u64> { Ok(self.db()?.query_row("SELECT coalesce((SELECT sum(length(CAST(body AS BLOB))) FROM messages), 0) + coalesce((SELECT sum(b) FROM (SELECT max(bytes) b FROM attachments GROUP BY hash)), 0)", [], |r| r.get::<_, i64>(0))?.unsigned_abs()) }
    /// The chat as it is at one moment. The second: how many pictures of it are missing.
    pub fn chat_whole(&self, id: &str, gone_too: bool) -> Res<Option<(Whole, usize)>> {
        type Rows = (Option<i64>, Vec<(i64, Option<i64>)>);
        let rows = || -> Res<Rows> {
            let c = self.db()?;
            let shown = c.query_row("SELECT shown FROM chats WHERE owner = ?1 AND id = ?2", (ME, id), |r| r.get(0)).optional()?.flatten();
            let l = c.prepare_cached("SELECT n, parent FROM messages WHERE chat = (SELECT n FROM chats WHERE owner = ?1 AND id = ?2) ORDER BY n")?.query_map((ME, id), |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
            Ok((shown, l))
        };
        // It may be saved while its branches are read, one after the other: then all of it is read again.
        for _ in 0..20 {
            let before = rows()?;
            let Some((chat, missing)) = self.chat(id, gone_too)? else { return Ok(None) };
            let (mut missing, mut branches) = (missing.len(), Vec::new());
            let mut place: HashMap<i64, usize> = { let c = self.db()?; chats::branch(&c, before.0)?.into_iter().enumerate().map(|(i, r)| (r.0, i)).collect() };
            let parents: HashSet<i64> = before.1.iter().filter_map(|r| r.1).collect();
            for (leaf, _) in before.1.iter().filter(|r| !parents.contains(&r.0)) {
                if place.contains_key(leaf) { continue; }
                let path: Vec<i64> = { let c = self.db()?; chats::branch(&c, Some(*leaf))?.into_iter().map(|r| r.0).collect() };
                let Some((mut v, lost)) = self.chat_to(id, gone_too, Some(*leaf))? else { break };
                let l = match v.get_mut("messages").map(Value::take) { Some(Value::Array(l)) => l, _ => Vec::new() };
                let had = path.iter().take_while(|n| place.contains_key(n)).count();
                branches.push((had.checked_sub(1).and_then(|i| path.get(i)).and_then(|n| place.get(n)).copied(), l.into_iter().skip(had).collect::<Vec<_>>()));
                for n in path.into_iter().skip(had) { let i = place.len(); place.insert(n, i); }
                missing += lost.len();
            }
            if branches.is_empty() || rows()? == before { return Ok(Some((Whole { chat, branches }, missing))); }
        }
        Err(Fault(format!("{id} changes all the time")))
    }
    /// A chat from another computer. The same number with something else in it comes in as a second chat: its number is made from its content,
    /// so the next time it is known again.
    pub fn bring_chat(&self, w: &Whole, really: bool) -> Res<Came> { self.bring_chat_from(w, really, "from another PC", false) }
    /// `whence`: what the title of a second chat says. `torn`: pictures of it are missing there. What is here with all its words counts as the
    /// same chat then: it has the pictures, and nobody wants it once more without them.
    pub fn bring_chat_from(&self, w: &Whole, really: bool, whence: &str, torn: bool) -> Res<Came> {
        let id = w.id().to_string();
        let state = |id: &str| -> Res<Option<bool>> { Ok(self.db()?.query_row("SELECT EXISTS(SELECT 1 FROM deleted WHERE kind = 'chats' AND item = c.n) FROM chats c WHERE owner = ?1 AND id = ?2", (ME, id), |r| r.get(0)).optional()?) };
        let Some(gone) = state(&id)? else {
            // It is a second chat from there, and what it once was a version of is here, with all of it.
            let from = json::text(w.chat.get(FROM));
            if let Some(gone) = state(from)? && let Some((ours, _)) = self.chat_whole(from, true)? && ours.has(w) { return Ok(if gone { Came::Gone } else { Came::Here }); }
            if really { self.add_whole(&id, w)?; }
            return Ok(Came::New);
        };
        if let Some((ours, _)) = self.chat_whole(&id, true)? && (ours.has(w) || (torn && ours.bare()?.has(&w.bare()?))) { return Ok(if gone { Came::Gone } else { Came::Here }); }
        let second = format!("c_{}", crate::sha256_hex(format!("{id} {}", w.marks().join(" ")).as_bytes()).get(..24).unwrap_or_default());
        if let Some(gone) = state(&second)? { return Ok(if gone { Came::Gone } else { Came::Here }); }
        if really {
            let mut w = w.clone();
            if let Some(o) = w.chat.as_object_mut() { let t = json::text(o.get("title")).to_string(); o.insert("id".into(), second.as_str().into()); o.insert(FROM.into(), id.as_str().into()); o.insert("title".into(), format!("{}{}({whence})", t, if t.is_empty() { "" } else { " " }).into()); }
            self.add_whole(&second, &w)?;
        }
        Ok(Came::Beside)
    }
    /// All of it or nothing. The number has to be free.
    fn add_whole(&self, id: &str, w: &Whole) -> Res<()> {
        let nodes = w.nodes();
        let path = |mut i: Option<usize>| { let mut l = Vec::new(); while let Some(n) = i { l.push(n); i = nodes.get(n).and_then(|x| x.0); } l.reverse(); l };
        // Each branch from the first message on, and the showing one last: that is the one the chat then shows.
        let mut paths = Vec::new();
        let mut n = shown(&w.chat).len();
        for (_, b) in &w.branches { n += b.len(); paths.push(path(n.checked_sub(1))); }
        paths.push(path(shown(&w.chat).len().checked_sub(1)));
        // The pictures are on the disk before the store says that they are.
        let mut ready = Vec::with_capacity(paths.len());
        for p in paths { let c = self.prepare(w.part(p.iter().filter_map(|i| nodes.get(*i)).map(|m| m.1.clone()).collect()))?; ready.push((p, c)); }
        let mut rows: Vec<Option<i64>> = vec![None; nodes.len()];
        let mut c = self.db()?;
        let t = c.transaction()?;
        for (p, chat) in ready {
            let from = p.iter().map_while(|i| rows.get(*i).copied().flatten()).last();
            t.execute("UPDATE chats SET shown = ?3 WHERE owner = ?1 AND id = ?2", (ME, id, from))?;
            self.put(&t, id, chat)?;
            let last: Option<i64> = t.query_row("SELECT shown FROM chats WHERE owner = ?1 AND id = ?2", (ME, id), |r| r.get(0))?;
            for (i, r) in p.iter().zip(chats::branch(&t, last)?) { if let Some(x) = rows.get_mut(*i) { *x = Some(r.0); } }
        }
        self.behind(&t, &format!("chats/{id}"))?;
        t.commit()?;
        drop(c);
        self.write_changed(&[format!("chats/{id}")])
    }

    /// Notes from another computer. What is here in the same words, also in Recently deleted, stays as it is. The second: those for which
    /// Memory has no room.
    pub fn bring_notes(&self, l: &[Value], really: bool) -> Res<(Vec<Came>, usize)> {
        let mut c = self.db()?;
        let t = c.transaction()?;
        let words = |n: &Value| memory::tidy(n.get("text")).to_uppercase();
        let mut have: HashMap<String, Came> = HashMap::new();
        for b in t.prepare("SELECT m.body FROM memory m JOIN deleted d ON d.kind = 'memory' AND d.item = m.n WHERE m.owner = ?1")?.query_map([ME], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()? { if let Some((v, _)) = json::read(b.as_bytes()) { have.insert(words(&v), Came::Gone); } }
        let live = memory::notes(&t)?;
        let mut room = memory::MOST.saturating_sub(live.len());
        for (_, n) in &live { have.insert(words(n), Came::Here); }
        let (mut came, mut full) = (Vec::new(), 0);
        for v in l {
            let Some(mut n) = memory::note(v).filter(|n| !words(n).is_empty() && !memory::long(&memory::tidy(n.get("text")))) else { continue };
            if let Some(c) = have.get(&words(&n)) { came.push(*c); continue; }
            if room == 0 { full += 1; continue; }
            room -= 1;
            have.insert(words(&n), Came::Here);
            let id = json::text(n.get("id")).to_string();
            let free = memory::is_id(&id) && t.query_row("SELECT 1 FROM memory WHERE owner = ?1 AND id = ?2", (ME, &id), |_| Ok(())).optional()?.is_none();
            if !free && let Some(o) = n.as_object_mut() { o.insert("id".into(), memory::new_id()?.into()); }
            memory::put_note(&t, &n)?;
            came.push(Came::New);
        }
        if !really || !came.contains(&Came::New) { return Ok((came, full)); }
        self.behind(&t, "memory.json")?;
        t.commit()?;
        drop(c);
        self.write_changed(&["memory.json".into()])?;
        Ok((came, full))
    }

    /// The gallery as it is: what each number was made when (and whether it is deleted), and every file that belongs to something here.
    pub fn gallery_known(&self) -> Res<(Known, HashSet<String>)> {
        let (mut by, mut files): (Known, HashSet<String>) = Default::default();
        let c = self.db()?;
        let mut q = c.prepare("SELECT body, EXISTS(SELECT 1 FROM deleted WHERE kind = 'gallery' AND item = g.n) FROM gallery g WHERE owner = ?1")?;
        for r in q.query_map([ME], |r| Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?)))? {
            let (b, gone) = r?;
            let Some((v, _)) = json::read(b.as_bytes()) else { continue };
            files.extend(gallery::files(&v).into_iter().map(|f| f.replace('\\', "/").to_lowercase()));
            by.entry(gallery::id(&v)).or_default().push((v, gone));
        }
        Ok((by, files))
    }
    /// Entries whose files are all there. The oldest first.
    pub fn bring_gallery(&self, l: &[Value]) -> Res<()> {
        if l.is_empty() { return Ok(()); }
        let mut c = self.db()?;
        let t = c.transaction()?;
        for v in l { gallery::add(&t, v)?; }
        self.behind(&t, "gallery.jsonl")?;
        t.commit()?;
        drop(c);
        self.write_changed(&["gallery.jsonl".into()])
    }
}
