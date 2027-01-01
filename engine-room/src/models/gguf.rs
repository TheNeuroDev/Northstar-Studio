//! Reads what a language model's file says about itself (the head of a GGUF), without reading the model. Enough to work out how much memory
//! it takes. A file from the internet can say anything, so every count and length has a limit, and nothing is set aside before it is there.
use std::{collections::HashMap, io::Read, path::{Path, PathBuf}};

/// The word list is the long part: 5 to 20 MB in the models of today.
const MOST: usize = 96 << 20;
/// What is read first. After that always twice as much.
const FIRST: usize = 2 << 20;
const LAYERS: u64 = 1024;
const PARTS: u32 = 512;

/// What one layer weighs, and what it remembers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Layer {
    /// Bytes. The experts of a mixture are on their own: they can stay in the memory of the computer.
    pub weights: u64, pub experts: u64,
    /// It looks back at earlier words (attention), or carries a state of a fixed size along (Mamba and its relatives). Some do both.
    pub looks_back: bool, pub state: bool,
}
/// What the head says. Zero: not said.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Head {
    pub arch: String, pub name: String,
    /// The longest context it was made for, in tokens.
    pub ctx: u64,
    pub embd: u64, pub vocab: u64, pub heads: u64, pub experts: u64, pub experts_used: u64,
    /// How wide a layer gets inside, a plain one and one expert.
    pub ff: u64, pub ff_expert: u64,
    /// For each layer: the numbers that it would keep of one word, if it looks back (`keeps`).
    pub keys: Vec<u64>, pub values: Vec<u64>,
    /// The layers that only look back this far.
    pub window: u64, pub windowed: Vec<bool>,
    /// Numbers of the fixed state of one layer, and how wide such a layer gets inside.
    pub state: u64, pub state_wide: u64,
    pub layers: Vec<Layer>,
    /// The table of all words. It stays with the processor. For the way out the card gets one of its own: `words_out`, or the same one
    /// once more when the file has no other (0).
    pub words: u64, pub words_out: u64,
    /// Words' values for every layer (Gemma's small ones): with the processor too.
    pub aside: u64,
    /// Everything else, on the card.
    pub rest: u64,
    /// How many files it is in.
    pub parts: u32,
}
impl Head {
    pub fn is_mixture(&self) -> bool { self.layers.iter().any(|l| l.experts > 0) }
    pub fn expert_bytes(&self) -> u64 { self.layers.iter().map(|l| l.experts).sum() }
    /// What layer i keeps of every word: numbers for the keys, and for the values.
    pub fn keeps(&self, i: usize) -> (u64, u64) {
        // One table for all three questions, in a layer that carries a state: that is the state's own. Only a few families do both.
        let does = self.layers.get(i).is_some_and(|l| l.looks_back && (!l.state || matches!(self.arch.as_str(), "falcon-h1" | "zaya1" | "inkling2")));
        let n = |l: &[u64]| if does { l.get(i).copied().unwrap_or(0) } else { 0 };
        (n(&self.keys), n(&self.values))
    }
    /// All that is in the file or files.
    pub fn bytes(&self) -> u64 { self.layers.iter().map(|l| l.weights + l.experts).sum::<u64>() + self.words + self.words_out + self.aside + self.rest }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum No { /// The head goes on after these bytes.
    Short, Bad(String) }
fn bad<T>(t: &str) -> Result<T, No> { Err(No::Bad(t.into())) }
const ODD: &str = "This file's description of itself makes no sense, so it can't be used.";

struct Bytes<'a> { b: &'a [u8], at: usize }
impl<'a> Bytes<'a> {
    fn take(&mut self, n: u64) -> Result<&'a [u8], No> {
        let n = usize::try_from(n).ok().filter(|n| *n <= MOST).ok_or_else(|| No::Bad(ODD.into()))?;
        let to = self.at.checked_add(n).ok_or(No::Short)?;
        let r = self.b.get(self.at..to).ok_or(No::Short)?;
        self.at = to;
        Ok(r)
    }
    fn n<const N: usize>(&mut self) -> Result<[u8; N], No> { self.take(N as u64)?.try_into().map_err(|_| No::Short) }
    fn u32(&mut self) -> Result<u32, No> { Ok(u32::from_le_bytes(self.n()?)) }
    fn u64(&mut self) -> Result<u64, No> { Ok(u64::from_le_bytes(self.n()?)) }
    fn text(&mut self) -> Result<&'a [u8], No> { let n = self.u64()?; self.take(n) }
}
/// How long a plain value of this kind is.
fn width(kind: u32) -> Option<u64> { Some(match kind { 0 | 1 | 7 => 1, 2 | 3 => 2, 4..=6 => 4, 10..=12 => 8, _ => return None }) }
/// Only whole numbers and yes/no are of use here.
fn whole(kind: u32, b: &[u8]) -> Option<u64> {
    let s = |n: i64| u64::try_from(n).ok();
    match kind {
        0 | 7 => b.first().map(|b| u64::from(*b)), 1 => s(i64::from(b.first()?.cast_signed())),
        2 => Some(u16::from_le_bytes(b.try_into().ok()?).into()), 3 => s(i16::from_le_bytes(b.try_into().ok()?).into()),
        4 => Some(u32::from_le_bytes(b.try_into().ok()?).into()), 5 => s(i32::from_le_bytes(b.try_into().ok()?).into()),
        10 => Some(u64::from_le_bytes(b.try_into().ok()?)), 11 => s(i64::from_le_bytes(b.try_into().ok()?)), _ => None,
    }
}
enum Said { One(u64), Each(Vec<u64>), Text(String) }
/// A block of so many numbers takes so many bytes (ggml's own table).
fn block(kind: u32) -> Option<(u64, u64)> {
    Some(match kind {
        0 | 26 => (1, 4), 1 | 25 | 30 => (1, 2), 24 | 43 => (1, 1), 27 | 28 => (1, 8), 2 | 20 => (32, 18), 3 => (32, 20), 6 => (32, 22), 7 => (32, 24), 8 => (32, 34), 9 => (32, 36), 10 => (256, 84), 11 | 21 => (256, 110), 12 => (256, 144), 13 => (256, 176), 14 => (256, 210), 15 => (256, 292),
        16 | 35 => (256, 66), 17 => (256, 74), 18 => (256, 98), 19 => (256, 50), 22 => (256, 82), 23 => (256, 136), 29 => (256, 56), 34 => (256, 54), 39 => (32, 17), 40 => (64, 36), 41 => (128, 18), 42 => (64, 18), _ => return None,
    })
}
/// In these families some layers look back only as far as the window: all but every n-th. True: the first of n is the one that sees all.
/// A family that is not here keeps everything, as llama.cpp does with Mistral's and Phi's window.
fn pattern(arch: &str) -> Option<(u64, bool)> {
    Some(match arch { "gemma2" | "gpt-oss" => (2, false), "gemma3" => (6, false), "gemma3n" => (5, false), "gemma4" | "cohere2" | "llama4" | "exaone4" | "exaone-moe" | "olmo2" | "afmoe" | "mellum" => (4, false), "cohere2moe" | "smallthinker" | "laguna" => (4, true), "plamo3" => (8, false), _ => return None })
}

/// Reads the head out of the first bytes of a file. `first`: this is a later part of that model, which only lists what it holds.
pub fn parse(b: &[u8], first: Option<&Head>) -> Result<Head, No> {
    let mut r = Bytes { b, at: 0 };
    if r.take(4)? != b"GGUF" { return bad("This is not a model file (GGUF)."); }
    if !matches!(r.u32()?, 2 | 3) { return bad("This model file has a version that Northstar doesn't know."); }
    let (tensors, count) = (r.u64()?, r.u64()?);
    if tensors > 100_000 || count > 10_000 { return bad(ODD); }
    let mut said: HashMap<String, Said> = HashMap::new();
    let mut words = 0;
    for _ in 0..count {
        let key = r.text()?;
        if key.len() > 65_535 { return bad(ODD); }
        let key = String::from_utf8_lossy(key).into_owned();
        let kind = r.u32()?;
        let v = match kind {
            8 => { let t = r.text()?; (t.len() <= 400).then(|| Said::Text(String::from_utf8_lossy(t).into_owned())) }
            9 => {
                let (of, n) = (r.u32()?, r.u64()?);
                if key == "tokenizer.ggml.tokens" { words = n; }
                match width(of) {
                    Some(w) => { let all = r.take(n.checked_mul(w).ok_or_else(|| No::Bad(ODD.into()))?)?; (n <= LAYERS).then(|| all.chunks_exact(w as usize).map(|c| whole(of, c)).collect::<Option<Vec<_>>>()).flatten().map(Said::Each) }
                    None if of == 8 => { if n > 8_000_000 { return bad(ODD); } for _ in 0..n { r.text()?; } None }
                    None => return bad(ODD),
                }
            }
            k => { let w = width(k).ok_or_else(|| No::Bad(ODD.into()))?; whole(k, r.take(w)?).map(Said::One) }
        };
        if let Some(v) = v { said.insert(key, v); }
    }
    let text = |k: &str| match said.get(k) { Some(Said::Text(t)) => t.clone(), _ => String::new() };
    let arch = first.map_or_else(|| text("general.architecture"), |f| f.arch.clone());
    if arch.is_empty() { return bad(ODD); }
    let of = |k: &str| said.get(&format!("{arch}.{k}"));
    let one = |k: &str| match of(k) { Some(Said::One(n)) => *n, Some(Said::Each(l)) => l.iter().copied().max().unwrap_or(0), _ => 0 };
    // The layers at the end that guess the next word ahead (MTP) are not loaded.
    let all = first.map_or_else(|| one("block_count"), |f| f.layers.len() as u64);
    if all > LAYERS { return bad(ODD); }
    let layers = all.saturating_sub(one("nextn_predict_layers")) as usize;
    let each = |k: &str, i: usize| match of(k) { Some(Said::One(n)) => Some(*n), Some(Said::Each(l)) => l.get(i).copied(), _ => None };
    let embd = one("embedding_length");
    let mut h = Head { name: text("general.name"), ctx: one("context_length"), embd, vocab: Some(one("vocab_size")).filter(|v| *v > 0).unwrap_or(words), heads: one("attention.head_count"), experts: one("expert_count"), experts_used: one("expert_used_count"), window: one("attention.sliding_window"), layers: vec![Layer::default(); layers], parts: match said.get("split.count") { Some(Said::One(n)) => u32::try_from(*n).ok().filter(|n| *n <= PARTS).ok_or_else(|| No::Bad(ODD.into()))?.max(1), _ => 1 }, ..Head::default() };
    for _ in 0..tensors {
        let name = String::from_utf8_lossy(r.text()?).into_owned();
        let dims = r.u32()?;
        if dims > 4 { return bad(ODD); }
        let (mut n, mut wide) = (1u64, 1);
        for i in 0..dims { let d = r.u64()?; if i == 0 { wide = d; } n = n.checked_mul(d).ok_or_else(|| No::Bad(ODD.into()))?; }
        let Some((numbers, bytes)) = block(r.u32()?) else { return bad("This model is packed in a way that is newer than Northstar.") };
        r.u64()?; // where it lies
        let size = n.div_ceil(numbers).checked_mul(bytes).filter(|s| *s < 1 << 50).ok_or_else(|| No::Bad(ODD.into()))?;
        let at = name.strip_prefix("blk.").and_then(|t| t.split_once('.')).and_then(|(i, t)| Some((i.parse::<usize>().ok()?, t)));
        match at {
            Some((i, t)) => if let Some(l) = h.layers.get_mut(i) {
                match t { "ffn_down.weight" => h.ff = h.ff.max(wide.min(1 << 24)), "ffn_down_exps.weight" => h.ff_expert = h.ff_expert.max(wide.min(1 << 24)), _ => {} }
                if t.starts_with("ffn_") && (t.contains("_exps.") || t.contains("_chexps.")) { l.experts += size; } else { l.weights += size; }
                if ["ssm_", "shortconv.", "time_mix_"].iter().any(|p| t.starts_with(p)) { l.state = true; }
                if ["attn_k.", "attn_kv.", "attn_k_b.", "attn_kv_a_mqa.", "attn_k_a_mqa."].iter().any(|p| t.starts_with(p)) { l.looks_back = true; }
                if t.starts_with("attn_qkv.") { l.looks_back = true; }
            },
            None => match name.as_str() {
                "token_embd.weight" => { h.words = size; if h.vocab == 0 { h.vocab = n / wide.max(1); } }
                "per_layer_token_embd.weight" => h.aside += size,
                "output.weight" => h.words_out = size,
                _ => h.rest += size,
            },
        }
    }
    let (k, v) = (one("attention.key_length"), one("attention.value_length"));
    let usual = embd.checked_div(h.heads).unwrap_or(0);
    let (ks, vs) = (one("attention.key_length_swa"), one("attention.value_length_swa"));
    let or = |a: u64, b: u64| if a > 0 { a } else { b };
    let (every, dense_first) = pattern(&arch).unwrap_or((0, false));
    let every = match of("attention.sliding_window_pattern") { Some(Said::One(n)) if every > 0 => *n, _ => every };
    // These share what the layers before them keep.
    let own = match arch.as_str() { "gemma3n" => 20, _ => all.saturating_sub(one("attention.shared_kv_layers")) } as usize;
    h.windowed = (0..layers).map(|i| h.window > 0 && every > 0 && match of("attention.sliding_window_pattern") { Some(Said::Each(l)) => l.get(i).is_some_and(|x| *x > 0), _ => { let at = i as u64 % every; if dense_first { at != 0 } else { at + 1 < every } } }).collect();
    let kept = |i: usize, long: u64| if i >= own { 0 } else { each("attention.head_count_kv", i).or_else(|| each("attention.head_count", i)).unwrap_or(0).saturating_mul(long).min(1 << 24) };
    let win = |i: usize| h.windowed.get(i) == Some(&true);
    let keys = (0..layers).map(|i| kept(i, if win(i) && ks > 0 { ks } else { or(k, usual) })).collect();
    let values = (0..layers).map(|i| kept(i, if win(i) && vs > 0 { vs } else { or(v, usual) })).collect();
    (h.keys, h.values) = (keys, values);
    let (inner, st, conv, groups, short) = (one("ssm.inner_size"), one("ssm.state_size"), one("ssm.conv_kernel"), one("ssm.group_count"), one("shortconv.l_cache"));
    let small = |a: u64, b: u64| a.saturating_mul(b).min(1 << 32);
    h.state = if one("wkv.head_size") > 0 { small(embd, one("wkv.head_size") + 2) } else if short > 0 { small(embd, short - 1) } else { small(conv.saturating_sub(1), inner.saturating_add(small(2 * groups.min(1 << 20), st))) + small(st, inner) };
    h.state_wide = if h.state == 0 { 0 } else { inner.saturating_add(small(2 * groups.min(1 << 20), st)).min(1 << 24) };
    (h.arch, h.embd, h.experts_used) = (arch, embd.min(1 << 24), h.experts_used.min(1 << 16));
    Ok(h)
}
/// Puts what the later parts of a model hold to what the first one said.
fn join(mut a: Head, l: Vec<Head>) -> Head {
    for b in l {
        for (x, y) in a.layers.iter_mut().zip(&b.layers) { x.weights += y.weights; x.experts += y.experts; x.looks_back |= y.looks_back; x.state |= y.state; }
        (a.ff, a.ff_expert) = (a.ff.max(b.ff), a.ff_expert.max(b.ff_expert));
        a.words += b.words; a.words_out += b.words_out; a.aside += b.aside; a.rest += b.rest;
    }
    a
}
/// What the first bytes of a file say of it, as far as they go. For a file that may be no language model at all (what.rs), and for what its
/// maker wrote about it. Nothing here has to make sense: what can't be read ends it.
#[derive(Debug, Default)]
pub struct Start { pub texts: HashMap<String, String>, pub numbers: HashMap<String, u64>, /// Short lists of words, such as its tags.
    pub words: HashMap<String, Vec<String>>, /// The names of what it holds, each with how many dimensions it has.
    pub holds: Vec<(String, usize)> }
/// So much is read of a file: the word list of a language model comes after everything that is asked for here.
pub const START: usize = 1 << 20;
pub fn start(b: &[u8]) -> Option<Start> {
    let mut r = Bytes { b, at: 0 };
    if r.take(4).ok()? != b"GGUF" { return None; }
    let mut s = Start::default();
    let _ = tell(&mut r, &mut s);
    Some(s)
}
fn tell(r: &mut Bytes, s: &mut Start) -> Result<(), No> {
    r.u32()?;
    let (tensors, count) = (r.u64()?, r.u64()?);
    let say = |b: &[u8]| String::from_utf8_lossy(b.get(..b.len().min(1000)).unwrap_or_default()).into_owned();
    for _ in 0..count.min(10_000) {
        let (key, kind) = (say(r.text()?), r.u32()?);
        match kind {
            8 => { s.texts.insert(key, say(r.text()?)); }
            9 => {
                let (of, n) = (r.u32()?, r.u64()?);
                if let Some(w) = width(of) { r.take(n.checked_mul(w).ok_or(No::Short)?)?; continue; }
                if of != 8 { return bad(ODD); }
                let mut l = Vec::new();
                for i in 0..n { let t = r.text()?; if i < 100 { l.push(say(t)); } }
                if n <= 100 { s.words.insert(key, l); }
            }
            k => { let b = r.take(width(k).ok_or(No::Short)?)?; if let Some(n) = whole(k, b) { s.numbers.insert(key, n); } }
        }
    }
    for _ in 0..tensors.min(100_000) {
        let (name, dims) = (say(r.text()?), r.u32()?.min(8));
        for _ in 0..dims { r.u64()?; }
        r.take(12)?;
        s.holds.push((name, dims as usize));
    }
    Ok(())
}
/// Only what kind of model it is, from the first lines of its head ("clip": the part that sees pictures). None: it doesn't say.
pub fn arch(p: &Path) -> Option<String> {
    let mut b = Vec::new();
    std::fs::File::open(p).ok()?.take(4096).read_to_end(&mut b).ok()?;
    let (mut at, size) = (24usize, |t: u32| Some(match t { 0 | 1 | 7 => 1, 2 | 3 => 2, 4..=6 => 4, 10..=12 => 8, _ => return None }));
    let mut take = |n: usize| { let r = b.get(at..at.checked_add(n)?); at += n; r };
    if !b.starts_with(b"GGUF") { return None; }
    let word = |t: Option<&[u8]>| t.and_then(|t| <[u8; 4]>::try_from(t).ok()).map(u32::from_le_bytes);
    for _ in 0..32 {
        let n = u64::from_le_bytes(take(8)?.try_into().ok()?);
        let key = take(usize::try_from(n).ok().filter(|n| *n < 256)?)?.to_vec();
        let kind = word(take(4))?;
        if kind == 8 {
            let n = u64::from_le_bytes(take(8)?.try_into().ok()?);
            let v = take(usize::try_from(n).ok().filter(|n| *n < 4096)?)?;
            if key == b"general.architecture" { return Some(String::from_utf8_lossy(v).into_owned()); }
        } else { take(size(kind)?)?; }
    }
    None
}
/// name-00001-of-00003.gguf: all three. Any other name: only itself.
pub fn parts(name: &str) -> Vec<String> {
    let all = || { let (stem, of) = name.strip_suffix(".gguf")?.rsplit_once("-of-")?; let stem = stem.strip_suffix("-00001")?; let n = of.parse::<u32>().ok().filter(|n| (1..=PARTS).contains(n))?; Some((1..=n).map(|i| format!("{stem}-{i:05}-of-{of}.gguf")).collect()) };
    all().unwrap_or_else(|| vec![name.into()])
}
fn read_one(p: &Path, first: Option<&Head>) -> Result<Head, String> {
    let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut f = std::fs::File::open(p).map_err(|e| format!("{name} can't be opened ({e})."))?;
    let (mut b, mut to) = (Vec::new(), FIRST);
    loop {
        let had = b.len();
        (&mut f).take((to - had) as u64).read_to_end(&mut b).map_err(|e| format!("{name} can't be read ({e})."))?;
        match parse(&b, first) { Ok(h) => return Ok(h), Err(No::Bad(t)) => return Err(t), Err(No::Short) if b.len() < to || to >= MOST => return Err(format!("{name} is not whole. Download it again.")), Err(No::Short) => to = (to * 2).min(MOST) }
    }
}
/// A model on this computer: its first file (or its only one).
pub fn read(p: &Path) -> Result<Head, String> {
    let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let first = read_one(p, None)?;
    let rest = parts(&name).iter().skip(1).map(|n| read_one(&p.with_file_name(n), Some(&first))).collect::<Result<Vec<_>, _>>()?;
    Ok(join(first, rest))
}
/// The heads of the models on this computer, read once for as long as a file stays the same. Reading one takes some milliseconds.
#[derive(Default)]
pub struct Known(std::sync::Mutex<HashMap<PathBuf, (Stamp, Head)>>);
/// Its size and when it was written.
type Stamp = (u64, Option<std::time::SystemTime>);
impl Known {
    pub fn read(&self, p: &Path) -> Result<Head, String> {
        let m = std::fs::metadata(p).map_err(|e| format!("{} can't be opened ({e}).", p.display()))?;
        let is: Stamp = (m.len(), m.modified().ok());
        if let Ok(k) = self.0.lock() && let Some((s, h)) = k.get(p) && *s == is { return Ok(h.clone()); }
        let h = read(p)?;
        if let Ok(mut k) = self.0.lock() { k.insert(p.into(), (is, h.clone())); }
        Ok(h)
    }
}

#[cfg(test)]
#[path = "gguf_test.rs"]
pub mod tests;
