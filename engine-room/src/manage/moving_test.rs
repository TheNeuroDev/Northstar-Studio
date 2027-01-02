#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::*;

fn choice(f: &str, n: &str) -> Choice { portable().find(|c| c.file == f && c.name == n).unwrap() }
#[test]
fn a_setting_goes_along_only_when_somebody_chose_it() {
    for c in portable() { assert!(!c.start.is_null() && c.untouched(None) && c.untouched(Some(&c.start)) && c.fits(&c.start), "{} {}", c.file, c.name); }
    let b = choice("northstar.json", "brand");
    assert!(b.untouched(Some(&json!({ "appName": "Northstar", "accent": "" }))) && !b.untouched(Some(&json!({ "appName": "Mine" }))));
    let price = choice("electricity.json", "price_c");
    assert!(price.untouched(Some(&serde_json::from_str("25.0").unwrap())) && !price.untouched(Some(&json!(25.1))));
    assert!(choice("northstar.json", "startView").untouched(Some(&json!(""))));
}
/// What a file may not bring: another kind of value, a place, an address, something long.
#[test]
fn a_value_is_what_it_should_be_or_stays_out() {
    let no = |f: &str, n: &str, v: Value| assert!(!choice(f, n).fits(&v), "{f} {n}: {v}");
    no("northstar.json", "startView", json!("..\\x"));
    no("northstar.json", "startView", json!("x".repeat(101)));
    no("northstar.json", "bodyMaxMb", json!(-1));
    no("northstar.json", "bodyMaxMb", json!("64"));
    no("northstar.json", "bodyMaxMb", json!(1_000_000));
    no("northstar.json", "brand", json!({ "appName": "A", "script": "x" }));
    no("search.json", "engines", json!(["http://x.test"]));
    no("notify.json", "quiet", json!({ "on": "yes" }));
    no("code-settings.json", "websearch", Value::Null);
    // The switches that open something are not in the list at all.
    for (f, n) in [("code-settings.json", "bash"), ("code-settings.json", "fence"), ("code-settings.json", "admin"), ("code-settings.json", "webfetch_ask"), ("code-settings.json", "mcp"), ("code-settings.json", "folders"), ("northstar.json", "publicHost"), ("northstar.json", "allowedTailnetUsers"), ("northstar.json", "allowTailnetFromThisPC"), ("paths.json", "data"), ("engine-room.json", "door"), ("login.json", "password"), ("northstar.json", "allowOtherWindowsUsers"), ("northstar.json", "ownerOnlySwitches"), ("northstar.json", "downloadAllowLan"), ("notify.json", "topic"), ("notify.json", "server"), ("search.json", "proxy"), ("search.json", "route")] { assert!(portable().all(|c| c.file != f || c.name != n), "{f} {n}"); }
}
#[test]
fn pictures_go_out_and_come_back() {
    let raw: Vec<u8> = (0..2000u32).map(|i| (i % 251) as u8).collect();
    let url = format!("data:image/png;base64,{}", B64.encode(&raw));
    let was = json!({ "a": [url, "small", format!("{PICTURE}not one"), "data:image/png;base64,QUJD"], "b": { "c": url, "d": format!("{}=", url.trim_end_matches('=')) } });
    let mut v = was.clone();
    let mut out = std::collections::HashMap::new();
    lift(&mut v, &mut |n, b| { out.insert(n.to_string(), b.to_vec()); Ok(()) }).unwrap();
    assert_eq!((out.len(), v["a"][0].as_str().unwrap()), (1, format!("{PICTURE}chats/pictures/{}.png|data:image/png;base64,", crate::sha256_hex(&raw)).as_str()));
    put_back(&mut v, &mut |n| Ok(out[n].clone())).unwrap();
    assert_eq!(v, was);
    for bad in ["no name", "chats/c_x.json|data:", "../x|y"] { assert!(put_back(&mut json!(format!("{PICTURE}{bad}")), &mut |_| Ok(Vec::new())).is_err(), "{bad}"); }
}
#[test]
fn sizes_in_words() { assert_eq!((size(0), size(1), size(1_500_000), size(22_100_000_000)), ("1 MB".into(), "1 MB".into(), "2 MB".into(), "22.1 GB".into())); }
