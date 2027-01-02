//! Passkeys from a pretend device, and every way to bend one.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::*;
#[path = "../../tests/open/passkey.rs"]
pub mod fake;
use fake::{Device, client as said};
use serde_json::json;

const ASKED: Asked = Asked { challenge: b"0123456789abcdef0123456789abcdef", name: "localhost", origin: "http://localhost:1240" };
fn asked() -> Value { json!({ "challenge": B64.encode(ASKED.challenge), "rp": { "id": "localhost" }, "rpId": "localhost", "authenticatorSelection": { "userVerification": "required" } }) }
fn made(d: &Device) -> New { new(&d.create(&asked(), ASKED.name, ASKED.origin), &ASKED).unwrap() }

/// Made and signed by another program (Python's "cryptography"), with its own way of writing it all down: P-256, then RSA.
const OTHERS: [&str; 4] = [
    r#"{"id": "HrhfTWoyNM56y4xRx1kw8S6VJRc", "client": "eyJ0eXBlIjoid2ViYXV0aG4uY3JlYXRlIiwiY2hhbGxlbmdlIjoiQUFFQ0F3UUZCZ2NJQ1FvTERBME9EeEFSRWhNVUZSWVhHQmthR3h3ZEhoOCIsIm9yaWdpbiI6Imh0dHA6Ly9sb2NhbGhvc3Q6MTI0MCIsImNyb3NzT3JpZ2luIjpmYWxzZX0", "attestation": "o2NmbXRkbm9uZWdhdHRTdG10oGhhdXRoRGF0YVimSZYN5YgOjGh0NBcPZHZgW4_krrmihjLHmVzzuoMdl2PFAAAAAAAAAAAAAAAAAAAAAAAAAAAAFB64X01qMjTOesuMUcdZMPEulSUXpQECAyYgASFYINXIzNuk99_VK-2gGl5bncQcYHGlJd5CVQMjF_HeCy0pIlggMg8HVKw_jpavhvNEzWw8-ZhwXhDNWlOSsiOajZ3KzuOha2NyZWRQcm90ZWN0Ag"}"#,
    r#"{"id": "HrhfTWoyNM56y4xRx1kw8S6VJRc", "client": "eyJ0eXBlIjoid2ViYXV0aG4uZ2V0IiwiY2hhbGxlbmdlIjoiQUFFQ0F3UUZCZ2NJQ1FvTERBME9EeEFSRWhNVUZSWVhHQmthR3h3ZEhoOCIsIm9yaWdpbiI6Imh0dHA6Ly9sb2NhbGhvc3Q6MTI0MCIsImNyb3NzT3JpZ2luIjpmYWxzZX0", "device": "SZYN5YgOjGh0NBcPZHZgW4_krrmihjLHmVzzuoMdl2MdAAAAAA", "signature": "MEYCIQC3Rl__kH4WrYLemFC2aDHFHir8T2ujOE8c_XLB2RjHrgIhAIaTgJRckBdc6zmz0eZb_bkZ1ae5bn2Jm_JG_M8iCybQ"}"#,
    r#"{"id": "9faRaLujz6HiqA3_g5tI2zbfNvo", "client": "eyJ0eXBlIjoid2ViYXV0aG4uY3JlYXRlIiwiY2hhbGxlbmdlIjoiQUFFQ0F3UUZCZ2NJQ1FvTERBME9EeEFSRWhNVUZSWVhHQmthR3h3ZEhoOCIsIm9yaWdpbiI6Imh0dHA6Ly9sb2NhbGhvc3Q6MTI0MCIsImNyb3NzT3JpZ2luIjpmYWxzZX0", "attestation": "o2NmbXRkbm9uZWdhdHRTdG10oGhhdXRoRGF0YVkBaUmWDeWIDoxodDQXD2R2YFuP5K65ooYyx5lc87qDHZdjxQAAAAAAAAAAAAAAAAAAAAAAAAAAABT19pFou6PPoeKoDf-Dm0jbNt82-qQBAwM5AQAgWQEAtLzwPBBGnbSVNMwbV0rHGQggy1eKUcMBFOg8C5wRzWF9_C3rU49-xTY5LZAqy_trAO-9gspZZd8vIL49XC1MvMyXtf06RuILYfE043cRye9Bxa2Qi_Y8YgY5UhWqrkXZg_eFb7XB5j17Jbsco75OLHF2ZoSoQoiAA6wavnj6XIs-u8zSEgEbHp5myBwYM9VeFj6LCOd4bIgAuklPsoN-HUcLlioywkLMLttAiCFAzqKHD_2ewXXQVPUYmNjzs2EzNwyv4lTM7unn6kMeEBiadbWQsUUMU-ve0nFa_0zehh7UkBnkgRqREJUzk7k6t5HdU5u_P6eTVHdGwwKv6LjSqyFDAQABoWtjcmVkUHJvdGVjdAI"}"#,
    r#"{"id": "9faRaLujz6HiqA3_g5tI2zbfNvo", "client": "eyJ0eXBlIjoid2ViYXV0aG4uZ2V0IiwiY2hhbGxlbmdlIjoiQUFFQ0F3UUZCZ2NJQ1FvTERBME9EeEFSRWhNVUZSWVhHQmthR3h3ZEhoOCIsIm9yaWdpbiI6Imh0dHA6Ly9sb2NhbGhvc3Q6MTI0MCIsImNyb3NzT3JpZ2luIjpmYWxzZX0", "device": "SZYN5YgOjGh0NBcPZHZgW4_krrmihjLHmVzzuoMdl2MdAAAAAA", "signature": "Y482w4Xn2EFGvoz3P3vXLMGM9G27bsBiQM1TxyaikQZeyZfl9X3b-1s-bl5ICit1YW6uMBwIVkUFaINr_0j9bewriOZOBASbfFFtAbGcFh2axem_U5MBQwIG8QSmarS9S9BbyJJy8ICwtQ48h2LQW8FpONj7kA88tPa-gJX2z2VFujgjeFRIWcqASqo4Vg59_u75krOvdmtjD2ZsavPUfq2IiMsgDvjo7vYqCP1VsL-QRSgcuxFQ_N5GdkY_vJkZbc2ItR5-HX2E8TGKcHofvXWeWUN4c4Oigo1IB3-UHD0_gXdcqdSKn5dHupPaHdRlvONuWdGbHP7CMKmebHX63Q"}"#,
];
#[test]
fn passkeys_from_another_program() {
    let a = Asked { challenge: &(0..32).collect::<Vec<u8>>(), ..ASKED };
    for l in OTHERS.chunks(2) {
        let (n, u) = (serde_json::from_str(l[0]).unwrap(), serde_json::from_str(l[1]).unwrap());
        let k = new(&n, &a).unwrap();
        assert_eq!((k.count, used(&u, &a, &k.key, 0), id_of(&u).unwrap() == k.id), (0, Ok(0), true));
        assert_eq!(used(&u, &a, &k.key, 1), Err("the passkey seems to have been copied"));
    }
    let (n, u) = (serde_json::from_str(OTHERS[0]).unwrap(), serde_json::from_str(OTHERS[3]).unwrap());
    assert_eq!(used(&u, &a, &new(&n, &a).unwrap().key, 0), Err("the signature is wrong"), "another passkey's key");
}
#[test]
fn made_and_used() {
    for rsa in [false, true] {
        let mut d = Device::new(rsa);
        let k = made(&d);
        assert_eq!((&k.id, k.count), (&d.id, 1));
        let mut count = k.count;
        for _ in 0..3 { count = used(&{ d.count += 1; d.sign(&d.part("localhost", 5), &said("webauthn.get", &B64.encode(ASKED.challenge), ASKED.origin)) }, &ASKED, &k.key, count).unwrap(); }
        assert_eq!(count, 4);
    }
}
#[test]
fn a_sign_in_that_was_bent_is_refused() {
    let mut d = Device::new(false);
    let k = made(&d);
    d.count = 5;
    let c = B64.encode(ASKED.challenge);
    let (part, page) = (d.part("localhost", 5), said("webauthn.get", &c, ASKED.origin));
    let no = |v: &Value, count| used(v, &ASKED, &k.key, count).unwrap_err();
    assert_eq!(used(&d.sign(&part, &page), &ASKED, &k.key, 4), Ok(5));
    // the same one again, and one from a copy that is behind
    for n in [5, 6, u32::MAX] { assert_eq!(no(&d.sign(&part, &page), n), "the passkey seems to have been copied"); }
    d.count = 0;
    assert_eq!(no(&d.sign(&d.part("localhost", 5), &page), 4), "the passkey seems to have been copied");
    d.count = 5;
    for (origin, is) in [("http://localhost:1241", "it comes from another page"), ("https://localhost:1240", "it comes from another page"), ("http://localhost:1240.evil.test", "it comes from another page"), ("http://LOCALHOST:1240", "it comes from another page"), ("", "it comes from another page")] { assert_eq!(no(&d.sign(&part, &said("webauthn.get", &c, origin)), 4), is, "{origin}"); }
    for (what, ch, is) in [("webauthn.create", c.as_str(), "it answers another question"), ("", &c, "it answers another question"), ("webauthn.get", "", "it answers an older question"), ("webauthn.get", "AAAA", "it answers an older question"), ("webauthn.get", &B64.encode([7u8; 32]), "it answers an older question")] { assert_eq!(no(&d.sign(&part, &said(what, ch, ASKED.origin)), 4), is); }
    let crossed = String::from_utf8(page.clone()).unwrap().replace("\"crossOrigin\":false", "\"crossOrigin\":true").into_bytes();
    assert_eq!(no(&d.sign(&part, &crossed), 4), "it comes from another page");
    for name in ["studio.example.test", "LOCALHOST", ""] { assert_eq!(no(&d.sign(&d.part(name, 5), &page), 4), "the passkey belongs to another name"); }
    assert_eq!(no(&d.sign(&d.part("localhost", 4), &page), 4), "nobody was there");
    assert_eq!(no(&d.sign(&d.part("localhost", 1), &page), 4), "the device did not check who you are");
    assert_eq!(no(&d.sign(&[&part[..], &[0]].concat(), &page), 4), "something is behind the device's part");
    // any bit of what was signed, or of the signature
    let good = d.sign(&part, &page);
    for f in ["device", "client", "signature"] {
        let b = B64.decode(good[f].as_str().unwrap()).unwrap();
        for i in 0..b.len() {
            let mut x = b.clone(); x[i] ^= 1;
            let mut v = good.clone(); v[f] = json!(B64.encode(&x)); assert!(used(&v, &ASKED, &k.key, 4).is_err(), "{f} {i}");
            let mut v = good.clone(); v[f] = json!(B64.encode(&b[..i])); assert!(used(&v, &ASKED, &k.key, 4).is_err(), "{f} cut at {i}");
        }
        let mut v = good.clone(); v.as_object_mut().unwrap().remove(f); assert!(used(&v, &ASKED, &k.key, 4).is_err());
        for bad in [json!(5), json!("%%%"), json!(null)] { let mut v = good.clone(); v[f] = bad; assert!(used(&v, &ASKED, &k.key, 4).is_err()); }
    }
    let other = made(&Device::new(false));
    assert_eq!(used(&good, &ASKED, &other.key, 4), Err("the signature is wrong"));
    assert!(used(&good, &Asked { origin: "", ..ASKED }, &k.key, 4).is_err() && used(&good, &Asked { challenge: b"", ..ASKED }, &k.key, 4).is_err());
}
#[test]
fn a_new_passkey_that_was_bent_is_refused() {
    let d = Device::new(false);
    let good = d.create(&asked(), "localhost", ASKED.origin);
    let with = |part: &[u8]| { let mut v = good.clone(); v["attestation"] = json!(B64.encode(Device::attest(part))); new(&v, &ASKED) };
    let part = d.with_key("localhost", &d.cose());
    assert!(with(&part).is_ok());
    // cut anywhere, inside and outside
    for i in 0..part.len() { assert!(with(&part[..i]).is_err(), "{i}"); }
    let whole = B64.decode(good["attestation"].as_str().unwrap()).unwrap();
    for i in 0..whole.len() { let mut v = good.clone(); v["attestation"] = json!(B64.encode(&whole[..i])); assert!(new(&v, &ASKED).is_err(), "{i}"); }
    assert_eq!(with(&[&part[..], &[0]].concat()), Err("something is behind the passkey"));
    assert!(with(&d.with_key("else", &d.cose())).is_err() && with(&d.part("localhost", 5)).is_err());
    for flags in [0x00, 0x01, 0x04] { let x = Device { flags, key: d.key.clone(), id: d.id.clone(), more: vec![], count: 1 }; assert!(with(&x.with_key("localhost", &x.cose())).is_err(), "{flags}"); }
    // with what an extension adds, and then only one
    let x = Device { flags: 0x85, key: d.key.clone(), id: d.id.clone(), more: vec![0xa1, 0x61, b'a', 0xf5], count: 1 };
    assert!(with(&x.with_key("localhost", &x.cose())).is_ok() && with(&[x.with_key("localhost", &x.cose()), vec![0xa0]].concat()).is_err());
    // another name outside than inside
    let mut v = good.clone(); v["id"] = json!(B64.encode([1u8; 32])); assert!(new(&v, &ASKED).is_err());
    let mut v = good.clone(); v["client"] = json!(B64.encode(said("webauthn.get", &B64.encode(ASKED.challenge), ASKED.origin))); assert!(new(&v, &ASKED).is_err());
    // keys that are none: a point beside the curve, another curve, another kind, a short RSA key, an empty one
    let c = d.cose();
    let mut off = c.clone(); *off.last_mut().unwrap() ^= 1; assert!(with(&d.with_key("localhost", &off)).is_err());
    let mut p384 = c.clone(); p384[6] = 2; assert!(with(&d.with_key("localhost", &p384)).is_err(), "{:?}", &c[..8]);
    let ed = [&[0xa4, 0x01, 0x01, 0x03, 0x27, 0x20, 0x06, 0x21][..], &fake::bytes(&[9; 32])].concat(); assert!(with(&d.with_key("localhost", &ed)).is_err());
    let small = Device { key: PKey::from_rsa(Rsa::generate(1024).unwrap()).unwrap(), ..Device::new(false) }; assert!(with(&small.with_key("localhost", &small.cose())).is_err());
    assert!(with(&d.with_key("localhost", &[0xa0])).is_err() && with(&d.with_key("localhost", &[0x80])).is_err());
}
#[test]
fn nothing_that_is_sent_makes_it_stumble() {
    // deep, endless, the same word twice, open lengths, too long, a number too big
    for bad in [&[0x81u8; 100][..], &[0x9b, 255, 255, 255, 255, 255, 255, 255, 255], &[0xbb, 255, 255, 255, 255, 255, 255, 255, 255], &[0x5b, 255, 255, 255, 255, 255, 255, 255, 255, 0], &[0xa2, 1, 2, 1, 3], &[0xbf, 0xff], &[0x5f, 0xff], &[0xfb, 0, 0, 0, 0, 0, 0, 0, 0], &[0xc0, 0], &[0x1b, 255, 255, 255, 255, 255, 255, 255, 255], &[0x62, 0xff, 0xfe], &[]] { assert!(cbor(bad, 0).is_err(), "{bad:?}"); }
    let mut b = vec![0u8; 300];
    for _ in 0..20_000 { openssl::rand::rand_bytes(&mut b).unwrap(); let _ = cbor(&b, 0); let _ = new(&json!({ "id": "AA", "client": B64.encode(said("webauthn.create", &B64.encode(ASKED.challenge), ASKED.origin)), "attestation": B64.encode(&b) }), &ASKED); }
}
#[test]
fn which_name_an_address_has() {
    for (h, n) in [("localhost:1240", Some("localhost")), ("LocalHost", Some("localhost")), ("Studio.Example.Test:8444", Some("studio.example.test")), ("127.0.0.1:1240", None), ("", None), (":1", None)] { assert_eq!(name_of(h).as_deref(), n, "{h}"); }
}
