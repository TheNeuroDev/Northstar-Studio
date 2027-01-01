//! The models: where they lie, which one suits this computer, and what has to happen so that one is used. What fetches them is src\fetch.
pub mod config;
pub mod files;
pub mod find;
pub mod fit;
pub mod gguf;
pub mod launch;
pub mod notes;
pub mod routes;
pub mod setup;
pub mod tags;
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
    /// Uncensored or not, as far as its name and its maker say.
    pub open: Option<bool>,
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
pub fn is_here(p: &Path) -> bool { p.is_file() && done(p).is_file() }
pub fn beside(p: &Path, end: &str) -> PathBuf { let mut n = p.file_name().unwrap_or_default().to_os_string(); n.push("."); n.push(end); p.with_file_name(n) }
/// Does what an order said to do once all of it is here. Doing it twice changes nothing more.
pub fn carry_out(root: &Path, card: &Card, d: &Download) -> Result<(), String> {
    let t = |k: &str| json::text(d.then.get(k)).to_string();
    // The label in Manage is about the model itself, not about what comes along with it.
    let main = Some(t("main")).filter(|m| !m.is_empty());
    if let Some(p) = d.parts.iter().find(|p| main.as_ref().is_none_or(|m| *m == p.rel)).filter(|p| matches!(p.kind.as_str(), "llm" | "image")) { notes::came(root, &p.kind, &p.rel, d.then.get("open").and_then(Value::as_bool))?; }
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
