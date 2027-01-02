//! The models on this computer: where they lie, and what has to happen so that one is used. What fetches them is src\fetch.
pub mod config;
#[allow(dead_code)] // the model finders ask it, from the next steps on
pub mod fit;
#[allow(dead_code)]
pub mod gguf;
pub mod launch;

use crate::{data::downloads::{Download, Part}, files};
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
    files::inside(&folder(root, kind)?, &rel)
}
/// "<file>.done": this file arrived whole. The image engine and the page count only such files.
pub fn done(p: &Path) -> PathBuf { beside(p, "done") }
pub fn beside(p: &Path, end: &str) -> PathBuf { let mut n = p.file_name().unwrap_or_default().to_os_string(); n.push("."); n.push(end); p.with_file_name(n) }
/// Does what an order said to do once all of it is here.
pub fn carry_out(_: &Path, d: &Download) -> Result<(), String> {
    match crate::data::json::text(d.then.get("do")) { "" => Ok(()), what => Err(format!("Northstar doesn't know how to set up \"{}\". A newer version does.", what.chars().take(40).collect::<String>())) }
}
