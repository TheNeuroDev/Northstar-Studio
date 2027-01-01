//! Which three are shown first, and what is said of them.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::*;

fn m(name: &str, b: f64, runs: &str, q: f64, more: Value) -> Value { let mut v = json!({ "name": name, "params_b": b, "runs": runs, "quality": q, "category": "General", "quant": "Q4_K_M", "date": "2026-10-01", "open": false, "repos": ["a/b"], "caps": [] }); for (k, x) in more.as_object().unwrap() { v[k] = x.clone(); } v }
fn tagged(l: &[Value]) -> Vec<(String, String)> { let mut r: Vec<_> = l.iter().filter(|m| m.get("tag").is_some()).map(|m| (m["tag"].as_str().unwrap().to_string(), m.get("name").or(m.get("id")).unwrap().as_str().unwrap().to_string())).collect(); r.sort(); r }
fn is(l: &[Value], want: &[(&str, &str)]) { let w: Vec<(String, String)> = want.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(); assert_eq!(tagged(l), w); }

#[test]
fn a_chat_list_gets_one_of_each() {
    let mut l = vec![m("a/Mid-9B", 9.0, "well", 84.0, json!({})), m("b/Small-4B", 4.0, "well", 70.0, json!({})), m("c/Big-32B", 32.0, "slowly", 92.0, json!({})), m("d/Huge-70B", 70.0, "no", 99.0, json!({})), m("e/Dull-27B", 27.0, "slowly", 80.0, json!({})),
        m("f/Embed-1B", 1.0, "well", 99.0, json!({ "category": "Embedding" })), m("g/Crushed-14B", 14.0, "well", 99.0, json!({ "quant": "IQ2_XS" })), m("h/Coder-9B", 9.0, "well", 90.0, json!({ "category": "Coding" })), m("i/Free-9B", 9.0, "well", 84.0, json!({ "open": true }))];
    chat(&mut l);
    is(&l, &[("large", "c/Big-32B"), ("recommended", "a/Mid-9B"), ("recommended", "i/Free-9B"), ("small", "b/Small-4B")]);
    assert_eq!((&l[0]["tag_text"], &l[1]["tag_text"], &l[2]["tag_text"]), (&json!("Recommended"), &json!("Small, but fast"), &json!("Large, but slow")));
    assert!(l.iter().filter(|m| m.get("tag").is_some()).all(|m| m["tag_why"].as_str().unwrap().len() > 20));
}
#[test]
fn nothing_is_called_slow_or_fast_that_is_not() {
    // A bigger mixture works on fewer numbers for each word than the recommended one: it isn't the slow one.
    let mut l = vec![m("a/Mid-14B", 14.0, "well", 90.0, json!({})), m("b/Mix-35B-A3B", 35.0, "well", 62.0, json!({ "moe": true })), m("c/Tiny-3B", 3.0, "slowly", 50.0, json!({}))];
    chat(&mut l);
    is(&l, &[("recommended", "a/Mid-14B")]);
    // Nobody rated these two, and they count as equally good.
    let plain = |name: &str, b: f64, more: Value| { let mut v = m(name, b, "well", 0.0, more); v.as_object_mut().unwrap().remove("quality"); v };
    let mut l = vec![plain("a/Mid-14B", 14.0, json!({ "date": "2026-11-01" })), plain("b/Mix-35B-A3B", 35.0, json!({ "moe": true }))];
    chat(&mut l);
    is(&l, &[("recommended", "a/Mid-14B")]);
    // No bigger one that is rated lower.
    let mut l = vec![m("a/Mid-9B", 9.0, "well", 84.0, json!({})), m("c/Big-32B", 32.0, "slowly", 84.0, json!({}))];
    chat(&mut l);
    is(&l, &[("recommended", "a/Mid-9B")]);
    let mut l = vec![m("a/Huge-70B", 70.0, "no", 99.0, json!({})), m("b/Less-30B", 30.0, "no", 89.0, json!({}))];
    chat(&mut l);
    is(&l, &[("closest", "b/Less-30B")]);
    chat(&mut []);
    let mut odd = vec![json!(null), json!(5), json!({}), json!({ "name": 5, "params_b": "x", "runs": "well", "quality": "NaN" })];
    chat(&mut odd); studio("image", &mut odd); studio("voice", &mut odd);
}
/// On a laptop a plain 27B, rated 31 points higher, came before all that runs well there.
#[test]
fn what_is_recommended_runs_well() {
    let mut l = vec![m("a/Mid-4B", 4.0, "well", 64.0, json!({})), m("b/Plain-27B", 27.0, "slowly", 99.0, json!({})), m("c/Mix-26B-A4B", 26.0, "slowly", 70.0, json!({ "moe": true })), m("d/Less-2B", 2.0, "well", 50.0, json!({}))];
    chat(&mut l);
    // Of the slow ones: the one that has to read a sixth as much for each word.
    is(&l, &[("large", "c/Mix-26B-A4B"), ("recommended", "a/Mid-4B"), ("small", "d/Less-2B")]);
    // Where everything is slow, the small one is not called fast.
    let mut l = vec![m("a/Mid-9B", 9.0, "slowly", 84.0, json!({})), m("b/Small-4B", 4.0, "slowly", 60.0, json!({}))];
    chat(&mut l);
    is(&l, &[("recommended", "a/Mid-9B")]);
}
#[test]
fn nobody_starts_with_an_experiment() {
    let good = |name: &str, b: f64, q: f64| m(name, b, "well", q, json!({ "known": true, "ctx": 131_072, "repos": ["unsloth/x"] }));
    let mut l = vec![good("a/Mid-9B", 9.0, 80.0), good("b/Small-4B", 4.0, 66.0), good("c/Less-2B", 2.0, 50.0), m("x/Mine-9B", 9.0, "well", 90.0, json!({ "known": false, "ctx": 131_072 })), m("a/Few-Pages-8B", 8.0, "well", 91.0, json!({ "known": true, "ctx": 4096 })),
        m("a/gsm8k-9B", 9.0, "well", 92.0, json!({ "known": true, "ctx": 131_072, "repos": ["copies/x"] })), good("a/Raw-9B-Base", 9.0, 93.0), good("a/Guardian-8B", 8.0, 94.0)];
    chat(&mut l);
    is(&l, &[("recommended", "a/Mid-9B"), ("small", "b/Small-4B")]);
    // With nothing else there, they are better than nothing.
    let mut l = vec![m("x/Mine-9B", 9.0, "well", 90.0, json!({ "known": false, "ctx": 4096 }))];
    chat(&mut l);
    is(&l, &[("recommended", "x/Mine-9B")]);
}
#[test]
fn copies_of_one_model_count_once() {
    let mut l = vec![m("x/Mid-9B-copy", 9.0, "well", 84.0, json!({})), m("a/Mid-9B", 9.0, "well", 84.0, json!({ "repos": ["a/b", "c/d"] })), m("b/Small-4B", 4.0, "well", 70.0, json!({}))];
    chat(&mut l);
    is(&l, &[("recommended", "a/Mid-9B"), ("small", "b/Small-4B")]);
}
#[test]
fn studio_goes_by_speed_detail_and_size() {
    const G: f64 = 1_073_741_824.0;
    let p = |id: &str, gb: f64, runs: &str, steps: u32, more: Value| { let mut v = json!({ "id": id, "need_gb": gb, "bytes": gb * G, "runs": runs, "steps": [1, 50, steps], "quant": "Q8_0", "open": false, "official": true, "license": "mit", "disk_ok": true, "parts": [] }); for (k, x) in more.as_object().unwrap() { v[k] = x.clone(); } v };
    let mut l = vec![p("turbo", 7.0, "well", 8, json!({})), p("light", 3.0, "well", 4, json!({ "quant": "Q4_K" })), p("slow", 12.0, "slowly", 25, json!({})), p("full", 30.0, "no", 25, json!({})), p("nospace", 6.0, "well", 4, json!({ "disk_ok": false }))];
    studio("image", &mut l);
    is(&l, &[("large", "slow"), ("recommended", "turbo"), ("small", "light")]);
    assert_eq!(takes("edit", &l[0]), json!(["pictures"]));
    // Video, music and voice have no steps to go by: the biggest that runs well.
    let mut l = vec![p("s", 2.0, "well", 0, json!({})), p("m", 6.0, "well", 0, json!({})), p("l", 14.0, "slowly", 0, json!({}))];
    studio("video", &mut l);
    is(&l, &[("large", "l"), ("recommended", "m"), ("small", "s")]);
    assert_eq!((takes("video", &json!({ "video": { "inputs": "both" } })), takes("video", &json!({ "video": { "inputs": "text" } })), takes("chat", &json!({ "caps": ["vision", "tool_use"] }))), (json!(["pictures"]), json!([]), json!(["pictures"])));
    // The makers' own order counts for upscalers, and a bigger one is not promised to be slow.
    let mut l = vec![p("x4plus", 0.06, "well", 0, json!({ "source": "github" })), p("small", 0.01, "well", 0, json!({ "source": "github" })), p("other", 0.07, "well", 0, json!({ "source": "huggingface", "official": false }))];
    studio("upscale", &mut l);
    is(&l, &[("recommended", "x4plus"), ("small", "small")]);
    let mut l = vec![p("a", 30.0, "no", 25, json!({})), p("b", 20.0, "no", 25, json!({}))];
    studio("image", &mut l);
    is(&l, &[("closest", "b")]);
}
