//! What Northstar's work took from the wall, as far as the graphics card itself says it: watt-hours per day, kind of work and item. No text
//! is kept here: an item is named by its job or its chat, so what you delete is gone here too (review problem 41).
//!
//! The old gateway's list (energy\ledger.json) has everything from before, partly estimated. Its numbers are kept apart (`old`), and what
//! is measured here goes into its list too, so the way back shows it. Both ways it is the sum that is written, never something added on
//! top, so doing it twice changes nothing.
use super::{Data, Fault, ME, Res, json, old, settings, there};
use rusqlite::Connection;
use serde_json::{Map, Value, json};
use std::{collections::{BTreeMap, HashMap}, path::Path};

const NAME: &str = "energy/ledger.json";
/// Details older than this are forgotten. The totals of every day stay.
const DETAILS: &str = "-400 days";

/// A bit of work: what kind, whose ("job:j_...", "chat:c_..." or nothing), and how it was made (create, edit, upscale, clip).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Work { pub kind: &'static str, pub item: String, pub sub: String }
#[derive(Default, Clone, Copy, Debug)]
pub struct Used { pub wh: f64, pub ms: i64, pub first: i64, pub last: i64 }
#[derive(Default, Debug, Clone)]
pub struct Total { pub kinds: BTreeMap<String, f64>, pub idle: f64, /// How much of all of it comes from the old list.
    pub old: f64 }
#[derive(Debug, Clone)]
pub struct Item { pub kind: String, pub item: String, pub sub: String, pub wh: f64, pub ms: i64, pub last: i64, pub days: i64, pub old: bool, /// The gallery entries that the old list names.
    pub made: Vec<String> }

fn ledger(b: &[u8]) -> Res<Map<String, Value>> { match json::read(b).map(|v| v.0) { Some(Value::Object(o)) if o.get("days").is_none_or(|d| d.is_object() || d.is_null()) => Ok(o), _ => Err(Fault("the old cost list (energy\\ledger.json) can't be read".into())) } }
fn n(v: Option<&Value>) -> f64 { json::number(v).unwrap_or(0.0) }
/// The old list as rows: (day or item, kind or "", number).
fn rows_of(l: &Map<String, Value>) -> HashMap<(String, String), (f64, Value)> {
    let part = |k: &str| l.get(k).and_then(Value::as_object).into_iter().flatten();
    let mut o = HashMap::new();
    for (day, d) in part("days") {
        for (k, v) in d.as_object().into_iter().flatten().filter(|(k, _)| !matches!(k.as_str(), "wh" | "jobs")) { o.insert((day.clone(), k.clone()), (n(Some(v)), Value::Null)); }
    }
    for (key, i) in part("items") {
        let body = json!({ "kind": i.get("kind"), "sub": i.get("sub"), "start": i.get("start"), "end": i.get("end"), "status": i.get("status"), "entries": i.get("entries") }); // never its text
        o.insert((key.clone(), String::new()), (n(i.get("wh")), body));
    }
    o
}

impl Data {
    pub fn add_power(&self, day: &str, l: &HashMap<Work, Used>) -> Res<()> {
        let mut c = self.db()?;
        let t = c.transaction()?;
        for (w, u) in l {
            t.prepare_cached("INSERT INTO power(owner, day, kind, item, sub, wh, ms, first, last) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                ON CONFLICT(owner, day, kind, item) DO UPDATE SET wh = wh + excluded.wh, ms = ms + excluded.ms, last = excluded.last")?.execute((ME, day, w.kind, &w.item, &w.sub, u.wh, u.ms, u.first, u.last))?;
        }
        t.commit()?;
        Ok(())
    }
    /// From this day on ("" for all).
    pub fn power(&self, from: &str) -> Res<Total> {
        let c = self.db()?;
        let mut o = Total::default();
        let mut q = c.prepare_cached("SELECT kind, sum(wh), 0 FROM power WHERE owner = ?1 AND day >= ?2 GROUP BY kind UNION ALL SELECT kind, sum(old), 1 FROM power_old WHERE owner = ?1 AND kind <> '' AND name >= ?2 GROUP BY kind")?;
        for r in q.query_map((ME, from), |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?, r.get::<_, bool>(2)?)))? {
            let (k, wh, old) = r?;
            if old { o.old += wh; }
            if k == "idle" { o.idle += wh; } else { *o.kinds.entry(k).or_default() += wh; }
        }
        Ok(o)
    }
    /// What the card itself measured, by day and feature (clips under their own name). Nothing of the old list: that is partly guessed.
    pub fn power_days(&self, from: &str) -> Res<Vec<(String, String, f64)>> {
        Ok(self.db()?.prepare_cached("SELECT day, CASE WHEN sub = 'clip' THEN 'clip' ELSE kind END k, sum(wh) FROM power WHERE owner = ?1 AND day >= ?2 GROUP BY day, k ORDER BY day")?.query_map((ME, from), |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?)
    }
    /// The first day that was measured, and whether the old list has something from before.
    pub fn power_measured(&self) -> Res<(Option<String>, bool)> { Ok(self.db()?.query_row("SELECT (SELECT min(day) FROM power WHERE owner = ?1), EXISTS(SELECT 1 FROM power_old WHERE owner = ?1 AND kind <> '' AND old > 0)", [ME], |r| Ok((r.get(0)?, r.get(1)?)))?) }
    pub fn power_since(&self) -> Res<Option<String>> { Ok(self.db()?.query_row("SELECT min(d) FROM (SELECT min(day) d FROM power WHERE owner = ?1 UNION ALL SELECT min(name) FROM power_old WHERE owner = ?1 AND kind <> '')", [ME], |r| r.get(0))?) }
    /// Each item since then, the newest first. One from the old list counts on the day it ended: that list knows no other.
    pub fn power_items(&self, from: &str) -> Res<Vec<Item>> {
        let c = self.db()?;
        let mut l = c.prepare_cached("SELECT kind, item, max(sub), sum(wh), sum(ms), max(last), count(DISTINCT day) FROM power WHERE owner = ?1 AND day >= ?2 AND kind <> 'idle' GROUP BY kind, item")?
            .query_map((ME, from), |r| Ok(Item { kind: r.get(0)?, item: r.get(1)?, sub: r.get(2)?, wh: r.get(3)?, ms: r.get(4)?, last: r.get(5)?, days: r.get(6)?, old: false, made: Vec::new() }))?.collect::<Result<Vec<_>, _>>()?;
        for r in c.prepare_cached("SELECT name, old, body FROM power_old WHERE owner = ?1 AND kind = '' AND old > 0")?.query_map([ME], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?, r.get::<_, String>(2)?)))? {
            let (item, wh, body) = r?;
            let b = json::read(body.as_bytes()).map(|v| v.0).unwrap_or_default();
            let last = n(b.get("end")) as i64;
            let t = crate::platform::local(last);
            if format!("{:04}-{:02}-{:02}", t.year, t.month, t.day).as_str() < from { continue; }
            l.push(Item { kind: json::text(b.get("kind")).into(), item, sub: json::text(b.get("sub")).into(), wh, ms: (last - n(b.get("start")) as i64).max(0), last, days: 1, old: true, made: b.get("entries").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect() });
        }
        l.sort_by_key(|i| -i.last);
        Ok(l)
    }
    /// A place on the internet that something of Northstar's was connected to.
    pub fn add_connection(&self, host: &str, why: &str) -> Res<()> { self.db()?.execute("INSERT INTO connections(owner, at, host, why) VALUES(?1, ?2, ?3, ?4)", (ME, super::now(), host, why))?; Ok(()) }
    pub fn connections(&self) -> Res<Vec<Value>> { Ok(self.db()?.prepare_cached("SELECT at, host, why FROM connections WHERE owner = ?1 ORDER BY n DESC LIMIT 500")?.query_map([ME], |r| Ok(json!({ "at": r.get::<_, i64>(0)?, "host": r.get::<_, String>(1)?, "why": r.get::<_, String>(2)? })))?.collect::<Result<_, _>>()?) }
    pub fn prune_power(&self) -> Res<()> {
        let mut c = self.db()?;
        let t = c.transaction()?;
        t.execute(&format!("INSERT INTO power(owner, day, kind, item, sub, wh, ms, first, last) SELECT owner, day, kind, '', '', sum(wh), sum(ms), min(first), max(last) FROM power WHERE item <> '' AND day < date('now', '{DETAILS}') GROUP BY owner, day, kind
            ON CONFLICT(owner, day, kind, item) DO UPDATE SET wh = wh + excluded.wh, ms = ms + excluded.ms"), [])?;
        t.execute(&format!("DELETE FROM power WHERE item <> '' AND day < date('now', '{DETAILS}')"), [])?;
        t.execute("DELETE FROM connections WHERE at < ?1", [super::now() - 90 * super::DAY])?;
        t.commit()?;
        Ok(())
    }

    /// Takes in what the old list has beyond what was put into it from here. It is looked at before it is first written, and again when the old
    /// gateway changed it. A list that the old gateway had to begin anew takes nothing away. Err: it can't be read. Then nothing changed, and it is not written either.
    pub fn take_ledger(&self, p: &Path) -> Res<bool> {
        let Some(b) = there(p, |p| std::fs::read(p))? else { return Ok(false) };
        let (l, hash) = (rows_of(&ledger(&b)?), crate::sha256_hex(&b));
        let mut c = self.db()?;
        let t = c.transaction()?;
        if old::seen(&t, NAME)?.as_deref() == Some(&hash) { return Ok(false); }
        // A write that was cut off: did it get there? Then the file is exactly that one, or it has at least that much.
        let mut q = t.prepare("SELECT name, kind, old, want FROM power_old WHERE owner = ?1 AND want <> given")?;
        let open = q.query_map([ME], |r| Ok(((r.get(0)?, r.get(1)?), r.get::<_, f64>(2)? + r.get::<_, f64>(3)?)))?.collect::<Result<Vec<((String, String), f64)>, _>>()?;
        drop(q);
        if !open.is_empty() {
            let there = settings::get(&t, "store", "cost list written")?.and_then(|v| v.as_str().map(str::to_string)).as_deref() == Some(&hash) || open.iter().all(|(k, sum)| l.get(k).is_some_and(|v| v.0 >= sum - 1e-6));
            t.execute(if there { "UPDATE power_old SET given = want" } else { "UPDATE power_old SET want = given" }, [])?;
        }
        for ((name, kind), (sum, body)) in &l {
            t.prepare_cached("INSERT INTO power_old(owner, name, kind, old, body) VALUES(?1, ?2, ?3, ?4, ?5) ON CONFLICT(owner, name, kind) DO UPDATE SET old = max(old, ?4 - given), body = CASE WHEN ?5 = 'null' THEN body ELSE ?5 END")?.execute((ME, name, kind, sum, json::write(body)))?;
        }
        old::saw(&t, NAME, &hash)?;
        t.commit()?;
        Ok(true)
    }
    /// Writes the old list: what it had, and what was measured here.
    pub fn write_ledger(&self, p: &Path) -> Res<()> {
        self.take_ledger(p)?;
        let mut c = self.db()?;
        let t = c.transaction()?;
        // Today's rows, by day and kind, and by item.
        t.execute_batch("
            INSERT OR IGNORE INTO power_old(owner, name, kind) SELECT DISTINCT owner, day, kind FROM power;
            INSERT OR IGNORE INTO power_old(owner, name, kind, body) SELECT owner, item, '', json_object('kind', kind, 'sub', max(sub), 'start', min(first), 'end', max(last), 'status', 'done') FROM power WHERE item <> '' GROUP BY owner, item;
            UPDATE power_old SET want = coalesce((SELECT sum(wh) FROM power w WHERE w.owner = power_old.owner AND w.day = power_old.name AND w.kind = power_old.kind), 0) WHERE kind <> '';
            UPDATE power_old SET want = coalesce((SELECT sum(wh) FROM power w WHERE w.owner = power_old.owner AND w.item = power_old.name), given) WHERE kind = '';
            UPDATE power_old SET body = json_set(body, '$.end', max(coalesce(json_extract(body, '$.end'), 0), (SELECT max(last) FROM power w WHERE w.owner = power_old.owner AND w.item = power_old.name))) WHERE kind = '' AND want <> given;")?;
        if !t.query_row("SELECT EXISTS(SELECT 1 FROM power_old WHERE want <> given)", [], |r| r.get::<_, bool>(0))? { return Ok(()); }
        let text = json::write(&made(&t)?);
        let hash = crate::sha256_hex(text.as_bytes());
        settings::set(&t, "store", "cost list written", &json!(hash))?;
        t.commit()?;
        super::chats::write_whole(p, text.as_bytes())?;
        let t = c.transaction()?;
        t.execute("UPDATE power_old SET given = want", [])?;
        old::saw(&t, NAME, &hash)?;
        t.commit()?;
        Ok(())
    }
}
fn made(c: &Connection) -> Res<Value> {
    let (mut days, mut items) = (Map::new(), Map::new());
    let mut q = c.prepare("SELECT name, kind, old + want, body FROM power_old WHERE owner = ?1 ORDER BY name, kind")?;
    for r in q.query_map([ME], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, f64>(2)?, r.get::<_, String>(3)?)))? {
        let (name, kind, wh, body) = r?;
        if kind.is_empty() {
            let mut b = match json::read(body.as_bytes()).map(|v| v.0) { Some(Value::Object(o)) => o, _ => Map::new() };
            b.insert("key".into(), name.clone().into());
            b.insert("wh".into(), json!(wh));
            b.insert("label".into(), "".into());
            if let Some(id) = name.strip_prefix("chat:") { b.insert("chat".into(), id.into()); }
            items.insert(name, Value::Object(b));
        } else if let Some(d) = days.entry(name).or_insert_with(|| json!({ "wh": 0.0, "idle": 0.0, "jobs": 0.0 })).as_object_mut() {
            d.insert(kind.clone(), json!(wh));
            if kind != "idle" { d.insert("jobs".into(), json!(n(d.get("jobs")) + wh)); }
            d.insert("wh".into(), json!(n(d.get("jobs")) + n(d.get("idle"))));
        }
    }
    Ok(json!({ "v": 1, "items": items, "days": days }))
}
