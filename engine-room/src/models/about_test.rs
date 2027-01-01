//! What is said of made-up files that are here already, and what is left unsaid.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::*;
use crate::models::{config::tests::Home, find::studio_rules, gguf::tests::{Made, V}, mark, repo_of};

fn model(l: &[(&str, &'static str)]) -> Vec<u8> { let mut m = Made::new("qwen3", &[("block_count", V::N(2)), ("context_length", V::N(4096))]); m.kv.extend(l.iter().map(|(k, v)| (format!("general.{k}"), V::T(v)))); m.head() }
const QWEN: [(&str, &str); 2] = [("name", "Qwen3 8B"), ("base_model.0.repo_url", "https://huggingface.co/Qwen/Qwen3-8B")];

#[test]
fn censored_or_not_only_where_it_is_known() {
    let h = Home::new();
    let o = Open::new(&studio_rules(&h.0));
    let is = |file: &str, kv: &[(&str, &'static str)], from: &str| { h.put(&format!("models/{file}"), model(kv)); h.put(&format!("models/{file}.done"), mark("", from)); chat(&o, &h.0.join("models").join(file)).open };
    // It came through Northstar, which knew whose it is.
    assert_eq!(is("Fresh.gguf", &[], "google/gemma-x maker/gemma-x-GGUF"), Some(false));
    assert_eq!((is("Fresh.gguf", &[], "maker/Thing-abliterated-GGUF"), is("Fresh.gguf", &[], "huihui-ai/Thing")), (Some(true), Some(true)));
    assert_eq!(is("Fresh.gguf", &[], "maker/Thing"), None, "a maker that nobody knows");
    // Somebody's own file: what its maker wrote into it. Packed again by others, but nothing else.
    for f in ["Qwen3-8B-Q4_K_M.gguf", "Qwen3-8B.i1-IQ4_XS.gguf", "Qwen3-8B.Q8_0.gguf", "qwen3-8b-instruct-UD-Q4_K_XL.gguf"] { assert_eq!(is(f, &QWEN, ""), Some(false), "{f}"); }
    assert_eq!(is("gemma-3-12b-it-Q4_K_M.gguf", &[("name", "Gemma 3 12b It"), ("organization", "Google"), ("finetune", "it")], ""), Some(false));
    for (f, kv) in [("Qwen3-8B-Heretic-Q4_K_M.gguf", &QWEN[..]), ("My own.gguf", &[("name", "Thing Uncensored")]), ("My own.gguf", &[("finetune", "abliterated")]), ("My own.gguf", &[("organization", "TheDrummer")]), ("My own.gguf", &[("base_model.0.name", "Thing Decensored")])] { assert_eq!(is(f, kv, ""), Some(true), "{f} {kv:?}"); }
    // A fine-tune names the original too. Nobody knows what it does: no label.
    for (f, kv) in [("Storyteller-8B.gguf", &QWEN[..]), ("Qwen3-8B-Storyteller.gguf", &QWEN[..]), ("Qwen3-8B.gguf", &[("name", "Storyteller 8B"), QWEN[1]]), ("Qwen3-8B.gguf", &[("finetune", "storyteller"), QWEN[0], QWEN[1]]), ("Qwen3-8B.gguf", &[]), ("x.gguf", &[("organization", "Qwen")])] { assert_eq!(is(f, kv, ""), None, "{f} {kv:?}"); }
    let pic = |file: &str, from: &str| { h.put(&format!("image-models/{file}"), "x"); h.put(&format!("image-models/{file}.done"), mark("ab", from)); picture(&o, &h.0.join("image-models").join(file)) };
    assert_eq!((pic("d/p-Q8_0.gguf", "leejet/Z-Image-Turbo-GGUF"), pic("d/q.gguf", ""), pic("d/nsfw-mix.safetensors", ""), pic("d/r.gguf", "somebody/mix")), (Some(false), None, Some(true), None));
}
#[test]
fn what_it_takes_besides_text() {
    let h = Home::new();
    let o = Open::new(&studio_rules(&h.0));
    let eyes = |kv: &[(&str, V)]| { h.put("models/e.gguf", Made::new("clip", kv).head()); let a = chat(&o, &h.0.join("models/e.gguf")); (a.images, a.sound) };
    let y = || V::Yes1;
    assert_eq!((eyes(&[]), eyes(&[("has_vision_encoder", y())]), eyes(&[("has_audio_encoder", y())]), eyes(&[("has_vision_encoder", y()), ("has_audio_encoder", y())])), ((true, false), (true, false), (false, true), (true, true)));
    let mut m = Made::new("qwen3", &[("block_count", V::N(2))]);
    assert!(!{ h.put("models/m.gguf", m.head()); chat(&o, &h.0.join("models/m.gguf")).video });
    m.kv.push(("general.tags".into(), V::Tags(&["text-generation", "video-text-to-text"])));
    h.put("models/v.gguf", m.head());
    assert!(chat(&o, &h.0.join("models/v.gguf")).video);
}
#[test]
fn whose_a_file_is_comes_from_its_link() {
    for (u, r) in [("https://huggingface.co/maker/Thing-GGUF/resolve/main/a.gguf?download=true", Some("maker/Thing-GGUF")), ("https://modelscope.cn/models/maker/Thing/resolve/master/a.gguf", Some("maker/Thing")), ("https://models.example/secret/key/a.gguf", None), ("https://huggingface.co/only", None), ("https://huggingface.co/a b/c", None)] { assert_eq!(repo_of(u).as_deref(), r, "{u}"); }
    let h = Home::new();
    for (mark, is) in [("", vec![]), ("abc", vec![]), ("abc\na/b c/d", vec!["a/b", "c/d"]), ("\na/b", vec!["a/b"])] { h.put("models/x.gguf.done", mark); assert_eq!(from(&h.0.join("models/x.gguf")), is, "{mark:?}"); }
}
