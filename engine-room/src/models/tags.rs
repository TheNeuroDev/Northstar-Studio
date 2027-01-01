//! Which of many suggestions to show first, and why: the recommended one, a smaller and quicker one, and a bigger and slower one. Bigger is
//! not better by itself: a newer, smaller model often does better, and one that fits on the graphics card answers far sooner than a bigger one
//! that doesn't. So the order is quality first, then how well it runs here; size only breaks a tie. The quality of a chat model is llmfit's own
//! score, which follows public tests. Nobody rates Studio's models: there it is speed for each picture, and how much detail the file keeps.
//! Nothing here promises a speed that nobody measured.
use crate::data::json;
use serde_json::{Value, json};
use std::{cmp::Ordering, collections::HashMap};

struct Item<'a> { at: usize, /// A rating that somebody measured.
    q: Option<f64>, s: f64, size: f64, /// How well it runs here (0: well), and what it works through for each word or picture: more is slower.
    slow: (u8, f64), date: &'a str, paid: u8 }
fn t<'a>(m: &'a Value, k: &str) -> &'a str { json::text(m.get(k)) }
fn n(m: &Value, k: &str) -> f64 { m.get(k).and_then(|v| json::number(Some(v))).unwrap_or(0.0) }
fn order(a: &Item, b: &Item) -> Ordering { b.s.total_cmp(&a.s).then(a.paid.cmp(&b.paid)).then(b.date.cmp(a.date)).then(b.size.total_cmp(&a.size)).then(a.at.cmp(&b.at)) }
/// What is lost when a file is made smaller (llmfit's table).
pub(super) fn lost(quant: &str) -> f64 {
    let q = quant.to_ascii_uppercase();
    for (w, v) in [("F32", 0.0), ("F16", 0.0), ("Q8", 0.0), ("FP8", 0.0), ("Q6", -1.0), ("Q5", -2.0), ("Q4", -5.0), ("Q3", -8.0), ("Q2", -12.0), ("Q1", -12.0)] { if q.contains(w) { return v; } }
    0.0
}
fn squeezed(m: &Value) -> bool { let q = t(m, "quant").to_ascii_uppercase(); let q = q.strip_prefix('I').unwrap_or(&q); q.starts_with("Q1") || q.starts_with("Q2") }
fn tier(b: f64) -> f64 { if b < 1.0 { 30.0 } else if b < 3.0 { 45.0 } else if b < 7.0 { 60.0 } else if b < 10.0 { 75.0 } else if b < 20.0 { 82.0 } else if b < 40.0 { 89.0 } else { 95.0 } }
/// How many billions of a mixture work on each word, when its name says so: 35B-A3B.
fn active(m: &Value) -> Option<f64> { t(m, "name").split(['-', '_', ' ']).find_map(|w| w.strip_prefix(['A', 'a'])?.strip_suffix(['B', 'b'])?.parse().ok()) }

/// The three, as places in `l`: what is recommended, and what is smaller or bigger than that. Never more than one of each.
fn three(items: &[Item], all: &[Item]) -> Vec<(usize, &'static str)> {
    // However good a slow one is: what is recommended runs well, when anything does.
    let Some(level) = items.iter().map(|i| i.slow.0).min() else { return Vec::new() };
    let Some(best) = items.iter().filter(|i| i.slow.0 == level).min_by(|a, b| order(a, b)) else { return Vec::new() };
    let small = items.iter().filter(|i| i.at != best.at && i.size <= best.size * 0.6 && i.slow.0 == 0).min_by(|a, b| order(a, b));
    // Worth the wait only when nothing says that it is worse.
    let large = all.iter().filter(|i| i.at != best.at && i.size >= best.size * 1.3 && i.slow > best.slow && i.q.zip(best.q).is_none_or(|(a, b)| a > b)).min_by(|a, b| order(a, b));
    [Some((best.at, "recommended")), small.map(|i| (i.at, "small")), large.map(|i| (i.at, "large"))].into_iter().flatten().collect()
}
fn text(tag: &str) -> &'static str { match tag { "recommended" => "Recommended", "small" => "Small, but fast", "large" => "Large, but slow", _ => "Closest fit" } }
fn why(tag: &str, kind: &str, runs: &str) -> &'static str {
    match (tag, kind) {
        ("closest", _) => "Nothing that was found runs well on this computer. This one asks the least of it.",
        ("recommended", _) if runs == "slowly" => "The best one for this computer, though it takes its time.",
        ("recommended", "chat") => "The best answers among the models that should run well on this computer.",
        ("recommended", "picture") => "The best mix of detail and speed on this computer.",
        ("recommended", "upscale") => "A good start for most pictures.",
        ("recommended", _) => "The biggest one that runs well on this computer.",
        ("small", "chat") => "Answers sooner and leaves more memory free, but knows less.",
        ("small", "sound" | "video") => "Done sooner and leaves more memory free, with simpler results.",
        ("small", _) => "Done sooner and leaves more memory free.",
        ("large", "chat") => "Better at hard questions, but its answers come slower.",
        _ => "Bigger than the recommended one, so it takes longer here.",
    }
}
fn put(m: &mut Value, tag: &str, kind: &str) {
    let runs = t(m, "runs").to_string();
    if let Some(o) = m.as_object_mut() { o.insert("tag".into(), tag.into()); o.insert("tag_text".into(), text(tag).into()); o.insert("tag_why".into(), why(tag, kind, &runs).into()); }
}
/// The censored ones and the uncensored ones are two lists on the page, so each half gets its own three.
fn halves(l: &[Value]) -> [Vec<usize>; 2] { let of = |y: bool| l.iter().enumerate().filter(|(_, m)| (m.get("open") == Some(&Value::Bool(true))) == y).map(|(i, _)| i).collect(); [of(false), of(true)] }

/// Chat and Code. Left out: what can't run, files that were squeezed too hard, models that only compare texts, and (when there are enough
/// others) those made for one thing only, old ones, and those of makers that Northstar doesn't know. Copies and changed versions of one model count once.
pub fn chat(l: &mut [Value]) {
    for half in halves(l) {
        let list: Vec<(usize, &Value)> = half.iter().filter_map(|i| Some((*i, l.get(*i)?))).filter(|(_, m)| { let w = format!("{} {}", t(m, "category"), t(m, "name")).to_lowercase(); !w.contains("embed") && !w.contains("rerank") }).collect();
        let runs = |m: &Value| t(m, "runs") != "no";
        let good = |m: &Value| runs(m) && !squeezed(m);
        // Made for one thing that isn't talking (judging texts, reading scans), or not yet taught to answer: whatever the list calls it.
        let narrow = |m: &Value| t(m, "name").to_lowercase().split(['/', '-', '_', ' ', '.']).any(|w| matches!(w, "base" | "guard" | "guardian" | "safety" | "ocr" | "reward" | "translate" | "asr" | "tts"));
        let round = |m: &Value| !narrow(m) && matches!(t(m, "category").to_ascii_lowercase().as_str(), "" | "general" | "chat" | "multimodal");
        let of = |f: &dyn Fn(&Value) -> bool| list.iter().copied().filter(|(_, m)| f(m)).collect::<Vec<_>>();
        let newest = list.iter().map(|(_, m)| t(m, "date")).max().unwrap_or_default().to_string();
        let year = |m: &Value| newest.get(..4).and_then(|y| y.parse::<i32>().ok()).is_some_and(|y| t(m, "date") > format!("{}{}", y - 1, newest.get(4..).unwrap_or_default()).as_str());
        // Somebody's own version of a model can be the best one too, but nobody here knows who made it: the well-known makers come first.
        let known = |m: &Value| m.get("known") != Some(&Value::Bool(false));
        // Up to 8192 is what a list says when it doesn't know how long a talk the model was made for. And one that has only a short talk left here fills
        // the memory nearly up. Nobody should start with a few pages.
        let long = |m: &Value| (n(m, "ctx") == 0.0 || n(m, "ctx") > 8192.0) && m.get("contexts").and_then(Value::as_array).and_then(|l| l.iter().find(|c| json::yes(c.get("best")))).is_none_or(|c| n(c, "ctx") >= 32_768.0);
        // Nobody offers a file of an experiment but the one who turns everything into files.
        let spread = |m: &Value| m.get("repos").and_then(Value::as_array).is_none_or(|l| l.len() != 1 || l.iter().filter_map(Value::as_str).any(|r| ["unsloth/", "ggml-org/", "lmstudio-community/", "bartowski/"].iter().any(|o| r.starts_with(o))));
        let well = |l: &[(usize, &Value)]| l.iter().any(|(_, m)| t(m, "runs") == "well");
        let all = of(&good);
        let mut pool = [&(|m: &Value| round(m) && year(m) && long(m) && known(m) && spread(m)) as &dyn Fn(&Value) -> bool, &|m| round(m) && year(m) && long(m) && known(m), &|m| round(m) && long(m) && known(m), &|m| round(m) && year(m) && long(m), &|m| round(m) && long(m), &round]
            .into_iter().map(|f| of(&|m| good(m) && f(m))).find(|l| l.len() > 2 && (well(l) || !well(&all))).unwrap_or(all);
        if pool.is_empty() { pool = of(&runs); }
        if pool.is_empty() {
            let least = list.iter().min_by(|a, b| n(a.1, "params_b").total_cmp(&n(b.1, "params_b"))).map(|(i, _)| *i);
            if let Some(m) = least.and_then(|i| l.get_mut(i)) { put(m, "closest", "chat"); }
            continue;
        }
        let mut one: HashMap<String, (usize, &Value)> = HashMap::new();
        for (i, m) in pool {
            let name = t(m, "name").rsplit('/').next().unwrap_or_default().to_lowercase();
            let size = name.split(['-', '_', ' ']).find(|w| w.strip_suffix('b').is_some_and(|n| n.parse::<f64>().is_ok())).map_or_else(|| format!("{:.0}b", n(m, "params_b")), str::to_string);
            let k = format!("{}:{size}", name.split(['-', '_', ' ', '.']).next().unwrap_or_default());
            let of = |m: &Value| (m.get("repos").and_then(Value::as_array).map_or(0, Vec::len), (n(m, "quality") * 10.0) as i64, t(m, "date").to_string());
            if one.get(&k).is_none_or(|(_, o)| of(m) > of(o)) { one.insert(k, (i, m)); }
        }
        let items: Vec<Item> = one.into_values().map(|(at, m)| {
            let (b, a) = (n(m, "params_b"), active(m).filter(|_| json::yes(m.get("moe"))));
            let wide = |a: f64| (b * a).sqrt();
            // llmfit rates a mixture by the part that works on each word alone, as if 35B-A3B were a 3B. It does as well as about a 10B.
            let q = m.get("quality").and_then(|v| json::number(Some(v))).map(|q| q + a.filter(|a| b > *a).map_or(0.0, |a| tier(wide(a)) - tier(a)));
            let level = u8::from(t(m, "runs") != "well");
            // One that runs slowly is the slower the more it works through for each word: a plain 27B far more than a 26B of which 4B work.
            let wait = f64::from(level) * (30.0 + 0.8 * a.unwrap_or(b));
            Item { at, q, s: q.unwrap_or_else(|| tier(a.map_or(b, wide)) + lost(t(m, "quant"))) - wait - if squeezed(m) { 10.0 } else { 0.0 }, size: b, slow: (level, a.unwrap_or(b)), date: t(m, "date"), paid: 0 }
        }).collect();
        for (i, tag) in three(&items, &items) { if let Some(m) = l.get_mut(i) { put(m, tag, "chat"); } }
    }
}
fn need(m: &Value) -> f64 { let g = n(m, "need_gb"); if g > 0.0 { g } else { n(m, "bytes") / 1e9 } }
fn item<'a>(kind: &str, many: f64, (at, m): (usize, &'a Value)) -> Item<'a> {
    let level = u8::from(!matches!(state(m), "well" | ""));
    let slow = f64::from(level) * 60.0;
    let part: f64 = m.get("parts").and_then(Value::as_array).into_iter().flatten().map(|p| n(p, "bytes")).sum();
    let steps = m.pointer("/steps/2").and_then(|v| json::number(Some(v))).unwrap_or(20.0);
    // The model works once for each step, so its size times its steps is about what a picture costs.
    let work = (n(m, "bytes") - part).max(0.0) / 1_073_741_824.0 * steps;
    let s = match kind {
        "picture" => lost(t(m, "quant")) * 4.0 - slow - if work <= 80.0 { 0.0 } else if work <= 250.0 { 25.0 } else { 60.0 },
        "upscale" => if t(m, "source") == "github" { many - at as f64 } else { 0.0 },
        _ => need(m) - slow * 10.0,
    };
    let size = if kind == "upscale" { n(m, "bytes") } else { need(m) };
    Item { at, q: None, s, size, slow: (level, if kind == "picture" { work } else { size }), date: "", paid: if json::yes(m.get("nc")) { 2 } else { u8::from(t(m, "license").is_empty()) } }
}
/// Studio, Voice and Music. The makers' own files first, when there are enough of them.
pub fn studio(feature: &str, l: &mut [Value]) {
    let kind = match feature { "image" | "edit" => "picture", "upscale" => "upscale", "video" => "video", _ => "sound" };
    for half in halves(l) {
        let list: Vec<(usize, &Value)> = half.iter().filter_map(|i| Some((*i, l.get(*i)?))).collect();
        let like = |w: &[&str]| { let a: Vec<_> = list.iter().copied().filter(|(_, m)| m.get("disk_ok") != Some(&Value::Bool(false)) && w.contains(&state(m))).collect(); let own: Vec<_> = a.iter().copied().filter(|(_, m)| json::yes(m.get("official"))).collect(); if own.len() < 3 { a } else { own } };
        let many = list.len() as f64;
        let mut ok = like(&["well"]);
        if ok.is_empty() { ok = like(&["slowly", ""]); }
        if ok.is_empty() {
            let least = list.iter().min_by(|a, b| (a.1.get("disk_ok") == Some(&Value::Bool(false))).cmp(&(b.1.get("disk_ok") == Some(&Value::Bool(false)))).then(need(a.1).total_cmp(&need(b.1)))).map(|(i, _)| *i);
            if let Some(m) = least.and_then(|i| l.get_mut(i)) { put(m, "closest", kind); }
            continue;
        }
        let items: Vec<Item> = ok.into_iter().map(|x| item(kind, many, x)).collect();
        let more: Vec<Item> = like(&["well", "slowly", ""]).into_iter().map(|x| item(kind, many, x)).collect();
        for (i, tag) in three(&items, &more) { if let Some(m) = l.get_mut(i) { put(m, tag, kind); } }
    }
}
fn state(m: &Value) -> &str { if t(m, "fit") == "unknown" { "" } else { t(m, "runs") } }

/// What a suggested model can take in beside words.
pub fn takes(feature: &str, m: &Value) -> Value {
    let has = |w: &str| m.get("caps").and_then(Value::as_array).is_some_and(|l| l.iter().any(|c| c == w));
    let l: Vec<&str> = match feature {
        "chat" => [("vision", "pictures"), ("video", "video"), ("audio", "audio")].into_iter().filter(|(c, _)| has(c)).map(|(_, t)| t).collect(),
        "edit" => vec!["pictures"],
        "video" if matches!(json::text(m.pointer("/video/inputs")), "image" | "both") => vec!["pictures"],
        _ => Vec::new(),
    };
    json!(l)
}
#[cfg(test)]
#[path = "tags_test.rs"]
mod tests;
