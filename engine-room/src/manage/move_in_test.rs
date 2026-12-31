#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::*;

#[test]
fn what_may_come_into_the_gallery() {
    for ok in ["2026-12/a.png", ".thumbs/2026-12/a.png.jpg", "2026-11/part.step", "2026-11/part.py", ".thumbs/x.svg"] { assert!(fine(ok), "{ok}"); }
    for bad in ["../a.png", "a", ".trash/a.png", "2026-12/a.html", "2026-12/a.HTM", "2026-12/a.js", "gallery.jsonl", "x/run.exe", "C:/a.png", "2026-12/noend"] { assert!(!fine(bad), "{bad}"); }
    assert!(!lively("<?xml version=\"1.0\"?><svg xmlns=\"http://www.w3.org/2000/svg\"><g stroke=\"rgb(1,2,3)\"><path d=\"M0,0 L1,1\"/><text x=\"1\">one</text></g></svg>"));
    for bad in ["<svg><script>x</script></svg>", "<svg onload='x()'>", "<svg><a href=\"javascript:x\">", "<svg><foreignObject>", "<!DOCTYPE svg [<!ENTITY x \"y\">]>", "<svg>< SCRIPT >", "<svg><image href=\"http://x.test\"/>", "<svg\nonclick = 'x'>"] { assert!(lively(bad), "{bad}"); }
}
#[test]
fn only_places_inside_go_along() {
    assert!(in_place(&json!({ "fast": { "label": "Fast: 4 steps", "models": { "diffusion_model": "diffusion_models/a.gguf" }, "n": 4 } })));
    for bad in [json!("C:\\x"), json!(["d:/x"]), json!({ "a": "/x" }), json!("a/../../x"), json!("\\\\host\\x"), json!({ "/x": 1 })] { assert!(!in_place(&bad), "{bad}"); }
}
#[test]
fn a_new_name_reaches_every_place_in_an_entry() {
    let mut v = json!({ "file": "a.step", "thumb": "t.svg", "mesh": "a.json", "files": { "step": "a.step", "stl": "a.stl" }, "prompt": "a.step" });
    renamed(&mut v, &[("a.step".to_string(), "a-2.step".to_string()), ("t.svg".into(), "t-2.svg".into())].into());
    assert_eq!(v, json!({ "file": "a-2.step", "thumb": "t-2.svg", "mesh": "a.json", "files": { "step": "a-2.step", "stl": "a.stl" }, "prompt": "a.step" }));
}
