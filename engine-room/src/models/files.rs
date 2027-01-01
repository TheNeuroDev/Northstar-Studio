//! The model files on this computer, for Manage: which there are, what uses each, how much room everything takes; and rename, delete, use
//! and bring your own. Answers the addresses of the page of before (/gw/models...). Folders are walked beside the requests, never in one.
use super::{about::{self, About}, beside, config::{self, is_eyes, same, stem}, done, find::{open::Open, studio_rules}, fit::{self, Room}, folder, gguf, label, labeled, place, what};
use crate::{Door, data::{Data, json, list, ms}, engines::{card::Card, inside, routes::say, spec::{self, Models}}, fetch::{Fetch, routes::{ENDS, safe_name}, work::looks_right}, files, log, platform};
use axum::{body::Body, http::{Method, Request, Response}};
use http_body_util::{BodyExt, Limited};
use serde_json::{Map, Value, json};
use std::{collections::{BTreeMap, HashMap, HashSet}, path::{Path, PathBuf}, sync::{Arc, Mutex}, time::{Duration, Instant, SystemTime}};
use tokio::io::AsyncWriteExt;

const COMING: &str = "This model is being downloaded right now. Wait until it is ready, or press Stop at the download first.";
const IN_USE: &str = "An engine is using this file right now. Free the graphics card (at the top) and try again.";
/// So much stays free after anything is brought in.
const SPARE: u64 = 5 << 30;
type Stamp = (u64, Option<SystemTime>);

/// What was read once and is still true.
#[derive(Default)]
pub struct Shelf { about: Mutex<HashMap<PathBuf, (Stamp, About)>>, eyes: Mutex<HashMap<PathBuf, (Stamp, bool)>>, heads: gguf::Known, sizes: Mutex<Option<(Instant, Value, Value)>>, walking: tokio::sync::Mutex<()>, bringing: Mutex<HashSet<String>> }
/// One file that is being brought in. Two at once would write into the same half.
struct Bringing<'a>(&'a Shelf, String);
impl<'a> Bringing<'a> { fn new(s: &'a Shelf, to: &Path) -> Option<Self> { let k = to.to_string_lossy().to_lowercase(); s.bringing.lock().is_ok_and(|mut l| l.insert(k.clone())).then_some(Bringing(s, k)) } }
impl Drop for Bringing<'_> { fn drop(&mut self) { if let Ok(mut l) = self.0.bringing.lock() { l.remove(&self.1); } } }
impl Shelf {
    fn eyes(&self, p: &Path, s: Stamp) -> bool {
        if let Ok(k) = self.eyes.lock() && let Some((was, y)) = k.get(p) && *was == s { return *y; }
        let y = is_eyes(p);
        if let Ok(mut k) = self.eyes.lock() { if k.len() > 5000 { k.clear(); } k.insert(p.into(), (s, y)); }
        y
    }
    fn about(&self, p: &Path, s: Stamp, read: impl Fn(&Path) -> About) -> About {
        if let Ok(k) = self.about.lock() && let Some((was, a)) = k.get(p) && *was == s { return *a; }
        let a = read(p);
        if let Ok(mut k) = self.about.lock() { if k.len() > 5000 { k.clear(); } k.insert(p.into(), (s, a)); }
        a
    }
    /// Something came or went: the sizes are worked out again.
    pub fn changed(&self) { if let Ok(mut s) = self.sizes.lock() { *s = None; } }
}

pub fn mine(door: &Door, path: &str) -> bool { door.fetch.is_some() && matches!(path.to_ascii_lowercase().as_str(), "/gw/models" | "/gw/models/use" | "/gw/models/rename" | "/gw/models/delete" | "/gw/models/engine-delete" | "/gw/models/upload" | "/api/v1/models/what" | "/api/v1/models/length" | "/api/v1/models/label") }
pub async fn serve(door: &Arc<Door>, req: Request<Body>) -> Response<Body> {
    let (Some(f), Some(e)) = (door.fetch.clone(), door.engines.clone()) else { return files::problem(404, "not found") };
    let low = req.uri().path().to_ascii_lowercase();
    let (root, card) = (door.settings.root.clone(), e.card.clone());
    match (req.method(), low.as_str()) {
        (&Method::GET, "/gw/models") => return all(door, &f, root, card).await,
        (&Method::POST, "/gw/models/upload") => return upload(door, &f, &root, req).await,
        (&Method::POST, "/api/v1/models/what") => return ask(req).await,
        (&Method::POST, "/gw/models") | (&Method::GET, _) => return files::problem(405, "method"),
        (&Method::POST, _) => {}
        _ => return files::problem(405, "method"),
    }
    let Ok(b) = Limited::new(req.into_body(), 1 << 20).collect().await else { return files::problem(413, "That request is too big.") };
    let Some((Value::Object(a), _)) = json::read(&b.to_bytes()) else { return files::problem(400, "That request can't be read.") };
    if low != "/gw/models/use" && low != "/api/v1/models/length" {
        let (kind, rels) = if low == "/gw/models/engine-delete" { (json::text(a.get("key")), vec![json::text(a.get("dir")).to_string()]) } else {
            let l: Vec<&str> = match a.get("paths").or(a.get("path")) { Some(Value::Array(l)) => l.iter().filter_map(Value::as_str).collect(), Some(Value::String(s)) => vec![s], _ => Vec::new() };
            // All parts of a split one.
            (json::text(a.get("kind")), l.into_iter().flat_map(|r| { let (d, n) = r.rsplit_once(['/', '\\']).map_or(("", r), |(d, n)| (d, n)); gguf::parts(n).into_iter().map(move |n| if d.is_empty() { n } else { format!("{d}/{n}") }) }).collect())
        };
        if f.needs(kind, &rels).await { return files::problem(409, COMING); }
    }
    let loaded = { let s = inside::state(&e); let of = |k: &str| json::text(s.get(k).and_then(|l| l.get("engine"))).to_string(); (of("loaded"), of("to")) };
    let r = tokio::task::spawn_blocking(move || match low.as_str() {
        "/gw/models/use" => take(&root, &card, &a),
        "/api/v1/models/length" => length(&root, &card, &a),
        "/api/v1/models/label" => say_of(&root, &a),
        "/gw/models/rename" => rename(&root, &a),
        "/gw/models/delete" => delete(&root, &card, &a),
        _ => delete_part(&root, &a, |k| loaded.0 == k || loaded.1 == k),
    }).await.unwrap_or_else(|e| no(500, e.to_string()));
    if r.0 == 200 { door.shelf.changed(); door.tell("/gw/inside/models", &json!({})).await; }
    say(r.0, &r.1)
}
type Said = (u16, Value);
fn no(code: u16, t: impl Into<String>) -> Said { (code, json!({ "error": t.into() })) }
fn stamp(p: &Path) -> Option<Stamp> { std::fs::metadata(p).ok().filter(std::fs::Metadata::is_file).map(|m| (m.len(), m.modified().ok())) }

/// All files of one model: a split one is given by its first.
fn parts(p: &Path) -> Vec<PathBuf> { gguf::parts(&p.file_name().unwrap_or_default().to_string_lossy()).into_iter().map(|n| p.with_file_name(n)).filter(|p| p.is_file()).collect() }
/// Every file below a folder. A link is not followed: it would count something twice, or lead anywhere.
pub(crate) fn below(dir: &Path, f: &mut impl FnMut(&Path, &std::fs::Metadata)) {
    let mut all = vec![dir.to_path_buf()];
    while let Some(d) = all.pop() {
        for x in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let Ok(m) = std::fs::symlink_metadata(x.path()) else { continue };
            if platform::is_link(&m) { continue; }
            if m.is_dir() { all.push(x.path()); } else { f(&x.path(), &m); }
        }
    }
}
pub fn size(dir: &Path) -> (u64, u64) { let (mut b, mut n) = (0, 0); below(dir, &mut |_, m| { b += m.len(); n += 1; }); (b, n) }

/// What the settings use, read once for the whole list.
struct Uses { language: Vec<(PathBuf, String)>, lengths: Vec<config::Length>, image: BTreeMap<String, Vec<String>>, upscaler: String }
impl Uses {
    fn read(root: &Path, card: &Card) -> Uses {
        let mut language = Vec::new();
        let own = spec::settings(root, "freefall-model.json").ok().flatten().is_some_and(|c| !json::text(c.get("gguf")).trim().is_empty());
        for (role, label) in [("chat", "Chat"), ("code", "Code"), ("freefall", "Voice Control")] {
            if role == "freefall" && !own { continue; }
            if let Ok(m) = spec::model(root, card, role) { if let Some(e) = m.mmproj { language.push((e, format!("{label} (vision)"))); } language.push((m.gguf, label.into())); }
        }
        let c = spec::settings(root, "models.json").ok().flatten().unwrap_or_default();
        let mut image: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (k, roles) in roles(&c) {
            let Some(p) = c.get("profiles").and_then(|p| p.get(&k)) else { continue };
            let label = Some(json::text(p.get("label"))).filter(|l| !l.is_empty()).unwrap_or(&k);
            for f in p.get("models").and_then(Value::as_object).into_iter().flat_map(Map::values).filter_map(Value::as_str) { image.entry(f.replace('\\', "/")).or_default().push(format!("Image: {label} ({})", roles.join(", "))); }
        }
        for f in c.get("preload").and_then(Value::as_object).into_iter().flat_map(Map::values).filter_map(Value::as_str) { let e = image.entry(f.replace('\\', "/")).or_default(); if e.is_empty() { e.push("Image (preloaded)".into()); } }
        let upscaler = Models::read(root).ok().and_then(|m| spec::upscaler(root, &m).ok().flatten()).unwrap_or_default();
        Uses { language, lengths: config::lengths(root, card), image, upscaler }
    }
    fn of(&self, kind: &str, full: &Path, rel: &str) -> Vec<String> {
        if kind == "llm" { return self.language.iter().filter(|(p, _)| same(p, full)).map(|(_, l)| l.clone()).collect(); }
        let mut l = self.image.get(rel).cloned().unwrap_or_default();
        if !self.upscaler.is_empty() && rel.strip_prefix("upscale_models/").is_some_and(|f| !f.contains('/') && stem(f) == self.upscaler) { l.push("Upscale".into()); }
        l
    }
}
/// What the page uses each picture model for: a row of its list (through its other names), Edit, Video, the spare one and the first one.
fn roles(c: &Map<String, Value>) -> BTreeMap<String, Vec<String>> {
    let empty = Map::new();
    let profiles = c.get("profiles").and_then(Value::as_object).unwrap_or(&empty);
    let ui = c.get("ui").and_then(Value::as_object).unwrap_or(&empty);
    let text = |k: &str| json::text(ui.get(k)).to_string();
    let feature = |k: &str| json::text(profiles.get(k).and_then(|p| p.get("feature"))).to_string();
    // Windows PowerShell writes a list of one row as the row itself.
    let rows: Vec<(String, String)> = match ui.get("picker").and_then(Value::as_array).filter(|a| !a.is_empty()) {
        Some(a) if a.iter().all(|r| !r.is_array()) => vec![(json::text(a.first()).into(), json::text(a.get(1)).into())],
        Some(a) => a.iter().map(|r| (json::text(r.get(0)).into(), json::text(r.get(1)).into())).collect(),
        None => profiles.iter().filter(|(k, _)| !matches!(k.as_str(), "edit" | "video") && matches!(feature(k).as_str(), "" | "image")).map(|(k, p)| (k.clone(), json::text(p.get("label")).into())).collect(),
    };
    let edits: Vec<String> = profiles.keys().filter(|k| feature(k) == "edit").cloned().collect();
    let first = rows.first().map(|r| r.0.clone()).unwrap_or_default();
    let or = |k: &str, usual: String| Some(text(k)).filter(|t| !t.is_empty()).unwrap_or(usual);
    let mut l: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut add = |k: &str, r: &str| if !k.is_empty() && profiles.contains_key(k) { let e = l.entry(k.into()).or_default(); if !e.iter().any(|x| x == r) { e.push(r.into()); } };
    for (k, label) in &rows { add(ui.get("alias").and_then(|a| a.get(k)).and_then(Value::as_str).unwrap_or(k), label); }
    add(&or("editProfile", edits.last().cloned().unwrap_or_else(|| first.clone())), "Edit");
    for e in &edits { add(e, "Edit"); }
    add("video", "Video");
    add(&or("fallbackProfile", first), "Backup");
    add(&text("preloadProfile"), "Preloaded");
    l
}
/// How much of a talk a model in use has in view, and what else can be chosen. None: nobody uses it.
fn in_view(uses: &Uses, room: Room, shelf: &Shelf, p: &Path) -> Option<Value> {
    let who: Vec<&config::Length> = uses.lengths.iter().filter(|l| same(&l.gguf, p)).collect();
    let one = who.first()?;
    let least = if who.iter().any(|l| l.role == "code") { config::CODE_LEAST } else { 0 };
    let choices = if who.iter().any(|l| l.own) { Vec::new() } else { shelf.heads.read(p).ok().filter(|h| !h.layers.is_empty()).map(|h| fit::lengths(room, &h, eyes_size(p), fit::Kept::of(&one.kept), least)).unwrap_or_default() };
    Some(json!({ "now": who.iter().map(|l| json!({ "role": if l.role == "chat" { "Chat" } else { "Code" }, "ctx": l.ctx })).collect::<Vec<_>>(), "chosen": who.iter().any(|l| l.auto.is_some()), "auto": one.auto.unwrap_or(one.ctx), "card": room.card > 0,
        "choices": choices.iter().map(|(n, f)| json!({ "ctx": n, "runs": f.runs.word() })).collect::<Vec<_>>() }))
}
fn eyes_size(p: &Path) -> u64 { config::eyes_of(p).and_then(|e| std::fs::metadata(e).ok()).map_or(0, |m| m.len()) }
/// How a chat model runs here, from its own file: the label of the suggestions, for one that is here already.
fn suits(room: Room, shelf: &Shelf, p: &Path) -> Option<(fit::Runs, String)> {
    let h = shelf.heads.read(p).ok().filter(|h| !h.layers.is_empty())?;
    fit::contexts(room, &h, eyes_size(p)).into_iter().find(|c| c.best).map(|c| (c.fits.runs, c.fits.why))
}
/// The files of picture models of a family that was made without limits, as Northstar's own list of families says.
fn without_limits(root: &Path, rules: &Value) -> HashSet<String> {
    let recipes: Vec<&str> = rules.get("families").and_then(Value::as_array).into_iter().flatten().filter(|f| f.get("open") == Some(&Value::Bool(true))).map(|f| json::text(f.get("recipe"))).collect();
    let c = spec::settings(root, "models.json").ok().flatten().unwrap_or_default();
    c.get("profiles").and_then(Value::as_object).into_iter().flat_map(Map::values).filter(|p| recipes.contains(&json::text(p.get("recipe")))).filter_map(|p| p.get("models")?.as_object()).flat_map(Map::values).filter_map(Value::as_str).map(|f| f.replace('\\', "/")).collect()
}
/// Does this file answer or draw? Not the parts that come with a picture model, nor an upscaler: those are neither censored nor uncensored.
fn draws(kind: &str, rel: &str) -> bool { kind == "llm" || !matches!(rel.split('/').next(), Some("text_encoders" | "vae" | "upscale_models")) }
fn shown(root: &Path, kind: &str, uses: &Uses, shelf: &Shelf, room: Option<Room>) -> Vec<Value> {
    let Some(base) = folder(root, kind) else { return Vec::new() };
    let mut l = Vec::new();
    below(&base, &mut |p, m| if p.extension().is_some_and(|e| ENDS.contains(&e.to_string_lossy().to_ascii_lowercase().as_str())) { l.push((p.to_path_buf(), (m.len(), m.modified().ok()))); });
    l.sort();
    let rules = studio_rules(root);
    let o = Open::new(&rules);
    let free = without_limits(root, &rules);
    let mut out = Vec::new();
    for (p, s) in &l {
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        // A part that isn't the first belongs to the first.
        let nth = name.strip_suffix(".gguf").and_then(|n| n.rsplit_once("-of-")).filter(|(_, of)| of.len() == 5).and_then(|(a, _)| a.rsplit_once('-')).filter(|(_, n)| n.len() == 5).and_then(|(_, n)| n.parse::<u32>().ok());
        if nth.is_some_and(|n| n != 1) { continue; }
        let all = if nth.is_some() { parts(p) } else { vec![p.clone()] };
        let bytes: u64 = if nth.is_some() { all.iter().filter_map(|p| stamp(p)).map(|s| s.0).sum() } else { s.0 };
        let Some(rel) = config::rel(root, kind, p) else { continue };
        // One that somebody copied in has no mark. It counts as whole when no half of it lies beside it.
        let whole = all.iter().all(|p| done(p).exists() || !beside(p, "part").exists()) && (nth.is_none() || all.len() == gguf::parts(&name).len());
        let eyes = kind == "llm" && shelf.eyes(p, *s);
        let suits = room.filter(|_| kind == "llm" && !eyes && whole).and_then(|r| suits(r, shelf, p));
        // Censored or not is asked only of what answers or draws, not of the parts that come with it.
        let a = if kind == "llm" { shelf.about(p, *s, |p| about::chat(&o, p)) } else if !draws(kind, &rel) { About::default() } else { About { open: if free.contains(&rel) { Some(true) } else { shelf.about(p, *s, |p| About { open: about::picture(&o, p), ..About::default() }).open }, ..About::default() } };
        // Your own word counts, and it can be changed. Where nothing is known and you said nothing: "none".
        let odd = a.is.and_then(|i| what::wrong(i, "llm", "")).filter(|_| kind == "llm").map(|w| w.say);
        let asks = !eyes && odd.is_none() && draws(kind, &rel);
        let yours = labeled(p).filter(|_| asks);
        let known = if !asks { "" } else if yours.is_some() { "yours" } else if a.open.is_some() { "known" } else { "none" };
        let view = room.filter(|_| kind == "llm" && !eyes && whole).and_then(|r| in_view(uses, r, shelf, p));
        out.push(json!({ "kind": kind, "length": view, "path": rel, "name": name, "bytes": bytes, "parts": all.len(), "vision": eyes, "images": eyes && a.images, "sound": eyes && a.sound, "video": !eyes && a.video, "open": yours.or(a.open).filter(|_| !eyes), "label": known, "odd": odd, "runs": suits.as_ref().map(|s| s.0.word()), "why": suits.as_ref().map(|s| s.1.as_str()), "complete": whole, "modified": s.1.map_or(0, ms), "used": uses.of(kind, p, &rel) }));
    }
    out
}
/// The engines that keep models of their own: key, words, folder, what uses it.
fn others(root: &Path) -> [(&'static str, &'static str, PathBuf, &'static str); 4] {
    let hub = std::env::var_os("HF_HOME").map(PathBuf::from).or_else(|| std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(|h| PathBuf::from(h).join(".cache").join("huggingface"))).unwrap_or_default().join("hub");
    let at = |k| folder(root, k).unwrap_or_default();
    [("music", "Music engine models", at("music"), "Music"), ("voice", "Voice models", at("voice"), "Voice"), ("voice-shared", "Voice models in the folder that other AI programs share (Hugging Face)", hub, "Voice"), ("clip", "Clip speech-to-text models", root.join("clip").join("hf").join("hub"), "Clip")]
}
/// The one of them that its engine loads.
fn chosen(root: &Path, key: &str) -> String {
    match key {
        "voice" => spec::settings(root, "voice.json").ok().flatten().map(|c| json::text(c.get("dir")).to_string()).unwrap_or_default(),
        "music" => spec::settings(root, "music.json").ok().flatten().map(|c| json::text(c.get("dit")).to_string()).unwrap_or_default(),
        _ => String::new(),
    }
}
/// Where Code's projects are.
pub(crate) fn code_folder(root: &Path) -> PathBuf { spec::settings(root, "paths.json").ok().flatten().map(|c| json::text(c.get("code")).to_string()).filter(|c| !c.is_empty()).map_or_else(|| root.parent().unwrap_or(root).join("Code"), PathBuf::from) }
fn sizes(root: &Path, data: &Data) -> (Value, Value) {
    let p = &data.places;
    let mut storage = Vec::new();
    let code = code_folder(root);
    for (key, label, path) in [("studio", "Studio creations", p.pictures.clone()), ("chats", "Chats", p.chats.clone()), ("code", "Code projects", code), ("models", "Chat and Code models", folder(root, "llm").unwrap_or_default()), ("image-models", "Image models", folder(root, "image").unwrap_or_default())] {
        let (b, n) = size(&path);
        storage.push(json!({ "key": key, "label": label, "path": path.display().to_string(), "bytes": b, "files": n }));
    }
    let mut engines = Vec::new();
    for (key, label, path, used) in others(root) {
        let chosen = chosen(root, key);
        let mut parts = Vec::new();
        for d in list(&path).unwrap_or_default().into_iter().filter(|d| std::fs::symlink_metadata(d).is_ok_and(|m| m.is_dir() && !platform::is_link(&m))) {
            let dir = d.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let b = size(&d).0;
            if b > 0 { parts.push(json!({ "dir": dir, "name": dir.strip_prefix("models--").unwrap_or(&dir).replace("--", "/"), "bytes": b, "in_use": dir == chosen })); }
        }
        let b = size(&path).0;
        if b > 0 { engines.push(json!({ "key": key, "label": label, "path": path.display().to_string(), "bytes": b, "used": used, "parts": parts })); }
    }
    (storage.into(), engines.into())
}
/// GET /gw/models
async fn all(door: &Arc<Door>, f: &Arc<Fetch>, root: PathBuf, card: Card) -> Response<Body> {
    // Two pages that ask at once walk the folders once. A minute later is soon enough to walk them again.
    let _one = door.shelf.walking.lock().await;
    let d = door.clone();
    let fresh = door.shelf.sizes.lock().ok().and_then(|s| s.clone()).filter(|(t, ..)| t.elapsed() < Duration::from_secs(60));
    let r = root.clone();
    let made = tokio::task::spawn_blocking(move || {
        let uses = Uses::read(&r, &card);
        let room = Room::of(&card, platform::ram().map_or(0, |r| r.1), "chat");
        let (a, b) = match fresh { Some((_, a, b)) => (a, b), None => { let (a, b) = d.data.as_ref().map_or((json!([]), json!([])), |x| sizes(&r, x)); if let Ok(mut s) = d.shelf.sizes.lock() { *s = Some((Instant::now(), a.clone(), b.clone())); } (a, b) } };
        let at = |k| folder(&r, k).unwrap_or_default();
        // Those that the picture engine reads, there or not yet (a download or an upload makes them), and any other one there.
        let mut folders: Vec<String> = ["diffusion_models", "text_encoders", "vae", "upscale_models"].map(String::from).into();
        let more: Vec<String> = list(&at("image")).unwrap_or_default().into_iter().filter(|p| p.is_dir()).filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned())).filter(|n| !folders.contains(n)).collect();
        folders.extend(more);
        json!({ "llm": { "dir": at("llm").display().to_string(), "files": shown(&r, "llm", &uses, &d.shelf, room) }, "image": { "dir": at("image").display().to_string(), "folders": folders, "files": shown(&r, "image", &uses, &d.shelf, None) },
            "free": platform::space(&at("llm")).map(|s| s.1), "storage": a, "engines": b })
    }).await;
    let mut o = match made { Ok(Value::Object(o)) => o, _ => return files::problem(500, "Northstar could not read the model folders.") };
    o.insert("downloads".into(), f.list().await.ok().and_then(|l| l.get("list").and_then(Value::as_array).map(|l| l.iter().map(as_before).collect())).unwrap_or_default());
    o.insert("hf_token".into(), f.net.has_token().into());
    say(200, &Value::Object(o))
}
/// A download as the page of before knows it, with the new fields beside the old ones.
fn as_before(d: &Value) -> Value {
    let state = json::text(d.get("state"));
    let n = |k: &str| d.get(k).and_then(Value::as_f64);
    let gb = |b: f64| format!("{:.2} GB", b / 1_073_741_824.0);
    let status = match state { "done" => "done", "failed" => "error", "stopped" => "cancelled", _ => "running" };
    let stage = match state { "getting" => format!("downloading {}{}", gb(n("have").unwrap_or(0.0)), n("bytes").map(|b| format!(" of {}", gb(b))).unwrap_or_default()), "waiting" => "waiting for its turn".into(), "looking" => "starting".into(), "checking" => "checking the file".into(), "finishing" => "setting it up".into(), s => s.to_string() };
    let mut o = d.as_object().cloned().unwrap_or_default();
    for (k, v) in [("kind", if matches!(json::text(d.get("feature")), "chat") { "llm" } else { "image" }.into()), ("status", status.into()), ("stage", stage.into()), ("progress", n("bytes").filter(|b| *b > 0.0).map(|b| (100.0 * n("have").unwrap_or(0.0) / b).round()).into()), ("error", d.get("why").filter(|w| *w != "").cloned().unwrap_or_default())] { o.insert(k.into(), v); }
    Value::Object(o)
}

fn take(root: &Path, card: &Card, a: &Map<String, Value>) -> Said {
    let role = json::text(a.get("role"));
    let rel = json::text(a.get("path"));
    if role == "upscale" { return match config::use_upscaler(root, &rel.replace('\\', "/")) { Ok(name) => (200, json!({ "ok": true, "role": role, "name": name })), Err((c, e)) => no(c, e) }; }
    if !matches!(role, "chat" | "code") { return no(400, "role must be chat, code or upscale."); }
    if !place(root, "llm", rel).is_some_and(|p| p.is_file()) { return no(404, "There is no such model."); }
    match config::use_model(root, card, &[role], rel, None) { Ok(name) => (200, json!({ "ok": true, "role": role, "name": name })), Err(e) => no(409, e) }
}
/// POST /api/v1/models/length {path, ctx}: how much of a talk this model has in view, for Chat and Code. 0: automatic.
fn length(root: &Path, card: &Card, a: &Map<String, Value>) -> Said {
    let Some(n) = a.get("ctx").and_then(Value::as_u64) else { return no(400, "ctx must be a number of tokens, or 0 for automatic.") };
    match config::set_length(root, card, json::text(a.get("path")), Some(n).filter(|n| *n > 0)) { Ok(()) => (200, json!({ "ok": true })), Err(e) => no(409, e) }
}
/// POST /api/v1/models/label {kind, paths, open: true | false | null}: what you say of a model that says nothing itself. Nothing but the label changes.
fn say_of(root: &Path, a: &Map<String, Value>) -> Said {
    let kind = json::text(a.get("kind"));
    let open = match a.get("open") { Some(Value::Bool(y)) => Some(*y), Some(Value::Null) => None, _ => return no(400, "open must be true, false or null.") };
    let asked = a.get("paths").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let Some(l) = asked.iter().map(|r| { let r = r.as_str()?; place(root, kind, r).filter(|p| matches!(kind, "llm" | "image") && draws(kind, &r.replace('\\', "/")) && p.is_file() && p.extension().is_some_and(|e| ENDS.contains(&e.to_string_lossy().to_ascii_lowercase().as_str()))) }).collect::<Option<Vec<_>>>().filter(|l| (1..=20).contains(&l.len())) else { return no(404, "There is no such model.") };
    // A mark beside half a file would say that all of it is here.
    if l.iter().any(|p| !done(p).exists() && beside(p, "part").exists()) { return no(409, COMING); }
    for p in l { if let Err(e) = label(&p, open) { log::line(&format!("the label of {}: {e}", p.display())); return no(500, "The label could not be saved."); } }
    (200, json!({ "ok": true }))
}
fn rename(root: &Path, a: &Map<String, Value>) -> Said {
    let kind = json::text(a.get("kind"));
    let Some(full) = Some(kind).filter(|k| matches!(*k, "llm" | "image")).and_then(|k| place(root, k, json::text(a.get("path")))).filter(|p| p.is_file()) else { return no(404, "There is no such model.") };
    let old = full.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let end = full.extension().unwrap_or_default().to_string_lossy().into_owned();
    let mut to = safe_name(json::text(a.get("to")));
    if let Some((s, e)) = to.rsplit_once('.') && e.eq_ignore_ascii_case(&end) { to = s.to_string(); }
    let to = stem(&format!("{to}.x")).trim_matches(['.', ' ']).to_string();
    if to.is_empty() { return no(400, "Type a new name."); }
    let files = parts(&full);
    let split = gguf::parts(&old).len() > 1;
    let moves: Vec<(PathBuf, PathBuf)> = files.iter().map(|p| { let n = p.file_name().unwrap_or_default().to_string_lossy().into_owned(); let tail = if split { n.get(stem(&old).len()..).unwrap_or_default().to_string() } else { format!(".{end}") }; (p.clone(), p.with_file_name(format!("{to}{tail}"))) }).collect();
    let Some(new) = moves.first().map(|m| m.1.clone()) else { return no(404, "There is no such model.") };
    let (Some(was), Some(is)) = (config::rel(root, kind, &full), config::rel(root, kind, &new)) else { return no(400, "That file name can't be used.") };
    if place(root, kind, &is).is_none() { return no(400, "That file name can't be used."); }
    if new == full { return (200, json!({ "ok": true, "path": is })); }
    for (a, b) in &moves { if b.exists() && !same(a, b) { return no(409, format!("There is already a model called {}.", b.file_name().unwrap_or_default().to_string_lossy())); } }
    // All of them, or none.
    let back = |n: usize| for (a, b) in moves.iter().take(n) { let _ = std::fs::rename(b, a); let _ = std::fs::rename(done(b), done(a)); };
    for (n, (a, b)) in moves.iter().enumerate() {
        if let Err(e) = std::fs::rename(a, b) { log::line(&format!("rename {}: {e}", a.display())); back(n); return no(409, IN_USE); }
        if done(a).exists() { let _ = std::fs::rename(done(a), done(b)); }
    }
    if let Err(e) = config::renamed(root, kind, &was, &is) { back(moves.len()); let _ = config::renamed(root, kind, &is, &was); return no(409, e); }
    log::line(&format!("{kind} model {old} is now called {}", new.file_name().unwrap_or_default().to_string_lossy()));
    (200, json!({ "ok": true, "path": is }))
}
fn delete(root: &Path, card: &Card, a: &Map<String, Value>) -> Said {
    let kind = json::text(a.get("kind"));
    if !matches!(kind, "llm" | "image") { return no(404, "There is no such model."); }
    let asked: Vec<&str> = match a.get("paths") { Some(Value::Array(l)) => l.iter().filter_map(Value::as_str).collect(), Some(Value::String(s)) => vec![s], _ => Vec::new() };
    let items: Vec<(&str, PathBuf)> = asked.into_iter().filter_map(|r| Some((r, place(root, kind, r).filter(|p| p.is_file())?))).collect();
    if items.is_empty() { return no(404, "There is no such model."); }
    if !json::yes(a.get("force")) {
        let uses = Uses::read(root, card);
        let used: Vec<Value> = items.iter().map(|(r, p)| (r, uses.of(kind, p, &r.replace('\\', "/")))).filter(|(_, u)| !u.is_empty()).map(|(r, u)| json!({ "path": r, "used": u })).collect();
        if !used.is_empty() { return (409, json!({ "error": "in-use", "used": used })); }
    }
    let (mut gone, mut failed) = (Vec::new(), Vec::new());
    for (r, p) in items {
        // The first part last: as long as it is there, the model still shows and can be deleted again.
        let r2 = parts(&p).into_iter().rev().try_for_each(|p| { std::fs::remove_file(&p)?; match std::fs::remove_file(done(&p)) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e), _ => Ok(()) } });
        match r2 { Ok(()) => { log::line(&format!("{kind} model deleted: {r}")); gone.push(r); } Err(e) => { log::line(&format!("delete {r}: {e}")); failed.push(json!({ "path": r, "error": IN_USE })); } }
    }
    (200, json!({ "ok": true, "deleted": gone, "failed": failed }))
}
/// One part of what an engine keeps for itself.
fn delete_part(root: &Path, a: &Map<String, Value>, runs: impl Fn(&str) -> bool) -> Said {
    let dir = json::text(a.get("dir"));
    let Some((key, _, base, used)) = others(root).into_iter().find(|o| o.0 == json::text(a.get("key"))) else { return no(400, "Northstar doesn't know that folder.") };
    if dir.contains(['/', '\\']) { return no(400, "That name can't be used."); }
    let Some(full) = files::inside(&base, dir).filter(|p| p.is_dir()) else { return no(404, "There is no such model.") };
    // A link inside would make the delete reach out of the folder.
    let (mut all, mut link) = (vec![full.clone()], None);
    while let Some(d) = all.pop() { for x in list(&d).unwrap_or_default() { match std::fs::symlink_metadata(&x) { Ok(m) if platform::is_link(&m) && x.is_dir() => link = Some(x), Ok(m) if m.is_dir() => all.push(x), _ => {} } } }
    if let Some(l) = link { return no(409, format!("This folder contains a link ({}), so it can only be deleted outside Northstar.", l.display())); }
    if !json::yes(a.get("force")) && matches!(used, "Voice" | "Music") && runs(&used.to_lowercase()) { return (409, json!({ "error": "in-use", "used": [{ "path": dir, "used": [used] }] })); }
    match std::fs::remove_dir_all(&full) { Ok(()) => { log::line(&format!("{key} model deleted: {dir}")); (200, json!({ "ok": true, "deleted": [dir], "failed": [] })) } Err(e) => { log::line(&format!("delete {}: {e}", full.display())); (200, json!({ "ok": true, "deleted": [], "failed": [{ "path": dir, "error": IN_USE }] })) } }
}

/// What an upload that this program did not see the end of left behind. Nobody can go on with it, and nothing shows it.
pub fn clear_halves(root: &Path) {
    for dir in ["llm", "image"].into_iter().filter_map(|k| folder(root, k)) {
        let mut old = Vec::new();
        below(&dir, &mut |p, _| if p.extension().is_some_and(|e| e == "upload") && ENDS.contains(&p.with_extension("").extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase().as_str()) { old.push(p.to_path_buf()); });
        for p in old { match std::fs::remove_file(&p) { Ok(()) => log::line(&format!("half of an upload cleared away: {}", p.display())), Err(e) => log::line(&format!("{}: {e}", p.display())) } }
    }
}

/// One field of an address' query.
fn arg(q: &str, n: &str) -> String { q.split('&').find_map(|p| p.strip_prefix(n)?.strip_prefix('=')).and_then(|v| files::decode(&v.replace('+', " "))).unwrap_or_default() }
/// POST /api/v1/models/what?name=&for=&folder= with the first bytes of a file: does it belong there? So nobody waits for gigabytes to hear it.
async fn ask(req: Request<Body>) -> Response<Body> {
    let q = req.uri().query().unwrap_or_default().to_string();
    let Ok(b) = Limited::new(req.into_body(), gguf::START).collect().await else { return files::problem(413, "That is more than the beginning of a file.") };
    say(200, &what::answer(&arg(&q, "name"), &b.to_bytes(), &arg(&q, "for"), &arg(&q, "folder")))
}

/// Bring your own model: the file as it is. It gets its name only when all of it is here.
async fn upload(door: &Arc<Door>, f: &Arc<Fetch>, root: &Path, req: Request<Body>) -> Response<Body> {
    let (head, mut body) = req.into_parts();
    match take_in(door, f, root, &head, &mut body).await {
        Ok(v) => say(200, &v),
        Err((c, t)) => {
            // The rest of the file is still on its way. Were it not read, the connection would break and the page would never get the reason.
            tokio::spawn(async move { while let Some(Ok(_)) = body.frame().await {} });
            files::problem(c, &t)
        }
    }
}
async fn take_in(door: &Arc<Door>, f: &Arc<Fetch>, root: &Path, head: &axum::http::request::Parts, body: &mut Body) -> Result<Value, (u16, String)> {
    let q = head.uri.query().unwrap_or_default().to_string();
    let arg = |n: &str| arg(&q, n);
    let (kind, name, dir) = (arg("kind"), safe_name(&arg("name")), safe_name(&arg("folder")));
    let end = name.rsplit_once('.').filter(|(s, _)| !s.is_empty()).map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    if !matches!(kind.as_str(), "llm" | "image") || !ENDS.contains(&end.as_str()) { return Err((400, "Choose a model file (.gguf, .safetensors, .ckpt, .pt, .pth, .bin or .onnx).".into())); }
    let rel = if kind == "image" && !dir.is_empty() { format!("{dir}/{name}") } else { name.clone() };
    let Some(to) = place(root, &kind, &rel) else { return Err((400, "That file name can't be used.".into())) };
    let Some(_mine) = Bringing::new(&door.shelf, &to) else { return Err((409, format!("{rel} is being added already. Wait until that is done."))) };
    if f.needs(&kind, std::slice::from_ref(&rel)).await { return Err((409, COMING.into())); }
    if to.exists() || beside(&to, "part").exists() { return Err((409, format!("There is already a model called {rel}. Rename or delete it first."))); }
    let says: u64 = head.headers.get("content-length").and_then(|v| v.to_str().ok()?.parse().ok()).unwrap_or(0);
    let owed = f.owed(&kind).await;
    let most = platform::space(&to).map_or(0, |(_, free)| free.saturating_sub(SPARE + owed));
    if most == 0 || says > most { return Err((507, "Not enough free space on your computer for this file.".into())); }
    let half = beside(&to, "upload");
    // The page asked already (what it is meant for). Today's page doesn't say, but what goes to Chat has to be for Chat.
    let wants = if kind == "llm" { kind.clone() } else { arg("for") };
    let right = |head: &[u8]| if wants.is_empty() { Ok(()) } else { what::check(&name, head, &wants, &dir).map(|_| ()).map_err(|w| (400, w.whole())) };
    let r = bring(body, &half, says, most, &name, right).await;
    let r = match r { Ok(_) if to.exists() => Err((409, format!("There is already a model called {rel}. Rename or delete it first."))), Ok(n) => tokio::fs::rename(&half, &to).await.and_then(|()| std::fs::File::create(done(&to)).map(|_| n)).map_err(|e| (500, e.to_string())), Err(e) => Err(e) };
    match r {
        Ok(n) => { log::line(&format!("{kind} model brought in: {rel} ({n} bytes)")); door.shelf.changed(); door.tell("/gw/inside/models", &json!({})).await; Ok(json!({ "ok": true, "bytes": n, "path": rel })) }
        Err((c, t)) => { let _ = tokio::fs::remove_file(&half).await; log::line(&format!("a model that was brought in: {t}")); Err((c, t)) }
    }
}
async fn bring(body: &mut Body, half: &Path, says: u64, most: u64, name: &str, right: impl Fn(&[u8]) -> Result<(), (u16, String)>) -> Result<u64, (u16, String)> {
    let e = |e: std::io::Error| { let f = crate::fetch::work::disk(half, &e); (if f.code == "space" { 507 } else { 500 }, if f.code == "space" { "Not enough free space on your computer for this file.".into() } else { f.say }) };
    if let Some(d) = half.parent() { tokio::fs::create_dir_all(d).await.map_err(e)?; }
    let mut f = tokio::io::BufWriter::with_capacity(4 << 20, tokio::fs::File::create(half).await.map_err(e)?);
    let (mut n, mut head) = (0u64, Vec::new());
    while let Some(b) = body.frame().await {
        let Ok(b) = b.map_err(|_| (400, "The upload was cut off. Choose the file again.".to_string()))?.into_data() else { continue };
        n += b.len() as u64;
        if n > most { return Err((507, "Not enough free space on your computer for this file.".into())); }
        if head.len() < gguf::START {
            let had = head.len();
            head.extend(b.iter().take(gguf::START - had));
            if had < 64 && head.len() >= 64 { looks_right(name, &head).map_err(|_| (400, "That is not a model file, whatever its name says.".to_string()))?; }
            if head.len() >= gguf::START { right(&head)?; }
        }
        f.write_all(&b).await.map_err(e)?;
    }
    if n == 0 || (says > 0 && n != says) || head.len() < 64 { return Err((400, "The upload was cut off. Choose the file again.".into())); }
    if head.len() < gguf::START { right(&head)?; }
    f.flush().await.map_err(e)?;
    f.get_ref().sync_all().await.map_err(e)?;
    Ok(n)
}
#[cfg(test)]
#[path = "files_test.rs"]
mod tests;
