//! Manage > Logs (GET /api/v1/manage/logs, POST logs/open): what went wrong in the last week, in plain words, newest first. Three rules of
//! Chandler's (2027-01-01): a log never holds text of the person's (log.rs, engines\run.rs); this stands behind the sign-in like every
//! address, and only the owner gets it; what is copied for a bug report has no name of the person, this computer, a folder or a file in it.
//! That is done once, here (clean.rs), and the page copies what it got.
use super::{Ask, Said, clean::Names, here, no, own};
use crate::{Door, data::now, platform};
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
    if !own(door, ask.who) { return Err(no(403, "Only the owner of this PC can read its logs.")); }
    let d = door.clone();
    match (ask.path, ask.post) {
        ("logs", false) => {
            let at_it = here(ask.who);
            tokio::task::spawn_blocking(move || {
                let root = &d.settings.root;
                let names = Names::of(root, &d.settings.rules().tailnet_owner);
                let (all, unread) = wrong(root, now() - DAYS * DAY);
                let (items, left) = kinds(&all, &names);
                json!({ "days": DAYS, "items": items, "left": left, "unread": unread, "folder": at_it.then(|| root.join("logs").display().to_string()) })
            }).await.map_err(|_| no(500, "The logs can't be read."))
        }
        ("logs/open", true) => {
            if !here(ask.who) { return Err(no(403, "Folders can be opened only on the PC itself.")); }
            if platform::show(&door.settings.root.join("logs").join("front-door.log")) { Ok(json!({ "ok": true })) } else { Err(no(409, "The folder can't be opened from here. Copy its path into the address bar of File Explorer.")) }
        }
        ("logs" | "logs/open", _) => Err(no(405, "method")),
        _ => Err(no(404, "not found")),
    }
}

/* ---- what went wrong ---- */
#[derive(Debug, PartialEq)]
pub struct Line { pub at: i64, pub text: String }
/// The lines of both logs that say that something went wrong, oldest first. And the logs that could not be read: what stands in them nobody knows.
pub fn wrong(root: &Path, since: i64) -> (Vec<Line>, Vec<&'static str>) {
    let logs = root.join("logs");
    // The front door writes the time of the world, the old gateway that of the clock on the wall.
    let l = platform::local(now());
    let wall = ms(i64::from(l.year), l.month, l.day, l.hour, l.minute, l.second) - now() / 1000 * 1000;
    let (mut all, mut unread) = (Vec::new(), Vec::new());
    for (f, ahead) in [("gateway.log.1", wall), ("gateway.log", wall), ("front-door.log.1", 0), ("front-door.log", 0)] {
        match tail(&logs.join(f)) { Ok(t) => all.extend(lines(&t, ahead).into_iter().filter(|l| l.at >= since && is_wrong(&l.text))), Err(_) => unread.push(f) }
    }
    // This program writes its own at every start. Without it nothing can be written there.
    if !["front-door.log", "front-door.log.1"].iter().any(|f| logs.join(f).exists()) { unread.push("front-door.log"); }
    all.sort_by_key(|l| l.at);
    (all, unread)
}
/// The end of a log. A log that isn't there says nothing.
fn tail(p: &Path) -> std::io::Result<String> {
    let mut f = match std::fs::File::open(p) { Ok(f) => f, Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(String::new()), Err(e) => return Err(e) };
    let from = f.metadata()?.len().saturating_sub(TAIL);
    f.seek(SeekFrom::Start(from))?;
    let mut b = Vec::new();
    f.take(TAIL).read_to_end(&mut b)?;
    Ok(String::from_utf8_lossy(&b).into_owned())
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
    ["error", "failed", "timed out", "never arrived", "did not", "could not", "broke off", "can't", "stopped by itself", "doesn't answer", "bad chat file", "unreadable", "database:", "is full", "(os error", "is damaged", "was cut off", "the gateway ended"].iter().any(|w| low.contains(w)) && !low.contains("cancel") && !low.starts_with("refused ") && !low.contains(" was refused")
}
/// What happened, for somebody who has never seen a log. The first that fits, by whole words: "move" is not in "could not remove". A test
/// looks whether each of these is written anywhere.
const SAYS: [(&[&str], &str); 21] = [
    (&["error on", "a request could not be taken", "the gateway broke off"], "A page request failed."),
    (&["could not remove", "goes at the next start", "could not be deleted", "music engine's own files stay"], "Temporary files could not be deleted."),
    (&["agent job"], "A Code request failed."),
    (&["could not load", "did not load", "switch failed", "switch error", "profile load failed", "profile load timed out", "doesn't answer", "stopped by itself", "can't be ended", "the engines can't be run"], "An AI model failed to load or stopped unexpectedly."),
    (&["task music_"], "Song generation failed."), (&["task voice_", "talk:"], "Voice generation failed."), (&["task clip_", "clip"], "Clip generation failed."), (&["task cad_", "cad", "mesh"], "3D generation failed."),
    (&["task model_", "download", "downloads", "picker:", "llmfit's", "models can't be fetched"], "A download failed."),
    (&["task import_"], "A project import failed."),
    (&["task", "job"], "A Studio job failed."),
    (&["update", "updates"], "An update failed or was interrupted."), (&["install", "features:", "feature", "skipped features"], "A feature could not be installed or removed."),
    (&["notify", "the notifications"], "A notification could not be delivered."), (&["the remote connection", "access:"], "Remote access failed."),
    (&["backup:", "backup,", "restore:", "export", "import", "move"], "A backup, restore, export or import failed."),
    (&["the sign-in", "passkey"], "A sign-in failed."),
    (&["bad chat file", "unreadable", "is damaged", "database:", "the store", "waiting list", "cost history", "energy ledger", "energy save failed", "energy error", "answer can't be kept", "an answer:", "save failed", "gallery", "thumb failed", "key files", "recently deleted", "trash", "memory"], "Data could not be saved or read."),
    (&["the gateway ended"], "A Northstar service stopped and was restarted."),
    (&["the gateway"], "A Northstar service failed to start or respond."),
    (&["could not start"], "Northstar could not start."),
];
/// Is `w` in there as words of their own?
fn has(low: &str, w: &str) -> bool {
    let edge = |c: Option<char>| !c.is_some_and(char::is_alphabetic);
    low.match_indices(w).any(|(i, _)| edge(low[..i].chars().next_back()) && (!w.ends_with(char::is_alphabetic) || edge(low[i + w.len()..].chars().next())))
}
fn says(l: &str) -> String {
    let low = l.to_lowercase();
    let what = SAYS.iter().find(|(w, _)| w.iter().any(|w| has(&low, w))).map_or("Northstar encountered a fault.", |s| s.1);
    let why = if ["out of memory", "outofdevicememory", "outofmemory"].iter().any(|w| low.contains(w)) { " Out of VRAM." } else if ["disk is full", "not enough space", "no space left", "is full"].iter().any(|w| low.contains(w)) { " The disk is full." } else { "" };
    format!("{what}{why}")
}
/// The same kind of thing is one item. And how many kinds are left out.
fn kinds(all: &[Line], names: &Names) -> (Vec<Value>, usize) {
    let mut l: Vec<(String, Vec<&Line>)> = Vec::new();
    for x in all.iter().rev() { let t = says(&x.text); match l.iter_mut().find(|k| k.0 == t) { Some(k) => k.1.push(x), None => l.push((t, vec![x])) } }
    let left = l.len().saturating_sub(KINDS);
    (l.into_iter().take(KINDS).map(|(t, x)| json!({ "text": t, "at": x.first().map(|x| x.at), "times": x.len(), "lines": x.iter().take(LINES).map(|x| json!({ "at": x.at, "text": names.out_of(&x.text) })).collect::<Vec<_>>() })).collect(), left)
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
        for t in ["job 1 failed: x", "task t (music) failed: HTTP 500", "bad chat file c_1.json: ...", "the store: database: disk I/O", "the engine doesn't answer", "C:\\a\\c_1.json is damaged, and was put aside", "the gateway ended: Ok(ExitStatus(1))", "the gateway ended while starting: 1", "an update of sd was cut off: the version from before is back", "the updates: x (os error 5)"] { assert!(is_wrong(t), "{t}"); }
        for t in ["llm is ready after 900 ms", "task t failed: Cancelled.", "refused POST /gw/x: could not tell who", "a passkey was refused: failed", "the llm engine has ended (900 ms)", "the gateway answers after 800 ms"] { assert!(!is_wrong(t), "{t}"); }
    }
    #[test] fn every_kind_has_plain_words() {
        for (t, want) in [("task music_1a2b failed: OutOfMemoryError", "Song generation failed. Out of VRAM."), ("clip clip_1a2b: could not remove its upload (IOException)", "Temporary files could not be deleted."), ("cad cad_1a: could not remove its work folder: x", "Temporary files could not be deleted."), ("task upscale_1a failed", "A Studio job failed."), ("task model_1a failed: HTTP 404", "A download failed."),
            ("move out: it could not be written", "A backup, restore, export or import failed."), ("an update of sd was cut off: the version from before is back", "An update failed or was interrupted."), ("the gateway ended: 1", "A Northstar service stopped and was restarted."), ("error on POST /gw/models/download: x", "A page request failed."), ("c_1.json is damaged, and was put aside", "Data could not be saved or read."), ("config\\x.json: could not read the computer's clock", "Northstar encountered a fault."), ("could not load chat: The Chat model stopped by itself (code 1)", "An AI model failed to load or stopped unexpectedly."), (r"switch failed: the llm engine did not start in time (see C:\N\logs): srv    load_model: failed to load model, 'a.gguf'", "An AI model failed to load or stopped unexpectedly."), ("download d1 failed (net): The connection dropped.", "A download failed."),
            ("job 12 failed: The image engine said why, and the page showed it", "A Studio job failed."), ("bad chat file c_1.json: (12)", "Data could not be saved or read."), ("error on POST /gw/x: The request was not valid JSON.", "A page request failed."), ("xyz could not", "Northstar encountered a fault."),
            ("the store: database: the disk is full", "Data could not be saved or read. The disk is full.")] { assert_eq!(says(t), want, "{t}"); }
        assert!(SAYS.iter().all(|s| s.1.ends_with('.') && !s.1.contains("error") && s.0.iter().all(|w| *w == w.to_lowercase())));
    }
    /// A kind that nobody writes is a promise that Northstar would say so, and it wouldn't.
    #[test] fn every_kind_is_written_somewhere() {
        let top = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let (mut all, mut todo) = (String::new(), ["engine-room/src", "desktop/gw", "desktop/gateway.ps1"].map(|d| top.join(d)).to_vec());
        while let Some(p) = todo.pop() {
            if p.is_dir() { todo.extend(std::fs::read_dir(&p).unwrap().map(|e| e.unwrap().path())); continue; }
            if p.ends_with("manage/logs.rs") || p.to_string_lossy().contains("test") { continue; }
            // Only what goes into a log, or is the reason that a line there gives: no comments, no addresses.
            for l in String::from_utf8_lossy(&std::fs::read(&p).unwrap()).lines().filter(|l| !l.trim_start().starts_with("//") && !l.trim_start().starts_with('#')) { all.push_str(&l.to_lowercase()); all.push('\n'); }
        }
        for w in SAYS.iter().flat_map(|s| s.0) {
            // A task is called by its kind and a number (NewId in gateway.ps1).
            let is = match w.strip_prefix("task ").and_then(|k| k.strip_suffix('_')) { Some(k) => all.contains(&format!("new-task '{k}'")), None => all.lines().any(|l| (l.contains("log \"") || l.contains("line(") || l.contains("say") || l.contains("err") || l.contains("into()") || l.contains("no(") || l.contains("format!")) && has(l, w)) };
            assert!(is, "nobody writes \"{w}\"");
        }
    }
    #[test] fn a_log_that_cannot_be_read_is_said_so() {
        let h = crate::data::tests::home();
        assert_eq!(wrong(&h.0, 0), (vec![], vec!["front-door.log"]), "this program's own isn't there");
        h.write("logs/front-door.log", "2026-12-30 04:15:09Z x failed\n");
        std::fs::create_dir_all(h.0.join("logs/gateway.log")).unwrap();
        let (l, unread) = wrong(&h.0, 0);
        assert_eq!((l.len(), unread), (1, vec!["gateway.log"]));
    }
    #[test] fn the_same_kind_is_one_item_and_the_newest_is_first() {
        let n = Names::new(&[], vec![]);
        let (v, left) = kinds(&[l("job 1 failed: a"), Line { at: 2, text: "download d failed".into() }, Line { at: 3, text: "job 2 failed: b".into() }], &n);
        assert_eq!((v.len(), left, v[0]["times"].as_i64(), v[0]["at"].as_i64(), v[0]["lines"][0]["text"].as_str(), v[1]["times"].as_i64()), (2, 0, Some(2), Some(3), Some("job 2 failed: b"), Some(1)));
    }
}
