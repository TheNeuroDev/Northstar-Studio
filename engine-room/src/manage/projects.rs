//! What Northstar is made of: which version of each is here, and which there are. Going online happens only in `look`, which is called
//! after a press on "Check for updates" or once a day with that switch on. The list of tested versions is desktop\gw\tested-versions.json:
//! the one that came with this Northstar, and the newest one from GitHub, which is kept up by hand.
use super::signed;
use crate::{engines::card::{Card, Vendor}, fetch::net::{Fail, Net}, platform};
use serde_json::{Map, Value, json};
use std::{path::{Path, PathBuf}, time::Duration};

pub const WHY: &str = "Check for updates";
pub const OWN: &str = "TheNeuroDev/Northstar-Studio";
const LIST: &str = "gw/tested-versions.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How { /// Northstar itself (renew.rs).
    Own, /// A program in a folder of its own.
    Program { folder: &'static str, exe: &'static str }, /// Python, put in by tools\update-part.ps1. `dist`: its name on pypi.org, or none: its source comes from GitHub.
    Python { venv: &'static str, dist: &'static str }, /// Only shown.
    Shown }
#[derive(Clone, Copy, Debug)]
pub struct Project { pub key: &'static str, /// What it is for, in the user's words.
    pub name: &'static str, /// Its own name.
    pub by: &'static str, pub repo: &'static str, pub how: How }
/// In the order of the page.
pub const ALL: [Project; 9] = [
    Project { key: "northstar", name: "Northstar", by: "", repo: OWN, how: How::Own },
    Project { key: "llm", name: "Chat", by: "llama.cpp", repo: "ggml-org/llama.cpp", how: How::Program { folder: "llama.cpp", exe: "llama-server" } },
    Project { key: "code", name: "Code", by: "OpenCode", repo: "anomalyco/opencode", how: How::Shown },
    Project { key: "image", name: "Image and video", by: "stable-diffusion.cpp", repo: "leejet/stable-diffusion.cpp", how: How::Program { folder: "sd", exe: "sd-server" } },
    Project { key: "voice", name: "Voice", by: "Chatterbox", repo: "resemble-ai/chatterbox", how: How::Python { venv: "audio/voice/.venv", dist: "chatterbox-tts" } },
    Project { key: "speech", name: "Talk", by: "sherpa-onnx, with Kokoro", repo: "k2-fsa/sherpa-onnx", how: How::Python { venv: "audio/speech/.venv", dist: "sherpa-onnx" } },
    Project { key: "music", name: "Music", by: "ACE-Step", repo: "ace-step/ACE-Step-1.5", how: How::Python { venv: "audio/ace-step/.venv", dist: "" } },
    Project { key: "clip", name: "Clip", by: "autoclip", repo: "artbyjazi/autoclip", how: How::Python { venv: "clip/.venv", dist: "" } },
    Project { key: "cad", name: "3D models", by: "CadQuery", repo: "CadQuery/cadquery", how: How::Python { venv: "cad/.venv", dist: "cadquery" } },
];
pub fn of(key: &str) -> Option<&'static Project> { ALL.iter().find(|p| p.key == key) }

/// A file of a release. GitHub says its checksum itself; one without is not taken.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Part { pub name: String, pub url: String, pub sha: String, pub bytes: u64 }
/// A version that is there to be had.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Offer { pub version: String, pub tested: bool, /// "What's new".
    pub page: String, pub date: String, pub files: Vec<Part>, /// The exact state of its source, where that is what is fetched.
    pub commit: String }
fn t<'a>(v: &'a Value, k: &str) -> &'a str { v.get(k).and_then(Value::as_str).unwrap_or_default() }
fn rows<'a>(v: &'a Value, k: &str) -> impl Iterator<Item = &'a Value> { v.get(k).and_then(Value::as_array).into_iter().flatten() }
impl Offer {
    pub fn bytes(&self) -> u64 { self.files.iter().map(|f| f.bytes).sum() }
    pub fn write(&self) -> Value { json!({ "version": self.version, "tested": self.tested, "page": self.page, "date": self.date, "commit": self.commit, "files": self.files.iter().map(|f| json!({ "name": f.name, "url": f.url, "sha": f.sha, "bytes": f.bytes })).collect::<Vec<_>>() }) }
    pub fn read(v: &Value) -> Offer { Offer { version: t(v, "version").into(), tested: v.get("tested") == Some(&Value::Bool(true)), page: t(v, "page").into(), date: t(v, "date").into(), commit: t(v, "commit").into(), files: rows(v, "files").map(part).collect() } }
}
fn part(v: &Value) -> Part { Part { name: t(v, "name").into(), url: t(v, "url").into(), sha: t(v, "sha").into(), bytes: v.get("bytes").and_then(Value::as_u64).unwrap_or(0) } }

/* ---------------- the list of tested versions ---------------- */
/// `ours`: came with this Northstar. `newest`: from GitHub. A hold in either counts: ours knows what this Northstar's own code needs.
#[derive(Clone, Debug, Default)]
pub struct Tested { pub ours: Value, pub newest: Value }
impl Tested {
    pub fn shipped(root: &Path) -> Value { std::fs::read(root.join(LIST)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    fn versions<'a>(v: &'a Value, key: &str) -> Vec<&'a str> { v.get("projects").and_then(|p| p.get(key)).into_iter().flat_map(|p| rows(p, "tested")).filter_map(Value::as_str).collect() }
    /// Why no other version than the ones this Northstar was made with may be put in.
    pub fn hold(&self, key: &str) -> String { [&self.ours, &self.newest].into_iter().map(|v| v.get("projects").and_then(|p| p.get(key)).map_or("", |p| t(p, "hold"))).find(|h| !h.is_empty()).unwrap_or_default().to_string() }
    /// The tested versions that may be offered.
    pub fn good(&self, key: &str) -> Vec<String> {
        let mut l = Self::versions(&self.ours, key);
        if self.hold(key).is_empty() { l.extend(Self::versions(&self.newest, key)); }
        l.into_iter().map(str::to_string).collect()
    }
}

/* ---------------- which is newer ---------------- */
/// v1.2.3, b12939, master-1117-0d71f96: the kind of number it is, and the number. A version that isn't out yet (1.0.0-dev.1) comes before it.
fn number(v: &str) -> Option<(char, Vec<u64>)> {
    let v = v.trim();
    let (kind, rest) = if let Some(r) = v.strip_prefix("master-") { ('m', r.split('-').next()?) } else if let Some(r) = v.strip_prefix('b') { ('b', r) } else { ('v', v.strip_prefix('v').unwrap_or(v)) };
    let (main, early) = rest.split_once('-').map_or((rest, false), |(a, _)| (a, true));
    let mut n = main.split('.').map(|p| p.parse::<u64>().ok()).collect::<Option<Vec<_>>>()?;
    n.resize(n.len().max(4), 0);
    n.push(u64::from(!early));
    Some((kind, n))
}
/// Is `a` newer than `b`? Two states of a source (no numbers): any other one is.
pub fn newer(a: &str, b: &str) -> bool {
    match (number(a), number(b)) { (Some((k, a)), Some((l, b))) if k == l => a > b, (Some(_), Some(_)) => false, _ => !a.is_empty() && a != b }
}
/// The same for Northstar itself: only when both are numbers.
pub fn later(a: &str, b: &str) -> bool { number(a).is_some() && number(b).is_some() && newer(a, b) }
/// A version becomes a part of a folder's name.
pub fn plain(v: &str) -> bool { !v.is_empty() && v.len() < 64 && !v.starts_with('.') && !v.ends_with('.') && v.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b)) }

/* ---------------- what is here ---------------- */
pub fn folder(root: &Path, card: &Card, folder: &str) -> PathBuf { root.join(format!("{folder}{}", card.vendor.folder())) }
pub fn program(name: &str) -> String { format!("{name}{}", std::env::consts::EXE_SUFFIX) }
/// The file whose date says that this is another version now. None: this part isn't on the computer.
pub fn probe(root: &Path, card: &Card, p: &Project) -> Option<PathBuf> {
    let f = match p.how { How::Own => root.join("web/index.html"), How::Program { folder: d, exe } => folder(root, card, d).join(program(exe)), How::Python { venv, .. } => root.join(venv).join("pyvenv.cfg"), How::Shown => root.join("tools/opencode").join(program("opencode")) };
    if f.is_file() { return Some(f); }
    match p.how { How::Python { venv, .. } => Some(root.join(venv).join(platform::PYTHON)).filter(|f| f.is_file()), _ => None }
}
pub fn stamp(p: &Path) -> String { std::fs::metadata(p).ok().and_then(|m| Some(format!("{}-{}", m.len(), m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis()))).unwrap_or_default() }
/// Runs a program for its answer: its words and whether it went well.
pub async fn ask(exe: &Path, args: &[&str], wait: Duration) -> Result<(bool, String), String> {
    let mut c = tokio::process::Command::new(exe);
    c.args(args).stdin(std::process::Stdio::null()).kill_on_drop(true);
    if let Some(d) = exe.parent() { c.current_dir(d); }
    platform::hide(&mut c);
    let o = tokio::time::timeout(wait, c.output()).await.map_err(|_| format!("no answer within {} s", wait.as_secs()))?.map_err(|e| e.to_string())?;
    Ok((o.status.success(), format!("{}\n{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)).trim().to_string()))
}
fn find(text: &str, what: &str) -> Option<String> { regex_lite::Regex::new(what).ok()?.captures(text)?.get(1).map(|m| m.as_str().to_string()) }
/// A Python package's version stands in the name of a folder beside it.
pub fn dist(venv: &Path, name: &str) -> String {
    let want = format!("{}-", name.replace('-', "_").to_ascii_lowercase());
    let mut at = vec![venv.join("Lib/site-packages")];
    if let Ok(l) = std::fs::read_dir(venv.join("lib")) { at.extend(l.flatten().map(|e| e.path().join("site-packages"))); }
    at.iter().filter_map(|d| std::fs::read_dir(d).ok()).flat_map(Iterator::flatten).find_map(|e| e.file_name().to_string_lossy().to_ascii_lowercase().strip_prefix(&want)?.strip_suffix(".dist-info").map(str::to_string)).unwrap_or_default()
}
/// What it says itself. "": it doesn't say.
pub async fn says(root: &Path, card: &Card, p: &Project) -> String {
    let quick = Duration::from_secs(30);
    match p.how {
        How::Own => format!("v{}", crate::VERSION),
        How::Program { folder: d, exe } => {
            let said = ask(&folder(root, card, d).join(program(exe)), &["--version"], quick).await.map(|r| r.1).unwrap_or_default();
            if p.key == "llm" { find(&said, r"version: (\d+)").filter(|n| n != "0").map(|n| format!("b{n}")) } else { find(&said, r"(master-\d+-[0-9a-f]+)") }.unwrap_or_default()
        }
        How::Shown => ask(&root.join("tools/opencode").join(program("opencode")), &["--version"], quick).await.ok().and_then(|r| find(&r.1, r"(\d+\.\d+\.\d+)")).unwrap_or_default(),
        How::Python { venv, dist: d } if !d.is_empty() => dist(&root.join(venv), d),
        How::Python { .. } if p.key == "clip" => std::fs::read_to_string(root.join("clip/src/NORTHSTAR-COMMIT.txt")).map(|t| t.trim().chars().take(7).collect()).unwrap_or_default(),
        How::Python { .. } => std::fs::read_to_string(root.join("audio/ace-step/pyproject.toml")).ok().and_then(|t| find(&t, r#"(?m)^version\s*=\s*"([^"]+)""#)).map(|v| format!("v{v}")).unwrap_or_default(),
    }
}

/* ---------------- what there is ---------------- */
/// The files that this computer needs of a release, as tools\install-parts.ps1 picks them: the program, then the files it needs beside it.
fn wanted(p: &Project, card: &Card) -> Vec<(&'static str, bool)> {
    let amd = card.vendor == Vendor::Amd;
    match p.key {
        "llm" if amd => vec![(r"^llama-.*-bin-win-vulkan-x64\.zip$", true)],
        "llm" => vec![(r"^llama-.*-bin-win-cuda-?12[\d.]*-x64\.zip$", true), (r"^cudart-llama-bin-win-cuda-?12[\d.]*-x64\.zip$", false)],
        "image" if amd => vec![(r"^sd-.*-bin-win-vulkan-x64\.zip$", true)],
        "image" => vec![(r"^sd-.*-bin-win-cuda-?12[\d.]*-x64\.zip$", true), (r"^cudart-sd-bin-win-cu(da-?)?12[\d.]*-x64\.zip$", false)],
        "northstar" => vec![(r"^release\.json$", true), (r"^release\.json\.sig$", true), (r"^northstar-windows-x64\.exe$", true)], // signed.rs
        _ => Vec::new(),
    }
}
/// None: not one for this computer.
fn release(p: &Project, card: &Card, r: &Value) -> Option<Offer> {
    let yes = |k: &str| r.get(k) == Some(&Value::Bool(true));
    let engine = matches!(p.how, How::Program { .. });
    // A release of Northstar without its signed list is none, or not ready yet. Without a key it is only told that there is one.
    let all = engine || (p.how == How::Own && !signed::keys().is_empty());
    if yes("draft") || (yes("prerelease") && !engine) || !plain(t(r, "tag_name")) { return None; }
    let mut files = Vec::new();
    for (pattern, needed) in wanted(p, card) {
        let re = regex_lite::Regex::new(pattern).ok()?;
        let mut l: Vec<_> = rows(r, "assets").filter(|a| re.is_match(t(a, "name"))).collect();
        l.sort_by_key(|a| t(a, "name").len());
        match l.first() {
            Some(a) => files.push(Part { name: t(a, "name").into(), url: t(a, "browser_download_url").into(), sha: t(a, "digest").strip_prefix("sha256:").filter(|s| s.len() == 64).unwrap_or_default().to_ascii_lowercase(), bytes: a.get("size").and_then(Value::as_u64).unwrap_or(0) }),
            None if needed && all => return None,
            None => {}
        }
    }
    let version = t(r, "tag_name").to_string();
    Some(Offer { page: format!("https://github.com/{}/releases/tag/{version}", p.repo), date: t(r, "published_at").chars().take(10).collect(), version, files, ..Offer::default() })
}
/// GitHub counts the questions of a whole network. Nothing here has a key for more.
pub fn sentence(f: &Fail) -> String {
    if f.say.starts_with("api.github.com") && (f.code == "login" || f.say.contains("too busy")) { return "GitHub has answered too many questions from your network. Try again in an hour.".into(); }
    if f.again { return format!("{} Nothing was changed.", f.say); }
    f.say.clone()
}
const API: &str = "https://api.github.com/repos";
/// What is there of one project, the newest first. Empty: nothing that this computer can use.
async fn there(net: &Net, card: &Card, p: &Project, good: &[String]) -> Result<Vec<Offer>, Fail> {
    if let How::Python { dist, .. } = p.how && !dist.is_empty() {
        let v = net.json(&format!("https://pypi.org/pypi/{dist}/json"), WHY).await?;
        let newest = v.get("info").map_or("", |i| t(i, "version")).to_string();
        let out = |v: &Value| !v.as_array().is_some_and(Vec::is_empty) && !v.as_array().into_iter().flatten().all(|f| f.get("yanked") == Some(&Value::Bool(true)));
        let mut l = vec![newest];
        l.extend(good.iter().filter(|g| v.get("releases").and_then(|r| r.get(g.as_str())).is_some_and(out)).cloned());
        return Ok(l.into_iter().filter(|v| plain(v)).map(|version| Offer { page: format!("https://github.com/{}/releases", p.repo), version, ..Offer::default() }).collect());
    }
    let v = match net.json(&format!("{API}/{}/releases?per_page=30", p.repo), WHY).await { Err(f) if f.code == "gone" => Value::Null, r => r? };
    let mut l: Vec<Offer> = v.as_array().into_iter().flatten().filter_map(|r| release(p, card, r)).collect();
    if matches!(p.how, How::Program { .. }) {
        // The one that was tested can be older than the thirty newest.
        for g in good { if plain(g) && !l.iter().any(|o| o.version == *g) { match net.json(&format!("{API}/{}/releases/tags/{g}", p.repo), WHY).await { Ok(r) => l.extend(release(p, card, &r)), Err(f) if f.code == "gone" => {} Err(f) => return Err(f) } } }
    }
    if p.key == "music" || p.key == "clip" {
        // Clip is told by the state of its source, and so is Music where its makers name no version.
        let at = if p.key == "clip" { l.first().map(|o| o.version.clone()) } else { None };
        if p.key == "clip" || l.is_empty() {
            let c = net.json(&format!("{API}/{}/commits?per_page=1{}", p.repo, at.as_ref().map(|t| format!("&sha={t}")).unwrap_or_default()), WHY).await?;
            let c = c.get(0).cloned().unwrap_or_default();
            let sha: String = t(&c, "sha").into();
            let short = |s: &str| s.chars().take(7).collect::<String>();
            l = if sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit()) { vec![Offer { version: short(&sha), page: format!("https://github.com/{}/commits/{sha}", p.repo), date: c.get("commit").and_then(|c| c.get("committer")).map_or("", |c| t(c, "date")).chars().take(10).collect(), commit: sha, ..Offer::default() }] } else { Vec::new() };
            l.extend(good.iter().filter(|g| g.len() == 40 && l.first().is_none_or(|o| o.commit != **g)).map(|g| Offer { version: short(g), page: format!("https://github.com/{}/commits/{g}", p.repo), commit: g.clone(), ..Offer::default() }).collect::<Vec<_>>());
        }
    }
    Ok(l)
}
/// At most two of them: the newest tested one, and the newest of all if that is another.
fn choose(p: &Project, l: Vec<Offer>, now: &str, good: &[String], hold: bool) -> Vec<Offer> {
    let tested = |o: &Offer| p.how == How::Own || good.iter().any(|g| *g == o.version || (!o.commit.is_empty() && *g == o.commit) || g.trim_start_matches('v') == o.version.trim_start_matches('v'));
    let mut best: Option<Offer> = None;
    let mut first: Option<Offer> = None;
    for mut o in l.into_iter().filter(|o| now.is_empty() || newer(&o.version, now)) {
        o.tested = tested(&o);
        let to = if o.tested { &mut best } else { &mut first };
        if to.as_ref().is_none_or(|b| number(&o.version).is_some() && newer(&o.version, &b.version)) { *to = Some(o); }
    }
    if hold { first = None; }
    if let (Some(b), Some(f)) = (&best, &first) && !newer(&f.version, &b.version) { first = None; }
    best.into_iter().chain(first).collect()
}
/// What was found about one project.
#[derive(Clone, Debug, Default)]
pub struct Found { pub offers: Vec<Offer>, /// The newest that there is, also when it is not offered.
    pub newest: String, pub trouble: String }
impl Found {
    pub fn write(&self) -> Value { json!({ "offers": self.offers.iter().map(Offer::write).collect::<Vec<_>>(), "newest": self.newest, "trouble": self.trouble }) }
    pub fn read(v: &Value) -> Found { Found { offers: rows(v, "offers").map(Offer::read).collect(), newest: t(v, "newest").into(), trouble: t(v, "trouble").into() } }
}
/// Goes online and looks. `here`: the projects that are on this computer, and their versions. The new list, and what was found of each.
pub async fn look(net: &Net, root: &Path, card: &Card, here: &[(&'static Project, String)]) -> (Tested, Map<String, Value>, String) {
    let mut trouble = String::new();
    let list = net.json(&format!("https://raw.githubusercontent.com/{OWN}/main/desktop/{LIST}"), WHY).await;
    if let Err(f) = &list && f.code != "gone" { trouble = sentence(f); }
    let tested = Tested { ours: Tested::shipped(root), newest: list.unwrap_or_default() };
    let (mut all, mut full, mut reached) = (Map::new(), String::new(), false);
    for (p, now) in here {
        let github = !matches!(p.how, How::Python { dist, .. } if !dist.is_empty());
        let good = tested.good(p.key);
        let r = if github && !full.is_empty() { Err(full.clone()) } else { there(net, card, p, &good).await.map_err(|f| { let s = sentence(&f); if f.say.starts_with("api.github.com") && !f.say.contains("HTTP") && f.code != "gone" { full = s.clone(); } s }) }; // it says the same to every further question
        let f = match r {
            Ok(l) => {
                reached = true;
                let newest = l.first().map(|o| o.version.clone()).unwrap_or_default();
                let offers = if p.how == How::Shown || (p.how == How::Own && signed::keys().is_empty()) { Vec::new() } else { choose(p, l, now, &good, !tested.hold(p.key).is_empty()) };
                Found { offers, newest, trouble: String::new() }
            }
            Err(e) => { if trouble.is_empty() { trouble.clone_from(&e); } Found { trouble: e, ..Found::default() } }
        };
        all.insert(p.key.into(), f.write());
    }
    (tested, all, if reached { full } else { trouble })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]
    use super::*;
    #[test]
    fn which_is_newer() {
        for (a, b, is) in [("b12940", "b12939", true), ("b12939", "b12939", false), ("b9999", "b12939", false), ("v1.0.0", "v1.0.0-dev.1", true), ("v1.0.0", "v1.0.0", false), ("v1.10.0", "v1.9.3", true), ("2.8", "2.8.0", false), ("0.1.7", "v0.1.6", true),
            ("master-1118-abc", "master-1117-0d71f96", true), ("master-1100-abc", "master-1117-0d71f96", false), ("v1.2.0", "b12939", false), ("5d0eac3", "5d0eac3", false), ("aaaaaaa", "5d0eac3", true), ("", "5d0eac3", false)] { assert_eq!(newer(a, b), is, "{a} after {b}"); }
        for (v, is) in [("b12939", true), ("v1.0.0-dev.1", true), ("../x", false), ("a/b", false), ("", false), (".hidden", false), ("a b", false), ("x.", false)] { assert_eq!(plain(v), is, "{v}"); }
    }
    fn offers(l: &[&str]) -> Vec<Offer> { l.iter().map(|v| Offer { version: (*v).into(), ..Offer::default() }).collect() }
    fn chosen(key: &str, l: &[&str], now: &str, good: &[&str], hold: bool) -> Vec<(String, bool)> { choose(of(key).unwrap(), offers(l), now, &good.iter().map(|g| (*g).to_string()).collect::<Vec<_>>(), hold).into_iter().map(|o| (o.version, o.tested)).collect() }
    fn is(l: &[(&str, bool)]) -> Vec<(String, bool)> { l.iter().map(|(v, t)| ((*v).to_string(), *t)).collect() }
    #[test]
    fn the_tested_one_comes_first_and_the_newest_beside_it() {
        assert_eq!(chosen("llm", &["b30", "b29", "b20"], "b10", &["b20", "b15"], false), is(&[("b20", true), ("b30", false)]));
        assert_eq!(chosen("llm", &["b30", "b29"], "b10", &["b30"], false), is(&[("b30", true)]));
        assert_eq!(chosen("llm", &["b30"], "b25", &["b20"], false), is(&[("b30", false)]), "never back to an older one because that was tested");
        assert_eq!(chosen("llm", &["b30"], "b30", &[], false), is(&[]));
        assert_eq!(chosen("llm", &["b30"], "", &[], false), is(&[("b30", false)]), "a version that nobody knows");
        assert_eq!(chosen("image", &["master-1200-aa", "master-1117-bb"], "master-1117-bb", &["master-1117-bb"], true), is(&[]), "held back");
        assert_eq!(chosen("image", &["master-1200-aa", "master-1117-bb"], "master-1000-cc", &["master-1117-bb"], true), is(&[("master-1117-bb", true)]));
        assert_eq!(chosen("northstar", &["v1.0.1"], "v1.0.0", &[], false), is(&[("v1.0.1", true)]));
        assert_eq!(chosen("cad", &["2.9.0"], "2.8.0", &["2.8.0"], false), is(&[("2.9.0", false)]));
    }
    #[test]
    fn a_hold_of_this_northstar_counts_whatever_the_new_list_says() {
        let l = |h: Value, v: &str| json!({ "projects": { "image": { "tested": [v], "hold": h } } });
        let t = Tested { ours: l(json!("needs it"), "m1"), newest: l(Value::Null, "m2") };
        assert_eq!((t.hold("image"), t.good("image")), ("needs it".to_string(), vec!["m1".to_string()]), "a version that a newer Northstar was tested with is not for this one");
        let t = Tested { ours: l(Value::Null, "m1"), newest: l(Value::Null, "m2") };
        assert_eq!((t.hold("image").as_str(), t.good("image").len()), ("", 2));
    }
    #[test]
    fn the_list_that_comes_with_northstar_can_be_read() {
        let v = Tested::shipped(Path::new("../desktop"));
        for p in &ALL { if p.key != "northstar" { assert!(v.get("projects").and_then(|l| l.get(p.key)).is_some(), "{} is missing in desktop/{LIST}", p.key); } }
        for g in Tested::versions(&v, "llm").into_iter().chain(Tested::versions(&v, "image")) { assert!(plain(g) && number(g).is_some(), "{g}"); }
    }
    #[test]
    fn the_right_files_of_a_release() {
        let a = |n: &str| json!({ "name": n, "browser_download_url": format!("https://github.com/x/{n}"), "size": 5, "digest": format!("sha256:{}", "a".repeat(64)) });
        let r = json!({ "tag_name": "b12939", "published_at": "2026-12-01T10:00:00Z", "assets": [a("llama-b12939-bin-win-cuda-13.1-x64.zip"), a("llama-b12939-bin-win-cuda-12.4-x64.zip"), a("cudart-llama-bin-win-cuda-12.4-x64.zip"), a("llama-b12939-bin-win-vulkan-x64.zip"), a("llama-b12939-bin-macos-arm64.zip")] });
        let card = |v| Card { vendor: v, name: String::new(), memory: 0, uuid: String::new(), more: false };
        let names = |v| release(of("llm").unwrap(), &card(v), &r).unwrap().files.into_iter().map(|f| f.name).collect::<Vec<_>>();
        assert_eq!(names(Vendor::Nvidia), ["llama-b12939-bin-win-cuda-12.4-x64.zip", "cudart-llama-bin-win-cuda-12.4-x64.zip"]);
        assert_eq!(names(Vendor::Amd), ["llama-b12939-bin-win-vulkan-x64.zip"]);
        assert_eq!(release(of("llm").unwrap(), &card(Vendor::Nvidia), &json!({ "tag_name": "v1.2.0", "assets": [] })), None, "a release without a build for Windows");
        let own = |more: Value, l: &[&str]| { let mut r = json!({ "tag_name": "v1.0.1", "assets": l.iter().map(|n| a(n)).collect::<Vec<_>>() }); r.as_object_mut().unwrap().extend(more.as_object().unwrap().clone()); release(of("northstar").unwrap(), &card(Vendor::Nvidia), &r).map(|o| o.files.len()) };
        let three = ["northstar-windows-x64.exe", "release.json", "release.json.sig"];
        assert_eq!((own(json!({}), &three), own(json!({ "draft": true }), &three), own(json!({ "prerelease": true }), &three)), (Some(3), None, None));
    }
}
