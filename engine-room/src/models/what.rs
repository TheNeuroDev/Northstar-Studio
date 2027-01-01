//! What a model file is for, told by the file itself and never by its name: somebody who brings an image model to Chat hears so before
//! gigabytes are copied, and no file is made the model in use that can't be one. Only what is known for certain is said: a file that
//! nothing here recognizes goes through as before.
use super::{find::language::values, gguf::{self, START}};
use serde_json::{Value, json};
use std::{io::Read, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Is { Chat, /// The file beside a chat model that lets it see or hear.
    Eyes, /// It turns texts into numbers, to search them. It answers nothing.
    Finds, Picture, Video, Text, Vae, Upscale, Voice, Music, /// LoRA, ControlNet: only changes what another model does.
    AddOn }
impl Is {
    pub fn word(self) -> &'static str { match self { Is::Chat => "chat", Is::Eyes => "eyes", Is::Finds => "finds", Is::Picture => "image", Is::Video => "video", Is::Text => "text", Is::Vae => "vae", Is::Upscale => "upscale", Is::Voice => "voice", Is::Music => "music", Is::AddOn => "addon" } }
    fn called(self) -> &'static str {
        match self {
            Is::Chat => "a chat model", Is::Eyes => "the file that lets a chat model see or hear", Is::Finds => "a model that only searches texts", Is::Picture => "an image model", Is::Video => "a video model",
            Is::Text => "a text encoder, one part of an image or video model", Is::Vae => "a VAE, one part of an image or video model", Is::Upscale => "an upscaler", Is::Voice => "a voice model", Is::Music => "a music model", Is::AddOn => "an add-on for another model (such as a LoRA)",
        }
    }
}

// ---- what it is
/// By the names of what is in it. `dims`: of each, or 0 when nobody can tell.
fn by_names(l: &[(String, usize)]) -> Option<Is> {
    let has = |t: &str| l.iter().any(|(n, _)| n.contains(t));
    let any = |t: &[&str]| t.iter().any(|t| has(t));
    if l.is_empty() { return None; }
    if l.iter().filter(|(n, _)| ["lora_", "lora.", "hada_w", "lokr_"].iter().any(|t| n.contains(t))).count() * 2 > l.len() || any(&["controlnet_", "input_hint_block", "control_model."]) { return Some(Is::AddOn); }
    if any(&["lyric_encoder", "lyric_embs", "timbre_encoder", "seconds_total"]) { return Some(Is::Music); }
    if any(&["speech_emb", "speech_head", "spkr_enc", "speaker_encoder.", "mel_embedding", "flow.decoder.estimator"]) { return Some(Is::Voice); }
    // A video has one dimension more than a picture. A language model that can see has such a layer too ("visual.").
    let moves = l.iter().any(|(n, d)| *d == 5 && !n.contains("visual") && ["patch_embed", "img_in", "x_embedder"].iter().any(|t| n.contains(t)));
    if moves || any(&["patchify_proj", "time_stack", "temporal_transformer", "motion_modules", "t5_y_embedder"]) || (has("time_projection.1") && has("patch_embedding")) { return Some(Is::Video); }
    let unet = has("time_embed") && ((has("input_blocks.") && has("middle_block.")) || (has("down_blocks.") && has("up_blocks.")));
    if unet || any(&["double_blocks.", "joint_blocks.", "joint_transformer_blocks.", "double_stream_blocks.", "single_transformer_blocks.", "distilled_guidance_layer", "add_k_proj"]) || (has("noise_refiner.") && has("context_refiner.")) { return Some(Is::Picture); }
    if any(&["layers.0.self_attn.q_proj", "embed_tokens", "text_model.encoder.layers", "resblocks.0.attn"]) || (has("encoder.block.") && has("SelfAttention")) { return Some(Is::Text); }
    if has("token_embd") && has("blk.0.") { return Some(Is::Chat); }
    if any(&["RRDB_trunk", ".rdb1.", ".RDB1."]) || (has("conv_first.") && any(&["body.", "layers.0.", "conv_last."])) { return Some(Is::Upscale); }
    any(&["decoder.conv_in", "decoder.conv1.", "decoder.mid", "first_stage_model."]).then_some(Is::Vae)
}
/// By what it calls itself, as the programs that make such files write it.
fn by_word(arch: &str) -> Option<Is> {
    let a = arch.to_ascii_lowercase().replace('_', "-");
    let starts = |l: &[&str]| l.iter().any(|t| a.starts_with(t));
    Some(if a == "clip" { Is::Eyes } else if a.contains("vae") { Is::Vae } else if starts(&["t5", "umt5", "clip-"]) { Is::Text } else if a.contains("bert") || a.contains("embedding") { Is::Finds }
        else if starts(&["acestep", "ace-step", "musicgen"]) { Is::Music } else if starts(&["wavtokenizer", "kokoro", "parler-tts", "chatterbox", "whisper", "outetts", "s3gen"]) { Is::Voice }
        else if starts(&["wan", "ltxv", "ltx-video", "hyvid", "hunyuan-video", "mochi", "svd", "cosmos"]) { Is::Video }
        else if starts(&["flux", "sd1", "sd2", "sd3", "sdxl", "qwen-image", "hidream", "aura", "lumina", "z-image", "zimage", "pixart", "chroma", "omnigen", "stable-diffusion"]) { Is::Picture }
        else if starts(&["esrgan"]) { Is::Upscale } else { return None })
}
/// The first bytes of a file (START of them are enough, fewer may be too).
pub fn look(name: &str, b: &[u8]) -> Option<Is> {
    if let Some(s) = gguf::start(b) {
        if s.texts.get("general.type").is_some_and(|t| t == "adapter" || t == "lora") { return Some(Is::AddOn); }
        let arch = s.texts.get("general.architecture").map_or("", String::as_str);
        let n = |k: &str| s.numbers.get(&format!("{arch}.{k}")).copied().unwrap_or(0);
        // What stands at the end of a chat model and hands out numbers instead of words.
        if (1..=4).contains(&n("pooling_type")) { return Some(Is::Finds); }
        return by_word(arch).or_else(|| (!arch.is_empty() && n("context_length") > 0 && n("block_count") > 0).then_some(Is::Chat)).or_else(|| by_names(&s.holds));
    }
    let end = name.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
    if end == "safetensors" {
        // Its list of contents: {"a.name": {"dtype": ..., "shape": [1, 2], ...}, ...}. One that is cut off is read as far as it goes.
        let l: Vec<(String, usize)> = values(b.get(8..)?).into_iter().filter(|(k, _)| *k != b"\"__metadata__\"").map(|(k, v)| {
            let (k, v) = (String::from_utf8_lossy(k), String::from_utf8_lossy(v));
            let dims = v.split_once("\"shape\"").and_then(|(_, r)| r.split_once('[')?.1.split_once(']')).map_or(0, |(s, _)| if s.trim().is_empty() { 0 } else { s.split(',').count() });
            (k.trim_matches('"').to_string(), dims)
        }).collect();
        return by_names(&l);
    }
    if !matches!(end.as_str(), "pt" | "pth" | "ckpt" | "bin") { return None; }
    // Python's own way to pack things: the names stand between other bytes, at the beginning. Nothing of it is run, or even unpacked.
    let l: Vec<(String, usize)> = b.split(|c| !(c.is_ascii_alphanumeric() || b"_.-".contains(c))).filter(|w| w.len() > 5 && w.contains(&b'.')).map(|w| (String::from_utf8_lossy(w).into_owned(), 0)).collect();
    by_names(&l)
}
pub fn file(p: &Path) -> Option<Is> {
    let mut b = Vec::new();
    std::fs::File::open(p).ok()?.take(START as u64).read_to_end(&mut b).ok()?;
    look(&p.file_name()?.to_string_lossy(), &b)
}

// ---- does it belong there
/// Where a file goes: llm, image, edit, video or upscale, and the folder inside ("" for llm).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wrong { pub is: Is, /// "This is an image model."
    pub say: String, /// Where it belongs instead: what it is for, its folder, and the words for the button. None: nowhere in Northstar.
    pub to: Option<(&'static str, &'static str, String)> }
impl Wrong {
    /// For somebody who can't press that button: an upload or a download that is refused.
    pub fn whole(&self) -> String { self.to.as_ref().map_or_else(|| self.say.clone(), |(.., t)| format!("{} {t} instead.", self.say)) }
    fn write(&self) -> Value { json!({ "say": self.say, "to": self.to.as_ref().map(|(k, f, t)| json!({ "kind": k, "folder": f, "label": t })) }) }
}
fn label(kind: &str) -> &'static str { match kind { "llm" => "Chat and Code", "image" => "Image", "edit" => "Edit", "video" => "Video", "upscale" => "Upscale", "voice" => "Voice", _ => "Music" } }
/// None: it may well be right. Image and Edit can't be told apart: a model that changes pictures is built like one that makes them.
pub fn wrong(is: Is, kind: &str, folder: &str) -> Option<Wrong> {
    let w = |say: String, to| Some(Wrong { is, say, to });
    let (drawn, this) = (matches!(kind, "image" | "edit" | "video"), format!("This is {}.", is.called()));
    let mine = if kind == "edit" { "edit" } else if kind == "video" { "video" } else { "image" };
    let (to, at, part) = match is {
        // A text encoder is often a whole language model, with its eyes.
        Is::Chat | Is::Eyes | Is::Finds if drawn && folder == "text_encoders" => return None,
        Is::Chat | Is::Eyes => ("llm", "", ""),
        Is::Picture => (if kind == "edit" { "edit" } else { "image" }, "diffusion_models", "the model itself"),
        Is::Video => ("video", "diffusion_models", "the model itself"),
        Is::Text => (mine, "text_encoders", "its text encoder"),
        Is::Vae => (mine, "vae", "its VAE"),
        Is::Upscale => ("upscale", "upscale_models", ""),
        Is::Voice | Is::Music => { let to = is.word(); return w(format!("{this} {} takes only the models that Northstar finds for it.", label(to)), Some((to, "", format!("Look under {}", label(to))))); }
        Is::Finds => return w(format!("{this} It can't answer."), None),
        Is::AddOn => return w(format!("{this} Northstar can't use those yet."), None),
    };
    let same = to == kind || (to == "image" && kind.is_empty());
    if same && (at == folder || (folder.is_empty() && kind != "upscale")) { return None; }
    // An unusual folder of somebody's own stays his choice.
    if same && drawn && !matches!(folder, "diffusion_models" | "text_encoders" | "vae") { return None; }
    w(this, Some((to, at, if same { format!("Add it as {part}") } else { format!("Add it under {}", label(to)) })))
}
/// What is written about a file that is brought or asked for by its link. Nothing known: it goes on.
pub fn check(name: &str, head: &[u8], kind: &str, folder: &str) -> Result<Option<Is>, Wrong> { let Some(is) = look(name, head) else { return Ok(None) }; wrong(is, kind, folder).map_or(Ok(Some(is)), Err) }
/// Can this file be Chat's or Code's model, or the upscaler? The sentence when it can't.
pub fn used_as(p: &Path, kind: &str) -> Result<(), String> { match file(p).and_then(|i| wrong(i, kind, if kind == "upscale" { "upscale_models" } else { "" })) { Some(w) => Err(format!("{} {} can't use it.", w.say, label(kind))), None => Ok(()) } }
/// The answer to the page, which asks with the first bytes of a file before it sends the rest.
pub fn answer(name: &str, head: &[u8], kind: &str, folder: &str) -> Value {
    match check(name, head, kind, folder) { Ok(is) => json!({ "ok": true, "is": is.map(Is::word) }), Err(w) => { let mut v = w.write(); if let Some(o) = v.as_object_mut() { o.insert("ok".into(), false.into()); o.insert("is".into(), w.is.word().into()); } v } }
}

#[cfg(test)]
#[path = "what_test.rs"]
mod tests;
