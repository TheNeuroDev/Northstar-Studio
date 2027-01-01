//! Opens the database of a store from outside the program, as the account that runs the tests: the key file, the system's lock, the key.
//! Written once more here on purpose, not taken from the program: it also says what the files have to look like.
//! A test that uses it says `mod open; use open::seal;` (platform\keep.rs looks for it there).
#![allow(dead_code, unused_imports, clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
#[path = "../../src/platform/mod.rs"]
pub mod platform;
#[path = "../../src/seal.rs"]
pub mod seal;
use base64::{Engine, engine::general_purpose::STANDARD as B64};

pub fn key(data: &std::path::Path) -> [u8; 32] {
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(data.join("northstar.key")).unwrap()).unwrap();
    let locks = v["locks"].as_array().unwrap();
    locks.iter().find_map(|l| { let k = platform::keep::KEEPERS.iter().find(|k| l["kind"] == k.kind)?; (k.open)(&B64.decode(l["sealed"].as_str()?).ok()?).ok() }).unwrap().try_into().unwrap()
}
pub fn open(data: &std::path::Path) -> rusqlite::Connection {
    let k = key(data);
    let hex = |what: &str, n: usize| seal::derive(&k, what.as_bytes()).unwrap()[..n].iter().map(|b| format!("{b:02x}")).collect::<String>();
    let c = rusqlite::Connection::open(data.join("northstar.db")).unwrap();
    c.execute_batch(&format!("PRAGMA key = \"x'{}{}'\";", hex("database", 32), hex("id", 16))).unwrap();
    c
}
