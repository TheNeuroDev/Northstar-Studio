//! What may leave this computer in a text: for a bug report that everyone can read (logs.rs), and for somebody you let in who isn't the
//! owner (`bare`, mod.rs). Folders, files, projects, names, addresses and keys go out, each as a whole and before any single word of it,
//! also where they are written with %20 and %5C. What is in doubt goes too: a report with a word too few is still one.
//! The page has the same rule for what the computer doesn't see (desktop\web\frame-say.js, `clean`), and tests\clean_cases.json holds the
//! two together.
use crate::platform;
use serde_json::Value;
use std::path::Path;

const FILE: &str = "<a file>";
const NAME: &str = "<a name>";
/// Folders of other systems' disks, with a name below them. Windows' own begin with a letter or with \\.
const TOPS: [&str; 15] = ["users", "home", "root", "mnt", "media", "var", "tmp", "private", "opt", "srv", "volumes", "applications", "library", "usr", "etc"];
/// Below Northstar's folder, these hold nothing that a person named. Of anything else there only the first step is said.
const PLAIN: [&str; 14] = ["gw", "web", "tools", "logs", "install", "manage", "config", "secrets", "llama.cpp", "llama.cpp-vulkan", "sd", "sd-vulkan", "gateway.ps1", "mode.ps1"];
const STEPS: [&str; 10] = ["models", "image-models", "audio", "clip", "cad", "agent", "archive", "before", "search", "data"];
/// Northstar's own files, as its programs name them without a folder.
const OWN: [&str; 27] = ["llama.cpp", "stable-diffusion.cpp", "node.js", "northstar.json", "paths.json", "models.json", "chat-model.json", "code-model.json", "code-settings.json", "notify.json", "electricity.json", "engine-room.json", "music.json", "voice.json", "memory.json", "gallery.jsonl", "updates.json", "versions.json", "storage.json", "safe.json", "push.json", "llm-state.json", "files.json", "opencode.json", "gateway.ps1", "mode.ps1", "llm-config.ps1"];
const ENDS: &str = "png|jpe?g|webp|gif|bmp|svg|heic|tiff?|mp3|mp4|m4a|m4v|mov|mkv|webm|avi|wav|flac|ogg|opus|srt|vtt|gguf|safetensors|ckpt|pth?|onnx|bin|txt|md|docx?|xlsx?|pptx?|odt|rtf|pdf|csv|tsv|jsonl?|ya?ml|toml|xml|html?|css|m?js|tsx?|jsx|py|ipynb|rs|go|java|cpp|cs|rb|php|sh|ps1|bat|cmd|zip|rar|7z|tar|gz|step|stp|stl|3mf|glb|obj|northstar|part|upload|bak|db|log|ini|cfg|env|pem|key";
/// A name of several words ends, to the left, at one of these.
const BEFORE: [&str; 38] = ["upload", "file", "files", "remove", "removed", "delete", "deleted", "rename", "renamed", "read", "write", "written", "open", "save", "saved", "load", "loaded", "model", "picture", "image", "clip", "song", "video", "voice", "chat", "export", "missing", "name", "could", "not", "can't", "cannot", "failed", "was", "edited", "->", "said", "config"];
/// A path without an ending of its own ends before one of these.
const AFTER: [&str; 16] = [" links ", " could ", " couldn't ", " can't ", " cannot ", " failed", " because ", " doesn't ", " does not ", " didn't ", " did not ", " stays", " goes ", " was ", " is ", " -> "];
/// What says that a name follows, and the words that are none.
const CALLED: [&str; 12] = ["project", "projects", "computer", "host", "device", "folder", "account", "user", "named", "called", "profile", "skill"];
const NONE: [&str; 66] = ["is", "was", "were", "are", "be", "has", "had", "have", "did", "does", "doesn't", "didn't", "can", "can't", "cannot", "could", "couldn't", "will", "would", "isn't", "wasn't", "that", "which", "who", "with", "without", "of", "to", "in", "on", "at", "for", "from", "by", "and", "or", "not", "no", "name", "names", "rename", "renamed", "created", "failed", "settings", "list", "already", "still", "lost", "memory", "driver", "id", "account", "folder", "folders", "file", "files", "needs", "behind", "as", "it", "its", "took", "saved", "load", "loaded"];
/// What a library calls its own parts by, in quotes.
const PARTS: [&str; 9] = ["calling", "method", "property", "type", "cmdlet", "parameter", "argument", "module", "attribute"];

fn re(r: &str) -> Option<regex_lite::Regex> { regex_lite::Regex::new(r).ok() }
fn swap(t: &str, r: &str, to: &str) -> String { re(r).map_or_else(|| t.into(), |r| r.replace_all(t, to).into_owned()) }
fn is_end(c: char) -> bool { matches!(c, '\\' | '/') }
/// Alike, however it is written: small letters, one kind of stroke, each once (Windows writes a path with one \ or two, or with /).
fn same(p: &str) -> String { let mut o = String::new(); for c in p.to_lowercase().chars() { let c = if c == '\\' { '/' } else { c }; if c != '/' || !o.ends_with('/') || o.len() < 2 { o.push(c); } } o.trim_end_matches('/').into() }

/* ---- a path, as a whole ---- */
/// Does a path begin here? `b`: what stands before it.
fn begins(t: &str, b: Option<char>, tops: &[String]) -> bool {
    let mut c = t.chars();
    let (x, y, z) = (c.next().unwrap_or(' '), c.next().unwrap_or(' '), c.next().unwrap_or(' '));
    if x.is_ascii_alphabetic() && y == ':' && is_end(z) { return !b.is_some_and(char::is_alphanumeric); }
    if x == '\\' && y == '\\' && (z.is_alphanumeric() || z == '?') { return !b.is_some_and(|b| b.is_alphanumeric() || b == ':' || b == '\\'); }
    // ~/x and %USERPROFILE%\x
    if !b.is_some_and(char::is_alphanumeric) && ((x == '~' && is_end(y)) || (x == '%' && t.get(1..).and_then(|t| t.split_once('%')).is_some_and(|(n, r)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_alphabetic()) && r.starts_with(is_end)))) { return true; }
    if t.get(..7).is_some_and(|f| f.eq_ignore_ascii_case("file://")) { return true; }
    if x != '/' || b.is_some_and(|b| b.is_alphanumeric() || b == '/' || b == '>' || b == '.') { return false; }
    let first = t.get(1..).unwrap_or_default().split(|c: char| is_end(c) || c.is_whitespace() || "\"'`:,;)".contains(c)).next().unwrap_or_default().to_lowercase();
    TOPS.contains(&first.as_str()) || tops.iter().any(|r| r.starts_with('/') && same(t).starts_with(r.as_str()))
}
/// So much of `t` belongs to the path that it begins with. `quote`: the one it stands in.
fn reach(t: &str, quote: Option<char>) -> usize {
    let all: Vec<(usize, char)> = t.char_indices().collect();
    let at = |i: usize| all.get(i).map(|c| c.1);
    let shuts = |i: usize, q: char| at(i) == Some(q) && !at(i + 1).is_some_and(char::is_alphanumeric);
    let stop = (0..all.len()).find(|&i| match quote { Some(q) => shuts(i, q), None => matches!(at(i), Some('"' | '`' | '<' | '>' | '|' | '\n')) || (at(i) == Some('\'') && !at(i + 1).is_some_and(char::is_alphanumeric)) }).and_then(|i| all.get(i)).map_or(t.len(), |c| c.0);
    if quote.is_some() && stop < t.len() { return stop; }
    let whole = t.get(..stop).unwrap_or_default();
    // All up to the last stroke, however many words that are. Then the last step: up to its ending, or to what the sentence says of it.
    let last = whole.rfind(is_end).map_or(0, |i| i + 1);
    let step = whole.get(last..).unwrap_or_default();
    let mark = step.char_indices().find(|(i, c)| matches!(c, ':' | ';' | ',' | ')' | ']') && step.get(i + c.len_utf8()..).is_none_or(|r| r.is_empty() || r.starts_with([' ', ':'])) ).map_or(step.len(), |m| m.0);
    let step = step.get(..mark).unwrap_or_default();
    let ending = re(r"\.[A-Za-z][A-Za-z0-9]{0,7}\b").and_then(|r| r.find_iter(step).last().map(|m| m.end()));
    last + ending.unwrap_or_else(|| { let low = format!("{} ", step.to_ascii_lowercase()); AFTER.iter().filter_map(|a| low.find(a)).min().unwrap_or(step.trim_end().len()) })
}
/// `tops`: Northstar's own folder first, then others that are known here, each as `same` writes it.
fn paths(t: &str, tops: &[String]) -> String {
    let (mut out, mut i, mut b) = (String::new(), 0, None);
    while let Some(rest) = t.get(i..).filter(|r| !r.is_empty()) {
        if begins(rest, b, tops) {
            let own = tops.first().map_or("", String::as_str);
            // One of Northstar's own, where nothing has a space in its name, or as far as it goes.
            let word = rest.find(|c: char| c.is_whitespace() || "\"'`<>|,;)".contains(c)).map_or(rest, |i| &rest[..i]).trim_end_matches([':', '.']);
            let n = if label(word, own).contains('<') && !label(word, own).contains(FILE) { word.len() } else { reach(rest, b.filter(|b| "\"'`".contains(*b))).max(1) };
            out.push_str(&label(rest.get(..n).unwrap_or_default(), own));
            i += n;
            b = Some('>');
            continue;
        }
        let Some(c) = rest.chars().next() else { break };
        out.push(c);
        i += c.len_utf8();
        b = Some(c);
    }
    out
}
fn label(path: &str, own: &str) -> String {
    let p = same(path);
    let Some(rel) = Some(own).filter(|o| !o.is_empty()).and_then(|o| p.strip_prefix(o)).filter(|r| r.is_empty() || r.starts_with('/')) else { return FILE.into() };
    let rel = rel.trim_start_matches('/');
    let first = rel.split('/').next().unwrap_or_default();
    let s = if path.contains('\\') { "\\" } else { "/" };
    let plain = PLAIN.contains(&first) && !rel.starts_with("config/skills") && rel.bytes().all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b));
    if rel.is_empty() { "<Northstar>".into() } else if plain { format!("<Northstar>{s}{}", rel.replace('/', s)) } else if STEPS.contains(&first) { if rel == first { format!("<Northstar>{s}{first}") } else { format!("<Northstar>{s}{first}{s}{FILE}") } } else { format!("<Northstar>{s}{FILE}") }
}

/* ---- the rest ---- */
/// `%5C` and `%2520`. What stands behind the "?" of an address is left out: it is what somebody asked for.
fn percent(t: &str) -> String {
    let t = swap(t, r#"(^|[\s"'(=])(/[^\s"'?]*)\?[^\s"']*?([:,.;)]*)([\s"']|$)"#, "$1$2$3$4");
    let t = swap(&t, r#"(/gw/(?:file|thumb|code/raw)/)[^\s"']*[^\s"':,.;)]"#, &format!("${{1}}{FILE}"));
    let Some(r) = re(r#"[^\s"'<>()]*%[0-9A-Fa-f]{2}[^\s"'<>()]*"#) else { return t };
    r.replace_all(&t, |c: &regex_lite::Captures| {
        let w = c.get(0).map_or("", |m| m.as_str());
        let (w, end) = w.split_at(w.trim_end_matches([':', ',', '.', ';']).len());
        if w.starts_with('/') { format!("{}{end}", w.split('/').map(|s| if s.contains('%') { NAME } else { s }).collect::<Vec<_>>().join("/")) } else { format!("{FILE}{end}") }
    }).into_owned()
}
/// What stands in quotes is somebody's word, unless it is a number, one of Northstar's addresses or files, or what a library calls its own part.
fn quoted(t: &str) -> String {
    let all: Vec<char> = t.chars().collect();
    let (mut out, mut i) = (String::new(), 0);
    while let Some(&c) = all.get(i) {
        let opens = matches!(c, '"' | '\'' | '`') && !i.checked_sub(1).and_then(|p| all.get(p)).is_some_and(|b| b.is_alphanumeric()) && all.get(i + 1).is_some_and(|n| !n.is_whitespace());
        let to = opens.then(|| (i + 2..all.len()).find(|&j| all.get(j) == Some(&c) && !all.get(j + 1).is_some_and(|n| n.is_alphanumeric()))).flatten();
        let Some(j) = to else { out.push(c); i += 1; continue };
        let inside: String = all.get(i + 1..j).unwrap_or_default().iter().collect();
        let word = out.trim_end().rsplit(' ').next().unwrap_or_default().to_lowercase();
        let keeps = inside == "..." || inside.starts_with('<') || inside.starts_with("/gw/") || inside.starts_with("/api/") || inside.bytes().all(|b| b.is_ascii_digit() || b == b'.') || is_own(&inside) || (PARTS.contains(&word.as_str()) && inside.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)));
        out.push(c);
        out.push_str(if keeps { &inside } else { "..." });
        out.push(c);
        i = j + 1;
    }
    out
}
/// One of Northstar's own files: by its name alone, below a folder of its own, or a script with the line where it stopped.
fn is_own(w: &str) -> bool {
    let w = w.to_lowercase();
    OWN.contains(&w.as_str()) || re(r"^(?:(?:config|manage|gw|tools|logs|install|web|secrets)[\\/][a-z0-9_.-]+|[a-z-]+\.(?:log|ps1:\d+))$").is_some_and(|r| r.is_match(&w))
}
/// A file by its name alone, also one of several words.
fn files(t: &str) -> String {
    let Some(r) = re(&format!(r"(?i)^[^<>]*[^<>.]\.(?:{ENDS})$")) else { return t.into() };
    let mut out: Vec<String> = Vec::new();
    for w in t.split(' ') {
        let bare = w.trim_end_matches([':', ',', '.', ';', ')', '"', '\'', '`']);
        let lead = bare.len() - bare.trim_start_matches(['(', '"', '\'', '`', '[']).len();
        let name = bare.get(lead..).unwrap_or_default();
        if !r.is_match(name) || is_own(name) { out.push(w.into()); continue; }
        // To the left: the other words of its name.
        let mut open = "";
        if lead == 0 { for _ in 0..12 { if out.last().is_none_or(|p| p.is_empty() || p.ends_with([':', ',', ';', ')', '>', '"', '\'', '.']) || BEFORE.contains(&p.to_lowercase().as_str()) || is_own(p)) { break; } let p = out.pop().unwrap_or_default(); if p.starts_with('(') { open = "("; break; } } }
        out.push(format!("{open}{}{FILE}{}", w.get(..lead).unwrap_or_default(), w.get(bare.len()..).unwrap_or_default()));
    }
    out.join(" ")
}
/// "device my-phone", "project Tax": what follows such a word is a name.
fn called(t: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for w in t.split(' ') {
        let bare = w.trim_end_matches([':', ',', '.', ';', ')']);
        let follows = out.last().is_some_and(|p| CALLED.contains(&p.to_lowercase().as_str()));
        if follows && bare.starts_with(char::is_alphanumeric) && !NONE.contains(&bare.to_lowercase().as_str()) && !CALLED.contains(&bare.to_lowercase().as_str()) { out.push(format!("{NAME}{}", w.get(bare.len()..).unwrap_or_default())); } else { out.push(w.into()); }
    }
    out.join(" ")
}
fn addresses(t: &str) -> String {
    let t = swap(t, r#"(?i)\b(\w*prompt|text|title|content|lyrics|message)(["']?\s*[:=]\s*)[^\n]+"#, "$1$2...");
    let t = swap(&t, r"[\w.+-]+@[\w-]+(\.[\w-]+)+", "<an address>");
    let Some(r) = re(r#"(?i)\bhttps?://([^\s/"')]*)[^\s"')]*"#) else { return t };
    let t = r.replace_all(&t, |c: &regex_lite::Captures| { let (all, host) = (c.get(0).map_or("", |m| m.as_str()), c.get(1).map_or("", |m| m.as_str())); if host.starts_with("127.0.0.1") || host.starts_with("localhost") { all.to_string() } else { "<a web address>".into() } }).into_owned();
    let t = swap(&t, r"(?i)\b[\w-]+(\.[\w-]+)*\.ts\.net\b", "<a web address>");
    let t = match re(r"\b\d{1,3}(?:\.\d{1,3}){3}\b") { Some(r) => r.replace_all(&t, |c: &regex_lite::Captures| { let a = c.get(0).map_or("", |m| m.as_str()); if a == "127.0.0.1" { a.to_string() } else { "<an address>".into() } }).into_owned(), None => t };
    let t = match re(r"(?i)\b[\da-f]{1,4}(?:::?[\da-f]{1,4}){1,7}\b") { Some(r) => r.replace_all(&t, |c: &regex_lite::Captures| { let a = c.get(0).map_or("", |m| m.as_str()); if a.bytes().any(|b| b.is_ascii_digit()) && (a.contains("::") || a.matches(':').count() >= 4) { "<an address>".into() } else { a.to_string() } }).into_owned(), None => t };
    swap(&t, r"\b(hf_|gh[pousr]_|github_pat_|sk-|tskey-|nsh_)[\w-]+", "<a key>")
}
/// Why a task failed is what an engine or a library said, and may repeat what it was asked for. Only its kind stays.
fn task(t: &str) -> String {
    let Some(c) = re(r"^(task \S+(?: \([a-z]+\))? failed): (.*)$").and_then(|r| r.captures(t).map(|c| (c.get(1).map_or("", |m| m.as_str()).to_string(), c.get(2).map_or("", |m| m.as_str()).to_string()))) else { return t.into() };
    let kind = crate::log::of_an_engine(&c.1).filter(|k| k.len() < 60).or_else(|| re(r"\bHTTP \d{3}\b").and_then(|r| r.find(&c.1).map(|m| m.as_str().to_string())));
    match kind { Some(k) => format!("{}: {k}", c.0), None => c.0 }
}

/// What names the person and this computer, and what stands there instead; and the folders that are known here.
pub struct Names { words: Vec<(String, &'static str)>, tops: Vec<String> }
impl Names {
    pub fn of(root: &Path, account: &str) -> Names {
        let env = |k: &str| std::env::var(k).unwrap_or_default();
        let home = [env("USERPROFILE"), env("HOME")].into_iter().find(|h| h.len() > 3).unwrap_or_default();
        Names::new(&[root.display().to_string(), home.clone()], vec![(env("USERNAME"), "<you>"), (env("USER"), "<you>"), (home.rsplit(['\\', '/']).next().unwrap_or_default().to_string(), "<you>"), (platform::name(), "<this computer>"), (account.to_string(), "<you>"), (account.split('@').next().unwrap_or_default().to_string(), "<you>")])
    }
    pub fn new(tops: &[String], mut words: Vec<(String, &'static str)>) -> Names {
        words.retain(|(n, _)| n.chars().count() > 1 && n != "this computer" && n != "localhost");
        words.sort_by_key(|(n, _)| std::cmp::Reverse(n.len()));
        words.dedup();
        Names { words, tops: tops.iter().map(|t| same(t)).filter(|t| t.len() > 2).collect() }
    }
    /// The text for a bug report.
    pub fn out_of(&self, t: &str) -> String {
        let t = self.known(&task(t), true);
        let t = percent(&t);
        let t = files(&quoted(&paths(&t, &self.tops)));
        self.known(&called(&addresses(&t)), false)
    }
    /// The names themselves. Whole words only: a person named Al is not in "always". One of four letters or more goes with the word that
    /// it begins: "anns-iphone". `whole`: only names with an @ in them, before anything takes them apart.
    fn known(&self, t: &str, whole: bool) -> String {
        let mut t = t.to_string();
        for (n, to) in self.words.iter().filter(|n| !whole || n.0.contains('@')) {
            let (low, n) = (t.to_ascii_lowercase(), n.to_ascii_lowercase());
            let (mut out, mut from) = (String::new(), 0);
            for (i, _) in low.match_indices(&n) {
                let mut end = i + n.len();
                let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
                if i < from || word(t[..i].chars().next_back()) { continue; }
                if word(t[end..].chars().next()) || t[end..].starts_with(['-', '_']) {
                    if n.chars().count() < 4 { if word(t[end..].chars().next()) { continue; } } else { end += t[end..].find(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_')).unwrap_or(t.len() - end); }
                }
                if t[i..end].to_ascii_lowercase().starts_with("northstar") { continue; }
                out.push_str(&t[from..i]); out.push_str(to); from = end;
            }
            out.push_str(&t[from..]);
            t = out;
        }
        t
    }
}

/// For somebody who isn't the owner: no folder of this computer, wherever it stands in an answer, and no raw words of a program. What is
/// only a folder is "", so a page can leave it out.
pub fn bare(v: &mut Value, tops: &[String]) {
    match v {
        Value::Array(l) => for x in l { bare(x, tops); },
        Value::Object(o) => for (k, x) in o.iter_mut() { if let (Value::String(t), "path" | "home" | "folder" | "command" | "details") = (&mut *x, k.as_str()) { t.clear(); } else { bare(x, tops); } },
        Value::String(t) => { let is = paths(t, tops); if is != *t { *t = if is == FILE || is.starts_with("<Northstar>") && !is.contains(' ') { String::new() } else { is }; } }
        _ => {}
    }
}
/// The folders that `bare` knows besides those that look like one.
pub fn tops(door: &crate::Door) -> Vec<String> {
    let mut l = vec![door.settings.root.clone()];
    if let Some(d) = &door.data { l.extend([&d.places.data, &d.places.chats, &d.places.studio, &d.places.pictures].into_iter().cloned()); }
    l.iter().map(|p| same(&p.display().to_string())).filter(|t| t.len() > 2).collect()
}

#[cfg(test)]
#[path = "clean_test.rs"]
mod tests;
