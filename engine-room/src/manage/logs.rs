//! Manage > Logs (GET /api/v1/manage/logs, POST logs/open): what went wrong in the last week, in plain words, newest first. Three rules of
//! Chandler's (2027-01-01): a log never holds text of the person's (log.rs, engines\run.rs); this stands behind the sign-in like every
//! address, and only the owner gets it; what is copied for a bug report has no name of the person, this computer or a folder in it.
//! The page takes out what looks like an address, a key or a path (frame-say.js `clean`); here goes what only this computer knows.
use super::{Ask, Said, here, no, own};
use crate::{Door, data::{Places, now}, platform};
use serde_json::{Value, json};
use std::{io::{Read, Seek, SeekFrom}, path::Path, sync::Arc};

const DAY: i64 = 86_400_000;
pub const DAYS: i64 = 7;
/// So much of the end of a log is read.
const TAIL: u64 = 512 * 1024;
/// The page shows so many kinds, and of each the last few lines.
const KINDS: usize = 12;
const LINES: usize = 4;

pub async fn answer(door: &Arc<Door>, ask: &Ask<'_>) -> Said {
    if !own(door, ask.who) { return Err(no(403, "Only the owner of this computer can read its logs.")); }
    let d = door.clone();
    match (ask.path, ask.post) {
        ("logs", false) => {
            let at_it = here(ask.who);
            tokio::task::spawn_blocking(move || {
                let root = &d.settings.root;
                let names = Names::of(root, d.data.as_ref().map(|d| &d.places), &d.settings.rules().tailnet_owner);
                let (items, left) = kinds(&wrong(root, now() - DAYS * DAY), &names);
                json!({ "days": DAYS, "items": items, "left": left, "folder": at_it.then(|| root.join("logs").display().to_string()) })
            }).await.map_err(|_| no(500, "The logs can't be read right now."))
        }
        ("logs/open", true) => {
            if !here(ask.who) { return Err(no(403, "A folder can only be opened at the computer itself.")); }
            if platform::show(&door.settings.root.join("logs").join("front-door.log")) { Ok(json!({ "ok": true })) } else { Err(no(409, "The folder can't be opened from here. Copy its path and paste it at the top of a File Explorer window.")) }
        }
        ("logs" | "logs/open", _) => Err(no(405, "method")),
        _ => Err(no(404, "not found")),
    }
}

/* ---- what went wrong ---- */
#[derive(Debug, PartialEq)]
pub struct Line { pub at: i64, pub text: String }
/// The lines of both logs that say that something went wrong, oldest first.
pub fn wrong(root: &Path, since: i64) -> Vec<Line> {
    let logs = root.join("logs");
    // The front door writes the time of the world, the old gateway that of the clock on the wall.
    let l = platform::local(now());
    let wall = ms(i64::from(l.year), l.month, l.day, l.hour, l.minute, l.second) - now() / 1000 * 1000;
    let mut all: Vec<Line> = [("gateway.log.1", wall), ("gateway.log", wall), ("front-door.log.1", 0), ("front-door.log", 0)].iter().flat_map(|(f, ahead)| lines(&tail(&logs.join(f)), *ahead)).filter(|l| l.at >= since && is_wrong(&l.text)).collect();
    all.sort_by_key(|l| l.at);
    all
}
/// The end of a log. A log that isn't there says nothing.
fn tail(p: &Path) -> String {
    let read = || -> std::io::Result<Vec<u8>> {
        let mut f = std::fs::File::open(p)?;
        let from = f.metadata()?.len().saturating_sub(TAIL);
        f.seek(SeekFrom::Start(from))?;
        let mut b = Vec::new();
        f.take(TAIL).read_to_end(&mut b)?;
        Ok(b)
    };
    String::from_utf8_lossy(&read().unwrap_or_default()).into_owned()
}
fn lines(log: &str, ahead: i64) -> Vec<Line> {
    log.lines().filter_map(|l| {
        let (t, rest) = (l.get(..19)?, l.get(19..)?);
        let n = |a: usize, b: usize| t.get(a..b).and_then(|s| s.parse::<u32>().ok());
        let at = ms(i64::from(n(0, 4)?), n(5, 7)?, n(8, 10)?, n(11, 13)?, n(14, 16)?, n(17, 19)?);
        Some(Line { at: at - ahead, text: rest.trim_start_matches('Z').trim().to_string() })
    }).collect()
}
/// A date as milliseconds since 1970 (Howard Hinnant's method, as in log.rs).
fn ms(y: i64, m: u32, d: u32, h: u32, min: u32, s: u32) -> i64 {
    let (y, m) = (if m <= 2 { y - 1 } else { y }, i64::from(m));
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    (days * 86_400 + i64::from(h) * 3600 + i64::from(min) * 60 + i64::from(s)) * 1000
}
/// A job that somebody stopped, and a caller who may not come in, are not wrong.
fn is_wrong(l: &str) -> bool {
    let low = l.to_lowercase();
    ["error", "failed", "timed out", "never arrived", "did not", "could not", "broke off", "can't", "stopped by itself", "doesn't answer", "bad chat file", "unreadable", "database:", "is full"].iter().any(|w| low.contains(w)) && !low.contains("cancel") && !low.starts_with("refused ") && !low.contains(" was refused")
}
/// What happened, for somebody who has never seen a log. The first that fits.
const SAYS: [(&[&str], &str); 17] = [
    (&["agent job"], "Something that Code asked for didn't work."),
    (&["could not load", "switch failed", "model load failed", "profile load failed", "doesn't answer", "stopped by itself", "can't be ended", "the engines can't be run"], "An AI model didn't load, or stopped by itself."),
    (&["(music)"], "A song could not be made."), (&["(voice)"], "A voice clip could not be made."), (&["(clip)", "clip:"], "Clips could not be made."), (&["(cad)", "(mesh)", "cad ", "mesh "], "A 3D model could not be made."),
    (&["download", "models can't be fetched"], "A download didn't finish."),
    (&["task ", "job "], "Something in Studio could not be made."),
    (&["update"], "An update didn't go through."), (&["install", "features:", "feature"], "A feature could not be added or removed."),
    (&["notif", "notify"], "A notification could not be sent."), (&["remote connection", "tailscale", "access:"], "The remote connection had a problem."),
    (&["backup:", "backup, ", "restore:", "export", "import", "move "], "A backup, a restore, an export or an import had a problem."),
    (&["sign-in", "passkey"], "Signing in had a problem."),
    (&["bad chat file", "unreadable", "database:", "the store", "waiting list", "cost history", "answer can't be kept", "an answer:", "save failed", "gallery", "thumb", "key files", "recently deleted", "chat"], "Northstar could not save or read something."),
    (&["the gateway", "front door"], "A part of Northstar stopped, and was started again."),
    (&["error on ", "request body"], "Northstar could not answer the page."),
];
fn says(l: &str) -> String {
    let low = l.to_lowercase();
    let what = SAYS.iter().find(|(w, _)| w.iter().any(|w| low.contains(w))).map_or("Something went wrong in Northstar.", |s| s.1);
    let why = if ["out of memory", "outofdevicememory", "outofmemory"].iter().any(|w| low.contains(w)) { " The graphics card had too little memory." } else if ["disk is full", "not enough space", "no space left", "is full"].iter().any(|w| low.contains(w)) { " The disk was full." } else { "" };
    format!("{what}{why}")
}
/// The same kind of thing is one item. And how many kinds are left out.
fn kinds(all: &[Line], names: &Names) -> (Vec<Value>, usize) {
    let mut l: Vec<(String, Vec<&Line>)> = Vec::new();
    for x in all.iter().rev() { let t = says(&x.text); match l.iter_mut().find(|k| k.0 == t) { Some(k) => k.1.push(x), None => l.push((t, vec![x])) } }
    let left = l.len().saturating_sub(KINDS);
    (l.into_iter().take(KINDS).map(|(t, x)| json!({ "text": t, "at": x.first().map(|x| x.at), "times": x.len(), "lines": x.iter().take(LINES).map(|x| json!({ "at": x.at, "text": names.out_of(&x.text) })).collect::<Vec<_>>() })).collect(), left)
}

/* ---- names ---- */
/// What names the person, this computer or their folders, and what stands there instead. The longest first.
pub struct Names(Vec<(String, &'static str)>);
impl Names {
    pub fn of(root: &Path, places: Option<&Places>, account: &str) -> Names {
        let env = |k: &str| std::env::var(k).unwrap_or_default();
        let home = [env("USERPROFILE"), env("HOME")].into_iter().find(|h| h.len() > 3).unwrap_or_default();
        let mut l = vec![(root.display().to_string(), "<Northstar>"), (home.clone(), "<home>"), (env("USERNAME"), "<you>"), (env("USER"), "<you>"), (home.rsplit(['\\', '/']).next().unwrap_or_default().to_string(), "<you>"), (platform::name(), "<this computer>"), (account.to_string(), "<you>"), (account.split('@').next().unwrap_or_default().to_string(), "<you>")];
        if let Some(p) = places { for f in [&p.data, &p.chats, &p.studio, &p.pictures] { l.push((f.display().to_string(), "<your files>")); } }
        Names::new(l)
    }
    fn new(mut l: Vec<(String, &'static str)>) -> Names {
        // Windows writes a path with one \ or two, or with /.
        for (n, t) in l.clone() { if n.contains('\\') { l.push((n.replace('\\', "\\\\"), t)); l.push((n.replace('\\', "/"), t)); } }
        l.retain(|(n, _)| n.chars().count() > 1 && n != "this computer" && n != "localhost");
        l.sort_by_key(|(n, _)| std::cmp::Reverse(n.len()));
        l.dedup();
        Names(l)
    }
    /// Whole words only: a person named Al is not in "always".
    pub fn out_of(&self, t: &str) -> String {
        let mut t = t.to_string();
        for (n, to) in &self.0 {
            let (low, n) = (t.to_ascii_lowercase(), n.to_ascii_lowercase());
            let (mut out, mut from) = (String::new(), 0);
            for (i, _) in low.match_indices(&n) {
                let end = i + n.len();
                let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
                if i < from || word(t[..i].chars().next_back()) || word(t[end..].chars().next()) { continue; }
                out.push_str(&t[from..i]); out.push_str(to); from = end;
            }
            out.push_str(&t[from..]);
            t = out;
        }
        t
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    fn l(t: &str) -> Line { Line { at: 1, text: t.into() } }
    #[test] fn a_date_is_read_back() {
        for s in [0, 951_782_399, 951_782_400, 1_798_761_600, 4_107_542_400] { let t = crate::log::at(s); assert_eq!(lines(&format!("{t} x failed"), 0), vec![Line { at: s as i64 * 1000, text: "x failed".into() }], "{t}"); }
        assert!(lines("no date here at all, only words\n\nshort\n2026-13", 0).is_empty());
    }
    #[test] fn what_is_wrong_and_what_is_not() {
        for t in ["job 1 failed: x", "task t (music) failed: HTTP 500", "bad chat file c_1.json: ...", "the store: database: disk I/O", "the engine doesn't answer"] { assert!(is_wrong(t), "{t}"); }
        for t in ["llm is ready after 900 ms", "task t failed: Cancelled.", "refused POST /gw/x: could not tell who", "a passkey was refused: failed"] { assert!(!is_wrong(t), "{t}"); }
    }
    #[test] fn every_kind_has_plain_words() {
        for (t, want) in [("task t1 (music) failed: music generation failed: OutOfMemoryError out of memory", "A song could not be made. The graphics card had too little memory."), ("could not load chat: The Chat model stopped by itself (code 1)", "An AI model didn't load, or stopped by itself."), (r"switch failed: the llm engine did not start in time (see C:\N\logs): srv    load_model: failed to load model, 'a.gguf'", "An AI model didn't load, or stopped by itself."), ("download d1 failed (net): The connection dropped.", "A download didn't finish."),
            ("job 12 failed: The image engine said why, and the page showed it", "Something in Studio could not be made."), ("bad chat file c_1.json: (12)", "Northstar could not save or read something."), ("error on POST /gw/x: The request was not valid JSON.", "Northstar could not answer the page."), ("xyz could not", "Something went wrong in Northstar."),
            ("the store: database: the disk is full", "Northstar could not save or read something. The disk was full.")] { assert_eq!(says(t), want, "{t}"); }
        assert!(SAYS.iter().all(|s| s.1.ends_with('.') && !s.1.contains("error") && s.0.iter().all(|w| *w == w.to_lowercase())));
    }
    #[test] fn the_same_kind_is_one_item_and_the_newest_is_first() {
        let n = Names::new(vec![]);
        let (v, left) = kinds(&[l("job 1 failed: a"), Line { at: 2, text: "download d failed".into() }, Line { at: 3, text: "job 2 failed: b".into() }], &n);
        assert_eq!((v.len(), left, v[0]["times"].as_i64(), v[0]["at"].as_i64(), v[0]["lines"][0]["text"].as_str(), v[1]["times"].as_i64()), (2, 0, Some(2), Some(3), Some("job 2 failed: b"), Some(1)));
    }
    #[test] fn no_name_of_the_person_gets_out() {
        let n = Names::new(vec![(r"D:\Users\Al B".into(), "<home>"), ("Al".into(), "<you>"), (r"D:\My Northstar".into(), "<Northstar>"), ("AL-PC".into(), "<this computer>"), ("al.b@example.test".into(), "<you>"), (String::new(), "<you>"), ("x".into(), "<you>")]);
        for (t, want) in [(r"d:\users\al b\x.png could not", r"<home>\x.png could not"), (r#""D:\\My Northstar\\logs" failed"#, r#""<Northstar>\\logs" failed"#), ("D:/My Northstar/a failed", "<Northstar>/a failed"), ("always failed for Al on al-pc", "always failed for <you> on <this computer>"), ("AL.B@example.test", "<you>"), ("é Al é xx", "é <you> é xx")] { assert_eq!(n.out_of(t), want); }
        let real = Names::of(Path::new("/srv/northstar"), None, "someone@example.test"); let t = real.out_of(&format!("/srv/northstar/logs of someone@example.test on {} failed", platform::name()));
        assert!(t.starts_with("<Northstar>/logs of <you> on ") && (platform::name() == "this computer" || platform::name() == "localhost" || !t.contains(&platform::name())), "{t}");
    }
}
