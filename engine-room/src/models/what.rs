//! What a model file is, read from its own first bytes: its list of contents names every part, and each kind of model names them its own
//! way. So a file that somebody brings goes where it belongs, and one for another feature is refused with a reason. Nothing in a file is
//! ever run: of an old .pth or .ckpt only the names in it are read, as text. What can't be told is not guessed.
use super::gguf;
use serde_json::{Value, json};

/// So much of a file is looked at, at most. The lists of the biggest models take a few MB.
pub const MOST: usize = 32 << 20;
/// The names in an old file (.pth, .ckpt) stand near its beginning.
const OLD: usize = 4 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What { Language, LanguageParts, Eyes, Picture, Checkpoint, Video, Words, Vae, Upscaler, Music, Voice, Hearing, Speaking, Compare, Helper, Addon }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said { Is(What), /// It is nothing that Northstar knows.
    Unknown, /// Its list goes on: so many bytes from the beginning say more.
    More(usize) }
impl What {
    pub fn word(self) -> &'static str { match self { What::Language => "language", What::LanguageParts => "language-parts", What::Eyes => "eyes", What::Picture => "picture", What::Checkpoint => "checkpoint", What::Video => "video", What::Words => "words", What::Vae => "vae", What::Upscaler => "upscaler", What::Music => "music", What::Voice => "voice", What::Hearing => "hearing", What::Speaking => "speaking", What::Compare => "compare", What::Helper => "helper", What::Addon => "addon" } }
    /// For a sentence that starts "This is".
    pub fn name(self) -> &'static str {
        match self {
            What::Language => "a chat model", What::LanguageParts => "a chat model in a format that Chat can't load (it needs the GGUF file of it)", What::Eyes => "the part that lets a chat model see or hear", What::Picture | What::Checkpoint => "a picture model", What::Video => "a video model",
            What::Words => "the part of a picture model that reads your words", What::Vae => "the part of a picture model that makes the finished picture", What::Upscaler => "an upscaler", What::Music => "a part of a music model", What::Voice => "a part of a voice model",
            What::Hearing => "a model that turns speech into text", What::Speaking => "a speech model in a format that Voice can't load", What::Helper => "a helper that only makes another chat model faster", What::Compare => "a model that only compares texts, and can't talk", What::Addon => "a small add-on for another model (LoRA)",
        }
    }
    /// The features that it is for.
    pub fn fits(self) -> &'static [&'static str] { match self { What::Language | What::Eyes => &["chat", "code"], What::Picture | What::Checkpoint => &["image", "edit"], What::Words | What::Vae => &["image", "edit", "video"], What::Video => &["video"], What::Upscaler => &["upscale"], What::Music => &["music"], What::Voice => &["voice"], _ => &[] } }
    /// Where one file of it goes: the kind, and the folder inside it. None: one file by itself is of no use.
    pub fn place(self) -> Option<(&'static str, &'static str)> { Some(match self { What::Language | What::Eyes => ("llm", ""), What::Picture | What::Video => ("image", "diffusion_models"), What::Checkpoint => ("image", "checkpoints"), What::Words => ("image", "text_encoders"), What::Vae => ("image", "vae"), What::Upscaler => ("image", "upscale_models"), _ => return None }) }
}
fn label(feature: &str) -> &'static str { match feature { "chat" => "Chat", "code" => "Code", "image" => "Images", "edit" => "Edit", "video" => "Video", "upscale" => "Upscale", "music" => "Music", "voice" => "Voice", _ => "this feature" } }
/// "Chat and Code", "Images, Edit and Video".
fn all_of(l: &[&str]) -> String { let n: Vec<&str> = l.iter().map(|f| label(f)).collect(); match n.split_last() { Some((z, a)) if !a.is_empty() => format!("{} and {z}", a.join(", ")), Some((z, _)) => (*z).into(), None => String::new() } }

fn set(v: &mut Value, k: &str, x: Value) { if let Some(o) = v.as_object_mut() { o.insert(k.into(), x); } }
/// Why a file is not taken. Written with "ask" when the person has to say what it is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct No { pub say: String, pub what: Option<What> }
impl No { pub fn write(&self) -> Value { let mut v = json!({ "error": self.say }); match self.what { Some(w) => about(w, &mut v), None => set(&mut v, "ask", true.into()) } v } }
pub fn about(w: What, v: &mut Value) { let p = w.place(); for (k, x) in [("what", w.word().into()), ("name", w.name().into()), ("fits", json!(w.fits())), ("kind", json!(p.map(|p| p.0))), ("folder", json!(p.map(|p| p.1)))] { set(v, k, x); } }
/// Where a file goes. `feature`: what it is brought for, or "". `kind` and `folder`: what the person said, or "". What the file says counts
/// for more than what a person picked, and where it says nothing the person decides.
pub fn goes(said: Said, feature: &str, kind: &str, folder: &str) -> Result<(String, String), No> {
    let Said::Is(w) = said else {
        return if kind.is_empty() { Err(No { say: "Northstar can't tell from this file what kind of model it is. Choose what it is for, then add it again.".into(), what: None }) } else { Ok((kind.into(), folder.into())) };
    };
    // The picture engine reads the words with a small chat model (and sees with its eyes), so one of those can be either.
    if matches!(w, What::Language | What::LanguageParts | What::Eyes) && kind == "image" && folder == "text_encoders" && matches!(feature, "" | "image" | "edit" | "video") { return Ok((kind.into(), folder.into())); }
    let no = |say: String| Err(No { say, what: Some(w) });
    let Some((k, f)) = w.place() else {
        return no(match w {
            What::Music | What::Voice => format!("This is {}. Such a model is a whole folder of files, so one of them can't be added by itself. Northstar gets all of it when you pick one for {}.", w.name(), all_of(w.fits())),
            _ => format!("This is {}. Northstar can't use it.", w.name()),
        });
    };
    if !feature.is_empty() && !w.fits().contains(&feature) { return no(format!("This is {}, so it can't be used for {}. It fits {}.", w.name(), label(feature), all_of(w.fits()))); }
    if !kind.is_empty() && kind != k { return no(format!("This is {}, so it can't be used for {}. It fits {}.", w.name(), if kind == "llm" { "Chat or Code" } else { "pictures or video" }, all_of(w.fits()))); }
    Ok((k.into(), f.into()))
}

/// What a file is. `head`: its first bytes. `all`: how long it is, when that is known.
pub fn of(name: &str, head: &[u8], all: Option<u64>) -> Said {
    let more = |n: usize| if n > head.len() && n <= MOST && all.is_none_or(|a| head.len() as u64 != a) { Said::More(all.map_or(n, |a| n.min(usize::try_from(a).unwrap_or(n)))) } else { Said::Unknown };
    if head.len() < 64 { return more(64); }
    match name.rsplit('.').next().unwrap_or_default().to_ascii_lowercase().as_str() {
        "gguf" => match gguf::names(head) {
            Ok(g) => by_gguf(&g),
            Err((g, short)) => match by_gguf(&g) { Said::Is(w) => Said::Is(w), _ if short => more((head.len() * 4).clamp(1 << 20, MOST)), _ => Said::Unknown },
        },
        "safetensors" => {
            let Some(n) = head.first_chunk::<8>().and_then(|n| usize::try_from(u64::from_le_bytes(*n)).ok()).filter(|n| *n <= MOST - 8) else { return Said::Unknown };
            let Some(list) = head.get(8..8 + n) else { return more(8 + n) };
            let keys: Vec<String> = super::find::language::values(list).into_iter().map(|(k, _)| String::from_utf8_lossy(k).trim_matches('"').to_string()).filter(|k| k != "__metadata__").collect();
            by_names(&keys)
        }
        "pt" | "pth" | "ckpt" | "bin" => {
            if head.starts_with(b"lmgg") { return Said::Is(What::Hearing); }
            match by_names(&texts(head.get(..OLD.min(head.len())).unwrap_or_default())) { Said::Unknown => more(OLD), s => s }
        }
        _ => Said::Unknown,
    }
}
/// Names like "model.1.sub.0.RDB1.conv1.0.weight" that stand in an old file between other things.
fn texts(b: &[u8]) -> Vec<String> {
    b.split(|c| !(c.is_ascii_alphanumeric() || b"_.".contains(c))).filter(|w| w.len() >= 6 && w.len() <= 300 && w.contains(&b'.')).take(200_000).map(|w| String::from_utf8_lossy(w).into_owned()).collect()
}
fn by_gguf(g: &gguf::Names) -> Said {
    if g.of_kind == "adapter" { return Said::Is(What::Addon); }
    let w = match g.arch.as_str() {
        "clip" | "mmproj" => What::Eyes,
        "flux" | "flux2" | "sd1" | "sd2" | "sd3" | "sdxl" | "aura" | "auraflow" | "hidream" | "lumina2" | "qwen_image" | "z_image" | "chroma" | "pixart" | "omnigen2" | "cosmos" => What::Picture,
        "wan" | "ltxv" | "hyvid" | "hunyuan_video" | "mochi" => What::Video,
        "t5" | "t5encoder" => What::Words,
        "vae" => What::Vae,
        // These have a length too, and can't chat.
        "whisper" | "cohere_asr_v2" => What::Hearing,
        "wavtokenizer-dec" | "qwen3tts" | "pockettts" | "moshi" | "zonos3" | "kokoro" | "tiny-voca" => What::Speaking,
        "dflash" | "eagle3" | "gemma4-assistant" => What::Helper,
        a if a.contains("bert") || a.contains("embedding") || a.ends_with("-embed") => What::Compare,
        // Every language model says how much it reads at once. One that says so is one, also when its family is newer than this program.
        a if !a.is_empty() && g.reads => What::Language,
        _ => return by_names(&g.parts),
    };
    Said::Is(w)
}
/// From the names of a model's parts, the surest signs first.
fn by_names(l: &[String]) -> Said {
    let has = |t: &str| l.iter().any(|n| n.contains(t));
    let starts = |t: &str| l.iter().any(|n| n.starts_with(t));
    let any = |t: &[&str]| t.iter().any(|t| has(t));
    Said::Is(
        if any(&["lora_up.", "lora_down.", ".lora_A.", ".lora_B.", "lora_unet_"]) { What::Addon }
        else if has("lyric") { What::Music }
        else if any(&["mel2wav.", "speech_emb.", "speech_head."]) { What::Voice }
        else if any(&["individual_token_refiner", "patchify_proj.", "video_patch_proj."]) || (has("blocks.0.cross_attn.") && has("patch_embedding.")) { What::Video }
        // All of it in one file, or only the part that draws, under the name that it has in there.
        else if has("model.diffusion_model.") { if ["first_stage_model.", "vae.", "cond_stage_model.", "conditioner.", "text_encoders."].iter().any(|t| starts(t)) { What::Checkpoint } else { What::Picture } }
        else if any(&["double_stream_blocks.", "double_layers.", "llm_adapter.blocks.", "context_refiner.", "distilled_guidance_layer.", "double_blocks.", "single_blocks.", "joint_blocks.", "input_blocks.", "single_transformer_blocks.", "noise_refiner.", "cap_embedder."]) || starts("transformer_blocks.") || starts("down_blocks.") { What::Picture }
        else if any(&["RDB1.conv1", "rdb1.conv1", "residual_group."]) || starts("conv_first.") || (!l.is_empty() && l.iter().all(|n| n.starts_with("body."))) { What::Upscaler }
        else if any(&["text_model.encoder.layers.", ".SelfAttention.", "transformer.resblocks."]) { What::Words }
        else if starts("first_stage_model.") || starts("decoder.conv_in.") || starts("decoder.conv1.") || starts("decoder.middle.") { What::Vae }
        else if any(&["model.layers.0.self_attn.", "model.embed_tokens."]) { What::LanguageParts }
        else { return Said::Unknown }
    )
}
/// POST /gw/models/look?name=&size=&for=&kind=&folder= with the first bytes of a file as they are: what it is and where it would go, before
/// all of it is sent. {"more": n}: send the first n bytes.
pub fn look(name: &str, head: &[u8], all: Option<u64>, feature: &str, kind: &str, folder: &str) -> Value {
    if head.len() >= 64 && crate::fetch::work::looks_right(name, head).is_err() { return json!({ "ok": false, "error": "That is not a model file, whatever its name says." }); }
    let said = of(name, head, all);
    if let Said::More(n) = said { return json!({ "more": n }); }
    match goes(said, feature, kind, folder) {
        Ok((k, f)) => { let mut v = json!({ "ok": true, "what": null }); if let Said::Is(w) = said { about(w, &mut v); } set(&mut v, "kind", k.into()); set(&mut v, "folder", f.into()); v }
        Err(n) => { let mut v = n.write(); set(&mut v, "ok", false.into()); v }
    }
}
/// A whole file on the disk.
pub fn read(p: &std::path::Path) -> Said {
    use std::io::Read;
    let Ok(mut f) = std::fs::File::open(p) else { return Said::Unknown };
    let all = f.metadata().ok().map(|m| m.len());
    let name = p.file_name().unwrap_or_default().to_string_lossy().trim_end_matches(".part").trim_end_matches(".upload").to_string();
    let (mut b, mut to) = (Vec::new(), 1usize << 16);
    loop {
        if (&mut f).take((to - b.len()) as u64).read_to_end(&mut b).is_err() { return Said::Unknown; }
        match of(&name, &b, all) { Said::More(n) if b.len() >= to && n > to => to = n, Said::More(_) => return Said::Unknown, s => return s }
    }
}
/// What a file can be brought for. None: no such feature.
pub fn feature(t: &str) -> Option<&str> { matches!(t, "" | "chat" | "code" | "image" | "edit" | "video" | "upscale" | "music" | "voice").then_some(t) }

#[cfg(test)]
#[path = "what_test.rs"]
mod tests;
