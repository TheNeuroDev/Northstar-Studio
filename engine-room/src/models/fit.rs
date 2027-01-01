//! Whether a model suits this computer. The label is a promise about this computer, so it is worked out here for every model, whoever
//! suggested it. It compares what the model takes with what is there: card memory less some for Windows, normal memory less what Windows and
//! Northstar need. It says what runs when nothing else is loaded.
use super::gguf::{Head, Layer};
use crate::engines::card::{Card, Vendor};

pub const GB: u64 = 1 << 30;
const MB: u64 = 1 << 20;

/// Every number here that was not measured, or was measured on one computer only. What llama.cpp needs is not among them: `needs` was
/// compared with its own numbers (fit_test.rs).
pub mod assumed {
    use super::{GB, MB};
    /// Kept free on the card for Windows and the screen: this, and a twentieth of the card. A guess: a browser and a video take 0.3 to 1 GB.
    pub const SCREEN: u64 = 400 * MB;
    /// Kept free of the computer's memory: Windows 11 at rest takes about 4 GB, Northstar with its page 1.
    pub const SYSTEM: u64 = 5 * GB;
    /// What CUDA itself takes for a program that uses it, beside all that llama.cpp counts. Often seen as 0.3 to 0.5 GB. Not measured here.
    pub const CUDA: u64 = 500 * MB;
    /// What llama-server takes of the memory beside the model.
    pub const SERVER: u64 = 600 * MB;
    /// Looking at a picture takes this beside the file for pictures. Not measured.
    pub const EYES: u64 = 400 * MB;
    /// How much the processor reads from memory in a second. The slowest usual kind (DDR4 at 2133, in pairs) gave 27 words a second on
    /// the desktop with 1 GB to read for each. Faster memory only makes the answer better than promised.
    pub const READS: u64 = 25 * GB;
    /// Words (tokens) in a second: from here on it runs well, and below the second it is no use. A person reads 5 to 8.
    pub const WELL: u64 = 10;
    pub const LEAST: u64 = 2;
    /// A card inside the processor has no memory of its own but shares the computer's, at the speed of that. What fits in this much runs well.
    pub const SHARED: u64 = 6 * GB;
    /// Less than this is not a card of its own.
    pub const SMALL: u64 = 3 * GB;
    /// A picture model that is bigger than the card is brought there piece by piece, again for every step. Four times the card: each step
    /// waits for tens of gigabytes. sd-server's makers give no limit.
    pub const PIECES: u64 = 4;
    /// Voice and music that don't fit: Windows lends memory, and ACE-Step moves its parts in and out by itself. Not tried beyond twice.
    pub const LENT: u64 = 2;
    /// Without a card a picture takes minutes. A model bigger than this takes a quarter of an hour and more.
    pub const BY_PROCESSOR: u64 = 8 * GB;
}
use assumed::*;

/// Never "Fast": nobody measured it here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runs { Well, Slowly, No }
impl Runs {
    pub fn word(self) -> &'static str { match self { Runs::Well => "well", Runs::Slowly => "slowly", Runs::No => "no" } }
}
/// What this computer has, all of it. Bytes; 0: not known, and for `card` also: there is none that this can use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room { pub card: u64, pub ram: u64 }
impl Room {
    /// `feature`: chat, image, edit, upscale, video, voice, music. None: it can't run here at all (music on an AMD card).
    pub fn of(card: &Card, ram: u64, feature: &str) -> Option<Room> {
        let kind = match feature { "edit" | "upscale" | "video" => "image", f => f };
        match card.vendor.runs(kind) {
            "no" => None,
            "gpu" if card.vendor != Vendor::None => Some(
                // Inside the processor: what it uses is gone from the rest. Split, so that nothing is counted twice.
                if card.vendor == Vendor::Amd && card.memory < SMALL && ram > 0 {
                    // What Windows and Northstar need goes off once, before the rest is split. A little stays for the engine itself.
                    let free = ram.saturating_sub(SYSTEM);
                    let own = (ram / 2).min(SHARED).min(free.saturating_sub(GB));
                    if own == 0 { Room { card: 0, ram } } else { Room { card: (own + SCREEN) * 20 / 19, ram: free - own + SYSTEM } }
                } else { Room { card: card.memory, ram } }),
            _ => Some(Room { card: 0, ram }),
        }
    }
    /// What a model may take on the card.
    fn on_card(self) -> u64 { self.card.saturating_sub(SCREEN + self.card / 20) }
    /// What a model may take of the memory. Not known: as much as it likes.
    fn in_ram(self) -> u64 { if self.ram == 0 { u64::MAX } else { self.ram.saturating_sub(SYSTEM) } }
}
/// The files of a picture or video model, by who needs the card when. They take turns there (--offload-to-cpu): never added up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stages { pub text: u64, /// The bigger one of a pair that takes turns.
    pub main: u64, pub vae: u64, /// Everything together, which waits in the memory of the computer.
    pub all: u64 }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fits { pub runs: Runs, /// What it takes on the card at its fullest moment, in bytes.
    pub card: u64, pub ram: u64, /// One plain sentence.
    pub why: String }

fn say(b: u64) -> String { let g = b as f64 / GB as f64; if g < 9.95 { format!("{g:.1} GB") } else { format!("{g:.0} GB") } }
fn too_much(ram: u64, room: Room) -> Fits { Fits { runs: Runs::No, card: 0, ram, why: format!("It needs about {} of this computer's memory, and about {} can be free for it.", say(ram), say(room.in_ram())) } }

/// `work`: what the engine needs beside the model while it draws, in bytes.
pub fn picture(room: Room, s: Stages, work: u64) -> Fits {
    let ram = s.all.max(s.text).max(s.main).max(s.vae) + SERVER;
    // Reading the words and making the finished picture take less beside the model than drawing it.
    let card = (s.text + work / 2).max(s.main + work).max(s.vae + work);
    let have = room.on_card();
    if ram > room.in_ram() { return Fits { card, ..too_much(ram, room) }; }
    let f = |runs, why: &str| Fits { runs, card, ram, why: why.into() };
    if room.card == 0 { return if s.main + work <= BY_PROCESSOR { f(Runs::Slowly, "There is no graphics card for it, so the processor does the work. That takes minutes.") } else { f(Runs::No, "It is too much work for a processor without a graphics card.") }; }
    if card <= have { f(Runs::Well, "Each part of it fits on your graphics card when its turn comes.") }
    // The model can come in pieces, the room to draw in can't.
    else if work <= have && card <= have.saturating_mul(PIECES) { f(Runs::Slowly, "It is bigger than your graphics card, so it is brought there piece by piece.") }
    else { f(Runs::No, "It is far too big for your graphics card.") }
}
/// Voice and music: all of it is on the card at once.
pub fn together(room: Room, all: u64, work: u64) -> Fits {
    let (card, ram, have) = (all + work, all + SERVER, room.on_card());
    if ram > room.in_ram() { return Fits { card, ..too_much(ram, room) }; }
    let f = |runs, why: &str| Fits { runs, card, ram, why: why.into() };
    if room.card == 0 { return if card <= BY_PROCESSOR { f(Runs::Slowly, "There is no graphics card for it, so the processor does the work.") } else { f(Runs::No, "It is too much work for a processor without a graphics card.") }; }
    if card <= have { f(Runs::Well, "All of it fits on your graphics card.") } else if card <= have.saturating_mul(LENT) { f(Runs::Slowly, "It is bigger than your graphics card, so parts of it wait in the computer's memory.") } else { f(Runs::No, "It is far too big for your graphics card.") }
}

/// How the numbers that a model keeps of the talk so far are packed (kv_type).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kept(u64, u64);
impl Kept {
    pub const Q8: Kept = Kept(34, 32);
    pub fn of(t: &str) -> Kept { match t.trim().to_ascii_lowercase().as_str() { "q8_0" => Kept::Q8, "q4_0" => Kept(18, 32), "q5_0" => Kept(22, 32), "q4_1" => Kept(20, 32), "q5_1" => Kept(24, 32), "f32" => Kept(4, 1), _ => Kept(2, 1) } }
}
/// How a language model is started. `aside`: so many layers, from the first, leave their experts in the memory (--n-cpu-moe).
#[derive(Clone, Copy, Debug)]
pub struct Way { pub ctx: u64, pub kept: Kept, /// How many words are read at once (-ub).
    pub batch: u64, pub aside: usize }
impl Way { pub fn usual(ctx: u64) -> Way { Way { ctx, kept: Kept::Q8, batch: 512, aside: 0 } } }
/// What llama.cpp takes, in bytes, in the words of its own log: model, KV, compute. Without what CUDA takes for itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Needs { pub weights: u64, pub talk: u64, pub work: u64, pub ram: u64, pub ram_work: u64 }
impl Needs { pub fn card(&self) -> u64 { self.weights + self.talk + self.work } }
/// All layers on the card (-ngl 99), flash attention on, one talk at a time: as spec.rs starts it.
pub fn needs(h: &Head, w: Way) -> Needs {
    let long = |n: u64| n.next_multiple_of(256);
    let (ctx, near) = (long(w.ctx), long(h.window.min(1 << 32) + w.batch).min(long(w.ctx)));
    let win = |i: usize| h.windowed.get(i) == Some(&true);
    let mut n = Needs { weights: h.rest + if h.words_out > 0 { h.words_out } else { h.words }, ram: h.words + h.aside, ..Needs::default() };
    for (i, l) in h.layers.iter().enumerate() {
        n.weights += l.weights;
        if i < w.aside { n.ram += l.experts; } else { n.weights += l.experts; }
        let (k, v) = h.keeps(i);
        n.talk = n.talk.saturating_add((k + v).saturating_mul(if win(i) { near } else { ctx }) / w.kept.1 * w.kept.0);
        if l.state { n.talk += h.state * 4; }
    }
    // Which word may look at which: a number of two bytes for each pair, on both sides.
    let pairs = w.batch * 2 * (ctx + if h.windowed.contains(&true) { near } else { 0 });
    let asides = w.aside > 0 && h.is_mixture();
    let (experts, gather) = (3 * h.experts_used * h.ff_expert, h.experts_used * h.embd);
    // The widest moment of the widest layer. When the experts work elsewhere, their answers are gathered on the card.
    let wide = [3 * h.ff, 2 * h.state_wide, if w.aside < h.layers.len() { experts + gather } else { 0 }, if asides { gather + 2 * h.state_wide } else { 0 }].into_iter().max().unwrap_or(0);
    n.work = pairs + w.batch * 4 * (4 * h.embd + wide);
    n.ram_work = pairs + w.batch * 4 * (4 * h.embd + if asides { experts } else { 0 });
    n
}

/// One length of context that a model can have here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Context { pub ctx: u64, pub name: &'static str, /// Of a book.
    pub pages: u64, pub best: bool, pub fits: Fits }
impl Context { pub fn write(&self) -> serde_json::Value { let mut v = serde_json::json!({ "ctx": self.ctx, "name": self.name, "pages": self.pages, "runs": self.fits.runs.word() }); if self.best && let Some(o) = v.as_object_mut() { o.insert("best".into(), true.into()); } v } }
/// For a computer on which none of the usual lengths runs: the longer one first.
const SMALLER: [(u64, &str); 2] = [(16_384, "Small"), (8_192, "Tiny")];
const LENGTHS: [(u64, &str); 3] = [(32_768, "Short"), (65_536, "Medium"), (131_072, "Long")];
/// The lengths that make sense for this model on this computer. The longest one that runs well is the best one, and its label is the
/// model's. There is always one, also when nothing runs here: a person can try it anyway. `eyes`: the size of its file for pictures, or 0.
pub fn contexts(room: Room, h: &Head, eyes: u64) -> Vec<Context> {
    let of = |ctx: u64, name| Context { ctx, name, pages: (ctx * 50).div_ceil(32_768), best: false, fits: chat(room, h, eyes, Way::usual(ctx)) };
    let mut l: Vec<Context> = LENGTHS.iter().filter(|(n, _)| h.ctx == 0 || *n <= h.ctx).map(|(n, t)| of(*n, t)).collect();
    if l.is_empty() { l.push(of(h.ctx, "Short")); }
    // Everybody can have at least a small model: where none of the usual lengths runs at all, a shorter one may.
    let how = |c: &Context| match c.fits.runs { Runs::Well => 0, Runs::Slowly => 1, Runs::No => 2 };
    if l.iter().all(|c| c.fits.runs == Runs::No) { for (n, t) in SMALLER.iter().filter(|(n, _)| h.ctx == 0 || *n < h.ctx) { let c = of(*n, t); if l.first().is_none_or(|f| how(&c) < how(f)) { l.insert(0, c); } } }
    if l.iter().any(|c| c.fits.runs != Runs::No) { l.retain(|c| c.fits.runs != Runs::No); } else { l.truncate(1); }
    let best = l.iter().rposition(|c| c.fits.runs == Runs::Well).unwrap_or(0);
    if let Some(c) = l.get_mut(best) { c.best = true; }
    l
}
/// Every length that a person can choose for a model that is here, from `least` to what it was made for, each with how it runs. The short names
/// above are for a suggestion; who chooses himself may also take one that is too long for this computer, and is told so.
pub fn lengths(room: Room, h: &Head, eyes: u64, kept: Kept, least: u64) -> Vec<(u64, Fits)> {
    let most = if h.ctx == 0 { 131_072 } else { h.ctx };
    let mut l: Vec<u64> = (13..=20).map(|n| 1 << n).filter(|n| (least..=most).contains(n)).collect();
    if l.last() != Some(&most) { l.push(most); }
    l.into_iter().map(|n| (n, chat(room, h, eyes, Way { kept, ..Way::usual(n) }))).collect()
}
/// The label of a language model with this context.
pub fn chat(room: Room, h: &Head, eyes: u64, w: Way) -> Fits {
    let look = if eyes > 0 { eyes + EYES } else { 0 };
    let all = needs(h, Way { aside: 0, ..w });
    let whole = h.bytes() + all.talk + look;
    if room.card == 0 {
        // The processor reads all that a word needs from memory, and what a person asks about ten times slower than a card. So it has to be
        // twice as quick to be called well, and only the short talk is promised: a long one takes many minutes to read.
        let ram = whole + all.ram_work + SERVER;
        let word = per_word(h, h.bytes());
        return if ram > room.in_ram() || word * LEAST > READS { if ram > room.in_ram() { too_much(ram, room) } else { Fits { runs: Runs::No, card: 0, ram, why: "There is no graphics card for it, and it is too big for the processor alone.".into() } } }
            else if word * WELL * 2 <= READS && w.ctx <= 32_768 { Fits { runs: Runs::Well, card: 0, ram, why: "It is small enough for the processor, which does the work without a graphics card.".into() } }
            else { Fits { runs: Runs::Slowly, card: 0, ram, why: "There is no graphics card for it, so the processor does the work.".into() } };
    }
    let have = room.on_card().saturating_sub(CUDA + look);
    // As many layers as fit keep their experts on the card.
    let aside = if all.card() <= have || !h.is_mixture() { 0 } else { (1..=h.layers.len()).find(|n| needs(h, Way { aside: *n, ..w }).card() <= have).unwrap_or(h.layers.len()) };
    let n = needs(h, Way { aside, ..w });
    // What still doesn't fit goes to the memory too, layer by layer, and has to be read whole for every word.
    let over = n.card().saturating_sub(have);
    let (card, ram) = (n.card() - over + look + CUDA, n.ram + n.ram_work + over + SERVER);
    if ram > room.in_ram() { return Fits { card, ..too_much(ram, room) }; }
    if over == 0 && aside == 0 { return Fits { runs: Runs::Well, card, ram, why: "All of it fits on your graphics card.".into() }; }
    // Little of a plain model is left over (a layer or two of a 4B model on a 6 GB card): the memory gives that in no time.
    if aside == 0 && !h.is_mixture() && over * WELL * 2 <= READS && over <= room.card / 20 { return Fits { runs: Runs::Well, card, ram, why: "Nearly all of it fits on your graphics card, and the small rest works from memory.".into() }; }
    let experts: u64 = h.layers.iter().take(aside).map(|l| l.experts).sum();
    let word = per_word(h, experts) + over;
    // A mixture asks only a few of its experts for each word, so the memory can keep up, if it holds them with room to spare. But a long
    // question is read with nearly all of them. On the desktop, with under a third of the model on the card, 8,000 words took half a minute: that
    // is not called well.
    let easily = over == 0 && ram <= room.in_ram() / 5 * 3 && n.weights >= h.bytes() / 3;
    if easily && word * WELL <= READS { return Fits { runs: Runs::Well, card, ram, why: "Most of the work happens on your graphics card, and the rest of it fits easily in memory.".into() }; }
    if word * LEAST > READS { return Fits { runs: Runs::No, card, ram, why: "Too much of it is left over for the computer's memory, which is slow.".into() }; }
    Fits { runs: Runs::Slowly, card, ram, why: "It is bigger than your graphics card, so part of it works from the computer's memory, which is slower.".into() }
}
/// How much of these bytes is read for one word: of the experts only those that are asked.
fn per_word(h: &Head, bytes: u64) -> u64 {
    let experts = bytes.min(h.expert_bytes());
    let asked = if h.experts > 0 && h.experts_used > 0 { (u128::from(experts) * u128::from(h.experts_used.min(h.experts)) / u128::from(h.experts)) as u64 } else { experts };
    bytes - experts + asked
}
/// A model of which only the size is known (a list says no more): the shape that such models usually have. Good enough for a list. Read the
/// file's head before somebody relies on it. `billions`: its numbers, `active`: those of them that a word uses (A3B: 3), or 0.
pub fn guess(bytes: u64, billions: f64, active: f64, ctx: u64) -> Head {
    let b = if billions.is_finite() && billions > 0.0 { billions } else { bytes as f64 / 0.6e9 };
    // The small ones are shorter: 16 to 28 layers. The longest of them stands for all, so that no label promises too much.
    let small = b < 3.5;
    let layers = if small { 28 } else if b < 6.0 { 36 } else if b < 20.0 { 40 } else if b < 45.0 { 48 } else { 80 };
    let mix = active.is_finite() && active > 0.0 && active < b * 0.7;
    // Numbers kept for each word, by layer: 2 x 1024 in most plain models, half of that in mixtures.
    let kept = if mix { 512 } else { 1024 };
    let words = bytes / if small { 12 } else { 30 };
    let body = bytes.saturating_sub(2 * words) / layers;
    let experts = if mix { body / 10 * 9 } else { 0 };
    let embd = if small { 2048 } else if b < 6.0 || mix { 2560 } else if b < 45.0 { 4608 } else { 8192 };
    Head { ctx, embd, heads: 32, ff: if mix { 0 } else { embd * 4 }, ff_expert: if mix { 1024 } else { 0 }, experts: if mix { (b / active * 8.0) as u64 } else { 0 }, experts_used: if mix { 8 } else { 0 }, keys: vec![kept; layers as usize], values: vec![kept; layers as usize], layers: vec![Layer { weights: body - experts, experts, looks_back: true, state: false }; layers as usize], words, words_out: words, parts: 1, ..Head::default() }
}
#[cfg(test)]
#[path = "fit_test.rs"]
mod tests;
