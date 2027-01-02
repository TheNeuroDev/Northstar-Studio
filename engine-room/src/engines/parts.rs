//! What is still being installed: one small file per part in <Engine>\install, written by tools\install-parts.ps1 while the page
//! is in use already (desktop\tools\install-state.ps1 has the format). Nothing in here installs or downloads anything: that starts
//! only with a tick on the page.
use super::Need;
use crate::data::json;
use serde_json::Value;
use std::{path::Path, time::Duration};

#[derive(Clone, Debug, PartialEq)]
pub enum NotIn {
    /// It waits for its turn or is being installed right now: what needs it waits too.
    Coming(&'static str),
    /// It failed, was never brought up to date (`old`: files of an older Northstar that nobody has asked for since), and why, for the page.
    Failed(String),
}
fn label(key: &str) -> &'static str { match key { "llm" => "Chat", "image" => "Image and video", "voice" => "Voice", "music" => "Music", "clip" => "Clip", "cad" => "3D CAD", _ => "Code" } }
/// The parts whose programs this runs.
pub fn of(need: &Need) -> &'static [&'static str] {
    match need { Need::Chat | Need::Code | Need::Freefall => &["llm"], Need::Talk => &["llm", "voice"], Need::Image(_) => &["image"], Need::Voice => &["voice"], Need::Music => &["music"] }
}
pub fn not_added(key: &str) -> String { format!("{} isn't added yet. Add it in Settings > Add or remove features.", label(key)) }
pub fn soon(key: &str) -> String { format!("{} is still being installed. Try again when it is in.", label(key)) }

fn look(root: &Path, key: &'static str) -> Option<NotIn> {
    let f = root.join("install").join(format!("{key}.json"));
    for _ in 0..3 {
        match std::fs::read(&f) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None, // never asked for, or there since before the parts had files
            Ok(b) => if let Some((v, _)) = json::read(&b) {
                return match json::text(v.get("state")) { "waiting" | "running" => Some(NotIn::Coming(key)), "failed" => Some(NotIn::Failed(format!("{} could not be installed: {}", label(key), json::text(v.get("error"))))), "old" => Some(NotIn::Failed(not_added(key))), _ => None }; // old: here from an older Northstar, and nobody has asked for it since
            },
            Err(_) => {}
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    Some(NotIn::Coming(key)) // it is being written this moment: somebody is at it
}
/// The first of these parts that isn't in, or None. A part without a file, or left out, counts as in: whether its program is there is seen when it is started.
pub fn missing(root: &Path, keys: &[&'static str]) -> Option<NotIn> { keys.iter().find_map(|k| look(root, k)) }
/// A job for this waits at its place, and the others go on.
pub fn coming(root: &Path, need: &Need) -> bool { of(need).iter().any(|k| matches!(look(root, k), Some(NotIn::Coming(_)))) }

/// The page's words for what keeps an engine from starting: what is asked again by itself (installing), and what needs a person.
pub fn say(root: &Path, need: &Need) -> Option<(u16, Value)> {
    let keys: &[&'static str] = if *need == Need::Code { &["llm", "code"] } else { of(need) };
    Some(match missing(root, keys)? { NotIn::Coming(k) => (409, serde_json::json!({ "error": "installing", "part": k })), NotIn::Failed(t) => (503, serde_json::json!({ "error": t })) })
}

/// What is being installed right now and how far it is, for the page's first picture. The same words as the old gateway's Install-Line.
pub fn line(root: &Path) -> Option<String> {
    ["llm", "image", "voice", "music", "clip", "cad", "code"].iter().find_map(|k| {
        let (v, _) = json::read(&std::fs::read(root.join("install").join(format!("{k}.json"))).ok()?)?;
        if json::text(v.get("state")) != "running" { return None; }
        let (text, n) = (json::text(v.get("text")), |k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0));
        let far = if n("total") > 0.0 { format!(", {}%", (100.0 * n("done") / n("total")).floor().clamp(0.0, 100.0)) } else { String::new() };
        Some(format!("Installing {}{}{text}{far}", label(k), if text.is_empty() { "" } else { ": " }))
    })
}
