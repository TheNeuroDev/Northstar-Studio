//! Is Northstar all right (GET /api/v1/manage/health)? A few looks that take a moment, each a line for the page. Nothing is added up and no
//! folder is walked while somebody waits, and every disk in use is looked at (review problem 214). Also which engines are here, for the
//! end of the page (GET /api/v1/manage/health/engines).
use super::{Ask, Said, no, own, plain, storage};
use crate::{Door, data::{self, now}, engines::{self, Stage}, log, platform::{self, Program}};
use serde_json::{Value, json};
use std::{io::{Read, Seek, SeekFrom}, path::{Path, PathBuf}, sync::Arc, time::Duration};

/// When this program began.
pub struct Since(i64);
impl Default for Since { fn default() -> Since { Since(now()) } }

const GB: u64 = 1_000_000_000;
/// Below the first a disk is worth a look, below the second things begin to fail.
const LITTLE: u64 = 30 * GB;
const FULL: u64 = 5 * GB;
/// So much of the end of a log is read.
const TAIL: u64 = 128 * 1024;
/// A few errors in a day are ordinary: a site that was away, a picture that was stopped.
const MANY: usize = 20;

#[derive(Debug, PartialEq)]
struct Line { is: &'static str, text: String, more: String }
fn line(is: &'static str, text: impl Into<String>, more: impl Into<String>) -> Line { Line { is, text: text.into(), more: more.into() } }

pub async fn answer(door: &Arc<Door>, ask: &Ask<'_>) -> Said {
    if ask.post { return Err(no(405, "method")); }
    let d = door.clone();
    match ask.path {
        "health" => {}
        "health/engines" => return Ok(tokio::task::spawn_blocking(move || json!({ "engines": here(&d.settings.root) })).await.unwrap_or_default()),
        _ => return Err(no(404, "not found")),
    }
    let old = tokio::time::timeout(Duration::from_secs(5), door.ask("/gw/whoami")).await.ok().flatten().is_some();
    let mine = own(door, ask.who);
    let lines = tokio::task::spawn_blocking(move || look(&d, old, mine)).await.map_err(|_| no(500, "Northstar could not look after itself just now. Try again."))?;
    let root = &door.settings.root;
    // Whichever came last: an update writes the first, the installer the second.
    let updated = ["DEPLOYED.txt", "VERSION"].iter().filter_map(|f| std::fs::metadata(root.join(f)).and_then(|m| m.modified()).ok()).map(data::ms).max();
    Ok(json!({ "good": lines.iter().all(|l| l.is == "good"), "lines": lines.iter().map(|l| json!({ "is": l.is, "text": l.text, "more": l.more })).collect::<Vec<_>>(), "since": door.manage.since.0, "version": crate::VERSION, "commit": crate::COMMIT, "updated": updated }))
}
/// `mine`: it is the owner who looks. Who may change Northstar's files is for nobody else to know.
fn look(door: &Door, old: bool, mine: bool) -> Vec<Line> {
    let root = &door.settings.root;
    let mut l = room(&storage::disks(door).iter().map(|d| (d.name.as_str(), d.free)).collect::<Vec<_>>());
    if let Some(d) = &door.data { l.push(match d.counts() { Ok(c) => store(&c), Err(e) => line("bad", "Your chats and the gallery's list can't be read right now. Start Northstar again; if this stays, report it.", e.0) }); }
    if let Some(e) = &door.engines {
        let s = e.now();
        l.push(match (&s.trouble, s.stage) {
            (_, Stage::Stuck) => line("look", "The AI engine that is loaded doesn't answer. Free the graphics card at the top of the page, then use it again.", ""),
            (Some(t), _) if t.at.elapsed() < Duration::from_secs(86_400) => { let (text, more) = plain(&t.why, "An AI engine could not be used last time."); line("look", text, more) }
            _ => line("good", "The AI engines are in order.", ""),
        });
    }
    l.push(if old { line("good", "All parts of Northstar answer.", "") } else { line("bad", "A part of Northstar doesn't answer. It is started again by itself, so look once more in a minute.", "") });
    if mine {
        let all = std::iter::once(root.clone()).chain(door.data.iter().flat_map(|d| [&d.places.data, &d.places.chats, &d.places.studio, &d.places.pictures]).cloned());
        l.extend(open(all.collect(), platform::others_may_write));
    }
    let logs = root.join("logs");
    let day = now() - 86_400_000;
    let here = platform::local(day);
    // The front door writes the time of the world, the old gateway that of the clock on the wall.
    let mut wrong = errors(&tail(&logs.join("gateway.log")), &format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", here.year, here.month, here.day, here.hour, here.minute, here.second));
    wrong.extend(errors(&tail(&logs.join("front-door.log")), &log::at((day / 1000) as u64)));
    l.push(if wrong.len() > MANY { line("look", format!("Something went wrong {} times in the last day. If Northstar works as it should, there is nothing to do.", wrong.len()), wrong.iter().rev().take(8).rev().cloned().collect::<Vec<_>>().join("\n")) } else { line("good", "Hardly anything went wrong in the last day.", "") });
    let left = strays(&platform::programs(), root);
    if !left.is_empty() { l.push(line("look", format!("{} of Northstar's helper programs still {} from a job that is over. Restarting the computer ends {}.", left.len(), if left.len() == 1 { "runs" } else { "run" }, if left.len() == 1 { "it" } else { "them" }), left.join("\n"))); }
    l
}
/// Folders that other accounts of this computer may change. Who can change a program there has it run as you.
fn open(all: Vec<PathBuf>, may: impl Fn(&Path) -> bool) -> Option<Line> {
    let mut l: Vec<PathBuf> = Vec::new();
    for p in all { if !l.iter().any(|o| p.starts_with(o)) && p.is_dir() && may(&p) { l.push(p); } }
    let which = match l.len() { 0 => return None, 1 => "this folder", _ => "each of these folders" };
    Some(line("look", "Other accounts on this computer can change Northstar's files.", format!("In Windows, right-click {which}, choose Properties, Security and Advanced, turn off inheritance and remove \"Users\", \"Authenticated Users\" and \"Everyone\":\n{}", l.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n"))))
}
fn room(disks: &[(&str, u64)]) -> Vec<Line> {
    let low: Vec<Line> = disks.iter().filter(|(_, free)| *free < LITTLE).map(|(name, free)| {
        let has = if *free < GB { "less than 1 GB".to_string() } else { format!("only {} GB", free / GB) };
        if *free < FULL { line("bad", format!("{name} has {has} left. Northstar can't save anything new when it is full. Free some space."), "") } else { line("look", format!("{name} has {has} left. A model can take more than that."), "") }
    }).collect();
    if low.is_empty() { vec![line("good", if disks.len() > 1 { "There is enough room on every disk." } else { "There is enough room on the disk." }, "")] } else { low }
}
/// The store: what it has to tell, and whether there is a way in when this computer's own is lost (that comes with the encrypted store).
fn store(c: &Value) -> Line {
    let told: Vec<&str> = c.get("notices").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
    if !told.is_empty() { return line("look", "Northstar has something to tell you about your saved chats and pictures.", told.join("\n")); }
    if matches!(c.get("recovery").and_then(Value::as_str), Some("none" | "unchecked")) { return line("look", "There is no checked recovery code for your data yet. Without one it can't be opened when Windows forgets its key.", ""); }
    line("good", "Your chats, memory and the gallery's list are safe.", "")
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
/// What went wrong since then. A job that somebody stopped, and a caller who may not come in, are not wrong.
fn errors(log: &str, since: &str) -> Vec<String> {
    log.lines().filter(|l| l.get(..19).is_some_and(|t| t.starts_with("20") && t >= since.get(..19).unwrap_or(since))).filter(|l| {
        let low = l.to_lowercase();
        ["error", "failed", "timed out", "never arrived", "did not", "could not", "broke off"].iter().any(|w| low.contains(w)) && !low.contains("cancel") && !low.contains(" refused ")
    }).map(str::to_string).collect()
}
/// Helpers out of Northstar's own folder whose job is gone. The same program from anywhere else is somebody else's (review problem 226).
fn strays(all: &[Program], root: &Path) -> Vec<String> {
    let homes: Vec<Vec<String>> = [root.to_path_buf(), std::fs::canonicalize(root).unwrap_or_else(|_| root.into())].iter().map(|r| engines::old::parts(r)).collect();
    all.iter().filter(|p| ["ffmpeg", "yt-dlp"].contains(&p.name.to_lowercase().trim_end_matches(".exe")) && homes.iter().any(|h| engines::old::parts(&p.path).starts_with(h)) && !all.iter().any(|x| x.pid == p.parent)).map(|p| format!("{} ({})", p.name, p.pid)).collect()
}

/* ---- which engines are here ---- */
fn here(root: &Path) -> Vec<Value> {
    super::parts::ALL.iter().filter_map(|f| {
        let dir = f.dirs.iter().map(|d| root.join(d)).find(|d| d.is_dir())?;
        Some(json!({ "key": f.key, "name": f.name, "by": { "name": f.by.0, "url": f.by.1 }, "version": version(root, &dir, f.key), "path": dir.display().to_string() }))
    }).collect()
}
/// Its version, where that is written down. "": it isn't.
fn version(root: &Path, dir: &Path, key: &str) -> String {
    // Python writes a folder "name-1.2.3.dist-info" for everything that is installed.
    let python = |name: &str| {
        let lib = dir.join(".venv").join("Lib").join("site-packages");
        data::list(&lib).unwrap_or_default().iter().find_map(|p| Some(p.file_name()?.to_str()?.to_lowercase().strip_prefix(name)?.strip_prefix('-')?.strip_suffix(".dist-info")?.to_string())).unwrap_or_default()
    };
    match key {
        "voice" => python("chatterbox_tts"),
        "cad" => python("cadquery"),
        "clip" => python("autoclip"),
        "music" => std::fs::read_to_string(dir.join("pyproject.toml")).ok().and_then(|t| t.lines().find_map(|l| Some(l.trim().strip_prefix("version")?.trim().strip_prefix('=')?.trim().trim_matches(['"', '\'']).to_string()))).unwrap_or_default(),
        // It writes its build into its log at every start. A newer program that hasn't run yet says nothing.
        "llm" => {
            let log = root.join("logs").join("llama-server.log");
            let at = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
            if at(&log) < at(&dir.join(format!("llama-server{}", std::env::consts::EXE_SUFFIX))) { return String::new(); }
            let mut head = Vec::new();
            let _ = std::fs::File::open(&log).and_then(|f| f.take(16 * 1024).read_to_end(&mut head));
            let t = String::from_utf8_lossy(&head).into_owned();
            regex_lite::Regex::new(r"\b(?:build|version):\s*(\d{3,6})\b").ok().and_then(|r| r.captures(&t).and_then(|c| c.get(1).map(|m| format!("b{}", m.as_str())))).unwrap_or_default()
        }
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;
    use crate::data::tests::home;
    #[test]
    fn every_disk_is_looked_at() { // review problem 214
        assert_eq!(room(&[("C:", 100 * GB), ("D:", 31 * GB)]).iter().map(|l| l.is).collect::<Vec<_>>(), ["good"]);
        let l = room(&[("C:", 100 * GB), ("D:", 12 * GB), ("E:", GB / 2)]);
        assert_eq!(l.iter().map(|l| l.is).collect::<Vec<_>>(), ["look", "bad"]);
        assert!(l[0].text.starts_with("D: has only 12 GB left.") && l[1].text.starts_with("E: has less than 1 GB left."));
    }
    #[test]
    fn who_else_can_change_northstar() {
        let h = home();
        for d in ["Engine/data", "Chats", "Studio"] { std::fs::create_dir_all(h.0.join(d)).unwrap(); }
        let all = || ["Engine", "Engine/data", "Chats", "Studio", "Studio", "none"].iter().map(|d| h.0.join(d)).collect::<Vec<_>>();
        assert_eq!(open(all(), |_| false), None);
        let l = open(all(), |p| !p.ends_with("Chats")).unwrap();
        assert_eq!((l.is, l.text.as_str(), l.more.lines().skip(1).map(PathBuf::from).collect::<Vec<_>>()), ("look", "Other accounts on this computer can change Northstar's files.", vec![h.0.join("Engine"), h.0.join("Studio")]), "each once, and not what lies inside another");
        assert!(l.more.contains("each of these folders") && open(all(), |p| p.ends_with("Chats")).unwrap().more.contains("right-click this folder"));
    }
    #[test]
    fn only_northstars_own_leftovers() { // review problem 226
        let p = |pid, parent, path: &str| Program { pid, parent, name: path.rsplit('\\').next().unwrap_or_default().into(), path: path.into() };
        let all = [p(1, 0, "C:\\Northstar\\Engine\\tools\\ffmpeg\\bin\\ffmpeg.exe"), p(2, 0, "C:\\Program Files\\obs\\ffmpeg.exe"), p(3, 9, "C:\\Northstar\\Engine\\clip\\.venv\\Scripts\\yt-dlp.exe"), p(4, 5, "c:\\northstar\\engine\\tools\\ffmpeg\\bin\\ffmpeg.exe"), p(5, 0, "C:\\Northstar\\Engine\\clip\\.venv\\Scripts\\python.exe"), p(6, 0, "C:\\Northstar\\Engine2\\ffmpeg.exe"), p(7, 0, "")];
        assert_eq!(strays(&all, Path::new("C:\\Northstar\\Engine")), ["ffmpeg.exe (1)", "yt-dlp.exe (3)"], "not another program's, and not one whose job still runs");
    }
    #[test]
    fn what_went_wrong_in_a_day() {
        let l = "ed line 2026-12-30 Error\n2026-12-29 08:00:00 error long ago\n2026-12-30 09:00:00 music failed: no\n2026-12-30 09:00:01 clip failed: Cancelled.\n2026-12-30 09:00:02 all is well\n2026-12-30 09:00:03Z refused GET /x: could not tell\n2026-12-30 09:00:04Z a site did not answer\n\u{e9}";
        assert_eq!(errors(l, "2026-12-30 01:00:00").len(), 2);
        assert_eq!(errors(l, "2026-12-30 01:00:00Z").len(), 2);
        let h = home();
        h.write("a.log", "x".repeat(300_000) + "\n2026-12-30 09:00:00 failed\n");
        assert!(tail(&h.0.join("a.log")).len() == TAIL as usize && errors(&tail(&h.0.join("a.log")), "2026").len() == 1 && tail(&h.0.join("none")).is_empty());
    }
    #[test]
    fn what_the_store_has_to_say() {
        assert_eq!(store(&json!({ "notices": [] })).is, "good");
        assert_eq!((store(&json!({ "notices": [], "recovery": "checked" })).is, store(&json!({ "notices": [], "recovery": "none" })).is), ("good", "look"));
        let l = store(&json!({ "notices": ["The database was damaged (database: x)."], "recovery": "checked" }));
        assert!(l.is == "look" && l.more.contains("damaged") && !l.text.contains("database"), "raw words are details: review problem 180");
    }
    #[test]
    fn versions_from_what_is_written_down() {
        let h = home();
        let root = h.0.join("Engine");
        for (f, t) in [("cad/.venv/Lib/site-packages/cadquery-2.8.0.dist-info/METADATA", ""), ("cad/.venv/Lib/site-packages/cadquery_ocp-7.9.dist-info/METADATA", ""), ("audio/ace-step/pyproject.toml", "[project]\nname = \"ace-step\"\nversion = \"1.5.1\"\n"), (&format!("llama.cpp/llama-server{}", std::env::consts::EXE_SUFFIX), "x"), ("logs/llama-server.log", "load\nbuild: 12939 (abc) with X\n"), ("sd/x", "x")] { h.write(&format!("Engine/{f}"), t); }
        let l = here(&root);
        assert_eq!(l.iter().map(|e| format!("{} {}", e["key"].as_str().unwrap(), e["version"].as_str().unwrap())).collect::<Vec<_>>(), ["llm b12939", "image ", "music 1.5.1", "cad 2.8.0"]);
        assert!(l[0]["path"].as_str().unwrap().ends_with("llama.cpp"));
    }
}
