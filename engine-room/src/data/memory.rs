//! Memory notes, shared by Chat and Code: what they look like. A note keeps every field it came with.
use super::{Data, ME, Res, json};
use rusqlite::Connection;
use serde_json::{Map, Value, json};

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
impl Data {
    pub fn notes(&self) -> Res<Vec<Value>> { Ok(notes(&*self.db()?)?.into_iter().map(|n| n.1).collect()) }
}
