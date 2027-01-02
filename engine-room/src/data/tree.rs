//! What the new Chat (src\chat) does with the store. Its messages are the same rows as before, as a tree: an edit or another try is a
//! branch beside the old one, so nothing is ever written over. An answer is a row from its first moment, with a word for how it stands
//! (`state`: waiting, writing; none once it is finished), so a closed page, a second device or a crash finds it where it was.
use super::{Data, Fault, HERE, ME, Res, chats::{self, KEEP, MARK, PLACE, TEXT, escaped, unescaped}, json, now};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{Map, Value, json};
use std::sync::atomic::Ordering::Relaxed;

/// How many messages a page gets at once.
pub const WINDOW: usize = 60;
/// The chat of the page, as it is written down.
pub struct Head { pub n: i64, pub head: Map<String, Value>, pub more: Map<String, Value>, pub shown: Option<i64>, pub gone: bool }
/// One message.
#[derive(Clone, Debug)]
pub struct Row { pub n: i64, pub parent: Option<i64>, pub role: String, pub state: String, pub body: Map<String, Value> }
/// Refused, with the reason for the person.
pub struct No(pub u16, pub &'static str, pub &'static str);
pub type Told<T> = Res<Result<T, No>>;
fn no<T>(code: u16, word: &'static str, say: &'static str) -> Told<T> { Ok(Err(No(code, word, say))) }
const NO_CHAT: No = No(404, "gone", "This chat no longer exists. It may have been deleted on another device.");
const NO_MESSAGE: No = No(404, "gone", "This message no longer exists.");

/// What a page sends: a new message at the end, or in place of an older one of yours (a branch beside it).
pub struct Say { pub chat: String, pub ask: String, pub text: String, pub images: Vec<String>, pub files: Vec<String>, /// Of the message that is edited: which of its pictures and files stay (by their place).
    pub keep: (Vec<String>, Vec<usize>), pub beside: Option<i64>, /// The last message that the page shows, when it says so: the new one goes below that version.
    pub after: Option<i64>, /// What the answer has to know: web, think, parts.
    pub how: Map<String, Value> }
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct Said { pub n: i64, pub answer: i64, /// It was there already: the same ask came again.
    pub again: bool }

fn due(c: &Connection) -> Res<Vec<String>> { Ok(c.prepare_cached("SELECT DISTINCT c.id FROM messages m JOIN chats c ON c.n = m.chat WHERE m.state = 'waiting' AND NOT EXISTS(SELECT 1 FROM deleted WHERE kind = 'chats' AND item = c.n)")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?) }
fn object(t: &str) -> Map<String, Value> { json::read(t.as_bytes()).and_then(|(v, _)| if let Value::Object(o) = v { Some(o) } else { None }).unwrap_or_default() }
pub fn head(c: &Connection, id: &str) -> Res<Option<Head>> {
    Ok(c.prepare_cached("SELECT n, head, more, shown, EXISTS(SELECT 1 FROM deleted WHERE kind = 'chats' AND item = n) FROM chats WHERE owner = ?1 AND id = ?2")?.query_row((ME, id), |r| Ok(Head { n: r.get(0)?, head: object(&r.get::<_, String>(1)?), more: object(&r.get::<_, String>(2)?), shown: r.get(3)?, gone: r.get(4)? })).optional()?)
}
fn here(c: &Connection, id: &str) -> Res<Option<Head>> { Ok(head(c, id)?.filter(|h| !h.gone)) }
pub fn row(c: &Connection, n: i64) -> Res<Option<Row>> {
    Ok(c.prepare_cached("SELECT n, parent, coalesce(role, ''), coalesce(state, ''), body FROM messages WHERE n = ?1")?.query_row([n], |r| Ok(Row { n: r.get(0)?, parent: r.get(1)?, role: r.get(2)?, state: r.get(3)?, body: object(&r.get::<_, String>(4)?) })).optional()?)
}
/// A message of this chat, and of no other.
fn row_of(c: &Connection, chat: i64, n: i64) -> Res<Option<Row>> { if c.prepare_cached("SELECT 1 FROM messages WHERE n = ?1 AND chat = ?2")?.exists((n, chat))? { row(c, n) } else { Ok(None) } }
/// The messages from the first to this one, by number.
pub fn path(c: &Connection, last: Option<i64>) -> Res<Vec<i64>> {
    let Some(last) = last else { return Ok(Vec::new()) };
    let mut l = c.prepare_cached("WITH RECURSIVE b(n, parent) AS (SELECT n, parent FROM messages WHERE n = ?1 UNION ALL SELECT m.n, m.parent FROM messages m JOIN b ON m.n = b.parent) SELECT n FROM b")?.query_map([last], |r| r.get(0))?.collect::<Result<Vec<i64>, _>>()?;
    l.reverse();
    Ok(l)
}
/// The branches at this message: itself and those beside it, the oldest first. Whoever wrote them: an answer can stand beside a message of
/// yours (another try of one that never got an answer), and each has to be reached by the arrows.
fn beside(c: &Connection, chat: i64, r: &Row) -> Res<Vec<i64>> {
    Ok(match r.parent {
        Some(p) => c.prepare_cached("SELECT n FROM messages WHERE parent = ?1 ORDER BY n")?.query_map([p], |r| r.get(0))?.collect::<Result<_, _>>()?,
        None => c.prepare_cached("SELECT n FROM messages WHERE chat = ?1 AND parent IS NULL ORDER BY n")?.query_map([chat], |r| r.get(0))?.collect::<Result<_, _>>()?,
    })
}
/// The newest message that follows from this one.
fn tip(c: &Connection, mut n: i64) -> Res<i64> {
    let mut q = c.prepare_cached("SELECT max(n) FROM messages WHERE parent = ?1")?;
    while let Some(next) = q.query_row([n], |r| r.get::<_, Option<i64>>(0))? { n = next; }
    Ok(n)
}
/// Letters of a file that are shown at once: a long book would hold up the page, and the file itself is one press further.
const LOOK: usize = 300_000;
pub fn address(file: String) -> String { format!("/api/v1/chat/file/{file}") }
/// The store's file behind a mark, whichever of the three it is, with the end that says what it is. The file itself has none: its name tells nothing.
pub fn file_of(s: &str) -> Option<String> {
    let r = match (s.strip_prefix(TEXT), s.strip_prefix(KEEP)) { (Some(f), _) => format!("{f}.txt"), (_, Some(f)) => f.to_string(), _ => { let (f, k) = s.strip_prefix(MARK)?.split_once(':')?; format!("{f}.{}", end_of(k.strip_prefix("data:").unwrap_or_default())) } };
    good_file(&r).then_some(r)
}
fn end_of(kind: &str) -> &'static str {
    match kind.split(';').next().unwrap_or_default() { "image/png" => "png", "image/jpeg" => "jpg", "image/webp" => "webp", "image/gif" => "gif", "audio/wav" | "audio/x-wav" => "wav", "application/pdf" => "pdf", "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => "docx", k if k.starts_with("text/") => "txt", _ => "bin" }
}
/// ab/<64 letters and digits>.<end>
pub fn good_file(f: &str) -> bool { f.split_once('/').is_some_and(|(d, n)| d.len() == 2 && n.starts_with(d) && n.split_once('.').is_some_and(|(h, e)| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()) && (1..=5).contains(&e.len()) && e.bytes().all(|b| b.is_ascii_alphanumeric()))) }
fn marks(v: &Value, out: &mut Vec<String>) {
    match v { Value::String(s) => if let Some(f) = file_of(s) && !out.contains(&f) { out.push(f); }, Value::Array(a) => for x in a { marks(x, out); }, Value::Object(o) => for x in o.values() { marks(x, out); }, _ => {} }
}
/// A message as the page gets it (part-6/contract.md). Texts of files stay here, pictures are addresses.
fn page(r: &Row, of: &[i64]) -> Value {
    let b = &r.body;
    let mut o = Map::new();
    o.insert("n".into(), r.n.into());
    o.insert("role".into(), r.role.as_str().into());
    o.insert("at".into(), b.get("at").cloned().unwrap_or_default());
    if of.len() > 1 { o.insert("at_of".into(), json!([of.iter().position(|n| *n == r.n).map_or(1, |i| i + 1), of.len()])); }
    // One that today's page left in the middle, or that another program is writing there, is not whole.
    let live = !r.state.is_empty();
    if live { o.insert("state".into(), r.state.as_str().into()); } else { o.insert("text".into(), unescaped(json::text(b.get("text"))).into()); }
    if let (false, Some(t)) = (live, b.get("reasoning").and_then(Value::as_str).filter(|t| !t.is_empty())) { o.insert("think".into(), unescaped(t).into()); }
    for (from, to) in [("thinkMs", "think_ms"), ("stats", "stats"), ("model", "model"), ("cut", "cut"), ("steps", "steps"), ("sources", "sources"), ("used", "used"), ("notes", "notes"), ("left", "left")] { if let Some(v) = b.get(from).filter(|v| !v.is_null()) { o.insert(to.into(), v.clone()); } }
    if !live && !b.contains_key("cut") {
        let e = json::text(b.get("error"));
        if !e.is_empty() { o.insert("cut".into(), json!({ "why": "broke", "say": e })); } else if json::yes(b.get("pending")) { o.insert("cut".into(), json!({ "why": "broke", "say": "This answer is incomplete." })); }
    }
    // What today's page searched for before this message.
    if let Some(l) = b.get("search").and_then(|s| s.get("results")).and_then(Value::as_array) { o.insert("searched".into(), json!({ "q": b.get("search").and_then(|s| s.get("q")), "results": l })); }
    let pictures: Vec<Value> = b.get("images").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(|s| file_of(s).map_or_else(|| s.to_string(), address).into()).collect();
    if !pictures.is_empty() { o.insert("images".into(), pictures.into()); }
    let files: Vec<Value> = b.get("files").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_object).map(|f| {
        let mut x = Map::new();
        for k in ["kind", "name", "pages", "chars", "bytes", "times", "secs"] { if let Some(v) = f.get(k) { x.insert(k.into(), v.clone()); } }
        if !x.contains_key("chars") && let Some(t) = f.get("text").and_then(Value::as_str) { x.insert("chars".into(), t.chars().count().into()); }
        if json::yes(f.get("cut")) { x.insert("cut".into(), true.into()); }
        x.insert("open".into(), ["original", "text"].iter().find_map(|k| file_of(json::text(f.get(*k)))).map(address).into());
        x.insert("look".into(), (f.get("text").and_then(Value::as_str).is_some_and(|t| !t.is_empty()) || ["frames", "sound"].iter().any(|k| f.contains_key(*k))).into());
        x.into()
    }).collect();
    if !files.is_empty() { o.insert("files".into(), files.into()); }
    o.into()
}
/// How a chat of its own answers: its instructions, and how free it is. None: as Chat's settings say. Today's page kept both with every chat;
/// what it calls usual (0.7) is no choice of this one. `more` has the newer word: an empty one goes back to the settings.
pub fn own(head: &Map<String, Value>, more: &Map<String, Value>) -> (Option<String>, Option<f64>) {
    let persona = more.get("persona").or_else(|| head.get("system").filter(|_| json::text(head.get("preset")) == "custom"));
    let creativity = match more.get("creativity") { Some(v) => json::number(Some(v)), None => json::number(head.get("temp")).filter(|t| (*t - 0.7).abs() > 0.001) };
    (persona.map(|v| json::text(Some(v)).trim().to_string()).filter(|t| !t.is_empty()), creativity.map(|t| t.clamp(0.0, 2.0)))
}
fn first_words(t: &str) -> String {
    let l: Vec<&str> = t.split_whitespace().take(7).collect();
    let s: String = l.join(" ").chars().take(60).collect();
    let s = s.trim_end_matches(['.', ',', ':', ';', '!', '?', ' ']);
    if s.is_empty() { "New chat".into() } else { s.into() }
}

/// Is web search on in this chat? None: as in every chat. In Offline first (`offline`: which time in it this is) nothing counts that was turned on
/// before: so it begins with everything off, and back in Connected all is as it was.
pub fn web_in(more: &Map<String, Value>, offline: i64) -> Option<bool> {
    let web = more.get("web").map(|v| json::yes(Some(v)));
    if offline == 0 { return web; }
    match more.get("web_offline").and_then(Value::as_i64) { Some(n) if n == offline => Some(true), Some(n) if n == -offline => Some(false), _ => web.filter(|w| !w) }
}
/// `chosen`: somebody pressed the switch. Then it counts from now on, in Connected too. A message only says how it was sent.
fn keep_web(more: &mut Map<String, Value>, offline: i64, is: bool, chosen: bool) {
    if offline != 0 { more.insert("web_offline".into(), if is { offline } else { -offline }.into()); }
    if offline == 0 || chosen { more.insert("web".into(), is.into()); }
}
/// The same for every chat. In Connected it is on until somebody turns it off.
pub fn web_usual(c: &Connection, offline: i64) -> Res<bool> {
    Ok(if offline == 0 { super::settings::get(c, "chat", "web")?.is_none_or(|v| json::yes(Some(&v))) } else { super::settings::get(c, "chat", "web_offline")?.and_then(|v| v.as_i64()) == Some(offline) })
}

impl Data {
    /// What a page shows of a chat: its last messages, or those before `before`. None: there is no such chat.
    pub fn window(&self, id: &str, before: Option<i64>, most: usize) -> Res<Option<Value>> {
        let c = self.db()?;
        let Some(h) = here(&c, id)? else { return Ok(None) };
        let all = path(&c, h.shown)?;
        let end = before.map_or(all.len(), |b| all.iter().position(|n| *n == b).unwrap_or(0));
        let first = end.saturating_sub(most);
        let mut l = Vec::new();
        for n in all.get(first..end).unwrap_or_default() { if let Some(r) = row(&c, *n)? { let of = beside(&c, h.n, &r)?; l.push(page(&r, &of)); } }
        if before.is_some() { return Ok(Some(json!({ "first": first, "messages": l }))); }
        let offline = self.offline.load(Relaxed);
        let web = match web_in(&h.more, offline) { Some(w) => w, None => web_usual(&c, offline)? };
        let think = match h.more.get("think") { Some(v) => json::yes(Some(v)), None => super::settings::get(&c, "chat", "think")?.is_some_and(|v| json::yes(Some(&v))) };
        // How full the model's memory was at the last answer that says it.
        let mut used = None;
        for n in all.iter().rev().take(6) { if let Some(r) = row(&c, *n)? && let (Some(t), Some(a)) = (json::number(r.body.get("tokens")), json::number(r.body.get("ctx"))) { used = Some(json!({ "used": t as i64, "all": a as i64 })); break; } }
        let mut w = json!({ "id": id, "title": json::text(h.head.get("title")), "named": json::yes(h.more.get("named")), "pinned": json::yes(h.more.get("pinned")), "web": web, "think": think, "private": self.is_private(), "total": all.len(), "first": first, "messages": l, "ctx": used });
        if let (Some(o), (p, t)) = (w.as_object_mut(), own(&h.head, &h.more)) {
            if let Some(p) = p { o.insert("persona".into(), p.into()); }
            if let Some(t) = t { o.insert("creativity".into(), t.into()); }
        }
        Ok(Some(w))
    }
    /// Pinned ones first, then the newest.
    pub fn talks(&self) -> Res<Vec<Value>> {
        let c = self.db()?;
        let mut q = c.prepare_cached("SELECT id, head, more, updated, count, preview FROM chats c WHERE owner = ?1 AND NOT EXISTS(SELECT 1 FROM deleted WHERE kind = 'chats' AND item = c.n) ORDER BY coalesce(json_extract(more, '$.pinned'), 0) DESC, updated DESC, n DESC")?;
        let l = q.query_map([ME], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, f64>(3)?, r.get::<_, i64>(4)?, r.get::<_, String>(5)?)))?.collect::<Result<Vec<_>, _>>()?;
        Ok(l.into_iter().map(|(id, head, more, at, count, preview)| { let h = object(&head); let t = json::text(h.get("title")); json!({ "id": id, "title": if t.is_empty() { first_words(&preview) } else { t.into() }, "at": at as i64, "pinned": json::yes(object(&more).get("pinned")), "count": count }) }).collect())
    }
    /// A message of yours, with the row for its answer. The same ask again is the same message.
    pub fn say(&self, s: Say) -> Told<Said> {
        if !(if self.is_private() { chats::private_id(&s.chat) } else { chats::good_id(&s.chat) }) { return no(400, "bad", "The chat is not valid."); }
        // Its pictures are on the disk before anything is written down.
        let m = self.prepare(json!({ "messages": [{ "images": s.images }] }))?;
        let Some(m) = m.messages.first().map(|m| object(&m.body)) else { return no(400, "bad", "The request could not be read.") };
        let mut c = self.db()?;
        let t = c.transaction()?;
        let h = head(&t, &s.chat)?;
        if let Some(h) = &h && let Some(n) = t.prepare_cached("SELECT n FROM messages WHERE chat = ?1 AND id = ?2 AND role = 'user'")?.query_row((h.n, &s.ask), |r| r.get::<_, i64>(0)).optional()? {
            let answer = t.query_row("SELECT min(n) FROM messages WHERE parent = ?1", [n], |r| r.get::<_, Option<i64>>(0))?.unwrap_or(n);
            return Ok(Ok(Said { n, answer, again: true }));
        }
        let at = now();
        let chat = match &h { Some(h) => h.n, None => t.query_row("INSERT INTO chats(owner, id, device, head, listed, updated, count, preview) VALUES(?1, ?2, ?3, ?4, 1, ?5, 0, '') RETURNING n", (ME, &s.chat, HERE, json::write(&json!({ "id": s.chat, "title": if self.is_private() { "Private chat" } else { "" }, "created": at, "updated": at })), at as f64), |r| r.get(0))? };
        let (mut images, mut files) = (m.get("images").and_then(Value::as_array).cloned().unwrap_or_default(), Vec::new());
        let parent = match s.beside {
            // Another device may have turned to another version meanwhile: it goes below the one that its own page shows. Below the same one it
            // goes to the end, so two that send at the same moment are answered one after the other.
            None => match (h.as_ref(), s.after) {
                (Some(h), Some(a)) if !path(&t, h.shown)?.contains(&a) && row_of(&t, chat, a)?.is_some() => Some(tip(&t, a)?),
                (h, _) => h.and_then(|h| h.shown),
            },
            Some(b) => {
                let Some(old) = row_of(&t, chat, b)?.filter(|r| r.role == "user") else { return Ok(Err(NO_MESSAGE)) };
                let kept = |k: &str| old.body.get(k).and_then(Value::as_array).cloned().unwrap_or_default();
                let mut before: Vec<Value> = kept("images").into_iter().filter(|v| { let v = json::text(Some(v)); s.keep.0.contains(&file_of(v).map_or_else(|| v.to_string(), address)) }).collect();
                before.append(&mut images);
                images = before;
                files = kept("files").into_iter().enumerate().filter(|(i, _)| s.keep.1.contains(i)).map(|f| f.1).collect();
                old.parent
            }
        };
        for f in &s.files { match t.query_row("SELECT body FROM files WHERE owner = ?1 AND id = ?2", (ME, f), |r| r.get::<_, String>(0)).optional()? { Some(b) => files.push(object(&b).into()), None => return no(410, "file", "An attached file is no longer available. Attach it again.") } }
        let text = escaped(&s.text).unwrap_or(s.text); // as it was typed, also when it looks like a picture's address
        if text.trim().is_empty() && images.is_empty() && files.is_empty() { return no(400, "empty", "The message is empty."); }
        let mut b = json!({ "id": s.ask, "role": "user", "text": text, "at": at, "v": 1 });
        if let Some(o) = b.as_object_mut() { if !images.is_empty() { o.insert("images".into(), images.into()); }
            if !files.is_empty() { o.insert("files".into(), files.into()); } }
        let n = self.add(&t, chat, parent, None, &b)?;
        let answer = self.answer_to(&t, chat, n, &s.ask, &s.how, at)?;
        // It was what stood in the box. A changed message of before is not.
        if s.beside.is_none() { if h.is_some() { t.execute("UPDATE chats SET more = json_remove(more, '$.draft') WHERE n = ?1", [chat])?; } else if !self.is_private() { super::settings::set(&t, "chat", "draft", &Value::Null)?; } }
        if h.as_ref().is_some_and(|h| h.gone) { self.undelete(&t, &s.chat)?; } // still open on another device, and written in there
        self.shows(&t, &s.chat, answer, Some(at))?;
        t.commit()?;
        drop(c);
        self.write_changed(&[format!("chats/{}", s.chat)])?;
        Ok(Ok(Said { n, answer, again: false }))
    }
    fn add(&self, t: &Connection, chat: i64, parent: Option<i64>, state: Option<&str>, body: &Value) -> Res<i64> {
        t.execute("INSERT INTO messages(owner, chat, parent, id, role, body, state) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)", (ME, chat, parent, json::text(body.get("id")), json::text(body.get("role")), json::write(body), state))?;
        let n = t.last_insert_rowid();
        let mut l = Vec::new();
        marks(body, &mut l);
        for f in l {
            let f = f.split('.').next().unwrap_or_default();
            let bytes = if self.is_private() { 0 } else { std::fs::metadata(self.places.data.join(PLACE).join(f)).map_or(0, |m| m.len()) };
            t.execute("INSERT OR IGNORE INTO attachments(owner, message, hash, bytes, device, place, file) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)", (ME, n, f.get(3..67).unwrap_or_default(), bytes as i64, HERE, PLACE, f))?;
        }
        Ok(n)
    }
    fn answer_to(&self, t: &Connection, chat: i64, to: i64, ask: &str, how: &Map<String, Value>, at: i64) -> Res<i64> {
        let id = format!("{ask}r");
        self.add(t, chat, Some(to), Some("waiting"), &json!({ "id": id, "role": "assistant", "text": "", "at": at, "v": 1, "how": how }))
    }
    /// This branch shows from now on. `at`: something was said, so the chat moves up in the list.
    fn shows(&self, t: &Connection, id: &str, last: i64, at: Option<i64>) -> Res<()> {
        let Some(mut h) = head(t, id)? else { return Ok(()) };
        let all = path(t, Some(last))?;
        let mut first = String::new();
        for n in &all { if let Some(r) = row(t, *n)?.filter(|r| r.role == "user") { first = unescaped(json::text(r.body.get("text"))).chars().take(120).collect(); break; } }
        if json::text(h.head.get("title")).is_empty() { let t = first_words(&first); h.head.insert("title".into(), t.as_str().into()); h.more.insert("rough".into(), t.into()); }
        if let Some(at) = at { h.head.insert("updated".into(), at.into()); }
        t.execute("UPDATE chats SET shown = ?2, count = ?3, preview = ?4, head = ?5, more = ?6, updated = coalesce(?7, updated) WHERE n = ?1", (h.n, last, all.len() as i64, first, json::write(&h.head.into()), json::write(&h.more.into()), at.map(|a| a as f64)))?;
        self.behind(t, &format!("chats/{id}"))
    }
    /// Another try: a branch beside this answer.
    pub fn say_again(&self, id: &str, ask: &str, n: i64, how: &Map<String, Value>) -> Told<Said> {
        let mut c = self.db()?;
        let t = c.transaction()?;
        let Some(h) = here(&t, id)? else { return Ok(Err(NO_CHAT)) };
        let again = format!("{ask}r");
        if let Some(a) = t.query_row("SELECT n, parent FROM messages WHERE chat = ?1 AND id = ?2 AND role = 'assistant'", (h.n, &again), |r| Ok(Said { answer: r.get(0)?, n: r.get::<_, Option<i64>>(1)?.unwrap_or_default(), again: true })).optional()? { return Ok(Ok(a)); }
        // Of a message of yours that never got an answer, too.
        let Some(r) = row_of(&t, h.n, n)? else { return Ok(Err(NO_MESSAGE)) };
        let Some(to) = (if r.role == "user" { Some(r.n) } else { r.parent }) else { return Ok(Err(NO_MESSAGE)) };
        let at = now();
        let answer = self.answer_to(&t, h.n, to, ask, how, at)?;
        self.shows(&t, id, answer, Some(at))?;
        t.commit()?;
        drop(c);
        self.write_changed(&[format!("chats/{id}")])?;
        Ok(Ok(Said { n: to, answer, again: false }))
    }
    /// The answers that are still due at this message and below it, without `but`: what nobody waits for once another version took its place.
    pub fn due_below(&self, id: &str, n: i64, but: i64) -> Res<Vec<i64>> {
        let c = self.db()?;
        Ok(c.prepare_cached("WITH RECURSIVE b(n) AS (SELECT m.n FROM messages m JOIN chats c ON c.n = m.chat WHERE m.n = ?1 AND c.owner = ?2 AND c.id = ?3 UNION ALL SELECT m.n FROM messages m JOIN b ON m.parent = b.n WHERE m.n <> ?4) SELECT m.n FROM b JOIN messages m ON m.n = b.n WHERE m.state IS NOT NULL ORDER BY m.n DESC")?.query_map((n, ME, id, but), |r| r.get(0))?.collect::<Result<_, _>>()?)
    }
    /// An answer that was cut off goes on where it stopped.
    pub fn go_on(&self, id: &str, n: i64) -> Told<()> {
        let mut c = self.db()?;
        let t = c.transaction()?;
        let Some(h) = here(&t, id)? else { return Ok(Err(NO_CHAT)) };
        let Some(mut r) = row_of(&t, h.n, n)?.filter(|r| r.role == "assistant") else { return Ok(Err(NO_MESSAGE)) };
        if !r.state.is_empty() || !["cut", "error", "pending"].iter().any(|k| r.body.contains_key(*k)) { return Ok(Ok(())); } // pressed twice, or on a device that still shows it cut
        r.body.shift_remove("cut");
        r.body.shift_remove("error");
        r.body.shift_remove("pending");
        r.body.insert("goes_on".into(), true.into());
        r.body.insert("v".into(), 1.into());
        t.execute("UPDATE messages SET state = 'waiting', body = ?2 WHERE n = ?1", (n, json::write(&r.body.into())))?;
        t.commit()?;
        Ok(Ok(()))
    }
    /// The next answer that is due in this chat, the oldest first. It counts as being written from here on.
    pub fn next_answer(&self, id: &str) -> Res<Option<Row>> {
        let mut c = self.db()?;
        let t = c.transaction()?;
        let Some(n) = t.prepare_cached("SELECT m.n FROM messages m JOIN chats c ON c.n = m.chat WHERE c.owner = ?1 AND c.id = ?2 AND m.state = 'waiting' AND NOT EXISTS(SELECT 1 FROM deleted WHERE kind = 'chats' AND item = c.n) ORDER BY m.n LIMIT 1")?.query_row((ME, id), |r| r.get::<_, i64>(0)).optional()? else { return Ok(None) };
        let r = row(&t, n)?;
        t.execute("UPDATE messages SET state = 'writing' WHERE n = ?1", [n])?;
        t.commit()?;
        Ok(r)
    }
    /// Everything that was said before this answer, the oldest first.
    pub fn said_before(&self, n: i64) -> Res<Vec<Row>> {
        let c = self.db()?;
        let up = row(&c, n)?.and_then(|r| r.parent);
        path(&c, up)?.into_iter().filter_map(|n| row(&c, n).transpose()).collect()
    }
    /// A test can say that the disk is full: a real one that is can't be made on every computer that tests this. Not in what people get.
    fn made_up_full(&self) -> Res<()> { if cfg!(debug_assertions) && self.places.data.join("made-up-full").exists() { Err(Fault("database or disk is full (made up)".into())) } else { Ok(()) } }
    /// How far the answer is. `over`: this is all of it. False: somebody ended it meanwhile, or its chat is gone.
    pub fn write_answer(&self, id: &str, n: i64, body: &Map<String, Value>, over: bool) -> Res<bool> {
        let mut b = body.clone();
        for k in ["text", "reasoning"] { if let Some(t) = b.get(k).and_then(Value::as_str).and_then(escaped) { b.insert(k.into(), t.into()); } }
        self.made_up_full()?;
        let mut c = self.db()?;
        let t = c.transaction()?;
        let n = t.execute("UPDATE messages SET body = ?2, state = CASE WHEN ?3 THEN NULL ELSE state END WHERE n = ?1 AND state = 'writing'", (n, json::write(&b.into()), over))?;
        if over && n > 0 {
            if let Some(mut h) = head(&t, id)? { let at = now(); h.head.insert("updated".into(), at.into()); t.execute("UPDATE chats SET updated = ?2, head = ?3 WHERE n = ?1", (h.n, at as f64, json::write(&h.head.into())))?; }
            self.behind(&t, &format!("chats/{id}"))?;
        }
        t.commit()?;
        drop(c);
        if over && n > 0 { self.write_changed(&[format!("chats/{id}")])?; }
        Ok(n > 0)
    }
    /// One that is still waiting is stopped before it began. False: it is being written, or it is finished.
    pub fn stop_waiting(&self, id: &str, n: i64, cut: &Value) -> Res<bool> {
        let mut c = self.db()?;
        let t = c.transaction()?;
        let Some(h) = here(&t, id)? else { return Ok(false) };
        let Some(mut r) = row_of(&t, h.n, n)?.filter(|r| r.state == "waiting") else { return Ok(false) };
        r.body.insert("cut".into(), cut.clone());
        t.execute("UPDATE messages SET body = ?2, state = NULL WHERE n = ?1", (n, json::write(&r.body.into())))?;
        self.behind(&t, &format!("chats/{id}"))?;
        t.commit()?;
        Ok(true)
    }
    /// Changes what stands beside a finished answer (its notes).
    pub fn change_message(&self, id: &str, n: i64, f: impl FnOnce(&mut Map<String, Value>) -> Result<(), No>) -> Told<()> {
        let mut c = self.db()?;
        let t = c.transaction()?;
        let Some(h) = here(&t, id)? else { return Ok(Err(NO_CHAT)) };
        let Some(mut r) = row_of(&t, h.n, n)?.filter(|r| r.state.is_empty()) else { return Ok(Err(NO_MESSAGE)) };
        if let Err(e) = f(&mut r.body) { return Ok(Err(e)); }
        t.execute("UPDATE messages SET body = ?2 WHERE n = ?1", (n, json::write(&r.body.into())))?;
        self.behind(&t, &format!("chats/{id}"))?;
        t.commit()?;
        Ok(Ok(()))
    }
    pub fn message(&self, id: &str, n: i64) -> Res<Option<Row>> { let c = self.db()?; let Some(h) = here(&c, id)? else { return Ok(None) }; row_of(&c, h.n, n) }
    /// The branch before (-1) or after (1) this message shows, with the newest that was said in it. 0: the one that this message is in.
    pub fn show_branch(&self, id: &str, n: i64, step: i64) -> Told<()> {
        let mut c = self.db()?;
        let t = c.transaction()?;
        let Some(h) = here(&t, id)? else { return Ok(Err(NO_CHAT)) };
        let Some(r) = row_of(&t, h.n, n)? else { return Ok(Err(NO_MESSAGE)) };
        if step == 0 && path(&t, h.shown)?.contains(&n) { return Ok(Ok(())); }
        let all = beside(&t, h.n, &r)?;
        let at = all.iter().position(|x| *x == n).unwrap_or(0) as i64 + step.clamp(-1, 1);
        let Some(to) = usize::try_from(at).ok().and_then(|i| all.get(i)) else { return Ok(Ok(())) }; // there is none on that side
        let last = tip(&t, *to)?;
        self.shows(&t, id, last, None)?;
        t.commit()?;
        drop(c);
        self.write_changed(&[format!("chats/{id}")])?;
        Ok(Ok(()))
    }
    /// Its name, its pin, what is on in it, and how it answers (null: as Chat's settings say). A name of yours stays: Northstar only names a chat that still has its first words (`rough`).
    pub fn set_talk(&self, id: &str, a: &Map<String, Value>, own: bool) -> Told<()> {
        let mut c = self.db()?;
        let t = c.transaction()?;
        let Some(mut h) = here(&t, id)? else { return Ok(Err(NO_CHAT)) };
        if let Some(name) = a.get("title").and_then(Value::as_str) {
            if !own && h.head.get("title") != h.more.get("rough") { return Ok(Ok(())); }
            let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect();
            if name.is_empty() { return no(400, "empty", "A chat name is required."); }
            // A device that still has an older name must not bring it back (chats.rs: `put`).
            let was = h.head.insert("title".into(), name.as_str().into()).unwrap_or_default();
            if let Some(l) = h.more.entry("was").or_insert_with(|| json!([])).as_array_mut() { l.retain(|t| *t != was && *t != name); l.push(was); if l.len() > 20 { l.remove(0); } }
            if own { h.more.shift_remove("rough"); h.more.insert("named".into(), true.into()); }
        }
        if let Some(v) = a.get("web") { keep_web(&mut h.more, self.offline.load(Relaxed), json::yes(Some(v)), !a.contains_key("sent")); }
        for k in ["pinned", "think"] { if let Some(v) = a.get(k) { h.more.insert(k.into(), json::yes(Some(v)).into()); } }
        if let Some(v) = a.get("persona") { h.more.insert("persona".into(), json::text(Some(v)).trim().chars().take(8000).collect::<String>().into()); }
        if let Some(v) = a.get("creativity") { h.more.insert("creativity".into(), match json::number(Some(v)) { Some(n) => n.clamp(0.0, 2.0).into(), None if v.is_null() => Value::Null, None => return no(400, "bad", "Temperature must be a number.") }); }
        t.execute("UPDATE chats SET head = ?2, more = ?3 WHERE n = ?1", (h.n, json::write(&h.head.into()), json::write(&h.more.into())))?;
        self.behind(&t, &format!("chats/{id}"))?;
        t.commit()?;
        drop(c);
        self.write_changed(&[format!("chats/{id}")])?;
        Ok(Ok(()))
    }
    /// What stands in the box of this chat and was not sent yet ("": the one that has not begun). It is no change of the chat: nobody else
    /// hears of it, and the old files don't get it. A private chat's stays in its page.
    pub fn set_draft(&self, id: &str, a: &Map<String, Value>) -> Told<()> {
        let text: String = json::text(a.get("text")).chars().take(1_000_000).collect();
        let files: Vec<Value> = a.get("files").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_object).filter(|f| json::text(f.get("id")).starts_with("f_")).take(50).map(|f| f.iter().filter(|(k, _)| matches!(k.as_str(), "kind" | "name" | "id" | "pages" | "parts")).map(|(k, v)| (k.clone(), v.clone())).collect::<Map<_, _>>().into()).collect();
        let d = if text.is_empty() && files.is_empty() { Value::Null } else { json!({ "text": text, "files": files }) };
        let c = self.db()?;
        if id.is_empty() { super::settings::set(&c, "chat", "draft", &d)?; return Ok(Ok(())); }
        let Some(mut h) = here(&c, id)? else { return Ok(Err(NO_CHAT)) };
        if d.is_null() { h.more.shift_remove("draft"); } else { h.more.insert("draft".into(), d); }
        c.execute("UPDATE chats SET more = ?2 WHERE n = ?1", (h.n, json::write(&h.more.into())))?;
        Ok(Ok(()))
    }
    pub fn draft(&self, id: &str) -> Res<Option<Value>> {
        let c = self.db()?;
        Ok(if id.is_empty() { super::settings::get(&c, "chat", "draft")? } else { here(&c, id)?.and_then(|h| h.more.get("draft").cloned()) }.filter(|d| !d.is_null()))
    }
    /// (its head, what else is known of it)
    #[allow(clippy::type_complexity)]
    pub fn talk_head(&self, id: &str) -> Res<Option<(Map<String, Value>, Map<String, Value>)>> { Ok(here(&*self.db()?, id)?.map(|h| (h.head, h.more))) }
    /// At a start. What was being written when the program ended keeps its text and says so; when nobody had seen anything of it, it simply
    /// begins anew. The chats in which an answer is due.
    pub fn pick_up_answers(&self, cut: &Value) -> Res<Vec<String>> {
        let mut c = self.db()?;
        let t = c.transaction()?;
        let l = t.prepare("SELECT m.n, c.id FROM messages m JOIN chats c ON c.n = m.chat WHERE m.state = 'writing'")?.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?.collect::<Result<Vec<_>, _>>()?;
        for (n, id) in l {
            let Some(mut r) = row(&t, n)? else { continue };
            let began = ["text", "reasoning"].iter().any(|k| !json::text(r.body.get(*k)).is_empty());
            if began { r.body.insert("cut".into(), cut.clone()); }
            t.execute("UPDATE messages SET state = ?2, body = ?3 WHERE n = ?1", (n, (!began).then_some("waiting"), json::write(&r.body.into())))?;
            self.behind(&t, &format!("chats/{id}"))?;
        }
        let due = due(&t)?;
        t.commit()?;
        Ok(due)
    }
    /// The chats in which an answer waits.
    pub fn due(&self) -> Res<Vec<String>> { due(&*self.db()?) }

    /// Words that stand in a chat's messages or its title, the best first. « and » mark them.
    pub fn find(&self, asked: &str) -> Res<Vec<Value>> {
        let terms: Vec<String> = asked.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).take(12).map(str::to_lowercase).collect();
        let Some(last) = terms.last() else { return Ok(Vec::new()) };
        let q = terms.iter().map(|w| format!("\"{w}\"{}", if std::ptr::eq(w, last) { "*" } else { "" })).collect::<Vec<_>>().join(" ");
        let c = self.db()?;
        let mut out: Vec<Value> = Vec::new();
        let mut s = c.prepare_cached("SELECT id, head FROM chats c WHERE owner = ?1 AND NOT EXISTS(SELECT 1 FROM deleted WHERE kind = 'chats' AND item = c.n) ORDER BY updated DESC")?;
        for r in s.query_map([ME], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (id, head) = r?;
            let head = object(&head);
            let title = json::text(head.get("title"));
            let low = title.to_lowercase();
            if terms.iter().all(|w| low.contains(w.as_str())) { out.push(json!({ "chat": id, "title": title, "n": null, "role": "title", "bit": bit(title, &terms) })); if out.len() >= 10 { break; } }
        }
        let mut s = c.prepare_cached("SELECT c.id, c.head, m.n, m.role, json_extract(m.body, '$.text') FROM words w JOIN messages m ON m.n = w.rowid JOIN chats c ON c.n = m.chat WHERE words MATCH ?1 AND c.owner = ?2 AND NOT EXISTS(SELECT 1 FROM deleted WHERE kind = 'chats' AND item = c.n) ORDER BY w.rank LIMIT 200")?;
        let mut per: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        for r in s.query_map((&q, ME), |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, Option<String>>(3)?, r.get_ref(4)?.as_bytes().map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default())))? {
            let (id, head, n, role, text) = r?;
            let of = per.entry(id.clone()).or_default();
            *of += 1;
            if *of > 3 { continue; }
            out.push(json!({ "chat": id, "title": json::text(object(&head).get("title")), "n": n, "role": role, "bit": bit(unescaped(&text), &terms) }));
            if out.len() >= 40 { break; }
        }
        Ok(out)
    }

    /// Bytes as a file of the store, named after what is in them.
    pub fn keep_bytes(&self, b: &[u8]) -> Res<String> {
        let file = self.key.name(&crate::sha256_hex(b))?;
        self.keep_as(&file, b)?;
        Ok(file)
    }
    /// A data: address as a file of the store. None: it is none.
    fn keep_address(&self, s: &str) -> Res<Option<(String, String)>> {
        let Some((kind, b)) = s.strip_prefix("data:").and_then(|s| s.split_once(";base64,")).filter(|(k, _)| k.len() < 200) else { return Ok(None) };
        let Ok(raw) = B64.decode(b) else { return Ok(None) };
        Ok(Some((self.keep_bytes(&raw)?, kind.to_string())))
    }
    /// A file that the page has read: its text, pictures of pages without any, and the file itself. It waits a day for the message that takes it.
    pub fn keep_file(&self, a: &Map<String, Value>) -> Told<(String, Map<String, Value>)> {
        let kind = json::text(a.get("kind"));
        if !matches!(kind, "pdf" | "word" | "text" | "video" | "audio") { return no(400, "kind", "This file type is not supported."); }
        let name: String = json::text(a.get("name")).chars().filter(|c| !c.is_control()).take(200).collect();
        let pages: Vec<&str> = a.get("pages").and_then(Value::as_array).into_iter().flatten().map(|p| p.as_str().unwrap_or_default()).collect();
        let mut o = Map::new();
        o.insert("kind".into(), kind.into());
        o.insert("name".into(), if name.is_empty() { "file".into() } else { name.as_str().into() });
        o.insert("bytes".into(), (json::number(a.get("bytes")).unwrap_or_default() as i64).into());
        // Pages are kept apart by a form feed, as in a printed text.
        let text = pages.iter().map(|p| p.replace(['\u{c}', '\0'], " ")).collect::<Vec<_>>().join("\u{c}");
        if !pages.is_empty() {
            o.insert("pages".into(), pages.len().into());
            o.insert("chars".into(), text.chars().count().into());
            o.insert("text".into(), if text.is_empty() { String::new() } else { format!("{TEXT}{}", self.keep_bytes(text.as_bytes())?) }.into());
        }
        let mut scans = Map::new();
        for (page, v) in a.get("scans").and_then(Value::as_object).into_iter().flatten() { if let (Ok(n), Some((f, kind))) = (page.parse::<usize>(), self.keep_address(json::text(Some(v)))?) { scans.insert(n.to_string(), format!("{KEEP}{f}.{}", end_of(&kind)).into()); } }
        if !scans.is_empty() { o.insert("scans".into(), scans.into()); }
        let mut frames = Vec::new();
        for v in a.get("frames").and_then(Value::as_array).into_iter().flatten() { if let Some((f, kind)) = self.keep_address(json::text(Some(v)))? { frames.push(Value::String(format!("{MARK}{f}:data:{kind};base64,"))); } }
        if kind == "video" { if frames.is_empty() { return no(400, "empty", "No frames could be extracted from this video."); } o.insert("frames".into(), frames.into()); for k in ["times", "dur"] { if let Some(v) = a.get(k) { o.insert(k.into(), v.clone()); } } }
        for k in ["sound", "original"] { if let Some((f, kind)) = self.keep_address(json::text(a.get(k)))? { o.insert(k.into(), format!("{KEEP}{f}.{}", end_of(&kind)).into()); } }
        if let Some(v) = a.get("secs") { o.insert("secs".into(), v.clone()); }
        if kind == "audio" && !o.contains_key("sound") { return no(400, "empty", "This file contains no audio."); }
        if matches!(kind, "pdf" | "word" | "text") && text.trim_matches(['\u{c}', ' ', '\n']).is_empty() && !o.contains_key("scans") { return no(400, "empty", "This file contains no text."); }
        let mut raw = [0u8; 8];
        getrandom::fill(&mut raw).map_err(|e| Fault(e.to_string()))?;
        let id = format!("f_{}", raw.iter().map(|b| format!("{b:02x}")).collect::<String>());
        self.db()?.execute("INSERT INTO files(owner, id, made, body) VALUES(?1, ?2, ?3, ?4)", (ME, &id, now(), json::write(&o.clone().into())))?;
        Ok(Ok((id, o)))
    }
    pub fn prune_files(&self) -> Res<()> { self.db()?.execute("DELETE FROM files WHERE made < ?1", [now() - 86_400_000])?; Ok(()) }
    /// The text behind a mark, or the text itself. None: its file is gone.
    pub fn text_of(&self, s: &str) -> Res<Option<String>> { match s.strip_prefix(TEXT) { Some(_) => Ok(match file_of(s) { Some(f) => self.bytes_of(&f)?.map(|b| String::from_utf8_lossy(&b).into_owned()), None => None }), None => Ok(Some(unescaped(s).to_string())) } }
    /// A file of a message, to look at where it stands: its text page by page, the pictures of a video, a recording.
    pub fn look(&self, id: &str, n: i64, i: usize) -> Res<Option<Value>> {
        let f = { let c = self.db()?; let Some(h) = here(&c, id)? else { return Ok(None) }; row_of(&c, h.n, n)?.and_then(|r| r.body.get("files")?.get(i)?.as_object().cloned()) };
        let Some(f) = f else { return Ok(None) };
        let text = self.text_of(json::text(f.get("text")))?.unwrap_or_default();
        let part: String = text.chars().take(LOOK).collect();
        let pages: Vec<&str> = if text.is_empty() { Vec::new() } else { part.split('\u{c}').collect() };
        let at = |v: &Value| file_of(json::text(Some(v))).map(address);
        Ok(Some(json!({ "pages": pages, "more": part.len() < text.len(), "pictures": f.get("frames").and_then(Value::as_array).into_iter().flatten().filter_map(at).collect::<Vec<_>>(), "times": f.get("times"), "sound": f.get("sound").and_then(at) })))
    }
    /// What a mark stands for as a data: address, for the model.
    pub fn picture_of(&self, s: &str) -> Res<Option<String>> {
        let Some(f) = file_of(s) else { return Ok(s.starts_with("data:").then(|| s.to_string())) };
        let kind = match f.rsplit_once('.').map_or("", |e| e.1) { "png" => "image/png", "webp" => "image/webp", "gif" => "image/gif", "wav" => "audio/wav", _ => "image/jpeg" };
        Ok(self.bytes_of(&f)?.map(|b| format!("data:{kind};base64,{}", B64.encode(b))))
    }
}
/// About a line around the first of the words, with each of them marked.
fn bit(text: &str, terms: &[String]) -> String {
    let l: Vec<char> = text.split_whitespace().collect::<Vec<_>>().join(" ").replace('«', "‹").replace('»', "›").chars().collect();
    let low: Vec<char> = l.iter().map(|c| c.to_lowercase().next().unwrap_or(*c)).collect();
    let hit = |i: usize| (i == 0 || !low.get(i - 1).is_some_and(|c| c.is_alphanumeric())).then(|| terms.iter().filter(|w| low.get(i..).is_some_and(|r| { let mut n = 0; w.chars().all(|c| { let is = r.get(n) == Some(&c); n += 1; is }) })).map(|w| w.chars().count()).max()).flatten();
    let first = (0..l.len()).find(|i| hit(*i).is_some()).unwrap_or(0);
    let from = first.saturating_sub(36);
    let to = (from + 120).min(l.len());
    let (mut out, mut i) = (String::from(if from > 0 { "…" } else { "" }), from);
    while i < to { match hit(i) { Some(n) => { out.push('«'); out.extend(l.get(i..i + n).unwrap_or_default()); out.push('»'); i += n; } None => { out.extend(l.get(i)); i += 1; } } }
    if to < l.len() { out.push('…'); }
    out
}
