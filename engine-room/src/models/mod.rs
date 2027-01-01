//! The models: where they lie, which one suits this computer, and what has to happen so that one is used. What fetches them is src\fetch.
pub mod about;
pub mod config;
pub mod files;
pub mod find;
pub mod fit;
pub mod gguf;
pub mod launch;
pub mod routes;
pub mod setup;
pub mod what;

use crate::{data::{downloads::{Download, Part}, json}, engines::card::Card};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// One thing to fetch, with everything it needs, and what to do once it is all here.
#[derive(Clone, Debug, Default)]
pub struct Order {
    /// For people: "Z-Image Turbo Q8".
    pub name: String,
    /// chat, image, edit, upscale, video, voice, music, tool or "" (only a file).
    pub feature: String,
    pub parts: Vec<Part>,
    /// What to do once all of it is here. An empty object: nothing.
    pub then: Value,
}
/// The folders that models live in. Settings and the store keep only the kind and the place inside it.
pub fn folder(root: &Path, kind: &str) -> Option<PathBuf> {
    Some(match kind {
        "llm" => root.join("models"),
        "image" => root.join("image-models"),
        "music" => root.join("audio").join("ace-step").join("checkpoints"), // ACE-Step looks for checkpoints\<name>\
        "voice" => root.join("audio").join("voice").join("models"),         // voice_server.py loads models\<variant>\
        "tool" => root.join("tools"),
        _ => return None,
    })
}
/// The whole path of a model file, or None when that isn't a plain place inside its folder.
pub fn place(root: &Path, kind: &str, rel: &str) -> Option<PathBuf> {
    let rel = rel.replace('\\', "/");
    if rel.is_empty() || rel.len() > 400 || rel.contains(['<', '>', ':', '"', '|', '?', '*']) || rel.chars().any(char::is_control) || rel.split('/').any(|p| p.is_empty() || p.ends_with('.') || p.ends_with(' ') || p.starts_with(' ')) { return None; }
    crate::files::inside(&folder(root, kind)?, &rel)
}
/// "<file>.done": this file arrived whole. The image engine and the page count only such files.
pub fn done(p: &Path) -> PathBuf { beside(p, "done") }
/// What the mark says: the file's checksum, in a second line whose it is (Part::from), and in a third what you say of it (labeled). The older
/// ones have only the first, or nothing.
pub fn mark(sha: &str, from: &str) -> String { if from.is_empty() { sha.into() } else { format!("{sha}\n{from}") } }
pub fn from(p: &Path) -> Vec<String> { std::fs::read_to_string(done(p)).ok().and_then(|m| Some(m.lines().nth(1)?.split_whitespace().take(4).map(str::to_string).collect())).unwrap_or_default() }
/// Your own label of a model that says nothing itself: uncensored (true) or censored. It stands in the mark, so it goes along when the model
/// gets another name, and goes with it when it is deleted.
pub fn labeled(p: &Path) -> Option<bool> { match std::fs::read_to_string(done(p)).ok()?.lines().nth(2)?.trim() { "uncensored" => Some(true), "censored" => Some(false), _ => None } }
/// None: no label any more. What else the mark says stays.
pub fn label(p: &Path, open: Option<bool>) -> Result<(), String> {
    let was = match std::fs::read_to_string(done(p)) { Ok(t) => t, Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(), Err(e) => return Err(e.to_string()) };
    let mut l = was.lines();
    let all = [l.next().unwrap_or_default(), l.next().unwrap_or_default(), match open { Some(true) => "uncensored", Some(false) => "censored", None => "" }].join("\n");
    crate::data::chats::write_whole(&done(p), all.trim_end().as_bytes()).map_err(|e| e.0)
}
/// "maker/name" out of a link to one of the two model sites. No other link is kept: it may hold more than its place.
pub fn repo_of(url: &str) -> Option<String> {
    let t = url.strip_prefix("https://")?;
    let mut p = t.strip_prefix("huggingface.co/").or_else(|| t.strip_prefix("modelscope.cn/models/")).or_else(|| t.strip_prefix("www.modelscope.cn/models/"))?.split(['/', '?', '#']);
    good_repo(&format!("{}/{}", p.next()?, p.next()?))
}
pub fn good_repo(t: &str) -> Option<String> { let (a, b) = t.split_once('/')?; let ok = |t: &str| !t.is_empty() && t.len() <= 100 && t.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)); (ok(a) && ok(b)).then(|| t.into()) }
pub fn is_here(p: &Path) -> bool { p.is_file() && done(p).is_file() }
pub fn beside(p: &Path, end: &str) -> PathBuf { let mut n = p.file_name().unwrap_or_default().to_os_string(); n.push("."); n.push(end); p.with_file_name(n) }
/// Does what an order said to do once all of it is here. Doing it twice changes nothing more.
pub fn carry_out(root: &Path, card: &Card, d: &Download) -> Result<(), String> {
    let t = |k: &str| json::text(d.then.get(k)).to_string();
    match t("do").as_str() {
        "" => return Ok(()),
        "use" => {
            let roles = d.used_by();
            let main = Some(t("main")).filter(|m| !m.is_empty()).ok_or("The model itself was never asked for, only files that go with it. Download it again.")?;
            config::use_model(root, card, &roles.iter().map(String::as_str).collect::<Vec<_>>(), &main, d.then.get("ctx").and_then(Value::as_u64))?;
        }
        "picture" | "upscale" | "sound" => setup::carry_out(root, &d.then)?,
        "tool" if t("name") == "llmfit" => config::tool(root, d.parts.first().map(|p| p.rel.as_str()).unwrap_or_default())?,
        what => return Err(format!("Northstar doesn't know how to set up \"{}\". A newer version does.", what.chars().take(40).collect::<String>())),
    }
    // Something that was skipped in setup is wanted after all.
    config::not_skipped(root, &d.feature)
}
