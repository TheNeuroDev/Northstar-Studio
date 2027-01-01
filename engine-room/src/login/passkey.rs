//! Passkeys (WebAuthn): what a browser sends after Windows Hello, Face ID or a security key said yes. Two things are read here and nothing is
//! kept: a new passkey, and a sign-in with one. Only what Northstar asks for is understood: ES256 and RS256, with the person checked (a finger,
//! a face, a PIN). Who made the passkey is not asked ("none"), so what a browser says about that is not looked at.
//!
//! A passkey belongs to one name: localhost here, the tailnet name on your phone. The browser never offers one to another name, and the
//! name is checked again here. Two addresses are therefore two passkeys.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use openssl::{bn::BigNum, ec::{EcGroup, EcKey}, hash::MessageDigest, nid::Nid, pkey::{PKey, Public}, rsa::Rsa, sha::sha256, sign::Verifier};
use serde_json::Value;

/// What the browser was asked, and what it has to answer to.
pub struct Asked<'a> { pub challenge: &'a [u8], /// The name the passkey belongs to: localhost.
    pub name: &'a str, /// The page's whole address: http://localhost:1240.
    pub origin: &'a str }
#[derive(Debug, PartialEq, Eq)]
pub struct New { pub id: Vec<u8>, /// The public key, as SubjectPublicKeyInfo.
    pub key: Vec<u8>, pub count: u32 }
pub type Res<T> = Result<T, &'static str>;

/// Which name this address gives a passkey, if it can have one. A number like 127.0.0.1 can't.
pub fn name_of(host: &str) -> Option<String> {
    let n = host.split(':').next().unwrap_or_default().to_ascii_lowercase();
    (!n.is_empty() && n.parse::<std::net::IpAddr>().is_err()).then_some(n)
}
fn field(v: &Value, k: &str) -> Res<Vec<u8>> { v.get(k).and_then(Value::as_str).and_then(|t| B64.decode(t.trim_end_matches('=')).ok()).ok_or("the answer of the browser can't be read") }

/// What the browser itself says about the question: for what, which one, and on which page.
fn client(raw: &[u8], what: &str, a: &Asked) -> Res<()> {
    let v: Value = serde_json::from_slice(raw).map_err(|_| "the browser's part can't be read")?;
    let t = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default();
    if t("type") != what { return Err("it answers another question"); }
    if a.challenge.len() < 16 || B64.decode(t("challenge")).ok().as_deref() != Some(a.challenge) { return Err("it answers an older question"); }
    if t("origin") != a.origin || a.origin.is_empty() || v.get("crossOrigin") == Some(&Value::Bool(true)) { return Err("it comes from another page"); }
    Ok(())
}
/// What the device signs: whose passkey, whether somebody was there and was checked, how often it was used, and the rest.
fn device<'a>(b: &'a [u8], name: &str) -> Res<(u8, u32, &'a [u8])> {
    let short = "the device's part is cut off";
    let (rp, b) = b.split_at_checked(32).ok_or(short)?;
    let (flags, b) = b.split_first().ok_or(short)?;
    let (n, rest) = b.split_first_chunk::<4>().ok_or(short)?;
    if rp != sha256(name.as_bytes()) { return Err("the passkey belongs to another name"); }
    if flags & 0x01 == 0 { return Err("nobody was there"); }
    if flags & 0x04 == 0 { return Err("the device did not check who you are"); }
    Ok((*flags, u32::from_be_bytes(*n), rest))
}
/// `navigator.credentials.create()`: { id, client, attestation }.
pub fn new(v: &Value, a: &Asked) -> Res<New> {
    client(&field(v, "client")?, "webauthn.create", a)?;
    let raw = field(v, "attestation")?;
    let (Cbor::Map(m), []) = cbor(&raw, 0)? else { return Err("the device's part is no list") };
    let auth = m.iter().find_map(|(k, v)| match (k, v) { (Cbor::Text(k), Cbor::Bytes(b)) if *k == "authData" => Some(*b), _ => None }).ok_or("the device's part is missing")?;
    let (flags, count, rest) = device(auth, a.name)?;
    if flags & 0x40 == 0 { return Err("there is no passkey in it"); }
    let short = "the passkey is cut off";
    let (len, rest) = rest.get(16..).and_then(|r| r.split_first_chunk::<2>()).ok_or(short)?; // before it: which kind of device, not asked
    let (id, rest) = rest.split_at_checked(usize::from(u16::from_be_bytes(*len))).ok_or(short)?;
    if id.is_empty() || id.len() > 1023 || id != field(v, "id")? { return Err("the passkey has another name inside"); }
    let (key, rest) = cbor(rest, 0)?;
    let rest = if flags & 0x80 != 0 { cbor(rest, 0)?.1 } else { rest };
    if !rest.is_empty() { return Err("something is behind the passkey"); }
    Ok(New { id: id.to_vec(), key: public(&key)?.public_key_to_der().map_err(|_| "the key can't be used")?, count })
}
/// `navigator.credentials.get()`: { id, client, device, signature }. Which passkey it is about: `id_of`. The count to keep.
pub fn used(v: &Value, a: &Asked, key: &[u8], count: u32) -> Res<u32> {
    let (c, d, sig) = (field(v, "client")?, field(v, "device")?, field(v, "signature")?);
    client(&c, "webauthn.get", a)?;
    let (flags, n, rest) = device(&d, a.name)?;
    if flags & 0x80 == 0 && !rest.is_empty() { return Err("something is behind the device's part"); }
    let key = PKey::public_key_from_der(key).map_err(|_| "the key can't be used")?;
    let signed = [&d[..], &sha256(&c)].concat();
    let good = Verifier::new(MessageDigest::sha256(), &key).and_then(|mut w| w.verify_oneshot(&sig, &signed)).unwrap_or(false);
    let _ = openssl::error::ErrorStack::get(); // a signature that is none leaves its words behind for the next one who asks
    if !good { return Err("the signature is wrong"); }
    // Devices that don't count (Apple's) always say 0. One that does never says the same number twice, unless there are two of it.
    if (n != 0 || count != 0) && n <= count { return Err("the passkey seems to have been copied"); }
    Ok(n)
}
pub fn id_of(v: &Value) -> Res<Vec<u8>> { field(v, "id") }
/// Which question it says it answers. Not checked yet.
pub fn challenge_of(v: &Value) -> Option<Vec<u8>> { B64.decode(serde_json::from_slice::<Value>(&field(v, "client").ok()?).ok()?.get("challenge")?.as_str()?).ok() }

/// A public key as devices write it (COSE), checked before it counts.
fn public(k: &Cbor) -> Res<PKey<Public>> {
    let Cbor::Map(m) = k else { return Err("the key is no list") };
    let get = |n: i64| m.iter().find(|(k, _)| *k == Cbor::Int(n)).map(|(_, v)| v);
    let int = |n: i64| match get(n) { Some(Cbor::Int(i)) => Some(*i), _ => None };
    let bytes = |n: i64| match get(n) { Some(Cbor::Bytes(b)) => Ok(*b), _ => Err("a part of the key is missing") };
    let bad = |_| "the key is no good";
    let number = |b: &[u8]| BigNum::from_slice(b).map_err(bad);
    match (int(1), int(3), int(-1)) {
        (Some(2), Some(-7), Some(1)) => { // P-256 with SHA-256
            let (x, y) = (bytes(-2)?, bytes(-3)?);
            if x.len() != 32 || y.len() != 32 { return Err("the key is no good"); }
            let g = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1).map_err(bad)?;
            let e = EcKey::from_public_key_affine_coordinates(&g, &*number(x)?, &*number(y)?).map_err(bad)?; // refuses a point that is not on the curve
            e.check_key().map_err(bad)?;
            PKey::from_ec_key(e).map_err(bad)
        }
        (Some(3), Some(-257), _) => { // RSA with SHA-256: Windows Hello on some chips
            let (n, e) = (bytes(-1)?, bytes(-2)?);
            if !(256..=1024).contains(&n.len()) || n.first().is_none_or(|b| *b < 0x80) || e.len() > 4 || e.last().is_none_or(|b| b & 1 == 0) || matches!(e, [1] | [0, 1] | [0, 0, 1] | [0, 0, 0, 1]) { return Err("the key is no good"); }
            PKey::from_rsa(Rsa::from_public_components(number(n)?, number(e)?).map_err(bad)?).map_err(bad)
        }
        _ => Err("a key of a kind that was not asked for"),
    }
}

/// The part of CBOR that passkeys are written in: no lengths that are left open, no fractions.
#[derive(Debug, PartialEq, Eq)]
enum Cbor<'a> { Int(i64), Bytes(&'a [u8]), Text(&'a str), List, Map(Vec<(Cbor<'a>, Cbor<'a>)>), Word }
/// One thing, and what comes behind it.
fn cbor(b: &[u8], deep: u8) -> Res<(Cbor<'_>, &[u8])> {
    let short = "it is cut off";
    if deep > 6 { return Err("it is too deep"); }
    let (first, b) = b.split_first().ok_or(short)?;
    let (n, b) = match first & 31 {
        n @ 0..=23 => (u64::from(n), b),
        n @ 24..=27 => { let (l, b) = b.split_at_checked(1 << (n - 24)).ok_or(short)?; (l.iter().fold(0, |n, b| n << 8 | u64::from(*b)), b) }
        _ => return Err("it is written in a way that is not known"),
    };
    let len = usize::try_from(n).map_err(|_| short)?;
    Ok(match first >> 5 {
        0 => (Cbor::Int(i64::try_from(n).map_err(|_| "a number is too big")?), b),
        1 => (Cbor::Int(-1 - i64::try_from(n).map_err(|_| "a number is too big")?), b),
        2 => { let (v, b) = b.split_at_checked(len).ok_or(short)?; (Cbor::Bytes(v), b) }
        3 => { let (v, b) = b.split_at_checked(len).ok_or(short)?; (Cbor::Text(std::str::from_utf8(v).map_err(|_| "it is no text")?), b) }
        4 => { let mut b = b; for _ in 0..len { b = cbor(b, deep + 1)?.1; } (Cbor::List, b) }
        5 => { if len > 64 { return Err("it is too long"); } let (mut b, mut m) = (b, Vec::new()); for _ in 0..len { let (k, r) = cbor(b, deep + 1)?; let (v, r) = cbor(r, deep + 1)?; if m.iter().any(|(o, _)| *o == k) { return Err("the same word twice"); } m.push((k, v)); b = r; } (Cbor::Map(m), b) }
        7 if first & 31 < 25 => (Cbor::Word, b), // yes, no, nothing
        _ => return Err("it is written in a way that is not known"),
    })
}

#[cfg(test)]
#[path = "passkey_test.rs"]
pub mod tests;
