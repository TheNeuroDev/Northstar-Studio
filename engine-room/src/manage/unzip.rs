//! Unpacks a ZIP that came from the internet. Its checksum was right, and still nothing in it is trusted: no name may lead out of the
//! folder, no links, and never more files or bytes than it says and than there may be. Every file's own checksum is compared too.
use crate::platform;
use flate2::{Crc, read::DeflateDecoder};
use std::{fs::File, io::{Read, Seek, SeekFrom, Write}, path::{Path, PathBuf}};

/// A plain place inside a folder, on Windows too. The same rule as files::inside, before any folder is known.
pub fn good(name: &str) -> bool {
    // Windows takes the small raised numbers for numbers here.
    let device = |p: &str| { let s = p.split('.').next().unwrap_or_default().trim().to_ascii_uppercase(); matches!(s.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") || s.strip_prefix("COM").or(s.strip_prefix("LPT")).is_some_and(|n| n.chars().count() == 1 && n.contains(|c: char| c.is_ascii_digit() || "\u{b9}\u{b2}\u{b3}".contains(c))) };
    name.len() <= 2000 && !name.contains(|c: char| c.is_control() || "<>:\"|?*\\".contains(c)) && name.split('/').all(|p| !p.is_empty() && p != "." && p != ".." && !p.ends_with(['.', ' ']) && !device(p))
}

/// The most files and bytes that come out of one. llama.cpp's build with its CUDA files is 30 files and 1.5 GB.
pub const FILES: usize = 20_000;
pub const BYTES: u64 = 12 << 30;
type Told<T> = Result<T, String>;
fn broken(what: &str) -> String { format!("the ZIP can't be used: {what}") }

#[derive(Clone, Debug)]
pub struct Entry { /// With "/" between folders. One that ends with it is a folder.
    pub name: String, pub bytes: u64, packed: u64, crc: u32, way: u16, at: u64 }
pub struct Zip { f: File, pub list: Vec<Entry> }

fn n16(b: &[u8], at: usize) -> Option<u16> { Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?)) }
fn n32(b: &[u8], at: usize) -> Option<u32> { Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?)) }
/// A name that stays in the folder, on Windows too: no drive, no "..", no stream of a file ("a:b"), no device, no name that Windows shortens.
pub fn safe(name: &str) -> Option<PathBuf> {
    let mut p = PathBuf::new();
    for part in name.trim_end_matches('/').split('/') {
        let stem = part.split('.').next().unwrap_or_default().trim().to_ascii_uppercase();
        let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit()));
        if part.is_empty() || part.ends_with(['.', ' ']) || device || part.chars().any(|c| c.is_control() || matches!(c, ':' | '\\' | '<' | '>' | '"' | '|' | '?' | '*')) { return None; }
        p.push(part);
    }
    Some(p)
}

impl Zip {
    /// Reads its list. Everything in it is looked at before anything is unpacked.
    pub fn open(p: &Path) -> Told<Zip> {
        let e = |e: std::io::Error| broken(&e.to_string());
        let mut f = File::open(p).map_err(e)?;
        let len = f.metadata().map_err(e)?.len();
        // The list's place stands at the very end, before a note of 64 KB at most.
        let from = len.saturating_sub(65_557);
        f.seek(SeekFrom::Start(from)).map_err(e)?;
        let mut tail = Vec::new();
        f.read_to_end(&mut tail).map_err(e)?;
        let end = tail.windows(4).rposition(|w| w == b"PK\x05\x06").ok_or_else(|| broken("it has no list of its files"))?;
        let t = tail.get(end..).unwrap_or_default();
        let (Some(n), Some(size), Some(at)) = (n16(t, 10), n32(t, 12), n32(t, 16)) else { return Err(broken("it is cut off")) };
        if n == u16::MAX || at == u32::MAX { return Err(broken("it is bigger than any that Northstar knows")); }
        if u64::from(at) + u64::from(size) > len || usize::from(n) > FILES { return Err(broken("its list is wrong")); }
        f.seek(SeekFrom::Start(at.into())).map_err(e)?;
        let mut b = vec![0; size as usize];
        f.read_exact(&mut b).map_err(e)?;
        let (mut list, mut i, mut all) = (Vec::new(), 0usize, 0u64);
        for _ in 0..n {
            let one = || Some((n16(&b, i + 8)?, n16(&b, i + 10)?, n32(&b, i + 16)?, n32(&b, i + 20)?, n32(&b, i + 24)?, usize::from(n16(&b, i + 28)?), usize::from(n16(&b, i + 30)?), usize::from(n16(&b, i + 32)?), n32(&b, i + 38)?, n32(&b, i + 42)?));
            let Some((flags, way, crc, packed, bytes, name, extra, note, kind, at)) = one().filter(|_| b.get(i..i + 4) == Some(b"PK\x01\x02")) else { return Err(broken("its list is wrong")) };
            // Windows' own packer writes "\" between folders.
            let name = String::from_utf8(b.get(i + 46..i + 46 + name).ok_or_else(|| broken("its list is wrong"))?.to_vec()).map_err(|_| broken("a name in it can't be read"))?.replace('\\', "/");
            i += 46 + usize::from(n16(&b, i + 28).unwrap_or(0)) + extra + note;
            if flags & 1 != 0 || !matches!(way, 0 | 8) || packed == u32::MAX || bytes == u32::MAX { return Err(broken(&format!("{name} is packed in a way that Northstar doesn't know"))); }
            if (kind >> 16) & 0o170_000 == 0o120_000 { return Err(broken(&format!("{name} is a link"))); }
            if safe(&name).is_none() { return Err(broken(&format!("the name {name} leads out of its folder"))); }
            all += u64::from(bytes);
            if all > BYTES { return Err(broken("it is far bigger than it should be")); }
            list.push(Entry { name, bytes: bytes.into(), packed: packed.into(), crc, way, at: at.into() });
        }
        Ok(Zip { f, list })
    }
    pub fn read(&mut self, e: &Entry, out: &mut dyn Write) -> Told<()> {
        let io = |x: std::io::Error| format!("{}: {x}", e.name);
        self.f.seek(SeekFrom::Start(e.at)).map_err(io)?;
        let mut h = [0u8; 30];
        self.f.read_exact(&mut h).map_err(io)?;
        let (Some(name), Some(extra)) = (n16(&h, 26), n16(&h, 28)) else { return Err(broken("it is cut off")) };
        if !h.starts_with(b"PK\x03\x04") { return Err(broken("its list is wrong")); }
        self.f.seek(SeekFrom::Current(i64::from(name) + i64::from(extra))).map_err(io)?;
        let packed = (&self.f).take(e.packed);
        let mut from: Box<dyn Read> = if e.way == 8 { Box::new(DeflateDecoder::new(packed)) } else { Box::new(packed) };
        let (mut crc, mut had, mut b) = (Crc::new(), 0u64, vec![0u8; 1 << 17]);
        loop {
            let n = from.read(&mut b).map_err(io)?;
            let Some(part) = b.get(..n).filter(|p| !p.is_empty()) else { break };
            had += n as u64;
            if had > e.bytes { return Err(broken(&format!("{} is bigger than it says", e.name))); }
            crc.update(part);
            out.write_all(part).map_err(io)?;
        }
        if had != e.bytes || crc.sum() != e.crc { return Err(broken(&format!("{} is damaged", e.name))); }
        Ok(())
    }
    /// Unpacks what `keep` gives a place to, below `to`. None: left out. How many files.
    pub fn unpack(&mut self, to: &Path, keep: impl Fn(&str) -> Option<String>) -> Told<usize> {
        let mut n = 0;
        for e in self.list.clone() {
            if e.name.ends_with('/') { continue; }
            let Some(rel) = keep(&e.name) else { continue };
            let p = to.join(safe(&rel).ok_or_else(|| broken(&format!("the name {rel} leads out of its folder")))?);
            let io = |x: std::io::Error| format!("{}: {x}", p.display());
            if let Some(d) = p.parent() { std::fs::create_dir_all(d).map_err(io)?; }
            // Two names for one file: the second would quietly win.
            let mut f = File::options().write(true).create_new(true).open(&p).map_err(io)?;
            self.read(&e, &mut f)?;
            f.sync_all().map_err(io)?;
            if p.extension().is_none_or(|x| x == "exe") { platform::runnable(&p); }
            n += 1;
        }
        Ok(n)
    }
}

#[cfg(test)]
#[allow(dead_code)]
pub mod made { use super::Crc; include!("made_zip.rs"); }

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
    use super::{*, made::{One, one, zip}};
    fn try_it(name: &str, b: &[u8]) -> (PathBuf, Told<usize>) {
        let d = std::env::temp_dir().join(format!("ns-zip-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("out")).unwrap();
        std::fs::write(d.join("a.zip"), b).unwrap();
        let r = Zip::open(&d.join("a.zip")).and_then(|mut z| z.unpack(&d.join("out"), |n| Some(n.to_string())));
        (d, r)
    }
    #[test]
    fn a_good_one_comes_out_whole() {
        let big = vec![7u8; 300_000];
        let (d, r) = try_it("good", &zip(&[one("top/a.txt", b"hello"), one("top/", b""), one("top/deep/b.bin", &big), one("w\\c.txt", b"from Windows")]));
        assert_eq!(r, Ok(3));
        assert!(std::fs::read(d.join("out/top/deep/b.bin")).unwrap() == big && std::fs::read(d.join("out/w/c.txt")).unwrap() == b"from Windows");
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn nothing_gets_out_of_the_folder() {
        for (i, n) in ["../x", "a/../../x", "/etc/x", "C:/x", "a/b:c", "\\\\server\\x", "a//b", "NUL", "a/com1.txt", "a/b. ", ".."].iter().enumerate() {
            let (d, r) = try_it(&format!("out{i}"), &zip(&[one("fine.txt", b"1"), one(n, b"2")]));
            assert!(r.is_err() && !d.join("out/fine.txt").exists() && !d.join("x").exists(), "{n}: {r:?}");
            let _ = std::fs::remove_dir_all(d);
        }
    }
    #[test]
    fn links_bombs_and_damage_are_refused() {
        let zeros = vec![0u8; 200_000];
        let mut bad = zip(&[one("a.bin", &zeros)]);
        bad[60] ^= 0x55;
        for (n, b) in [("link", zip(&[One { kind: 0o120_777 << 16, ..one("a", b"/etc/passwd") }])), ("bomb", zip(&[One { says: Some(10), ..one("a", &zeros) }])), ("short", zip(&[One { says: Some(300_000), ..one("a", &zeros) }])),
            ("damaged", bad), ("twice", zip(&[one("a", b"1"), one("a", b"2")])), ("cut", { let z = zip(&[one("a", &zeros)]); z[..z.len() / 2].to_vec() }), ("no zip", b"<html>not found</html>".to_vec()), ("empty", Vec::new()),
            ("huge", zip(&[One { says: Some(4_000_000_000), ..one("a", b"1") }, One { says: Some(4_000_000_000), ..one("b", b"1") }, One { says: Some(4_000_000_000), ..one("c", b"1") }, One { says: Some(4_000_000_000), ..one("d", b"1") }]))] {
            let (d, r) = try_it(n, &b);
            assert!(r.is_err(), "{n}: {r:?}");
            let _ = std::fs::remove_dir_all(d);
        }
    }
}
