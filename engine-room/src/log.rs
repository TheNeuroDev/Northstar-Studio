//! logs\front-door.log: one line per thing worth knowing, kept under 2 MB (the older half moves to front-door.log.1).
//! No log holds text of the person's: no chats, prompts, lyrics, answers or contents of files. Somebody else's words (an engine's, a
//! library's) can repeat them, so only their kind is written: `kind`, `of_an_engine`.
use std::{io::Write, path::PathBuf, sync::{Mutex, OnceLock}, time::{Duration, SystemTime, UNIX_EPOCH}};

static FILE: OnceLock<Mutex<PathBuf>> = OnceLock::new();
pub fn start(root: &std::path::Path) { let d = root.join("logs"); let _ = std::fs::create_dir_all(&d); let _ = FILE.set(Mutex::new(d.join("front-door.log"))); }
/// Universal time, as 2026-12-30 04:15:09Z.
fn now() -> String { at(SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO).as_secs()) }
/// The same for a moment that is `s` seconds after 1970.
pub fn at(s: u64) -> String {
    let (days, t) = ((s / 86400) as i64, s % 86400);
    let z = days + 719_468; let era = z.div_euclid(146_097); let doe = z.rem_euclid(146_097); // days to a date, Howard Hinnant's method
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{d:02} {:02}:{:02}:{:02}Z", yoe + era * 400 + i64::from(m <= 2), t / 3600, t / 60 % 60, t % 60)
}
/// A long text in quotes is what somebody handed in, repeated by a library ("invalid type: string "..."").
fn no_quotes(t: &str) -> String {
    let mut out = String::new();
    for (i, part) in t.split('"').enumerate() {
        if i > 0 { out.push('"'); }
        if i % 2 == 1 && part.chars().count() > 40 { out.push_str("..."); } else { out.push_str(part); }
    }
    out
}
/// Words that name what went wrong and can't be anybody's text: OutOfMemoryError, ErrorDeviceLost, ValueError.
fn names(t: &str) -> Option<&str> {
    t.split(|c: char| !c.is_ascii_alphanumeric()).rfind(|w| (8..50).contains(&w.len()) && w.starts_with(|c: char| c.is_ascii_uppercase()) && w.bytes().skip(1).any(|b| b.is_ascii_uppercase()) && (w.contains("Error") || w.ends_with("Exception")))
}
/// What stands in front of somebody else's words in every sentence that repeats them: in a sentence without it they would reach the log.
const THEIRS: [&str; 2] = [" reported: ", " Last error: "];
/// A reason for the log: Northstar's own sentence whole, and of what somebody else said only the kind.
pub fn kind(why: &str) -> String {
    let Some((at, mark)) = THEIRS.iter().filter_map(|m| why.find(m).map(|i| (i, *m))).min() else { return why.into() };
    let (own, theirs) = (&why[..at], &why[at + mark.len()..]);
    let low = theirs.to_ascii_lowercase();
    match KNOWN.iter().find(|k| low.contains(*k)).copied().or_else(|| names(theirs)) { Some(k) => format!("{own}{mark}{k}"), None => format!("{own}{mark}only shown on the page") }
}
/// What `engines::run::reason` looks for, and a few more that tell why an engine ended.
const KNOWN: [&str; 31] = ["out of memory", "outofdevicememory", "outofhostmemory", "unable to allocate", "failed to allocate", "cannot allocate", "not enough space", "failed to fit params", "insufficient memory",
    "unknown model architecture", "unsupported model architecture", "unknown pre-tokenizer", "localentrynotfound", "offlinemodeisenabled", "cannot find the requested files in the disk cache", "outgoing traffic has been disabled",
    "invalid magic", "not within the file bounds", "tensor data is not within", "file is truncated", "corrupted or incomplete", "cuda driver version is insufficient", "no kernel image is available", "libcuda", "nvcuda.dll",
    "address already in use", "couldn't bind", "failed to bind", "device lost", "access violation", "segmentation fault"];
/// A line that an engine wrote while it works. None: nothing that tells why something went wrong, or it can't be told apart from the person's text.
pub fn of_an_engine(l: &str) -> Option<String> {
    if let Some(i) = l.find("GGML_ASSERT(") && l.ends_with(" failed") { return Some(l.chars().skip(l[..i].chars().count().saturating_sub(80)).take(240).collect()); }
    let low = l.to_ascii_lowercase();
    KNOWN.iter().find(|k| low.contains(*k)).copied().or_else(|| names(l)).map(Into::into)
}
pub fn line(text: &str) {
    let clean: String = no_quotes(text).chars().take(600).map(|c| if c.is_control() { ' ' } else { c }).collect();
    let Some(f) = FILE.get().and_then(|f| f.lock().ok()) else { eprintln!("{clean}"); return };
    if std::fs::metadata(&*f).is_ok_and(|m| m.len() > 2_000_000) { let _ = std::fs::rename(&*f, f.with_extension("log.1")); }
    if let Ok(mut o) = std::fs::OpenOptions::new().create(true).append(true).open(&*f) { let _ = writeln!(o, "{} {clean}", now()); }
}
#[cfg(test)]
mod tests {
    use super::*;
    const P: &str = "my secret PLANTED sentence";
    #[test] fn a_reason_says_its_kind_only() {
        assert_eq!(kind("The image to upscale no longer exists."), "The image to upscale no longer exists.");
        assert_eq!(kind(&format!("The music engine reported: {P}, Out Of Memory")), "The music engine reported: out of memory");
        assert_eq!(kind(&format!("The music engine stopped unexpectedly (code 1). Last error: ValueError: {P}")), "The music engine stopped unexpectedly (code 1). Last error: ValueError");
        assert!(!kind(&format!("The image engine reported: {P}")).contains("PLANTED"));
        assert_eq!(no_quotes(&format!("the sign-in: invalid type: string \"{P} {P}\", expected u64 for \"n\"")), "the sign-in: invalid type: string \"...\", expected u64 for \"n\"");
    }
    #[test] fn of_an_engine_s_lines_only_the_kind_stays() {
        for l in [format!("generate: formatted_prompt={P}"), format!("unparsed peg output: {P}"), P.into(), format!("srv got exception: {{\"error\":\"{P}\"}}"), format!("an error about {P}")] { assert_eq!(of_an_engine(&l), None, "{l}"); }
        assert_eq!(of_an_engine(&format!("torch.cuda.OutOfMemoryError: {P}")).as_deref(), Some("OutOfMemoryError")); assert_eq!(of_an_engine(&format!("vk::Queue::submit: ErrorDeviceLost {P}")).as_deref(), Some("ErrorDeviceLost"));
        assert_eq!(of_an_engine("/src/ggml.c:12: GGML_ASSERT(n > 0) failed").as_deref(), Some("/src/ggml.c:12: GGML_ASSERT(n > 0) failed"));
    }
    #[test] fn looks_like_a_date() { let n = super::now(); assert!(n.len() == 20 && n.starts_with("20") && n.ends_with('Z'), "{n}"); } }
