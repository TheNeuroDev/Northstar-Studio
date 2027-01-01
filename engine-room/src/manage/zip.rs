//! A plain ZIP file (ZIP64), written in one go and read with care: what "Export to another PC" makes and "Import from another PC" opens.
//! The writer never goes back, so what it writes can be encrypted on the way (lockbox.rs). The reader trusts nothing that the file says
//! of itself: a name that leads out of a folder, a link, the same name twice, a size that isn't true, a file that was cut off.
use crate::data::json;
use flate2::{Compression, Crc, read::DeflateDecoder, write::DeflateEncoder};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, io::{self, Read, Seek, SeekFrom, Write}};

const LOCAL: u32 = 0x0403_4b50;
const AFTER: u32 = 0x0807_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;
const END64: u32 = 0x0606_4b50;
const FIND64: u32 = 0x0706_4b50;
const TOP: u64 = 0xffff_ffff;
/// From here on a file gets the long numbers. Packing can make it a little longer, never by so much.
const BIG: u64 = 0xf000_0000;
/// The sizes come after the content, names are UTF-8.
const FLAGS: u16 = 0x0808;
const PIECE: usize = 256 * 1024;
/// More things than that are in no file of ours, and the list of a made-up one would fill the memory.
const THINGS: u64 = 1_000_000;
const LIST: u64 = 256 << 20;

fn bad<T>(t: impl Into<String>) -> io::Result<T> { Err(io::Error::new(io::ErrorKind::InvalidData, t.into())) }
pub fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }

/// A plain place inside a folder, on Windows too. The same rule as files::inside, before any folder is known.
pub fn good(name: &str) -> bool {
    // Windows takes the small raised numbers for numbers here.
    let device = |p: &str| { let s = p.split('.').next().unwrap_or_default().trim().to_ascii_uppercase(); matches!(s.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") || s.strip_prefix("COM").or(s.strip_prefix("LPT")).is_some_and(|n| n.chars().count() == 1 && n.contains(|c: char| c.is_ascii_digit() || "\u{b9}\u{b2}\u{b3}".contains(c))) };
    name.len() <= 2000 && !name.contains(|c: char| c.is_control() || "<>:\"|?*\\".contains(c)) && name.split('/').all(|p| !p.is_empty() && p != "." && p != ".." && !p.ends_with(['.', ' ']) && !device(p))
}

struct Count<W> { w: W, n: u64 }
impl<W: Write> Write for Count<W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> { let n = self.w.write(b)?; self.n += n as u64; Ok(n) }
    fn flush(&mut self) -> io::Result<()> { self.w.flush() }
}
struct Row { name: String, method: u16, ms: i64, crc: u32, packed: u64, bytes: u64, at: u64 }
/// What went in. `broken`: the file could not be read to its end, so what is there of it doesn't count.
pub struct Put { pub bytes: u64, pub sha256: String, pub broken: Option<io::Error> }
pub struct Writer<W: Write> { out: Count<W>, rows: Vec<Row>, piece: Vec<u8> }

/// The date as DOS writes it, in this computer's time. The exact one is beside it (field 0x5455).
fn dos(ms: i64) -> (u16, u16) {
    let t = crate::platform::local(ms);
    if t.year < 1980 { return (0, 0x21); }
    let y = u32::try_from(t.year - 1980).unwrap_or(0).min(127);
    ((t.hour << 11 | t.minute << 5 | (t.second / 2)) as u16, (y << 9 | t.month << 5 | t.day) as u16)
}
fn exact(ms: i64) -> [u8; 9] { let s = u32::try_from(ms / 1000).unwrap_or(0).to_le_bytes(); [0x55, 0x54, 5, 0, 1, s[0], s[1], s[2], s[3]] }
/// Several numbers, each as many bytes as it has.
macro_rules! put { ($o:expr, $($n:expr),+) => { $( $o.extend_from_slice(&$n.to_le_bytes()); )+ } }

impl<W: Write> Writer<W> {
    pub fn new(w: W) -> Self { Writer { out: Count { w, n: 0 }, rows: Vec::new(), piece: vec![0; PIECE] } }
    /// One file. `bytes`: how long it is; if it grows meanwhile, the rest stays out. `each` hears of every piece, and ends all of it with an error.
    pub fn add(&mut self, name: &str, ms: i64, pack: bool, bytes: u64, from: &mut dyn Read, each: &mut dyn FnMut(u64) -> io::Result<()>) -> io::Result<Put> {
        let (at, big, method, (time, date)) = (self.out.n, bytes >= BIG, if pack { 8u16 } else { 0 }, dos(ms));
        let mut h = Vec::with_capacity(64 + name.len());
        let sizes = if big { u32::MAX } else { 0 };
        put!(h, LOCAL, if big { 45u16 } else { 20 }, FLAGS, method, time, date, 0u32, sizes, sizes, name.len() as u16, if big { 29u16 } else { 9 });
        h.extend_from_slice(name.as_bytes());
        h.extend_from_slice(&exact(ms));
        if big { put!(h, 1u16, 16u16, 0u64, 0u64); }
        self.out.write_all(&h)?;
        let begun = self.out.n;
        let (mut crc, mut sha, mut n, mut broken) = (Crc::new(), Sha256::new(), 0u64, None);
        let mut from = from.take(bytes);
        let mut to: Box<dyn Finish + '_> = if pack { Box::new(DeflateEncoder::new(&mut self.out, Compression::default())) } else { Box::new(Plain(&mut self.out)) };
        loop {
            let got = match from.read(&mut self.piece) { Ok(0) => break, Ok(n) => n, Err(e) if e.kind() == io::ErrorKind::Interrupted => continue, Err(e) => { broken = Some(e); break; } };
            let b = self.piece.get(..got).unwrap_or_default();
            crc.update(b);
            sha.update(b);
            to.write_all(b)?;
            n += got as u64;
            each(got as u64)?;
        }
        to.finish()?;
        let (packed, crc) = (self.out.n - begun, crc.sum());
        let mut h = Vec::new();
        put!(h, AFTER, crc);
        if big { put!(h, packed, n); } else { put!(h, packed as u32, n as u32); }
        self.out.write_all(&h)?;
        if n < bytes && broken.is_none() { broken = Some(io::Error::new(io::ErrorKind::UnexpectedEof, "it became shorter while it was read")); }
        self.rows.push(Row { name: name.into(), method, ms, crc, packed, bytes: n, at });
        Ok(Put { bytes: n, sha256: hex(&sha.finalize()), broken })
    }
    pub fn text(&mut self, name: &str, ms: i64, t: &[u8]) -> io::Result<Put> { self.add(name, ms, true, t.len() as u64, &mut { t }, &mut |_| Ok(())) }
    /// A folder with nothing in it. The name without the stroke at its end.
    pub fn folder(&mut self, name: &str, ms: i64) -> io::Result<()> { self.add(&format!("{name}/"), ms, false, 0, &mut io::empty(), &mut |_| Ok(())).map(|_| ()) }
    /// The list of everything, which makes it a ZIP file.
    pub fn end(mut self) -> io::Result<W> {
        let begun = self.out.n;
        for r in std::mem::take(&mut self.rows) {
            let long: Vec<u64> = [r.bytes, r.packed, r.at].into_iter().filter(|n| *n >= TOP).collect();
            let short = |n: u64| u32::try_from(n).unwrap_or(u32::MAX);
            let (time, date) = dos(r.ms);
            let mut h = Vec::with_capacity(96 + r.name.len());
            let extra = 9 + if long.is_empty() { 0 } else { 4 + 8 * long.len() as u16 };
            put!(h, CENTRAL, 45u16, if long.is_empty() && r.bytes < BIG { 20u16 } else { 45 }, FLAGS, r.method, time, date, r.crc, short(r.packed), short(r.bytes), r.name.len() as u16, extra, 0u16, 0u16, 0u16, if r.name.ends_with('/') { 0x10u32 } else { 0 }, short(r.at));
            h.extend_from_slice(r.name.as_bytes());
            h.extend_from_slice(&exact(r.ms));
            if !long.is_empty() { put!(h, 1u16, 8 * long.len() as u16); for n in long { put!(h, n); } }
            self.out.write_all(&h)?;
            self.rows.push(Row { name: String::new(), ..r }); // only the number of them counts from here on
        }
        let (n, size, at) = (self.rows.len() as u64, self.out.n - begun, self.out.n);
        let mut h = Vec::new();
        if n >= 0xffff || size >= TOP || begun >= TOP { put!(h, END64, 44u64, 45u16, 45u16, 0u32, 0u32, n, n, size, begun, FIND64, 0u32, at, 1u32); }
        let few = u16::try_from(n).unwrap_or(u16::MAX);
        put!(h, END, 0u16, 0u16, few, few, u32::try_from(size).unwrap_or(u32::MAX), u32::try_from(begun).unwrap_or(u32::MAX), 0u16);
        self.out.write_all(&h)?;
        self.out.flush()?;
        Ok(self.out.w)
    }
}
/// The end of one file: what the packer still holds goes out.
trait Finish: Write { fn finish(self: Box<Self>) -> io::Result<()>; }
struct Plain<W>(W);
impl<W: Write> Write for Plain<W> { fn write(&mut self, b: &[u8]) -> io::Result<usize> { self.0.write(b) } fn flush(&mut self) -> io::Result<()> { Ok(()) } }
impl<W: Write> Finish for Plain<W> { fn finish(self: Box<Self>) -> io::Result<()> { Ok(()) } }
impl<W: Write> Finish for DeflateEncoder<W> { fn finish(self: Box<Self>) -> io::Result<()> { DeflateEncoder::finish(*self).map(|_| ()) } }

/// One thing in the file. A folder's name ends with a stroke.
#[derive(Clone, Debug)]
pub struct Entry { pub name: String, pub bytes: u64, pub ms: i64, packed: u64, crc: u32, pack: bool, at: u64, most: u64 }
pub struct Reader<R> { r: R, pub entries: Vec<Entry> }
/// Numbers one after another out of some bytes. Past their end: an error, never a guess.
struct Nums<'a>(&'a [u8]);
impl<'a> Nums<'a> {
    fn take(&mut self, n: usize) -> io::Result<&'a [u8]> { match self.0.split_at_checked(n) { Some((a, b)) => { self.0 = b; Ok(a) } None => bad("its list is cut off") } }
    fn num(&mut self, n: usize) -> io::Result<u64> { Ok(self.take(n)?.iter().rev().fold(0, |v, b| v << 8 | u64::from(*b))) }
}
impl<R: Read + Seek> Reader<R> {
    pub fn open(mut r: R) -> io::Result<Self> {
        let len = r.seek(SeekFrom::End(0))?;
        let tail = len.min(22 + 0xffff + 20);
        let b = piece(&mut r, len - tail, tail)?;
        // The end of the file: its mark, and a remark after it that is exactly as long as it says.
        let Some(i) = (0..b.len().saturating_sub(21)).rev().find(|i| b.get(*i..i + 4) == Some(&END.to_le_bytes()) && matches!(b.get(i + 20..i + 22), Some(&[x, y]) if i + 22 + usize::from(u16::from_le_bytes([x, y])) == b.len())) else { return bad("it has no end: it was cut off, or it is no ZIP file") };
        let mut n = Nums(b.get(i + 4..).unwrap_or_default());
        let (disk, disk2, here, mut count, mut size, mut from) = (n.num(2)?, n.num(2)?, n.num(2)?, n.num(2)?, n.num(4)?, n.num(4)?);
        let mut end = len - tail + i as u64;
        if disk != 0 || disk2 != 0 || here != count { return bad("it is only one part of several"); }
        if let Some(f) = i.checked_sub(20).and_then(|j| b.get(j..j + 20)) && f.starts_with(&FIND64.to_le_bytes()) {
            let mut n = Nums(f.get(4..).unwrap_or_default());
            let (_, at) = (n.num(4)?, n.num(8)?);
            if at.checked_add(56).is_none_or(|e| e > end - 20) { return bad("its list is cut off"); }
            let b = piece(&mut r, at, 56)?;
            let mut n = Nums(&b);
            if n.num(4)? != u64::from(END64) { return bad("its list is damaged"); }
            n.take(8 + 2 + 2 + 4 + 4 + 8)?;
            (count, size, from) = (n.num(8)?, n.num(8)?, n.num(8)?);
            end = at;
        }
        if count > THINGS || size > LIST { return bad("there are more files in it than Northstar takes in"); }
        if from.checked_add(size) != Some(end) || count > size / 46 { return bad("its list is damaged"); }
        let b = piece(&mut r, from, size)?;
        let mut n = Nums(&b);
        let mut l = Vec::with_capacity(count as usize);
        let mut names = HashSet::new();
        for _ in 0..count {
            if n.num(4)? != u64::from(CENTRAL) { return bad("its list is damaged"); }
            let (_, _, flags, method, time, date, crc) = (n.num(2)?, n.num(2)?, n.num(2)?, n.num(2)?, n.num(2)?, n.num(2)?, n.num(4)?);
            let (mut packed, mut bytes, long, more, remark) = (n.num(4)?, n.num(4)?, n.num(2)?, n.num(2)?, n.num(2)?);
            let (_, _, outside, mut at) = (n.num(2)?, n.num(2)?, n.num(4)?, n.num(4)?);
            let name = n.take(long as usize)?;
            let mut x = Nums(n.take(more as usize)?);
            n.take(remark as usize)?;
            let Ok(name) = std::str::from_utf8(name) else { return bad("a name in it can't be read") };
            let mut ms = moment(date, time);
            while x.0.len() >= 4 {
                let (k, l) = (x.num(2)?, x.num(2)?);
                let mut v = Nums(x.take(l as usize)?);
                if k == 1 { for w in [&mut bytes, &mut packed, &mut at] { if *w == TOP { *w = v.num(8)?; } } }
                if k == 0x5455 && v.0.len() >= 5 && v.num(1)? & 1 == 1 { ms = v.num(4)? as i64 * 1000; }
            }
            if flags & 0x2041 != 0 { return bad(format!("{name}: it has a lock of its own")); }
            if method != 0 && method != 8 { return bad(format!("{name}: packed in a way that isn't known here")); }
            // Made on a Mac or on Linux: the upper half says what kind of file it is.
            if !matches!(outside >> 28, 0 | 4 | 8) { return bad(format!("{name}: a link")); }
            let folder = name.ends_with('/');
            if !good(name.strip_suffix('/').unwrap_or(name)) { return bad(format!("{name}: no plain name for a file")); }
            if !names.insert(name.trim_end_matches('/').to_lowercase()) { return bad(format!("{name}: it is in there twice")); }
            // Nothing packs better than 1 to 1032.
            if (method == 0 && packed != bytes) || (folder && bytes != 0) || bytes / 1100 > packed { return bad(format!("{name}: a size that can't be true")); }
            l.push(Entry { name: name.into(), bytes, ms, packed, crc: crc as u32, pack: method == 8, at, most: 0 });
        }
        if !n.0.is_empty() { return bad("its list is damaged"); }
        // Each has its own place in the file, one after the other: none is inside another.
        let mut order: Vec<usize> = (0..l.len()).collect();
        order.sort_by_key(|i| l.get(*i).map(|e| e.at));
        let mut next = from;
        for i in order.into_iter().rev() { if let Some(e) = l.get_mut(i) {
            if e.at.checked_add(30).and_then(|a| a.checked_add(e.packed)).is_none_or(|a| a > next) { return bad(format!("{}: it isn't where it should be", e.name)); }
            e.most = next;
            next = e.at;
        } }
        // A file can't be a folder too.
        let files: HashSet<String> = l.iter().filter(|e| !e.name.ends_with('/')).map(|e| e.name.to_lowercase()).collect();
        if l.iter().any(|e| { let n = e.name.to_lowercase(); n.match_indices('/').any(|(i, _)| n.get(..i).is_some_and(|d| files.contains(d))) }) { return bad("a file in it has the name of a folder"); }
        Ok(Reader { r, entries: l })
    }
    pub fn find(&self, name: &str) -> Option<usize> { self.entries.iter().position(|e| e.name == name) }
    /// The content of one, piece by piece. It ends with an error when it isn't what the list says: too long, too short, another content.
    pub fn read(&mut self, i: usize) -> io::Result<impl Read> {
        let Some(e) = self.entries.get(i).cloned() else { return bad("not in there") };
        let b = piece(&mut self.r, e.at, 30)?;
        let mut n = Nums(&b);
        let (mark, _, _, _, _) = (n.num(4)?, n.num(2)?, n.num(2)?, n.num(2)?, n.num(8)?);
        n.take(8)?;
        let (long, more) = (n.num(2)?, n.num(2)?);
        if mark != u64::from(LOCAL) || piece(&mut self.r, e.at + 30, long)? != e.name.as_bytes() || e.at + 30 + long + more + e.packed > e.most { return bad(format!("{}: damaged", e.name)); }
        self.r.seek(SeekFrom::Start(e.at + 30 + long + more))?;
        let raw = io::BufReader::with_capacity(PIECE, (&mut self.r).take(e.packed));
        Ok(Checked { r: if e.pack { Box::new(DeflateDecoder::new(raw)) as Box<dyn Read + '_> } else { Box::new(raw) }, left: e.bytes, crc: Crc::new(), want: e.crc, name: e.name })
    }
    /// A small one, whole.
    pub fn whole(&mut self, i: usize, most: u64) -> io::Result<Vec<u8>> {
        let Some(e) = self.entries.get(i) else { return bad("not in there") };
        if e.bytes > most { return bad(format!("{}: too big", e.name)); }
        let mut b = Vec::with_capacity((e.bytes as usize).min(64 << 20));
        self.read(i)?.read_to_end(&mut b)?;
        Ok(b)
    }
    pub fn json(&mut self, i: usize, most: u64) -> io::Result<serde_json::Value> { let b = self.whole(i, most)?; match json::read(&b) { Some((v, false)) => Ok(v), _ => bad("something in it can't be read") } }
}
fn piece<R: Read + Seek>(r: &mut R, at: u64, n: u64) -> io::Result<Vec<u8>> {
    r.seek(SeekFrom::Start(at))?;
    let mut b = Vec::with_capacity(n as usize);
    r.take(n).read_to_end(&mut b)?;
    if b.len() as u64 == n { Ok(b) } else { bad("it was cut off") }
}
/// Only for a file that another program made: close enough for a date.
fn moment(date: u64, time: u64) -> i64 {
    let (y, m, d) = ((date >> 9) as i64 + 1980, (date >> 5 & 15) as i64, (date & 31) as i64);
    let z = if m <= 2 { y - 1 } else { y };
    let days = z * 365 + z / 4 - z / 100 + z / 400 + (153 * ((m + 9) % 12) + 2) / 5 + d - 719_469;
    (days * 86_400 + (time >> 11) as i64 * 3600 + (time >> 5 & 63) as i64 * 60 + (time & 31) as i64 * 2) * 1000
}
struct Checked<'a> { r: Box<dyn Read + 'a>, left: u64, crc: Crc, want: u32, name: String }
impl Read for Checked<'_> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        if b.is_empty() { return Ok(0); }
        if self.left == 0 {
            if self.r.read(&mut [0])? > 0 { return bad(format!("{}: longer than it says", self.name)); }
            return if self.crc.sum() == self.want { Ok(0) } else { bad(format!("{}: damaged", self.name)) };
        }
        let most = b.len().min(usize::try_from(self.left).unwrap_or(usize::MAX));
        let n = self.r.read(b.get_mut(..most).unwrap_or_default())?;
        if n == 0 { return bad(format!("{}: shorter than it says", self.name)); }
        self.crc.update(b.get(..n).unwrap_or_default());
        self.left -= n as u64;
        Ok(n)
    }
}

#[cfg(test)]
#[path = "zip_test.rs"]
mod tests;
