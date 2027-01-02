#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::*;
use std::io::Cursor;

fn lock(b: &[u8], p: &str) -> Vec<u8> { let mut l = Lock::new(Vec::new(), p).unwrap(); for c in b.chunks(70_001) { l.write_all(c).unwrap(); } l.end().unwrap() }
fn open(b: &[u8], p: &str) -> Result<Vec<u8>, String> { let mut u = Unlock::with_password(Cursor::new(b.to_vec()), p).map_err(|e| format!("{e:?}"))?; let mut o = Vec::new(); u.read_to_end(&mut o).map_err(|e| e.to_string())?; Ok(o) }
fn words(n: usize) -> Vec<u8> { (0..n).map(|i| (i * 31 % 251) as u8).collect() }

#[test]
fn it_comes_out_as_it_went_in() {
    for n in [0, 1, PIECE - 1, PIECE, PIECE + 1, 2 * PIECE, 3 * PIECE + 77] {
        let (b, l) = (words(n), lock(&words(n), "a b\u{e9}"));
        assert_eq!(l.len(), HEAD + n + SEAL * n.div_ceil(PIECE).max(1), "{n}");
        assert!(open(&l, "a b\u{e9}").unwrap() == b, "{n}");
        assert_eq!(open(&l, "a be"), Err("Wrong".into()));
        assert!(n < 50 || !l.windows(50).any(|w| w == &b[..50]));
        assert!(lock(&b, "a b\u{e9}") != l, "never twice the same");
    }
    let l = lock(&words(3 * PIECE), "p");
    assert!(locked(&mut &l[..]).unwrap() && !locked(&mut &b"PK\x03\x04 and more"[..]).unwrap() && !locked(&mut &b""[..]).unwrap());
    let mut u = Unlock::with_password(Cursor::new(l), "p").unwrap();
    for at in [2 * PIECE + 5, 7, PIECE - 3] { let mut b = [0u8; 9]; u.seek(SeekFrom::Start(at as u64)).unwrap(); u.read_exact(&mut b).unwrap(); assert_eq!(b, words(3 * PIECE)[at..at + 9]); }
    assert_eq!(u.seek(SeekFrom::End(0)).unwrap(), 3 * PIECE as u64);
    assert_eq!(u.read(&mut [0; 5]).unwrap(), 0);
    let k = u.key();
    assert!(Unlock::with_key(Cursor::new(lock(b"other", "p")), k).is_err(), "a key is for one file");
}
/// The same file, made by another program (Python's hashlib and cryptography).
#[test]
fn another_programs_file_opens() {
    let hex = "4e534c4f434b0d0a0114000003e8000102030405060708090a0b0c0d0e0fe99b0654a71bc14356ea257d061df4723df5bb8fe09b27c42179fdce3aed7562";
    let b: Vec<u8> = (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap()).collect();
    assert_eq!(open(&b, "p\u{e4}sswort 1"), Ok(b"hello, Northstar".to_vec()));
    assert_eq!(open(&b, "passwort 1"), Err("Wrong".into()));
}
#[test]
fn whatever_was_changed_is_noticed() {
    let b = words(3 * PIECE + 500);
    let l = lock(&b, "p");
    let step = PIECE + SEAL;
    // Every region: each byte of the head, and the start, middle, end and seal of every piece.
    let mut places: Vec<usize> = (0..HEAD).collect();
    for p in 0..4 { let from = HEAD + p * step; let to = (from + step).min(l.len()); for i in [from, from + 1, (from + to) / 2, to - SEAL - 1, to - SEAL, to - 1] { places.push(i); } }
    for i in places { if (10..14).contains(&i) { continue; } let mut x = l.clone(); x[i] ^= 1; assert!(open(&x, "p").is_err(), "byte {i}"); }
    for (i, v) in [(10, 0xff), (12, 9)] { let mut x = l.clone(); x[i] = v; assert!(open(&x, "p").is_err(), "the rounds"); }
    let cut = |r: std::ops::Range<usize>| { let mut x = l.clone(); x.drain(r); x };
    for n in [0, 5, HEAD, HEAD + 5, HEAD + 16, HEAD + step - 1, HEAD + step, HEAD + 2 * step, HEAD + 3 * step, l.len() - 1] { let r = open(&l[..n], "p"); assert!(r.is_err(), "cut at {n}"); if n >= HEAD + step { assert_eq!(r, Err("Damaged".into()), "cut at {n}: that isn't the password"); } }
    assert!(open(&cut(HEAD + step..HEAD + 2 * step), "p").is_err(), "one is missing");
    assert_eq!(open(&cut(HEAD..HEAD + step), "p"), Err("Wrong".into()), "the first is missing");
    let mut x = l.clone();
    for k in 0..step { x.swap(HEAD + step + k, HEAD + 2 * step + k); }
    assert!(open(&x, "p").is_err(), "two changed places");
    let mut x = l.clone();
    x.extend_from_slice(b"more");
    assert!(open(&x, "p").is_err());
    let other = lock(&b, "p");
    let mut x = l;
    x[HEAD + step..HEAD + 2 * step].copy_from_slice(&other[HEAD + step..HEAD + 2 * step]);
    assert!(open(&x, "p").is_err(), "a piece of another file with the same password");
    let mut newer = other;
    newer[8] = 2;
    assert_eq!(open(&newer, "p"), Err("Newer".into()));
}
