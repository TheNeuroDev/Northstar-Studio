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
/// "Context: 64K" in Manage: for this model, wherever it goes, and never more than it or the computer can hold.
#[test]
fn how_much_a_model_reads_at_once() {
    let h = Home::new();
    for f in ["A.gguf", "B.gguf"] { h.model(f); }
    h.eyes("Eyes.gguf");
    h.set("chat-model.json", json!({ "gguf": h.at("A.gguf"), "ctx": 32768, "extra_args": "--mine" }));
    let big = Some(Room { card: 48 << 30, ram: 64 << 30 });
    let most = gguf::read(Path::new(&h.at("A.gguf"))).unwrap().ctx;
    let ask = |room, path: &str, ctx: Value| length(&h.0, room, &card(), &a(json!({ "path": path, "ctx": ctx })));
    let row = |n: &str| shown(&h.0, "llm", &Uses::read(&h.0, &card()), &Shelf::default(), big).into_iter().find(|v| v["path"] == n).unwrap();
    assert_eq!((&row("A.gguf")["context"]["now"], &row("A.gguf")["context"]["text"], &row("A.gguf")["context"]["set"], &row("Eyes.gguf")["context"]), (&json!(32768), &json!("32K"), &json!(false), &Value::Null));
    assert!(row("A.gguf")["context"]["most"] == most && row("A.gguf")["context"]["choices"].as_array().unwrap().iter().all(|c| c["text"].as_str().unwrap().ends_with('K')));
    let (c, v) = ask(big, "A.gguf", json!(20_000));
    assert_eq!((c, &v["ctx"], &v["text"], &v["set"]), (200, &json!(19_968), &json!("19,968"), &json!(true)), "the engine counts in steps of 256: {v}");
    assert_eq!((&h.get("chat-model.json")["ctx"], &h.get("chat-model.json")["extra_args"], &row("A.gguf")["context"]["now"]), (&json!(19_968), &json!("--mine"), &json!(19_968)));
    // One that nothing uses yet: it takes its length along.
    assert_eq!(ask(big, "B.gguf", json!(16_384)).0, 200);
    config::use_model(&h.0, &card(), &["code"], "B.gguf", None).unwrap();
    assert_eq!((&h.get("code-model.json")["ctx"], &h.get("chat-model.json")["ctx"]), (&json!(16_384), &json!(19_968)));
    // More than it was made for, and more than this computer holds.
    let (c, v) = ask(big, "A.gguf", json!(most + 256));
    assert!(c == 409 && v["error"].as_str().unwrap().contains("made for"), "{v}");
    let h2 = gguf::read(Path::new(&h.at("A.gguf"))).unwrap();
    let tight = (1..200u64).map(|n| Room { card: 0, ram: n << 27 }).find(|r| fit::chat(*r, &h2, 0, fit::Way::usual(most)).runs == fit::Runs::No && fit::contexts(*r, &h2, 0).iter().any(|c| c.fits.runs != fit::Runs::No)).unwrap();
    let (c, v) = ask(Some(tight), "A.gguf", json!(most));
    assert!(c == 409 && v["error"].as_str().unwrap().contains("too long for this computer"), "{v}");
    assert_eq!(h.get("chat-model.json")["ctx"], 19_968, "a refusal changes nothing");
    for (path, ctx, code) in [("A.gguf", json!(100), 400), ("A.gguf", json!("64K"), 400), ("A.gguf", json!(-5), 400), ("A.gguf", json!(2048.5), 400), ("gone.gguf", json!(8192), 404), ("../config/chat-model.json", json!(8192), 404), ("Eyes.gguf", json!(8192), 409)] { assert_eq!(ask(big, path, ctx.clone()).0, code, "{path} {ctx}"); }
    assert_eq!(length(&h.0, big, &card(), &a(json!({ "path": "A.gguf" }))).0, 400);
    // null: Northstar chooses again.
    let v = ask(big, "A.gguf", Value::Null).1;
    assert!(v["set"] == false && v["ctx"] == h.get("chat-model.json")["ctx"] && row("A.gguf")["context"]["set"] == false, "{v}");
    assert_eq!((said(65_536), said(2_500), said(900)), ("64K".into(), "2,500".into(), "900".into()));
}
#[test]
fn a_label_that_a_person_gives() {
    let h = Home::new();
    h.model("A.gguf"); h.eyes("Eyes.gguf");
    for f in ["diffusion_models/p.safetensors", "vae/v.safetensors"] { h.put(&format!("image-models/{f}"), "x"); }
    let ask = |kind: &str, path: &str, l: Value| label(&h.0, &a(json!({ "kind": kind, "path": path, "label": l })));
    let of = |kind: &str, n: &str| seen(&h, kind).into_iter().find(|v| v["path"] == n).unwrap();
    assert_eq!((&of("llm", "A.gguf")["label"], &of("llm", "Eyes.gguf")["label"], &of("image", "diffusion_models/p.safetensors")["label"], &of("image", "vae/v.safetensors")["label"]), (&json!(""), &Value::Null, &json!(""), &Value::Null), "a part of a model has none");
    assert_eq!(ask("llm", "A.gguf", json!("uncensored")), (200, json!({ "ok": true, "label": "uncensored" })));
    assert_eq!(ask("image", "diffusion_models\\p.safetensors", json!("censored")).0, 200);
    assert!(of("llm", "A.gguf")["label"] == "uncensored" && of("llm", "A.gguf")["own_word"] == true && of("image", "diffusion_models/p.safetensors")["label"] == "censored");
    assert_eq!(rename(&h.0, &a(json!({ "kind": "llm", "path": "A.gguf", "to": "B" }))).0, 200);
    assert_eq!(of("llm", "B.gguf")["label"], "uncensored", "the label goes along with a new name");
    assert_eq!(ask("llm", "B.gguf", json!("")).1["label"], "");
    for (k, p, l, code) in [("llm", "B.gguf", json!("yes"), 400), ("llm", "B.gguf", json!(true), 400), ("llm", "gone.gguf", json!("censored"), 404), ("llm", "..\\config\\x", json!("censored"), 404), ("voice", "B.gguf", json!("censored"), 404), ("llm", "Eyes.gguf", json!("censored"), 409), ("image", "vae/v.safetensors", json!("censored"), 409)] { assert_eq!(ask(k, p, l).0, code, "{k} {p}"); }
    assert_eq!(ask("llm", "B.gguf", json!("censored")).0, 200);
    assert_eq!(delete(&h.0, &card(), &a(json!({ "kind": "llm", "paths": ["B.gguf"], "force": true }))).0, 200);
    h.model("B.gguf");
    assert_eq!(of("llm", "B.gguf")["label"], "", "another file of that name starts anew");
}
/// Pictures, video, audio: a list, never a part of the name.
#[test]
fn what_a_model_can_take_in() {
    let h = Home::new();
    let t = |s: &str| [(s.len() as u64).to_le_bytes().as_slice(), s.as_bytes()].concat();
    let eyes = |flags: &[(&str, u8)]| { let mut b = [b"GGUF".as_slice(), &3u32.to_le_bytes(), &0u64.to_le_bytes(), &(1 + flags.len() as u64).to_le_bytes(), &t("general.architecture"), &8u32.to_le_bytes(), &t("clip")].concat(); for (k, v) in flags { b.extend([t(k), 7u32.to_le_bytes().to_vec(), vec![*v]].concat()); } b };
    for (n, f) in [("Old one is here", eyes(&[])), ("Sees and hears too", eyes(&[("clip.has_vision_encoder", 1), ("clip.has_audio_encoder", 1)])), ("Only hears things", eyes(&[("clip.has_audio_encoder", 1)]))] { h.model(&format!("{n}.gguf")); h.put(&format!("models/{n}-mmproj.gguf"), f); }
    h.model("Plain.gguf");
    let of = |n: &str| seen(&h, "llm").into_iter().find(|v| v["path"] == n).unwrap()["takes"].clone();
    assert_eq!((of("Old one is here.gguf"), of("Sees and hears too.gguf"), of("Only hears things.gguf"), of("Plain.gguf")), (json!(["pictures"]), json!(["pictures", "audio"]), json!(["audio"]), json!([])));
    for f in ["e", "v", "p"] { h.put(&format!("image-models/diffusion_models/{f}.gguf"), "x"); }
    h.set("models.json", json!({ "profiles": { "e": { "feature": "edit", "models": { "m": "diffusion_models/e.gguf" } }, "video": { "feature": "video", "video": { "inputs": "both" }, "models": { "m": "diffusion_models/v.gguf" } }, "p": { "models": { "m": "diffusion_models/p.gguf" } } } }));
    let of = |n: &str| seen(&h, "image").into_iter().find(|v| v["path"] == n).unwrap()["takes"].clone();
    assert_eq!((of("diffusion_models/e.gguf"), of("diffusion_models/v.gguf"), of("diffusion_models/p.gguf")), (json!(["pictures"]), json!(["pictures"]), json!([])));
}
