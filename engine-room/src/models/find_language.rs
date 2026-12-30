//! Chat and Code models. llmfit (a small program, github.com/AlexsJones/llmfit) knows thousands by name and where their files are. What
//! suits this computer is worked out here: llmfit's own guess called a 35B model fast on a 6 GB card, and nobody had measured it.
use super::site::{File, Repo};
use crate::{data::json, models::{beside, config::write_whole, fit::{Room, Runs}}, platform};
use serde_json::{Value, json};
use std::{path::{Path, PathBuf}, sync::Arc, time::{Duration, SystemTime}};
use tokio::io::{AsyncRead, AsyncReadExt};

pub const USES: [&str; 5] = ["general", "chat", "coding", "reasoning", "multimodal"];
pub const LIST: &str = "https://raw.githubusercontent.com/AlexsJones/llmfit/main/llmfit-core/data/hf_models.json";
const RELEASES: &str = "https://github.com/AlexsJones/llmfit/releases";
/// Its answer about 20,000 models is some 40 MB.
const MOST: u64 = 160 << 20;

/// What is known of a language model before it is here.
pub struct About<'a> { pub name: &'a str, /// Of its files; a guess from its size and quantization as long as `exact` is false.
    pub bytes: u64, pub exact: bool, pub params_b: f64, /// Of a mixture of experts: so many billions work on each word (A3B: 3). 0: all of them.
    pub active: f64, /// The longest context it was made for, in tokens. 0: not known.
    pub ctx: u64, /// Its file for pictures. 0: none, or not known yet.
    pub eyes: u64 }
/// `contexts`: as in northstar/part-4/contract.md.
pub struct Suits { pub runs: Runs, pub why: String, pub contexts: Vec<Value> }
pub type Rule = fn(Room, &About) -> Suits;
/// Used until fit.rs' own rule for language models is handed in (Finder::language). Coarse: the files, a tenth more, and 1 GB for a short chat.
pub fn coarse(room: Room, m: &About) -> Suits {
    let need = m.bytes + m.bytes / 10 + (1 << 30);
    let (runs, why) = if m.bytes == 0 || (room.card == 0 && room.ram == 0) { (Runs::No, "Its size is not known, so nobody can say how it runs here.") }
        else if need <= room.card { (Runs::Well, "It fits on your graphics card.") }
        else if need <= room.card + room.ram.saturating_sub(4 << 30) { (Runs::Slowly, "Part of it has to wait in your computer's memory, so answers come slower.") }
        else { (Runs::No, "It is too big for this computer's memory.") };
    Suits { runs, why: why.into(), contexts: Vec::new() }
}
/// Bytes of a model of so many billion parameters, from how far it was made smaller.
fn guess(params_b: f64, quant: &str) -> u64 {
    let q = quant.to_ascii_uppercase();
    let bits = [("F32", 32.0), ("F16", 16.0), ("Q8", 8.5), ("Q6", 6.6), ("Q5", 5.7), ("Q4", 4.85), ("Q3", 3.9), ("Q2", 3.0), ("Q1", 2.0)].iter().find(|(k, _)| q.contains(k)).map_or(4.85, |(_, b)| *b);
    (params_b.max(0.0) * 1e9 * bits / 8.0) as u64
}

// ---- the program ----
pub fn folder(root: &Path) -> PathBuf { root.join("tools").join("llmfit") }
/// Northstar's own copy, else one that the person installed.
pub fn program(root: &Path) -> Option<PathBuf> {
    let name = format!("llmfit{}", std::env::consts::EXE_SUFFIX);
    [folder(root).join(&name)].into_iter().chain(std::env::var_os("PATH").iter().flat_map(std::env::split_paths).map(|d| d.join(&name))).find(|p| p.is_file())
}
/// The person keeps a list of models of their own for llmfit: that one is used, and never written over.
pub fn own_list() -> bool { std::env::var_os("LLMFIT_CUSTOM_MODELS").is_some_and(|v| !v.is_empty()) || std::env::var_os("APPDATA").is_some_and(|d| Path::new(&d).join("llmfit").join("custom_models.json").is_file()) }
/// Is the list fetched again every week? Only when a person turned that on. The old gateway wrote a file when it was turned off: that
/// still counts.
pub fn weekly(root: &Path) -> bool { let d = folder(root); d.join("weekly-list").is_file() && !d.join("no-weekly-list").is_file() }
pub fn set_weekly(root: &Path, on: bool) -> std::io::Result<()> {
    let d = folder(root);
    let gone = |n: &str| match std::fs::remove_file(d.join(n)) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e), _ => Ok(()) };
    if on { gone("no-weekly-list")?; write_whole(&d.join("weekly-list"), b"") } else { gone("weekly-list")?; write_whole(&d.join("no-weekly-list"), b"") }
}
pub fn age(p: &Path) -> Option<Duration> { std::fs::metadata(p).ok()?.modified().ok().map(|t| SystemTime::now().duration_since(t).unwrap_or_default()) }
/// Keeps a list that came from the internet, once it is one. How many models are in it.
pub fn keep_list(root: &Path, b: &[u8]) -> Result<usize, String> {
    let l = values(b);
    if l.len() < 1000 || l.iter().any(|(_, v)| !v.starts_with(b"{") || serde_json::from_slice::<Value>(v).is_err()) { return Err(format!("llmfit's model list looks wrong ({} models). The old one was kept.", l.len())); }
    write_whole(&folder(root).join("catalog.json"), b).map_err(|e| format!("The model list can't be saved: {e}"))?;
    Ok(l.len())
}

/// Runs a program and gives back what it wrote. Whatever it does, it is over after `within`, together with everything it started, and
/// never fills the memory.
pub async fn run(exe: &Path, args: &[String], env: &[(&str, PathBuf)], within: Duration, most: u64) -> Result<Vec<u8>, String> {
    let name = exe.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let mut c = tokio::process::Command::new(exe);
    c.args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    for (k, v) in env { c.env(k, v); }
    for k in ["NORTHSTAR_DOOR_KEY", "NORTHSTAR_ENGINES", "NORTHSTAR_MODEL_KEY"] { c.env_remove(k); }
    let group = platform::Group::new().map_err(|e| format!("{name} could not start: {e}."))?; // it all ends with this value
    let mut child = group.start(&mut c).map_err(|e| format!("{name} could not start: {e}."))?;
    let (Some(out), Some(err)) = (child.stdout.take(), child.stderr.take()) else { return Err(format!("{name} could not start.")) };
    async fn read(r: impl AsyncRead + Unpin, most: u64) -> std::io::Result<Vec<u8>> { let mut b = Vec::new(); r.take(most + 1).read_to_end(&mut b).await?; if b.len() as u64 > most { Err(std::io::Error::other("it wrote far too much")) } else { Ok(b) } }
    let work = async { tokio::try_join!(read(out, most), read(err, 1 << 20), child.wait()) };
    let r = tokio::time::timeout(within, work).await;
    group.end();
    let (out, err, code) = r.map_err(|_| format!("{name} took longer than {} seconds, so it was stopped.", within.as_secs()))?.map_err(|e| format!("{name} failed: {e}."))?;
    if !code.success() { return Err(format!("{name} failed: {}", String::from_utf8_lossy(&err).trim().chars().take(500).collect::<String>())); }
    Ok(out)
}
/// The parts of an object ("key", value) or a list (nothing, value) as they stand there, so that a big answer is never in memory as a whole tree.
pub fn values(b: &[u8]) -> Vec<(&[u8], &[u8])> {
    let (mut out, mut depth, mut text, mut skip, mut from, mut key) = (Vec::new(), 0u32, false, false, 0usize, &b""[..]);
    let cut = |a: usize, z: usize| b.get(a..z).unwrap_or_default().trim_ascii();
    for (i, c) in b.iter().enumerate() {
        if skip { skip = false; continue; }
        if text { match c { b'\\' => skip = true, b'"' => text = false, _ => {} } continue; }
        match c {
            b'"' => text = true,
            b'{' | b'[' => { depth += 1; if depth == 1 { from = i + 1; } }
            b':' if depth == 1 => { key = cut(from, i); from = i + 1; }
            b',' | b'}' | b']' => {
                if depth == 1 { let v = cut(from, i); if !v.is_empty() { out.push((key.trim_ascii(), v)); } key = b""; from = i + 1; }
                if *c != b',' { depth = depth.saturating_sub(1); if depth == 0 { break; } }
            }
            _ => {}
        }
    }
    out
}

/// One model of llmfit's list, as the page gets it, with what it takes to say more once its files are read.
#[derive(Clone, Debug)]
pub struct Model { pub shown: Value, pub open: Option<bool>, pub quant: String, pub repos: Vec<String>, params_b: f64, active: f64, ctx: u64 }
impl Model {
    pub fn runs(&self) -> &str { json::text(self.shown.get("runs")) }
    /// Works out the label. `files`: how big its files are, and the one for pictures.
    pub fn suit(&mut self, room: Room, rule: Rule, files: Option<(u64, u64)>) {
        let bytes = files.map(|f| f.0);
        let name = json::text(self.shown.get("name")).to_string();
        let s = rule(room, &About { name: &name, bytes: bytes.unwrap_or_else(|| guess(self.params_b, &self.quant)), exact: bytes.is_some(), params_b: self.params_b, active: self.active, ctx: self.ctx, eyes: files.map_or(0, |f| f.1) });
        if let Some(o) = self.shown.as_object_mut() { o.insert("runs".into(), s.runs.word().into()); o.insert("why".into(), s.why.into()); o.insert("bytes".into(), json!(bytes)); o.insert("contexts".into(), s.contexts.into()); }
    }
}
/// llmfit's answer: what it says of this computer, and the models that have files for llama.cpp and that it thinks can run at all.
pub fn read(b: &[u8], room: Room, rule: Rule, open: &super::open::Open) -> Result<(Value, Vec<Model>), String> {
    let top = values(b);
    let part = |k: &[u8]| top.iter().find(|(n, _)| *n == k).map(|(_, v)| *v);
    let system: Value = part(b"\"system\"").and_then(|v| serde_json::from_slice(v).ok()).filter(Value::is_object).ok_or("llmfit answered without a report on this computer, so nothing could be rated. Try again.")?;
    let mut l = Vec::new();
    for (_, v) in values(part(b"\"models\"").unwrap_or_default()) {
        let Ok(m) = serde_json::from_slice::<Value>(v) else { continue };
        let t = |k: &str| json::text(m.get(k));
        let repos: Vec<String> = m.get("gguf_sources").and_then(Value::as_array).into_iter().flatten().map(|r| json::text(r.get("repo")).to_string()).filter(|r| super::site::is_repo(r)).collect();
        if repos.is_empty() || !json::yes(m.get("runnable")) { continue; }
        let g = |k: &str| m.get(k).cloned().unwrap_or_default();
        let free = open.of([t("name")].into_iter().chain(repos.first().map(String::as_str)));
        let caps: Vec<&str> = m.get("capability_ids").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
        // tps is llmfit's guess of the speed. It isn't passed on: only a measured one is.
        let shown = json!({ "name": t("name"), "params": t("parameter_count"), "params_b": g("params_b"), "moe": json::yes(m.get("is_moe")), "category": t("category"), "fit": t("fit_level"), "run": t("run_mode"), "score": g("score"), "tps": null,
            "mem": g("memory_required_gb"), "quant": t("best_quant"), "ctx": g("context_length"), "date": t("release_date"), "license": t("license"), "caps": caps, "repos": repos, "quality": m.pointer("/score_components/quality"), "measured": g("measured_tps"), "runs": null, "why": null, "open": free, "bytes": null, "contexts": [] });
        let billions = json::number(m.get("params_b")).unwrap_or(0.0);
        // The name says it (35B-A3B). A mixture whose name doesn't: an eighth, as in most of them.
        let active = if json::yes(m.get("is_moe")) { t("name").split(['-', '_', ' ']).find_map(|w| w.strip_prefix(['A', 'a'])?.strip_suffix(['B', 'b'])?.parse::<f64>().ok()).unwrap_or(billions / 8.0) } else { 0.0 };
        let mut m = Model { open: free, quant: t("best_quant").into(), repos, params_b: billions, active, ctx: json::number(m.get("context_length")).map_or(0, |n| n.max(0.0) as u64), shown };
        m.suit(room, rule, None);
        l.push(m);
    }
    let system = json!({ "gpu": json::text(system.get("gpu_name")), "vram_gb": system.get("gpu_vram_gb"), "ram_gb": system.get("total_ram_gb"), "backend": json::text(system.get("backend")) });
    Ok((system, l))
}
/// Asks llmfit. All of the computer's memory counts, not only what is free now: a loaded model would hide the bigger ones.
pub async fn ask(root: &Path, exe: &Path, use_: &str, room: Room) -> Result<Vec<u8>, String> {
    let mut a: Vec<String> = ["recommend", "--json", "--codes", "--runtime", "llamacpp", "-n", "1000000"].map(String::from).to_vec();
    if !use_.is_empty() { a.extend(["--use-case".into(), use_.into()]); }
    if room.ram > 0 { a.extend(["--ram".into(), format!("{}M", room.ram >> 20)]); }
    let list = folder(root).join("catalog.json");
    let env = if !own_list() && list.is_file() { vec![("LLMFIT_CUSTOM_MODELS", list)] } else { Vec::new() };
    run(exe, &a, &env, Duration::from_secs(60), MOST).await
}

// ---- its files ----
/// A file beside a model that is none: for pictures (mmproj), a small helper that only speeds it up, a table from its making, an add-on.
fn helper(path: &str) -> bool {
    const TAGS: [&str; 5] = ["mmproj", "imatrix", "lora", "draft", "dflash"];
    let start = |s: &str| TAGS.iter().chain(&["mtp"]).any(|t| s.strip_prefix(t).is_some_and(|r| r.is_empty() || r.starts_with(['-', '_', '.']))) || s.strip_prefix("eagle").is_some_and(|r| { let r = r.trim_start_matches(|c: char| c.is_ascii_digit()); r.is_empty() || r.starts_with(['-', '_', '.']) });
    path.to_ascii_lowercase().split('/').any(|s| start(s) || s.split(['-', '_', '.']).skip(1).any(|w| TAGS.contains(&w)))
}
/// "name-00002-of-00005.gguf": its name without the number, and the number.
fn split(path: &str) -> Option<(&str, u32)> {
    let s = path.get(..path.len().checked_sub(5)?).filter(|_| path.to_ascii_lowercase().ends_with(".gguf"))?;
    let (rest, all) = s.rsplit_once("-of-")?;
    let (name, n) = rest.rsplit_once('-')?;
    (all.len() == 5 && n.len() == 5 && all.bytes().all(|b| b.is_ascii_digit())).then(|| Some((name, n.parse().ok()?)))?
}
/// The files of the model in the size that was asked for ("Q4_K_M"); else Q4_K_M, else any Q4. Never a copy in full size.
pub fn choose<'a>(files: &'a [File], quant: &str) -> Vec<&'a File> {
    let words = |f: &File| f.name().to_ascii_uppercase();
    let mains: Vec<&File> = files.iter().filter(|f| f.name().to_ascii_lowercase().ends_with(".gguf") && !helper(&f.path) && split(&f.path).is_none_or(|(_, n)| n == 1) && !["BF16", "FP16", "F16", "FP32", "F32"].iter().any(|w| words(f).split(['-', '_', '.']).any(|x| x == *w))).collect();
    let tag = |q: &str| { let q = q.to_ascii_uppercase(); mains.iter().find(|f| { let w = words(f); w.match_indices(&q).any(|(i, _)| i > 0 && w.get(..i).is_some_and(|b| b.ends_with(['-', '_', '.'])) && w.get(i + q.len()..).is_some_and(|a| a.is_empty() || a.starts_with(['-', '.']))) }).copied() };
    let Some(f) = Some(quant).filter(|q| !q.is_empty()).and_then(tag).or_else(|| tag("Q4_K_M")).or_else(|| mains.iter().find(|f| words(f).split(['-', '_', '.']).any(|w| w == "Q4" || w == "IQ4")).copied()) else { return Vec::new() };
    match split(&f.path) { Some((n, _)) => files.iter().filter(|x| split(&x.path).is_some_and(|(m, _)| m == n)).collect(), None => vec![f] }
}
/// The file with which it can see: F16 if there is one.
pub fn eyes(files: &[File]) -> Option<&File> { let l = || files.iter().filter(|f| f.name().to_ascii_lowercase().contains("mmproj")); l().find(|f| { let n = f.name().to_ascii_lowercase(); n.contains("f16") && !n.contains("bf16") }).or_else(|| l().next()) }
/// GET /gw/models/hf: the model files of a repo, with the checksum the site gives and the version that was read (for the address).
pub fn listing(asked: &str, r: &Arc<Repo>) -> Value { json!({ "repo": asked, "rev": r.rev, "files": r.files.iter().filter(|f| f.path.to_ascii_lowercase().ends_with(".gguf")).map(|f| json!({ "path": f.path, "bytes": f.bytes, "sha": f.sha })).collect::<Vec<_>>() }) }

// ---- llmfit itself ----
/// The version out of ".../releases/tag/v1.4.2", and up to three before it: a build for Windows can come later than its release.
pub fn versions(address: &str) -> Vec<String> {
    let Some(v) = address.rsplit_once("/tag/v").map(|(_, v)| v.split('.').map(|p| p.parse::<u32>().ok()).collect::<Option<Vec<_>>>()) else { return Vec::new() };
    match v.as_deref() { Some([a, b, c]) => (0..=3u32.min(*c)).map(|d| format!("v{a}.{b}.{}", c - d)).collect(), _ => Vec::new() }
}
pub fn newest() -> String { format!("{RELEASES}/latest") }
pub fn zip(v: &str) -> String { format!("{RELEASES}/download/{v}/llmfit-{v}-x86_64-pc-windows-msvc.zip") }
/// Marks that a new list was tried for, so that a computer without internet tries once a day and not each time.
pub fn tried(root: &Path) -> PathBuf { beside(&folder(root).join("catalog"), "tried") }
