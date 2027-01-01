#![allow(clippy::unwrap_used, clippy::indexing_slicing)]
use super::{super::keys, *};
use openssl::{hash::MessageDigest, pkey::{PKey, Private}, rsa::Rsa, sign::Signer};

fn key() -> (PKey<Private>, String) { let r = Rsa::generate(3072).unwrap(); let n = STANDARD.encode(r.n().to_vec()); (PKey::from_rsa(r).unwrap(), n) }
fn sign(k: &PKey<Private>, b: &[u8]) -> Vec<u8> { let mut s = Signer::new(MessageDigest::sha256(), k).unwrap(); s.update(b).unwrap(); STANDARD.encode(s.sign_to_vec().unwrap()).into_bytes() }
/// As scripts\release-list.ps1 writes it.
fn list(tag: &str, date: &str) -> Vec<u8> { format!("{{\n    \"northstar\":  1,\n    \"tag\":  \"{tag}\",\n    \"commit\":  \"{}\",\n{}    \"files\":  [\n                  {{\n                      \"name\":  \"{PROGRAM}\",\n                      \"bytes\":  200,\n                      \"sha256\":  \"{}\"\n                  }}\n              ]\n}}\n", "a".repeat(40), if date.is_empty() { String::new() } else { format!("    \"date\":  \"{date}\",\n") }, "b".repeat(64)).into_bytes() }

#[test]
fn only_what_the_owner_signed_for_this_version_counts() {
    let ((k, n), (other, m)) = (key(), key());
    let (one, both) = (vec![n.clone()], vec![m.clone(), n.clone()]);
    let here = ("v1.0.0", "2027-01-01T00:00:00Z");
    let l = list("v1.0.1", "2027-02-01T00:00:00Z");
    let s = sign(&k, &l);
    let why = |l: &[u8], s: &[u8], keys: &[String], tag: &str| check(l, s, keys, tag, here).unwrap_err().0;
    let good = List { tag: "v1.0.1".into(), commit: "a".repeat(40), bytes: 200, sha: "b".repeat(64) };
    assert_eq!(check(&l, &s, &one, "v1.0.1", here).as_ref(), Ok(&good));
    assert_eq!(check(&l, &s, &both, "v1.0.1", here).as_ref(), Ok(&good), "the spare one counts as well");
    assert_eq!(check(&l, &[&s[..], b"\r\n"].concat(), &one, "v1.0.1", here).as_ref(), Ok(&good), "a line end after the signature");

    for (what, l, s, keys) in [("a changed list", [&l[..], b" "].concat(), s.clone(), one.clone()), ("another key", l.clone(), sign(&other, &l), one.clone()), ("no signature", l.clone(), Vec::new(), one.clone()), ("a cut one", l.clone(), s[..400].to_vec(), one.clone()), ("no base64", l.clone(), b"!".repeat(512), one), ("no key", l.clone(), s.clone(), Vec::new())] {
        let w = check(&l, &s, &keys, "v1.0.1", here).unwrap_err().0;
        assert!(w.contains("isn't signed with Northstar's key") && w.ends_with("Nothing was changed."), "{what}: {w}");
    }
    let keys = std::slice::from_ref(&n);
    assert!(why(&l, &s, keys, "v1.0.2").contains("another version"), "an older list under a newer name");
    let signed = |l: Vec<u8>, tag: &str| { let s = sign(&k, &l); why(&l, &s, keys, tag) };
    for (tag, date) in [("v0.9.0", "2027-02-01T00:00:00Z"), ("v1.0.0", ""), ("v1.0.0-rc.1", ""), ("v1.0.1", "2026-12-31T23:59:59Z"), ("vnext", "")] { assert!(signed(list(tag, date), tag).contains("isn't newer than the one that is here"), "{tag} {date}"); }
    assert!(signed(list("v1.0.1", "yesterday"), "v1.0.1").contains("can't be read"));
    assert_eq!(check(&list("v1.0.1", ""), &sign(&k, &list("v1.0.1", "")), keys, "v1.0.1", here).as_ref(), Ok(&good), "a list without a date goes by its version");
    let text = |a: &str, b: &str| String::from_utf8(l.clone()).unwrap().replace(a, b).into_bytes();
    assert!(signed(text("\"northstar\":  1", "\"northstar\":  2"), "v1.0.1").contains("install line"), "a kind of list that isn't known yet");
    assert!(signed(text(PROGRAM, "notes.txt"), "v1.0.1").contains("no program for this computer"));
}
#[test]
fn the_keys_come_out_of_the_install_line() {
    let (a, b) = ("A".repeat(512), "b+/9".repeat(128));
    for (t, is) in [(String::new(), vec![]), ("    $Signer = ''\r\n".into(), vec![]), (format!("# $Signer = 'x' is the key\r\n    $Signer = '{a}'\r\n    $x = 'y'\n"), vec![&a]), (format!("$Signer = '{a}', '{b}'   # it's the spare\n"), vec![&a, &b]), (format!("$Signer = '{a}', ''"), vec![&a])] { assert_eq!(keys::of(&t).unwrap().iter().collect::<Vec<_>>(), is, "{t}"); }
    for t in [format!("$Signer = '{}'", &a[1..]), format!("$Signer = '{}='", &a[1..]), format!("$Signer = '{a}', '{b}', '{a}'")] { assert!(keys::of(&t).is_err(), "{t}"); }
    assert_eq!(keys::of(&std::fs::read_to_string("../get.ps1").unwrap()).unwrap().join(" "), env!("NORTHSTAR_SIGNERS"), "what was built in is what stands there");
    assert!(DATE.is_empty() || DATE.len() == 20, "{DATE}");
}
