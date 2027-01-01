//! Your password. It is never kept: only what Argon2id makes of it, which costs 64 MB and a good part of a second for each guess. From the
//! same work come two values that tell nothing about each other: one to check it, and one that can seal the key of the store (data\key.rs).
use crate::seal;
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const MEMORY: u32 = 64 * 1024; // KiB
const LEAST: u32 = 8;
const LONGEST: usize = 1024; // bytes

/// How a password is worked on. It stands beside what came of it, so a later version can take more.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Way { pub salt: [u8; 16], pub memory: u32, pub rounds: u32 }
/// What the work gave. It opens the files, so it is never written down and never said.
pub struct Root([u8; 32]);
impl Root {
    pub fn check(&self) -> Result<[u8; 32], String> { seal::derive(&self.0, b"sign-in") }
    pub fn files(&self) -> Result<[u8; 32], String> { seal::derive(&self.0, b"files") }
}
impl Way {
    pub fn read(v: &Value) -> Option<Way> {
        let n = |k: &str, from: u32, to: u32| v.get(k)?.as_u64().and_then(|n| u32::try_from(n).ok()).filter(|n| (from..=to).contains(n));
        Some(Way { salt: B64.decode(v.get("salt")?.as_str()?).ok()?.try_into().ok()?, memory: n("memory", 8, 1 << 20)?, rounds: n("rounds", 1, 64)? })
    }
    pub fn write(&self) -> Value { json!({ "salt": B64.encode(self.salt), "memory": self.memory, "rounds": self.rounds }) }
    pub fn work(&self, password: &str) -> Result<Root, String> { self.raw(password).map(Root) }
    /// Argon2id and nothing more, as other programs make it: the key of an export (manage\lockbox.rs).
    pub fn raw(&self, password: &str) -> Result<[u8; 32], String> {
        let mut r = [0u8; 32];
        openssl::kdf::argon2id(None, password.as_bytes(), &self.salt, None, None, self.rounds, 1, self.memory, &mut r).map_err(|e| e.to_string())?;
        Ok(r)
    }
    /// A new one, as slow as this computer can do in about half a second. The tests take less.
    pub fn new() -> Result<Way, String> {
        let mut salt = [0u8; 16];
        getrandom::fill(&mut salt).map_err(|e| e.to_string())?;
        if cfg!(test) { return Ok(Way { salt, memory: 256, rounds: 1 }); }
        let (mut w, t) = (Way { salt, memory: MEMORY, rounds: 3 }, Instant::now());
        w.work("how fast is this computer")?;
        w.rounds = rounds(t.elapsed());
        Ok(w)
    }
}
/// `three`: how long three rounds took.
fn rounds(three: Duration) -> u32 { (1500 / u32::try_from(three.as_millis()).unwrap_or(u32::MAX).max(1)).clamp(3, 12) }

/// The only rule. None: it will do.
pub fn too_weak(p: &str) -> Option<&'static str> {
    if (p.chars().count() as u32) < LEAST { Some("Your password needs at least 8 characters.") } else if p.len() > LONGEST { Some("That password is too long.") } else { None }
}
/// Takes the same time wherever the two differ.
pub fn same(a: &[u8], b: &[u8]) -> bool { a.len() == b.len() && openssl::memcmp::eq(a, b) }

/// How long to wait after so many wrong tries in a row, in milliseconds: twice as long each time, a quarter of an hour at most. `free`: how
/// many don't count.
pub fn wait(wrong: u32, free: u32) -> i64 { match wrong.saturating_sub(free) { 0 => 0, n => (5_000i64 << (n - 1).min(8)).min(900_000) } }
/// How much of it is left. A clock that was turned back never makes it longer.
pub fn left(wrong: u32, free: u32, last: i64, now: i64) -> i64 { let w = wait(wrong, free); (last.saturating_add(w) - now).clamp(0, w) }

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
    #[test]
    fn argon2id_as_others_make_it() {
        // The same as Python's "cryptography" makes of it.
        let w = Way { salt: *b"somesaltSOMESALT", memory: 256, rounds: 2 };
        assert_eq!(hex(&w.work("password").unwrap().0), OTHER);
        assert_ne!(hex(&w.work("passwore").unwrap().0), OTHER);
        assert_ne!(hex(&Way { rounds: 3, ..w.clone() }.work("password").unwrap().0), OTHER);
        assert_eq!(Way::read(&w.write()), Some(w));
    }
    pub const OTHER: &str = "6c56136dbd6e3a6a82767bef6105bf931032f526548970a02869fad8aa8e9924";
    #[test]
    fn the_two_values_and_the_rules() {
        let r = Way::new().unwrap().work("a long sentence").unwrap();
        assert!(r.check().unwrap() != r.files().unwrap() && r.check().unwrap() != r.0);
        assert!(too_weak("1234567").is_some() && too_weak("ééééééé").is_some() && too_weak("éééééééé").is_none() && too_weak("        ").is_none() && too_weak(&"x".repeat(1025)).is_some());
        assert!(same(b"ab", b"ab") && !same(b"ab", b"ac") && !same(b"ab", b"abc") && same(b"", b""));
        for bad in ["{}", r#"{"salt":"AAAA","memory":256,"rounds":1}"#, r#"{"salt":"AAAAAAAAAAAAAAAAAAAAAA==","memory":4000000,"rounds":1}"#, r#"{"salt":"AAAAAAAAAAAAAAAAAAAAAA==","memory":256,"rounds":0}"#] { assert!(Way::read(&serde_json::from_str(bad).unwrap()).is_none(), "{bad}"); }
    }
    #[test]
    fn how_long_it_waits() {
        assert_eq!((0..15).map(|n| wait(n, 4) / 1000).collect::<Vec<_>>(), [0, 0, 0, 0, 0, 5, 10, 20, 40, 80, 160, 320, 640, 900, 900]);
        assert_eq!((left(5, 4, 1000, 1000), left(5, 4, 1000, 5999), left(5, 4, 1000, 6000), left(5, 4, 1000, -90_000_000), left(4, 4, 1000, 1000)), (5000, 1, 0, 5000, 0));
        assert_eq!([1u64, 200, 375, 1500, 9000].map(|m| rounds(Duration::from_millis(m))), [12, 7, 4, 3, 3]);
    }
}
