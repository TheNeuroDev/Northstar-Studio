//! A pretend device with a passkey in it, and the browser before it: what Windows Hello or an iPhone would send. Written once more here on
//! purpose, not taken from the program. Every part can be bent, to see that the program notices.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use openssl::{bn::{BigNum, BigNumContext}, ec::{EcGroup, EcKey}, hash::MessageDigest, nid::Nid, pkey::{PKey, Private}, rsa::Rsa, sha::sha256, sign::Signer};
use serde_json::{Value, json};

pub struct Device { pub id: Vec<u8>, pub key: PKey<Private>, pub count: u32, pub flags: u8, pub more: Vec<u8> }
fn head(kind: u8, n: usize) -> Vec<u8> { match n { 0..=23 => vec![kind << 5 | n as u8], 24..=255 => vec![kind << 5 | 24, n as u8], _ => { let mut v = vec![kind << 5 | 25]; v.extend((n as u16).to_be_bytes()); v } } }
pub fn bytes(b: &[u8]) -> Vec<u8> { [head(2, b.len()), b.to_vec()].concat() }
pub fn word(t: &str) -> Vec<u8> { [head(3, t.len()), t.as_bytes().to_vec()].concat() }
fn int(n: i64) -> Vec<u8> { if n < 0 { head(1, (-1 - n) as usize) } else { head(0, n as usize) } }
fn map(l: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> { let mut o = head(5, l.len()); for (k, v) in l { o.extend(k); o.extend(v); } o }
pub fn client(what: &str, challenge: &str, origin: &str) -> Vec<u8> { json!({ "type": what, "challenge": challenge, "origin": origin, "crossOrigin": false }).to_string().into_bytes() }

impl Device {
    pub fn new(rsa: bool) -> Device {
        let key = if rsa { PKey::from_rsa(Rsa::generate(2048).unwrap()).unwrap() } else { PKey::from_ec_key(EcKey::generate(&EcGroup::from_curve_name(Nid::X9_62_PRIME256V1).unwrap()).unwrap()).unwrap() };
        let mut id = vec![0u8; 32];
        openssl::rand::rand_bytes(&mut id).unwrap();
        Device { id, key, count: 1, flags: 0x05, more: Vec::new() }
    }
    pub fn cose(&self) -> Vec<u8> {
        if let Ok(r) = self.key.rsa() { return map(&[(int(1), int(3)), (int(3), int(-257)), (int(-1), bytes(&r.n().to_vec())), (int(-2), bytes(&r.e().to_vec()))]); }
        let (e, mut c, mut x, mut y) = (self.key.ec_key().unwrap(), BigNumContext::new().unwrap(), BigNum::new().unwrap(), BigNum::new().unwrap());
        e.public_key().affine_coordinates(e.group(), &mut x, &mut y, &mut c).unwrap();
        map(&[(int(1), int(2)), (int(3), int(-7)), (int(-1), int(1)), (int(-2), bytes(&x.to_vec_padded(32).unwrap())), (int(-3), bytes(&y.to_vec_padded(32).unwrap()))])
    }
    pub fn part(&self, name: &str, flags: u8) -> Vec<u8> { [&sha256(name.as_bytes())[..], &[flags], &self.count.to_be_bytes()].concat() }
    pub fn with_key(&self, name: &str, cose: &[u8]) -> Vec<u8> { [self.part(name, self.flags | 0x40), vec![7; 16], (self.id.len() as u16).to_be_bytes().to_vec(), self.id.clone(), cose.to_vec(), self.more.clone()].concat() }
    pub fn attest(part: &[u8]) -> Vec<u8> { map(&[(word("fmt"), word("none")), (word("attStmt"), map(&[])), (word("authData"), bytes(part))]) }
    /// `asked`: what Northstar sent.
    pub fn create(&self, asked: &Value, name: &str, origin: &str) -> Value {
        assert_eq!((asked["rp"]["id"].as_str().unwrap(), asked["authenticatorSelection"]["userVerification"].as_str().unwrap()), (name, "required"));
        json!({ "id": B64.encode(&self.id), "client": B64.encode(client("webauthn.create", asked["challenge"].as_str().unwrap(), origin)), "attestation": B64.encode(Self::attest(&self.with_key(name, &self.cose()))) })
    }
    pub fn sign(&self, part: &[u8], client: &[u8]) -> Value {
        let sig = Signer::new(MessageDigest::sha256(), &self.key).unwrap().sign_oneshot_to_vec(&[part, &sha256(client)[..]].concat()).unwrap();
        json!({ "id": B64.encode(&self.id), "client": B64.encode(client), "device": B64.encode(part), "signature": B64.encode(sig) })
    }
    pub fn get(&mut self, asked: &Value, name: &str, origin: &str) -> Value {
        self.count += 1;
        assert!(asked["rpId"] == name && asked["allowCredentials"].as_array().unwrap().iter().any(|c| c["id"] == B64.encode(&self.id)), "{asked}");
        self.sign(&self.part(name, self.flags), &client("webauthn.get", asked["challenge"].as_str().unwrap(), origin))
    }
}
