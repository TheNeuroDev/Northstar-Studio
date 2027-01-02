//! Is this release really Northstar's? Each one has a list of its files, `release.json`, and the signature over that list's exact bytes,
//! `release.json.sig`, made with a key that only the owner has (scripts\release-list.ps1: RSA 3072, SHA-256, PKCS#1 v1.5, in base64).
//!   { "northstar": 1, "tag": "v1.0.1", "commit": "<40>", "date": "2027-01-05T10:00:00Z", "files": [ { "name", "bytes", "sha256" } ] }
//! GitHub only carries these files. What it says about them (names, sizes, checksums) counts for nothing here.
use super::projects::later;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::Value;

pub const LIST: &str = "release.json";
pub const SIGN: &str = "release.json.sig";
/// The program, which brings all of Northstar's own files with it.
pub const PROGRAM: &str = "northstar-windows-x64.exe";
/// When the state that this program was built from was written. "": nobody knows.
const DATE: &str = env!("NORTHSTAR_DATE");

/// The one in use and a spare. None: this program can't tell a real release from another one, so it puts none in.
pub fn keys() -> Vec<String> {
    let built = env!("NORTHSTAR_SIGNERS").to_string();
    // The tests make their own. A finished program never listens to this.
    let k = if cfg!(debug_assertions) { std::env::var("NORTHSTAR_TEST_SIGNERS").unwrap_or(built) } else { built };
    k.split_whitespace().map(str::to_string).collect()
}
/// What to do as long as there is no key. `v`: the version that is there, if one is.
pub fn by_line(v: &str) -> String {
    let what = if v.is_empty() { "A new version of Northstar can't be put in from here yet".to_string() } else { format!("Version {} is there, but it can't be put in from here yet", v.trim_start_matches('v')) };
    format!("{what}: paste the install line from Northstar's page on GitHub once more, and everything of yours stays.")
}

#[derive(Debug, PartialEq, Eq)]
pub struct List { pub tag: String, pub commit: String, /// Of the program.
    pub bytes: u64, pub sha: String }
/// What is wrong in a sentence, and the details.
type No = (String, String);
fn good(list: &[u8], sign: &[u8], keys: &[String]) -> bool {
    let Ok(sign) = STANDARD.decode(sign.trim_ascii()) else { return false };
    keys.iter().filter_map(|k| STANDARD.decode(k).ok()).any(|n| ring::signature::RsaPublicKeyComponents { n, e: vec![1, 0, 1] }.verify(&ring::signature::RSA_PKCS1_2048_8192_SHA256, list, &sign).is_ok())
}
/// The list, if it is signed, is the one of `tag`, and that is newer than `now`.
pub fn read(list: &[u8], sign: &[u8], keys: &[String], tag: &str, now: &str) -> Result<List, No> { check(list, sign, keys, tag, (now, DATE)) }
fn check(list: &[u8], sign: &[u8], keys: &[String], tag: &str, (now, date): (&str, &str)) -> Result<List, No> {
    let no = |why: &str, d: String| (format!("{why}, so nothing of it was used. Nothing was changed."), d);
    // First of all: nothing of it is even looked at before.
    if !good(list, sign, keys) { return Err(no("This version's list of files isn't signed with Northstar's key", format!("{LIST} of {tag}"))); }
    let v: Value = serde_json::from_slice(list).unwrap_or_default();
    let t = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    if v.get("northstar").and_then(Value::as_u64) != Some(1) { return Err((by_line(tag), format!("{LIST} is of a newer kind"))); }
    let l = List { tag: t(&v, "tag"), commit: t(&v, "commit"), bytes: 0, sha: String::new() };
    if l.tag != tag { return Err(no("The signed list is the one of another version", format!("{} instead of {tag}", l.tag))); }
    let made = t(&v, "date");
    let is_date = |d: &str| d.len() == 20 && d.bytes().zip(b"0000-00-00T00:00:00Z".iter()).all(|(a, b)| if *b == b'0' { a.is_ascii_digit() } else { a == *b });
    if !made.is_empty() && !is_date(&made) { return Err(no("The signed list can't be read", format!("date {made}"))); }
    // Both are in UTC and of one length, so the order of the letters is the order of time.
    if !later(tag, now) || (is_date(date) && !made.is_empty() && *made < *date) { return Err(no("This version isn't newer than the one that is here", format!("{tag} of {made}, and here {now} of {date}"))); }
    let f = v.get("files").and_then(Value::as_array).into_iter().flatten().find(|f| t(f, "name") == PROGRAM).cloned().unwrap_or_default();
    let (bytes, sha) = (f.get("bytes").and_then(Value::as_u64).unwrap_or(0), t(&f, "sha256"));
    if bytes == 0 || sha.len() != 64 { return Err(no("The signed list names no program for this computer", format!("{PROGRAM} is not in it"))); }
    Ok(List { bytes, sha, ..l })
}

#[cfg(test)]
#[path = "signed_test.rs"]
mod tests;
