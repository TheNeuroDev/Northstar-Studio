//! Tiny made-up files of every kind, in the shapes of real ones: what each is, where it belongs, and that nothing else is refused.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::*;
use crate::models::gguf::tests::{Made, V, made, unseen};

/// The list of contents of a .safetensors file with these names in it.
pub fn safetensors(l: &[(&str, &[u64])]) -> Vec<u8> {
    let mut o = serde_json::Map::new();
    o.insert("__metadata__".into(), json!({ "format": "pt", "note": "double_blocks. is only said here" }));
    for (n, s) in l { o.insert((*n).into(), json!({ "dtype": "F16", "shape": s, "data_offsets": [0, 2] })); }
    let t = Value::Object(o).to_string();
    [(t.len() as u64).to_le_bytes().as_slice(), t.as_bytes(), &[0; 100]].concat()
}
fn gguf(arch: &'static str, more: &[(&str, V)]) -> Vec<u8> { Made::new(arch, more).head() }
fn pickle(l: &[&str]) -> Vec<u8> { let mut b = b"PK\x03\x04\0\0archive/data.pkl\x80\x02}q\0(".to_vec(); for n in l { b.extend([b'X', n.len() as u8, 0, 0, 0]); b.extend(n.as_bytes()); b.extend(b"q\x01ctorch._utils\n_rebuild_tensor_v2\n"); } b }
/// Name, file, what it is.
fn all() -> Vec<(&'static str, Vec<u8>, Option<Is>)> {
    let st = |l: &[(&str, &[u64])]| safetensors(l);
    vec![
        ("clip.gguf", gguf("clip", &[("vision.block_count", V::N(27))]), Some(Is::Eyes)),
        ("find.gguf", gguf("nomic-bert", &[("block_count", V::N(12)), ("context_length", V::N(2048))]), Some(Is::Finds)),
        ("find-qwen.gguf", gguf("qwen3", &[("block_count", V::N(12)), ("context_length", V::N(2048)), ("pooling_type", V::N(3))]), Some(Is::Finds)),
        ("t5.gguf", gguf("t5encoder", &[("block_count", V::N(24)), ("context_length", V::N(512))]), Some(Is::Text)),
        ("flux.gguf", gguf("flux", &[]), Some(Is::Picture)), ("zi.gguf", gguf("z_image", &[]), Some(Is::Picture)), ("wan.gguf", gguf("wan", &[]), Some(Is::Video)), ("ace.gguf", gguf("acestep-dit", &[]), Some(Is::Music)), ("say.gguf", gguf("kokoro", &[]), Some(Is::Voice)),
        ("no-word.gguf", Made::new("", &[]).add("model.diffusion_model.double_blocks.0.img_attn.qkv.weight", &[64, 64], 0).head(), Some(Is::Picture)),
        ("new.gguf", gguf("something-of-tomorrow", &[("block_count", V::N(12)), ("context_length", V::N(2048))]), Some(Is::Chat)),
        ("odd.gguf", gguf("something-odd", &[]), None),
        ("xl.safetensors", st(&[("model.diffusion_model.input_blocks.0.0.weight", &[320, 4, 3, 3]), ("model.diffusion_model.middle_block.0.in_layers.0.weight", &[1280]), ("model.diffusion_model.time_embed.0.weight", &[1280, 320]), ("first_stage_model.decoder.conv_in.weight", &[512, 4, 3, 3]), ("cond_stage_model.transformer.text_model.encoder.layers.0.mlp.fc1.weight", &[3072, 768])]), Some(Is::Picture)),
        ("flux.safetensors", st(&[("double_blocks.0.img_attn.qkv.weight", &[9216, 3072]), ("img_in.weight", &[3072, 64])]), Some(Is::Picture)),
        ("lumina.safetensors", st(&[("noise_refiner.0.attention.qkv.weight", &[1, 1]), ("context_refiner.0.attention.qkv.weight", &[1, 1]), ("x_embedder.weight", &[1, 64])]), Some(Is::Picture)),
        ("wan.safetensors", st(&[("patch_embedding.weight", &[5120, 16, 1, 2, 2]), ("blocks.0.self_attn.q.weight", &[5120, 5120])]), Some(Is::Video)),
        ("hunyuan.safetensors", st(&[("double_blocks.0.img_attn.qkv.weight", &[1, 1]), ("img_in.proj.weight", &[3072, 16, 1, 2, 2])]), Some(Is::Video)),
        ("qwen-vl.safetensors", st(&[("visual.patch_embed.proj.weight", &[1280, 3, 2, 14, 14]), ("model.embed_tokens.weight", &[1, 1]), ("model.layers.0.self_attn.q_proj.weight", &[1, 1])]), Some(Is::Text)),
        ("t5.safetensors", st(&[("encoder.block.0.layer.0.SelfAttention.q.weight", &[1, 1]), ("shared.weight", &[1, 1])]), Some(Is::Text)),
        ("ae.safetensors", st(&[("decoder.conv_in.weight", &[512, 16, 3, 3]), ("encoder.conv_in.weight", &[128, 3, 3, 3])]), Some(Is::Vae)),
        ("lora.safetensors", st(&[("lora_unet_double_blocks_0_img_attn.lora_down.weight", &[1, 1]), ("lora_unet_double_blocks_0_img_attn.lora_up.weight", &[1, 1])]), Some(Is::AddOn)),
        ("music.safetensors", st(&[("encoder.lyric_encoder.embed_tokens.weight", &[1, 1])]), Some(Is::Music)), ("voice.safetensors", st(&[("speech_emb.weight", &[1, 1]), ("tfmr.layers.0.self_attn.q_proj.weight", &[1, 1])]), Some(Is::Voice)),
        ("sharp.safetensors", st(&[("conv_first.weight", &[64, 3, 3, 3]), ("body.0.rdb1.conv1.weight", &[32, 64, 3, 3])]), Some(Is::Upscale)),
        ("who-knows.safetensors", st(&[("a", &[1]), ("b.weight", &[2])]), None),
        ("sharp.pth", pickle(&["params_ema", "conv_first.weight", "body.0.rdb1.conv1.weight"]), Some(Is::Upscale)), ("old.ckpt", pickle(&["model.diffusion_model.input_blocks.0.0.weight", "model.diffusion_model.middle_block.0.weight", "model.diffusion_model.time_embed.0.weight"]), Some(Is::Picture)), ("odd.pth", pickle(&["something.else"]), None),
    ]
}
#[test]
fn every_kind_of_file_is_known_by_what_is_in_it() {
    for (n, b, is) in all() { assert_eq!(look(n, &b), is, "{n}"); }
    for (n, m) in made().into_iter().chain(unseen()) { assert_eq!(look("x.gguf", &m.head()), Some(Is::Chat), "{n}"); }
    // Cut off anywhere, or something else altogether: no panic, and never a chat model out of nothing.
    for (n, b, is) in all().into_iter().filter(|a| a.0 != "find-qwen.gguf") { for cut in (0..b.len()).step_by(7) { let l = look(n, &b[..cut]); assert!(l.is_none() || l == is || (l != Some(Is::Chat) && l != Some(Is::AddOn)), "{n} at {cut}: {l:?}"); } }
    assert_eq!((look("a.safetensors", b""), look("a.gguf", b"GGUF"), look("a.txt", b"double_blocks.0.x"), look("a.pth", &[0x80; 300])), (None, None, None, None));
}
#[test]
fn what_is_in_the_wrong_place_says_where_it_belongs() {
    let to = |is, kind: &str, folder: &str| wrong(is, kind, folder).map(|w| w.whole());
    for (is, kind, folder, says) in [
        (Is::Picture, "llm", "", "This is an image model. Add it under Image instead."), (Is::Video, "image", "diffusion_models", "This is a video model. Add it under Video instead."), (Is::Chat, "image", "diffusion_models", "This is a chat model. Add it under Chat and Code instead."),
        (Is::Picture, "upscale", "upscale_models", "This is an image model. Add it under Image instead."), (Is::Upscale, "edit", "diffusion_models", "This is an upscaler. Add it under Upscale instead."), (Is::Vae, "video", "diffusion_models", "This is a VAE, one part of an image or video model. Add it as its VAE instead."),
        (Is::Text, "image", "vae", "This is a text encoder, one part of an image or video model. Add it as its text encoder instead."), (Is::Music, "image", "diffusion_models", "This is a music model. Music takes only the models that Northstar finds for it. Look under Music instead."),
        (Is::AddOn, "image", "diffusion_models", "This is an add-on for another model (such as a LoRA). Northstar can't use those yet."), (Is::Finds, "llm", "", "This is a model that only searches texts. It can't answer."),
    ] { assert_eq!(to(is, kind, folder).as_deref(), Some(says), "{is:?} {kind} {folder}"); }
    // A chat model is what many image models read your words with, and Edit's models look like Image's.
    for (is, kind, folder) in [(Is::Chat, "llm", ""), (Is::Eyes, "llm", ""), (Is::Chat, "image", "text_encoders"), (Is::Eyes, "edit", "text_encoders"), (Is::Text, "image", "text_encoders"), (Is::Picture, "edit", "diffusion_models"), (Is::Picture, "image", "checkpoints"), (Is::Vae, "video", "vae"), (Is::Upscale, "upscale", "upscale_models"), (Is::Video, "video", "diffusion_models")] { assert_eq!(to(is, kind, folder), None, "{is:?} {kind} {folder}"); }
    // The place that is offered is right in turn.
    for is in [Is::Chat, Is::Eyes, Is::Finds, Is::Picture, Is::Video, Is::Text, Is::Vae, Is::Upscale] { for kind in ["llm", "image", "edit", "video", "upscale"] { for folder in ["", "diffusion_models", "text_encoders", "vae", "upscale_models"] { if let Some(Wrong { to: Some((k, f, _)), .. }) = wrong(is, kind, folder) { assert_eq!(wrong(is, k, f), None, "{is:?}: {kind} {folder} -> {k} {f}"); } } } }
    let v = answer("x.gguf", &gguf("flux", &[]), "llm", "");
    assert_eq!(v, json!({ "ok": false, "is": "image", "say": "This is an image model.", "to": { "kind": "image", "folder": "diffusion_models", "label": "Add it under Image" } }));
    assert_eq!((answer("x.gguf", &gguf("flux", &[]), "edit", "diffusion_models"), answer("x.onnx", b"????", "image", "vae")), (json!({ "ok": true, "is": "image" }), json!({ "ok": true, "is": null })));
}
/// However such a file came there: it is never made the model in use.
#[test]
fn a_wrong_file_is_never_chosen() {
    use crate::models::config::{tests::{Home, card}, use_model, use_upscaler};
    let h = Home::new();
    h.model("Good.gguf");
    h.set("chat-model.json", json!({ "gguf": h.at("Good.gguf") }));
    h.put("models/Pictures.gguf", gguf("flux", &[]));
    h.put("image-models/upscale_models/up.pth", pickle(&["something.else"]));
    h.put("image-models/upscale_models/wrong.safetensors", safetensors(&[("double_blocks.0.img_attn.qkv.weight", &[1, 1])]));
    let no = use_model(&h.0, &card(), &["chat", "code"], "Pictures.gguf", None).unwrap_err();
    assert_eq!((no.as_str(), h.get("chat-model.json"), h.0.join("config/code-model.json").exists()), ("This is an image model. Chat and Code can't use it.", json!({ "gguf": h.at("Good.gguf") }), false));
    assert_eq!(use_upscaler(&h.0, "upscale_models/up.pth").unwrap(), "up");
    assert_eq!(use_upscaler(&h.0, "upscale_models/wrong.safetensors").unwrap_err(), (409, "This is an image model. Upscale can't use it.".into()));
    assert_eq!(h.get("models.json")["ui"]["upscaler"], "up");
}
