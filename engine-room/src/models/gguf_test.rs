//! Made-up models in the shapes of real ones, and what their heads must be read as. A model here is only its head: the rest would be zeros.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::*;

#[derive(Clone)]
pub enum V { N(u32), F(f32), T(&'static str), L(Vec<u32>), Yes(Vec<bool>), Words(usize) }
#[derive(Clone)]
pub struct Made { pub arch: &'static str, pub kv: Vec<(String, V)>, pub t: Vec<(String, Vec<u64>, u32)> }
pub const Q4: u32 = 12;
const F32: u32 = 0;
fn text(o: &mut Vec<u8>, t: &str) { o.extend((t.len() as u64).to_le_bytes()); o.extend(t.as_bytes()); }
impl Made {
    pub fn new(arch: &'static str, kv: &[(&str, V)]) -> Made { Made { arch, kv: kv.iter().map(|(k, v)| (format!("{arch}.{k}"), v.clone())).collect(), t: Vec::new() } }
    /// layers, embd, heads, kv heads, head length, vocab, context
    fn usual(arch: &'static str, n: [u32; 8], more: &[(&str, V)]) -> Made {
        let mut l: Vec<(&str, V)> = ["block_count", "embedding_length", "attention.head_count", "attention.head_count_kv", "attention.key_length", "attention.value_length", "vocab_size", "context_length"].into_iter().zip(n.map(V::N)).filter(|(k, _)| more.iter().all(|m| m.0 != *k)).collect();
        l.extend(more.iter().cloned());
        let mut m = Made::new(arch, &l);
        m.kv.extend([("tokenizer.ggml.model".into(), V::T("none")), (format!("{arch}.attention.layer_norm_rms_epsilon"), V::F(1e-6))]);
        m.add("token_embd.weight", &[n[1].into(), n[6].into()], Q4).add("output_norm.weight", &[n[1].into()], F32)
    }
    pub fn add(mut self, name: &str, ne: &[u64], kind: u32) -> Made { self.t.push((name.into(), ne.to_vec(), kind)); self }
    fn swap(mut self, name: &str, kind: u32) -> Made { for t in &mut self.t { if t.0 == name { t.2 = kind; } } self }
    fn each(mut self, layers: u32, f: impl Fn(u32) -> Vec<(&'static str, Vec<u64>, u32)>) -> Made { for i in 0..layers { for (n, ne, k) in f(i) { self.t.push((format!("blk.{i}.{n}"), ne, k)); } } self }
    pub fn head(&self) -> Vec<u8> { self.with(&[("general.architecture".to_string(), V::T(self.arch))]) }
    fn with(&self, first: &[(String, V)]) -> Vec<u8> {
        let mut o = b"GGUF".to_vec();
        o.extend(3u32.to_le_bytes());
        o.extend((self.t.len() as u64).to_le_bytes());
        o.extend(((self.kv.len() + first.len()) as u64).to_le_bytes());
        for (k, v) in first.iter().chain(&self.kv) {
            text(&mut o, k);
            match v {
                V::N(n) => { o.extend(4u32.to_le_bytes()); o.extend(n.to_le_bytes()); }
                V::F(n) => { o.extend(6u32.to_le_bytes()); o.extend(n.to_le_bytes()); }
                V::T(t) => { o.extend(8u32.to_le_bytes()); text(&mut o, t); }
                V::L(l) => { o.extend(9u32.to_le_bytes()); o.extend(4u32.to_le_bytes()); o.extend((l.len() as u64).to_le_bytes()); for n in l { o.extend(n.to_le_bytes()); } }
                V::Yes(l) => { o.extend(9u32.to_le_bytes()); o.extend(7u32.to_le_bytes()); o.extend((l.len() as u64).to_le_bytes()); for n in l { o.push((*n).into()); } }
                V::Words(n) => { o.extend(9u32.to_le_bytes()); o.extend(8u32.to_le_bytes()); o.extend((*n as u64).to_le_bytes()); for i in 0..*n { text(&mut o, &format!("word{i}")); } }
            }
        }
        let mut at = 0u64;
        for (n, ne, k) in &self.t {
            text(&mut o, n);
            o.extend((ne.len() as u32).to_le_bytes());
            for d in ne { o.extend(d.to_le_bytes()); }
            o.extend(k.to_le_bytes());
            o.extend(at.to_le_bytes());
            let (a, b) = block(*k).unwrap();
            at += (ne.iter().product::<u64>() / a * b).next_multiple_of(32);
        }
        o
    }
    pub fn read(&self) -> Head { parse(&self.head(), None).unwrap() }
    fn size(&self) -> u64 { self.t.iter().map(|(_, ne, k)| { let (a, b) = block(*k).unwrap(); ne.iter().product::<u64>() / a * b }).sum() }
    /// As a file that llama.cpp opens: a hole on the disk after the head, so that it takes no space.
    pub fn write(&self, p: &Path) {
        let b = self.head();
        std::fs::write(p, &b).unwrap();
        let all: u64 = self.t.iter().map(|(_, ne, k)| { let (a, b) = block(*k).unwrap(); (ne.iter().product::<u64>() / a * b).next_multiple_of(32) }).sum();
        std::fs::OpenOptions::new().write(true).open(p).unwrap().set_len((b.len() as u64).next_multiple_of(32) + all).unwrap();
    }
}
type T = Vec<(&'static str, Vec<u64>, u32)>;
fn attn(e: u64, heads: u64, kv: u64, len: u64, gate: u64) -> T { vec![("attn_norm.weight", vec![e], F32), ("attn_q.weight", vec![e, heads * len * gate], Q4), ("attn_k.weight", vec![e, kv * len], Q4), ("attn_v.weight", vec![e, kv * len], Q4), ("attn_output.weight", vec![heads * len, e], Q4)] }
fn norms(names: &[&'static str], n: u64) -> T { names.iter().map(|t| (*t, vec![n], F32)).collect() }
fn ffn(e: u64, f: u64) -> T { vec![("ffn_norm.weight", vec![e], F32), ("ffn_gate.weight", vec![e, f], Q4), ("ffn_up.weight", vec![e, f], Q4), ("ffn_down.weight", vec![f, e], Q4)] }
fn moe(e: u64, n: u64, f: u64) -> T { vec![("ffn_gate_inp.weight", vec![e, n], F32), ("ffn_gate_exps.weight", vec![e, f, n], Q4), ("ffn_up_exps.weight", vec![e, f, n], Q4), ("ffn_down_exps.weight", vec![f, e, n], Q4)] }
fn all(l: impl IntoIterator<Item = T>) -> T { l.into_iter().flatten().collect() }

/// The shapes of Llama 3.1 8B, Qwen3 30B A3B, Gemma 3 12B, GLM 4 9B, Qwen3.5 35B A3B and Qwen3 4B, all packed as Q4_K.
pub fn made() -> Vec<(&'static str, Made)> {
    vec![
        ("llama-8b", Made::usual("llama", [32, 4096, 32, 8, 128, 128, 128_256, 131_072], &[("feed_forward_length", V::N(14336))]).add("output.weight", &[4096, 128_256], 14).each(32, |_| all([attn(4096, 32, 8, 128, 1), ffn(4096, 14336)]))),
        ("qwen3moe-30b", Made::usual("qwen3moe", [48, 2048, 32, 4, 128, 128, 151_936, 262_144], &[("feed_forward_length", V::N(6144)), ("expert_count", V::N(128)), ("expert_used_count", V::N(8)), ("expert_feed_forward_length", V::N(768))]).add("output.weight", &[2048, 151_936], 14).each(48, |_| all([attn(2048, 32, 4, 128, 1), norms(&["attn_q_norm.weight", "attn_k_norm.weight"], 128), norms(&["ffn_norm.weight"], 2048), moe(2048, 128, 768)]))),
        ("gemma3-12b", Made::usual("gemma3", [48, 3840, 16, 8, 256, 256, 262_208, 131_072], &[("feed_forward_length", V::N(15360)), ("attention.sliding_window", V::N(1024))]).each(48, |_| all([attn(3840, 16, 8, 256, 1), norms(&["attn_q_norm.weight", "attn_k_norm.weight"], 256), norms(&["post_attention_norm.weight", "post_ffw_norm.weight"], 3840), ffn(3840, 15360)]))),
        ("glm4-9b", Made::usual("glm4", [40, 4096, 32, 2, 128, 128, 151_552, 131_072], &[("feed_forward_length", V::N(13568))]).add("output.weight", &[4096, 151_552], 14).each(40, |_| all([attn(4096, 32, 2, 128, 1), norms(&["post_attention_norm.weight", "post_ffw_norm.weight", "ffn_norm.weight"], 4096), vec![("ffn_up.weight", vec![4096, 2 * 13568], Q4), ("ffn_down.weight", vec![13568, 4096], Q4)]]))),
        ("qwen35moe-35b", mixed(256)),
        ("qwen3-4b", Made::usual("qwen3", [36, 2560, 32, 8, 128, 128, 151_936, 40_960], &[("feed_forward_length", V::N(9728))]).each(36, |_| all([attn(2560, 32, 8, 128, 1), norms(&["attn_q_norm.weight", "attn_k_norm.weight"], 128), ffn(2560, 9728)]))),
    ]
}
/// The shapes of gpt-oss 20B and Phi 4 14B. The rule in fit.rs was written without looking at these two: they test it.
pub fn unseen() -> Vec<(&'static str, Made)> {
    let (e, q8, mx) = (2880, 8, 39);
    vec![
        ("gpt-oss-20b", Made::usual("gpt-oss", [24, 2880, 64, 8, 64, 64, 201_088, 131_072], &[("feed_forward_length", V::N(2880)), ("expert_count", V::N(32)), ("expert_used_count", V::N(4)), ("expert_feed_forward_length", V::N(2880)), ("attention.sliding_window", V::N(128))]).swap("token_embd.weight", q8).add("output.weight", &[e, 201_088], q8)
            .each(24, |_| all([norms(&["attn_norm.weight", "post_attention_norm.weight", "attn_output.bias"], e), norms(&["attn_sinks.weight"], 64), norms(&["ffn_gate_inp.bias"], 32), vec![("attn_q.weight", vec![e, 4096], q8), ("attn_k.weight", vec![e, 512], q8), ("attn_v.weight", vec![e, 512], q8), ("attn_output.weight", vec![4096, e], q8), ("ffn_gate_inp.weight", vec![e, 32], F32),
                ("ffn_gate_exps.weight", vec![e, e, 32], mx), ("ffn_up_exps.weight", vec![e, e, 32], mx), ("ffn_down_exps.weight", vec![e, e, 32], mx), ("ffn_gate_exps.bias", vec![e, 32], F32), ("ffn_up_exps.bias", vec![e, 32], F32), ("ffn_down_exps.bias", vec![e, 32], F32)]]))),
        ("phi4-14b", Made::usual("phi3", [40, 5120, 40, 10, 128, 128, 100_352, 131_072], &[("feed_forward_length", V::N(17_920)), ("rope.dimension_count", V::N(128)), ("attention.sliding_window", V::N(4096))]).add("output.weight", &[5120, 100_352], 14)
            .each(40, |_| all([norms(&["attn_norm.weight", "ffn_norm.weight"], 5120), vec![("attn_qkv.weight", vec![5120, 7680], Q4), ("attn_output.weight", vec![5120, 5120], Q4), ("ffn_down.weight", vec![17_920, 5120], Q4), ("ffn_up.weight", vec![5120, 35_840], Q4)]]))),
    ]
}
/// Three layers of four carry a state along, and every layer is a mixture: how the 35B models of 2026 are made.
pub fn mixed(experts: u32) -> Made {
    let (n, e) = (u64::from(experts), 2048);
    Made::usual("qwen35moe", [40, 2048, 16, 2, 256, 256, 248_320, 262_144], &[("feed_forward_length", V::N(5120)), ("expert_count", V::N(experts)), ("expert_used_count", V::N(8)), ("expert_feed_forward_length", V::N(512)), ("expert_shared_feed_forward_length", V::N(512)), ("full_attention_interval", V::N(4)), ("rope.dimension_sections", V::L(vec![11, 11, 10, 0])), ("ssm.conv_kernel", V::N(4)), ("ssm.inner_size", V::N(4096)), ("ssm.state_size", V::N(128)), ("ssm.time_step_rank", V::N(32)), ("ssm.group_count", V::N(16))]).add("output.weight", &[e, 248_320], 14)
        .each(40, |i| all([
            norms(&["attn_norm.weight", "post_attention_norm.weight"], e),
            if (i + 1) % 4 == 0 { all([attn(e, 16, 2, 256, 2).into_iter().skip(1).collect(), norms(&["attn_q_norm.weight", "attn_k_norm.weight"], 256)]) }
            else { vec![("attn_qkv.weight", vec![e, 8192], Q4), ("attn_gate.weight", vec![e, 4096], Q4), ("ssm_conv1d.weight", vec![4, 8192], F32), ("ssm_dt.bias", vec![32], F32), ("ssm_a", vec![32], F32), ("ssm_alpha.weight", vec![e, 32], F32), ("ssm_beta.weight", vec![e, 32], F32), ("ssm_norm.weight", vec![128], F32), ("ssm_out.weight", vec![4096, e], Q4)] },
            moe(e, n, 512),
            vec![("ffn_gate_inp_shexp.weight", vec![e, 1], F32), ("ffn_gate_shexp.weight", vec![e, 512], Q4), ("ffn_up_shexp.weight", vec![e, 512], Q4), ("ffn_down_shexp.weight", vec![512, e], Q4)],
        ]))
}
/// NORTHSTAR_MADE_UP=<folder> cargo test --bin northstar writes_the -- --ignored: the files for tests/measure_llama.cpp.
#[test]
#[ignore = "only for measuring what llama.cpp needs"]
fn writes_the_made_up_models() { let to = PathBuf::from(std::env::var("NORTHSTAR_MADE_UP").unwrap()); for (n, m) in made().into_iter().chain(unseen()) { m.write(&to.join(format!("{n}.gguf"))); } }

#[test]
fn what_a_model_says_about_itself() {
    let all = made();
    let head = |n: &str| all.iter().find(|a| a.0 == n).unwrap().1.read();
    for (n, m) in &all { let h = m.read(); assert_eq!((h.bytes(), h.layers.iter().all(|l| l.weights > 0)), (m.size(), true), "{n}: every tensor counts once"); }
    let h = head("llama-8b");
    assert_eq!((h.arch.as_str(), h.layers.len(), h.ctx, h.vocab, h.heads, h.embd, h.ff, h.keeps(0), h.keeps(31), h.keeps(32), h.is_mixture(), h.parts), ("llama", 32, 131_072, 128_256, 32, 4096, 14336, (1024, 1024), (1024, 1024), (0, 0), false, 1));
    let h = head("qwen3moe-30b");
    assert_eq!((h.experts, h.experts_used, h.ff_expert, h.is_mixture()), (128, 8, 768, true));
    assert!(h.expert_bytes() * 10 > h.bytes() * 9, "nearly all of it is experts");
    let h = head("gemma3-12b");
    assert_eq!((h.window, h.windowed.iter().filter(|w| !**w).count(), h.windowed[5], h.words_out), (1024, 8, false, 0));
    // Three of four layers carry a state and keep nothing of each word.
    let h = head("qwen35moe-35b");
    assert_eq!((h.layers.iter().filter(|l| l.state).count(), h.keeps(0), h.keeps(3), h.state), (30, (0, 0), (512, 512), 3 * 8192 + 128 * 4096));
    let tensor = |m: Made, i: u32, k: u64| m.add(&format!("blk.{i}.attn_k.weight"), &[64, k], Q4).add(&format!("blk.{i}.ssm_a"), &[8], 0);
    // Heads for each layer, layers that share what others keep, layers that guess ahead, a window said for each layer, and one table for the window's layers.
    let m = Made::new("made-up", &[("block_count", V::N(4)), ("nextn_predict_layers", V::N(1)), ("embedding_length", V::N(512)), ("attention.head_count", V::N(8)), ("attention.head_count_kv", V::L(vec![8, 2, 0, 8]))]);
    let m = (0..4).fold(m, |m, i| m.add(&format!("blk.{i}.attn_k.weight"), &[256, 64], Q4));
    assert_eq!((m.read().layers.len(), (0..4).map(|i| m.read().keeps(i).0).collect::<Vec<_>>()), (3, vec![512, 128, 0, 0]));
    let m = Made::new("gemma4", &[("block_count", V::N(4)), ("embedding_length", V::N(512)), ("attention.head_count", V::N(4)), ("attention.key_length", V::N(256)), ("attention.key_length_swa", V::N(64)), ("attention.value_length", V::N(256)), ("attention.shared_kv_layers", V::N(1)), ("attention.sliding_window", V::N(512)), ("attention.sliding_window_pattern", V::Yes(vec![true, false, true, false]))]);
    let m = (0..4).fold(m, |m, i| m.add(&format!("blk.{i}.attn_k.weight"), &[256, 64], Q4)).add("per_layer_token_embd.weight", &[256, 100], Q4);
    let h = m.read();
    assert_eq!((h.windowed.clone(), (0..4).map(|i| h.keeps(i)).collect::<Vec<_>>(), h.aside), (vec![true, false, true, false], vec![(256, 1024), (1024, 1024), (256, 1024), (0, 0)], 14400));
    // Mistral and Phi say a window that llama.cpp doesn't use.
    assert_eq!(Made::new("phi3", &[("block_count", V::N(2)), ("attention.sliding_window", V::N(512))]).read().windowed, [false, false]);
    let both = |arch| tensor(Made::new(arch, &[("block_count", V::N(1)), ("embedding_length", V::N(512)), ("attention.head_count", V::N(8))]), 0, 256).read().keeps(0).0;
    assert_eq!((both("falcon-h1"), both("jamba")), (512, 0));
}
#[test]
fn the_long_word_list_and_models_in_parts() {
    let d = std::env::temp_dir().join(format!("ns-gguf-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let mut m = made().remove(0).1;
    m.kv.insert(0, ("tokenizer.ggml.tokens".into(), V::Words(400_000)));
    m.kv.retain(|k| !k.0.ends_with("vocab_size"));
    assert!(m.head().len() > 2 * FIRST, "longer than what is read first");
    let p = d.join("long.gguf");
    std::fs::write(&p, m.head()).unwrap();
    assert_eq!((read(&p).unwrap().vocab, read(&p).unwrap().bytes()), (400_000, m.size()));
    // Cut in the middle of the head, as a download that was stopped leaves it.
    std::fs::write(&p, &m.head()[..3_000_000]).unwrap();
    assert_eq!(read(&p).unwrap_err(), "long.gguf is not whole. Download it again.");
    // In three parts: only the first says what it is. One layer lies in two of them.
    let whole = made().remove(1).1;
    let (a, rest) = whole.t.split_at(whole.t.len() / 3);
    let (b, c) = rest.split_at(rest.len() / 2 + 3);
    let mut first = Made { t: a.to_vec(), ..whole.clone() };
    first.kv.push(("split.count".into(), V::N(3)));
    std::fs::write(d.join("m-00001-of-00003.gguf"), first.head()).unwrap();
    for (i, t) in [(2, b), (3, c)] { std::fs::write(d.join(format!("m-0000{i}-of-00003.gguf")), Made { arch: "", kv: vec![("split.count".into(), V::N(3))], t: t.to_vec() }.with(&[])).unwrap(); }
    let h = read(&d.join("m-00001-of-00003.gguf")).unwrap();
    assert_eq!(Head { parts: 1, ..h }, whole.read());
    std::fs::remove_file(d.join("m-00002-of-00003.gguf")).unwrap();
    assert!(read(&d.join("m-00001-of-00003.gguf")).unwrap_err().starts_with("m-00002-of-00003.gguf can't be opened"));
    assert_eq!((parts("a.gguf"), parts("a-00001-of-00002.gguf"), parts("a-00002-of-00002.gguf").len(), parts("a-00001-of-99999.gguf").len(), parts("a-00001-of-00000.gguf").len()), (vec!["a.gguf".to_string()], vec!["a-00001-of-00002.gguf".into(), "a-00002-of-00002.gguf".into()], 1, 1, 1));
    // Read once, and again when the file is another.
    let (k, p) = (Known::default(), d.join("known.gguf"));
    std::fs::write(&p, whole.head()).unwrap();
    assert_eq!(k.read(&p), k.read(&p));
    std::fs::write(&p, "a web page").unwrap();
    assert_eq!(k.read(&p).unwrap_err(), "This is not a model file (GGUF).");
    std::fs::remove_dir_all(d).unwrap();
}
/// Whatever a file says, the answer comes at once and nothing is set aside for it.
#[test]
fn a_file_that_lies_does_no_harm() {
    let good = made().remove(1).1.head();
    // The start says how many tensors and how many facts.
    for (at, n) in [(8, u64::MAX), (8, 100_001), (16, u64::MAX), (16, 10_001)] { let mut b = good.clone(); b[at..at + 8].copy_from_slice(&n.to_le_bytes()); assert!(matches!(parse(&b, None), Err(No::Bad(_))), "{at} {n}"); }
    let fact = |kind: u32, rest: &[u8]| { let mut b = b"GGUF".to_vec(); b.extend(3u32.to_le_bytes()); b.extend(0u64.to_le_bytes()); b.extend(1u64.to_le_bytes()); text(&mut b, "x"); b.extend(kind.to_le_bytes()); b.extend(rest); b };
    let list = |of: u32, n: u64| { let mut r = of.to_le_bytes().to_vec(); r.extend(n.to_le_bytes()); r };
    for (b, short) in [(fact(8, &u64::MAX.to_le_bytes()), false), (fact(9, &list(4, u64::MAX)), false), (fact(9, &list(8, u64::MAX)), false), (fact(9, &list(9, 3)), false), (fact(77, &[]), false), (fact(9, &list(8, 7_000_000)), true), (fact(8, &1000u64.to_le_bytes()), true)] { let r = parse(&b, None).unwrap_err(); assert_eq!(r == No::Short, short, "{r:?}"); }
    let size = |ne: &[u64], k: u32| { let mut m = Made::new("llama", &[("block_count", V::N(1))]); m.t.push(("x".into(), vec![1], 0)); let mut b = m.head(); b.truncate(b.len() - 24); b.extend((ne.len() as u32).to_le_bytes()); for d in ne { b.extend(d.to_le_bytes()); } b.extend(k.to_le_bytes()); b.extend(0u64.to_le_bytes()); parse(&b, None) };
    assert_eq!(size(&[8], 0).unwrap().rest, 32);
    assert!(size(&[u64::MAX, 2], 0).is_err() && size(&[1 << 62], 0).is_err() && size(&[1, 1, 1, 1, 1], 0).is_err());
    assert_eq!(size(&[8], 99), Err(No::Bad("This model is packed in a way that is newer than Northstar.".into())));
    assert!(matches!(parse(&Made::new("llama", &[("block_count", V::N(u32::MAX))]).head(), None), Err(No::Bad(_))));
    assert!(matches!(parse(b"<html>nothing here</html>", None), Err(No::Bad(_))));
    // Cut anywhere, or one byte changed anywhere: an answer, never a crash. A step that is no multiple of the usual lengths.
    for n in (0..good.len()).step_by(97) { assert!(matches!(parse(&good[..n], None), Err(No::Short)), "{n}"); }
    for n in (0..good.len()).step_by(13) { for x in [0xff, 0x80, 0x01] { let mut b = good.clone(); b[n] ^= x; if let Ok(h) = parse(&b, None) { let _ = (h.bytes(), h.keeps(0), crate::models::fit::contexts(crate::models::fit::Room { card: 12 << 30, ram: 32 << 30 }, &h, 0)); } } }
}
/// Before a download only the head is fetched, in steps, whatever else the file holds.
#[tokio::test]
async fn a_head_from_the_internet() {
    use axum::{Router, body::Body, extract::{Request, State}, response::Response};
    use std::sync::{Arc, Mutex};
    type Site = (Arc<Vec<u8>>, Arc<Mutex<Vec<String>>>);
    async fn site(State((b, asked)): State<Site>, r: Request) -> Response<Body> {
        let range = r.headers().get("range").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
        asked.lock().unwrap().push(range.clone());
        let (x, y) = range.strip_prefix("bytes=").unwrap().split_once('-').unwrap();
        let (x, y) = (x.parse::<usize>().unwrap(), y.parse::<usize>().unwrap().min(b.len() - 1));
        if r.uri().path().ends_with("page.gguf") { return Response::new(Body::from("<html>sign in</html>")); }
        if x >= b.len() { return Response::builder().status(416).body(Body::empty()).unwrap(); }
        Response::builder().status(206).header("content-range", format!("bytes {x}-{y}/{}", b.len())).body(Body::from(b[x..=y].to_vec())).unwrap()
    }
    let mut m = made().remove(0).1;
    m.kv.push(("tokenizer.ggml.tokens".into(), V::Words(300_000)));
    let head = m.head();
    let mut file = head.clone();
    file.resize(20 << 20, 0);
    let asked = Arc::new(Mutex::new(Vec::new()));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = l.local_addr().unwrap();
    tokio::spawn(axum::serve(l, Router::new().fallback(site).with_state((Arc::new(file), asked.clone()))).into_future());
    let h = crate::data::tests::home();
    let net = Net::new(&h.0, Arc::new(h.open()), Some(format!("http://{at}"))).unwrap();
    let url = |n: &str| [format!("https://huggingface.co/made/up/resolve/main/{n}")];
    assert_eq!(fetch(&net, &url("m.gguf")).await.unwrap(), m.read());
    let l = asked.lock().unwrap().clone();
    assert_eq!(l, ["bytes=0-2097151", "bytes=2097152-4194303", "bytes=4194304-8388607"], "no more than twice what was needed: {}", head.len());
    assert_eq!((fetch(&net, &url("page.gguf")).await.unwrap_err().say, fetch(&net, &[]).await.unwrap_err().code), ("This is not a model file (GGUF).".into(), "wrong"));
}
