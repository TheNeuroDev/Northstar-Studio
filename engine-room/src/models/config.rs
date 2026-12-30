//! The settings files that say which model is used (config\*.json).
use crate::data::read_file;
use std::path::Path;

/// Does a settings file name this model file? Then it is in use, and nothing that cleans up may delete it.
pub fn named(root: &Path, rel: &str) -> bool {
    let name = rel.rsplit(['/', '\\']).next().unwrap_or(rel).to_lowercase();
    // One that can't be read might name it.
    ["chat-model.json", "code-model.json", "freefall-model.json", "models.json"].iter().any(|f| match read_file(&root.join("config").join(f)) { Ok(None) => false, Ok(Some(b)) => String::from_utf8_lossy(&b).to_lowercase().contains(&name), Err(_) => true })
}
