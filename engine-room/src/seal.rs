//! One sealed piece: AES-256-GCM, with what it is about bound to it, so that a piece can't be put in another's place unseen.
//! 12 bytes that are never the same twice, then the content, then 16 bytes that tell whether anything was changed.
use openssl::{hash::MessageDigest, pkey::PKey, sign::Signer, symm::{Cipher, decrypt_aead, encrypt_aead}};

pub const MORE: usize = 12 + 16;

pub fn seal(key: &[u8; 32], about: &str, b: &[u8]) -> Result<Vec<u8>, String> {
    let (mut out, mut tag) = (vec![0u8; 12], [0u8; 16]);
    getrandom::fill(&mut out).map_err(|e| e.to_string())?;
    let sealed = encrypt_aead(Cipher::aes_256_gcm(), key, Some(&out), about.as_bytes(), b, &mut tag).map_err(|e| e.to_string())?;
    out.extend(sealed);
    out.extend(tag);
    Ok(out)
}
/// None: another key, another name, or something in it was changed.
pub fn open(key: &[u8; 32], about: &str, b: &[u8]) -> Option<Vec<u8>> {
    let (first, rest) = b.split_at_checked(12)?;
    let (sealed, tag) = rest.split_at_checked(rest.len().checked_sub(16)?)?;
    decrypt_aead(Cipher::aes_256_gcm(), key, Some(first), about.as_bytes(), sealed, tag).ok()
}
/// A key for one purpose, made from another: neither tells anything about the other.
pub fn derive(from: &[u8], what: &[u8]) -> Result<[u8; 32], String> {
    let of = || -> Result<Vec<u8>, openssl::error::ErrorStack> { let k = PKey::hmac(from)?; Signer::new(MessageDigest::sha256(), &k)?.sign_oneshot_to_vec(what) };
    of().map_err(|e| e.to_string())?.try_into().map_err(|_| "HMAC of another length".into())
}
