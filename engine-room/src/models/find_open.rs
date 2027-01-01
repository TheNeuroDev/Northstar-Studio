//! Censored or uncensored. The makers of most models taught them to refuse some things; others were made, or changed, so that they don't.
//! What can't be told from a model's name, its tags or who made it is not known, and the page says so.
use serde_json::Value;

pub struct Open { words: Option<regex_lite::Regex>, plain: Vec<String>, free: Vec<String> }
impl Open {
    /// `rules`: the part "open" of gw\picker-families.json.
    pub fn new(rules: &Value) -> Open {
        let r = rules.get("open");
        let list = |k: &str| r.and_then(|r| r.get(k)).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_ascii_lowercase).collect();
        Open { words: super::regex(crate::data::json::text(r.and_then(|r| r.get("words")))), plain: list("plain"), free: list("uncensored") }
    }
    pub fn says(&self, name: &str) -> bool { self.words.as_ref().is_some_and(|w| w.is_match(name)) }
    /// What is known of everything that this one makes ("Meta Llama" and "meta-llama" are the same).
    pub fn maker(&self, name: &str) -> Option<bool> { let n = name.trim().to_ascii_lowercase().replace(' ', "-"); if self.free.contains(&n) { Some(true) } else if self.plain.contains(&n) { Some(false) } else { None } }
    /// Some(false): censored. Some(true): uncensored. None: not known.
    /// `names`: everything it is called (its own name, its repo, its file, its tags). The first is "maker/name".
    pub fn of<'a>(&self, names: impl IntoIterator<Item = &'a str>) -> Option<bool> {
        let mut maker = None;
        for n in names {
            if self.says(n) { return Some(true); }
            maker.get_or_insert_with(|| n.split('/').next().unwrap_or_default());
        }
        self.maker(maker?)
    }
}
/// What the person chose last comes first, then what is not known, then the others. The order within each stays.
pub fn first(open: Option<bool>, want: bool) -> u8 { match open { Some(o) if o == want => 0, None => 1, Some(_) => 2 } }
