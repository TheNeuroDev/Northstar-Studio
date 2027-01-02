//! What Northstar's work draws from the graphics card, as the card itself reports it, and which work it was. Nothing is guessed: a card that
//! reports nothing (AMD's, a Mac's) has no cost here, and the page hides it. While nothing works, nothing is measured either, unless
//! the person chose to count the whole time Northstar is on.
//!
//! It also writes down which places on the internet the engines are connected to. They should have none: everything they do is here.
use super::{Engines, Seen, Stage, routes::say};
use crate::{data::{Data, Fault, chats::write_whole, json, now, power::{Total, Used, Work}, read_file, settings}, files, log, platform};
use axum::{body::Body, http::Response};
use serde_json::{Map, Value, json};
use std::{collections::{HashMap, HashSet}, net::IpAddr, sync::{Arc, Mutex}, time::{Duration, Instant}};
use tokio::sync::Notify;

/// The watts of the card that the engines use. None: it can't say right now.
pub type Watts = Arc<dyn Fn() -> Option<f64> + Send + Sync>;
const EACH: Duration = Duration::from_millis(if cfg!(test) { 20 } else { 1000 });
const AT_REST: Duration = Duration::from_millis(if cfg!(test) { 20 } else { 5000 });
/// Longer than this between two looks: the computer slept.
const GAP: Duration = Duration::from_secs(15);
/// How much of the time between two looks counts as work: not the night that the computer slept through.
fn counts(t: Duration) -> Duration { if t > GAP { EACH } else { t } }
const KEEP: Duration = Duration::from_millis(if cfg!(test) { 100 } else { 30_000 });
/// How often the old gateway's list gets what is new.
const GIVE: Duration = Duration::from_millis(if cfg!(test) { 300 } else { 600_000 });
/// How often the engines' connections are looked at while nothing works.
const PEEK: Duration = Duration::from_secs(60);

/// An engine, and where it is connected to.
type Place = (&'static str, IpAddr);
#[derive(Default)]
pub struct Meter {
    watts: Option<Watts>,
    /// Somebody began or stopped talking, or the settings changed.
    pub wake: Notify,
    /// Not in the store yet, by day.
    fresh: Mutex<HashMap<(String, Work), Used>>,
    last: Mutex<Option<(Option<f64>, &'static str)>>,
    rate: Mutex<Option<Map<String, Value>>>,
}
impl Meter {
    /// A card that says nothing at the start never will.
    pub fn new(watts: Option<Watts>) -> Meter { Meter { watts: watts.filter(|w| w().is_some()), ..Meter::default() } }
    fn add(&self, w: &Work, wh: f64, ms: i64) {
        let at = now();
        let Ok(mut f) = self.fresh.lock() else { return };
        let u = f.entry((day(at), w.clone())).or_insert(Used { first: at - ms, ..Used::default() });
        u.wh += wh; u.ms += ms; u.last = at;
    }
    /// Into the store. What can't be saved now is kept for the next time.
    fn save(&self, d: &Data) -> Result<(), Fault> {
        let mut f = self.fresh.lock().map_err(|_| Fault("the meter stopped".into()))?;
        let days: HashSet<String> = f.keys().map(|k| k.0.clone()).collect();
        for day in days {
            let l: HashMap<Work, Used> = f.iter().filter(|(k, _)| k.0 == day).map(|(k, u)| (k.1.clone(), *u)).collect();
            d.add_power(&day, &l)?;
            f.retain(|k, _| k.0 != day);
        }
        Ok(())
    }
}
fn day(ms: i64) -> String { let l = platform::local(ms); format!("{:04}-{:02}-{:02}", l.year, l.month, l.day) }
/// The first day of a period, by this computer's clock. "": all of it.
pub fn from(range: &str, at: i64) -> String {
    let l = platform::local(at);
    let noon = at + (12 - i64::from(l.hour)) * 3_600_000; // so that a day of 23 or 25 hours changes nothing
    match range { "today" => day(at), "week" => day(noon - 6 * 86_400_000), "month" => format!("{:04}-{:02}-01", l.year, l.month), _ => String::new() }
}

/// How many days ago this week began. A week begins on Monday.
fn since_monday(at: i64) -> i64 {
    let l = platform::local(at);
    let y = i64::from(l.year) - i64::from(l.month < 3);
    let shift = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4].get(l.month as usize - 1).copied().unwrap_or(0); // Sakamoto's way: 0 is a Sunday
    (y + y / 4 - y / 100 + y / 400 + shift + i64::from(l.day) + 6) % 7
}

/// What the card works for right now. Loading a model is work of its own, whoever asked for it.
pub fn who(s: &Seen, talking: &[String]) -> Vec<Work> {
    let work = |kind, item: &str, sub: &str| Work { kind, item: item.into(), sub: sub.into() };
    if matches!(s.stage, Stage::Loading | Stage::Stopping) { return vec![work("load", "", "")]; }
    if let Some(j) = s.working.as_ref().and_then(|w| s.line.iter().find(|j| j.id == w.0)) {
        let mode = json::text(j.body.get("meta").and_then(|m| m.get("mode")));
        let (kind, sub) = match j.kind.as_str() { "img_gen" => ("image", if mode.is_empty() { "create" } else { mode }), "vid_gen" => ("video", "video"), "upscale" => ("image", "upscale"), "voice" => ("voice", "voice"), _ => ("music", "music") };
        return vec![work(kind, &format!("job:{}", j.id), sub)];
    }
    for h in &s.holds { match h.as_str() { "clip" => return vec![work("video", "", "clip")], "mesh" | "cad" => return vec![work("cad", "", h)], _ => {} } }
    let mut l: Vec<Work> = Vec::new();
    for t in talking {
        let w = match t.as_str() { t if t.starts_with("chat") => work("chat", if t == "chat" { "" } else { t }, ""), "code" | "voice-control" => work("code", "", ""), "clip" => work("video", "", "clip"), _ => work("other", "", "") };
        if !l.contains(&w) { l.push(w); }
    }
    l
}

/// Measures until Northstar ends.
pub async fn measure(e: Arc<Engines>) {
    let mut news = e.watch();
    let mut before: Option<(Instant, Vec<Work>)> = None;
    let mut seen: HashSet<Place> = HashSet::new();
    let (mut saved, mut given, mut peeked) = (Instant::now(), None::<Instant>, None::<Instant>);
    loop {
        let s = news.borrow_and_update().clone();
        let rate = e.rate();
        let on = e.meter.watts.is_some() && json::yes(rate.get("enabled"));
        let mut works = who(&s, &e.talks.who());
        let rest = works.is_empty();
        if on && rest && json::text(rate.get("count")) == "all" { works = vec![Work { kind: "idle", item: String::new(), sub: String::new() }]; }
        if s.pids.is_empty() { seen.clear(); }
        let look = !s.pids.is_empty() && (!rest || peeked.is_none_or(|t| t.elapsed() >= PEEK));
        if look { peeked = Some(Instant::now()); }
        let (e2, was, works2, s2, old) = (e.clone(), before.take(), works.clone(), s.clone(), seen.clone());
        let save = saved.elapsed() >= KEEP || works.is_empty();
        let give = save && given.is_none_or(|t| t.elapsed() >= GIVE);
        let r = tokio::task::spawn_blocking(move || {
            let e = e2;
            let w = if on && (was.is_some() || !works2.is_empty()) { e.meter.watts.as_ref().and_then(|w| w()) } else { None };
            let at = Instant::now();
            if let (Some((then, l)), Some(w)) = (&was, w) {
                let t = counts(at - *then);
                for k in l { e.meter.add(k, w * t.as_secs_f64() / 3600.0 / l.len() as f64, t.as_millis() as i64); }
            }
            if let Ok(mut n) = e.meter.last.lock() { *n = Some((w, works2.first().map_or("", |k| k.kind))); }
            let mut ok = Ok(());
            if save && on { ok = e.meter.save(&e.data).and_then(|()| if give { e.data.write_ledger(&e.data.places.ledger()) } else { Ok(()) }); }
            let new = if look { outside(&platform::peers().into_iter().filter_map(|(pid, to)| Some((*s2.pids.get(&pid)?, to))).collect::<Vec<_>>(), &old) } else { Vec::new() };
            for (name, to) in &new { log::line(&format!("{name} is connected to {to}")); if let Err(f) = e.data.add_connection(&to.to_string(), name) { log::line(&format!("the connections: {f}")); } }
            (at, ok, new)
        }).await;
        let Ok((at, ok, new)) = r else { return };
        seen.extend(new);
        if save { saved = Instant::now(); if give { given = Some(saved); }
            if let Err(f) = ok { log::line(&format!("the cost history: {f}")); } }
        let measured = on && !works.is_empty();
        if measured { before = Some((at, works)); }
        // Between two looks at the card, or until something happens. At rest with an engine loaded, once a minute.
        let pause = if !rest { EACH } else if measured { AT_REST } else { PEEK };
        let idle = rest && !measured && s.pids.is_empty();
        tokio::select! { r = news.changed() => if r.is_err() { return }, () = e.meter.wake.notified() => {}, () = tokio::time::sleep(pause), if !idle => {} }
    }
}
/// Places that are not this computer, each once for every engine.
fn outside(l: &[Place], seen: &HashSet<Place>) -> Vec<Place> {
    let mut o: Vec<Place> = Vec::new();
    for (n, ip) in l { let ip = ip.to_canonical(); if !ip.is_loopback() && !ip.is_unspecified() && !seen.contains(&(n, ip)) && !o.contains(&(n, ip)) { o.push((n, ip)); } }
    o
}

const PRICE: f64 = 25.0; // until the person gives their own
impl Engines {
    /// config\electricity.json with what is missing filled in. One that can't be read right now: as it was the last time.
    fn rate(&self) -> Map<String, Value> {
        let read = match read_file(&self.root.join("config/electricity.json")) { Ok(None) => Some(Map::new()), Ok(Some(b)) => match json::read(&b) { Some((Value::Object(o), _)) => Some(o), _ => None }, Err(_) => None };
        let Ok(mut last) = self.meter.rate.lock() else { return Map::new() };
        if let Some(r) = read { *last = Some(r); }
        let mut o = last.clone().unwrap_or_else(|| self.data.db().ok().and_then(|c| settings::last_good(&c, "electricity.json").ok()).unwrap_or_default());
        drop(last);
        // Files from long ago have two prices.
        let price = json::number(o.get("price_c")).unwrap_or_else(|| { let two = json::number(o.get("supply_c")).unwrap_or(0.0) + json::number(o.get("delivery_c")).unwrap_or(0.0); if two > 0.0 { two } else { PRICE } });
        o.insert("price_c".into(), json!(price));
        o.insert("total_c".into(), json!(price));
        o.insert("enabled".into(), json!(o.get("enabled") != Some(&Value::Bool(false))));
        if json::text(o.get("count")) != "all" { o.insert("count".into(), "work".into()); }
        // Three letters, as banks write it. A file from before has none: then the numbers were dollars.
        if !currency(json::text(o.get("currency"))) { o.insert("currency".into(), "USD".into()); }
        for (k, v) in [("utility", json!("Your electric utility")), ("town", json!("")), ("customer_charge", json!(0)), ("sources", json!([]))] { o.entry(k).or_insert(v); }
        o
    }
    fn total(&self, from: &str) -> Result<Total, Fault> {
        let mut t = self.data.power(from)?;
        if let Ok(f) = self.meter.fresh.lock() { for ((d, w), u) in f.iter().filter(|(k, _)| k.0.as_str() >= from) { let _ = d; if w.kind == "idle" { t.idle += u.wh; } else { *t.kinds.entry(w.kind.into()).or_default() += u.wh; } } }
        Ok(t)
    }
    /// For the button at the top of the page. Nothing: it is switched off, or this card reports nothing.
    pub fn cost(&self) -> Value {
        let r = self.rate();
        if self.meter.watts.is_none() || !json::yes(r.get("enabled")) { return Value::Null; }
        let Ok(t) = self.total(&from("today", now())) else { return Value::Null };
        let c = |wh: f64| cents(wh, &r);
        let work: f64 = t.kinds.values().sum();
        json!({ "today_c": c(work), "idle_c": c(t.idle), "all_c": c(work + t.idle), "count": r.get("count"), "currency": r.get("currency"), "w": self.meter.last.lock().ok().and_then(|n| n.and_then(|n| n.0)).map(|w| round(w, 1)) })
    }
    fn summary(&self) -> Result<Value, Fault> {
        let (r, at) = (self.rate(), now());
        let last = self.meter.last.lock().ok().and_then(|n| *n);
        let part = |p: &str| self.total(&from(p, at)).map(|t| total(&t, &r));
        Ok(json!({
            "rate": r, "today": part("today")?, "week": part("week")?, "month": part("month")?, "all": part("all")?, "since": self.data.power_since()?.unwrap_or_else(|| day(at)),
            "power": { "available": self.meter.watts.is_some(), "card": self.card.name, "w": last.and_then(|l| l.0).map(|w| round(w, 1)), "gpu_w": last.and_then(|l| l.0).map(|w| round(w, 1)), "gpu_measured": self.meter.watts.is_some(), "cpu_counter": false, "doing": last.map_or("", |l| l.1) },
        }))
    }
    fn details(&self, range: &str) -> Result<Value, Fault> {
        self.meter.save(&self.data)?;
        let (r, first) = (self.rate(), from(range, now()));
        let c = |wh: f64| cents(wh, &r);
        let chats: HashMap<String, Value> = json::read(self.data.chat_list()?.as_bytes()).and_then(|v| v.0.get("chats").and_then(Value::as_array).cloned()).into_iter().flatten().map(|v| (json::text(v.get("id")).to_string(), v)).collect();
        let (mut studio, mut talked, mut other) = (Vec::new(), Vec::new(), Vec::<Value>::new());
        for i in self.data.power_items(&first)? {
            match (i.kind.as_str(), i.item.split_once(':')) {
                ("image" | "video" | "voice" | "music", Some((_, id))) => {
                    let mut made = Vec::new();
                    let ids = if i.old { i.made.clone() } else { (0..20).map(|n| format!("{id}-{n}")).collect() };
                    let mut none = 0; // one of them can have been deleted
                    for id in ids { if let Some(g) = self.data.gallery_entry(&id)? { made.push((id, g)); none = 0; } else { none += 1; if none == 4 && !i.old { break; } } }
                    let row = |wh: f64, g: Option<&(String, Value)>, status: &str| json!({ "key": i.item, "kind": g.map(|g| json::text(g.1.get("kind"))).filter(|k| !k.is_empty()).unwrap_or(&i.kind), "sub": i.sub, "label": g.map_or("", |g| json::text(g.1.get("prompt"))),
                        "wh": round(wh, 3), "cents": c(wh), "at": i.last, "secs": i.ms / 1000, "status": status, "thumb": g.and_then(|g| g.1.get("thumb")), "entry": g.map(|g| &g.0), "batch": made.len(), "old": i.old });
                    if made.is_empty() {
                        let state = if i.old { "deleted" } else { self.data.job(id)?.map_or("deleted", |j| match j.state.word() { "done" => "deleted", w => w }) };
                        studio.push(row(i.wh, None, state));
                    }
                    for g in &made { studio.push(row(i.wh / made.len() as f64, Some(g), "done")); }
                }
                ("chat", Some((_, id))) => { let h = chats.get(id); talked.push(json!({ "key": i.item, "chat": id, "label": h.map_or("", |h| { let t = json::text(h.get("title")); if t.is_empty() { json::text(h.get("preview")) } else { t } }), "exists": h.is_some(), "messages": h.and_then(|h| h.get("count")).cloned().unwrap_or(json!(0)), "wh": round(i.wh, 3), "cents": c(i.wh), "at": i.last, "old": i.old })); }
                (k, _) => match other.iter_mut().find(|o| json::text(o.get("kind")) == k).and_then(Value::as_object_mut) {
                    Some(o) => { let wh = json::number(o.get("wh")).unwrap_or(0.0) + i.wh; o.insert("wh".into(), json!(wh)); o.insert("cents".into(), json!(c(wh))); o.insert("days".into(), json!(json::number(o.get("days")).unwrap_or(0.0) as i64 + i.days)); }
                    None => other.push(json!({ "kind": k, "label": "", "days": i.days, "wh": i.wh, "cents": c(i.wh), "at": i.last })),
                },
            }
        }
        Ok(json!({ "range": range, "rate_c": r.get("total_c"), "total": total(&self.total(&first)?, &r), "studio": studio, "chats": talked, "other": other }))
    }
    /// For Manage (manage\power.rs): only what the card itself measured, as watt-hours. The page makes money of it, so a new price counts at once.
    pub fn measured(&self) -> Result<Value, Fault> {
        let (r, at) = (self.rate(), now());
        self.meter.save(&self.data)?;
        let noon = at + (12 - i64::from(platform::local(at).hour)) * 3_600_000;
        let back = |n: i64| day(noon - n * 86_400_000);
        let l = self.data.power_days("")?;
        let sum = |from: String, to: &str| { let mut m = Map::new(); for (_, k, wh) in l.iter().filter(|(d, ..)| *d >= from && d.as_str() <= to) { let was = json::number(m.get(k)).unwrap_or(0.0); m.insert(k.clone(), json!(was + wh)); } m };
        let (today, (first, guessed)) = (back(0), self.data.power_measured()?);
        let (week, month) = (back(since_monday(at)), from("month", at));
        Ok(json!({
            "available": self.meter.watts.is_some(), "card": self.card.name, "on": r.get("enabled"), "count": r.get("count"), "currency": r.get("currency"),
            "price": round(json::number(r.get("price_c")).unwrap_or(PRICE) / 100.0, 6), "own": r.get("edited") == Some(&Value::Bool(true)),
            "w": self.meter.last.lock().ok().and_then(|n| n.and_then(|n| n.0)).map(|w| round(w, 1)), "since": first, "guessed": guessed,
            "from": { "today": &today, "week": &week, "month": &month },
            "sums": { "today": sum(today.clone(), &today), "week": sum(week.clone(), &today), "month": sum(month.clone(), &today), "all": sum(String::new(), &today) },
            "days": (0..31).rev().map(|n| { let d = back(n); json!({ "day": d, "wh": sum(d.clone(), &d) }) }).collect::<Vec<_>>(),
        }))
    }
    /// `price`: as people say it, 0.17 for a kWh. `price_c`: a hundred times that, as the file has it.
    pub fn set_rate(&self, a: &Map<String, Value>) -> Result<Result<(), &'static str>, Fault> {
        if !["price_c", "price", "currency", "on", "count"].iter().any(|k| a.contains_key(*k)) { return Ok(Err("Send price, currency, on or count.")); }
        let whole = json::number(a.get("price"));
        if a.contains_key("price") && !whole.is_some_and(|p| (0.0..=1_000_000.0).contains(&p)) { return Ok(Err("The price for a kWh must be a number, like 0.17.")); }
        if a.get("currency").is_some_and(|v| !currency(json::text(Some(v)))) { return Ok(Err("The currency must be three letters, like EUR.")); }
        let price = whole.map(|p| round(p * 100.0, 4)).or(json::number(a.get("price_c")));
        if a.contains_key("price_c") && !price.is_some_and(|p| (0.0..=200.0).contains(&p)) { return Ok(Err("The price must be a number of cents per kWh between 0 and 200.")); }
        if a.get("on").is_some_and(|v| !v.is_boolean()) { return Ok(Err("on must be true or false.")); }
        if a.get("count").is_some_and(|v| !matches!(v.as_str(), Some("work" | "all"))) { return Ok(Err("count must be 'work' or 'all'.")); }
        let p = self.root.join("config/electricity.json");
        let mut o = match read_file(&p)? { None => Map::new(), Some(b) => match json::read(&b) { Some((Value::Object(o), _)) => o, _ => return Err(Fault("config\\electricity.json can't be read, so it was not changed".into())) } };
        if let Some(c) = price { for k in ["supply_c", "delivery_c", "supply_note", "delivery_note"] { o.remove(k); } o.insert("price_c".into(), json!(c)); o.insert("updated".into(), day(now()).into()); o.insert("edited".into(), true.into()); }
        if let Some(v) = a.get("currency") { o.insert("currency".into(), v.clone()); }
        if let Some(v) = a.get("on") { o.insert("enabled".into(), v.clone()); }
        if let Some(v) = a.get("count") { o.insert("count".into(), v.clone()); }
        if let Some(d) = p.parent() { std::fs::create_dir_all(d).map_err(|e| Fault(e.to_string()))?; }
        write_whole(&p, json::write(&Value::Object(o)).as_bytes())?;
        Ok(Ok(()))
    }
    /// The last of it into the store and the old list, before Northstar ends.
    pub async fn keep_power(self: &Arc<Self>) {
        let e = self.clone();
        if let Ok(Err(f)) = tokio::task::spawn_blocking(move || { e.meter.save(&e.data)?; e.data.write_ledger(&e.data.places.ledger()) }).await { log::line(&format!("the cost history: {f}")); }
    }
}
fn currency(t: &str) -> bool { t.len() == 3 && t.bytes().all(|b| b.is_ascii_uppercase()) }
fn round(n: f64, d: i32) -> f64 { let t = 10f64.powi(d); (n * t).round() / t }
fn cents(wh: f64, r: &Map<String, Value>) -> f64 { round(wh / 1000.0 * json::number(r.get("total_c")).unwrap_or(0.0), 4) }
fn total(t: &Total, r: &Map<String, Value>) -> Value {
    let work: f64 = t.kinds.values().sum();
    let c = |wh: f64| cents(wh, r);
    json!({ "wh": round(work + t.idle, 2), "cents": c(work + t.idle), "jobs_wh": round(work, 2), "jobs_c": c(work), "idle_wh": round(t.idle, 2), "idle_c": c(t.idle), "old_wh": round(t.old, 2), "old_c": c(t.old),
        "by_kind": t.kinds.iter().map(|(k, wh)| (k.clone(), json!(c(*wh)))).collect::<Map<_, _>>() })
}

/// GET /gw/energy, /gw/energy/details?range=, POST /gw/energy/rate, GET /api/v1/connections.
pub async fn serve(e: &Arc<Engines>, path: &str, range: String, set: Option<Map<String, Value>>) -> Response<Body> {
    let (e2, path) = (e.clone(), path.to_string());
    let changed = set.is_some();
    let r = tokio::task::spawn_blocking(move || Ok::<_, Fault>(match (path.as_str(), set) {
        ("/gw/energy", None) => (200, e2.summary()?),
        ("/gw/energy/details", None) => (200, e2.details(if ["today", "week", "month", "all"].contains(&range.as_str()) { &range } else { "month" })?),
        ("/gw/energy/rate", Some(a)) => match e2.set_rate(&a)? { Ok(()) => (200, e2.summary()?), Err(t) => (400, json!({ "error": t })) },
        ("/api/v1/connections", None) => (200, json!({ "connections": e2.data.connections()?, "watched": cfg!(windows) })),
        _ => (404, json!({ "error": "not found" })),
    })).await;
    if changed { e.meter.wake.notify_one(); }
    match r {
        Ok(Ok((code, v))) => say(code, &v),
        Ok(Err(f)) => { log::line(&format!("the cost history: {f}")); files::problem(500, "Northstar could not read or save this right now. The log (front-door.log) says more.") }
        Err(_) => files::problem(500, "Northstar could not read this right now."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_night_asleep_is_not_work() {
        assert_eq!(counts(Duration::from_millis(1300)), Duration::from_millis(1300));
        assert_eq!(counts(GAP), GAP, "a computer that is slow, and awake");
        assert_eq!(counts(Duration::from_secs(9 * 3600)), EACH);
    }
    #[test]
    fn a_period_begins_on_the_right_day() {
        // Noon and one minute past midnight on the first of March, as this computer sees it.
        let l = platform::local(1_772_366_400_000);
        let noon = 1_772_366_400_000 + (12 - i64::from(l.hour)) * 3_600_000 + (1 - i64::from(l.day)) * 86_400_000;
        for at in [noon, noon - 12 * 3_600_000 + 60_000, noon + 11 * 3_600_000] {
            assert_eq!([from("today", at), from("week", at), from("month", at), from("all", at)], ["2026-03-01", "2026-02-23", "2026-03-01", ""]);
        }
    }
    #[test]
    fn a_week_begins_on_monday() {
        // 2026-03-01 was a Sunday, 2024-02-29 a Thursday, 2027-01-04 a Monday.
        for (ms, want) in [(1_772_366_400_000, 6), (1_772_366_400_000 + 86_400_000, 0), (1_709_208_000_000, 3), (1_799_064_000_000, 0)] { assert_eq!(since_monday(ms), want, "{ms}"); }
    }
    #[test]
    fn only_places_outside_this_computer_count_and_each_once() {
        let ip = |t: &str| t.parse::<IpAddr>().unwrap_or(IpAddr::from([0, 0, 0, 0]));
        let l = [("sd", ip("127.0.0.1")), ("sd", ip("::1")), ("sd", ip("::ffff:127.0.0.1")), ("sd", ip("0.0.0.0")), ("sd", ip("203.0.113.7")), ("sd", ip("::ffff:203.0.113.7")), ("music", ip("203.0.113.7"))];
        let new = outside(&l, &HashSet::new());
        assert_eq!(new, [("sd", ip("203.0.113.7")), ("music", ip("203.0.113.7"))]);
        assert!(outside(&l, &new.into_iter().collect()).is_empty());
    }
}
