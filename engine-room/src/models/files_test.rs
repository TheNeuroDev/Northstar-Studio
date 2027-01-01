//! The list in Manage, and what can be done with a model there. Everything in here is made up.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::*;
use crate::models::config::tests::{Home, card};

fn seen(h: &Home, kind: &str) -> Vec<Value> { shown(&h.0, kind, &Uses::read(&h.0, &card()), &Shelf::default(), None) }
fn a(v: Value) -> Map<String, Value> { v.as_object().unwrap().clone() }

#[test]
fn what_uses_which_file() {
    let h = Home::new();
    for f in ["A.gguf", "A.gguf.done", "B-00001-of-00002.gguf", "B-00002-of-00002.gguf", "C.gguf", "C.gguf.part"] { h.model(f); }
    h.eyes("Eyes.gguf");
    h.set("chat-model.json", json!({ "gguf": h.at("a.GGUF").replace("a.GGUF", "A.gguf"), "mmproj": h.at("Eyes.gguf") }));
    h.set("code-model.json", json!({ "gguf": h.at("B-00001-of-00002.gguf") }));
    let l = seen(&h, "llm");
    let row = |n: &str| l.iter().find(|v| v["path"] == n).cloned().unwrap_or_else(|| panic!("{n}: {l:?}"));
    assert_eq!(l.len(), 4);
    assert_eq!((&row("A.gguf")["used"], &row("Eyes.gguf")["used"], &row("Eyes.gguf")["vision"], &row("B-00001-of-00002.gguf")["used"], &row("B-00001-of-00002.gguf")["parts"], &row("C.gguf")["complete"], &row("B-00001-of-00002.gguf")["complete"]), (&json!(["Chat"]), &json!(["Chat (vision)"]), &json!(true), &json!(["Code"]), &json!(2), &json!(false), &json!(true)));
    let label = |n: &str, r| shown(&h.0, "llm", &Uses::read(&h.0, &card()), &Shelf::default(), Some(r)).into_iter().find(|v| v["path"] == n).unwrap();
    let big = Room { card: 48 << 30, ram: 64 << 30 };
    assert!(label("A.gguf", big)["runs"] == "well" && !label("A.gguf", big)["why"].as_str().unwrap().is_empty() && label("A.gguf", Room { card: 0, ram: 6 << 30 })["runs"] == "no", "the label comes from the model's own file");
    assert!(["Eyes.gguf", "C.gguf"].iter().all(|n| label(n, big)["runs"].is_null()), "no model, or not all of it");
    for f in ["d/a.safetensors", "vae/v.safetensors", "d/old.safetensors", "upscale_models/up.pth", "upscale_models/up.pth.done", "d/e.gguf", "d/readme.txt"] { h.put(&format!("image-models/{f}"), "x"); }
    h.set("models.json", json!({ "profiles": { "turbo": { "label": "Turbo", "models": { "m": "d/a.safetensors", "vae": "vae/v.safetensors" } }, "ed": { "label": "Ed", "feature": "edit", "models": { "m": "d/e.gguf", "vae": "vae/v.safetensors" } }, "old": { "label": "Old", "models": { "m": "d/old.safetensors" } } }, "ui": { "picker": ["fast", "Fast one", ""], "alias": { "fast": "turbo" }, "upscaler": "up" } }));
    let l = seen(&h, "image");
    let used = |n: &str| l.iter().find(|v| v["path"] == n).unwrap()["used"].clone();
    // A list of one row is the row itself, as Windows PowerShell writes it. What no button of the page leads to isn't in use.
    assert_eq!((used("d/a.safetensors"), used("d/old.safetensors"), used("d/e.gguf"), used("upscale_models/up.pth")), (json!(["Image: Turbo (Fast one)"]), json!([]), json!(["Image: Ed (Edit)"]), json!(["Upscale"])));
    assert_eq!((used("vae/v.safetensors"), l.len()), (json!(["Image: Ed (Edit)", "Image: Turbo (Fast one)"]), 5));
}
#[test]
fn another_name_for_a_split_model_reaches_chat_too() {
    let h = Home::new();
    for f in ["B-00001-of-00002.gguf", "B-00002-of-00002.gguf", "B-00001-of-00002.gguf.done", "B-00002-of-00002.gguf.done", "Other.gguf"] { h.model(f); }
    h.set("chat-model.json", json!({ "gguf": h.at("B-00001-of-00002.gguf"), "name": "B" }));
    let ask = |to: &str| rename(&h.0, &a(json!({ "kind": "llm", "path": "B-00001-of-00002.gguf", "to": to })));
    assert_eq!(ask("Other").0, 200, "another kind of name: it stays split");
    assert_eq!(rename(&h.0, &a(json!({ "kind": "llm", "path": "Other-00001-of-00002.gguf", "to": "New one.gguf" }))), (200, json!({ "ok": true, "path": "New one-00001-of-00002.gguf" })));
    let c = h.get("chat-model.json");
    assert_eq!((&c["gguf"], &c["name"]), (&json!(h.at("New one-00001-of-00002.gguf")), &json!("New one")), "review problem 236");
    assert!(h.0.join("models/New one-00002-of-00002.gguf.done").exists());
    for (path, to, code) in [("Other.gguf", "", 400), ("Other.gguf", "..", 400), ("gone.gguf", "x", 404), ("../config/chat-model.json", "x", 404)] { assert_eq!(rename(&h.0, &a(json!({ "kind": "llm", "path": path, "to": to }))).0, code, "{path} {to}"); }
    h.model("Third.gguf");
    assert_eq!(rename(&h.0, &a(json!({ "kind": "llm", "path": "Third.gguf", "to": "Other" }))).0, 409);
}
#[test]
fn a_picture_model_with_odd_letters_keeps_its_place() {
    let h = Home::new();
    h.put("image-models/d/It's & more.safetensors", "x");
    h.put("image-models/upscale_models/up.pth", "x");
    h.put("config/models.json", r#"{"profiles": {"p": {"label": "P", "models": {"m": "d/It\u0027s \u0026 more.safetensors"}}}, "ui": {"upscaler": "up"}, "note": "d/It's fine"}"#);
    assert_eq!(rename(&h.0, &a(json!({ "kind": "image", "path": "d/It's & more.safetensors", "to": "It's new & fine" }))).0, 200);
    assert_eq!(rename(&h.0, &a(json!({ "kind": "image", "path": "upscale_models/up.pth", "to": "sharper.pth" }))).0, 200);
    let c = h.get("models.json");
    assert_eq!((&c["profiles"]["p"]["models"]["m"], &c["ui"]["upscaler"], &c["note"]), (&json!("d/It's new & fine.safetensors"), &json!("sharper"), &json!("d/It's fine")), "review problem 269");
}
/// "Use for Upscale": your own file, and the engine then really runs with it, not with the first one in the folder.
#[test]
fn your_own_upscaler() {
    let h = Home::new();
    for f in ["another.pth", "another.pth.done", "mine.pth", "mine.pth.done", "copied.SAFETENSORS", "half.pth", "half.pth.part", "note.txt", "in/deep.pth"] { h.put(&format!("image-models/upscale_models/{f}"), "x"); }
    h.put("image-models/vae/v.safetensors", "x");
    let use_ = |p: &str| take(&h.0, &card(), &a(json!({ "role": "upscale", "path": p })));
    let runs = || (spec::upscaler(&h.0, &Models::read(&h.0).unwrap()).unwrap().unwrap(), Uses::read(&h.0, &card()).upscaler);
    assert_eq!(runs().0, "another", "nobody chose: the first one");
    assert_eq!(use_("upscale_models/mine.pth"), (200, json!({ "ok": true, "role": "upscale", "name": "mine" })));
    assert_eq!((runs(), h.get("models.json")["ui"]["upscaler"].clone()), (("mine".into(), "mine".into()), json!("mine")));
    for p in ["upscale_models/half.pth", "upscale_models/note.txt", "upscale_models/gone.pth", "upscale_models/in/deep.pth", "vae/v.safetensors", "upscale_models/../vae/v.safetensors", "../config/models.json", "", "mine.pth"] { assert_eq!(use_(p).0, 404, "{p}"); }
    assert_eq!(runs().0, "mine", "what is refused changes nothing");
    assert_eq!((use_("upscale_models\\copied.SAFETENSORS").0, runs().0.as_str()), (200, "copied"), "a file that you copied in yourself, too");
    assert_eq!(rename(&h.0, &a(json!({ "kind": "image", "path": "upscale_models/copied.SAFETENSORS", "to": "better" }))).0, 200);
    assert_eq!(runs().0, "better", "and it stays the one after a new name");
    assert_eq!(take(&h.0, &card(), &a(json!({ "role": "freefall", "path": "x" }))).0, 400);
}
#[test]
fn delete_asks_before_it_takes_what_is_in_use() {
    let h = Home::new();
    for f in ["A.gguf", "A.gguf.done", "B-00001-of-00002.gguf", "B-00002-of-00002.gguf"] { h.model(f); }
    h.set("chat-model.json", json!({ "gguf": h.at("A.gguf") }));
    assert_eq!(delete(&h.0, &card(), &a(json!({ "kind": "llm", "paths": ["A.gguf", "B-00001-of-00002.gguf"] }))), (409, json!({ "error": "in-use", "used": [{ "path": "A.gguf", "used": ["Chat"] }] })));
    assert_eq!(delete(&h.0, &card(), &a(json!({ "kind": "llm", "paths": ["A.gguf", "B-00001-of-00002.gguf"], "force": true }))).1["deleted"].as_array().unwrap().len(), 2);
    assert_eq!(std::fs::read_dir(h.0.join("models")).unwrap().count(), 0);
    for v in [json!({ "kind": "llm", "paths": ["../config/chat-model.json"] }), json!({ "kind": "config", "paths": ["chat-model.json"] }), json!({ "kind": "llm" }), json!({ "kind": "llm", "paths": [""] })] { assert_eq!(delete(&h.0, &card(), &a(v)).0, 404); }
    assert!(h.0.join("config/chat-model.json").exists());
}
#[test]
fn the_voices_from_setup_are_listed_and_go_one_by_one() {
    let h = Home::new();
    for v in ["turbo", "many"] { h.put(&format!("audio/voice/models/{v}/m.safetensors"), "12345"); }
    h.set("voice.json", json!({ "dir": "turbo" }));
    let own = others(&h.0).into_iter().find(|o| o.0 == "voice").unwrap();
    assert!(own.2.ends_with("audio/voice/models") && chosen(&h.0, "voice") == "turbo", "review problem 67");
    let del = |v: Value, on: bool| delete_part(&h.0, &a(v), |k| on && k == "voice").0;
    assert_eq!((del(json!({ "key": "voice", "dir": "many" }), true), del(json!({ "key": "voice", "dir": "many" }), false), h.0.join("audio/voice/models/turbo/m.safetensors").exists()), (409, 200, true));
    for v in [json!({ "key": "voice", "dir": ".." }), json!({ "key": "voice", "dir": "turbo/.." }), json!({ "key": "voice", "dir": "" }), json!({ "key": "config", "dir": "x" })] { assert!(matches!(del(v.clone(), false), 400 | 404), "{v}"); }
    #[cfg(unix)]
    { std::os::unix::fs::symlink(&h.0, h.0.join("audio/voice/models/turbo/away")).unwrap(); assert_eq!(del(json!({ "key": "voice", "dir": "turbo" }), false), 409); }
}
/// What nobody knows of a model its owner can say. It stays with the model, whatever that is called, and only with it.
#[test]
fn your_own_label() {
    let h = Home::new();
    for f in ["Mine.gguf", "Copied.gguf", "Half.gguf", "Half.gguf.part", "Split-00001-of-00002.gguf", "Split-00002-of-00002.gguf"] { h.model(f); }
    h.put("models/Mine.gguf.done", crate::models::mark("abc", "somebody/Thing"));
    h.model("Plain.gguf");
    h.put("models/Plain.gguf.done", crate::models::mark("", "Qwen/Plain"));
    h.eyes("Mine-mmproj.gguf");
    for f in ["diffusion_models/p.gguf", "vae/v.safetensors", "upscale_models/u.pth"] { h.put(&format!("image-models/{f}"), "x"); }
    let of = |kind: &str, p: &str| seen(&h, kind).into_iter().find(|v| v["path"] == p).map(|v| (v["open"].clone(), v["label"].as_str().unwrap().to_string())).unwrap();
    let say = |v: Value| say_of(&h.0, &a(v)).0;
    assert_eq!((of("llm", "Mine.gguf"), of("llm", "Plain.gguf"), of("llm", "Mine-mmproj.gguf"), of("image", "diffusion_models/p.gguf"), of("image", "vae/v.safetensors"), of("image", "upscale_models/u.pth")), ((json!(null), "none".into()), (json!(false), "known".into()), (json!(null), "".into()), (json!(null), "none".into()), (json!(null), "".into()), (json!(null), "".into())));
    for (p, y) in [("Mine.gguf", true), ("Copied.gguf", false), ("Split-00001-of-00002.gguf", true)] { assert_eq!(say(json!({ "kind": "llm", "paths": [p], "open": y })), 200, "{p}"); assert_eq!(of("llm", p), (json!(y), "yours".into())); }
    assert_eq!((say(json!({ "kind": "image", "paths": ["diffusion_models/p.gguf"], "open": false })), of("image", "diffusion_models/p.gguf")), (200, (json!(false), "yours".into())));
    // What the mark says besides is as it was, and the label goes along with a new name.
    assert_eq!(std::fs::read_to_string(h.0.join("models/Mine.gguf.done")).unwrap(), "abc\nsomebody/Thing\nuncensored");
    assert_eq!(rename(&h.0, &a(json!({ "kind": "llm", "path": "Mine.gguf", "to": "Other" }))).0, 200);
    assert_eq!((of("llm", "Other.gguf"), crate::models::from(&h.0.join("models/Other.gguf"))), ((json!(true), "yours".into()), vec!["somebody/Thing".to_string()]));
    assert_eq!((say(json!({ "kind": "llm", "paths": ["Other.gguf"], "open": null })), of("llm", "Other.gguf"), std::fs::read_to_string(h.0.join("models/Other.gguf.done")).unwrap()), (200, (json!(null), "none".into()), "abc\nsomebody/Thing".into()));
    assert_eq!(delete(&h.0, &card(), &a(json!({ "kind": "llm", "paths": ["Copied.gguf"] }))).0, 200);
    h.model("Copied.gguf");
    assert_eq!(of("llm", "Copied.gguf").1, "none", "another model of that name starts anew");
    // No mark for half a file, and none anywhere else.
    assert!(say(json!({ "kind": "llm", "paths": ["Half.gguf"], "open": true })) == 409 && !h.0.join("models/Half.gguf.done").exists());
    for v in [json!({ "kind": "llm", "paths": ["../config/x.gguf"], "open": true }), json!({ "kind": "config", "paths": ["Mine.gguf"], "open": true }), json!({ "kind": "image", "paths": ["vae/v.safetensors"], "open": true }), json!({ "kind": "llm", "paths": [], "open": true }), json!({ "kind": "llm", "paths": ["Other.gguf", "gone.gguf"], "open": true }), json!({ "kind": "llm", "paths": ["Half.gguf.part"], "open": true })] { assert_eq!(say(v.clone()), 404, "{v}"); }
    assert_eq!((say(json!({ "kind": "llm", "paths": ["Other.gguf"] })), say(json!({ "kind": "llm", "paths": ["Other.gguf"], "open": "yes" })), of("llm", "Other.gguf").1.as_str()), (400, 400, "none"));
}
/// A small label beside each model: only on what answers or draws, and only where it is known.
#[test]
fn the_list_says_censored_or_not_and_what_a_model_takes() {
    let h = Home::new();
    for (f, from) in [("Plain.gguf", "Qwen/Plain somebody/Plain-GGUF"), ("Free-abliterated.gguf", ""), ("Nobody knows.gguf", "")] { h.model(f); h.put(&format!("models/{f}.done"), crate::models::mark("", from)); }
    h.eyes("Plain-mmproj.gguf");
    for f in ["diffusion_models/c-Q8_0.gguf", "diffusion_models/z-Q8_0.gguf", "text_encoders/t.safetensors", "vae/uncensored.safetensors"] { h.put(&format!("image-models/{f}"), "x"); h.put(&format!("image-models/{f}.done"), crate::models::mark("", "leejet/it")); }
    h.set("models.json", json!({ "profiles": { "c": { "label": "C", "recipe": "chroma", "models": { "m": "diffusion_models/c-Q8_0.gguf", "t": "text_encoders/t.safetensors" } } } }));
    let of = |k: &str| seen(&h, k).iter().map(|v| (v["path"].as_str().unwrap().to_string(), v["open"].clone())).collect::<Vec<_>>();
    assert_eq!(of("llm"), [("Free-abliterated.gguf", json!(true)), ("Nobody knows.gguf", json!(null)), ("Plain-mmproj.gguf", json!(null)), ("Plain.gguf", json!(false))].map(|(a, b)| (a.to_string(), b)));
    assert_eq!(of("image"), [("diffusion_models/c-Q8_0.gguf", json!(true)), ("diffusion_models/z-Q8_0.gguf", json!(false)), ("text_encoders/t.safetensors", json!(null)), ("vae/uncensored.safetensors", json!(null))].map(|(a, b)| (a.to_string(), b)));
    // Somebody copied an image model into Chat's folder: it is no model for Chat, and the row says so.
    h.put("models/Zed.gguf", crate::models::gguf::tests::Made::new("flux", &[]).head());
    assert_eq!(seen(&h, "llm").iter().map(|v| v["odd"].clone()).collect::<Vec<_>>(), [json!(null), json!(null), json!(null), json!(null), json!("This is an image model.")]);
    let e = seen(&h, "llm").into_iter().find(|v| v["vision"] == true).unwrap();
    assert_eq!((&e["images"], &e["sound"]), (&json!(true), &json!(false)));
}
#[test]
fn a_model_in_use_says_its_length_and_what_else_there_is() {
    let h = Home::new();
    for f in ["A.gguf", "B.gguf"] { h.model(f); }
    h.set("chat-model.json", json!({ "gguf": h.at("A.gguf"), "ctx": 65_536 }));
    let of = |n: &str, card: u64| shown(&h.0, "llm", &Uses::read(&h.0, &crate::models::config::tests::card()), &Shelf::default(), Some(Room { card: card << 30, ram: 32 << 30 })).into_iter().find(|v| v["path"] == n).unwrap()["length"].clone();
    assert!(of("B.gguf", 12).is_null(), "nobody uses it");
    let l = of("A.gguf", 12);
    assert_eq!((&l["now"], &l["chosen"], &l["auto"]), (&json!([{ "role": "Chat", "ctx": 65_536 }]), &json!(false), &json!(65_536)));
    let runs = |l: &Value| l["choices"].as_array().unwrap().iter().map(|c| (c["ctx"].as_u64().unwrap(), c["runs"].as_str().unwrap().to_string())).collect::<Vec<_>>();
    assert_eq!(runs(&l).iter().map(|c| c.0).collect::<Vec<_>>(), [8_192, 16_384, 32_768, 65_536, 131_072], "up to what it was made for");
    assert!(runs(&l)[0].1 == "well" && runs(&l)[4].1 == "slowly", "the long ones don't fit a 12 GB card: {l}");
    h.set("code-model.json", json!({ "gguf": h.at("A.gguf"), "ctx": 32_768 }));
    let l = of("A.gguf", 12);
    assert_eq!((l["now"].as_array().unwrap().len(), runs(&l)[0].0), (2, 16_384), "Code can't work with less");
    assert_eq!(length(&h.0, &card(), &a(json!({ "path": "A.gguf", "ctx": 16_384 }))).0, 200);
    let l = of("A.gguf", 12);
    assert_eq!((&l["chosen"], &l["auto"], &l["now"][1]["ctx"]), (&json!(true), &json!(65_536), &json!(16_384)));
    assert_eq!((length(&h.0, &card(), &a(json!({ "path": "A.gguf", "ctx": "x" }))).0, length(&h.0, &card(), &a(json!({ "path": "B.gguf", "ctx": 16_384 }))).0, length(&h.0, &card(), &a(json!({ "path": "A.gguf", "ctx": 0 }))).0), (400, 409, 200));
    assert_eq!((h.get("chat-model.json")["ctx"].clone(), h.get("code-model.json")["ctx"].clone()), (json!(65_536), json!(32_768)));
}
