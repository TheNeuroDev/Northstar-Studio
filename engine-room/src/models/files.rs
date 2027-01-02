//! The model files on this computer, for Manage: which there are, what uses each, how much room everything takes; and rename, delete, use
//! and bring your own. Answers the addresses of the page of before (/gw/models...). Folders are walked beside the requests, never in one.
use super::{beside, config::{self, is_eyes, same, stem}, done, fit::{self, Room}, folder, gguf, notes::{self, Notes}, place, what};
use crate::{Door, data::{Data, json, list, ms}, engines::{card::Card, inside, routes::say, spec::{self, Models}}, fetch::{Fetch, routes::{ENDS, safe_name}, work::looks_right}, files, log, platform};
use axum::{body::Body, http::{Method, Request, Response}};
use http_body_util::{BodyExt, Limited};
use serde_json::{Map, Value, json};
use std::{collections::{BTreeMap, HashMap, HashSet}, path::{Path, PathBuf}, sync::{Arc, Mutex}, time::{Duration, Instant, SystemTime}};
use tokio::io::AsyncWriteExt;

const COMING: &str = "This model is still downloading. Wait for it to complete, or cancel the download first.";
const IN_USE: &str = "This file is in use by an engine. Select Free GPU and retry.";
/// So much stays free after anything is brought in.
const SPARE: u64 = 5 << 30;
/// A model that reads less than this at once forgets the question while it answers.
const SHORTEST: u64 = 2048;
type Stamp = (u64, Option<SystemTime>);

/// What was read once and is still true.
#[derive(Default)]
pub struct Shelf { eyes: Mutex<HashMap<PathBuf, (Stamp, bool)>>, heads: gguf::Known, sizes: Mutex<Option<(Instant, Value, Value)>>, walking: tokio::sync::Mutex<()>, bringing: Mutex<HashSet<String>> }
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
    /// Something came or went: the sizes are worked out again.
    pub fn changed(&self) { if let Ok(mut s) = self.sizes.lock() { *s = None; } }
}

pub fn mine(door: &Door, path: &str) -> bool { door.fetch.is_some() && matches!(path.to_ascii_lowercase().as_str(), "/gw/models" | "/gw/models/use" | "/gw/models/rename" | "/gw/models/delete" | "/gw/models/engine-delete" | "/gw/models/upload" | "/gw/models/look" | "/gw/models/label" | "/gw/models/context") }
pub async fn serve(door: &Arc<Door>, own: bool, req: Request<Body>) -> Response<Body> {
    let (Some(f), Some(e)) = (door.fetch.clone(), door.engines.clone()) else { return files::problem(404, "not found") };
    let low = req.uri().path().to_ascii_lowercase();
    let (root, card) = (door.settings.root.clone(), e.card.clone());
    match (req.method(), low.as_str()) {
        (&Method::GET, "/gw/models") => return all(door, own.then_some(&f), root, card).await,
        (&Method::POST, "/gw/models/upload") => return upload(door, &f, &root, req).await,
        (&Method::POST, "/gw/models/look") => return look(req).await,
        (&Method::POST, "/gw/models") | (&Method::GET, _) => return files::problem(405, "method"),
        (&Method::POST, _) => {}
        _ => return files::problem(405, "method"),
    }
    let Ok(b) = Limited::new(req.into_body(), 1 << 20).collect().await else { return files::problem(413, "Request too large.") };
    let Some((Value::Object(a), _)) = json::read(&b.to_bytes()) else { return files::problem(400, "Invalid request.") };
    if !matches!(low.as_str(), "/gw/models/use" | "/gw/models/label" | "/gw/models/context") {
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
        "/gw/models/label" => label(&root, &a),
        "/gw/models/context" => length(&root, Room::of(&card, platform::ram().map_or(0, |r| r.1), "chat"), &card, &a),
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
fn below(dir: &Path, f: &mut impl FnMut(&Path, &std::fs::Metadata)) {
    let mut all = vec![dir.to_path_buf()];
    while let Some(d) = all.pop() {
        for x in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let Ok(m) = std::fs::symlink_metadata(x.path()) else { continue };
            if platform::is_link(&m) { continue; }
            if m.is_dir() { all.push(x.path()); } else { f(&x.path(), &m); }
        }
    }
}
fn size(dir: &Path) -> (u64, u64) { let (mut b, mut n) = (0, 0); below(dir, &mut |_, m| { b += m.len(); n += 1; }); (b, n) }

/// What the settings use, read once for the whole list.
struct Uses { language: Vec<(PathBuf, String)>, /// The length that Chat's and Code's model is started with.
    lengths: Vec<(PathBuf, u64)>, image: BTreeMap<String, Vec<String>>, /// Picture models that start from a picture.
    seeing: HashSet<String>, upscaler: String }
impl Uses {
    fn read(root: &Path, card: &Card) -> Uses {
        let (mut language, mut lengths) = (Vec::new(), Vec::new());
        let own = spec::settings(root, "freefall-model.json").ok().flatten().is_some_and(|c| !json::text(c.get("gguf")).trim().is_empty());
        for (role, label) in [("chat", "Chat"), ("code", "Code"), ("freefall", "Voice Control")] {
            if role == "freefall" && !own { continue; }
            if let Ok(m) = spec::model(root, card, role) { if let Some(e) = m.mmproj { language.push((e, format!("{label} (vision)"))); }
                if role != "freefall" { lengths.push((m.gguf.clone(), m.ctx.max(0).cast_unsigned())); } language.push((m.gguf, label.into())); }
        }
        let c = spec::settings(root, "models.json").ok().flatten().unwrap_or_default();
        let mut image: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut seeing = HashSet::new();
        for p in c.get("profiles").and_then(Value::as_object).into_iter().flat_map(Map::values) {
            if json::text(p.get("feature")) == "edit" || matches!(json::text(p.pointer("/video/inputs")), "image" | "both") { seeing.extend(p.get("models").and_then(Value::as_object).into_iter().flat_map(Map::values).filter_map(Value::as_str).map(|f| f.replace('\\', "/"))); }
        }
        for (k, roles) in roles(&c) {
            let Some(p) = c.get("profiles").and_then(|p| p.get(&k)) else { continue };
            let label = Some(json::text(p.get("label"))).filter(|l| !l.is_empty()).unwrap_or(&k);
            for f in p.get("models").and_then(Value::as_object).into_iter().flat_map(Map::values).filter_map(Value::as_str) { image.entry(f.replace('\\', "/")).or_default().push(format!("Image: {label} ({})", roles.join(", "))); }
        }
        for f in c.get("preload").and_then(Value::as_object).into_iter().flat_map(Map::values).filter_map(Value::as_str) { let e = image.entry(f.replace('\\', "/")).or_default(); if e.is_empty() { e.push("Image (preloaded)".into()); } }
        let upscaler = Models::read(root).ok().and_then(|m| spec::upscaler(root, &m).ok().flatten()).unwrap_or_default();
        Uses { language, lengths, image, seeing, upscaler }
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
/// How a chat model runs here, from its own file: the label of the suggestions, for one that is here already. And the lengths it can have.
fn suits(room: Room, shelf: &Shelf, p: &Path) -> Option<(Vec<fit::Context>, u64)> {
    let h = shelf.heads.read(p).ok().filter(|h| !h.layers.is_empty())?;
    let eyes = config::eyes_of(p).and_then(|e| std::fs::metadata(e).ok()).map_or(0, |m| m.len());
    Some((fit::contexts(room, &h, eyes), h.ctx))
}
/// "64K". A number between the usual ones is said as it is.
pub fn said(ctx: u64) -> String { if ctx.is_multiple_of(1024) { format!("{}K", ctx / 1024) } else { let t = ctx.to_string(); let (a, b) = t.split_at(t.len().saturating_sub(3)); if a.is_empty() { b.into() } else { format!("{a},{b}") } } }
/// What a model can take in beside words: what the part beside it says of itself. An old one that says nothing sees pictures.
fn takes(model: &Path) -> Vec<&'static str> {
    let Some(e) = config::eyes_of(model) else { return Vec::new() };
    let g = gguf::first_lines(&e);
    [(g.sees.unwrap_or(g.hears != Some(true)), "pictures"), (g.hears == Some(true), "audio")].into_iter().filter(|t| t.0).map(|t| t.1).collect()
}
/// The folders whose files draw: only there does censored or uncensored mean something.
fn draws(rel: &str) -> bool { rel.starts_with("diffusion_models/") || rel.starts_with("checkpoints/") }
fn shown(root: &Path, kind: &str, uses: &Uses, shelf: &Shelf, room: Option<Room>) -> Vec<Value> {
    let Some(base) = folder(root, kind) else { return Vec::new() };
    let mut l = Vec::new();
    below(&base, &mut |p, m| if p.extension().is_some_and(|e| ENDS.contains(&e.to_string_lossy().to_ascii_lowercase().as_str())) { l.push((p.to_path_buf(), (m.len(), m.modified().ok()))); });
    l.sort();
    let notes = Notes::read(root);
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
        let note = notes.of(kind, &rel);
        let model = kind == "llm" && !eyes;
        let suits = room.filter(|_| model && whole).and_then(|r| suits(r, shelf, p));
        let best = suits.as_ref().and_then(|(l, _)| l.iter().find(|c| c.best));
        let takes = if model { takes(p) } else if uses.seeing.contains(&rel) && draws(&rel) { vec!["pictures"] } else { Vec::new() };
        // What it is started with, or would be: what was set for it, else the longest that runs well.
        let now = uses.lengths.iter().find(|(g, _)| same(g, p)).map(|l| l.1).or(note.ctx).or(best.map(|c| c.ctx));
        let context = now.filter(|_| model).map(|n| json!({ "now": n, "text": said(n), "set": note.ctx.is_some(), "most": suits.as_ref().map(|s| s.1).filter(|n| *n > 0), "choices": suits.as_ref().map(|(l, _)| l.iter().map(|c| { let mut v = c.write(); if let Some(o) = v.as_object_mut() { o.insert("text".into(), said(c.ctx).into()); } v }).collect::<Vec<_>>()) }));
        out.push(json!({ "kind": kind, "path": rel, "name": name, "bytes": bytes, "parts": all.len(), "vision": eyes, "runs": best.map(|c| c.fits.runs.word()), "why": best.map(|c| c.fits.why.as_str()), "complete": whole, "modified": s.1.map_or(0, ms), "used": uses.of(kind, p, &rel),
            "label": if model || draws(&rel) { notes::word(note.open) } else { Value::Null }, "own_word": note.own_word, "own": note.own, "takes": takes, "context": context }));
    }
    out
}
/// The models on this computer that can chat, for Chat's own list.
pub fn for_chat(root: &Path, card: &Card, shelf: &Shelf) -> Vec<Value> {
    let (uses, room) = (Uses::read(root, card), Room::of(card, platform::ram().map_or(0, |r| r.1), "chat"));
    let base = folder(root, "llm").unwrap_or_default();
    shown(root, "llm", &uses, shelf, room).into_iter().filter(|m| m.get("vision") != Some(&Value::Bool(true))).map(|m| {
        let of = |k: &str| m.get(k).cloned().unwrap_or_default();
        let at = base.join(json::text(m.get("path")));
        let takes = |what: &str| m.get("takes").and_then(Value::as_array).is_some_and(|l| l.iter().any(|t| t == what));
        // The length that the person set for this model goes wherever the model goes (config::use_model).
        let ctx = m.get("context").filter(|c| c.get("set") == Some(&Value::Bool(true))).and_then(|c| c.get("now")?.as_i64())
            .or_else(|| config::length(root, card, room, &at, shelf.heads.read(&at).ok().filter(|h| !h.layers.is_empty()).as_ref()));
        let mut v = json!({ "file": of("path"), "name": stem(json::text(m.get("name"))), "bytes": of("bytes"), "sees": takes("pictures"), "hears": takes("audio"), "current": m.get("used").and_then(Value::as_array).is_some_and(|l| l.iter().any(|u| u == "Chat")), "ready": of("complete"), "runs": json::text(m.get("runs")) });
        if let (Some(o), Some(n)) = (v.as_object_mut(), ctx) { o.insert("ctx".into(), n.into()); }
        v
    }).collect()
}
/// The engines that keep models of their own: key, words, folder, what uses it.
fn others(root: &Path) -> [(&'static str, &'static str, PathBuf, &'static str); 4] {
    let hub = std::env::var_os("HF_HOME").map(PathBuf::from).or_else(|| std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(|h| PathBuf::from(h).join(".cache").join("huggingface"))).unwrap_or_default().join("hub");
    let at = |k| folder(root, k).unwrap_or_default();
    [("music", "Music engine models", at("music"), "Music"), ("voice", "Voice models", at("voice"), "Voice"), ("voice-shared", "Voice models in the shared Hugging Face folder", hub, "Voice"), ("clip", "Clip speech-to-text models", root.join("clip").join("hf").join("hub"), "Clip")]
}
/// The one of them that its engine loads.
fn chosen(root: &Path, key: &str) -> String {
    match key {
        "voice" => spec::settings(root, "voice.json").ok().flatten().map(|c| json::text(c.get("dir")).to_string()).unwrap_or_default(),
        "music" => spec::settings(root, "music.json").ok().flatten().map(|c| json::text(c.get("dit")).to_string()).unwrap_or_default(),
        _ => String::new(),
    }
}
fn sizes(root: &Path, data: &Data) -> (Value, Value) {
    let p = &data.places;
    let mut storage = Vec::new();
    let code = spec::settings(root, "paths.json").ok().flatten().map(|c| json::text(c.get("code")).to_string()).filter(|c| !c.is_empty()).map_or_else(|| root.parent().unwrap_or(root).join("Code"), PathBuf::from);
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
async fn all(door: &Arc<Door>, f: Option<&Arc<Fetch>>, root: PathBuf, card: Card) -> Response<Body> {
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
    let mut o = match made { Ok(Value::Object(o)) => o, _ => return files::problem(500, "The model folders could not be read.") };
    let l = match f { Some(f) => f.list().await.ok(), None => None }; // only the owner sees what is downloaded
    o.insert("downloads".into(), l.and_then(|l| l.get("list").and_then(Value::as_array).map(|l| l.iter().map(as_before).collect())).unwrap_or_default());
    o.insert("hf_token".into(), f.is_none_or(|f| f.net.has_token()).into());
    say(200, &Value::Object(o))
}
/// A download as the page of before knows it, with the new fields beside the old ones.
fn as_before(d: &Value) -> Value {
    let state = json::text(d.get("state"));
    let n = |k: &str| d.get(k).and_then(Value::as_f64);
    let gb = |b: f64| format!("{:.2} GB", b / 1_073_741_824.0);
    let status = match state { "done" => "done", "failed" => "error", "stopped" => "cancelled", _ => "running" };
    let stage = match state { "getting" => format!("downloading {}{}", gb(n("have").unwrap_or(0.0)), n("bytes").map(|b| format!(" of {}", gb(b))).unwrap_or_default()), "waiting" => "queued".into(), "looking" => "starting".into(), "checking" => "verifying".into(), "finishing" => "installing".into(), s => s.to_string() };
    let mut o = d.as_object().cloned().unwrap_or_default();
    for (k, v) in [("kind", if matches!(json::text(d.get("feature")), "chat") { "llm" } else { "image" }.into()), ("status", status.into()), ("stage", stage.into()), ("progress", n("bytes").filter(|b| *b > 0.0).map(|b| (100.0 * n("have").unwrap_or(0.0) / b).round()).into()), ("error", d.get("why").filter(|w| *w != "").cloned().unwrap_or_default())] { o.insert(k.into(), v); }
    Value::Object(o)
}

fn take(root: &Path, card: &Card, a: &Map<String, Value>) -> Said {
    let role = json::text(a.get("role"));
    let rel = json::text(a.get("path"));
    if role == "upscale" { return match config::use_upscaler(root, &rel.replace('\\', "/")) { Ok(name) => (200, json!({ "ok": true, "role": role, "name": name })), Err((c, e)) => no(c, e) }; }
    if !matches!(role, "chat" | "code") { return no(400, "role must be chat, code or upscale."); }
    if !place(root, "llm", rel).is_some_and(|p| p.is_file()) { return no(404, "Model not found."); }
    match config::use_model(root, card, &[role], rel, None) { Ok(name) => (200, json!({ "ok": true, "role": role, "name": name })), Err(e) => no(409, e) }
}
/// POST /gw/models/label {kind, path, label: "censored" | "uncensored" | ""}: no file says it itself, so the person can.
fn label(root: &Path, a: &Map<String, Value>) -> Said {
    let (kind, rel) = (json::text(a.get("kind")), json::text(a.get("path")).replace('\\', "/"));
    let open = match a.get("label").and_then(Value::as_str) { Some("censored") => Some(false), Some("uncensored") => Some(true), Some("") => None, _ => return no(400, "label must be censored, uncensored or empty.") };
    let Some(p) = Some(kind).filter(|k| matches!(*k, "llm" | "image")).and_then(|k| place(root, k, &rel)).filter(|p| p.is_file()) else { return no(404, "Model not found.") };
    if if kind == "llm" { is_eyes(&p) } else { !draws(&rel) } { return no(409, "That file is only a part of a model, so it has no such label."); }
    match notes::label(root, kind, &rel, open) { Ok(()) => (200, json!({ "ok": true, "label": notes::word(open) })), Err(e) => no(500, e) }
}
/// POST /gw/models/context {path, ctx: 65536 | null}: how much this chat model reads at once. null: Northstar chooses again. It counts from
/// the next start of the model, which comes by itself with the next message.
fn length(root: &Path, room: Option<Room>, card: &Card, a: &Map<String, Value>) -> Said {
    let rel = json::text(a.get("path")).replace('\\', "/");
    let Some(p) = place(root, "llm", &rel).filter(|p| p.is_file()) else { return no(404, "Model not found.") };
    if is_eyes(&p) { return no(409, "That file only lets a model see or hear. It is no model itself."); }
    let h = match gguf::read(&p) { Ok(h) => h, Err(e) => return no(409, e) };
    let eyes = config::eyes_of(&p).and_then(|e| std::fs::metadata(e).ok()).map_or(0, |m| m.len());
    let all = room.map(|r| fit::contexts(r, &h, eyes)).unwrap_or_default();
    let runs = |n: u64| room.map(|r| fit::chat(r, &h, eyes, fit::Way::usual(n)));
    let ctx = match a.get("ctx") {
        Some(Value::Null) => None,
        Some(v) => match v.as_u64() {
            Some(n) if n >= SHORTEST => Some(n / 256 * 256), // the engine counts in steps of 256
            _ => return no(400, format!("Type a whole number, {} or more.", said(SHORTEST))),
        },
        None => return no(400, "ctx must be a number, or null."),
    };
    if let Some(n) = ctx {
        if h.ctx > 0 && n > h.ctx { return no(409, format!("This model was made for {} at most.", said(h.ctx))); }
        // One that runs at no length can be tried at any: a person said "Try anyway".
        if let Some(f) = runs(n).filter(|f| f.runs == fit::Runs::No) && let Some(l) = all.iter().rev().find(|c| c.fits.runs != fit::Runs::No) { return no(409, format!("{} is too long for this computer. {} {} works here.", said(n), f.why, said(l.ctx))); }
    }
    let to = ctx.or_else(|| all.iter().find(|c| c.best).map(|c| c.ctx));
    let set = || { notes::length(root, &rel, ctx)?; if let Some(n) = to { config::set_length(root, card, &p, n)?; } Ok::<_, String>(()) };
    if let Err(e) = set() { return no(409, e); }
    let f = to.and_then(runs);
    (200, json!({ "ok": true, "ctx": to, "text": to.map(said), "set": ctx.is_some(), "runs": f.as_ref().map(|f| f.runs.word()), "why": f.as_ref().map(|f| f.why.as_str()) }))
}
fn rename(root: &Path, a: &Map<String, Value>) -> Said {
    let kind = json::text(a.get("kind"));
    let Some(full) = Some(kind).filter(|k| matches!(*k, "llm" | "image")).and_then(|k| place(root, k, json::text(a.get("path")))).filter(|p| p.is_file()) else { return no(404, "Model not found.") };
    let old = full.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let end = full.extension().unwrap_or_default().to_string_lossy().into_owned();
    let mut to = safe_name(json::text(a.get("to")));
    if let Some((s, e)) = to.rsplit_once('.') && e.eq_ignore_ascii_case(&end) { to = s.to_string(); }
    let to = stem(&format!("{to}.x")).trim_matches(['.', ' ']).to_string();
    if to.is_empty() { return no(400, "Enter a new name."); }
    let files = parts(&full);
    let split = gguf::parts(&old).len() > 1;
    let moves: Vec<(PathBuf, PathBuf)> = files.iter().map(|p| { let n = p.file_name().unwrap_or_default().to_string_lossy().into_owned(); let tail = if split { n.get(stem(&old).len()..).unwrap_or_default().to_string() } else { format!(".{end}") }; (p.clone(), p.with_file_name(format!("{to}{tail}"))) }).collect();
    let Some(new) = moves.first().map(|m| m.1.clone()) else { return no(404, "Model not found.") };
    let (Some(was), Some(is)) = (config::rel(root, kind, &full), config::rel(root, kind, &new)) else { return no(400, "Invalid file name.") };
    if place(root, kind, &is).is_none() { return no(400, "Invalid file name."); }
    if new == full { return (200, json!({ "ok": true, "path": is })); }
    for (a, b) in &moves { if b.exists() && !same(a, b) { return no(409, format!("A model named {} already exists.", b.file_name().unwrap_or_default().to_string_lossy())); } }
    // All of them, or none.
    let back = |n: usize| for (a, b) in moves.iter().take(n) { let _ = std::fs::rename(b, a); let _ = std::fs::rename(done(b), done(a)); };
    for (n, (a, b)) in moves.iter().enumerate() {
        if let Err(e) = std::fs::rename(a, b) { log::line(&format!("rename {}: {e}", a.display())); back(n); return no(409, IN_USE); }
        if done(a).exists() { let _ = std::fs::rename(done(a), done(b)); }
    }
    if let Err(e) = config::renamed(root, kind, &was, &is) { back(moves.len()); let _ = config::renamed(root, kind, &is, &was); return no(409, e); }
    if let Err(e) = notes::renamed(root, kind, &was, &is) { log::line(&e); }
    log::line(&format!("{kind} model {old} is now called {}", new.file_name().unwrap_or_default().to_string_lossy()));
    (200, json!({ "ok": true, "path": is }))
}
fn delete(root: &Path, card: &Card, a: &Map<String, Value>) -> Said {
    let kind = json::text(a.get("kind"));
    if !matches!(kind, "llm" | "image") { return no(404, "Model not found."); }
    let asked: Vec<&str> = match a.get("paths") { Some(Value::Array(l)) => l.iter().filter_map(Value::as_str).collect(), Some(Value::String(s)) => vec![s], _ => Vec::new() };
    let items: Vec<(&str, PathBuf)> = asked.into_iter().filter_map(|r| Some((r, place(root, kind, r).filter(|p| p.is_file())?))).collect();
    if items.is_empty() { return no(404, "Model not found."); }
    if !json::yes(a.get("force")) {
        let uses = Uses::read(root, card);
        let used: Vec<Value> = items.iter().map(|(r, p)| (r, uses.of(kind, p, &r.replace('\\', "/")))).filter(|(_, u)| !u.is_empty()).map(|(r, u)| json!({ "path": r, "used": u })).collect();
        if !used.is_empty() { return (409, json!({ "error": "in-use", "used": used })); }
    }
    let (mut gone, mut failed) = (Vec::new(), Vec::new());
    for (r, p) in items {
        // The first part last: as long as it is there, the model still shows and can be deleted again.
        let r2 = parts(&p).into_iter().rev().try_for_each(|p| { std::fs::remove_file(&p)?; match std::fs::remove_file(done(&p)) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e), _ => Ok(()) } });
        match r2 { Ok(()) => { log::line(&format!("{kind} model deleted: {r}")); if let Err(e) = notes::gone(root, kind, r) { log::line(&e); } gone.push(r); } Err(e) => { log::line(&format!("delete {r}: {e}")); failed.push(json!({ "path": r, "error": IN_USE })); } }
    }
    (200, json!({ "ok": true, "deleted": gone, "failed": failed }))
}
/// One part of what an engine keeps for itself.
fn delete_part(root: &Path, a: &Map<String, Value>, runs: impl Fn(&str) -> bool) -> Said {
    let dir = json::text(a.get("dir"));
    let Some((key, _, base, used)) = others(root).into_iter().find(|o| o.0 == json::text(a.get("key"))) else { return no(400, "Unknown folder.") };
    if dir.contains(['/', '\\']) { return no(400, "Invalid name."); }
    let Some(full) = files::inside(&base, dir).filter(|p| p.is_dir()) else { return no(404, "Model not found.") };
    // A link inside would make the delete reach out of the folder.
    let (mut all, mut link) = (vec![full.clone()], None);
    while let Some(d) = all.pop() { for x in list(&d).unwrap_or_default() { match std::fs::symlink_metadata(&x) { Ok(m) if platform::is_link(&m) && x.is_dir() => link = Some(x), Ok(m) if m.is_dir() => all.push(x), _ => {} } } }
    if let Some(l) = link { return no(409, format!("This folder contains a symbolic link ({}). Delete it outside Northstar.", l.display())); }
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

/// One field of what stands behind the "?".
fn arg(q: &str, n: &str) -> String { q.split('&').find_map(|p| p.strip_prefix(n)?.strip_prefix('=')).and_then(|v| files::decode(&v.replace('+', " "))).unwrap_or_default() }
/// What a file is and where it would go, from its first bytes, before a person waits for all of it (what.rs).
async fn look(req: Request<Body>) -> Response<Body> {
    let q = req.uri().query().unwrap_or_default().to_string();
    let Ok(b) = Limited::new(req.into_body(), what::MOST).collect().await else { return files::problem(413, "Request too large.") };
    let b = b.to_bytes();
    let (name, size, fo, kind, folder) = (safe_name(&arg(&q, "name")), arg(&q, "size").parse::<u64>().ok(), arg(&q, "for"), arg(&q, "kind"), safe_name(&arg(&q, "folder")));
    if what::feature(&fo).is_none() || !matches!(kind.as_str(), "" | "llm" | "image") { return files::problem(400, "Unknown feature."); }
    if !ENDS.contains(&name.rsplit('.').next().unwrap_or_default().to_ascii_lowercase().as_str()) { return files::problem(400, MODEL_FILE); }
    match tokio::task::spawn_blocking(move || what::look(&name, &b, size, &fo, &kind, &folder)).await { Ok(v) => say(200, &v), Err(e) => files::problem(500, &e.to_string()) }
}
const MODEL_FILE: &str = "Select a model file (.gguf, .safetensors, .ckpt, .pt, .pth, .bin or .onnx).";
/// Bring your own model: the file as it is. It gets its name only when all of it is here. `for`: the feature it is brought for. Without
/// it, and without `kind`, it goes where it belongs by itself.
async fn upload(door: &Arc<Door>, f: &Arc<Fetch>, root: &Path, req: Request<Body>) -> Response<Body> {
    let (head, mut body) = req.into_parts();
    match take_in(door, f, root, &head, &mut body).await {
        Ok(v) => say(200, &v),
        Err((c, v)) => {
            // The rest of the file is still on its way. Were it not read, the connection would break and the page would never get the reason.
            tokio::spawn(async move { while let Some(Ok(_)) = body.frame().await {} });
            say(c, &v)
        }
    }
}
type Refused = (u16, Value);
fn refuse(c: u16, t: impl Into<String>) -> Refused { no(c, t) }
async fn take_in(door: &Arc<Door>, f: &Arc<Fetch>, root: &Path, head: &axum::http::request::Parts, body: &mut Body) -> Result<Value, Refused> {
    let q = head.uri.query().unwrap_or_default().to_string();
    let (kind, name, dir, fo) = (arg(&q, "kind"), safe_name(&arg(&q, "name")), safe_name(&arg(&q, "folder")), arg(&q, "for"));
    let end = name.rsplit_once('.').filter(|(s, _)| !s.is_empty()).map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    if !matches!(kind.as_str(), "" | "llm" | "image") || !ENDS.contains(&end.as_str()) { return Err(refuse(400, MODEL_FILE)); }
    if what::feature(&fo).is_none() { return Err(refuse(400, "Unknown feature.")); }
    let says: u64 = head.headers.get("content-length").and_then(|v| v.to_str().ok()?.parse().ok()).unwrap_or(0);
    // As much of it as it takes to tell what it is, before anything is written.
    let (mut first, mut need) = (Vec::new(), 64usize);
    let said = loop {
        while first.len() < need { match body.frame().await { Some(Ok(b)) => if let Ok(b) = b.into_data() { first.extend_from_slice(&b); }, Some(Err(_)) => return Err(refuse(400, CUT)), None => break } }
        if first.len() < 64 { return Err(refuse(400, CUT)); }
        looks_right(&name, &first).map_err(|_| refuse(400, "The file content is not a model file."))?;
        let (n, b) = (name.clone(), std::mem::take(&mut first));
        let (said, b) = tokio::task::spawn_blocking(move || (what::of(&n, &b, (says > 0).then_some(says)), b)).await.map_err(|e| refuse(500, e.to_string()))?;
        first = b;
        match said { what::Said::More(n) if n > need && first.len() >= need => need = n, what::Said::More(_) => break what::Said::Unknown, s => break s }
    };
    let (kind, dir) = what::goes(said, &fo, &kind, &dir).map_err(|n| (409, n.write()))?;
    let rel = if kind == "image" && !dir.is_empty() { format!("{dir}/{name}") } else { name.clone() };
    let Some(to) = place(root, &kind, &rel) else { return Err(refuse(400, "Invalid file name.")) };
    let Some(_mine) = Bringing::new(&door.shelf, &to) else { return Err(refuse(409, format!("{rel} is already being added."))) };
    if f.needs(&kind, std::slice::from_ref(&rel)).await { return Err(refuse(409, COMING)); }
    if to.exists() || beside(&to, "part").exists() { return Err(refuse(409, format!("A model named {rel} already exists. Rename or delete it first."))); }
    let owed = f.owed(&kind).await;
    let most = platform::space(&to).map_or(0, |(_, free)| free.saturating_sub(SPARE + owed));
    if most == 0 || says > most { return Err(refuse(507, "Insufficient disk space for this file.")); }
    let half = beside(&to, "upload");
    let r = bring(first, body, &half, says, most).await;
    let r = match r { Ok(_) if to.exists() => Err((409, format!("A model named {rel} already exists. Rename or delete it first."))), Ok(n) => tokio::fs::rename(&half, &to).await.and_then(|()| std::fs::File::create(done(&to)).map(|_| n)).map_err(|e| (500, e.to_string())), Err(e) => Err(e) };
    match r {
        Ok(n) => {
            log::line(&format!("{kind} model brought in: {rel} ({n} bytes)"));
            if let Err(e) = notes::brought(root, &kind, &rel) { log::line(&e); }
            door.shelf.changed();
            door.tell("/gw/inside/models", &json!({})).await;
            let mut v = json!({ "ok": true, "bytes": n, "path": rel, "what": null });
            if let what::Said::Is(w) = said { what::about(w, &mut v); }
            if let Some(o) = v.as_object_mut() { o.insert("kind".into(), kind.into()); o.insert("folder".into(), dir.into()); }
            Ok(v)
        }
        Err((c, t)) => { let _ = tokio::fs::remove_file(&half).await; log::line(&format!("a model that was brought in: {t}")); Err(refuse(c, t)) }
    }
}
const CUT: &str = "The upload was interrupted. Select the file again.";
async fn bring(first: Vec<u8>, body: &mut Body, half: &Path, says: u64, most: u64) -> Result<u64, (u16, String)> {
    let e = |e: std::io::Error| { let f = crate::fetch::work::disk(half, &e); (if f.code == "space" { 507 } else { 500 }, if f.code == "space" { "Insufficient disk space for this file.".into() } else { f.say }) };
    if let Some(d) = half.parent() { tokio::fs::create_dir_all(d).await.map_err(e)?; }
    let mut f = tokio::io::BufWriter::with_capacity(4 << 20, tokio::fs::File::create(half).await.map_err(e)?);
    let mut n = first.len() as u64;
    f.write_all(&first).await.map_err(e)?;
    drop(first);
    while let Some(b) = body.frame().await {
        let Ok(b) = b.map_err(|_| (400, CUT.to_string()))?.into_data() else { continue };
        n += b.len() as u64;
        if n > most { return Err((507, "Insufficient disk space for this file.".into())); }
        f.write_all(&b).await.map_err(e)?;
    }
    if says > 0 && n != says { return Err((400, CUT.into())); }
    f.flush().await.map_err(e)?;
    f.get_ref().sync_all().await.map_err(e)?;
    Ok(n)
}
#[cfg(test)]
#[path = "files_test.rs"]
mod tests;
