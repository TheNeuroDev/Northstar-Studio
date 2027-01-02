//! tests\clean_cases.json, which the page's own rule has to fulfil too (tests\clean_test.js).
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]
use super::*;
use serde_json::json;

#[test]
fn nothing_of_the_persons_is_left() {
    let c: Value = serde_json::from_str(include_str!("../../../tests/clean_cases.json")).unwrap();
    let (is, t) = (&c["computer_is"], |v: &Value| v.as_str().unwrap().to_string());
    let words = is["you"].as_array().unwrap().iter().map(|y| (t(y), "<you>")).chain([(t(&is["computer"]), "<this computer>"), (String::new(), "<you>"), ("x".into(), "<you>")]).collect();
    let n = Names::new(&[t(&is["root"]), t(&is["home"])], words);
    let (mut bad, mut all) = (Vec::new(), 0);
    for l in ["both", "computer"] { for x in c[l].as_array().unwrap() { all += 1; let got = n.out_of(x[0].as_str().unwrap()); if got != x[1] { bad.push(format!("{}\n    want {}\n    got  {got}", x[0], x[1])); } } }
    assert!(bad.is_empty() && all > 40, "{} of {all}:\n{}", bad.len(), bad.join("\n"));
}
#[test]
fn the_names_of_this_computer_are_known() {
    let n = Names::of(Path::new("/srv/northstar"), "someone@example.test");
    let t = n.out_of(&format!("/srv/northstar/logs of someone@example.test on {} failed", platform::name()));
    assert!(t.starts_with("<Northstar>/logs of <you> on ") && (platform::name() == "this computer" || platform::name() == "localhost" || !t.contains(&platform::name())), "{t}");
}
#[test]
fn somebody_else_gets_no_folder() {
    let mut v = json!({ "path": r"D:\Tax 2026\x", "home": "/srv/n", "details": "Traceback", "n": 5, "url": "https://github.com/a/b", "name": "D:", "is": "Chat and Code", "at": "/gw/models/use",
        "l": [{ "text": r"D:\Users\Ann\sd links to another location.", "more": "/srv/data/x y/z" }, r"\\NAS\x", null, true, "/home/ann"] });
    bare(&mut v, &["/srv/n".into(), "/srv/data".into()]);
    assert_eq!(v, json!({ "path": "", "home": "", "details": "", "n": 5, "url": "https://github.com/a/b", "name": "D:", "is": "Chat and Code", "at": "/gw/models/use",
        "l": [{ "text": "<a file> links to another location.", "more": "" }, "", null, true, ""] }));
}
