//! What is being downloaded, on disk before the answer goes out: one row for one thing that a person pressed Download for, with all its
//! files. So a restart goes on where it was, and the space, the progress and a failure are about the whole thing.
use super::{Data, Fault, HERE, ME, Res, json, now};
use rusqlite::{Connection, OptionalExtension, Row};
use serde_json::{Map, Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State { Waiting, Looking, Getting, Checking, Finishing, Done, Paused, Failed, Stopped, /// A word that this program doesn't know: a newer Northstar wrote it. Everything about it stays as it is.
    Newer }
impl State {
    pub const ALL: [(State, &str); 9] = [(State::Waiting, "waiting"), (State::Looking, "looking"), (State::Getting, "getting"), (State::Checking, "checking"), (State::Finishing, "finishing"), (State::Done, "done"), (State::Paused, "paused"), (State::Failed, "failed"), (State::Stopped, "stopped")];
    pub fn word(self) -> &'static str { State::ALL.iter().find(|(s, _)| *s == self).map_or("", |(_, w)| w) }
    fn of(word: &str) -> Option<State> { State::ALL.iter().find(|(_, w)| *w == word).map(|(s, _)| *s) }
    /// Somebody works on it, or will without being asked again.
    pub fn open(self) -> bool { matches!(self, State::Waiting | State::Looking | State::Getting | State::Checking | State::Finishing) }
    /// What is here of it is kept for later.
    pub fn kept(self) -> bool { self.open() || matches!(self, State::Paused | State::Failed) }
}
/// One file. `kind` and `rel` say where it goes (models\files.rs), never a whole path: the folder can move.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub url: String, pub kind: String, pub rel: String,
    pub bytes: Option<u64>, /// SHA-256, when its source publishes one.
    pub sha: String, /// What the site calls this version of the file, when there is no SHA-256.
    pub tag: String, /// Whose it is, as its site calls it ("maker/name", the original's first): it is kept in the mark beside the file.
    pub from: String,
    /// So much is safely on the disk.
    pub have: u64, /// It is all there and was checked.
    pub whole: bool, /// It was here before this download, or somebody else brought it: Stop leaves it.
    pub not_mine: bool, /// It was fetched a second time already.
    pub again: bool,
}
impl Part {
    fn write(&self) -> Value { json!({ "url": self.url, "kind": self.kind, "rel": self.rel, "bytes": self.bytes, "sha": self.sha, "tag": self.tag, "from": self.from, "have": self.have, "whole": self.whole, "not_mine": self.not_mine, "again": self.again }) }
    fn read(v: &Value) -> Part {
        let t = |k: &str| json::text(v.get(k)).to_string();
        let n = |k: &str| v.get(k).and_then(Value::as_u64);
        let b = |k: &str| v.get(k) == Some(&Value::Bool(true));
        Part { url: t("url"), kind: t("kind"), rel: t("rel"), bytes: n("bytes"), sha: t("sha"), tag: t("tag"), from: t("from"), have: n("have").unwrap_or(0), whole: b("whole"), not_mine: b("not_mine"), again: b("again") }
    }
    /// What still has to come.
    pub fn missing(&self) -> u64 { if self.whole { 0 } else { self.bytes.unwrap_or(0).saturating_sub(self.have) } }
}
#[derive(Clone, Debug)]
pub struct Download {
    pub n: i64, pub id: String, pub state: State, pub asked: i64, pub changed: i64,
    pub name: String, pub feature: String, pub parts: Vec<Part>,
    /// What to do once all of it is there (models\config.rs).
    pub then: Value,
    pub code: String, pub why: String,
}
impl Download {
    fn body(&self) -> String { json::write(&json!({ "name": self.name, "feature": self.feature, "parts": self.parts.iter().map(Part::write).collect::<Vec<_>>(), "then": self.then, "code": self.code, "why": self.why })) }
    pub fn used_by(&self) -> Vec<String> { self.then.get("roles").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect() }
    /// None as long as one file's size is not known.
    pub fn bytes(&self) -> Option<u64> { self.parts.iter().map(|p| p.bytes).sum() }
}
const FIELDS: &str = "n, id, state, asked, changed, body";
fn read(r: &Row) -> rusqlite::Result<Download> {
    let b = match json::read(r.get::<_, String>(5)?.as_bytes()).map(|v| v.0) { Some(Value::Object(o)) => o, _ => Map::new() };
    let t = |k: &str| json::text(b.get(k)).to_string();
    // A word that is not known comes from a newer Northstar: it is left as it is.
    Ok(Download { n: r.get(0)?, id: r.get(1)?, state: State::of(&r.get::<_, String>(2)?).unwrap_or(State::Newer), asked: r.get(3)?, changed: r.get(4)?, name: t("name"), feature: t("feature"), parts: b.get("parts").and_then(Value::as_array).into_iter().flatten().map(Part::read).collect(), then: b.get("then").cloned().unwrap_or_default(), code: t("code"), why: t("why") })
}
fn one(c: &Connection, id: &str) -> Res<Option<Download>> { Ok(c.query_row(&format!("SELECT {FIELDS} FROM downloads WHERE owner = ?1 AND id = ?2"), (ME, id), read).optional()?) }
pub fn good_id(id: &str) -> bool { id.strip_prefix("d_").is_some_and(|r| (8..=40).contains(&r.len()) && r.bytes().all(|b| b.is_ascii_alphanumeric())) }

impl Data {
    pub fn add_download(&self, id: &str, name: &str, feature: &str, parts: Vec<Part>, then: Value) -> Res<Download> {
        let d = Download { n: 0, id: id.into(), state: State::Waiting, asked: now(), changed: now(), name: name.into(), feature: feature.into(), parts, then, code: String::new(), why: String::new() };
        let c = self.db()?;
        c.execute("INSERT INTO downloads(owner, device, id, state, asked, changed, body) VALUES(?1, ?2, ?3, 'waiting', ?4, ?4, ?5)", (ME, HERE, id, d.asked, d.body()))?;
        Ok(Download { n: c.last_insert_rowid(), ..d })
    }
    pub fn download(&self, id: &str) -> Res<Option<Download>> { one(&*self.db()?, id) }
    /// All of them, in the order they were asked for.
    pub fn downloads(&self) -> Res<Vec<Download>> {
        let c = self.db()?;
        let mut q = c.prepare_cached(&format!("SELECT {FIELDS} FROM downloads WHERE owner = ?1 ORDER BY n"))?;
        Ok(q.query_map([ME], read)?.collect::<Result<_, _>>()?)
    }
    /// Changes one if `f` says so (true). What it is afterwards; None: it is not there.
    pub fn change_download(&self, id: &str, f: impl FnOnce(&mut Download) -> bool) -> Res<Option<Download>> {
        let mut c = self.db()?;
        let t = c.transaction()?;
        let Some(mut d) = one(&t, id)? else { return Ok(None) };
        if d.state != State::Newer && f(&mut d) {
            d.changed = now();
            if t.execute("UPDATE downloads SET state = ?2, changed = ?3, body = ?4 WHERE n = ?1", (d.n, d.state.word(), d.changed, d.body()))? != 1 { return Err(Fault(format!("download {id} is not in the store any more"))); }
        }
        t.commit()?;
        Ok(Some(d))
    }
    /// Takes ended ones off the list (one, or all that are done or stopped). What is still kept for later stays.
    pub fn clear_downloads(&self, id: Option<&str>) -> Res<usize> {
        let c = self.db()?;
        Ok(match id {
            Some(id) => c.execute("DELETE FROM downloads WHERE owner = ?1 AND id = ?2 AND state IN ('done', 'stopped')", (ME, id))?,
            None => c.execute("DELETE FROM downloads WHERE owner = ?1 AND state IN ('done', 'stopped')", [ME])?,
        })
    }
    /// At a start: what was under way waits for its turn again.
    pub fn pick_up_downloads(&self) -> Res<()> { self.db()?.execute("UPDATE downloads SET state = 'waiting' WHERE owner = ?1 AND state IN ('looking', 'getting', 'checking', 'finishing')", [ME])?; Ok(()) }
    /// What ended a week ago is forgotten.
    pub fn prune_downloads(&self) -> Res<()> { self.db()?.execute("DELETE FROM downloads WHERE state IN ('done', 'stopped') AND changed < ?1", [now() - 7 * super::DAY])?; Ok(()) }
}
