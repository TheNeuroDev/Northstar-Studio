#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::*;
use std::{path::PathBuf, sync::atomic::{AtomicUsize, Ordering::Relaxed}};

struct Dir(PathBuf);
impl Drop for Dir { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
impl Dir {
    fn new() -> Dir { static N: AtomicUsize = AtomicUsize::new(0); let d = std::env::temp_dir().join(format!("ns-setup-{}-{}", std::process::id(), N.fetch_add(1, Relaxed))); std::fs::create_dir_all(d.join("config")).unwrap(); Dir(d) }
    fn write(&self, n: &str, t: &str) { let p = self.0.join(n); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, t).unwrap(); }
    fn text(&self, n: &str) -> String { std::fs::read_to_string(self.0.join(n)).unwrap() }
    fn json(&self, n: &str) -> Value { serde_json::from_str(&self.text(n)).unwrap() }
    /// Carries it out twice: the second time changes nothing.
    fn twice(&self, then: &Value, files: &[&str]) { carry_out(&self.0, then).unwrap(); let a: Vec<String> = files.iter().map(|f| self.text(f)).collect(); carry_out(&self.0, then).unwrap(); assert_eq!(a, files.iter().map(|f| self.text(f)).collect::<Vec<_>>(), "twice is as once"); }
}
fn pic(feature: &str, key: &str, label: &str, recipe: &str, file: &str, steps: Value, cfg: Value) -> Value { json!({ "do": "picture", "feature": feature, "key": key, "label": label, "recipe": recipe, "models": { "diffusion_model": format!("diffusion_models/{file}"), "vae": "vae/ae.safetensors" }, "steps": steps, "cfg": cfg, "video": null }) }
const M: &str = "config/models.json";

/// What Add-ImageProfile writes (tests\picker_test.ps1), and the guidance.
#[test]
fn setup_a_picture_model() {
    let d = Dir::new();
    d.write(M, r#"{ "_comment": "mine", "preload": {"vae":"x"}, "profiles": { "mine": { "label": "Mine", "recipe": "sdxl-checkpoint", "models": { "model": "checkpoints/a.safetensors" }, "own": 1.50 } }, "ui": { "picker": ["mine", "Mine", "my note"], "defaultModel": "mine" } }"#);
    let z = pic("image", "z-image-q4-k-m", "Z-Image Q4_K_M", "z-image", "z.gguf", json!([10, 50, 20]), json!(4));
    d.twice(&z, &[M]);
    let want = json!({ "_comment": "mine", "preload": {"vae":"x"},
        "profiles": { "mine": { "label": "Mine", "recipe": "sdxl-checkpoint", "models": { "model": "checkpoints/a.safetensors" }, "own": 0 }, "z-image-q4-k-m": { "label": "Z-Image Q4_K_M", "recipe": "z-image", "models": { "diffusion_model": "diffusion_models/z.gguf", "vae": "vae/ae.safetensors" }, "cfg": 4 } },
        "ui": { "picker": [["mine", "Mine", "my note"], ["z-image-q4-k-m", "Z-Image Q4_K_M", ""]], "defaultModel": "mine", "sampler": { "z-image-q4-k-m": { "guidance": { "txt_cfg": 4 } } }, "steps": { "z-image-q4-k-m": [10, 50, 20, ""] } } });
    assert_eq!(d.json(M).to_string(), want.to_string().replace("\"own\":0", "\"own\":1.50"), "the order of the fields and every digit too");
    // The same name for another model: a key of its own. The other one keeps its settings.
    d.twice(&pic("image", "z-image-q4-k-m", "Z-Image Q4_K_M", "z-image", "other.gguf", json!([10, 50, 20]), json!(4)), &[M]);
    let j = d.json(M);
    assert!(j["profiles"]["z-image-q4-k-m-2"]["models"]["diffusion_model"] == "diffusion_models/other.gguf" && j["profiles"]["z-image-q4-k-m"]["models"]["diffusion_model"] == "diffusion_models/z.gguf" && j["ui"]["picker"].as_array().unwrap().len() == 3);
    // What the person set for it stays when the same model is picked again.
    let mut j = d.json(M); j["ui"]["sampler"]["z-image-q4-k-m"] = json!({ "guidance": { "txt_cfg": 6 } }); d.write(M, &j.to_string());
    carry_out(&d.0, &z).unwrap();
    assert_eq!(d.json(M)["ui"]["sampler"]["z-image-q4-k-m"]["guidance"]["txt_cfg"], 6);
}
#[test]
fn setup_the_first_model() {
    let d = Dir::new();
    d.twice(&pic("image", "first", "First", "z-image-turbo", "c.gguf", json!([4, 20, 9]), json!(1)), &[M]);
    assert_eq!(d.json(M), json!({ "profiles": { "first": { "label": "First", "recipe": "z-image-turbo", "models": { "diffusion_model": "diffusion_models/c.gguf", "vae": "vae/ae.safetensors" }, "cfg": 1 } }, "ui": { "steps": { "first": [4, 20, 9, ""] } } }));
}
#[test]
fn setup_edit_and_upscale() {
    let d = Dir::new();
    d.write(M, r#"{ "profiles": { "img": { "label": "Img" } }, "ui": { "picker": [["img", "Img", ""], ["b", "B", ""]] } }"#);
    d.twice(&pic("edit", "flux-1-kontext-q4-k-m", "FLUX.1 Kontext Q4_K_M", "flux1-kontext", "k.gguf", json!([10, 40, 24]), json!(1)), &[M]);
    d.twice(&json!({ "do": "upscale", "label": "RealESRGAN_x4", "name": "ai-forever--Real-ESRGAN--RealESRGAN_x4" }), &[M]);
    let j = d.json(M);
    assert!(j["profiles"]["flux-1-kontext-q4-k-m"]["feature"] == "edit" && j["ui"]["editProfile"] == "flux-1-kontext-q4-k-m" && j["ui"]["steps"]["flux-1-kontext-q4-k-m"] == json!([10, 40, 24, ""]) && j["ui"]["picker"].as_array().unwrap().len() == 2 && j["ui"]["upscaler"] == "ai-forever--Real-ESRGAN--RealESRGAN_x4", "{j:#}");
    // One file for Image and for Edit: two profiles.
    carry_out(&d.0, &pic("image", "klein", "Klein", "flux2-klein-4b", "kl.gguf", json!([2, 12, 4]), json!(1))).unwrap();
    carry_out(&d.0, &pic("edit", "klein", "Klein", "flux2-klein-4b", "kl.gguf", json!([2, 12, 4]), json!(1))).unwrap();
    let j = d.json(M);
    assert!(j["profiles"]["klein"].get("feature").is_none() && j["profiles"]["klein-2"]["feature"] == "edit" && j["ui"]["editProfile"] == "klein-2");
}
#[test]
fn setup_a_video_model_takes_the_place_of_the_old() {
    let d = Dir::new();
    d.write(M, r#"{ "profiles": { "mine": {}, "video": { "label": "Old", "recipe": "wan22-ti2v-5b", "models": {}, "cfg": 5, "mine": 1 } }, "ui": { "picker": ["mine", "Mine", ""], "sampler": { "video": { "guidance": { "txt_cfg": 5 } } } } }"#);
    let mut v = pic("video", "video", "Wan 2.2 I2V", "wan22-i2v", "w.gguf", json!([]), json!(3.5));
    v["video"] = json!({ "fps": 16, "inputs": "image", "res": ["480"] });
    d.twice(&v, &[M]);
    let j = d.json(M);
    assert_eq!(j["profiles"]["video"], json!({ "label": "Wan 2.2 I2V", "recipe": "wan22-i2v", "models": v["models"], "feature": "video", "video": v["video"], "cfg": 3.5 }));
    assert!(j["ui"]["sampler"]["video"]["guidance"]["txt_cfg"] == 3.5 && j["ui"]["picker"] == json!(["mine", "Mine", ""]) && j["profiles"].as_object().unwrap().len() == 2);
}
#[test]
fn setup_music() {
    let d = Dir::new();
    let (e, c) = ("audio/ace-step/.env", "config/music.json");
    d.write(e, "# mine\r\nACESTEP_LM_BACKEND=vllm\r\nACESTEP_CONFIG_PATH=old-one\r\nPORT=8001\r\n ACESTEP_CONFIG_PATH = twice\r\n");
    let m = |dit: &str, lm: &str, offload: bool| json!({ "do": "sound", "feature": "music", "label": "ACE-Step 1.5 Turbo", "dit": dit, "lm": lm, "offload": offload });
    d.twice(&m("acestep-v15-turbo", "acestep-5Hz-lm-0.6B", false), &[e, c]);
    assert_eq!(d.text(e), "# mine\r\nACESTEP_LM_BACKEND=vllm\r\nACESTEP_CONFIG_PATH=acestep-v15-turbo\r\nPORT=8001\r\nACESTEP_LM_MODEL_PATH=acestep-5Hz-lm-0.6B\r\nACESTEP_INIT_LLM=true\r\n");
    assert_eq!(d.json(c), json!({ "label": "ACE-Step 1.5 Turbo", "dit": "acestep-v15-turbo", "lm": "acestep-5Hz-lm-0.6B" }));
    // A small card: its parts take turns. Later a model that doesn't need that.
    d.twice(&m("acestep-v15-turbo", "", true), &[e, c]);
    assert!(d.text(e).ends_with("ACESTEP_LM_MODEL_PATH=\r\nACESTEP_INIT_LLM=false\r\nACESTEP_OFFLOAD_TO_CPU=true\r\nACESTEP_OFFLOAD_DIT_TO_CPU=true\r\n") && d.json(c)["offload"] == true);
    d.twice(&m("acestep-v15-sft", "", false), &[c]);
    assert!(d.text(e).contains("ACESTEP_OFFLOAD_TO_CPU=false\r\n") && d.json(c).get("offload").is_none() && d.text(e).starts_with("# mine\r\n"));
    let fresh = Dir::new();
    fresh.twice(&m("acestep-v15-turbo", "", false), &[e, c]);
    assert_eq!(fresh.text(e), "ACESTEP_CONFIG_PATH=acestep-v15-turbo\r\nACESTEP_LM_MODEL_PATH=\r\nACESTEP_INIT_LLM=false\r\n");
    for bad in ["a\nB=1", "..", "a/b", "", "a b"] { assert!(carry_out(&d.0, &m(bad, "", false)).is_err(), "{bad:?}"); }
}
#[test]
fn setup_voice() {
    let d = Dir::new();
    d.write("config/voice.json", r#"{ "mine": 1 }"#);
    d.twice(&json!({ "do": "sound", "feature": "voice", "label": "Chatterbox Multilingual", "variant": "chatterbox-multilingual", "class": "multilingual", "language": "fr" }), &["config/voice.json"]);
    assert_eq!(d.json("config/voice.json"), json!({ "mine": 1, "label": "Chatterbox Multilingual", "variant": "chatterbox-multilingual", "class": "multilingual", "dir": "chatterbox-multilingual", "language": "fr" }));
}
#[test]
fn setup_leaves_what_it_cannot_read() {
    let d = Dir::new();
    d.write(M, "{ broken");
    let p = pic("image", "x", "X", "chroma", "x.gguf", json!([1, 2, 3]), json!(3));
    assert!(carry_out(&d.0, &p).unwrap_err().contains("is not valid JSON") && d.text(M) == "{ broken");
    std::fs::remove_file(d.0.join(M)).unwrap();
    for (k, v) in [("models", json!({ "vae": "../../x" })), ("models", json!({})), ("models", json!([])), ("label", json!("")), ("label", json!(5)), ("recipe", Value::Null), ("key", json!("a\nb"))] { let mut q = p.clone(); q[k] = v; assert!(carry_out(&d.0, &q).is_err(), "{k}"); }
    for odd in [json!(null), json!({}), json!({ "do": "fly" }), json!({ "do": "upscale" })] { assert!(carry_out(&d.0, &odd).is_err()); }
    assert!(!d.0.join(M).exists());
}
