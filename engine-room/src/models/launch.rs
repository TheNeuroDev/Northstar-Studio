//! Launch settings for a language model that does not fit on the card, worked out from the memory that is free at that moment. Only for a
//! mixture of experts on an NVIDIA card: all experts lie in the computer's memory, and the ones that are used most are kept on the card as
//! well (llama.cpp's --moe-cache-mib). What room is left lets it read more words at once (-ub).
//!
//! Off until "tuneMixtures": true stands in config\northstar.json. It counts when a model is loaded the next time. Anything that isn't
//! sure (an old llama-server, a card that doesn't say what is free, settings of the person's own) means exactly today's settings. When a
//! model doesn't load with these, it is loaded once more with today's, and that is written down in the store for this model, engine, card
//! and settings. It is forgotten when one of them changes, after 30 days, and when "tuneMixtures" is switched off.
use super::{fit::{self, Kept, Way, assumed}, gguf::{Head, Known}};
use crate::{data::{now, settings}, engines::{Engines, card::Vendor, run::{self, Running}, spec::{self, Model, Spec}}, log, platform};
use serde_json::{Map, Value};
use std::{collections::HashMap, path::Path, sync::{Mutex, OnceLock}, time::Duration};
use tokio_util::sync::CancellationToken;

/// Every number of the rule, and where it comes from.
mod table {
    /// Words read at once, the best first. Measured on one computer (a 12 GB card, 32 GB of memory, a mixture of 33 GB, llama.cpp b13132, each once):
    /// with 2048 and a cache of 5.5 GB together it wrote 62, 60 and 54 words a second after a question of 1,000, 8,000 and 24,000 words, with the
    /// usual settings 27 each time, and the first word after 8,000 came in 13 seconds instead of 30.
    pub const BATCHES: [u64; 3] = [2048, 1024, USUAL];
    pub const USUAL: u64 = 512;
    /// Reading more at once may take this part of the room for the experts, not more (llama.cpp's own --moe-cache-fit does the same).
    pub const READING: u64 = 4;
    /// The answers of Code were as good as before in 19 of 20 easy tasks, with both settings. Chat's, harder tasks and other cards are not tried:
    /// that is why this is off at first. With less than a tenth of the experts on the card, most words would wait for others: then it isn't done.
    pub const TENTH: u64 = 10;
    /// Kept free on top of what is worked out, in bytes. llama.cpp leaves 1 GB when it decides itself. The measured 5.5 GB left only 290 MB of the
    /// card, too little for a browser or a film beside it, so this is half as much again.
    pub const LEFT: u64 = 3 << 29;
    /// After this many days it is tried again.
    pub const DAYS: i64 = 30;
    pub const KEPT: usize = 50;
}
const SWITCH: &str = "tuneMixtures";
const CACHE: &str = "--moe-cache-mib";
const READ: [&str; 2] = ["-ub", "--ubatch-size"];
const READ_MOST: [&str; 2] = ["-b", "--batch-size"];
/// Who says one of these (without --no-host the experts lie where the cache can read them) decides himself what lies where, or changes what the sum is made of.
const OWN: &[&str] = &["-ngl", "--gpu-layers", "--n-gpu-layers", "-ncmoe", "--n-cpu-moe", "-cmoe", "--cpu-moe", "-ncffn", "--n-cpu-ffn", "-ot", "--override-tensor", CACHE, "--moe-cache-host-mib", "--moe-cache-fit", "-fit", "--fit", "-fitt", "--fit-target", "-fitc", "--fit-ctx", "-dev", "--device", "-sm", "--split-mode", "-ts", "--tensor-split", "-mg", "--main-gpu", "-nkvo", "--no-kv-offload", "--no-host", "-c", "--ctx-size", "-ctk", "--cache-type-k", "-ctv", "--cache-type-v", "-np", "--parallel", "-fa", "--flash-attn", "--swa-full", "-m", "--model", "-md", "--model-draft", "-mm", "--mmproj", "--spec-draft-model", "-hfd"];

/// What was worked out. `batch`: None when the person says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Worked { pub aside: usize, pub cache_mib: u64, pub batch: Option<u64> }
impl Worked {
    pub fn arguments(&self) -> Vec<String> {
        let mut a = vec!["--n-cpu-moe".into(), self.aside.to_string(), CACHE.into(), self.cache_mib.to_string()];
        if let Some(b) = self.batch { a.extend(["-ub".into(), b.to_string()]); }
        a
    }
}
/// The rule. `free`: bytes on the card right now. `ram`: all the memory this computer has. None: today's settings.
pub fn work_out(h: &Head, m: &Model, eyes: u64, free: u64, ram: u64) -> Option<Worked> {
    let extra = spec::split(&m.extra);
    let name = |a: &String| a.split('=').next().unwrap_or_default().to_string();
    if extra.iter().any(|a| OWN.contains(&name(a).as_str())) { return None; }
    let said = |k: [&str; 2]| extra.iter().position(|a| k.contains(&name(a).as_str())).map(|i| extra.get(i + 1).and_then(|n| n.parse::<u64>().ok()).filter(|n| (1..=1 << 16).contains(n)));
    let own = match said(READ) { Some(None) => return None, s => s.flatten() };
    let most = match said(READ_MOST) { Some(None) => return None, s => s.flatten().unwrap_or(2048) };
    let ctx = u64::try_from(m.ctx).ok().filter(|c| *c > 0)?;
    let way = |batch, aside| Way { ctx, kept: Kept::of(&m.kv), batch, aside };
    let all = h.layers.len();
    let beside = assumed::CUDA + table::LEFT + if eyes > 0 { eyes + assumed::EYES } else { 0 };
    let room = free.checked_sub(beside)?;
    // It fits as it is, or it is no mixture. And the memory has to be able to hold every expert.
    if !h.is_mixture() || fit::needs(h, way(own.unwrap_or(table::USUAL), 0)).card() <= room || h.expert_bytes() > ram { return None; }
    let needs = |b: u64| fit::needs(h, way(b, all)).card();
    let least = own.unwrap_or(table::USUAL).min(most);
    let left = room.checked_sub(needs(least))?;
    let batch = own.unwrap_or_else(|| table::BATCHES.into_iter().find(|b| *b <= most && needs(*b).saturating_sub(needs(least)) <= left / table::READING).unwrap_or(least)).min(most);
    let cache = room.checked_sub(needs(batch))?.min(h.expert_bytes());
    if cache < h.expert_bytes() / table::TENTH { return None; }
    Some(Worked { aside: all, cache_mib: (cache >> 20) / 64 * 64, batch: own.is_none().then_some(batch) })
}

/// What a llama-server can be told, asked once for every build, and the heads of the models that were looked at.
#[derive(Default)]
pub struct Knows { options: Mutex<HashMap<String, bool>>, heads: Known, ram: OnceLock<u64> }
/// Another file has another size or date.
fn stamp(p: &Path) -> Option<String> { let m = std::fs::metadata(p).ok()?; Some(format!("{}|{}|{}", p.display(), m.len(), m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis())) }
/// Does this build know both options? An older one would end with "invalid argument".
async fn knows(e: &Engines, exe: &Path) -> bool {
    let Some(k) = stamp(exe) else { return false };
    if let Ok(o) = e.knows.options.lock() && let Some(y) = o.get(&k) { return *y; }
    let mut c = tokio::process::Command::new(exe);
    c.arg("--help").stdin(std::process::Stdio::null()).kill_on_drop(true);
    for (k, v) in e.pin().await { c.env(k, v); }
    platform::hide(&mut c);
    let Ok(Ok(out)) = tokio::time::timeout(Duration::from_secs(30), c.output()).await else { return false }; // not written down: it may only have been slow
    let t = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let has = |o: &str| t.split(|c: char| c.is_whitespace() || c == ',').any(|w| w == o);
    let y = has(CACHE) && has("-ub");
    if !y { log::line(&format!("{} doesn't know {CACHE}: models start with the usual settings", exe.display())); }
    if let Ok(mut o) = e.knows.options.lock() { o.insert(k, y); }
    y
}
const STORE: &str = "launch settings that failed";
/// key: [when, why]
fn failed(e: &Engines) -> Map<String, Value> { e.data.db().ok().and_then(|c| settings::get(&c, "store", STORE).ok().flatten()).and_then(|v| if let Value::Object(o) = v { Some(o) } else { None }).unwrap_or_default() }
fn write(e: &Engines, o: Map<String, Value>) { if let Err(f) = e.data.db().and_then(|c| settings::set(&c, "store", STORE, &Value::Object(o))) { log::line(&format!("the launch settings: {f}")); } }
fn when(v: &Value) -> i64 { v.get(0).and_then(Value::as_i64).unwrap_or(0) }
/// The model didn't load with these settings, or ended by itself with them: the next time it gets today's.
pub fn remember(e: &Engines, key: &str, why: &str) {
    let mut o = failed(e);
    o.insert(key.into(), serde_json::json!([now(), why]));
    o.retain(|_, v| (0..table::DAYS * 86_400_000).contains(&(now() - when(v))));
    while o.len() > table::KEPT { let Some(k) = o.iter().min_by_key(|(_, v)| when(v)).map(|(k, _)| k.clone()) else { break }; o.remove(&k); }
    write(e, o);
    log::line("this model starts with the usual settings from now on");
}

/// The same engine with settings worked out for this moment, or None: today's.
async fn tuned(e: &Engines, s: &Spec) -> Option<Spec> {
    let (m, names) = s.talks.as_ref()?;
    let on = spec::settings(&e.root, "northstar.json").ok().flatten().is_some_and(|o| o.get(SWITCH) == Some(&Value::Bool(true)));
    if !on { if !failed(e).is_empty() { write(e, Map::new()); } return None; }
    // Reported to be slower with AMD's Vulkan build.
    if e.card.vendor != Vendor::Nvidia { return None; }
    let h = match e.knows.heads.read(&m.gguf) { Ok(h) => h, Err(t) => { log::line(&format!("the usual settings: {t}")); return None; } };
    if !h.is_mixture() { return None; }
    let eyes = match &m.mmproj { Some(p) => std::fs::metadata(p).ok()?.len(), None => 0 };
    let Some((used, all)) = e.memory.fresh() else { log::line("the usual settings: the graphics card doesn't say how much of its memory is free"); return None };
    let w = work_out(&h, m, eyes, all - used, *e.knows.ram.get_or_init(|| platform::ram().map_or(0, |r| r.1)))?;
    if !knows(e, &m.server).await { return None; }
    let key = format!("{}\n{}\n{} {}\n{}", stamp(&m.gguf)?, stamp(&m.server)?, e.card.uuid, e.card.name, m.same());
    if let Some(v) = failed(e).get(&key) && (0..table::DAYS * 86_400_000).contains(&(now() - when(v))) { log::line("the usual settings: the ones worked out for this model did not work before"); return None; }
    log::line(&format!("settings worked out for {} MB free on the card: {}", (all - used) >> 20, w.arguments().join(" ")));
    Some(Spec { args: spec::arguments(&e.card, m, names, Some(&w)), tuned: Some(key), ..s.clone() })
}
/// Starts an engine: a language model with settings worked out for this moment if there are any, and with today's if it doesn't load with those.
pub async fn start(e: &Engines, s: &Spec, stop: &CancellationToken) -> Result<Running, String> {
    let Some(t) = tuned(e, s).await else { return run::start(s, &e.http, stop).await };
    let why = match run::start(&t, &e.http, stop).await { Ok(r) => return Ok(r), Err(why) => why };
    if stop.is_cancelled() || why.contains(run::STAYS) { return Err(why); }
    log::line(&format!("it did not load with these settings ({why}): once more with the usual ones"));
    let r = run::start(s, &e.http, stop).await;
    // When the usual ones fail too, these were not to blame.
    if r.is_ok() && let Some(k) = &t.tuned { remember(e, k, &why); }
    r
}
#[cfg(test)]
#[path = "launch_test.rs"]
mod tests;
