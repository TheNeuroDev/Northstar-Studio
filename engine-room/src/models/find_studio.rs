//! Which picture, editing, upscale and video models the sites have for the engine that runs here (stable-diffusion.cpp), with the files
//! that each needs, chosen for this computer. The rules are in gw\picker-families.json.
use super::{Judge, Pick, Piece, open::Open, regex, site::{File, Place, Repo, Site, all, is_repo, plain, sha}};
use crate::{data::json, models::fit::{Room, Runs, Stages}};
use regex_lite::Regex;
use serde_json::{Map, Value, json};
use std::{collections::HashSet, sync::{Arc, LazyLock}};

const MOST_REPOS: usize = 8;
/// Little-used uploads are only looked at when a person names one.
const USED: u64 = 100;

/// `files`, and `not`: what the first pattern may not say itself (both programs that read the rules must understand them).
struct Which { yes: Regex, no: Option<Regex> }
impl Which {
    fn new(v: &Value) -> Option<Which> { Some(Which { yes: regex(json::text(v.get("files")))?, no: regex(json::text(v.get("not"))) }) }
    fn has(&self, path: &str) -> bool { self.yes.is_match(path) && !self.no.as_ref().is_some_and(|n| n.is_match(path)) }
}
/// Files that lie beside a model but are none: add-ons (LoRA, ControlNet) and text encoders. Qwen is a text encoder, Qwen-Image is not.
fn beside(repo: &str, path: &str) -> bool {
    let t = format!("{repo}/{path}").to_ascii_lowercase();
    let letter = |c: Option<char>| c.is_some_and(|c| c.is_ascii_lowercase());
    let lora = t.match_indices("lora").any(|(i, _)| !letter(t.get(..i).and_then(|s| s.chars().next_back())) && !letter(t.get(i + 4..).and_then(|s| s.chars().next())));
    let qwen = t.match_indices("qwen").any(|(i, _)| !t.get(i + 4..).unwrap_or_default().trim_start_matches(['-', '_', ' ']).starts_with("image"));
    let word = |w: &str| t.split('/').any(|p| p.strip_prefix(w).is_some_and(|r| !r.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')));
    lora || qwen || ["controlnet", "control-net", "textencoder", "text-encoder", "text_encoder", "text encoder", "t5xxl"].iter().any(|w| t.contains(w)) || word("vae") || word("ae")
}
static MANY: LazyLock<Option<Regex>> = LazyLock::new(|| regex(r"-\d{5}-of-\d{5}"));
static QUANT: LazyLock<Option<Regex>> = LazyLock::new(|| regex(r"(I?Q\d(_[0-9KMSLXO]+)*|BF16|F16|F32|FP16|FP8[_A-Z0-9]*)\.\w+$"));
static NC: LazyLock<Option<Regex>> = LazyLock::new(|| regex(r"\bnc\b|non-?commercial|flux-1-dev|research"));
fn piece_of_many(path: &str) -> bool { MANY.as_ref().is_some_and(|r| r.is_match(path)) }
/// "Q4_K_M", "FP16": how far a file was made smaller, from its name.
pub fn quant(path: &str) -> String { QUANT.as_ref().and_then(|r| r.captures(path)?.get(1).map(|m| m.as_str().to_ascii_uppercase())).unwrap_or_default() }
pub fn noncommercial(license: &str) -> bool { NC.as_ref().is_some_and(|r| r.is_match(license)) }
pub fn is_new(r: &Repo, today: i64) -> bool { r.made.is_some_and(|d| d > today - 30) }

/// Where a file goes: "owner--repo--file". Two repos can have files of the same name (ae.safetensors); one repo's file, asked for by two
/// models, stays one.
pub fn local_name(repo: &str, path: &str) -> String {
    let n = format!("{}--{}", repo.replace('/', "--"), path.rsplit('/').next().unwrap_or_default());
    n.chars().filter(|c| !"<>:\"|?*".contains(*c) && !c.is_control()).collect::<String>().trim_matches([' ', '.']).to_string()
}
/// One of the other files that a recipe needs: which there are, the biggest first.
struct Part { slot: String, folder: String, from: Vec<(Arc<Repo>, File)> }
fn piece(slot: &str, folder: &str, r: &Repo, f: &File) -> Piece { Piece { slot: slot.into(), repo: r.id.clone(), rev: r.rev.clone(), path: f.path.clone(), bytes: f.bytes, sha: f.sha.clone(), kind: "image", rel: format!("{folder}/{}", local_name(&r.id, &f.path)) } }

pub struct Look<'a> { pub feature: &'a str, pub room: Room, pub judge: Judge, pub today: i64, /// "Use my own": this family, this repo.
    pub only: Option<(&'a str, &'a str)> }
/// Every family of this feature, side by side: what it is, and its models.
pub async fn look(site: &Site, rules: &Value, l: &Look<'_>) -> (Vec<Value>, Vec<Pick>) {
    let open = Open::new(rules);
    let mine = rules.get("families").and_then(Value::as_array).into_iter().flatten().filter(|f| json::text(f.get("feature")) == l.feature && l.only.is_none_or(|(id, _)| json::text(f.get("id")) == id));
    let (mut out, mut picks) = (Vec::new(), Vec::new());
    for (f, p) in all(mine.map(|f| family(site, f, l, &open))).await { out.push(f); picks.extend(p); }
    (out, picks)
}
pub fn about(f: &Value, why: Option<&str>) -> Value { json!({ "id": f.get("id"), "label": f.get("label"), "about": f.get("about"), "doc": f.get("doc"), "ok": why.is_none(), "why": why.unwrap_or_default() }) }
/// The files that their makers put on a GitHub release, in the order of the rules: size, checksum and license are written down there.
fn releases(main: &Value) -> Vec<(Arc<Repo>, Value)> {
    main.get("releases").and_then(Value::as_array).into_iter().flatten().filter_map(|x| {
        let t = |k: &str| json::text(x.get(k)).to_string();
        let f = File { path: t("file"), bytes: json::number(x.get("bytes")).filter(|b| *b > 0.0)? as u64, sha: sha(x.get("sha256")) };
        (is_repo(&t("repo")) && plain(&f.path) && !t("tag").is_empty() && !f.sha.is_empty()).then(|| (Arc::new(Repo { id: t("repo"), rev: t("tag"), files: vec![f], license: t("license"), updated: "".into(), ..Repo::default() }), x.clone()))
    }).collect()
}
/// Those files as picks: there also when no model site answers.
pub fn made(rules: &Value, l: &Look) -> (Vec<Value>, Vec<Pick>) {
    let open = Open::new(rules);
    rules.get("families").and_then(Value::as_array).into_iter().flatten().filter(|f| json::text(f.get("feature")) == l.feature).map(|f| { let p = own(f, l, &open); (about(f, p.is_empty().then_some("")), p) }).fold((Vec::new(), Vec::new()), |mut all, (f, p)| { all.0.push(f); all.1.extend(p); all })
}
fn own(fam: &Value, l: &Look, open: &Open) -> Vec<Pick> {
    let Some(main) = fam.get("main").filter(|_| l.only.is_none()) else { return Vec::new() };
    releases(main).iter().filter_map(|(r, x)| {
        // One may need less memory than its family, and says itself what it is for.
        let mut fam = fam.clone();
        if let (Some(f), Some(g)) = (fam.as_object_mut(), x.get("gb")) { f.insert("gb".into(), g.clone()); }
        let mut p = one(Place::GitHub, &fam, main, &[], r, r.files.first()?, true, l, open)?;
        p.shown.insert("about".into(), x.get("about").cloned().unwrap_or_default());
        Some(p)
    }).collect()
}
/// Nothing was found: because the site didn't answer, or because there is nothing.
fn nothing(site: &Site, else_: &str) -> String { site.trouble().map_or_else(|| else_.into(), |t| format!("{} Search again.", t.say)) }

async fn family(site: &Site, fam: &Value, l: &Look<'_>, open: &Open) -> (Value, Vec<Pick>) {
    let no = |why: String| (about(fam, Some(&why)), Vec::new());
    let list = |v: Option<&Value>| v.and_then(Value::as_array).cloned().unwrap_or_default();
    let main = fam.get("main").cloned().unwrap_or_default();
    let Some(which) = Which::new(&main) else { return no("The model rules could not be read (gw\\picker-families.json).".into()) };
    let (parts, repos) = tokio::join!(all(list(fam.get("parts")).into_iter().map(|p| part(site, p))), async { all(candidates(site, &main, l).await.into_iter().map(|(r, official)| { let main = &main; async move { (licensed(site, main, r).await, official) } })).await });
    let mut have = Vec::new();
    for p in parts { match p { Ok(p) => have.push(p), Err(slot) => return no(nothing(site, &format!("The {slot} file was not found."))) } }
    let mut picks = own(fam, l, open);
    // A copy of a maker's own file elsewhere isn't offered a second time.
    let twice: HashSet<String> = picks.iter().flat_map(|p| p.files.iter().map(|f| f.sha.clone())).collect();
    for (r, official) in repos {
        for f in r.files.iter().filter(|f| which.has(&f.path) && !piece_of_many(&f.path) && !beside(&r.id, &f.path) && !twice.contains(&f.sha)) { picks.extend(one(site.place, fam, &main, &have, &r, f, official, l, open)); }
    }
    if picks.is_empty() { return no(nothing(site, "No file compatible with this engine.")); }
    (about(fam, None), picks)
}
/// A repack can't change the license of what is in it: its original's counts where that is known, and one that states none has it too.
/// What is made from a non-commercial model is non-commercial, whatever its page says. One that doesn't say what it was made from is taken
/// for one of its family's own model.
async fn licensed(site: &Site, main: &Value, r: Arc<Repo>) -> Arc<Repo> {
    const OF: &str = "base_model:quantized:";
    let says = r.tags.iter().find_map(|t| t.strip_prefix(OF));
    let Some(from) = says.or_else(|| main.get("search")?.as_array()?.iter().filter_map(Value::as_str).find_map(|s| s.strip_prefix(OF))).filter(|f| *f != r.id) else { return r };
    let theirs = site.license(from).await;
    if theirs.is_empty() { return r; }
    let mut own = Repo::clone(&r);
    own.tied = noncommercial(&theirs);
    if says.is_some() || own.license.is_empty() { own.license = theirs; }
    Arc::new(own)
}
/// The first repo that has the file, and with it any smaller ones ("smaller": other repos, for a small card).
async fn part(site: &Site, p: Value) -> Result<Part, String> {
    let slot = json::text(p.get("slot")).to_string();
    let mut from = Vec::new();
    for at in [Some(&p), p.get("smaller")].into_iter().flatten() {
        let Some(which) = Which::new(at) else { continue };
        for r in at.get("repos").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
            let Ok(r) = site.repo(r).await else { continue };
            let n = from.len();
            from.extend(r.files.iter().filter(|f| which.has(&f.path)).map(|f| (r.clone(), f.clone())));
            if from.len() > n { break; }
        }
    }
    if from.is_empty() { return Err(slot); }
    from.sort_by_key(|(_, f)| std::cmp::Reverse(f.bytes));
    Ok(Part { slot, folder: json::text(p.get("folder")).into(), from })
}
/// Repos to look in: named ones as written, tags ("a:b") searched, the most used first, then the ones that many look at now.
async fn candidates(site: &Site, main: &Value, l: &Look<'_>) -> Vec<(Arc<Repo>, bool)> {
    let mut names: Vec<(String, bool)> = Vec::new();
    if let Some((_, r)) = l.only { names.push((r.into(), true)); } else {
        let asks: Vec<&str> = main.get("search").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
        let found = all(asks.iter().map(|s| async move { if s.contains(':') { let (a, b) = tokio::join!(site.search(s, "downloads"), site.search(s, "trendingScore")); [a, b].concat() } else { Vec::new() } })).await;
        let mut seen = HashSet::new();
        for (s, hits) in asks.iter().zip(found) {
            if !s.contains(':') { if seen.insert(s.to_string()) { names.push((s.to_string(), true)); } continue; }
            names.extend(hits.into_iter().filter(|(id, used)| *used >= USED && seen.insert(id.clone())).map(|(id, _)| (id, false)));
        }
    }
    names.truncate(MOST_REPOS);
    all(names.iter().map(|(n, own)| async move { site.repo(n).await.ok().map(|r| (r, *own)) })).await.into_iter().flatten().collect()
}

#[allow(clippy::too_many_arguments)]
fn one(place: Place, fam: &Value, main: &Value, parts: &[Part], r: &Arc<Repo>, f: &File, official: bool, l: &Look, open: &Open) -> Option<Pick> {
    let t = |k: &str| json::text(fam.get(k));
    let work = (json::number(fam.get("gb")).unwrap_or(0.0).max(0.0) * super::GB) as u64;
    let (slot, folder) = (json::text(main.get("slot")), json::text(main.get("folder")));
    let mut s = Stages { main: f.bytes, all: f.bytes, ..Stages::default() };
    let mut files = vec![piece(slot, folder, r, f)];
    // Wan 2.2 A14B: its second half is the same name with other words in it. The two take turns, so only the bigger one counts on the card.
    if let Some(pair) = main.get("pair") {
        let twin = pair.get("swap").and_then(Value::as_array).into_iter().flatten().find_map(|w| { let p = f.path.replace(w.get(0)?.as_str().filter(|a| !a.is_empty())?, w.get(1)?.as_str()?); (p != f.path).then(|| r.files.iter().find(|x| x.path == p)).flatten() })?;
        files.push(piece(json::text(pair.get("slot")), folder, r, twin));
        s.all += twin.bytes;
        s.main = s.main.max(twin.bytes);
    }
    // Each other file: the biggest one with which it still runs well, else the smallest. What reads the prompt may take half of the card at
    // most: a bigger one is not worth the wait each time it is brought in.
    let mut gated = r.gated;
    for p in parts {
        let with = |f: &File| { let mut s = s; s.all += f.bytes; if p.slot == "vae" { s.vae += f.bytes } else { s.text += f.bytes } s };
        let good = |f: &File| { let w = with(f); w.text <= l.room.card / 2 && (l.judge.picture)(l.room, w, work).runs == Runs::Well };
        let (from, f) = p.from.iter().find(|(_, f)| good(f)).or(p.from.last())?;
        s = with(f);
        gated |= from.gated;
        files.push(piece(&p.slot, &p.folder, from, f));
    }
    let fits = (l.judge.picture)(l.room, s, work);
    let q = quant(&f.path);
    let label = if fam.get("label_file") == Some(&Value::Bool(true)) { f.name().rsplit_once('.').map_or(f.name(), |(a, _)| a) } else { t("label") };
    let free = if fam.get("open") == Some(&Value::Bool(true)) { Some(true) } else { let names = [r.id.as_str(), f.path.as_str()].into_iter().chain(r.tags.iter().map(String::as_str)); open.of(names).or(official.then_some(false).filter(|_| l.only.is_none())) };
    let first = files.first()?;
    let mut o = Map::new();
    let mut put = |k: &str, v: Value| { o.insert(k.into(), v); };
    put("id", format!("{}|{}|{}", t("id"), r.id, f.path).into());
    put("feature", l.feature.into()); put("family", t("id").into()); put("label", label.into()); put("recipe", t("recipe").into()); put("video", fam.get("video").cloned().unwrap_or_default());
    put("repo", r.id.as_str().into()); put("file", f.path.as_str().into()); put("slot", slot.into()); put("folder", folder.into()); put("quant", q.as_str().into());
    super::fields(&mut put, &fits, l.room, r, l.today, gated, free);
    put("official", official.into()); put("steps", fam.get("steps").cloned().unwrap_or_else(|| json!([])));
    put("parts", files.iter().skip(1).map(|p| json!({ "slot": p.slot, "repo": p.repo, "file": p.path, "bytes": p.bytes })).collect());
    let name = if q.is_empty() { label.to_string() } else { format!("{label} {q}") };
    let models: Map<String, Value> = files.iter().map(|p| (p.slot.clone(), p.rel.as_str().into())).collect();
    let then = if l.feature == "upscale" { json!({ "do": "upscale", "label": name, "name": first.rel.rsplit('/').next().and_then(|n| n.rsplit_once('.')).map_or("", |(a, _)| a) }) }
        else { json!({ "do": "picture", "feature": l.feature, "key": if l.feature == "video" { "video".to_string() } else { key(&name) }, "label": name, "recipe": t("recipe"), "models": models, "steps": if l.feature == "video" { json!([]) } else { fam.get("steps").cloned().unwrap_or_else(|| json!([])) }, "cfg": fam.get("cfg"), "video": if l.feature == "video" { fam.get("video").cloned().unwrap_or_default() } else { Value::Null } }) };
    Some(Pick { shown: o, name, feature: l.feature.into(), place, files, then, spare: 5 << 30, left_only: false, languages: Vec::new(), open: free })
}
/// A name for models.json from what people read: "Z-Image Turbo Q4_K_M" is "z-image-turbo-q4-k-m". Whether it is free is looked at when the
/// model is set up (setup.rs).
pub fn key(label: &str) -> String {
    let k = label.to_ascii_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    match k.as_str() { "" => "image".into(), "edit" | "video" => format!("{k}-model"), _ => k }
}
