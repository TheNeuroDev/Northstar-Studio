//! What is written when a model is used, renamed or brought back. Everything in here is made up.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::*;
use crate::{engines::card::Vendor, models::gguf::tests::made};
use serde_json::json;

pub struct Home(pub PathBuf);
impl Drop for Home { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
impl Home {
    pub fn new() -> Home {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let h = std::env::temp_dir().join(format!("ns-models-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        for d in ["config", "models", "image-models"] { std::fs::create_dir_all(h.join(d)).unwrap(); }
        Home(h)
    }
    pub fn put(&self, name: &str, b: impl AsRef<[u8]>) { let p = self.0.join(name); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, b).unwrap(); }
    pub fn model(&self, name: &str) { self.put(&format!("models/{name}"), made()[0].1.head()); }
    pub fn eyes(&self, name: &str) { self.put(&format!("models/{name}"), [b"GGUF".as_slice(), &3u32.to_le_bytes(), &0u64.to_le_bytes(), &1u64.to_le_bytes(), &20u64.to_le_bytes(), b"general.architecture", &8u32.to_le_bytes(), &4u64.to_le_bytes(), b"clip"].concat()); }
    pub fn set(&self, name: &str, v: Value) { self.put(&format!("config/{name}"), v.to_string()); }
    pub fn get(&self, name: &str) -> Value { serde_json::from_slice(&std::fs::read(self.0.join("config").join(name)).unwrap()).unwrap() }
    pub fn at(&self, name: &str) -> String { self.0.join("models").join(name).display().to_string() }
}
pub fn card() -> Card { Card { vendor: Vendor::Nvidia, name: String::new(), memory: 8 << 30, uuid: String::new(), more: false } }

#[test]
fn a_model_is_used_with_its_eyes_and_without_the_old_ones_settings() {
    let h = Home::new();
    h.model("Fine model-Q4_K_M.gguf");
    h.eyes("mmproj-Something else.gguf");
    h.eyes("Fine model (Vision) F16.gguf");
    h.set("chat-model.json", json!({ "gguf": h.at("Old.gguf"), "name": "Old", "cpu_moe": 28, "ctx": 65536, "kv_type": "f16", "extra_args": "--tuned 1", "mine": "stays" }));
    assert_eq!(use_model(&h.0, &card(), &["chat"], "Fine model-Q4_K_M.gguf", None).unwrap(), "Fine model-Q4_K_M");
    assert_eq!(h.get("chat-model.json"), json!({ "gguf": h.at("Fine model-Q4_K_M.gguf"), "name": "Fine model-Q4_K_M", "cpu_moe": -1, "ctx": 65536, "kv_type": "f16", "mine": "stays", "mmproj": "" }));
    // Named after the model: its own.
    h.eyes("Fine model-Q4_K_M-mmproj-F16.gguf");
    h.set("chat-model.json", json!({}));
    use_model(&h.0, &card(), &["chat"], "Fine model-Q4_K_M.gguf", Some(131_072)).unwrap();
    let c = h.get("chat-model.json");
    assert_eq!((&c["mmproj"], &c["ctx"]), (&json!(h.at("Fine model-Q4_K_M-mmproj-F16.gguf")), &json!(131_072)));
    // Picked again: what a person changed by hand meanwhile stays.
    h.set("chat-model.json", json!({ "gguf": h.at("Fine model-Q4_K_M.gguf"), "name": "Mine", "cpu_moe": 7, "extra_args": "--own" }));
    use_model(&h.0, &card(), &["chat"], "Fine model-Q4_K_M.gguf", None).unwrap();
    assert_eq!((&h.get("chat-model.json")["cpu_moe"], &h.get("chat-model.json")["name"], &h.get("chat-model.json")["extra_args"]), (&json!(7), &json!("Mine"), &json!("--own")));
}
#[test]
fn chat_and_code_with_the_same_model_share_one_engine() {
    let h = Home::new();
    h.model("A.gguf");
    h.eyes("some eyes-mmproj.gguf");
    let own = h.0.join("other/llama-server").display().to_string();
    h.set("chat-model.json", json!({ "gguf": h.at("A.gguf"), "name": "A by hand", "mmproj": h.at("some eyes-mmproj.gguf"), "ctx": 48_000, "cpu_moe": 12, "kv_type": "f16", "extra_args": "-b 4096", "server": own }));
    use_model(&h.0, &card(), &["code"], "A.gguf", None).unwrap();
    let (a, b) = (spec::model(&h.0, &card(), "chat").unwrap(), spec::model(&h.0, &card(), "code").unwrap());
    assert_eq!(a.same(), b.same(), "review problem 235: its server and its eyes were left out");
    assert_eq!(b.name, "A by hand");
}
#[test]
fn half_a_model_is_not_used() {
    let h = Home::new();
    h.set("chat-model.json", json!({ "gguf": "x" }));
    for f in ["B-00001-of-00003.gguf", "B-00003-of-00003.gguf"] { h.model(f); }
    h.eyes("E-mmproj.gguf");
    for (rel, says) in [("B-00001-of-00003.gguf", "B-00002-of-00003.gguf"), ("gone.gguf", "not there"), ("E-mmproj.gguf", "no model"), ("../config/chat-model.json", "can't be used")] { assert!(use_model(&h.0, &card(), &["chat"], rel, None).unwrap_err().contains(says), "{rel}"); }
    assert_eq!(h.get("chat-model.json"), json!({ "gguf": "x" }));
    h.model("B-00002-of-00003.gguf");
    assert_eq!(use_model(&h.0, &card(), &["chat", "code"], "B-00001-of-00003.gguf", None).unwrap(), "B");
    // A settings file that can't be read is not written over.
    h.put("config/chat-model.json", "{ \"gguf\": ");
    assert!(use_model(&h.0, &card(), &["chat"], "B-00001-of-00003.gguf", None).is_err());
    assert_eq!(std::fs::read_to_string(h.0.join("config/chat-model.json")).unwrap(), "{ \"gguf\": ");
}
#[test]
fn what_is_cut_off_leaves_the_old_file_whole() {
    let h = Home::new();
    h.set("models.json", json!({ "a": 1 }));
    assert!(change(&h.0, "models.json", |c| { c.insert("b".into(), 2.into()); Err("no".into()) }).is_err());
    assert_eq!(h.get("models.json"), json!({ "a": 1 }));
    h.put("config/models.json.new", "{ half"); // left behind by a power cut
    change(&h.0, "models.json", |c| { c.insert("b".into(), 2.into()); Ok(()) }).unwrap();
    assert_eq!((h.get("models.json"), h.0.join("config/models.json.new").exists()), (json!({ "a": 1, "b": 2 }), false));
    // As Notepad and Windows PowerShell write it.
    h.put("config/northstar.json", b"\xef\xbb\xbf{\"skipped\": [\"video\", \"music\"], \"brand\": {\"name\": \"\\u0026 \\u0027x\\u0027\"}}");
    not_skipped(&h.0, "video").unwrap();
    assert_eq!(h.get("northstar.json"), json!({ "skipped": ["music"], "brand": { "name": "& 'x'" } }));
}
#[test]
fn llmfit_comes_out_of_its_zip() {
    // zip -j made with Python: one folder, one program of 3,000 bytes, packed.
    let exe: Vec<u8> = (0..3000u32).map(|i| (i % 7) as u8).collect();
    let mut packed = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
    std::io::Write::write_all(&mut packed, &exe).unwrap();
    let packed = packed.finish().unwrap();
    let mut crc = flate2::Crc::new();
    crc.update(&exe);
    let name = b"llmfit-v1/llmfit.exe";
    let two = |n: usize| (n as u16).to_le_bytes();
    let four = |n: usize| (n as u32).to_le_bytes();
    let common = [two(8).as_slice(), &[0; 4], &crc.sum().to_le_bytes(), &four(packed.len()), &four(exe.len()), &two(name.len()), &two(0)].concat();
    let local = [b"PK\x03\x04".as_slice(), &[20, 0, 0, 0], &common, name, &packed].concat();
    let list = [b"PK\x01\x02".as_slice(), &[20, 0, 20, 0, 0, 0], &common, &[0; 6], &[0; 4], &four(0), name].concat();
    let zip = [local.as_slice(), &list, b"PK\x05\x06", &[0; 4], &two(1), &two(1), &four(list.len()), &four(local.len()), &two(0)].concat();
    let h = Home::new();
    h.put("tools/llmfit/llmfit-v1.zip", &zip);
    h.put("tools/llmfit/llmfit-v1.zip.done", "");
    for _ in 0..2 { tool(&h.0, "llmfit/llmfit-v1.zip").unwrap(); }
    assert_eq!((std::fs::read(h.0.join("tools/llmfit/llmfit.exe")).unwrap() == exe, std::fs::read_dir(h.0.join("tools/llmfit")).unwrap().count()), (true, 1));
    for n in (0..zip.len()).step_by(3) { let mut b = zip.clone(); b[n] ^= 0xff; let _ = unzip(&b, "llmfit.exe"); let _ = unzip(&zip[..n], "llmfit.exe"); }
    let mut bad = zip.clone();
    bad[70] ^= 1;
    assert!(unzip(&bad, "llmfit.exe").is_none() && unzip(&zip, "other.exe").is_none());
}

#[test]
fn the_engines_settings_name_their_folders() {
    let h = Home::new();
    let is = |k: &str, r: &str| named(&h.0, k, r);
    assert!(!is("music", "vae/model.safetensors") && !is("voice", "turbo/x.pt"), "nothing is set up");
    h.put("config/music.json", r#"{"dit":"acestep-v15-xl-turbo","lm":"acestep-5Hz-lm-0.6B"}"#);
    h.put("config/voice.json", r#"{"dir":"turbo"}"#);
    for r in ["vae/m.safetensors", "Qwen3-Embedding-0.6B/m.safetensors", "acestep-v15-turbo/m.safetensors", "acestep-v15-xl-turbo/m.safetensors", "acestep-5Hz-lm-0.6B/config.json"] { assert!(is("music", r), "{r}"); }
    assert!(!is("music", "acestep-v15-xl/m.safetensors") && !is("music", "acestep-v15-sft/m.safetensors"));
    assert!(is("voice", "turbo\\x.pt") && !is("voice", "multilingual/x.pt"));
    h.put("audio/ace-step/.env", "ACESTEP_CONFIG_PATH=acestep-v15-sft\r\n");
    assert!(is("music", "acestep-v15-sft/m.safetensors"));
}

/// A settings file that can't be read right now (a virus scanner has it) might name the model: then nothing deletes it.
#[test]
fn settings_that_cannot_be_read_protect_every_model() {
    for (kind, file, rel) in [("llm", "chat-model.json", "a.gguf"), ("image", "models.json", "d/a.gguf"), ("music", "music.json", "acestep-v15-sft/m.safetensors"), ("voice", "voice.json", "turbo/x.pt")] {
        let h = Home::new();
        assert!(!named(&h.0, kind, rel), "{kind}: nothing names it");
        std::fs::create_dir_all(h.0.join("config").join(file)).unwrap(); // a folder of that name: reading it is an error
        assert!(named(&h.0, kind, rel), "{kind}: {file} could not be read");
    }
}
/// Manage's label is about the longest talk that runs here. "Use for Chat" has to start it with no longer one.
#[test]
fn a_small_computer_starts_it_as_short_as_its_label_says() {
    let h = Home::new();
    h.model("A.gguf");
    let p = h.0.join("models").join("A.gguf");
    let head = gguf::read(&p).unwrap();
    let at = |ram: u64| Room { card: 0, ram };
    let runs = |ram, ctx| fit::chat(at(ram), &head, 0, fit::Way::usual(ctx)).runs != Runs::No;
    // The computer on which 8,192 words fit and 32,768 don't.
    let ram = (0..4000).map(|i| (5 << 30) + i * (16 << 20)).find(|r| runs(*r, 8_192)).unwrap();
    assert!(!runs(ram, 32_768));
    let best = fit::contexts(at(ram), &head, 0).into_iter().find(|c| c.best).unwrap();
    assert_eq!((shorter(at(ram), &p, 32_768), best.fits.runs != Runs::No), (Some(best.ctx), true));
    assert_eq!((shorter(at(64 << 30), &p, 32_768), shorter(at(5 << 30), &p, 32_768), shorter(at(ram), &p, best.ctx)), (None, None, None), "it runs as it is set, or it never runs");
}
/// A person chooses how much of a talk the model has in view. Nothing changes before that, and "Automatic" puts back what was there.
#[test]
fn a_chosen_length_and_the_way_back() {
    let h = Home::new();
    h.model("A.gguf"); // made for 131,072
    h.model("B.gguf");
    let was = json!({ "gguf": h.at("A.gguf"), "name": "A", "ctx": 32_768, "cpu_moe": 28, "extra_args": "--own 1", "mine": "stays" });
    h.set("chat-model.json", was.clone());
    h.set("code-model.json", json!({ "gguf": h.at("A.gguf"), "name": "A", "ctx": 32_768, "cpu_moe": 28, "extra_args": "--own 1" }));
    let c = card();
    let set = |n| set_length(&h.0, &c, "A.gguf", n);
    let runs = |role| { let m = spec::model(&h.0, &c, role).unwrap(); (m.ctx, m.cpu_moe) };
    set(None).unwrap();
    assert_eq!(h.get("chat-model.json"), was, "automatic already: nothing is written");
    set(Some(65_536)).unwrap();
    // Longer than what the placement was worked out for: llama.cpp places it. Chat and Code stay one engine.
    assert_eq!((runs("chat"), runs("code")), ((65_536, -1), (65_536, -1)));
    assert!(spec::arguments(&c, &spec::model(&h.0, &c, "code").unwrap(), "x", None).windows(2).any(|w| w == ["-c", "65536"]));
    assert_eq!(spec::model(&h.0, &c, "chat").unwrap().same(), spec::model(&h.0, &c, "code").unwrap().same());
    set(Some(16_384)).unwrap();
    assert_eq!(runs("chat"), (16_384, 28), "a shorter one fits as it was");
    assert_eq!(lengths(&h.0, &c).iter().map(|l| (l.role, l.ctx, l.auto)).collect::<Vec<_>>(), [("chat", 16_384, Some(32_768)), ("code", 16_384, Some(32_768))]);
    for (n, says) in [(262_144, "131072 tokens at most"), (512, "in the list"), (8_192, "Code needs at least 16K")] { assert!(set(Some(n)).unwrap_err().contains(says), "{n}"); }
    assert!(set_length(&h.0, &c, "B.gguf", Some(16_384)).unwrap_err().contains("Neither"));
    // Another model starts with the length from before: the choice was for the one that goes.
    use_model(&h.0, &c, &["code"], "B.gguf", None).unwrap();
    let code = h.get("code-model.json");
    assert_eq!((&code["ctx"], code.get(AUTO), code.get(AUTO_MOE)), (&json!(32_768), None, None));
    set(Some(8_192)).unwrap();
    assert_eq!((runs("chat").0, runs("code").0), (8_192, 32_768), "only who uses it");
    // Code takes Chat's model again: with all that it is started with, the choice too.
    set(Some(65_536)).unwrap();
    use_model(&h.0, &c, &["code"], "A.gguf", None).unwrap();
    assert_eq!((runs("code"), h.get("code-model.json")[AUTO].clone()), ((65_536, -1), json!(32_768)));
    set(None).unwrap();
    assert_eq!((h.get("chat-model.json"), runs("code")), (was, (32_768, 28)));
    // Written by hand where it wins over ctx: then it isn't offered.
    h.set("chat-model.json", json!({ "gguf": h.at("A.gguf"), "extra_args": "-b 512 -c 4096" }));
    h.set("code-model.json", json!({}));
    assert!(set(Some(16_384)).unwrap_err().contains("by hand"));
}
