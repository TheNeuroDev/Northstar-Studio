//! What is known of a model that is on this computer already: is it censored, and what can it take besides text (images, video, sound)? Only
//! what its files or the place it came from say. Where they say nothing, nothing is said: a wrong label is worse than none.
use super::{find::open::Open, from, gguf::{self, START, Start}, what::{self, Is}};
use std::{collections::HashSet, io::Read, path::Path};

/// `is`: what the file is, if that is known. `open`: Some(true) uncensored, Some(false) censored. `images` and `sound`: of a file that lets a chat model see or hear. `video`: of the model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct About { pub is: Option<Is>, pub open: Option<bool>, pub images: bool, pub sound: bool, pub video: bool }

/// The words of a name, without those that only say how it was packed or that it was taught to answer: "Qwen3-8B-Instruct-Q4_K_M" and "Qwen3 8B".
fn words(t: &str) -> HashSet<String> {
    const SAME: &[&str] = &["gguf", "ud", "it", "instruct", "chat", "base", "thinking", "hf", "imat", "i1", "k", "m", "s", "l", "xl", "xs", "xxs", "0", "1", "nl", "f16", "bf16", "f32", "fp16", "fp8"];
    let quant = |w: &str| w.strip_prefix("iq").or_else(|| w.strip_prefix('q')).is_some_and(|n| n.len() == 1 && n.bytes().all(|b| b.is_ascii_digit()));
    // A dot belongs to a number (Qwen3.5) or stands between words (Name.Q4_K_M).
    let c: Vec<char> = t.to_lowercase().chars().collect();
    let digit = |i: Option<usize>| i.and_then(|i| c.get(i)).is_some_and(char::is_ascii_digit);
    let plain: String = c.iter().enumerate().map(|(i, x)| if x.is_alphanumeric() || (*x == '.' && digit(i.checked_sub(1)) && digit(Some(i + 1))) { *x } else { ' ' }).collect();
    plain.split(' ').filter(|w| !w.is_empty() && !SAME.contains(w) && !quant(w)).map(str::to_string).collect()
}
/// Censored or not. Uncensored: a word that says so, in any of its names, or a maker who makes only such. Censored: it comes from a maker
/// whose models are, and nothing in its names shows that somebody else has changed it since.
fn open(o: &Open, stem: &str, from: &[String], s: Option<&Start>) -> Option<bool> {
    let text = |k: &str| s.and_then(|s| s.texts.get(k)).map_or("", String::as_str);
    let names = ["general.name", "general.basename", "general.finetune", "general.repo_url", "general.organization", "general.quantized_by", "general.base_model.0.name", "general.base_model.0.repo_url"].map(text);
    let tags = s.and_then(|s| s.words.get("general.tags")).into_iter().flatten().map(String::as_str);
    if [stem].into_iter().chain(from.iter().map(String::as_str)).chain(names).chain(tags).any(|n| !n.is_empty() && o.says(n)) { return Some(true); }
    let maker = |r: &str| o.maker(r.trim_start_matches("https://huggingface.co/").split('/').next().unwrap_or_default());
    let came: Vec<bool> = from.iter().filter_map(|r| maker(r)).collect();
    if came.contains(&true) || [text("general.organization"), text("general.quantized_by"), text("general.repo_url")].iter().any(|m| maker(m) == Some(true)) { return Some(true); }
    if !came.is_empty() { return Some(false); }
    // No word about where it came from: what its maker wrote into it. Most of these files are packed again by others, who name the original.
    // A fine-tune names it too, so the original's name has to be all there is, in the file's name as well.
    let base = text("general.base_model.0.repo_url").trim_start_matches("https://huggingface.co/");
    let (by, called) = match base.split_once('/') { Some((m, n)) => (m, n), None => (text("general.organization"), text("general.name")) };
    let real = words(called);
    (o.maker(by) == Some(false) && !real.is_empty() && [stem, text("general.name"), text("general.finetune")].iter().all(|n| words(n).is_subset(&real))).then_some(false)
}
/// A file of a chat model, or the one that lets it see.
pub fn chat(o: &Open, p: &Path) -> About {
    let mut b = Vec::new();
    let _ = std::fs::File::open(p).map(|f| f.take(START as u64).read_to_end(&mut b));
    let s = gguf::start(&b);
    let yes = |k: &str| s.as_ref().and_then(|s| s.numbers.get(k)).map(|n| *n > 0);
    let sound = yes("clip.has_audio_encoder") == Some(true);
    let tag = |t: &str| s.as_ref().and_then(|s| s.words.get("general.tags")).is_some_and(|l| l.iter().any(|x| x == t));
    About { is: what::look(&p.file_name().unwrap_or_default().to_string_lossy(), &b), open: open(o, &super::config::stem(&p.file_name().unwrap_or_default().to_string_lossy()), &from(p), s.as_ref()), images: yes("clip.has_vision_encoder").unwrap_or(!sound), sound, video: tag("video-text-to-text") }
}
/// A file of a picture or video model: its name, and where it came from. Files of that kind say no more of themselves.
pub fn picture(o: &Open, p: &Path) -> Option<bool> { open(o, &super::config::stem(&p.file_name().unwrap_or_default().to_string_lossy()), &from(p), None) }

#[cfg(test)]
#[path = "about_test.rs"]
mod tests;
