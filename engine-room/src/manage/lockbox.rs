//! The password on an export (every export has one): the whole ZIP file in pieces of 1 MB, each encrypted and sealed (AES-256-GCM). The key is worked out from the
//! password with Argon2id, as for the sign-in (login\password.rs): each guess costs 64 MB and a good part of a second, also on a graphics
//! card. Every piece knows its number and whether it is the last one, so one that is missing, moved or taken from another file is noticed.
//! A password that is forgotten can't be got back by anybody.
//!
//!   NSLOCK\r\n | version 2 | 20: pieces of 2^20 | KiB of memory | rounds (4 bytes each) | salt | check (16 bytes each)   then the pieces, each 16 bytes longer
//!   NSLOCK\r\n | version 3 | 20               | salt (16 bytes)          a file in a backup (kept.rs): its key comes from the store's, not from a password
//! The check says whether the password is right, before anything is opened: a file that was cut off or damaged is then called that, and nobody
//! looks for a mistake in a password that was right. It gives nothing away: whoever has the file can try a password on its first piece as well.
use crate::login::password::Way;
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use std::io::{self, Read, Seek, SeekFrom, Write};

const MARK: &[u8; 8] = b"NSLOCK\r\n";
const HEAD: usize = 50;
const HEAD3: usize = 26;
const PIECE: usize = 1 << 20;
const SEAL: usize = 16;
/// What a file may ask for. More than that and a made-up one would take all memory, or keep this computer busy for minutes.
const MOST_KIB: u32 = 256 * 1024;
const MOST_ROUNDS: u32 = 64;

/// The key to one file, and the beginning of that file. Never the password itself.
#[derive(Clone)]
pub struct Key { head: Vec<u8>, k: std::sync::Arc<LessSafeKey> }
#[derive(Debug, PartialEq, Eq)]
pub enum Shut { /// Not this password. (Or the first 50 bytes are damaged: nobody can tell the two apart.)
    Wrong, Damaged, Newer }

fn key(head: &[u8], k: [u8; 32]) -> io::Result<Key> {
    let u = UnboundKey::new(&AES_256_GCM, &k).map_err(|_| io::Error::other("no key"))?;
    Ok(Key { head: head.to_vec(), k: std::sync::Arc::new(LessSafeKey::new(u)) })
}
/// The check, and the key of the pieces: two that have nothing to do with each other, out of one password.
fn two(raw: &[u8; 32]) -> io::Result<([u8; 16], [u8; 32])> {
    let of = |t: &[u8]| crate::seal::derive(raw, t).map_err(io::Error::other);
    Ok((*of(b"northstar export: check")?.first_chunk().ok_or_else(|| io::Error::other("no key"))?, of(b"northstar export: pieces")?))
}
/// The beginning of a file, and the key that it and the password make.
fn read(r: &mut impl Read, password: &str) -> Result<Key, Shut> {
    let mut b = [0u8; HEAD];
    r.read_exact(&mut b[..10]).map_err(|_| Shut::Damaged)?;
    if !b.starts_with(MARK) { return Err(Shut::Damaged); }
    if b[8..10] != [2, 20] { return Err(Shut::Newer); }
    r.read_exact(&mut b[10..]).map_err(|_| Shut::Damaged)?;
    let n = |at: usize| b.get(at..at + 4).and_then(|b| b.try_into().ok()).map_or(0, u32::from_be_bytes);
    let w = Way { salt: *b[18..].first_chunk().ok_or(Shut::Damaged)?, memory: n(10), rounds: n(14) };
    if !(8..=MOST_KIB).contains(&w.memory) || !(1..=MOST_ROUNDS).contains(&w.rounds) { return Err(Shut::Damaged); }
    let (check, k) = w.raw(password).map_err(io::Error::other).and_then(|r| two(&r)).map_err(|_| Shut::Damaged)?;
    if b[34..] != check { return Err(Shut::Wrong); }
    key(&b, k).map_err(|_| Shut::Damaged)
}
/// The key of a file that has no password: made from the 16 bytes at its beginning.
pub fn key_of(r: &mut impl Read, of: impl FnOnce(&[u8; 16]) -> io::Result<[u8; 32]>) -> Result<Key, Shut> {
    let mut b = [0u8; HEAD3];
    r.read_exact(&mut b).map_err(|_| Shut::Damaged)?;
    if !b.starts_with(MARK) { return Err(Shut::Damaged); }
    if b[8..10] != [3, 20] { return Err(Shut::Newer); }
    let salt = b.last_chunk::<16>().ok_or(Shut::Damaged)?;
    of(salt).and_then(|k| key(&b, k)).map_err(|_| Shut::Damaged)
}
/// How long such a file is for so much content.
pub fn length(n: u64) -> u64 { HEAD3 as u64 + n + n.div_ceil(PIECE as u64).max(1) * SEAL as u64 }
fn nonce(n: u64, last: bool) -> Nonce {
    let mut b = [0u8; 12];
    for (to, from) in b.iter_mut().zip([0, 0, 0, u8::from(last)].into_iter().chain(n.to_be_bytes())) { *to = from; }
    Nonce::assume_unique_for_key(b)
}

/// Encrypts what is written into it. Only `end` makes the file whole.
pub struct Lock<W: Write> { w: W, key: Key, n: u64, b: Vec<u8> }
impl<W: Write> Lock<W> {
    pub fn new(mut w: W, password: &str) -> io::Result<Self> {
        let way = Way::new().map_err(io::Error::other)?;
        let (check, k) = two(&way.raw(password).map_err(io::Error::other)?)?;
        let head: Vec<u8> = MARK.iter().copied().chain([2, 20]).chain(way.memory.to_be_bytes()).chain(way.rounds.to_be_bytes()).chain(way.salt).chain(check).collect();
        let key = key(&head, k)?;
        w.write_all(&head)?;
        Ok(Lock { w, key, n: 0, b: Vec::with_capacity(PIECE + SEAL) })
    }
    /// Without a password (key_of).
    pub fn with(mut w: W, of: impl FnOnce(&[u8; 16]) -> io::Result<[u8; 32]>) -> io::Result<Self> {
        let mut salt = [0u8; 16];
        getrandom::fill(&mut salt).map_err(io::Error::other)?;
        let head: Vec<u8> = MARK.iter().copied().chain([3, 20]).chain(salt).collect();
        let key = key(&head, of(&salt)?)?;
        w.write_all(&head)?;
        Ok(Lock { w, key, n: 0, b: Vec::with_capacity(PIECE + SEAL) })
    }
    fn seal(&mut self, last: bool) -> io::Result<()> {
        self.key.k.seal_in_place_append_tag(nonce(self.n, last), Aad::from(&self.key.head[..]), &mut self.b).map_err(|_| io::Error::other("a piece could not be encrypted"))?;
        self.w.write_all(&self.b)?;
        self.b.clear();
        self.n += 1;
        Ok(())
    }
    pub fn end(mut self) -> io::Result<W> { self.seal(true)?; self.w.flush()?; Ok(self.w) }
}
impl<W: Write> Write for Lock<W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        if self.b.len() == PIECE { self.seal(false)?; } // a full one waits until it is known that it isn't the last
        let n = b.len().min(PIECE - self.b.len());
        self.b.extend_from_slice(b.get(..n).unwrap_or_default());
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> { self.w.flush() }
}

/// Is that a file with a password?
pub fn locked(r: &mut impl Read) -> io::Result<bool> { let mut b = Vec::new(); r.take(8).read_to_end(&mut b)?; Ok(b == MARK) }
/// Reads any place of an encrypted file as if it weren't. A piece that was changed is an error, never false content.
pub struct Unlock<R> { r: R, key: Key, pieces: u64, len: u64, at: u64, now: Option<(u64, Vec<u8>)> }
impl<R: Read + Seek> Unlock<R> {
    pub fn with_password(mut r: R, password: &str) -> Result<Self, Shut> {
        r.seek(SeekFrom::Start(0)).map_err(|_| Shut::Damaged)?;
        let key = read(&mut r, password)?;
        Self::with_key(r, key)
    }
    pub fn with_key(mut r: R, key: Key) -> Result<Self, Shut> {
        let all = r.seek(SeekFrom::End(0)).map_err(|_| Shut::Damaged)?.checked_sub(key.head.len() as u64).filter(|n| *n >= SEAL as u64).ok_or(Shut::Damaged)?;
        let pieces = all.div_ceil((PIECE + SEAL) as u64);
        let mut u = Unlock { r, key, pieces, len: 0, at: 0, now: None };
        // The last piece says that it is all here.
        let last = u.piece(pieces - 1).map_err(|_| Shut::Damaged)?;
        u.len = (pieces - 1) * PIECE as u64 + last as u64;
        Ok(u)
    }
    pub fn key(&self) -> Key { self.key.clone() }
    fn raw(&mut self, n: u64) -> io::Result<Vec<u8>> {
        self.r.seek(SeekFrom::Start(self.key.head.len() as u64 + n * (PIECE + SEAL) as u64))?;
        let mut b = Vec::with_capacity(PIECE + SEAL);
        (&mut self.r).take((PIECE + SEAL) as u64).read_to_end(&mut b)?;
        Ok(b)
    }
    fn open(&self, n: u64, last: bool, mut b: Vec<u8>) -> Option<Vec<u8>> {
        let len = self.key.k.open_in_place(nonce(n, last), Aad::from(&self.key.head[..]), &mut b).ok()?.len();
        b.truncate(len);
        Some(b)
    }
    /// How long this piece is. It is kept until another one is asked for.
    fn piece(&mut self, n: u64) -> io::Result<usize> {
        if let Some((m, b)) = &self.now && *m == n { return Ok(b.len()); }
        let raw = self.raw(n)?;
        let b = self.open(n, n + 1 == self.pieces, raw).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "a piece of it was changed or is damaged"))?;
        let len = b.len();
        self.now = Some((n, b));
        Ok(len)
    }
}
impl<R: Read + Seek> Read for Unlock<R> {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        if self.at >= self.len || to.is_empty() { return Ok(0); }
        self.piece(self.at / PIECE as u64)?;
        let b = self.now.as_ref().and_then(|(_, b)| b.get((self.at % PIECE as u64) as usize..)).unwrap_or_default();
        let n = b.len().min(to.len());
        if let (Some(t), Some(f)) = (to.get_mut(..n), b.get(..n)) { t.copy_from_slice(f); }
        self.at += n as u64;
        Ok(n)
    }
}
impl<R: Read + Seek> Seek for Unlock<R> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let at = match to { SeekFrom::Start(n) => Some(n), SeekFrom::End(n) => self.len.checked_add_signed(n), SeekFrom::Current(n) => self.at.checked_add_signed(n) };
        self.at = at.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "before the start"))?;
        Ok(self.at)
    }
}

#[cfg(test)]
#[path = "lockbox_test.rs"]
mod tests;
