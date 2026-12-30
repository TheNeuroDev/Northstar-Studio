//! The engine room itself: which AI program has the graphics card, what waits for it, and what is being made.
//! One task (keeper.rs) decides, one step at a time, so two devices that press at once are simply one after the other.
pub mod card;
pub mod plan;
pub mod run;
pub mod spec;

use serde_json::{Value, json};

/// What something needs on the graphics card.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Need {
    Chat,
    Code,
    /// Code > Voice Control's own model.
    Freefall,
    /// The voice and the Chat model together.
    Talk,
    /// The image engine with this model (a name in models.json). Empty: any.
    Image(String),
    Voice,
    Music,
}
impl Need {
    /// The page's words for it.
    pub fn of(engine: &str, profile: &str) -> Option<Need> {
        Some(match engine { "llm" => Need::Chat, "code" => Need::Code, "freefall" => Need::Freefall, "talk" => Need::Talk, "image" => Need::Image(profile.into()), "voice" => Need::Voice, "music" => Need::Music, _ => return None })
    }
    pub fn engine(&self) -> &'static str { match self { Need::Chat => "llm", Need::Code => "code", Need::Freefall => "freefall", Need::Talk => "talk", Need::Image(_) => "image", Need::Voice => "voice", Need::Music => "music" } }
    pub fn profile(&self) -> Option<&str> { match self { Need::Image(p) if !p.is_empty() => Some(p), _ => None } }
    /// Runs on llama-server.
    pub fn talks(&self) -> bool { matches!(self, Need::Chat | Need::Code | Need::Freefall | Need::Talk) }
    pub fn write(&self) -> Value { json!({ "engine": self.engine(), "profile": self.profile() }) }
    pub fn read(v: &Value) -> Option<Need> { Need::of(v.get("engine")?.as_str()?, v.get("profile").and_then(Value::as_str).unwrap_or_default()) }
}
