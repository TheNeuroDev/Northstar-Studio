//! Memory notes, shared by Chat and Code: what they look like. A note keeps every field it came with.
use super::{Data, Fault, ME, Res, gallery::mark_deleted, json, now, settings};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{Map, Value, json};

const MOST: usize = 200;
const LONGEST: usize = 1000;
const TOPICS: [&str; 3] = ["about", "prefs", "projects"];
pub fn topic(v: Option<&Value>) -> String { let t = json::text(v).to_lowercase(); if TOPICS.contains(&t.as_str()) { t } else { "other".into() } }
/// The five fields that the page knows, in their order, then whatever else is in there. None: not a note.
pub fn note(v: &Value) -> Option<Value> {
    let o = v.as_object()?;
    let (id, text) = (json::text(o.get("id")), json::text(o.get("text")));
    if id.is_empty() || text.is_empty() { return None; }
    let mut n = Map::new();
    n.insert("id".into(), id.into());
    n.insert("text".into(), text.into());
    n.insert("at".into(), json!(json::number(o.get("at")).unwrap_or_default() as i64));
    n.insert("from".into(), json::text(o.get("from")).into());
    n.insert("topic".into(), topic(o.get("topic")).into());
    for (k, v) in o { if !n.contains_key(k) { n.insert(k.clone(), v.clone()); } }
    Some(Value::Object(n))
}
pub fn put_note(t: &Connection, n: &Value) -> Res<()> {
    let row: i64 = t.query_row("INSERT INTO memory(owner, id, body) VALUES(?1, ?2, ?3) ON CONFLICT(owner, id) DO UPDATE SET body = excluded.body RETURNING n", (ME, json::text(n.get("id")), json::write(n)), |r| r.get(0))?;
    t.execute("DELETE FROM deleted WHERE kind = 'memory' AND item = ?1", [row])?;
    Ok(())
}
/// (row, note), oldest first. Deleted ones are left out.
pub fn notes(c: &Connection) -> Res<Vec<(i64, Value)>> {
    let mut q = c.prepare_cached("SELECT n, body FROM memory m WHERE owner = ?1 AND NOT EXISTS(SELECT 1 FROM deleted WHERE kind = 'memory' AND item = m.n) ORDER BY n")?;
    let l = q.query_map([ME], |r| Ok((r.get(0)?, r.get::<_, String>(1)?)))?.collect::<Result<Vec<_>, _>>()?;
    Ok(l.into_iter().filter_map(|(n, b)| Some((n, json::read(b.as_bytes())?.0))).collect())
}
pub fn new_id() -> Res<String> {
    let mut raw = [0u8; 6];
    getrandom::fill(&mut raw).map_err(|e| Fault(e.to_string()))?;
    Ok(format!("m_{}", raw.iter().map(|b| format!("{b:02x}")).collect::<String>()))
}
/// Refused, with the reason for the person.
pub struct No(pub u16, pub &'static str);
fn no<T>(code: u16, why: &'static str) -> Res<Result<T, No>> { Ok(Err(No(code, why))) }
/// One line, single spaces.
fn tidy(v: Option<&Value>) -> String { json::text(v).split_whitespace().collect::<Vec<_>>().join(" ") }
fn long(t: &str) -> bool { t.encode_utf16().count() > LONGEST }
fn switch(c: &Connection, name: &str) -> Res<bool> { Ok(settings::get(c, "memory", name)?.is_none_or(|v| json::yes(Some(&v)))) }
fn is_id(id: &str) -> bool { id.strip_prefix("m_").is_some_and(|r| r.len() == 12 && r.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))) }
pub fn all(c: &Connection) -> Res<Value> { Ok(json!({ "enabled": switch(c, "enabled")?, "auto": switch(c, "auto")?, "items": notes(c)?.into_iter().map(|n| n.1).collect::<Vec<_>>() })) }

impl Data {
    pub fn notes(&self) -> Res<Vec<Value>> { Ok(notes(&*self.db()?)?.into_iter().map(|n| n.1).collect()) }
    pub fn memory(&self) -> Res<Value> { all(&*self.db()?) }
    /// May the models save notes by themselves?
    pub fn saves_by_itself(&self) -> Res<bool> { let c = self.db()?; Ok(switch(&c, "enabled")? && switch(&c, "auto")?) }
    /// add, edit, restore, delete, enabled, auto: what today's page and Code's agent send. The answer is the whole memory, and `item`
    /// for the note that was meant. The first look and the change are one step, so two devices never undo each other.
    pub fn change_memory(&self, what: &str, ask: &Value, agent: bool) -> Res<Result<Value, No>> {
        let mut c = self.db()?;
        let t = c.transaction()?;
        let have = notes(&t)?;
        let mut item = None;
        match what {
            "add" => {
                let text = tidy(ask.get("text"));
                if text.is_empty() { return no(400, "Nothing to remember."); }
                if long(&text) { return no(400, "A memory can be at most 1000 characters."); }
                if let Some((_, n)) = have.iter().find(|(_, n)| json::text(n.get("text")).to_uppercase() == text.to_uppercase()) {
                    // Typed or kept by you now: it is yours, and no longer only the model's own.
                    let (mut n, row) = (n.clone(), have.iter().find(|(_, h)| h == n).map(|h| h.0));
                    if !agent && json::text(ask.get("from")) == "you" && n.get("from").is_some_and(|f| f == "auto") && let Some(o) = n.as_object_mut() { o.insert("from".into(), "you".into()); t.execute("UPDATE memory SET body = ?2 WHERE n = ?1", (row, json::write(&n)))?; }
                    item = Some(n);
                }
                else {
                    if have.len() >= MOST { return no(400, "Memory is full (200 notes). Delete some first."); }
                    let from: String = if agent { "code".into() } else { json::text(ask.get("from")).chars().filter(char::is_ascii_alphabetic).collect() };
                    // The agent's tool marks its notes; without an account of its own the agent runs as you, and this is the switch's check.
                    if from == "code" && !(switch(&t, "enabled")? && switch(&t, "auto")?) { return no(403, "Saving memories automatically is off."); }
                    let n = json!({ "id": new_id()?, "text": text, "at": now(), "from": from, "topic": topic(ask.get("topic")) });
                    put_note(&t, &n)?;
                    item = Some(n);
                }
            }
            "edit" => {
                let Some((row, mut n)) = have.into_iter().find(|(_, n)| n.get("id").is_some_and(|i| ask.get("id") == Some(i))) else { return no(404, "That note is gone (deleted somewhere else?).") };
                if ask.get("text").is_some() {
                    let text = tidy(ask.get("text"));
                    if text.is_empty() { return no(400, "A note needs some text. To remove it, delete it."); }
                    if long(&text) { return no(400, "A memory can be at most 1000 characters."); }
                    if let Some(o) = n.as_object_mut() { o.insert("text".into(), text.into()); if !agent && o.get("from").is_some_and(|f| f == "auto") { o.insert("from".into(), "you".into()); } }
                }
                if ask.get("topic").is_some() {
                    let want = json::text(ask.get("topic")).to_lowercase();
                    if want != "other" && !TOPICS.contains(&want.as_str()) { return no(400, "Topic must be about, prefs, projects or other."); }
                    if let Some(o) = n.as_object_mut() { o.insert("topic".into(), want.into()); }
                }
                t.execute("UPDATE memory SET body = ?2 WHERE n = ?1", (row, json::write(&n)))?;
                item = Some(n);
            }
            "restore" => {
                let mut left = MOST.saturating_sub(have.len());
                for i in ask.get("items").and_then(Value::as_array).into_iter().flatten() {
                    let Some(mut n) = note(i) else { continue };
                    let (id, text) = (json::text(n.get("id")).to_string(), tidy(n.get("text")));
                    if left == 0 { break; }
                    if !is_id(&id) || text.is_empty() || long(&text) || have.iter().any(|(_, h)| h.get("id") == n.get("id")) { continue; }
                    // Still in Recently deleted: that very note comes back, to its old place.
                    if t.query_row("SELECT 1 FROM memory WHERE owner = ?1 AND id = ?2", (ME, &id), |_| Ok(())).optional()?.is_some() { t.execute("DELETE FROM deleted WHERE kind = 'memory' AND item = (SELECT n FROM memory WHERE owner = ?1 AND id = ?2)", (ME, &id))?; }
                    else { if let Some(o) = n.as_object_mut() { o.insert("text".into(), text.into()); } put_note(&t, &n)?; }
                    left -= 1;
                }
            }
            "delete" => for id in ask.get("ids").and_then(Value::as_array).into_iter().flatten() { for (row, _) in have.iter().filter(|(_, n)| n.get("id") == Some(id)) { mark_deleted(&t, "memory", *row, now(), &json!({}))?; } },
            "enabled" | "auto" => settings::set(&t, "memory", what, &Value::Bool(json::yes(ask.get("on"))))?,
            _ => return no(404, "not found"),
        }
        let mut o = all(&t)?;
        if let (Some(i), Some(o)) = (item, o.as_object_mut()) { o.insert("item".into(), i); }
        self.behind(&t, "memory.json")?;
        t.commit()?;
        drop(c);
        self.write_changed(&["memory.json".into()])?;
        Ok(Ok(o))
    }
}
