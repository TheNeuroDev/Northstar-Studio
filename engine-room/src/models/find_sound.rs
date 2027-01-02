//! Which models the music engine (ACE-Step 1.5) and the voice engine (Chatterbox) have. Each runs only its own maker's models. The rules
//! are in gw\picker-audio.json.
use super::{Judge, Pick, Piece, regex, site::{File, Repo, Site, all}};
use crate::{data::json, models::fit::{Fits, Room, Runs, Stages}};
use serde_json::{Map, Value, json};
use std::{collections::BTreeSet, sync::Arc};

pub struct Look { pub room: Room, pub judge: Judge, pub today: i64 }
fn list(v: Option<&Value>) -> Vec<&str> { v.and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect() }
fn family(id: &str, label: &str, about: &str, doc: &str, why: &str) -> Value { json!({ "id": id, "label": label, "about": about, "doc": doc, "ok": why.is_empty(), "why": why }) }
fn why(site: &Site, else_: &str) -> String { site.trouble().map_or_else(|| else_.into(), |t| format!("{} Search again.", t.say)) }
/// The families without a search, for when no site answers.
pub fn names(rules: &Value, feature: &str) -> Vec<Value> {
    if feature == "music" { return vec![family("ace-step", "ACE-Step 1.5", "", "", " ")]; }
    rules.pointer("/voice/variants").and_then(Value::as_array).into_iter().flatten().map(|v| family(json::text(v.get("id")), json::text(v.get("label")), json::text(v.get("about")), "", " ")).collect()
}

/// What ACE-Step needs on the card beside a model: the driver's own part and the work itself (its gpu_config.py: 0.5 + 0.3 GB).
const TURNS: u64 = (0.8 * super::GB) as u64;
/// One folder that ACE-Step loads (checkpoints\<name>): a folder of its main repo, or a repo of its own.
struct Folder { name: String, repo: Arc<Repo>, files: Vec<Piece>, bytes: u64, main: bool }
fn folder(name: &str, r: &Arc<Repo>, inside: &str, which: &regex_lite::Regex) -> Option<Folder> {
    let files: Vec<Piece> = r.files.iter().filter_map(|f| { let sub = f.path.strip_prefix(inside)?; (which.is_match(sub) && !sub.split('/').any(|p| p.starts_with('.'))).then(|| piece("", r, f, "music", format!("{name}/{sub}"))) }).collect();
    let weights = |p: &Piece| { let p = p.path.to_ascii_lowercase(); p.ends_with(".safetensors") || p.ends_with(".bin") };
    files.iter().any(weights).then(|| Folder { name: name.into(), repo: r.clone(), bytes: files.iter().map(|f| f.bytes).sum(), files, main: !inside.is_empty() })
}
fn piece(slot: &str, r: &Repo, f: &File, kind: &'static str, rel: String) -> Piece { Piece { slot: slot.into(), repo: r.id.clone(), rev: r.rev.clone(), path: f.path.clone(), bytes: f.bytes, sha: f.sha.clone(), kind, rel } }

/// How a music model runs here: with which song planner (the part that writes the song's structure), and whether its parts take turns.
struct Plan<'a> { fits: Fits, planner: Option<&'a Folder>, turns: bool }
fn plan<'a>(l: &Look, dit: &Folder, shared: &[&Folder], planners: &[&'a Folder], usual: Option<&'a Folder>, work: u64) -> Plan<'a> {
    let small: u64 = shared.iter().map(|c| c.bytes).sum();
    let whole = |p: Option<&Folder>| (l.judge.together)(l.room, dit.bytes + small + p.map_or(0, |p| p.bytes), work);
    if l.room.card == 0 { return Plan { fits: whole(usual), planner: usual, turns: false }; }
    for p in planners.iter().copied().map(Some).chain([None]) { let fits = whole(p); if fits.runs == Runs::Well { return Plan { fits, planner: p, turns: false }; } }
    // Not all at once. ACE-Step can bring each part to the card only for its own turn; it says itself that this is for small cards, and that
    // up to 6 GB do without a planner. A planner needs half its size again for what it remembers.
    let planner = planners.last().copied().filter(|_| dit.bytes + TURNS <= l.room.card / 4 * 3);
    let text = planner.map_or(0, |p| p.bytes / 2 * 3).max(small);
    let mut fits = (l.judge.picture)(l.room, Stages { text, main: dit.bytes, vae: 0, all: dit.bytes + small + planner.map_or(0, |p| p.bytes) }, TURNS);
    // The part that makes the sound has to be there as a whole: ACE-Step can't bring it in pieces.
    if dit.bytes + TURNS > l.room.card { fits = Fits { runs: Runs::No, why: "Its largest component exceeds the available VRAM.".into(), ..fits }; }
    else if fits.runs != Runs::No { fits = Fits { runs: Runs::Slowly, why: "Components are loaded into VRAM one at a time. Generation is slower.".into(), ..fits }; }
    Plan { fits, planner, turns: true }
}
async fn first(site: &Site, names: &[String]) -> Option<Arc<Repo>> { for n in names { if let Ok(r) = site.repo(n).await { return Some(r); } } None }

pub async fn music(site: &Site, rules: &Value, l: &Look) -> (Vec<Value>, Vec<Pick>) {
    let m = rules.get("music").cloned().unwrap_or_default();
    let t = |k: &str| json::text(m.get(k));
    let fam = |why: &str| vec![family("ace-step", t("engine"), "Music uses ACE-Step 1.5 and its official models.", t("doc"), why)];
    let (Some(is_dit), Some(is_planner), Some(skip), Some(which)) = (regex(t("dit")), regex(t("lm")), regex(t("skip")), regex(t("files"))) else { return (fam("The model rules could not be read (gw\\picker-audio.json)."), Vec::new()) };
    let orgs = list(m.get("orgs"));
    let at = |n: &str| orgs.iter().map(|o| format!("{o}/{n}")).collect::<Vec<_>>();
    let main = at(t("main"));
    let (main, lists) = tokio::join!(first(site, &main), all(orgs.iter().map(|o| site.of_maker(o))));
    let Some(main) = main else { return (fam(&why(site, "The main ACE-Step model was not found.")), Vec::new()) };
    let tops: BTreeSet<&str> = main.files.iter().filter_map(|f| f.path.split_once('/')).map(|(d, _)| d).collect();
    let mut have: Vec<Folder> = tops.into_iter().filter_map(|d| folder(d, &main, &format!("{d}/"), &which)).collect();
    // Repos of their own: from the maker's list, or the known names if no list came.
    let mut more: Vec<(String, Vec<String>)> = Vec::new();
    let listed = lists.iter().any(|l| !l.is_empty());
    for (id, _) in lists.into_iter().flatten() {
        let n = id.rsplit('/').next().unwrap_or_default().to_string();
        if !skip.is_match(&n) && (is_dit.is_match(&n) || is_planner.is_match(&n)) && !have.iter().any(|f| f.name == n) && !more.iter().any(|(x, _)| *x == n) { more.push((n, vec![id])); }
    }
    if !listed { more.extend(list(m.get("known")).into_iter().filter(|n| !have.iter().any(|f| f.name == *n)).map(|n| (n.to_string(), at(n)))); }
    have.extend(all(more.iter().map(|(n, at)| { let which = &which; async move { folder(n, &first(site, at).await?, "", which) } })).await.into_iter().flatten());
    let need = list(m.get("shared"));
    let shared: Vec<&Folder> = need.iter().filter_map(|n| have.iter().find(|f| f.name == *n)).collect();
    if shared.len() < need.len() { return (fam(&why(site, "The VAE or text encoder was not found.")), Vec::new()); }
    let mut planners: Vec<&Folder> = have.iter().filter(|f| is_planner.is_match(&f.name)).collect();
    planners.sort_by_key(|f| std::cmp::Reverse(f.bytes));
    let usual = planners.iter().copied().find(|f| f.main);
    let work = (json::number(m.get("gb")).unwrap_or(0.0).max(0.0) * super::GB) as u64;
    let picks: Vec<Pick> = have.iter().filter(|f| is_dit.is_match(&f.name)).map(|dit| {
        let p = plan(l, dit, &shared, &planners, usual, work);
        let mut files: Vec<Piece> = Vec::new(); // the main repo's folders always come: ACE-Step looks for them at its start
        for f in have.iter().filter(|f| f.main).chain([dit]).chain(p.planner).flat_map(|c| &c.files) { if !files.iter().any(|x| x.rel == f.rel) { files.push(f.clone()); } }
        let short = dit.name.get("acestep-v15-".len()..).unwrap_or(&dit.name).to_ascii_lowercase();
        let words = m.get("about").and_then(Value::as_array).into_iter().flatten().find(|a| short.contains(a.get(0).and_then(Value::as_str).unwrap_or("?")));
        let word = |i: usize| words.map_or("", |a| json::text(a.get(i)));
        let planner = p.planner.map_or("", |f| f.name.as_str());
        let mut o = Map::new();
        let mut put = |k: &str, v: Value| { o.insert(k.into(), v); };
        let label = format!("{} {}", t("engine"), if words.is_some() { word(1) } else { &short });
        put("id", format!("music|{}|{planner}", dit.name).into()); put("feature", "music".into()); put("family", "ace-step".into()); put("label", label.as_str().into());
        put("quant", if planner.is_empty() { "with no song planner".to_string() } else { format!("with {} song planner", planner.get("acestep-5Hz-lm-".len()..).unwrap_or(planner)) }.into());
        put("about", word(2).into()); put("dit", dit.name.as_str().into()); put("lm", planner.into()); put("repo", dit.repo.id.as_str().into());
        super::fields(&mut put, &p.fits, l.room, &dit.repo, l.today, dit.repo.gated, Some(false));
        put("official", true.into()); put("parts", json!([]));
        let then = json!({ "do": "sound", "feature": "music", "label": label, "dit": dit.name, "lm": planner, "offload": p.turns });
        Pick { shown: o, name: label, feature: "music".into(), place: site.place, files, then, spare: 5 << 30, left_only: true, languages: Vec::new(), open: Some(false) }
    }).collect();
    let none = if picks.is_empty() { why(site, "No ACE-Step 1.5 model found.") } else { String::new() };
    (fam(&none), picks)
}

pub async fn voice(site: &Site, rules: &Value, l: &Look) -> (Vec<Value>, Vec<Pick>) {
    let v = rules.get("voice").cloned().unwrap_or_default();
    let work = (json::number(v.get("gb")).unwrap_or(0.0).max(0.0) * super::GB) as u64;
    let doc = json::text(v.get("doc"));
    let each = v.get("variants").and_then(Value::as_array).into_iter().flatten();
    let all = all(each.map(|x| async move {
        let t = |k: &str| json::text(x.get(k));
        let (id, label) = (t("id"), t("label"));
        let no = |why: &str| (family(id, label, t("about"), doc, why), None);
        let Some(which) = regex(t("files")) else { return no("The model rules could not be read (gw\\picker-audio.json).") };
        let r = match site.repo(t("repo")).await { Ok(r) => r, Err(f) => return no(&format!("Its model page could not be read. {}", f.say)) };
        let files: Vec<Piece> = r.files.iter().filter(|f| which.is_match(&f.path)).map(|f| piece("", &r, f, "voice", format!("{id}/{}", f.path))).collect();
        if !files.iter().any(|f| { let p = f.path.to_ascii_lowercase(); p.ends_with(".safetensors") || p.ends_with(".pt") }) { return no("No model files found."); }
        let fits = (l.judge.together)(l.room, files.iter().map(|f| f.bytes).sum(), work);
        let languages: Vec<String> = list(x.get("languages")).into_iter().map(str::to_string).collect();
        let mut o = Map::new();
        let mut put = |k: &str, v: Value| { o.insert(k.into(), v); };
        put("id", format!("voice|{id}").into()); put("feature", "voice".into()); put("family", id.into()); put("label", label.into()); put("quant", "".into()); put("about", t("about").into());
        put("variant", id.into()); put("class", t("class").into()); put("languages", languages.iter().map(String::as_str).collect()); put("repo", r.id.as_str().into());
        super::fields(&mut put, &fits, l.room, &r, l.today, r.gated, Some(false));
        put("official", true.into()); put("parts", json!([]));
        let then = json!({ "do": "sound", "feature": "voice", "label": label, "variant": id, "class": t("class"), "language": "" });
        (family(id, label, t("about"), doc, ""), Some(Pick { shown: o, name: label.into(), feature: "voice".into(), place: site.place, files, then, spare: 5 << 30, left_only: true, languages, open: Some(false) }))
    })).await;
    let (f, p): (Vec<_>, Vec<_>) = all.into_iter().unzip();
    (f, p.into_iter().flatten().collect())
}
