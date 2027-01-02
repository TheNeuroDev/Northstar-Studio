//! A made-up phone for the tests: it signs up as a browser does, and opens what it gets with its own key (RFC 8291 from the other side).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic, dead_code)]
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use ring::{aead, agreement::{self, EphemeralPrivateKey, UnparsedPublicKey}, hkdf, rand::SystemRandom};
use serde_json::{Value, json};

pub struct Phone { key: EphemeralPrivateKey, pub public: Vec<u8>, pub auth: [u8; 16], pub endpoint: String }
struct Len(usize);
impl hkdf::KeyType for Len { fn len(&self) -> usize { self.0 } }
fn derive(salt: &[u8], secret: &[u8], info: &[&[u8]], n: usize) -> Vec<u8> { let mut b = vec![0; n]; hkdf::Salt::new(hkdf::HKDF_SHA256, salt).extract(secret).expand(info, Len(n)).unwrap().fill(&mut b).unwrap(); b }
impl Phone {
    pub fn new(endpoint: &str) -> Phone {
        let key = EphemeralPrivateKey::generate(&agreement::ECDH_P256, &SystemRandom::new()).unwrap();
        Phone { public: key.compute_public_key().unwrap().as_ref().to_vec(), key, auth: *b"sixteen letters!", endpoint: endpoint.into() }
    }
    pub fn signs_up(&self, name: &str) -> Value { json!({ "do": "on", "endpoint": self.endpoint, "p256dh": B64.encode(&self.public), "auth": B64.encode(self.auth), "name": name }) }
    /// None: this is not for this phone, or somebody changed it.
    pub fn open(&self, b: &[u8]) -> Option<Vec<u8>> {
        let (salt, n) = (b.get(..16)?, usize::from(*b.get(20)?));
        let (sender, sealed) = (b.get(21..21 + n)?, b.get(21 + n..)?);
        // SAFETY: a key is plain bytes. ring lets one be used once only; a phone uses its own for every message.
        let key = unsafe { std::ptr::read(&raw const self.key) };
        let k = agreement::agree_ephemeral(key, &UnparsedPublicKey::new(&agreement::ECDH_P256, sender), |s| derive(&self.auth, s, &[b"WebPush: info\0", &self.public, sender], 32)).ok()?;
        let (k, nonce) = (derive(salt, &k, &[b"Content-Encoding: aes128gcm\0"], 16), derive(salt, &k, &[b"Content-Encoding: nonce\0"], 12));
        let mut t = sealed.to_vec();
        let l = aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_128_GCM, &k).unwrap()).open_in_place(aead::Nonce::try_assume_unique_for_key(&nonce).unwrap(), aead::Aad::empty(), &mut t).ok()?;
        l.strip_suffix(&[2]).map(<[u8]>::to_vec)
    }
    pub fn read(&self, b: &[u8]) -> Value { serde_json::from_slice(&self.open(b).expect("it can't be opened")).unwrap() }
}
