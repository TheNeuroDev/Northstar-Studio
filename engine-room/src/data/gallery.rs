//! The gallery's list. The pictures, videos and songs stay where they are: a row says which device has the file, in which folder.
use super::{Data, HERE, ME, Res, json};
use rusqlite::Connection;
use serde_json::Value;

pub const PLACE: &str = "studio";
pub struct Row { pub n: i64, pub id: String, pub hash: String, pub gone: bool }
pub fn hash(v: &Value) -> String { crate::sha256_hex(json::write(v).as_bytes()) }
pub fn id(v: &Value) -> String { v.get("id").map(|i| i.as_str().map_or_else(|| i.to_string(), str::to_string)).unwrap_or_default() }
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
impl Data {
    /// Every entry as it was written, newest first.
    pub fn gallery(&self) -> Res<Vec<String>> {
        let c = self.db()?;
        let mut q = c.prepare_cached("SELECT body FROM gallery g WHERE owner = ?1 AND NOT EXISTS(SELECT 1 FROM deleted WHERE kind = 'gallery' AND item = g.n) ORDER BY n DESC")?;
        Ok(q.query_map([ME], |r| r.get(0))?.collect::<Result<_, _>>()?)
    }
}
