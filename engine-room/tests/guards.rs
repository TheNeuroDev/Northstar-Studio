//! Who may do what in Settings: every address that page uses, asked by everybody who can ask. TABLE is the whole rule, one line for each
//! address and method (independent check of Part 7, M21). A new address needs a line here, or `every_address_has_its_line` fails.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
#[path = "manage_room/mod.rs"]
mod manage_room;
use manage_room::{Room, room_with};
use serde_json::{Value, json};
use std::{collections::BTreeSet, path::Path};

/// Windows says which program asks, and this test runs as the owner. So a device from afar can only be played elsewhere.
const AFAR: bool = !cfg!(windows);
const LOGIN: &str = "tailscale-user-login";
const FROM: &str = "x-forwarded-for";
/// Who asks, with the headers that `tailscale serve` adds. In the order of the table's columns.
const WHO: [(&str, &[(&str, &str)]); 3] = [("the owner at the PC", &[]), ("the owner's phone", &[(LOGIN, "you@example.test"), (FROM, "198.51.100.7")]), ("another person who was let in", &[(LOGIN, "friend@example.test"), (FROM, "203.0.113.9")])];

/// What somebody gets.
#[derive(Clone, Copy, Debug, PartialEq)]
enum May {
    /// An answer. It may say that this isn't possible right now: then it was looked at, and not turned away.
    Yes,
    /// An answer without any folder of this computer in it (M14).
    Bare,
    /// 403.
    No,
    /// Only {"own": false}.
    Blank,
    /// The program lets them, and it shouldn't (H2, the addresses outside /api/v1/manage). Put No here when the guard comes.
    YetOpen,
    /// The gateway behind this program decides (desktop\gw).
    Passed,
}
use May::{Bare, Blank, No, Passed, Yes, YetOpen};
/// Without a sign-in, while App lock is on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Out { /// 401 "Sign in to Northstar first.", whoever asks.
    Shut, /// The way in itself.
    Open, /// That way in, and only at the PC.
    Here }
use Out::{Here, Open, Shut};

const M: &str = "/api/v1/manage";
/// Method, address, what is sent, then: the owner at the PC, the owner's phone, another person who was let in; and signed out. What is sent
/// must get past the guard and no further: nothing in here is meant to succeed.
type Line = (&'static str, String, Value, [May; 3], Out);
#[rustfmt::skip]
fn table() -> Vec<Line> {
    let m = |p: &str| format!("{M}{p}");
    let to = |what: &str| json!({ "do": what });
    vec![
        ("GET",  m(""),              Value::Null, [Yes, Yes, Bare], Shut),
        ("GET",  m("/parts"),        Value::Null, [Yes, Yes, Bare], Shut),
        ("POST", m("/parts"),        json!({ "key": "llm", "do": "add" }), [Yes, Yes, No], Shut),
        ("POST", m("/parts"),        json!({ "key": "llm", "do": "skip" }), [Yes, Yes, No], Shut),
        ("POST", m("/parts"),        json!({ "key": "code", "do": "remove" }), [Yes, No, No], Shut),
        ("GET",  m("/storage"),      Value::Null, [Yes, Yes, Bare], Shut),
        ("POST", m("/storage"),      to("count"), [Yes, Yes, No], Shut),
        ("POST", m("/storage"),      to("empty"), [Yes, Yes, No], Shut),
        ("GET",  m("/updates"),      Value::Null, [Yes, Yes, Bare], Shut),
        ("POST", m("/updates"),      to("check"), [Yes, Yes, No], Shut),
        ("POST", m("/updates"),      json!({ "do": "auto", "on": false }), [Yes, Yes, No], Shut),
        ("POST", m("/updates"),      json!({ "do": "update", "key": "llama" }), [Yes, Yes, No], Shut),
        ("POST", m("/updates"),      to("all"), [Yes, Yes, No], Shut),
        ("POST", m("/updates"),      json!({ "do": "back", "key": "llama" }), [Yes, Yes, No], Shut),
        ("POST", m("/updates"),      json!({ "do": "stop", "key": "llama" }), [Yes, Yes, No], Shut),
        ("GET",  m("/health"),       Value::Null, [Yes, Yes, Bare], Shut),
        ("GET",  m("/health/engines"), Value::Null, [Yes, Yes, Bare], Shut),
        ("GET",  m("/logs"),         Value::Null, [Yes, Yes, No], Shut),
        ("POST", m("/logs/open"),    json!({}), [Yes, No, No], Shut),
        ("GET",  m("/power"),        Value::Null, [Yes, Yes, Bare], Shut),
        ("POST", m("/power"),        json!({ "perKwh": "no number" }), [Yes, Yes, No], Shut),
        ("GET",  m("/uninstall"),    Value::Null, [Yes, Yes, Bare], Shut),
        ("POST", m("/uninstall"),    json!({}), [Yes, No, No], Shut),
        ("POST", m("/uninstall/open"), json!({}), [Yes, No, No], Shut),

        ("GET",  m("/remote"),       Value::Null, [Yes, Yes, Blank], Shut),
        ("POST", m("/remote"),       to("check"), [Yes, Yes, No], Shut),
        ("POST", m("/remote"),       to("install"), [Yes, No, No], Shut),
        ("POST", m("/remote"),       to("sign-in"), [Yes, No, No], Shut),
        ("POST", m("/remote"),       to("share"), [Yes, No, No], Shut),
        ("POST", m("/remote"),       to("stop"), [Yes, No, No], Shut),
        ("GET",  m("/pings"),        Value::Null, [Yes, Yes, Blank], Shut),
        ("POST", m("/pings"),        to("front"), [Yes, Yes, No], Shut),
        ("POST", m("/pings"),        to("came"), [Yes, Yes, No], Shut),
        ("POST", m("/pings"),        to("on"), [Yes, Yes, No], Shut),
        ("POST", m("/pings"),        to("off"), [Yes, Yes, No], Shut),
        ("POST", m("/pings"),        to("test"), [Yes, Yes, No], Shut),
        ("POST", m("/pings"),        to("trial"), [Yes, Yes, No], Shut),
        ("POST", m("/pings"),        to("stop"), [Yes, Yes, No], Shut),

        ("GET",  m("/move"),         Value::Null, [Yes, Yes, No], Shut),
        ("GET",  m("/move/file"),    Value::Null, [Yes, Yes, No], Shut),
        ("POST", m("/move/upload"),  Value::Null, [Yes, Yes, No], Shut),
        ("POST", m("/move/out"),     json!({ "models": "no" }), [Yes, Yes, No], Shut),
        ("POST", m("/move/look"),    json!({}), [Yes, Yes, No], Shut),
        ("POST", m("/move/in"),      json!({}), [Yes, Yes, No], Shut),
        ("POST", m("/move/stop"),    json!({}), [Yes, Yes, No], Shut),
        ("POST", m("/move/close"),   json!({}), [Yes, Yes, No], Shut),
        ("POST", m("/move/show"),    json!({}), [Yes, No, No], Shut),
        ("GET",  m("/safe"),         Value::Null, [Yes, Yes, No], Shut),
        ("GET",  m("/safe/places"),  Value::Null, [Yes, No, No], Shut),
        ("POST", m("/safe/place"),   json!({ "path": "relative" }), [Yes, No, No], Shut),
        ("POST", m("/safe/code"),    json!({}), [Yes, No, No], Shut),
        ("POST", m("/safe/confirm"), json!({ "code": "x" }), [Yes, No, No], Shut),
        ("POST", m("/safe/copy"),    json!({}), [Yes, Yes, No], Shut), // to the same place once more
        ("POST", m("/safe/auto"),    json!({}), [Yes, No, No], Shut),
        ("POST", m("/safe/drop"),    json!({ "path": "" }), [Yes, No, No], Shut),
        ("POST", m("/safe/look"),    json!({ "path": "" }), [Yes, No, No], Shut),
        ("POST", m("/safe/back"),    json!({}), [Yes, No, No], Shut),
        ("POST", m("/safe/stop"),    json!({}), [Yes, Yes, No], Shut),
        ("POST", m("/safe/close"),   json!({}), [Yes, Yes, No], Shut), // from afar only what it said, never a copy that is open

        ("GET",  m("/login"),        Value::Null, [Yes, Yes, Bare], Shut),
        ("POST", m("/login/password"), json!({ "password": "short" }), [Yes, Yes, No], Shut),
        ("POST", m("/login/ask"),    json!({ "for": "new" }), [Yes, Yes, No], Shut),
        ("POST", m("/login/add"),    json!({}), [Yes, Yes, No], Shut),
        ("POST", m("/login/remove"), json!({ "id": "x" }), [Yes, Yes, No], Shut),
        ("POST", m("/login/off"),    json!({}), [Yes, Yes, No], Shut),
        ("POST", m("/login/invite"), json!({}), [Yes, Yes, No], Shut),
        ("POST", m("/login/device"), json!({ "id": "x" }), [Yes, Yes, No], Shut),
        ("POST", m("/login/files"),  json!({ "on": true }), [Yes, Yes, No], Shut),
        ("POST", m("/login/after"),  json!({ "minutes": 5 }), [Yes, Yes, No], Shut),
        ("POST", m("/login/lock"),   json!({ "all": true }), [Yes, Yes, No], Shut),
        ("POST", m("/login/lock"),   json!({}), [Yes, Yes, Yes], Shut), // each signs out its own browser
        ("GET",  "/api/v1/login/settings".into(), Value::Null, [Yes, Yes, Bare], Shut), // the same as /api/v1/manage/login
        ("POST", "/api/v1/login/settings/off".into(), json!({}), [Yes, Yes, No], Shut),
        ("GET",  "/api/v1/login".into(), Value::Null, [Yes, Yes, Yes], Open),
        ("GET",  "/api/v1/login/state".into(), Value::Null, [Yes, Yes, Yes], Open),
        ("POST", "/api/v1/login/here".into(), json!({}), [Yes, Yes, Yes], Shut),
        ("POST", "/api/v1/login/out".into(), json!({}), [Yes, Yes, Yes], Open),
        ("POST", "/api/v1/login/in".into(), json!({ "password": "made up" }), [Yes, Yes, Yes], Open),
        ("POST", "/api/v1/login/ask".into(), json!({}), [Yes, Yes, Yes], Open),
        ("POST", "/api/v1/login/recover".into(), json!({ "code": "x" }), [Yes, Yes, Yes], Here), // while App lock is off it does nothing for anybody

        // The models and their downloads (src\models, src\fetch).
        ("GET",  "/gw/models".into(), Value::Null, [Yes, Yes, Yes], Shut),
        ("POST", "/gw/models/use".into(), json!({}), [Yes, Yes, YetOpen], Shut),
        ("POST", "/gw/models/rename".into(), json!({}), [Yes, Yes, YetOpen], Shut),
        ("POST", "/gw/models/delete".into(), json!({}), [Yes, Yes, YetOpen], Shut),
        ("POST", "/gw/models/engine-delete".into(), json!({}), [Yes, Yes, YetOpen], Shut),
        ("POST", "/gw/models/upload".into(), Value::Null, [Yes, Yes, YetOpen], Shut),
        ("POST", "/gw/models/look".into(), Value::Null, [Yes, Yes, Yes], Shut), // looks at what was sent, and keeps nothing
        ("POST", "/gw/models/label".into(), json!({}), [Yes, Yes, YetOpen], Shut),
        ("POST", "/gw/models/context".into(), json!({}), [Yes, Yes, YetOpen], Shut),
        ("POST", "/gw/models/download".into(), json!({}), [Yes, Yes, YetOpen], Shut),
        ("POST", "/gw/models/cancel".into(), json!({}), [Yes, Yes, YetOpen], Shut),
        ("GET",  "/gw/models/fit".into(), Value::Null, [Yes, Yes, Yes], Shut),
        ("GET",  "/gw/models/fit/here".into(), Value::Null, [Yes, Yes, Yes], Shut),
        ("GET",  "/gw/models/hf".into(), Value::Null, [Yes, Yes, Yes], Shut),
        ("POST", "/gw/models/fit/install".into(), json!({}), [Yes, Yes, YetOpen], Shut),
        ("POST", "/gw/models/fit/catalog".into(), json!({}), [Yes, Yes, YetOpen], Shut),
        ("POST", "/gw/models/fit/weekly".into(), json!({}), [Yes, Yes, YetOpen], Shut),
        ("GET",  "/gw/picker".into(), Value::Null, [Yes, Yes, Yes], Shut),
        ("POST", "/gw/picker/install".into(), json!({}), [Yes, Yes, YetOpen], Shut),
        ("POST", "/gw/picker/install-audio".into(), json!({}), [Yes, Yes, YetOpen], Shut),
        ("POST", "/api/v1/models/open".into(), json!({}), [Yes, Yes, YetOpen], Shut),
        ("GET",  "/api/v1/downloads".into(), Value::Null, [Yes, Yes, Yes], Shut),
        ("POST", "/api/v1/downloads".into(), json!({}), [Yes, Yes, YetOpen], Shut),
        ("POST", "/api/v1/downloads/clear".into(), json!({}), [Yes, Yes, YetOpen], Shut),
        ("POST", "/api/v1/downloads/d_madeup01/pause".into(), json!({}), [Yes, Yes, YetOpen], Shut),
        ("POST", "/api/v1/downloads/d_madeup01/go-on".into(), json!({}), [Yes, Yes, YetOpen], Shut),
        ("POST", "/api/v1/downloads/d_madeup01/stop".into(), json!({}), [Yes, Yes, YetOpen], Shut),
        ("POST", "/api/v1/downloads/d_madeup01/clear".into(), json!({}), [Yes, Yes, YetOpen], Shut),

        // Handed on to the gateway.
        ("GET",  "/gw/notify".into(), Value::Null, [Passed; 3], Shut),
        ("POST", "/gw/notify".into(), json!({}), [Passed; 3], Shut),
        ("GET",  "/gw/code/settings".into(), Value::Null, [Passed; 3], Shut),
        ("POST", "/gw/code/settings".into(), json!({}), [Passed; 3], Shut),
        ("GET",  "/gw/shortcuts".into(), Value::Null, [Passed; 3], Shut),
        ("POST", "/gw/shortcuts".into(), json!({}), [Passed; 3], Shut),
    ]
}

async fn made() -> Room {
    let mut m = room_with("new", |r| { r.set("northstar.json", &json!({ "allowedTailnetUsers": ["friend@example.test"] })); }).await;
    // Whose PC this is, says Tailscale.
    let (ts, name) = (m.r.0.parent().unwrap().join("ts"), format!("made_up_tailscale{}", std::env::consts::EXE_SUFFIX));
    std::fs::create_dir_all(&ts).unwrap();
    let from = std::env::current_exe().unwrap().ancestors().map(|d| d.join("examples").join(&name)).find(|p| p.is_file()).expect("cargo build --example made_up_tailscale");
    let to = ts.join(format!("tailscale{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(from, &to).unwrap();
    std::fs::write(ts.join("tailscale.json"), json!({ "serve": {}, "status": { "BackendState": "Running", "Self": { "HostName": "TEST-PC", "DNSName": "test-pc.example.ts.net.", "UserID": 7 }, "User": { "7": { "LoginName": "you@example.test" } } } }).to_string()).unwrap();
    m.kill();
    m.env = vec![("NORTHSTAR_TEST_TAILSCALE", to.display().to_string()), ("NORTHSTAR_TEST_BESIDE", "1".into())];
    m.start();
    m
}
/// Every text in an answer, and every name of a field.
fn texts(v: &Value) -> Vec<String> { match v { Value::String(t) => vec![t.clone()], Value::Array(l) => l.iter().flat_map(texts).collect(), Value::Object(o) => o.iter().flat_map(|(k, v)| std::iter::once(k.clone()).chain(texts(v))).collect(), _ => Vec::new() } }
fn is(a: &(u16, Value)) -> May { if a.0 == 403 { No } else if a.1 == json!({ "own": false }) { Blank } else { Yes } }

#[tokio::test(flavor = "multi_thread")]
async fn everybody_gets_what_the_table_says_and_no_more() {
    let m = made().await;
    let (all, mut wrong, home) = (table(), Vec::new(), m.r.0.parent().unwrap().display().to_string());
    // The one with the least rights first: what the owner may do could change what there is to see.
    for (i, (name, head)) in WHO.iter().enumerate().rev().filter(|w| w.0 == 0 || AFAR) {
        for (method, path, body, may, _) in &all {
            if !AFAR && path.ends_with("/logs/open") { continue; } // it would open a window of the system
            let a = m.ask_as(head, method, path, body.clone()).await;
            let want = match may[i] { YetOpen | Passed | Bare => Yes, w => w };
            if is(&a) != want || (may[i] == Bare && texts(&a.1).iter().any(|t| t.contains(&home))) || a.0 == 401 || a.0 == 405 || a.1["error"] == "not found" { wrong.push(format!("{method} {path} {body}\n    {name}: {:?} was expected, and it is {} {}", may[i], a.0, a.1.to_string().chars().take(200).collect::<String>())); }
        }
    }
    // App lock on, and nobody signed in.
    assert_eq!(m.post("login/password", json!({ "password": "seven blue herons" })).await.0, 200);
    for (i, (name, head)) in WHO.iter().enumerate().filter(|w| w.0 == 0 || AFAR) {
        for (method, path, body, _, out) in &all {
            let a = m.ask_as(head, method, path, body.clone()).await;
            let shut = a.0 == 401 && a.1 == json!({ "error": "Sign in to Northstar first.", "login": true });
            if !match out { Shut => shut, Open => !shut && a.0 != 404, Here => !shut && a.1["error"].as_str().is_some_and(|t| t.contains("only at the computer")) == (i > 0) } { wrong.push(format!("{method} {path} {body}\n    {name}, signed out: {out:?} was expected, and it is {} {}", a.0, a.1.to_string().chars().take(200).collect::<String>())); }
        }
    }
    assert!(wrong.is_empty(), "{} of {} lines:\n{}", wrong.len(), all.len(), wrong.join("\n"));
}

/// What goes on is told to every open page (/api/v1/live). Somebody else's hears it too, without the folders; the owner's has them.
#[tokio::test(flavor = "multi_thread")]
async fn the_folders_are_the_owners_in_the_news_too() {
    let m = made().await;
    for (f, t) in [("../Studio/a.png", "x"), ("../Code/p/x.py", "x"), ("something-else/x", "x")] { m.r.write(f, t); }
    let home = m.r.0.parent().unwrap().display().to_string();
    for (i, (name, head)) in WHO.iter().enumerate().filter(|w| w.0 == 0 || AFAR) {
        let (_, heard) = m.hear_as(head, async { m.post("storage", json!({ "do": "count" })).await; m.until("storage", |v| v["counting"] == false && v["counted"].is_number()).await; }).await;
        let paths: Vec<String> = heard.iter().flat_map(texts).filter(|t| t.contains(&home)).collect();
        assert!(heard.iter().any(|v| v["storage"]["kinds"][0]["bytes"].is_number()), "{name} hears of the storage: {heard:?}");
        assert_eq!(paths.is_empty(), i == 2, "{name}: {paths:?}");
        for s in ["storage", "health/engines", "uninstall"] { let v = m.ask_as(head, "GET", &format!("{M}/{s}"), Value::Null).await.1; assert_eq!(texts(&v).iter().any(|t| t.contains(&home)), i != 2, "{name}, {s}: {v}"); }
        let v = m.ask_as(head, "GET", M, Value::Null).await.1;
        assert!(v["own"] == (i != 2) && (v["name"] == "") == (i == 2), "{name}: {v}");
    }
}

/* ---- the table is whole ---- */
fn text(path: &str) -> String { std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(path)).unwrap_or_else(|e| panic!("{path}: {e}")) }
/// Every file below these that is part of the program, and not a test.
fn files(dirs: &[&str]) -> Vec<String> {
    let (top, mut l, mut todo) = (Path::new(env!("CARGO_MANIFEST_DIR")).join(".."), Vec::new(), dirs.iter().map(|d| (*d).to_string()).collect::<Vec<_>>());
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(top.join(&d)).unwrap().map(|e| e.unwrap()) {
            let (p, n) = (format!("{d}/{}", e.file_name().to_string_lossy()), e.file_name().to_string_lossy().into_owned());
            if e.path().is_dir() { todo.push(p); } else if (n.ends_with(".rs") || n.ends_with(".js")) && !n.contains("test") && !n.starts_with("made_") { l.push(p); }
        }
    }
    l
}
fn re(r: &str) -> regex_lite::Regex { regex_lite::Regex::new(r).unwrap() }
/// The words that a function compares an address with, or what it was asked to do, each with its method where that stands beside it:
/// `"open" =>`, `("logs", false) =>`, `(true, "out")`, `path == "move/file"`, `strip_prefix("safe")`.
fn words(file: &str, function: &str) -> BTreeSet<(String, &'static str)> {
    let t = text(file);
    let at = re(&format!(r"(?m)^( *)(?:pub )?async fn {function}\b")).captures(&t).unwrap_or_else(|| panic!("{file} has no function {function} any more: tell this test where its addresses are"));
    let from = at.get(0).unwrap();
    let to = t[from.end()..].find(&format!("\n{}}}\n", &at[1])).unwrap() + from.end();
    // What is taken out of a request by its name is no address.
    let b = re(r#"\b(?:text|yes|get|get_mut|insert|remove|join)\((?:\w+, )?"[^"]*""#).replace_all(&t[from.start()..to], "").into_owned();
    let how = |m: Option<regex_lite::Match>| match m.map(|m| m.as_str()) { Some("true") => "POST", Some("false") => "GET", _ => "" };
    let mut l = BTreeSet::new();
    for c in re(r#""([a-z][a-z/-]*)"\s*(?:,\s*(true|false|_)\s*)?\)?\s*(?:\||=>|if\b)"#).captures_iter(&b) { l.insert((c[1].to_string(), how(c.get(2)))); }
    for c in re(r#"\(\s*(true|false|_)\s*,\s*"([a-z/-]+)""#).captures_iter(&b) { l.insert((c[2].to_string(), how(c.get(1)))); }
    for c in re(r#"(?:[!=]=\s*|\|\s*|(?:strip_prefix|starts_with|ends_with|eq_ignore_ascii_case)\()"([a-z/-]+)""#).captures_iter(&b) { l.insert((c[1].to_string(), "")); }
    l.into_iter().filter(|w| !w.0.trim_matches('/').is_empty()).collect()
}
/// What the program itself has that no page of Settings uses.
const ELSEWHERE: [&str; 12] = ["/api/v1/", "/api/v1/health", "/api/v1/version", "/api/v1/live", "/api/v1/frame", "/api/v1/jobs", "/api/v1/engines", "/api/v1/connections", "/api/v1/settings", "/api/v1/data", "/api/v1/deleted", "/api/v1/helper/"];
/// What the page asks for and the program doesn't have yet. It gets its line in the table when it comes.
const TO_COME: [&str; 1] = ["/api/v1/network"];
/// Words in those functions that are states, not addresses.
const STATES: [(&str, &str); 4] = [("updates", "waiting"), ("updates", "getting"), ("health", "good"), ("login", "again")];

#[test]
fn every_address_has_its_line() {
    let (all, mut new) = (table(), Vec::new());
    let named = |p: &str| all.iter().any(|l| l.1 == p || (p.ends_with('/') && l.1.starts_with(p)));
    // Whatever is written out in the program or in a page of Settings.
    let written = re(r#"["'`]((?:/gw/(?:models|picker)|/api/v1)[A-Za-z0-9/_.-]*)"#);
    let page = re(r#"["'`](/(?:gw|api/v1)/[A-Za-z0-9/_.-]*)"#);
    for f in files(&["engine-room/src"]) { for c in written.captures_iter(&text(&f)) { let p = &c[1]; if !named(p) && !ELSEWHERE.iter().any(|e| p == *e || (!e.ends_with('/') && p.starts_with(&format!("{e}/")))) { new.push(format!("{p} ({f})")); } } }
    for f in files(&["desktop/web"]).into_iter().filter(|f| ["/manage", "/sign-in.js", "/login.js"].iter().any(|n| f.contains(n))) { for c in page.captures_iter(&text(&f)) { if !named(&c[1]) && !TO_COME.contains(&&c[1]) { new.push(format!("{} ({f})", &c[1])); } } }
    // The sections of /api/v1/manage, and what each of them answers to.
    let home = text("engine-room/src/manage/mod.rs");
    let mut sections: Vec<(String, String)> = re(r#""([a-z-]+)" => (\w+)::answer\("#).captures_iter(&home).map(|c| (c[1].to_string(), if &c[2] == "pings" { "push".into() } else { c[2].to_string() })).collect();
    assert!(sections.len() >= 11 && sections.iter().any(|s| s.0 == "uninstall"), "{sections:?}");
    for (w, _) in words("engine-room/src/manage/mod.rs", "serve") { if !sections.iter().any(|s| s.0 == w) && !named(&format!("{M}/{w}")) && w != M { new.push(format!("{w} (manage/mod.rs)")); } }
    sections.push(("login".into(), "../login/settings".into()));
    let mut look = |section: &str, file: &str, function: &str, base: &str| {
        for (w, how) in words(file, function) {
            if w.starts_with('/') && named(&w) { continue; } // a whole address
            let w = w.trim_matches('/');
            let fits = |l: &&Line| (how.is_empty() || l.0 == how) && l.1.strip_prefix(base).is_some_and(|r| { let r = r.trim_start_matches('/'); r == w || (!section.is_empty() && format!("{section}/{r}").trim_end_matches('/') == w) || l.2["do"] == w });
            if !STATES.contains(&(section, w)) && !all.iter().any(|l| fits(&l)) { new.push(format!("{how} \"{w}\" ({file})")); }
        }
    };
    for (s, f) in &sections { look(s, &format!("engine-room/src/manage/{f}.rs"), "answer", &format!("{M}/{s}")); }
    look("", "engine-room/src/login/mod.rs", "public", "/api/v1/login");
    look("", "engine-room/src/fetch/routes.rs", "serve", "/api/v1/downloads/d_madeup01");
    assert!(new.is_empty(), "no line in TABLE says who may do this:\n{}", new.join("\n"));
}
#[tokio::test(flavor = "multi_thread")]
async fn what_is_not_in_the_table_is_not_there() {
    let m = made().await;
    for s in ["parts", "storage", "updates", "health", "logs", "power", "safe", "remote", "pings", "uninstall", "move", "login", "nothing"] {
        for method in ["GET", "POST"] { let a = m.ask_as(&[], method, &format!("{M}/{s}/not-in-the-table"), json!({})).await; assert!(a.0 == 405 || (a.0, &a.1["error"]) == (404, &json!("not found")), "{method} {s}: {} {}", a.0, a.1); }
    }
    for p in TO_COME { assert_eq!(m.ask_as(&[], "GET", p, Value::Null).await.0, 404, "{p} is there now: give it a line in the table"); }
}
