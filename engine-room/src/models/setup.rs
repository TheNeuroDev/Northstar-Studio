//! Carries out what an order says to do once its files are here, for picture, video, upscale, voice and music models: the settings that
//! make it one of Studio's models. Everything else in those files stays as it is, and doing it twice changes nothing more.
use super::{config::{change, write_whole}, place};
use crate::data::{json, read_file};
use serde_json::{Map, Value, json};
use std::path::Path;

pub fn carry_out(root: &Path, then: &Value) -> Result<(), String> {
    match json::text(then.get("do")) {
        "picture" => picture(root, then),
        "upscale" => { let name = named(then, "name", 200)?; change(root, "models.json", |c| { part(c, "ui").insert("upscaler".into(), name.into()); Ok(()) }) }
        "sound" if json::text(then.get("feature")) == "music" => music(root, then),
        "sound" => voice(root, then),
        d => Err(format!("Northstar doesn't know how to set up \"{}\". A newer version does.", d.chars().take(40).collect::<String>())),
    }
}
/// An object inside another one, made when it isn't there (or is something else).
fn part<'a>(m: &'a mut Map<String, Value>, k: &str) -> &'a mut Map<String, Value> {
    let v = m.entry(k).or_insert_with(|| json!({}));
    if !v.is_object() { *v = json!({}); }
    match v { Value::Object(o) => o, _ => Box::leak(Box::default()) } // the second never happens: it was just made one
}
fn named<'a>(then: &'a Value, k: &str, most: usize) -> Result<&'a str, String> { Some(json::text(then.get(k))).filter(|t| !t.is_empty() && t.len() <= most && !t.chars().any(char::is_control)).ok_or_else(|| format!("What to set up is not whole ({k}). Pick the model again.")) }
/// A name that goes into ACE-Step's own settings file: nothing in it may end the line.
fn word<'a>(then: &'a Value, k: &str, empty: bool) -> Result<&'a str, String> { let t = json::text(then.get(k)); if (empty || !t.is_empty()) && t.len() <= 80 && t.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)) && !t.contains("..") { Ok(t) } else { Err(format!("What to set up is not whole ({k}). Pick the model again.")) } }

/// A picture, edit or video model: its profile in models.json, its row in the page's list, its steps and its guidance.
fn picture(root: &Path, then: &Value) -> Result<(), String> {
    let feature = json::text(then.get("feature"));
    let (label, recipe, key) = (named(then, "label", 300)?, named(then, "recipe", 80)?, named(then, "key", 300)?);
    let models = then.get("models").and_then(Value::as_object).filter(|m| !m.is_empty() && m.values().all(|v| place(root, "image", json::text(Some(v))).is_some())).ok_or("What to set up is not whole (models). Pick the model again.")?;
    let steps: Vec<i64> = then.get("steps").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_i64).collect();
    let cfg = then.get("cfg").filter(|c| c.as_f64().is_some_and(|n| (0.0..=100.0).contains(&n)));
    change(root, "models.json", |c| {
        let mut p = Map::new();
        for (k, v) in [("label", label.into()), ("recipe", recipe.into()), ("models", Value::Object(models.clone()))] { p.insert(k.into(), v); }
        if !feature.is_empty() && feature != "image" { p.insert("feature".into(), feature.into()); }
        if let Some(v) = then.get("video").filter(|v| v.is_object()) { p.insert("video".into(), v.clone()); }
        if let Some(n) = cfg { p.insert("cfg".into(), n.clone()); }
        // There is one video model: a new one takes the place of the old. Of the others each has a name of its own, and the very same model
        // (picked twice, or set up again after a restart) keeps the one it has.
        let all = part(c, "profiles");
        let same = |v: &Value| ["recipe", "models"].iter().all(|k| v.get(*k) == p.get(*k)) && json::text(v.get("feature")) == json::text(p.get("feature"));
        let key = if feature == "video" { "video".to_string() } else {
            std::iter::once(key.to_string()).chain((2..).map(|i| format!("{key}-{i}"))).find(|k| all.get(k).is_none_or(same)).unwrap_or_else(|| key.into())
        };
        let was = all.get(&key).cloned();
        if let (Some(Value::Object(w)), false) = (&was, feature == "video") { for (k, v) in w { p.entry(k.clone()).or_insert_with(|| v.clone()); } }
        all.insert(key.clone(), Value::Object(p));
        guide(c, &key, cfg, was.as_ref().and_then(|w| w.get("cfg")));
        if let [least, most, usual] = steps[..] { part(part(c, "ui"), "steps").insert(key.clone(), json!([least, most, usual, ""])); }
        if feature == "edit" { part(c, "ui").insert("editProfile".into(), key.as_str().into()); }
        else if steps.len() == 3 && let Some(rows) = part(c, "ui").get_mut("picker").filter(|r| r.is_array()) {
            // Windows PowerShell writes a list of one row as the row itself.
            if rows.get(0).is_some_and(|r| !r.is_array()) { *rows = json!([rows.take()]); }
            if let Some(rows) = rows.as_array_mut() && !rows.iter().any(|r| json::text(r.get(0)) == key) { rows.push(json!([key, label, ""])); }
        }
        Ok(())
    })
}
/// The guidance goes where the page takes it from (ui.sampler). What a person wrote there stays; what an earlier model left is replaced.
fn guide(c: &mut Map<String, Value>, key: &str, cfg: Option<&Value>, was: Option<&Value>) {
    let of = |n: &Value| json!({ "guidance": { "txt_cfg": n } });
    let one = |n: &Value| n.as_f64() == Some(1.0); // what the engine does by itself
    let there = c.get("ui").and_then(|u| u.get("sampler")).and_then(|s| s.get(key)).cloned();
    if there.is_some() && there != was.map(of) { return; }
    match cfg.filter(|n| !one(n)) {
        Some(n) => { part(part(c, "ui"), "sampler").insert(key.into(), of(n)); }
        None if there.is_some() => { part(part(c, "ui"), "sampler").shift_remove(key); }
        None => {}
    }
}

/// ACE-Step reads its .env at its start. config\music.json remembers the pick, for tools\setup-audio.ps1 after a new installation.
fn music(root: &Path, then: &Value) -> Result<(), String> {
    let (dit, lm, label) = (word(then, "dit", false)?, word(then, "lm", true)?, named(then, "label", 300)?);
    let turns = then.get("offload") == Some(&Value::Bool(true));
    let mut had = false;
    change(root, "music.json", |c| {
        had = c.get("offload") == Some(&Value::Bool(true));
        for (k, v) in [("label", label), ("dit", dit), ("lm", lm)] { c.insert(k.into(), v.into()); }
        if turns { c.insert("offload".into(), true.into()); } else { c.shift_remove("offload"); }
        Ok(())
    })?;
    let mut keys = vec![("ACESTEP_CONFIG_PATH", dit), ("ACESTEP_LM_MODEL_PATH", lm), ("ACESTEP_INIT_LLM", if lm.is_empty() { "false" } else { "true" })];
    // Its parts take turns on a small card (both are in ACE-Step's docs/en/API.md). Off again only when it was turned on here.
    if turns || had { let v = if turns { "true" } else { "false" }; keys.extend([("ACESTEP_OFFLOAD_TO_CPU", v), ("ACESTEP_OFFLOAD_DIT_TO_CPU", v)]); }
    env(&root.join("audio").join("ace-step").join(".env"), &keys)
}
/// Changes some KEY=value lines of a file and keeps every other one.
fn env(p: &Path, keys: &[(&str, &str)]) -> Result<(), String> {
    let before = read_file(p).map_err(|e| format!("ACE-Step's settings (.env) can't be read right now ({e})."))?;
    let text = before.as_deref().map(|b| String::from_utf8_lossy(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(b)).into_owned()).unwrap_or_default();
    let of = |l: &str| l.split_once('=').and_then(|(k, _)| keys.iter().find(|(n, _)| *n == k.trim())).copied();
    let mut done: Vec<&str> = Vec::new();
    let mut out: Vec<String> = Vec::new();
    for l in text.trim_end().lines() { match of(l) { Some((k, v)) => if !done.contains(&k) { done.push(k); out.push(format!("{k}={v}")); }, None => out.push(l.into()) } }
    out.extend(keys.iter().filter(|(k, _)| !done.contains(k)).map(|(k, v)| format!("{k}={v}")));
    let new = out.join("\r\n") + "\r\n";
    if before.as_deref() == Some(new.as_bytes()) { return Ok(()); }
    write_whole(p, new.as_bytes()).map_err(|e| format!("ACE-Step's settings (.env) can't be written: {e}"))
}
/// config\voice.json is what voice_server.py reads.
fn voice(root: &Path, then: &Value) -> Result<(), String> {
    let (label, variant, class, language) = (named(then, "label", 300)?, word(then, "variant", false)?, word(then, "class", false)?, word(then, "language", true)?);
    change(root, "voice.json", |c| { for (k, v) in [("label", label), ("variant", variant), ("class", class), ("dir", variant), ("language", language)] { c.insert(k.into(), v.into()); } Ok(()) })
}

#[cfg(test)]
#[path = "setup_test.rs"]
mod tests;
