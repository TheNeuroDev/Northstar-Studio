//! The waiting list: every picture, video, song, upscale and piece of speech that was asked for. It is written down before the
//! answer goes out and at every change, so a restart loses none of it and makes none of it twice.
use super::{Data, Fault, HERE, ME, Res, gallery, json, now};
use crate::engines::Need;
use rusqlite::{Connection, OptionalExtension, Row};
use serde_json::{Map, Value, json};

/// How often a job may be cut off by the end of the program (a crash, a power cut) before it counts as the cause.
const TRIES: i64 = 3;
const DAY: i64 = 86_400_000;
pub const TOO_OFTEN: &str = "Northstar or your computer stopped three times while this was being made or its model was loading, so it is not tried again.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State { Waiting, Loading, Running, Saving, Done, Failed, Stopped }
impl State {
    const ALL: [(State, &str); 7] = [(State::Waiting, "waiting"), (State::Loading, "loading"), (State::Running, "running"), (State::Saving, "saving"), (State::Done, "done"), (State::Failed, "failed"), (State::Stopped, "stopped")];
    pub fn word(self) -> &'static str { State::ALL.iter().find(|(s, _)| *s == self).map_or("", |(_, w)| w) }
    fn of(word: &str) -> Option<State> { State::ALL.iter().find(|(_, w)| *w == word).map(|(s, _)| *s) }
    /// Still to be made.
    pub fn open(self) -> bool { matches!(self, State::Waiting | State::Loading | State::Running | State::Saving) }
}
/// One job without what was asked for: that can hold whole pictures, and is only read when the job starts (`job_ask`).
#[derive(Clone, Debug, PartialEq)]
pub struct Job { pub n: i64, pub id: String, pub kind: String, pub state: State, pub place: f64, pub asked: i64, pub changed: i64, pub body: Map<String, Value> }
impl Job {
    pub fn need(&self) -> Option<Need> { Need::read(self.body.get("need")?) }
    pub fn tries(&self) -> i64 { self.body.get("tries").and_then(Value::as_i64).unwrap_or(0) }
    pub fn text(&self, name: &str) -> &str { json::text(self.body.get(name)) }
    /// The gallery entries it made.
    pub fn made(&self) -> Vec<String> { self.body.get("made").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect() }
}
const FIELDS: &str = "n, id, kind, state, place, asked, changed, body";
fn job(r: &Row) -> rusqlite::Result<Job> {
    let body = json::read(r.get::<_, String>(7)?.as_bytes()).map(|v| v.0);
    // A word that is not known comes from a newer Northstar: it is no job of this one's, and is left as it is.
    Ok(Job { n: r.get(0)?, id: r.get(1)?, kind: r.get(2)?, state: State::of(&r.get::<_, String>(3)?).unwrap_or(State::Stopped), place: r.get(4)?, asked: r.get(5)?, changed: r.get(6)?, body: match body { Some(Value::Object(o)) => o, _ => Map::new() } })
}
/// j_ and 8 to 40 letters or digits: the page makes it, so that an ask that is sent twice is one job.
pub fn good_id(id: &str) -> bool { id.strip_prefix("j_").is_some_and(|r| (8..=40).contains(&r.len()) && r.bytes().all(|b| b.is_ascii_alphanumeric())) }

fn write(c: &Connection, j: &Job) -> Res<()> {
    let n = c.execute("UPDATE jobs SET state = ?2, place = ?3, changed = ?4, body = ?5 WHERE n = ?1", (j.n, j.state.word(), j.place, now(), json::write(&Value::Object(j.body.clone()))))?;
    if n == 1 { Ok(()) } else { Err(Fault(format!("job {} is not in the store any more", j.id))) }
}
fn one(c: &Connection, id: &str) -> Res<Option<Job>> { Ok(c.query_row(&format!("SELECT {FIELDS} FROM jobs WHERE owner = ?1 AND id = ?2"), (ME, id), job).optional()?) }

impl Data {
    /// Puts a job at the end of the line. The same id again: the job that is there already, unchanged.
    pub fn add_job(&self, id: &str, kind: &str, need: &Need, more: Map<String, Value>, ask: &Value) -> Res<Job> {
        if !good_id(id) { return Err(Fault("that is no name for a job".into())); }
        let mut c = self.db()?;
        let t = c.transaction()?;
        if let Some(j) = one(&t, id)? { return Ok(j); }
        let mut body = more;
        body.insert("need".into(), need.write());
        t.execute("INSERT INTO jobs(owner, device, id, kind, state, asked, changed, body, place, ask) VALUES(?1, ?2, ?3, ?4, 'waiting', ?5, ?5, ?6, (SELECT coalesce(max(place), 0) + 1 FROM jobs), ?7)", (ME, HERE, id, kind, now(), json::write(&Value::Object(body)), json::write(ask)))?;
        let j = one(&t, id)?.ok_or_else(|| Fault("a new job is not in the store".into()))?;
        t.commit()?;
        Ok(j)
    }
    pub fn job(&self, id: &str) -> Res<Option<Job>> { one(&*self.db()?, id) }
    /// None: what is written there can't be read any more. An error is the store's, and says nothing about the job.
    pub fn job_ask(&self, id: &str) -> Res<Option<Value>> {
        let t: Option<String> = self.db()?.query_row("SELECT ask FROM jobs WHERE owner = ?1 AND id = ?2", (ME, id), |r| r.get(0)).optional()?;
        Ok(t.and_then(|t| json::read(t.as_bytes())).map(|v| v.0))
    }
    /// What is still to be made, the next one first.
    pub fn line(&self) -> Res<Vec<Job>> {
        let c = self.db()?;
        let mut q = c.prepare_cached(&format!("SELECT {FIELDS} FROM jobs WHERE owner = ?1 AND state IN ('waiting', 'loading', 'running', 'saving') ORDER BY place, n"))?;
        Ok(q.query_map([ME], job)?.collect::<Result<_, _>>()?)
    }
    /// What ended since then, the newest first.
    pub fn ended_jobs(&self, since: i64) -> Res<Vec<Job>> {
        let c = self.db()?;
        let mut q = c.prepare_cached(&format!("SELECT {FIELDS} FROM jobs WHERE owner = ?1 AND state IN ('done', 'failed', 'stopped') AND changed >= ?2 ORDER BY changed DESC, n DESC LIMIT 200"))?;
        Ok(q.query_map((ME, since), job)?.collect::<Result<_, _>>()?)
    }
    /// For the page: what was made in the last day, and what failed until you put it away. Nothing is kept longer than `prune_jobs` says.
    pub fn ended_lately(&self) -> Res<Vec<Job>> {
        let day = now() - DAY;
        let mut l = self.ended_jobs(now() - 7 * DAY)?;
        l.retain(|j| j.state == State::Failed || j.changed >= day);
        Ok(l)
    }
    /// Puts the failed ones away. How many there were.
    pub fn clear_failed(&self) -> Res<usize> { Ok(self.db()?.execute("DELETE FROM jobs WHERE owner = ?1 AND state = 'failed'", [ME])?) }
    /// One that failed goes to the end of the line once more, asked for as before. It gets a new name, because pages are done with the old
    /// one. None: it isn't there as a failed one (any more).
    pub fn job_again(&self, id: &str) -> Res<Option<Job>> {
        let mut b = [0u8; 10];
        getrandom::fill(&mut b).map_err(|e| Fault(format!("no name for a job: {e}")))?;
        let new = format!("j_{}", b.iter().map(|b| format!("{b:02x}")).collect::<String>());
        let mut c = self.db()?;
        let t = c.transaction()?;
        let Some(mut j) = one(&t, id)?.filter(|j| j.state == State::Failed) else { return Ok(None) };
        for k in ["why", "tries", "started", "files", "entries"] { j.body.remove(k); }
        t.execute("UPDATE jobs SET id = ?2, state = 'waiting', asked = ?3, changed = ?3, body = ?4, place = (SELECT coalesce(max(place), 0) + 1 FROM jobs) WHERE n = ?1", (j.n, &new, now(), json::write(&Value::Object(j.body))))?;
        let j = one(&t, &new)?;
        t.commit()?;
        Ok(j)
    }
    /// Moves an open job on. One that has ended stays as it ended: a late word never brings it back. None then.
    pub fn move_job(&self, id: &str, to: State, change: impl FnOnce(&mut Job)) -> Res<Option<Job>> {
        let mut c = self.db()?;
        let t = c.transaction()?;
        let Some(mut j) = one(&t, id)?.filter(|j| j.state.open()) else { return Ok(None) };
        j.state = to;
        change(&mut j);
        write(&t, &j)?;
        t.commit()?;
        Ok(Some(j))
    }
    pub fn fail_job(&self, id: &str, why: &str) -> Res<Option<Job>> { self.move_job(id, State::Failed, |j| { j.body.insert("why".into(), why.into()); }) }
    /// Goes before all the others. False: it isn't waiting (any more).
    pub fn job_first(&self, id: &str) -> Res<bool> {
        let n = self.db()?.execute("UPDATE jobs SET place = (SELECT min(place) - 1 FROM jobs), changed = ?3 WHERE owner = ?1 AND id = ?2 AND state = 'waiting'", (ME, id, now()))?;
        Ok(n == 1)
    }
    /// Back into the line: right behind `behind`, or where it was.
    pub fn job_back(&self, id: &str, behind: Option<&str>) -> Res<()> {
        let after: Option<(f64, Option<f64>)> = match behind {
            Some(b) => self.db()?.query_row("SELECT place, (SELECT min(place) FROM jobs k WHERE k.place > j.place) FROM jobs j WHERE owner = ?1 AND id = ?2", (ME, b), |r| Ok((r.get(0)?, r.get(1)?))).optional()?,
            None => None,
        };
        self.move_job(id, State::Waiting, |j| { if let Some((p, next)) = after { j.place = next.map_or(p + 1.0, |n| (p + n) / 2.0); } j.body.remove("files"); j.body.insert("tries".into(), json!((j.tries() - 1).max(0))); })?;
        Ok(())
    }
    /// The entries go into the gallery's list and the job is done, both or neither. What was asked for is dropped: the entry has the
    /// text, and when you delete that, it is gone (review problem 41).
    pub fn job_done(&self, id: &str, entries: &[Value]) -> Res<Option<Job>> {
        let mut c = self.db()?;
        let t = c.transaction()?;
        let Some(mut j) = one(&t, id)?.filter(|j| j.state.open()) else { return Ok(None) };
        for e in entries { gallery::add(&t, e)?; }
        self.behind(&t, "gallery.jsonl")?;
        j.state = State::Done;
        let kept = ["need", "agent", "started", "tries"];
        j.body.retain(|k, _| kept.contains(&k.as_str()));
        j.body.insert("made".into(), entries.iter().map(|e| Value::from(gallery::id(e))).collect());
        write(&t, &j)?;
        t.execute("UPDATE jobs SET ask = '{}' WHERE n = ?1", [j.n])?;
        t.commit()?;
        drop(c);
        // The store has it. The old list is tried again every minute.
        if let Err(e) = self.write_changed(&["gallery.jsonl".into()]) { crate::log::line(&format!("the gallery's old list: {e}")); }
        Ok(Some(j))
    }
    /// At a start, before anything is made: what was being made when the program ended. Files that were all written are taken into the
    /// gallery. Anything else goes back into the line, at its old place. A job whose files can't be looked at now (a virus scanner has one)
    /// stays as it is until the next look. The jobs that were finished this way.
    pub fn pick_up_jobs(&self, busy: Option<&str>) -> Res<Vec<Job>> {
        let mut done = Vec::new();
        for j in self.line()?.into_iter().filter(|j| busy != Some(&j.id)) {
            match j.state {
                State::Waiting => {}
                State::Saving => match self.finish_saving(&j) { Ok(Some(j)) => done.push(j), Ok(None) => {} Err(e) => crate::log::line(&format!("job {}: its files can't be looked at yet: {e}", j.id)) },
                // Its load was cut off by the end of the program: perhaps the load itself did that, so it counts.
                State::Loading => { self.move_job(&j.id, State::Loading, |j| { let n = j.tries() + 1; j.body.insert("tries".into(), json!(n)); })?; if let Some(j) = self.job(&j.id)? { self.again(&j)?; } }
                _ => self.again(&j)?,
            }
        }
        Ok(done)
    }
    fn finish_saving(&self, j: &Job) -> Res<Option<Job>> {
        let list = |name: &str| j.body.get(name).and_then(Value::as_array).cloned().unwrap_or_default();
        let (files, entries) = (list("files"), list("entries"));
        let mut whole = !files.is_empty() && !entries.is_empty();
        for f in &files { whole = self.is_whole(f)? && whole; }
        if whole { return self.job_done(&j.id, &entries); }
        // Only names that this job had for itself. What is there under them is half a file.
        for p in files.iter().filter_map(|f| crate::files::inside(&self.places.pictures, json::text(f.get("rel")))) { match std::fs::remove_file(&p) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => return super::at(&p, Err(e)), _ => {} } }
        self.again(j)?;
        Ok(None)
    }
    fn again(&self, j: &Job) -> Res<()> {
        if j.tries() >= TRIES { self.fail_job(&j.id, TOO_OFTEN)?; return Ok(()); }
        self.move_job(&j.id, State::Waiting, |j| { j.body.remove("files"); j.body.remove("entries"); })?;
        Ok(())
    }
    /// Is this file there with exactly the content that was to be written? A file that can't be read now is an error, not a "no".
    fn is_whole(&self, f: &Value) -> Res<bool> {
        let Some(p) = crate::files::inside(&self.places.pictures, json::text(f.get("rel"))) else { return Ok(false) };
        Ok(super::read_file(&p)?.is_some_and(|b| crate::sha256_hex(&b) == json::text(f.get("hash"))))
    }
    /// What ended a month ago is forgotten. A job that failed or was stopped still has its text, so it goes after a week.
    pub fn prune_jobs(&self) -> Res<()> {
        self.db()?.execute("DELETE FROM jobs WHERE (state = 'done' AND changed < ?1) OR (state IN ('failed', 'stopped') AND changed < ?2)", (now() - 30 * DAY, now() - 7 * DAY))?;
        Ok(())
    }
}
