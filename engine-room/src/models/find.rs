//! Finds models for this computer, on Hugging Face or ModelScope: picture, editing, upscale, video, music and voice models searched live
//! by the rules in gw\picker-families.json and gw\picker-audio.json, and Chat and Code models from llmfit's list. Only the search words go
//! out; the card, the memory and the disk are looked at here. Asked with GET /gw/picker, /gw/models/fit and /gw/models/hf. An answer is
//! kept for a day, and a pick turns into an `Order` only as long: so the page can't name any other file.
#[path = "find_language.rs"]
pub mod language;
#[path = "find_open.rs"]
mod open;
#[path = "find_site.rs"]
mod site;
#[path = "find_sound.rs"]
mod sound;
#[path = "find_studio.rs"]
mod studio;
#[cfg(test)]
#[path = "find_test.rs"]
mod tests;

use super::{Order, config, fit::{self, Fits, Room, Runs, Stages}, is_here, place, tags};
use crate::{data::{downloads::Part, json, read_file}, engines::parts, fetch::net::{Fail, Net}, files, log, platform};
use serde_json::{Map, Value, json};
use site::{Get, Place, Repo, Site};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicU32, Ordering::Relaxed}}, time::{Duration, Instant}};

const GB: f64 = 1_073_741_824.0;
const DAY: Duration = Duration::from_secs(24 * 3600);
/// A search in which a site dropped out is looked at once more soon.
const HALF: Duration = Duration::from_secs(300);
const SEARCH: Duration = Duration::from_secs(60);
const LATE: &str = "This result has expired. Search again.";

/// A pattern of a rules file. It never looks at big or small letters: Windows' own names don't either.
fn regex(p: &str) -> Option<regex_lite::Regex> { if p.is_empty() { return None; } regex_lite::RegexBuilder::new(p).case_insensitive(true).build().map_err(|e| log::line(&format!("the rules of the model finders: {e}"))).ok() }

/// The two questions to the fit rule (fit.rs). A test puts in its own.
#[derive(Clone, Copy)]
pub struct Judge { pub picture: fn(Room, Stages, u64) -> Fits, pub together: fn(Room, u64, u64) -> Fits }
/// One file of a pick, and where it goes.
#[derive(Clone, Debug)]
struct Piece { slot: String, repo: String, rev: String, path: String, bytes: u64, sha: String, kind: &'static str, rel: String }
#[derive(Clone, Debug)]
struct Pick {
    /// What the page gets of it.
    shown: Map<String, Value>,
    name: String, feature: String, place: Place, files: Vec<Piece>, then: Value, /// So much of the disk stays free.
    spare: u64, /// `bytes` is what still has to come, not all of it (music and voice, as always).
    left_only: bool, languages: Vec<String>, open: Option<bool>,
}
/// The fields that every pick has, whatever it is for.
fn fields(put: &mut impl FnMut(&str, Value), f: &Fits, room: Room, r: &Repo, today: i64, gated: bool, open: Option<bool>) {
    put("bytes", Value::Null); put("left", Value::Null); // filled in when it is sent
    put("need_gb", json!(tenth(f.card)));
    put("fit", if room.card == 0 { "unknown" } else { match f.runs { Runs::Well => "fits", Runs::Slowly => "tight", Runs::No => "big" } }.into());
    put("disk_ok", true.into());
    put("license", r.license.as_str().into()); put("nc", (r.tied || studio::noncommercial(&r.license)).into()); put("gated", gated.into()); put("downloads", r.downloads.into());
    put("updated", r.updated.clone()); put("new", studio::is_new(r, today).into()); put("uploader", r.id.split('/').next().unwrap_or_default().into());
    put("runs", f.runs.word().into()); put("why", f.why.as_str().into()); put("open", json!(open));
}
fn tenth(bytes: u64) -> f64 { (bytes as f64 / GB * 10.0).round() / 10.0 }

struct Kept { at: Instant, place: Option<Place>, families: Vec<Value>, picks: Vec<Pick>, error: String, whole: bool }
impl Kept { fn fresh(&self) -> bool { self.at.elapsed() < if self.whole { DAY } else { HALF } } }
struct Rated { at: Instant, list: Option<std::time::SystemTime>, system: Value, models: Vec<language::Model> }

type Free = Box<dyn Fn(&Path) -> Option<u64> + Send + Sync>;
type Rooms = Box<dyn Fn(&str) -> Option<Room> + Send + Sync>;
type Turn = Arc<(tokio::sync::Mutex<()>, AtomicU32)>;
pub struct Finder {
    root: PathBuf,
    get: Get,
    net: Option<Arc<Net>>,
    /// What this computer has for a feature. None: that one can't run here at all.
    rooms: Rooms,
    judge: Judge,
    rule: language::Rule,
    free: Free,
    /// The longest that one search takes.
    within: Duration,
    /// Feature: its last search.
    kept: Mutex<HashMap<String, Kept>>,
    /// Picks from "Use my own", by their id.
    own: Mutex<HashMap<String, (Instant, Pick)>>,
    rated: Mutex<HashMap<String, Rated>>,
    /// Two asks for the same thing at once: the second waits for the first and takes its answer. The number says how many searches ended.
    busy: Mutex<HashMap<String, Turn>>,
}
type Said = (u16, Value);
fn no(code: u16, text: impl Into<String>) -> Said { (code, json!({ "error": text.into() })) }
/// One field of an address' query.
fn field(query: &str, name: &str) -> String { query.split('&').filter_map(|p| p.split_once('=')).find(|(k, _)| *k == name).and_then(|(_, v)| files::decode(&v.replace('+', " "))).unwrap_or_default() }

impl Finder {
    pub fn new(root: &Path, net: Arc<Net>, room: Room) -> Finder {
        let n = net.clone();
        Finder { net: Some(net), ..Finder::with(root, Arc::new(move |url| { let n = n.clone(); Box::pin(async move { n.json(&url, "Finding models").await }) }), room, Judge { picture: fit::picture, together: fit::together }) }
    }
    fn with(root: &Path, get: Get, room: Room, judge: Judge) -> Finder { Finder { root: root.into(), get, net: None, rooms: Box::new(move |_| Some(room)), judge, rule: language::coarse, free: Box::new(|_| None), within: SEARCH, kept: Mutex::default(), own: Mutex::default(), rated: Mutex::default(), busy: Mutex::default() } }
    /// How much of the disk is free where a folder is. Without it no pick is refused for want of space.
    pub fn free(self, f: impl Fn(&Path) -> Option<u64> + Send + Sync + 'static) -> Finder { Finder { free: Box::new(f), ..self } }
    /// Not every engine runs on every card: what there is for "chat", "image", "edit", "upscale", "video", "voice" or "music".
    pub fn rooms(self, f: impl Fn(&str) -> Option<Room> + Send + Sync + 'static) -> Finder { Finder { rooms: Box::new(f), ..self } }
    /// fit.rs' rule for language models.
    pub fn language(self, rule: language::Rule) -> Finder { Finder { rule, ..self } }

    /// GET /gw/picker, /gw/models/fit and /gw/models/hf. `query` is what stands behind the "?".
    pub async fn answer(&self, path: &str, query: &str) -> Said {
        match path {
            "/gw/picker" => self.picker(query).await,
            "/gw/models/fit" => self.fit(query).await,
            "/gw/models/fit/here" => (200, self.sizes()),
            "/gw/models/fit/weekly" => (200, json!({ "weekly": language::weekly(&self.root), "listed": listed(std::fs::metadata(language::folder(&self.root).join("catalog.json")).ok().and_then(|m| m.modified().ok())) })),
            "/gw/models/hf" => self.hf(&field(query, "repo")).await,
            _ => no(404, "not found"),
        }
    }
    fn northstar(&self) -> Map<String, Value> { read_file(&self.root.join("config").join("northstar.json")).ok().flatten().and_then(|b| json::read(&b)).and_then(|(v, _)| if let Value::Object(o) = v { Some(o) } else { None }).unwrap_or_default() }
    fn open_first(&self) -> bool { self.northstar().get("openModels") == Some(&Value::Bool(true)) }
    /// Uncensored (true) or Censored: the last choice counts for every kind of model.
    pub fn remember(&self, open: bool) -> Result<(), String> { config::change(&self.root, "northstar.json", |c| { c.insert("openModels".into(), open.into()); Ok(()) }) }
    /// What the address of a file says of it: Hugging Face's has the maker and the model in it.
    pub fn open_of(&self, url: &str) -> Option<bool> {
        let mut p = url.strip_prefix("https://huggingface.co/")?.split(['/', '?', '#']);
        let repo = format!("{}/{}", p.next()?, p.next()?);
        if !site::is_repo(&repo) { return None; }
        let file = url.split(['?', '#']).next().and_then(|u| u.rsplit('/').next()).unwrap_or_default();
        open::Open::new(&self.studio()).of([repo.as_str(), file])
    }
    fn skipped(&self) -> Vec<String> { match self.northstar().get("skipped") { Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string).collect(), Some(Value::String(s)) if !s.is_empty() => vec![s.clone()], _ => Vec::new() } }
    /// A rules file as it lies in the Engine folder, else the one that this program was built with.
    fn rules(&self, name: &str, built: &str) -> Value { read_file(&self.root.join("gw").join(name)).ok().flatten().and_then(|b| json::read(&b)).map(|v| v.0).filter(Value::is_object).or_else(|| serde_json::from_str(built).ok()).unwrap_or_default() }
    fn studio(&self) -> Value { self.rules("picker-families.json", include_str!("../../../desktop/gw/picker-families.json")) }
    fn sound(&self) -> Value { self.rules("picker-audio.json", include_str!("../../../desktop/gw/picker-audio.json")) }
    fn turn(&self, what: &str) -> Turn { match self.busy.lock() { Ok(mut b) => b.entry(what.into()).or_default().clone(), Err(_) => Arc::default() } }

    // ---- Studio ----
    async fn picker(&self, query: &str) -> Said {
        let feature = field(query, "feature");
        let rules = if matches!(feature.as_str(), "music" | "voice") { self.sound() } else { self.studio() };
        let families = || rules.get("families").and_then(Value::as_array).into_iter().flatten().filter(|f| json::text(f.get("feature")) == feature);
        let sounds = matches!(feature.as_str(), "music" | "voice");
        if !sounds && families().next().is_none() { return no(400, "No model families are defined for this feature in gw\\picker-families.json."); }
        if (self.rooms)(&feature).is_none() { return (200, json!({ "source": "none", "vram_gb": 0, "free": 0, "families": [], "picks": [], "skipped": self.skipped(), "open_first": self.open_first(), "error": "Not supported by the GPU in this PC." })); }
        let repo = field(query, "repo");
        if !repo.is_empty() && !sounds {
            let Some(repo) = pasted(&repo) else { return no(400, "Enter a model page link, such as https://huggingface.co/owner/name.") };
            let family = field(query, "family");
            if !families().any(|f| json::text(f.get("id")) == family) { return no(400, "Select the model type."); }
            let k = self.search(&feature, &rules, Some((&family, &repo))).await;
            if let Ok(mut own) = self.own.lock() { own.retain(|_, (t, _)| t.elapsed() < DAY); if own.len() < 2000 { own.extend(k.picks.iter().map(|p| (json::text(p.shown.get("id")).to_string(), (k.at, p.clone())))); } }
            return self.show(&feature, &k, false, false);
        }
        let turn = self.turn(&feature);
        let ended = turn.1.load(Relaxed);
        let again = !field(query, "refresh").is_empty();
        let _mine = turn.0.lock().await;
        // Somebody else's search ended while this one waited: its answer is new enough, also for "Search again".
        if (!again || turn.1.load(Relaxed) != ended) && let Ok(k) = self.kept.lock() && let Some(k) = k.get(&feature).filter(|k| k.fresh()) { return self.show(&feature, k, true, true); }
        let k = self.search(&feature, &rules, None).await;
        turn.1.fetch_add(1, Relaxed);
        let r = self.show(&feature, &k, false, true);
        // No site answered: the picks of the last search can still be installed, and the next ask looks again.
        if k.place.is_some() && let Ok(mut all) = self.kept.lock() { all.insert(feature, k); }
        r
    }
    async fn search(&self, feature: &str, rules: &Value, only: Option<(&str, &str)>) -> Kept {
        let until = tokio::time::Instant::now() + self.within;
        let probe = match feature { "voice" => "ResembleAI/chatterbox-turbo", "music" => "ACE-Step/Ace-Step1.5", _ => "stabilityai/stable-diffusion-xl-base-1.0" };
        let room = (self.rooms)(feature).unwrap_or(Room { card: 0, ram: 0 });
        let mut said: Option<Fail> = None;
        for at in [Place::HuggingFace, Place::ModelScope] {
            let site = Site::new(at, self.get.clone(), until);
            match tokio::time::timeout(Duration::from_secs(20), site.try_it(probe)).await.unwrap_or_else(|_| Err(Fail::passing(""))) {
                Err(f) => { if said.is_none() { said = Some(f); } continue; }
                Ok(()) => {
                    let today = crate::data::now() / 86_400_000;
                    let l = sound::Look { room, judge: self.judge, today };
                    let (families, picks) = match feature { "music" => sound::music(&site, rules, &l).await, "voice" => sound::voice(&site, rules, &l).await, _ => studio::look(&site, rules, &studio::Look { feature, room, judge: self.judge, today, only }).await };
                    return Kept { at: Instant::now(), place: Some(at), families, picks, error: String::new(), whole: site.trouble().is_none() };
                }
            }
        }
        // The makers' own files are written down in the rules, so they are there also when no model site answers.
        let today = crate::data::now() / 86_400_000;
        let (families, picks) = studio::made(rules, &studio::Look { feature, room, judge: self.judge, today, only });
        if !picks.is_empty() { return Kept { at: Instant::now(), place: Some(Place::GitHub), families, picks, error: String::new(), whole: false }; }
        // Not reached, or reached and refused: two things, and a person does something else about each.
        let error = match said { Some(f) if f.code != "connection" => format!("Unexpected response from Hugging Face: {}", f.say), _ => "Hugging Face and ModelScope are unreachable. Check the internet connection and retry.".into() };
        let families = if matches!(feature, "music" | "voice") { sound::names(rules, feature) } else { rules.get("families").and_then(Value::as_array).into_iter().flatten().filter(|f| json::text(f.get("feature")) == feature).map(|f| studio::about(f, Some(""))).collect() };
        Kept { at: Instant::now(), place: None, families, picks: Vec::new(), error, whole: false }
    }
    /// `mark`: this is the whole search, so three of them get a tag (tags.rs). A model that the person named needs none.
    fn show(&self, feature: &str, k: &Kept, cached: bool, mark: bool) -> Said {
        let want = self.open_first();
        let kind = match feature { "music" => "music", "voice" => "voice", _ => "image" };
        let free = super::folder(&self.root, kind).and_then(|f| (self.free)(&f)).unwrap_or(0);
        let mut seen = HashMap::new();
        let mut picks: Vec<&Pick> = k.picks.iter().collect();
        picks.sort_by_key(|p| open::first(p.open, want));
        let mut picks: Vec<Value> = picks.into_iter().map(|p| {
            let left: u64 = p.files.iter().filter(|f| !*seen.entry(f.rel.as_str()).or_insert_with(|| self.here(f))).map(|f| f.bytes).sum();
            let mut o = p.shown.clone();
            o.insert("bytes".into(), if p.left_only { left } else { p.files.iter().map(|f| f.bytes).sum() }.into());
            o.insert("left".into(), left.into());
            o.insert("disk_ok".into(), (free == 0 || left + p.spare <= free).into());
            o.insert("source".into(), p.place.word().into());
            o.insert("link".into(), p.place.page(json::text(o.get("repo"))).into());
            let takes = tags::takes(feature, &Value::Object(o.clone()));
            o.insert("takes".into(), takes);
            Value::Object(o)
        }).collect();
        if mark { tags::studio(feature, &mut picks); }
        let mut o = json!({ "source": k.place.map_or("none", Place::word), "vram_gb": tenth((self.rooms)(feature).map_or(0, |r| r.card)), "free": free, "families": k.families, "picks": picks, "skipped": self.skipped(), "open_first": want });
        let mut put = |n: &str, v: Value| { if let Some(o) = o.as_object_mut() { o.insert(n.into(), v); } };
        if cached { put("cached", true.into()); }
        if !k.error.is_empty() { put("error", k.error.as_str().into()); }
        if k.place == Some(Place::GitHub) { put("note", "Hugging Face and ModelScope are not responding. Showing only files from the developers' own pages.".into()); }
        if kind != "image" {
            put("engine", self.engine(kind).into()); put("own", false.into()); put("install", "/gw/picker/install-audio".into());
            put("note", if kind == "voice" { "Voice uses Chatterbox and its official models. Sizes show the remaining download." } else { "Music uses ACE-Step 1.5 and its official models. Each includes the largest compatible song planner, the VAE and the text encoder. Sizes show the remaining download." }.into());
        }
        (200, o)
    }
    /// Here, and as big as it should be: another version of it has another size. ACE-Step's and Chatterbox's own downloads leave no mark.
    fn here(&self, f: &Piece) -> bool { place(&self.root, f.kind, &f.rel).is_some_and(|p| (f.kind != "image" || is_here(&p)) && std::fs::metadata(&p).is_ok_and(|m| m.is_file() && (f.bytes == 0 || m.len() == f.bytes))) }
    /// Is the engine in? A tick on the page's features step puts it in; here only its model is chosen. While it comes in, its folder can be there already.
    fn engine(&self, kind: &'static str) -> bool {
        let a = self.root.join("audio");
        !matches!(parts::missing(&self.root, &[kind]), Some(parts::NotIn::Coming(_))) && if kind == "voice" { a.join("voice").join(".venv").join(platform::PYTHON).is_file() } else { a.join("ace-step").join(".venv").is_dir() }
    }

    /// POST /gw/picker/install and /install-audio: what to fetch for a pick, and what to do once it is here. The id "tool|llmfit" is llmfit.
    pub async fn order(&self, id: &str, body: &Value) -> Result<Order, (u16, String)> {
        let no = |code: u16, t: &str| Err((code, t.to_string()));
        if id.len() > 800 { return no(404, LATE); }
        if id == "tool|llmfit" { return self.llmfit().await; }
        let kept = self.kept.lock().ok().and_then(|k| k.values().filter(|k| k.at.elapsed() < DAY).flat_map(|k| &k.picks).find(|p| json::text(p.shown.get("id")) == id).cloned());
        let Some(p) = kept.or_else(|| self.own.lock().ok()?.get(id).filter(|(t, _)| t.elapsed() < DAY).map(|(_, p)| p.clone())) else { return no(404, LATE) };
        let mut then = p.then;
        if matches!(p.feature.as_str(), "music" | "voice") {
            let key = if p.feature == "voice" { "voice" } else { "music" };
            if !self.engine(key) { return no(409, &if matches!(parts::missing(&self.root, &[key]), Some(parts::NotIn::Coming(_))) { parts::soon(key) } else { parts::not_added(key) }); }
            if !p.languages.is_empty() {
                let l = match body.get("language") { None | Some(Value::Null) => "en", Some(v) => match v.as_str() { Some("") => "en", Some(l) => l, None => "?" } };
                if !p.languages.iter().any(|x| x == l) { return no(400, "Select a listed language."); }
                if let Some(t) = then.as_object_mut() { t.insert("language".into(), l.into()); }
            }
        }
        let mut parts = Vec::new();
        for f in &p.files {
            if place(&self.root, f.kind, &f.rel).is_none() { return Err((400, format!("This model contains a file name that Windows does not support: {}", f.path.chars().take(120).collect::<String>()))); }
            parts.push(Part { url: p.place.file(&f.repo, &f.rev, &f.path), kind: f.kind.into(), rel: f.rel.clone(), bytes: Some(f.bytes).filter(|b| *b > 0), sha: f.sha.clone(), ..Part::default() });
        }
        // A pick brings a skipped feature back: its tab shows again.
        if self.skipped().contains(&p.feature) && let Err(e) = config::change(&self.root, "northstar.json", |c| { if let Some(Value::Array(a)) = c.get_mut("skipped") { a.retain(|s| s.as_str() != Some(&p.feature)); } else { c.shift_remove("skipped"); } Ok(()) }) { log::line(&format!("the skipped features: {e}")); }
        Ok(Order { name: p.name, feature: p.feature, parts, then, open: p.open })
    }

    // ---- Chat and Code ----
    fn chat_room(&self) -> Room { (self.rooms)("chat").unwrap_or(Room { card: 0, ram: 0 }) }
    async fn hf(&self, repo: &str) -> Said {
        if !site::is_repo(repo) { return no(400, "repo must look like owner/name."); }
        match Site::new(Place::HuggingFace, self.get.clone(), tokio::time::Instant::now() + Duration::from_secs(45)).repo(repo).await { Ok(r) => (200, language::listing(repo, &r)), Err(f) => no(502, f.say) }
    }
    async fn fit(&self, query: &str) -> Said {
        let use_ = field(query, "use");
        if !use_.is_empty() && !language::USES.contains(&use_.as_str()) { return no(400, format!("use must be one of {}.", language::USES.join(", "))); }
        let Some(exe) = language::program(&self.root) else { return (200, json!({ "installed": false, "models": [], "open_first": self.open_first() })) };
        let turn = self.turn("fit");
        let _mine = turn.0.lock().await;
        let list = language::folder(&self.root).join("catalog.json");
        if language::weekly(&self.root) && !language::own_list() && language::age(&list).is_none_or(|a| a > 7 * DAY) && language::age(&language::tried(&self.root)).is_none_or(|a| a > DAY) {
            if let Err(e) = config::write_whole(&language::tried(&self.root), b"") { log::line(&format!("llmfit's list: {e}")); }
            if let Err((_, e)) = tokio::time::timeout(Duration::from_secs(20), self.get_list()).await.unwrap_or_else(|_| Err((504, "it took too long".into()))) { log::line(&format!("llmfit's weekly list: {e}")); }
        }
        let stamp = std::fs::metadata(&list).ok().and_then(|m| m.modified().ok());
        let have = field(query, "refresh").is_empty() && self.rated.lock().is_ok_and(|r| r.get(&use_).is_some_and(|r| r.at.elapsed() < DAY && r.list == stamp));
        if !have {
            let open = open::Open::new(&self.studio());
            let (room, rule) = (self.chat_room(), self.rule);
            let read = async { let b = language::ask(&self.root, &exe, &use_, room).await?; tokio::task::spawn_blocking(move || language::read(&b, room, rule, &open)).await.map_err(|e| e.to_string())? };
            match read.await { Ok((system, models)) => if let Ok(mut r) = self.rated.lock() { r.insert(use_.clone(), Rated { at: Instant::now(), list: stamp, system, models }); }, Err(e) => return no(500, e) }
        }
        let want = self.open_first();
        let listed = listed(stamp);
        let Ok(r) = self.rated.lock() else { return no(500, "The model list could not be read.") };
        let Some(r) = r.get(&use_) else { return no(500, "The model list could not be read.") };
        let mut l: Vec<&language::Model> = r.models.iter().collect();
        l.sort_by_key(|m| open::first(m.open, want)); // within each: llmfit's own order, the best first
        (200, json!({ "installed": true, "listed": listed, "weekly": language::weekly(&self.root), "system": r.system, "models": l.into_iter().map(|m| &m.shown).collect::<Vec<_>>(), "open_first": want }))
    }
    /// GET /gw/models/fit/here: how well Chat and Code can run on this computer, worked out from sizes alone. Nobody is asked and no model is
    /// named, so it works without internet and for somebody who wants to stay offline. Code needs a longer context than Chat.
    fn sizes(&self) -> Value {
        // Billions of parameters, as the usual Q4 file.
        const SIZES: [f64; 9] = [1.0, 2.0, 4.0, 8.0, 14.0, 24.0, 32.0, 70.0, 120.0];
        let of = |feature: &str, ctx: u64| {
            let room = (self.rooms)(feature).unwrap_or(Room { card: 0, ram: 0 });
            let l: Vec<(f64, Runs)> = SIZES.iter().map(|b| (*b, fit::chat(room, &fit::guess(language::guess(*b, "Q4"), *b, 0.0, 0), 0, fit::Way::usual(ctx)).runs)).collect();
            let most = |r: Runs| l.iter().filter(|x| x.1 == r).map(|x| x.0).fold(0.0, f64::max);
            let (well, slowly) = (most(Runs::Well), most(Runs::Slowly));
            let runs = if well > 0.0 { Runs::Well } else if slowly > 0.0 { Runs::Slowly } else { Runs::No };
            let why = match runs { Runs::Well if slowly > well => format!("Models up to about {well}B run well on this PC. Larger models, up to about {slowly}B, run slowly."), Runs::Well => format!("Models up to about {well}B run well on this PC."), Runs::Slowly => format!("Models up to about {slowly}B run slowly on this PC."), Runs::No => "Insufficient memory, even for a small model.".into() };
            json!({ "runs": runs.word(), "why": why, "well": well, "slowly": slowly })
        };
        json!({ "chat": of("chat", 32_768), "code": of("code", 65_536) })
    }
    /// POST /gw/models/fit/catalog: llmfit's newest list of models (its releases lag behind it). How many are in it.
    pub async fn get_list(&self) -> Result<usize, (u16, String)> {
        if language::own_list() { return Err((409, "A custom llmfit model list is in use.".into())); }
        let net = self.net.as_ref().ok_or((500, "no internet here".to_string()))?;
        let b = net.bytes(language::LIST, None, 200 << 20, "llmfit's model list").await.map_err(|f| (502, f.say))?;
        let root = self.root.clone();
        tokio::task::spawn_blocking(move || language::keep_list(&root, &b)).await.map_err(|e| (500, e.to_string()))?.map_err(|e| (502, e))
    }
    /// POST /gw/models/fit/weekly
    pub fn weekly(&self, on: bool) -> Result<(), String> { crate::network::touched(&self.root, "picks")?; language::set_weekly(&self.root, on).map_err(|e| format!("The setting could not be saved: {e}")) }
    /// llmfit's newest build for Windows, with the checksum from beside it.
    async fn llmfit(&self) -> Result<Order, (u16, String)> {
        const WHY: &str = "Getting llmfit";
        let net = self.net.as_ref().ok_or((500, "no internet here".to_string()))?;
        let e = |f: Fail| (502, f.say);
        let at = net.open(&language::newest(), None, WHY).await.map_err(e)?;
        for v in language::versions(at.body.url().path()) {
            let url = language::zip(&v);
            let bytes = match net.open(&url, Some((0, Some(0))), WHY).await { Ok(o) => o.whole(), Err(f) if f.code == "gone" => continue, Err(f) => return Err(e(f)) };
            let sum = net.bytes(&format!("{url}.sha256"), None, 4096, WHY).await.map_err(e)?;
            let sha = String::from_utf8_lossy(&sum).split_whitespace().next().unwrap_or_default().to_ascii_lowercase();
            if sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) { return Err((502, "The latest llmfit release has no checksum. The download was blocked.".into())); }
            return Ok(Order { name: format!("llmfit {}", v.trim_start_matches('v')), feature: "tool".into(), parts: vec![Part { url, kind: "tool".into(), rel: format!("llmfit/llmfit-{v}.zip"), bytes, sha, ..Part::default() }], then: json!({ "do": "tool", "name": "llmfit" }), open: None });
        }
        Err((502, "No Windows build found in the latest llmfit releases. Install it manually (winget install AlexsJones.llmfit) and retry.".into()))
    }
    /// The tests: everything that is kept was found so much earlier.
    #[cfg(test)]
    fn older(&self, by: Duration) { for k in self.kept.lock().iter_mut().flat_map(|k| k.values_mut()) { k.at = k.at.checked_sub(by).unwrap_or(k.at); } }
}
/// The day that the list of models is from. "": the one that llmfit was built with, or the person's own.
fn listed(t: Option<std::time::SystemTime>) -> String {
    t.filter(|_| !language::own_list()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| platform::local(d.as_millis() as i64)).map_or_else(String::new, |l| format!("{:04}-{:02}-{:02}", l.year, l.month, l.day))
}
/// "https://huggingface.co/owner/name/tree/main" or "owner/name".
fn pasted(t: &str) -> Option<String> {
    let t = t.trim();
    let sites = ["huggingface.co/", "modelscope.cn/models/", "www.modelscope.cn/models/"];
    let t = match ["https://", "http://"].iter().find_map(|p| t.strip_prefix(p)) { Some(t) => sites.iter().find_map(|p| t.strip_prefix(p))?, None => sites.iter().find_map(|p| t.strip_prefix(p)).unwrap_or(t) };
    let mut p = t.split(['/', '?', '#']);
    let (a, b) = (p.next()?, p.next()?);
    let more = p.find(|x| !x.is_empty());
    let r = format!("{a}/{b}");
    (site::is_repo(&r) && more.is_none_or(|m| matches!(m, "tree" | "blob" | "resolve" | "files" | "summary") || t.contains(['?', '#']))).then_some(r)
}
