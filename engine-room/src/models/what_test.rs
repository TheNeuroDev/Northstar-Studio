//! What a file is, told from its own list of contents. All of them are made up, with the names that such models really use.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::*;
use crate::models::gguf::tests::{Made, V, made};

fn st(names: &[&str]) -> Vec<u8> {
    let l: Vec<String> = names.iter().map(|n| format!("\"{n}\":{{\"dtype\":\"F16\",\"shape\":[1],\"data_offsets\":[0,2]}}")).collect();
    let t = format!("{{\"__metadata__\":{{\"format\":\"pt\"}},{}}}", l.join(","));
    [(t.len() as u64).to_le_bytes().as_slice(), t.as_bytes(), &[0; 100]].concat()
}
fn is(name: &str, b: &[u8]) -> Said { of(name, b, Some(b.len() as u64)) }
/// The head of a file for the picture engine: often nothing but the list of parts.
fn bare(arch: &str, names: &[&str]) -> Vec<u8> {
    let t = |s: &str| [(s.len() as u64).to_le_bytes().as_slice(), s.as_bytes()].concat();
    let mut b = [b"GGUF".as_slice(), &3u32.to_le_bytes(), &(names.len() as u64).to_le_bytes(), &u64::from(!arch.is_empty()).to_le_bytes()].concat();
    if !arch.is_empty() { b.extend([t("general.architecture"), 8u32.to_le_bytes().to_vec(), t(arch)].concat()); }
    for n in names { b.extend([t(n), 1u32.to_le_bytes().to_vec(), 64u64.to_le_bytes().to_vec(), 1u32.to_le_bytes().to_vec(), 0u64.to_le_bytes().to_vec()].concat()); }
    b.extend([0; 100]);
    b
}
#[test]
fn every_kind_is_told_by_its_parts() {
    for (names, w) in [
        (vec!["double_blocks.0.img_attn.qkv.weight", "single_blocks.0.linear1.weight"], What::Picture), (vec!["transformer_blocks.0.attn.add_k_proj.weight"], What::Picture), (vec!["cap_embedder.0.weight", "layers.0.attention.qkv.weight"], What::Picture),
        (vec!["model.diffusion_model.input_blocks.0.0.weight", "first_stage_model.decoder.conv_in.weight", "conditioner.embedders.0.transformer.text_model.encoder.layers.0.mlp.fc1.weight"], What::Checkpoint),
        (vec!["model.diffusion_model.double_blocks.0.img_attn.proj.weight", "model.diffusion_model.img_in.weight"], What::Picture), (vec!["double_stream_blocks.0.block.attn1.to_k.weight"], What::Picture), (vec!["double_layers.3.modX.1.weight", "joint_transformer_blocks.3.ff_context.out_projection.weight"], What::Picture),
        (vec!["blocks.0.cross_attn.k.weight", "patch_embedding.weight"], What::Video), (vec!["model.diffusion_model.blocks.0.cross_attn.k.weight", "model.diffusion_model.patch_embedding.weight"], What::Video),
        (vec!["decoder.conv_in.weight", "encoder.down.0.block.0.conv1.weight"], What::Vae), (vec!["decoder.middle.0.residual.0.gamma", "encoder.conv1.weight"], What::Vae),
        (vec!["encoder.block.0.layer.0.SelfAttention.k.weight", "shared.weight"], What::Words), (vec!["text_model.encoder.layers.0.mlp.fc1.weight"], What::Words),
        (vec!["conv_first.weight", "body.0.rdb1.conv1.weight"], What::Upscaler), (vec!["model.1.sub.0.RDB1.conv1.0.weight"], What::Upscaler), (vec!["body.0.weight", "body.1.weight"], What::Upscaler),
        (vec!["model.layers.0.self_attn.q_proj.weight", "model.embed_tokens.weight"], What::LanguageParts),
        (vec!["lora_unet_double_blocks_0_img_attn.lora_down.weight"], What::Addon), (vec!["diffusion_model.double_blocks.0.img_attn.lora_A.weight"], What::Addon),
        (vec!["encoder.lyric_encoder.layers.0.weight", "decoder.layers.0.weight"], What::Music), (vec!["speech_emb.weight", "tfmr.layers.0.weight"], What::Voice),
    ] { assert_eq!(is("x.safetensors", &st(&names)), Said::Is(w), "{names:?}"); }
    assert_eq!(is("x.safetensors", &st(&["something.else"])), Said::Unknown, "what can't be told is not guessed");
    // The picture engine's own files have no name for what they are.
    assert_eq!(is("x.gguf", &bare("", &["double_blocks.0.img_attn.qkv.weight"])), Said::Is(What::Picture));
    for (a, w) in [("flux", What::Picture), ("wan", What::Video), ("t5encoder", What::Words), ("clip", What::Eyes), ("nomic-bert", What::Compare), ("gemma-embedding2", What::Compare), ("llama-embed", What::Compare), ("whisper", What::Hearing), ("kokoro", What::Speaking), ("dflash", What::Helper)] { assert_eq!(is("x.gguf", &bare(a, &["a.weight"])), Said::Is(w), "{a}"); }
    assert_eq!(is("x.gguf", &bare("tomorrows-thing", &["a.weight"])), Said::Unknown);
}
#[test]
fn a_chat_model_is_known_though_its_family_is_not() {
    for (n, m) in made() { assert_eq!(is("x.gguf", &m.head()), Said::Is(What::Language), "{n}"); }
    assert_eq!(is("x.gguf", &Made::new("tomorrows-model", &[("block_count", V::N(1)), ("context_length", V::N(8192))]).head()), Said::Is(What::Language));
    for a in ["pangu-embedded", "qwen35moe"] { assert_eq!(is("x.gguf", &Made::new(a, &[("context_length", V::N(8192))]).head()), Said::Is(What::Language), "{a}"); }
    // A speech model says a length too.
    assert_eq!(is("x.gguf", &Made::new("qwen3tts", &[("context_length", V::N(8192))]).head()), Said::Is(What::Speaking));
    // Its word list is long: it is known before all of that is there.
    let b = made()[0].1.head();
    assert!((64..b.len()).all(|n| matches!(of("x.gguf", &b[..n], Some(1 << 30)), Said::Is(What::Language) | Said::More(_))));
}
#[test]
fn an_old_file_is_only_read_as_text() {
    let old = |t: &[&str]| [b"PK\x03\x04archive/data.pkl\x80\x02ccollections\nOrderedDict\n".as_slice(), t.join("\x00q\x01X\x19\x00\x00\x00").as_bytes(), &[0; 200]].concat();
    assert_eq!(is("up.pth", &old(&["params_ema", "conv_first.weight", "body.0.rdb1.conv1.weight"])), Said::Is(What::Upscaler));
    assert_eq!(is("old.ckpt", &old(&["model.diffusion_model.input_blocks.0.0.weight", "first_stage_model.decoder.conv_in.weight"])), Said::Is(What::Checkpoint));
    assert_eq!(is("x.pt", &old(&["lora_up.weight.thing"])), Said::Is(What::Addon));
    assert_eq!(is("ggml-base.bin", &[b"lmgg".as_slice(), &[1; 100]].concat()), Said::Is(What::Hearing));
    assert_eq!(is("x.onnx", &[8; 100]), Said::Unknown);
}
/// A file can say anything.
#[test]
fn nothing_in_a_file_makes_it_fall_over() {
    let good = [bare("flux", &["a.weight"]), made()[0].1.head(), st(&["double_blocks.0.x"])];
    for (b, n) in good.iter().zip(["a.gguf", "b.gguf", "c.safetensors"]) {
        for i in 0..b.len().min(600) { let mut x = b.clone(); x[i] ^= 0xFF; let _ = of(n, &x, None); let _ = of(n, &x[..i], None); let _ = look(n, &x, Some(7), "", "", ""); }
    }
    for n in [u64::MAX, 1 << 40, MOST as u64] { assert_eq!(of("x.safetensors", &[n.to_le_bytes().as_slice(), &[b'{'; 100]].concat(), None), Said::Unknown, "its list would be {n} bytes long"); }
    assert_eq!(of("x.safetensors", &[1_000_000u64.to_le_bytes().as_slice(), &[b'{'; 100]].concat(), Some(1 << 30)), Said::More(1_000_008));
    assert_eq!(of("x.safetensors", &[1_000_000u64.to_le_bytes().as_slice(), &[b'{'; 100]].concat(), Some(108)), Said::Unknown, "it ends before its list does");
    assert_eq!(of("x.gguf", b"GGUF", None), Said::More(64));
}
#[test]
fn a_file_goes_where_it_belongs_or_says_why_not() {
    let ok = |w, f: &str, k: &str, d: &str| goes(Said::Is(w), f, k, d).unwrap();
    let no = |w, f: &str, k: &str, d: &str| goes(Said::Is(w), f, k, d).unwrap_err().say;
    let p = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!((ok(What::Language, "", "", ""), ok(What::Picture, "image", "", ""), ok(What::Vae, "", "image", "diffusion_models"), ok(What::Upscaler, "upscale", "", ""), ok(What::Checkpoint, "", "", "")), (p("llm", ""), p("image", "diffusion_models"), p("image", "vae"), p("image", "upscale_models"), p("image", "checkpoints")));
    // The picture engine reads with a chat model.
    assert_eq!((ok(What::Language, "", "image", "text_encoders"), ok(What::Eyes, "edit", "image", "text_encoders"), ok(What::LanguageParts, "image", "image", "text_encoders")), (p("image", "text_encoders"), p("image", "text_encoders"), p("image", "text_encoders")));
    assert_eq!(no(What::Picture, "music", "", ""), "This is an image model and cannot be used for Music. Supported: Images and Edit.");
    assert_eq!(no(What::Picture, "", "llm", ""), "This is an image model and cannot be used for Chat or Code. Supported: Images and Edit.");
    assert_eq!(no(What::Language, "image", "", ""), "This is a chat model and cannot be used for Images. Supported: Chat and Code.");
    assert!(no(What::LanguageParts, "chat", "", "").contains("GGUF") && no(What::Addon, "", "", "").contains("not supported") && no(What::Music, "music", "", "").contains("several files"));
    for s in [Said::Unknown, Said::More(5)] { let n = goes(s, "", "", "").unwrap_err(); assert_eq!((n.write()["ask"].clone(), goes(s, "", "image", "vae")), (json!(true), Ok(p("image", "vae"))), "the person decides"); }
    let v = look("x.safetensors", &st(&["double_blocks.0.x"]), None, "voice", "", "");
    assert!(v["ok"] == false && v["fits"] == json!(["image", "edit"]) && v["kind"] == "image" && v["folder"] == "diffusion_models" && v["error"].as_str().unwrap().contains("Voice"), "{v}");
    assert_eq!(look("x.gguf", &[b'<'; 100], None, "", "", "")["ok"], false);
}
