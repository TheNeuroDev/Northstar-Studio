//! The first sections of the new Manage: features, storage, health. The real program with a made-up old gateway behind it.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
#[path = "manage_room/mod.rs"]
mod manage_room;
use manage_room::{Room, room, room_with};
use serde_json::{Value, json};
use std::time::Duration;

/// What main's gateway says (gw\setup.ps1, gw\install.ps1).
fn check(key: &str, ok: bool, model_ok: Value) -> Value { json!({ "key": key, "label": key, "engine": "x", "about": "x", "ok": ok, "get": 5_000_000, "line": key == "code" && !ok, "removable": ok, "bytes": 0, "model": "studio", "model_ok": model_ok }) }
fn checks(m: &Room, l: Vec<Value>) { m.old.say("GET /gw/setup", 200, json!({ "first": false, "checks": l })); }
fn part<'a>(v: &'a Value, key: &str) -> &'a Value { v["parts"].as_array().unwrap().iter().find(|p| p["key"] == key).unwrap() }
fn asked(v: &Value) -> Vec<&str> { v["parts"].as_array().unwrap().iter().map(|p| p["key"].as_str().unwrap()).collect() }

#[tokio::test(flavor = "multi_thread")]
async fn off_until_it_is_switched_on() {
    let m = room_with("old", |_| {}).await;
    for s in ["", "parts", "storage", "health", "health/engines", "logs"] { assert_eq!(m.get(s).await.0, 404, "{s}"); }
    assert_eq!(m.post("parts", json!({ "key": "llm", "do": "remove" })).await.0, 404);
    m.r.set("engine-room.json", &json!({ "frame": "new", "manage": "new" }));
    let (c, v) = m.get("").await;
    assert_eq!((c, &v["here"], &v["own"]), (200, &json!(true), &json!(true)), "{v}");
    assert!(v["version"].is_string() && v["commit"].is_string() && v["name"].is_string());
    assert_eq!((m.get("nothing").await.0, m.get("parts/x").await.0, m.get("storage/x").await.0, m.post("health", json!({})).await.0), (404, 404, 404, 405));
}
#[tokio::test(flavor = "multi_thread")]
async fn the_features_with_what_the_gateway_knows() {
    let m = room().await;
    checks(&m, vec![check("llm", true, json!(true)), check("code", false, json!(null)), check("image", true, json!(false)), check("voice", false, json!(false))]);
    m.old.say("GET /gw/status", 200, json!({ "install": { "ready": 2, "parts": [{ "key": "voice", "label": "Voice", "state": "running", "text": "torch", "done": 10, "total": 40, "error": "", "again": "page" }] } }));
    let v = m.until("parts", |v| part(v, "llm")["keep"].is_number()).await;
    assert_eq!(asked(&v), ["llm", "code", "image", "voice", "music", "clip"], "3D parts are not offered");
    let p = part(&v, "llm");
    assert_eq!((&p["in"], &p["get"], &p["removable"], &p["stays"], &p["model"], &p["state"]), (&json!(true), &json!(null), &json!(true), &json!(""), &json!("has"), &json!(null)));
    assert!(p["keep"].as_u64() > Some(1000) && p["by"]["url"] == "https://github.com/ggml-org/llama.cpp" && v["free"].as_u64() > Some(0), "{p}");
    let p = part(&v, "voice");
    assert_eq!((&p["in"], &p["get"], &p["state"]["state"], &p["state"]["done"], &p["state"]["text"], &v["busy"]), (&json!(false), &json!(5_000_000), &json!("running"), &json!(10), &json!("torch"), &json!("voice")));
    assert_eq!((&part(&v, "image")["model"], &part(&v, "code")["line"], &part(&v, "music")["in"]), (&json!("needs"), &json!(true), &json!(true)), "music has no word from the gateway here, so Northstar looks itself");
    // Adding goes on through the gateway's installer, and every open page sees it move.
    m.old.say("POST /gw/install", 200, json!({ "ok": true, "install": { "ready": 2, "parts": [{ "key": "clip", "state": "waiting", "text": "", "done": 0, "total": 0, "again": "page" }] } }));
    let (r, l) = m.hear(async {
        m.old.say("GET /gw/status", 200, json!({ "install": { "parts": [{ "key": "clip", "state": "waiting", "text": "", "done": 0, "total": 0, "again": "page" }] } })); // the gateway tells both the same
        let r = m.post("parts", json!({ "key": "clip", "do": "add" })).await;
        tokio::time::sleep(Duration::from_millis(300)).await; // news that changes at once goes out as one
        m.old.say("GET /gw/status", 200, json!({ "install": { "parts": [{ "key": "clip", "state": "failed", "error": "Exception calling \"x\" with \"1\" argument(s)", "again": "page" }] } }));
        tokio::time::sleep(Duration::from_millis(9000)).await; // nobody asks: it is told (told.rs)
        m.old.say("GET /gw/status", 200, json!({ "install": null }));
        m.until("parts", |v| part(v, "clip")["state"].is_null()).await;
        r
    }).await;
    assert_eq!((r.0, m.old.told("POST /gw/install")), (200, vec![r#"POST /gw/install {"key":"clip","do":"add"}"#.to_string()]));
    let states: Vec<String> = l.iter().map(|v| v["parts"].as_array().map_or("over".into(), |l| l.iter().map(|p| format!("{} {} {}", p["key"], p["state"], p["error"])).collect())).collect();
    assert!(states.iter().any(|s| s == r#""clip" "waiting" """#) && states.iter().any(|s| s == r#""clip" "failed" "Installation failed.""#) && states.last().unwrap() == "over", "{states:?}");
    // What the gateway refuses comes with its own sentence. An older one has no such address.
    m.old.say("POST /gw/install", 409, json!({ "error": "Music needs about 14 GB of room, and this drive has 3 GB left.", "need": 1, "free": 1 }));
    let (c, v) = m.post("parts", json!({ "key": "music", "do": "add" })).await;
    assert!(c == 409 && v["error"].as_str().unwrap().contains("14 GB"), "{v}");
    m.old.say("POST /gw/install", 404, json!({ "error": "not found" }));
    let (c, v) = m.post("parts", json!({ "key": "music", "do": "add" })).await;
    assert!(c == 409 && v["error"].as_str().unwrap().contains("install line"), "{v}");
    for b in [json!({}), json!({ "key": "x", "do": "add" }), json!({ "key": "cad" }), json!({ "key": "cad", "do": "explode" })] { assert_eq!(m.post("parts", b).await.0, 400); }
}
#[tokio::test(flavor = "multi_thread")]
async fn chat_goes_with_both_builds_and_stays_out() {
    let mut m = room_with("new", |r| r.write("llama.cpp-vulkan/x.dll", "x")).await;
    m.r.write("install/llm.json", r#"{"state":"ok","text":"","done":0,"total":0,"error":"","by":"AB12"}"#);
    let there = |m: &Room| { let mut l: Vec<String> = std::fs::read_dir(&m.r.0).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with("llama")).collect(); l.sort(); l };
    // Not from another device, whatever it says.
    m.r.set("northstar.json", &json!({ "allowedTailnetUsers": ["phone@example.test"] }));
    // (Windows knows who opened the connection, and that it is the owner here: there src\manage\parts.rs tests it.)
    if cfg!(not(windows)) { for (k, code) in [("llm", 403), ("music", 403), ("code", 403)] { assert_eq!(m.ask_as(&[("tailscale-user-login", "phone@example.test"), ("x-forwarded-for", "203.0.113.9")], "POST", "/api/v1/manage/parts", json!({ "key": k, "do": "remove" })).await.0, code, "review problem 203"); } }
    assert!(m.old.told("POST /gw/setup").is_empty() && there(&m) == ["llama.cpp", "llama.cpp-vulkan"]);
    let (c, v) = m.post("parts", json!({ "key": "code", "do": "remove" })).await;
    assert!(c == 409 && v["error"].as_str().unwrap().contains("uninstall"), "{v}");
    // Loaded, but nobody works with it: it is taken off the card first.
    assert!(m.ask_as(&[], "POST", "/gw/use", json!({ "engine": "llm" })).await.0 < 300);
    for i in 0.. { if m.ask_as(&[], "GET", "/api/v1/engines", Value::Null).await.1["stage"] == "ready" { break; } assert!(i < 400, "Chat never came up"); tokio::time::sleep(Duration::from_millis(50)).await; }
    let (c, v) = m.post("parts", json!({ "key": "llm", "do": "remove" })).await;
    assert_eq!((c, &v["ok"]), (200, &json!(true)), "{v}");
    assert!(there(&m).iter().all(|n| n.contains(".removing-")), "{:?}", there(&m));
    for i in 0.. { if there(&m).is_empty() { break; } assert!(i < 400, "{:?}", there(&m)); tokio::time::sleep(Duration::from_millis(25)).await; }
    let said: Value = serde_json::from_slice(&std::fs::read(m.r.0.join("install/llm.json")).unwrap()).unwrap();
    assert_eq!((&said["state"], &said["by"]), (&json!("off"), &json!("AB12")), "an update doesn't bring it back");
    assert!(m.r.0.join("models/chat.gguf").exists(), "models are yours");
    for i in 0.. { if m.ask_as(&[], "GET", "/api/v1/engines", Value::Null).await.1["stopped"] == false { break; } assert!(i < 400, "the waiting list goes on"); tokio::time::sleep(Duration::from_millis(25)).await; }
    // Cut off in the middle: the next start finishes it.
    m.kill();
    for f in ["llama.cpp.removing-01234567/a/b.dll", "llama.cpp-vulkan.removing-01234567/c.dll"] { m.r.write(f, "x"); }
    m.start();
    for i in 0.. { if there(&m).is_empty() { break; } assert!(i < 400, "{:?}", there(&m)); tokio::time::sleep(Duration::from_millis(25)).await; }
}
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_link_is_never_followed() {
    let m = room().await;
    let far = m.r.0.parent().unwrap().join("Far");
    std::fs::rename(m.r.0.join("llama.cpp"), &far).unwrap();
    std::os::unix::fs::symlink(&far, m.r.0.join("llama.cpp")).unwrap();
    let (c, v) = m.post("parts", json!({ "key": "llm", "do": "remove" })).await;
    assert!(c == 409 && v["error"].as_str().unwrap().contains("links to another location"), "{v}");
    assert!(far.join("llama-server").exists() && m.r.0.join("llama.cpp").exists());
    assert_eq!(m.get("parts").await.1["busy"], "", "and it can be tried again");
}
#[tokio::test(flavor = "multi_thread")]
async fn three_d_parts_only_where_they_are_already() {
    let m = room().await;
    assert!(!asked(&m.get("parts").await.1).contains(&"cad"));
    let (c, v) = m.post("parts", json!({ "key": "cad", "do": "add" })).await;
    assert!(c == 409 && v["error"].as_str().unwrap().contains("not included in this version") && m.old.told("POST /gw/install").is_empty(), "{v}");
    // Somebody has it from before: it is there, and goes as usual. Then it is gone for good.
    checks(&m, vec![check("cad", true, json!(null))]);
    let v = m.get("parts").await.1;
    assert!(asked(&v).contains(&"cad") && part(&v, "cad")["in"] == true);
    m.old.say("POST /gw/setup/remove", 200, json!({ "ok": true }));
    assert_eq!((m.post("parts", json!({ "key": "cad", "do": "remove" })).await.0, m.old.told("POST /gw/setup/remove")), (200, vec![r#"POST /gw/setup/remove {"key":"cad","models":"stay"}"#.to_string()]));
    checks(&m, vec![check("cad", false, json!(null))]);
    assert!(!asked(&m.get("parts").await.1).contains(&"cad"));
}
#[tokio::test(flavor = "multi_thread")]
async fn the_other_features_go_through_the_gateway() {
    let m = room().await;
    m.old.say("POST /gw/setup/remove", 200, json!({ "ok": true }));
    assert_eq!(m.post("parts", json!({ "key": "music", "do": "remove" })).await.0, 200);
    assert_eq!(m.old.told("POST /gw/setup/remove"), [r#"POST /gw/setup/remove {"key":"music","models":"stay"}"#]);
    m.old.say("POST /gw/setup/remove", 409, json!({ "error": "Clip is running right now." }));
    assert_eq!(m.post("parts", json!({ "key": "clip", "do": "remove" })).await, (409, json!({ "error": "Clip is running right now." })));
    // Not while it is being installed, and not while something waits for it.
    m.old.say("GET /gw/status", 200, json!({ "install": { "parts": [{ "key": "voice", "state": "running", "text": "", "done": 0, "total": 0 }] } }));
    assert_eq!(m.post("parts", json!({ "key": "voice", "do": "remove" })).await.0, 409);
    m.r.do_this(&json!({ "job_ms": 5000 }));
    assert_eq!(m.ask_as(&[("x-northstar-meta", r#"{"profile":"fast"}"#)], "POST", "/sdcpp/v1/img_gen", json!({ "prompt": "made up", "width": 64, "height": 48 })).await.0, 202);
    for i in 0.. { if m.ask_as(&[], "GET", "/api/v1/engines", Value::Null).await.1["line"].as_array().is_some_and(|l| !l.is_empty()) { break; } assert!(i < 400, "it never came into the line"); tokio::time::sleep(Duration::from_millis(10)).await; }
    let (c, v) = m.post("parts", json!({ "key": "image", "do": "remove" })).await;
    assert!(c == 409 && v["error"].as_str().unwrap().contains("Image and video"), "{v}");
    assert_eq!(m.old.told("POST /gw/setup/remove").len(), 2);
}
#[tokio::test(flavor = "multi_thread")]
async fn the_storage_is_counted_beside_and_remembered() {
    let mut m = room_with("new", |r| { for (f, n) in [("../Studio/a.png", 5000), ("../Studio/.trash/b.png", 300), ("../Code/p/x.py", 77), ("logs/x.log", 9)] { r.write(f, &"x".repeat(n)); } }).await;
    let (_, l) = m.hear(async { assert!(m.get("storage").await.1["counted"].is_null()); m.until("storage", |v| v["counting"] == false && v["counted"].is_number()).await; }).await;
    let v = m.get("storage").await.1;
    let of = |v: &Value, k: &str| v["kinds"].as_array().unwrap().iter().find(|x| x["key"] == k).unwrap()["bytes"].as_u64().unwrap();
    assert_eq!((of(&v, "studio"), of(&v, "deleted"), of(&v, "code")), (5000, 300, 77), "{v}");
    assert!(of(&v, "features") > 1000 && of(&v, "chats") > 0 && v["disks"][0]["ours"].as_u64().unwrap() > 5000 && v["disks"][0]["total"].as_u64() > v["disks"][0]["free"].as_u64());
    assert!(l.iter().any(|m| m["storage"]["counting"] == true) && l.iter().any(|m| m["storage"]["counting"] == false && m["storage"]["counted"].is_number()), "{l:?}");
    // After a restart the last numbers are there at once, and nothing is counted while they are fresh.
    m.kill();
    std::fs::write(m.r.0.join("../Studio/c.png"), "x".repeat(1000)).unwrap();
    m.start();
    let (_, w) = m.get("storage").await;
    assert_eq!((of(&w, "studio"), &w["counting"], &w["counted"]), (5000, &json!(false), &v["counted"]));
    assert_eq!(m.post("storage", json!({ "do": "count" })).await.0, 200);
    m.until("storage", |v| of(v, "studio") == 6000 && v["counting"] == false).await;
    assert_eq!(m.post("storage", json!({ "do": "else" })).await.0, 400);
    // Recently deleted (here: that of the test copy), for good.
    let trash = m.to.join("Studio/.trash");
    std::fs::create_dir_all(&trash).unwrap();
    std::fs::write(trash.join("old.png"), "x").unwrap();
    assert_eq!(m.post("storage", json!({ "do": "empty" })).await.0, 200);
    assert!(!trash.join("old.png").exists() && m.r.0.join("../Studio/a.png").exists());
}
#[tokio::test(flavor = "multi_thread")]
async fn is_northstar_all_right() {
    let m = room_with("new", |r| { r.write("DEPLOYED.txt", "commit abc"); std::fs::create_dir_all(r.0.join("cad")).unwrap(); }).await;
    let (c, v) = m.get("health").await;
    assert!(c == 200 && v["version"].is_string() && v["since"].as_i64() > Some(0) && v["updated"].is_number(), "{v}");
    let is = |v: &Value| v["lines"].as_array().unwrap().iter().map(|l| l["is"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert!(is(&v).len() >= 5 && v["lines"].as_array().unwrap().iter().skip(1).filter(|l| !l["text"].as_str().unwrap().starts_with("Other accounts")).all(|l| l["more"] == "" && l["is"] == if l["text"].as_str().unwrap().contains("recovery code") { "look" } else { "good" }), "the first line is this computer's own disk, who may write in its folder for temporary files is its own matter, and nobody has made a recovery code: {v}");
    // An engine that can't start: a sentence, and it is no longer all well.
    m.r.set("chat-model.json", &json!({}));
    m.ask_as(&[], "POST", "/gw/use", json!({ "engine": "llm" })).await;
    m.r.write("logs/gateway.log", &(0..30).map(|i| format!("2099-01-01 00:00:{i:02} made up failed\n")).collect::<String>());
    let v = m.get("health").await.1;
    let l = v["lines"].as_array().unwrap().iter().find(|l| l["text"].as_str().unwrap().contains("30 errors")).unwrap_or_else(|| panic!("{v}")).clone();
    assert!(v["good"] == false && l["is"] == "look" && l["more"] == "Details are in the diagnostic log under Advanced.");
    let e = m.get("health/engines").await.1;
    let keys: Vec<&str> = e["engines"].as_array().unwrap().iter().map(|e| e["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["llm", "image", "voice", "music", "cad"]);
    // The gateway is away: that is said, and nothing hangs.
    assert_eq!(m.get("parts").await.0, 200);
}
#[tokio::test(flavor = "multi_thread")]
async fn the_logs_in_plain_words_without_a_name() {
    let m = room_with("new", |_| {}).await;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    let root = m.r.0.display().to_string();
    m.r.write("logs/gateway.log", &format!("2001-01-01 00:00:00 task t0 failed: long ago\n2099-01-01 00:00:01 task music_1a2b failed: OutOfMemoryError\n2099-01-01 00:00:02 gallery: {root}{}a.png could not be read\n2099-01-01 00:00:03 task music_3c4d failed: Cancelled\n", std::path::MAIN_SEPARATOR));
    let (c, v) = m.get("logs").await;
    let l: Vec<(String, i64)> = v["items"].as_array().unwrap().iter().map(|i| (i["text"].as_str().unwrap().to_string(), i["times"].as_i64().unwrap())).collect();
    assert!(c == 200 && v["items"][0]["at"].as_i64() > Some(now), "{v}");
    assert_eq!(l[..2], [("Data could not be saved or read.".to_string(), 1), ("Song generation failed. Out of VRAM.".to_string(), 1)], "{v}");
    assert!(!v["items"].to_string().contains(&root.replace('\\', "\\\\")) && v["items"][0]["lines"][0]["text"].as_str().unwrap().contains("<Northstar>"), "{v}");
    assert!(v["folder"].as_str().unwrap().ends_with("logs"), "at the computer itself the folder is named: {v}");
    assert_eq!((m.get("logs/x").await.0, m.post("logs", json!({})).await.0, m.get("logs/open").await.0), (404, 405, 405));
    if !cfg!(windows) { assert_eq!(m.post("logs/open", json!({})).await.0, 409, "no window here: the path to copy"); }
    // A log that can't be read is no good week (M12).
    assert_eq!(v["unread"], json!([]));
    std::fs::remove_file(m.r.0.join("logs/gateway.log")).unwrap();
    std::fs::create_dir(m.r.0.join("logs/gateway.log")).unwrap();
    assert_eq!(m.get("logs").await.1["unread"], json!(["gateway.log"]));
    let h = m.get("health").await.1;
    assert!(h["lines"].as_array().unwrap().iter().any(|l| l["is"] == "look" && l["text"].as_str().unwrap().contains("recent errors are unknown")), "{h}");
}
/// H5 of the independent check: these came out with the names in them. The rule itself has more of them: tests\clean_cases.json.
#[tokio::test(flavor = "multi_thread")]
async fn a_bug_report_names_nobody_and_nothing_of_theirs() {
    let mut m = room_with("new", |_| {}).await;
    m.kill();
    m.env = vec![("USERPROFILE", r"D:\Users\Annabel".into()), ("USERNAME", "Annabel".into())];
    m.start();
    let lines = [r"safety copy: D:\Users\Annabel\OneDrive - Contoso\Tax 2026\notes.txt failed", r"export: E:\Annabel backups\Tax 2026\x could not be written", r"could not read D:\Users\ANNABE~1\AppData\Local\x", "error on GET /gw/code/tree?project=Divorce%20papers&path=C%3A%5CUsers%5CAnnabel%5CDocs: failed",
        "clip t1: could not remove upload Birthday at Annas.mp4", "task a1 failed: NameError: name 'gift_for_anna' is not defined", "device annabels-iphone did not answer", r"could not open D:\Divorce\letter to the judge.docx", r"could not open \\NAS\family\will.docx"];
    m.r.write("logs/gateway.log", &lines.iter().enumerate().map(|(i, l)| format!("2099-01-01 00:00:{i:02} {l}\n")).collect::<String>());
    let v = m.get("logs").await.1;
    let n: i64 = v["items"].as_array().unwrap().iter().map(|i| i["times"].as_i64().unwrap()).sum();
    let t = v["items"].to_string();
    let left: Vec<&str> = ["Anna", "anna", "ANNA", "OneDrive", "Tax", "notes", "backups", "Divorce", "%20", "%5C", "Birthday", "gift", "iphone", "judge", "NAS", "family", "will.docx"].into_iter().filter(|w| t.contains(w)).collect();
    assert!(n == lines.len() as i64 && left.is_empty(), "{left:?}: {v}");
}
