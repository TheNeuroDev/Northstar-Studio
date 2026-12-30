//! The finders on canned answers: the same made-up sites as in tests\picker_test.ps1 and picker_audio_test.ps1.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::*;
use std::sync::atomic::AtomicUsize;

const G: f64 = super::GB;
fn gb(n: f64) -> u64 { (n * G) as u64 }
fn oid(t: &str) -> String { format!("{:0<64}", t.bytes().map(|b| format!("{b:02x}")).collect::<String>().chars().take(64).collect::<String>()) }

/// The rule until now: everything added up, against the card.
fn added(room: Room, need: u64) -> Fits { let r = need as f64 / room.card.max(1) as f64; Fits { runs: if r <= 0.95 { Runs::Well } else if r <= 1.25 { Runs::Slowly } else { Runs::No }, card: need, ram: 0, why: "old".into() } }
const OLD: Judge = Judge { picture: |r, s, w| added(r, s.text + s.main + s.vae + w), together: |r, a, w| added(r, a + w) };
/// They take turns, and all of it waits in the memory: what fit.rs works out for real is tested there.
const TURNS: Judge = Judge { picture: |r, s, w| { let f = added(r, s.main.max(s.text).max(s.vae) + w); if s.all + (4 << 30) > r.ram { Fits { runs: Runs::No, ..f } } else { f } }, together: |r, a, w| added(r, a + w) };
fn card(n: f64) -> Room { Room { card: gb(n), ram: gb(64.0) } }

#[derive(Default)]
struct Made { repos: HashMap<String, (Value, Value)>, tags: HashMap<String, Vec<(String, u64)>>, makers: HashMap<String, Vec<String>>, asked: Mutex<Vec<String>>, now: AtomicUsize, most: AtomicUsize, /// Repos that never answer.
    slow: Vec<String>, down: Vec<&'static str>, no: Vec<&'static str> }
impl Made {
    fn repo(&mut self, id: &str, info: Value, files: &[(&str, f64)]) -> &mut Self {
        let mut i = json!({ "id": id, "sha": format!("rev-{}", id.len()) });
        for (k, v) in info.as_object().unwrap() { i[k] = v.clone(); }
        self.repos.insert(id.into(), (i, files.iter().map(|(p, n)| if *n == 0.0 { json!({ "type": "file", "path": p, "size": 900 }) } else { json!({ "type": "file", "path": p, "size": 130, "lfs": { "oid": oid(p), "size": gb(*n) } }) }).collect()));
        self
    }
    fn times(&self, what: &str) -> usize { self.asked.lock().unwrap().iter().filter(|a| a.contains(what)).count() }
    fn get(self: &Arc<Self>) -> Get {
        let m = self.clone();
        Arc::new(move |url| { let m = m.clone(); Box::pin(async move {
            m.asked.lock().unwrap().push(url.clone());
            m.most.fetch_max(m.now.fetch_add(1, Relaxed) + 1, Relaxed);
            tokio::time::sleep(Duration::from_millis(5)).await;
            if m.slow.iter().any(|s| url.contains(s.as_str())) { tokio::time::sleep(Duration::from_secs(9999)).await; }
            m.now.fetch_sub(1, Relaxed);
            m.say(&url)
        }) })
    }
    fn say(&self, url: &str) -> Result<Value, Fail> {
        let host = url.split('/').nth(2).unwrap();
        if self.down.contains(&host) { return Err(Fail::passing(format!("{host} can't be reached."))); }
        if self.no.contains(&host) { return Err(Fail::new("login", format!("{host} says no."))); }
        let gone = || Fail::new("gone", "not there");
        if let Some(q) = url.strip_prefix("https://huggingface.co/api/models?") {
            if q.starts_with("author=") { return Ok(self.makers.get(&field(q, "author")).into_iter().flatten().map(|id| json!({ "id": id, "downloads": 5 })).collect()); }
            return Ok(self.tags.get(&field(q, "filter")).into_iter().flatten().map(|(id, n)| json!({ "id": id, "downloads": n })).collect());
        }
        if let Some(r) = url.strip_prefix("https://huggingface.co/api/models/") {
            let (r, tree) = r.split_once("/tree/").map_or((r, None), |(a, b)| (a, Some(b)));
            let (i, t) = self.repos.get(&r.replace("ACE-Step/", "ACE-Music/")).ok_or_else(gone)?; // that maker changed its name
            return Ok(match tree { Some(b) => { assert_eq!(b, format!("{}?recursive=true", i["sha"].as_str().unwrap())); t.clone() } None => i.clone() });
        }
        let r = url.strip_prefix("https://modelscope.cn/api/v1/models/").expect("only the two sites are asked");
        let (r, files) = r.split_once("/repo/files").map_or((r, false), |(a, _)| (a, true));
        let (_, t) = self.repos.get(r).ok_or_else(gone)?;
        if files { return Ok(json!({ "Data": { "Files": t.as_array().unwrap().iter().map(|f| json!({ "Type": "blob", "Path": f["path"], "Size": f.pointer("/lfs/size").unwrap_or(&f["size"]), "Sha256": f.pointer("/lfs/oid").cloned().unwrap_or_default() })).collect::<Vec<_>>() } })); }
        Ok(json!({ "Data": { "License": "mit", "Downloads": 7, "LastUpdatedTime": 1_780_000_000, "CreatedTime": 1_700_000_000 } }))
    }
}
struct Dir(PathBuf);
impl Drop for Dir { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn dir() -> Dir { static N: AtomicUsize = AtomicUsize::new(0); let d = std::env::temp_dir().join(format!("ns-find-{}-{}", std::process::id(), N.fetch_add(1, Relaxed))); std::fs::create_dir_all(d.join("config")).unwrap(); Dir(d) }

const SDXL: &str = "stabilityai/stable-diffusion-xl-base-1.0";
/// As in picker_test.ps1.
fn studio() -> Made {
    let mut m = Made::default();
    let used = |n: u64| json!({ "downloads": n, "cardData": { "license": "apache-2.0" }, "createdAt": "2025-01-01T00:00:00Z" });
    let today = crate::platform::local(crate::data::now());
    m.repo("leejet/Z-Image-Turbo-GGUF", json!({ "sha": "abc123", "downloads": 50000, "cardData": { "license": "apache-2.0" }, "createdAt": "2025-01-01T00:00:00Z", "gated": false }), &[("z_image_turbo-Q8_0.gguf", 7.0), ("z_image_turbo-Q4_K_M.gguf", 4.0), ("big-00001-of-00002.gguf", 9.0), ("README.md", 0.0), ("z_image_offset_example-lora_1.0.gguf", 0.05)])
        .repo("someone/Z-Image-Turbo-Finetune-GGUF", json!({ "sha": "def456", "downloads": 500, "cardData": { "license": "flux-1-dev-non-commercial-license" }, "createdAt": format!("{}-{:02}-{:02}T00:00:00Z", today.year, today.month, today.day), "gated": "manual" }), &[("ft-Q5_K_M.gguf", 5.0)])
        .repo("nobody/rarely-used", json!({ "downloads": 3 }), &[("r-Q4_K_M.gguf", 4.0)])
        .repo("unsloth/Qwen3-4B-Instruct-2507-GGUF", json!({}), &[("Qwen3-4B-Instruct-2507-Q8_0.gguf", 4.3), ("Qwen3-4B-Instruct-2507-Q4_K_M.gguf", 2.5), ("Qwen3-4B-Instruct-2507-Q2_K.gguf", 1.6)])
        .repo("Comfy-Org/z_image_turbo", json!({ "gated": false }), &[("split_files/vae/ae.safetensors", 0.33)])
        .repo("QuantStack/FLUX.1-Kontext-dev-GGUF", json!({ "downloads": 90000, "cardData": { "license": "other", "license_name": "flux-1-dev-non-commercial-license" } }), &[("flux1-kontext-dev-Q4_K_M.gguf", 6.9), ("flux1-kontext-dev-Q8_0.gguf", 12.7)])
        .repo("comfyanonymous/flux_text_encoders", json!({}), &[("clip_l.safetensors", 0.25), ("t5xxl_fp16.safetensors", 9.8), ("t5xxl_fp8_e4m3fn.safetensors", 4.9)])
        .repo("ai-forever/Real-ESRGAN", used(20000), &[("RealESRGAN_x2.pth", 0.06), ("RealESRGAN_x4.pth", 0.06), ("README.md", 0.0)])
        .repo("QuantStack/Wan2.2-TI2V-5B-GGUF", used(9000), &[("Wan2.2-TI2V-5B-Q8_0.gguf", 5.4), ("Wan2.2-TI2V-5B-Q4_K_M.gguf", 3.43), ("VAE/Wan2.2_VAE.safetensors", 1.4)])
        .repo("city96/umt5-xxl-encoder-gguf", json!({}), &[("umt5-xxl-encoder-Q8_0.gguf", 6.04), ("umt5-xxl-encoder-Q6_K.gguf", 4.67), ("umt5-xxl-encoder-Q4_K_M.gguf", 3.66), ("umt5-xxl-encoder-F16.gguf", 11.4)])
        .repo("Comfy-Org/Wan_2.2_ComfyUI_Repackaged", json!({}), &[("split_files/vae/wan2.2_vae.safetensors", 1.41)])
        .repo("Comfy-Org/Wan_2.1_ComfyUI_repackaged", used(9000), &[("split_files/vae/wan_2.1_vae.safetensors", 0.25), ("split_files/diffusion_models/wan2.1_t2v_1.3B_fp16.safetensors", 2.84), ("split_files/diffusion_models/wan2.1_t2v_14B_fp16.safetensors", 28.6)])
        .repo("QuantStack/Wan2.2-T2V-A14B-GGUF", used(9000), &[("LowNoise/Wan2.2-T2V-A14B-LowNoise-Q4_K_M.gguf", 9.65), ("HighNoise/Wan2.2-T2V-A14B-HighNoise-Q4_K_M.gguf", 9.65), ("LowNoise/Wan2.2-T2V-A14B-LowNoise-Q8_0.gguf", 15.4)])
        .repo(SDXL, used(900_000), &[("sd_xl_base_1.0.safetensors", 6.9), ("sd_xl_refiner.safetensors", 6.0), ("unet/diffusion_pytorch_model.safetensors", 5.0), ("openvino_model.safetensors", 5.0)]);
    m.tags.insert("base_model:quantized:Tongyi-MAI/Z-Image-Turbo".into(), vec![("someone/Z-Image-Turbo-Finetune-GGUF".into(), 500), ("nobody/rarely-used".into(), 3)]);
    m
}
fn finder(d: &Dir, m: &Arc<Made>, room: Room, judge: Judge) -> Finder { Finder::with(&d.0, m.get(), room, judge) }
async fn picks(f: &Finder, feature: &str) -> Vec<Value> { let (c, v) = f.answer("/gw/picker", &format!("feature={feature}")).await; assert_eq!(c, 200, "{v}"); v["picks"].as_array().unwrap().clone() }
fn by<'a>(l: &'a [Value], k: &str, v: &str) -> &'a Value { l.iter().find(|p| p[k] == v).unwrap_or_else(|| panic!("no {k} {v} in {l:#?}")) }
fn part(p: &Value, slot: &str) -> String { p["parts"].as_array().unwrap().iter().find(|x| x["slot"] == slot).map(|x| x["file"].as_str().unwrap().to_string()).unwrap_or_default() }

#[tokio::test]
async fn find_pictures_as_until_now() {
    let (d, m) = (dir(), Arc::new(studio()));
    let f = finder(&d, &m, card(12.0), OLD).free(|_| Some(gb(300.0)));
    let l = picks(&f, "image").await;
    let z: Vec<Value> = l.iter().filter(|p| p["family"] == "z-image-turbo").cloned().collect();
    assert_eq!(z.len(), 3, "every file the engine can load, from both repos, no split parts and no LoRA: {z:#?}");
    assert!(!l.iter().any(|p| p["repo"] == "nobody/rarely-used"), "a little-used upload is left out");
    let (q8, q4, ft) = (by(&z, "file", "z_image_turbo-Q8_0.gguf"), by(&z, "file", "z_image_turbo-Q4_K_M.gguf"), by(&z, "file", "ft-Q5_K_M.gguf"));
    assert!(q8["fit"] == "fits" && part(q8, "llm").contains("Q4_K_M") && q8["need_gb"].as_f64().unwrap() <= 11.4, "{q8:#}");
    assert!(part(q4, "llm").contains("Q8_0") && part(q4, "vae") == "split_files/vae/ae.safetensors" && q4["gated"] == false);
    assert!(q8["quant"] == "Q8_0" && q8["recipe"] == "z-image-turbo" && q8["official"] == true && q8["slot"] == "diffusion_model" && q8["open"] == false && q8["id"] == "z-image-turbo|leejet/Z-Image-Turbo-GGUF|z_image_turbo-Q8_0.gguf");
    assert!(ft["nc"] == true && ft["gated"] == true && ft["new"] == true && ft["official"] == false && ft["uploader"] == "someone" && ft["open"].is_null(), "{ft:#}");
    // SDXL: "not" leaves the refiner and other builds out.
    assert_eq!(l.iter().filter(|p| p["family"] == "sdxl").map(|p| p["file"].as_str().unwrap()).collect::<Vec<_>>(), ["sd_xl_base_1.0.safetensors"]);
    let o = f.order(q8["id"].as_str().unwrap(), &json!({})).await.unwrap();
    assert_eq!((o.name.as_str(), o.feature.as_str(), o.parts.len()), ("Z-Image Turbo Q8_0", "image", 3));
    assert_eq!((o.parts[0].url.as_str(), o.parts[0].rel.as_str(), o.parts[0].kind.as_str()), ("https://huggingface.co/leejet/Z-Image-Turbo-GGUF/resolve/abc123/z_image_turbo-Q8_0.gguf", "diffusion_models/leejet--Z-Image-Turbo-GGUF--z_image_turbo-Q8_0.gguf", "image"));
    assert!(o.parts.iter().all(|p| p.sha.len() == 64 && p.bytes.is_some()), "every part carries its size and checksum");
    assert_eq!(o.then, json!({ "do": "picture", "feature": "image", "key": "z-image-turbo-q8-0", "label": "Z-Image Turbo Q8_0", "recipe": "z-image-turbo", "models": { "diffusion_model": o.parts[0].rel, "llm": o.parts[1].rel, "vae": o.parts[2].rel }, "steps": [4, 20, 9], "cfg": 1, "video": null }));
    assert!(m.most.load(Relaxed) <= 6 && m.most.load(Relaxed) > 2, "side by side, but not too many: {}", m.most.load(Relaxed));
    let (_, v) = f.answer("/gw/picker", "feature=image").await;
    let fz = by(v["families"].as_array().unwrap(), "id", "flux2-klein-4b");
    assert!(fz["ok"] == false && !fz["why"].as_str().unwrap().is_empty() && v["cached"] == true && v["source"] == "huggingface" && v["vram_gb"] == 12.0 && v["open_first"] == false);

    let small = finder(&d, &m, card(4.0), OLD);
    let l = picks(&small, "image").await;
    assert!(l.iter().all(|p| p["fit"] != "fits") && l.iter().any(|p| p["fit"] == "big"));
    let full = finder(&d, &m, card(12.0), OLD).free(|_| Some(gb(6.0)));
    assert_eq!(by(&picks(&full, "image").await, "file", "z_image_turbo-Q8_0.gguf")["disk_ok"], false);
}
#[tokio::test]
async fn find_a_vae_behind_a_login() {
    let (d, mut m) = (dir(), studio());
    m.repos.remove("Comfy-Org/z_image_turbo");
    m.repo("black-forest-labs/FLUX.1-schnell", json!({ "gated": "auto" }), &[("ae.safetensors", 0.33)]);
    m.repos.get_mut("black-forest-labs/FLUX.1-schnell").unwrap().1[0]["lfs"]["oid"] = "****".into();
    let f = finder(&d, &Arc::new(m), card(12.0), OLD);
    let l = picks(&f, "image").await;
    let p = by(&l, "repo", "leejet/Z-Image-Turbo-GGUF");
    assert_eq!(p["gated"], true);
    assert_eq!(f.order(p["id"].as_str().unwrap(), &json!({})).await.unwrap().parts[2].sha, "", "stars are no checksum");
}
#[tokio::test]
async fn find_edit_upscale_and_video() {
    let (d, mut m) = (dir(), studio());
    m.repo("unsloth/Qwen-Image-Edit-2511-GGUF", json!({}), &[("qwen-image-edit-2511-Q4_K_M.gguf", 13.0), ("Qwen2.5-VL-7B-Instruct-mmproj.gguf", 1.0)])
        .repo("mradermacher/Qwen2.5-VL-7B-Instruct-GGUF", json!({}), &[("Qwen2.5-VL-7B-Instruct.Q4_K_M.gguf", 4.7), ("Qwen2.5-VL-7B-Instruct.mmproj-f16.gguf", 1.3)])
        .repo("Comfy-Org/Qwen-Image_ComfyUI", json!({}), &[("split_files/vae/qwen_image_vae.safetensors", 0.25)]);
    let m = Arc::new(m);
    let l = picks(&finder(&d, &m, card(24.0), OLD), "edit").await;
    let (k4, k8) = (by(&l, "file", "flux1-kontext-dev-Q4_K_M.gguf"), by(&l, "file", "flux1-kontext-dev-Q8_0.gguf"));
    assert_eq!(k4["parts"].as_array().unwrap().iter().map(|p| p["slot"].as_str().unwrap()).collect::<Vec<_>>(), ["clip_l", "t5xxl", "vae"]);
    assert!(part(k4, "t5xxl") == "t5xxl_fp16.safetensors" && part(k8, "t5xxl") == "t5xxl_fp8_e4m3fn.safetensors" && k4["nc"] == true && k4["license"].as_str().unwrap().contains("non-commercial"));
    assert!(l.iter().all(|p| p["feature"] == "edit"));
    // Until now "qwen" in a name made it a text encoder, so this model was never offered.
    assert_eq!(l.iter().filter(|p| p["family"] == "qwen-image-edit-2511").map(|p| p["file"].as_str().unwrap()).collect::<Vec<_>>(), ["qwen-image-edit-2511-Q4_K_M.gguf"]);

    let f = finder(&d, &m, card(8.0), OLD);
    let l = picks(&f, "upscale").await;
    assert!(l.len() == 1 && l[0]["file"] == "RealESRGAN_x4.pth" && l[0]["label"] == "RealESRGAN_x4" && l[0]["fit"] == "fits" && l[0]["folder"] == "upscale_models" && l[0]["parts"] == json!([]), "{l:#?}");
    let o = f.order(l[0]["id"].as_str().unwrap(), &json!({})).await.unwrap();
    assert_eq!((o.feature.as_str(), o.then), ("upscale", json!({ "do": "upscale", "label": "RealESRGAN_x4", "name": "ai-forever--Real-ESRGAN--RealESRGAN_x4" })));

    let f = finder(&d, &m, card(16.0), OLD);
    let l = picks(&f, "video").await;
    let ti: Vec<&Value> = l.iter().filter(|p| p["family"] == "wan22-ti2v-5b").collect();
    let t4 = ti.iter().find(|p| p["quant"] == "Q4_K_M").unwrap();
    assert!(ti.len() == 2 && t4["fit"] == "fits" && part(t4, "t5xxl") == "umt5-xxl-encoder-Q8_0.gguf" && part(t4, "vae") == "split_files/vae/wan2.2_vae.safetensors" && t4["video"]["fps"] == 24 && t4["video"]["inputs"] == "both");
    let s: Vec<&Value> = l.iter().filter(|p| p["family"] == "wan21-t2v-1-3b").collect();
    assert!(s.len() == 1 && s[0]["file"].as_str().unwrap().contains("1.3B_fp16") && part(s[0], "vae").contains("wan_2.1_vae") && s[0]["video"]["inputs"] == "text");
    let a: Vec<&Value> = l.iter().filter(|p| p["family"] == "wan22-t2v-a14b").collect();
    assert!(a.len() == 1 && a[0]["quant"] == "Q4_K_M" && part(a[0], "high_noise_diffusion_model") == "HighNoise/Wan2.2-T2V-A14B-HighNoise-Q4_K_M.gguf");
    assert!(a[0]["bytes"].as_u64().unwrap() > gb(22.0) && a[0]["need_gb"].as_f64().unwrap() < 19.5 && a[0]["fit"] == "tight", "both halves are fetched, one is on the card: {}", a[0]);
    let o = f.order(t4["id"].as_str().unwrap(), &json!({})).await.unwrap();
    assert!(o.then["key"] == "video" && o.then["cfg"] == 5 && o.then["steps"] == json!([]) && o.then["video"]["fps"] == 24);
}
/// The owner's laptop, 6 GB: 402 picture models found, none suggested (review finding 386).
#[tokio::test]
async fn find_something_for_a_small_card() {
    let (d, mut m) = (dir(), studio());
    m.repo("city96/t5-v1_1-xxl-encoder-gguf", json!({}), &[("t5-v1_1-xxl-encoder-Q4_K_M.gguf", 2.9), ("t5-v1_1-xxl-encoder-Q8_0.gguf", 5.1), ("t5-v1_1-xxl-encoder-Q3_K_S.gguf", 2.1)])
        .repo("QuantStack/FLUX.1-Kontext-dev-GGUF", json!({}), &[("flux1-kontext-dev-Q8_0.gguf", 12.7), ("flux1-kontext-dev-Q2_K.gguf", 3.7)])
        .repo("QuantStack/Wan2.2-TI2V-5B-GGUF", json!({}), &[("Wan2.2-TI2V-5B-Q8_0.gguf", 5.4), ("Wan2.2-TI2V-5B-Q2_K.gguf", 1.8)]);
    let m = Arc::new(m);
    let old = finder(&d, &m, card(6.0), OLD);
    let new = finder(&d, &m, card(6.0), TURNS);
    for feature in ["image", "edit", "video"] {
        assert!(!picks(&old, feature).await.iter().any(|p| p["fit"] == "fits"), "{feature}: the fault, everything added up");
        let l = picks(&new, feature).await;
        assert!(l.iter().any(|p| p["runs"] == "well" && p["fit"] == "fits") || (feature == "video" && l.iter().any(|p| p["runs"] == "slowly" && p["fit"] == "tight")), "{feature}: something is suggested");
    }
    let l = picks(&new, "image").await;
    let p = by(&l, "file", "z_image_turbo-Q4_K_M.gguf");
    assert!(p["runs"] == "well" && part(p, "llm").contains("Q4_K_M") && p["need_gb"] == 5.5, "a small card gets the small text encoder: {p:#}");
    assert!(by(&l, "file", "z_image_turbo-Q8_0.gguf")["runs"] != "well");
    assert_eq!(part(by(&picks(&new, "edit").await, "file", "flux1-kontext-dev-Q2_K.gguf"), "t5xxl"), "t5-v1_1-xxl-encoder-Q4_K_M.gguf");
    // The owner's desktop, 12 GB, keeps the good one.
    assert!(part(by(&picks(&finder(&d, &m, card(12.0), TURNS), "image").await, "file", "z_image_turbo-Q8_0.gguf"), "llm").contains("Q8_0"));
}
#[tokio::test]
async fn find_use_my_own() {
    let (d, m) = (dir(), Arc::new(studio()));
    let f = finder(&d, &m, card(12.0), OLD);
    let (c, v) = f.answer("/gw/picker", "feature=image&family=z-image-turbo&repo=https%3A%2F%2Fhuggingface.co%2Fnobody%2Frarely-used%2Ftree%2Fmain").await;
    assert!(c == 200 && v["picks"].as_array().unwrap().len() == 1 && v["picks"][0]["repo"] == "nobody/rarely-used" && v["picks"][0]["open"].is_null() && m.times("filter=") == 0, "{v:#}");
    assert!(f.order("z-image-turbo|nobody/rarely-used|r-Q4_K_M.gguf", &json!({})).await.is_ok());
    for (q, c) in [("feature=image&family=z-image-turbo&repo=..%2F..", 400), ("feature=image&family=z-image-turbo&repo=a%2Fb%2Fc", 400), ("feature=image&repo=a%2Fb", 400), ("feature=image&family=nope&repo=a%2Fb", 400), ("feature=nope", 400), ("feature=", 400), ("", 400), ("feature=image&family=z-image-turbo&repo=https%3A%2F%2F127.0.0.1%2Fx", 400)] { let r = f.answer("/gw/picker", q).await; assert_eq!(r.0, c, "{q}: {}", r.1); }
}
#[tokio::test]
async fn find_once_for_two_and_forget_after_a_day() {
    let (d, m) = (dir(), Arc::new(studio()));
    let f = finder(&d, &m, card(12.0), OLD);
    let (a, b) = tokio::join!(f.answer("/gw/picker", "feature=image&refresh=1"), f.answer("/gw/picker", "feature=image&refresh=1"));
    assert!(a.0 == 200 && b.0 == 200 && m.times("/api/models/leejet/Z-Image-Turbo-GGUF/tree/") == 1, "two asks at once search once");
    let id = "z-image-turbo|leejet/Z-Image-Turbo-GGUF|z_image_turbo-Q8_0.gguf";
    picks(&f, "video").await;
    assert!(f.order(id, &json!({})).await.is_ok(), "another feature's search leaves this one's picks");
    f.older(DAY + Duration::from_secs(1));
    assert_eq!(f.order(id, &json!({})).await.unwrap_err(), (404, "That pick is out of date. Search again.".into()));
    assert_eq!(f.order("made up", &json!({})).await.unwrap_err().0, 404);
    picks(&f, "image").await;
    assert_eq!(m.times("/api/models/leejet/Z-Image-Turbo-GGUF/tree/"), 2);
}
#[tokio::test]
async fn find_when_a_site_is_down() {
    let ask = |down: &[&'static str], no: &[&'static str]| { let mut m = studio(); m.down = down.to_vec(); m.no = no.to_vec(); let d = dir(); async move { let f = finder(&d, &Arc::new(m), card(12.0), OLD); let v = f.answer("/gw/picker", "feature=image").await.1; let o = f.order("z-image-turbo|leejet/Z-Image-Turbo-GGUF|z_image_turbo-Q8_0.gguf", &json!({})).await; (v, o) } };
    let (v, o) = ask(&["huggingface.co"], &[]).await;
    let o = o.unwrap();
    assert!(v["source"] == "modelscope" && v["picks"][0]["link"] == "https://modelscope.cn/models/leejet/Z-Image-Turbo-GGUF" && o.parts[0].url == "https://modelscope.cn/models/leejet/Z-Image-Turbo-GGUF/resolve/master/z_image_turbo-Q8_0.gguf" && o.parts[0].sha.len() == 64, "{o:?}");
    let (v, _) = ask(&["huggingface.co", "modelscope.cn"], &[]).await;
    assert!(v["source"] == "none" && v["error"].as_str().unwrap().contains("internet connection") && v["picks"] == json!([]) && by(v["families"].as_array().unwrap(), "id", "sdxl")["ok"] == false);
    let (v, _) = ask(&["modelscope.cn"], &["huggingface.co"]).await;
    assert!(v["error"].as_str().unwrap().contains("says no") && !v["error"].as_str().unwrap().contains("internet connection"), "{}", v["error"]);
}
#[tokio::test]
async fn find_what_is_there_when_one_never_answers() {
    let mut m = studio();
    m.slow = vec!["FLUX.2-klein".into(), "Chroma".into()];
    let (d, m) = (dir(), Arc::new(m));
    let f = Finder { within: Duration::from_millis(1200), ..finder(&d, &m, card(12.0), OLD) };
    let begun = Instant::now();
    let (_, v) = f.answer("/gw/picker", "feature=image").await;
    assert!(begun.elapsed() <= Duration::from_secs(3), "{:?}", begun.elapsed());
    assert!(v["picks"].as_array().unwrap().iter().any(|p| p["family"] == "z-image-turbo"), "the others are there: {}", v["families"]);
    assert!(by(v["families"].as_array().unwrap(), "id", "flux2-klein-4b")["why"].as_str().unwrap().contains("too long"));
}
#[test]
fn find_rules_can_be_read() {
    let (a, b): (Value, Value) = (serde_json::from_str(include_str!("../../../desktop/gw/picker-families.json")).unwrap(), serde_json::from_str(include_str!("../../../desktop/gw/picker-audio.json")).unwrap());
    fn patterns(v: &Value, n: &mut usize) {
        match v {
            Value::Object(o) => for (k, v) in o { if let (true, Some(p)) = (["files", "not", "words", "dit", "lm", "skip"].contains(&k.as_str()), v.as_str()) { assert!(regex(p).is_some(), "{k}: {p}"); *n += 1; } patterns(v, n); },
            Value::Array(a) => for v in a { patterns(v, n); },
            _ => {}
        }
    }
    let mut n = 0;
    patterns(&a, &mut n); patterns(&b, &mut n);
    assert!(n > 40, "{n}");
    for f in a["families"].as_array().unwrap() { assert!(f["feature"] == "upscale" || f["cfg"].as_f64().is_some_and(|c| (1.0..=7.0).contains(&c)), "{}: its guidance", f["id"]); }
}
#[test]
fn find_censored_or_not() {
    let rules: Value = serde_json::from_str(include_str!("../../../desktop/gw/picker-families.json")).unwrap();
    let o = open::Open::new(&rules);
    for (n, want) in [("Qwen/Qwen3-8B", Some(false)), ("google/gemma-4-12b-it", Some(false)), ("huihui-ai/Qwen3-8B", Some(true)), ("Qwen/Qwen3-8B-abliterated", Some(true)), ("p-e-w/gpt-oss-20b-heretic", Some(true)), ("x/Llama-Uncensored", Some(true)), ("x/gemma-derestricted", Some(true)), ("x/pony-NSFW", Some(true)), ("x/My-Finetune", None), ("", None)] { assert_eq!(o.of([n]), want, "{n}"); }
    assert_eq!(o.of(["leejet/plain", "file.gguf", "not-for-all-audiences"]), Some(true), "a tag of the site");
    assert_eq!(o.of([]), None);
}
