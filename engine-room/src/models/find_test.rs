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

    let (_, v) = finder(&d, &m, card(4.0), OLD).rooms(|f| (f != "music").then_some(card(4.0))).answer("/gw/picker", "feature=music").await;
    assert!(v["picks"] == json!([]) && v["error"].as_str().unwrap().contains("Not supported"), "{v}");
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
const X4PLUS: &str = "4fa0d38905f75ac06eb49a7951b426670021be3018265fd191d2125df9d682f1";
/// Upscalers like every other model: their makers' own files first, each with its own needs; every license is said and none is hidden.
#[tokio::test]
async fn find_upscalers_from_their_makers() {
    let (d, mut m) = (dir(), studio());
    m.repo("lllyasviel/Annotators", json!({ "cardData": { "license": "other" } }), &[("RealESRGAN_x4plus.pth", 0.06)])
        .repo("Kim2091/UltraSharp", json!({ "cardData": { "license": "cc-by-nc-sa-4.0" } }), &[("4x-UltraSharp.pth", 0.06)])
        .repo("me/My-4x", json!({}), &[("mine_x4.safetensors", 0.06)]);
    m.repos.get_mut("lllyasviel/Annotators").unwrap().1[0]["lfs"]["oid"] = X4PLUS.into();
    m.repos.get_mut("ai-forever/Real-ESRGAN").unwrap().0["cardData"] = json!({});
    let m = Arc::new(m);
    let f = finder(&d, &m, card(8.0), OLD);
    let l = picks(&f, "upscale").await;
    assert_eq!(l.iter().map(|p| p["file"].as_str().unwrap()).collect::<Vec<_>>(), ["RealESRGAN_x4plus.pth", "4xNomos2_hq_mosr.pth", "RealESRGAN_x4plus_anime_6B.pth", "RealESRGAN_x4.pth", "4x-UltraSharp.pth"], "the makers' own in the order of the rules, a copy of one elsewhere is not listed again");
    let (x4, mo, plain, sharp) = (&l[0], &l[1], by(&l, "file", "RealESRGAN_x4.pth"), by(&l, "file", "4x-UltraSharp.pth"));
    assert!(x4["label"] == "RealESRGAN_x4plus" && x4["fit"] == "fits" && x4["folder"] == "upscale_models" && x4["parts"] == json!([]) && x4["repo"] == "xinntao/Real-ESRGAN" && x4["source"] == "github" && x4["link"] == "https://github.com/xinntao/Real-ESRGAN" && x4["official"] == true && x4["bytes"] == 67_040_989, "{x4:#}");
    assert!(x4["license"] == "bsd-3-clause" && x4["nc"] == false && sharp["nc"] == true && plain["license"] == "" && plain["nc"] == false && plain["source"] == "huggingface");
    assert!(x4["need_gb"] == 1.1 && mo["need_gb"] == 0.7 && mo["about"].as_str().unwrap().contains("photos") && l[2]["about"].as_str().unwrap().contains("drawings"));
    let o = f.order(x4["id"].as_str().unwrap(), &json!({})).await.unwrap();
    assert_eq!((o.parts.len(), o.parts[0].url.as_str(), o.parts[0].sha.as_str(), o.parts[0].bytes), (1, "https://github.com/xinntao/Real-ESRGAN/releases/download/v0.1.0/RealESRGAN_x4plus.pth", X4PLUS, Some(67_040_989)));
    assert_eq!((o.feature.as_str(), o.then), ("upscale", json!({ "do": "upscale", "label": "RealESRGAN_x4plus", "name": "xinntao--Real-ESRGAN--RealESRGAN_x4plus" })));
    let small = picks(&finder(&d, &m, card(1.0), OLD), "upscale").await;
    assert_eq!(small.iter().filter(|p| p["runs"] == "well").map(|p| p["file"].as_str().unwrap()).collect::<Vec<_>>(), ["4xNomos2_hq_mosr.pth"], "a card with 1 GB gets the one that needs less");
    let (_, v) = f.answer("/gw/picker", "feature=upscale&family=esrgan-4x&repo=me%2FMy-4x").await;
    assert!(v["picks"].as_array().unwrap().len() == 1 && v["picks"][0]["file"] == "mine_x4.safetensors", "Use my own shows only what is on that page: {v:#}");
}
#[tokio::test]
async fn find_upscalers_when_no_model_site_answers() {
    let ask = |down: &[&'static str], no: &[&'static str], what: &'static str| { let mut m = studio(); m.down = down.to_vec(); m.no = no.to_vec(); let d = dir(); async move { let f = finder(&d, &Arc::new(m), card(8.0), OLD); let v = f.answer("/gw/picker", what).await.1; let o = f.order("esrgan-4x|Phhofm/models|4xNomos2_hq_mosr.pth", &json!({})).await.is_ok(); (v, o) } };
    for (down, no) in [(vec!["huggingface.co", "modelscope.cn"], vec![]), (vec![], vec!["huggingface.co", "modelscope.cn"])] {
        let (v, o) = ask(&down, &no, "feature=upscale").await;
        assert!(v["source"] == "github" && v["picks"].as_array().unwrap().len() == 3 && v["families"][0]["ok"] == true && v["error"].is_null() && v["note"].as_str().unwrap().contains("not responding") && o, "{v:#}");
        let (v, _) = ask(&down, &no, "feature=upscale&family=esrgan-4x&repo=me%2FMy-4x").await;
        assert!(v["source"] == "none" && v["picks"] == json!([]) && v["error"].is_string(), "not in place of a page that somebody pasted: {v:#}");
    }
    // Only Hugging Face is gone: ModelScope says the rest.
    let (v, o) = ask(&["huggingface.co"], &[], "feature=upscale").await;
    assert!(v["source"] == "modelscope" && v["picks"].as_array().unwrap().len() == 4 && v["picks"][0]["source"] == "github" && v["note"].is_null() && o, "{v:#}");
}
/// A line of the rules that isn't whole is left out: a file without a checksum or with a way out of its folder is never offered.
#[tokio::test]
async fn find_no_release_that_is_not_whole() {
    let good = json!({ "repo": "a/b", "tag": "v1", "file": "x_x4.pth", "bytes": 5, "sha256": X4PLUS, "license": "mit" });
    let mut l = vec![good.clone()];
    for (k, v) in [("sha256", json!("4fa0")), ("sha256", Value::Null), ("repo", json!("../b")), ("file", json!("../x_x4.pth")), ("tag", json!("")), ("bytes", json!(0))] { let mut b = good.clone(); b[k] = v; l.push(b); }
    let d = dir();
    std::fs::create_dir_all(d.0.join("gw")).unwrap();
    std::fs::write(d.0.join("gw/picker-families.json"), json!({ "families": [{ "id": "up", "feature": "upscale", "label": "Up", "label_file": true, "gb": 1, "main": { "slot": "upscaler", "folder": "upscale_models", "files": "x4", "search": [], "releases": l } }] }).to_string()).unwrap();
    assert_eq!(picks(&finder(&d, &Arc::new(studio()), card(8.0), OLD), "upscale").await.len(), 1);
}
/// A repack has its original's license, also when its own page states none (FLUX.2 Klein 9B's does).
#[tokio::test]
async fn find_the_license_of_what_a_repack_was_made_from() {
    const BIG: &str = "black-forest-labs/FLUX.2-klein-9B";
    const REPACK: &str = "leejet/FLUX.2-klein-9B-GGUF";
    let ask = |info: Value, original: Option<Value>, down: &[&'static str]| {
        let mut m = studio(); m.down = down.to_vec();
        m.repo(REPACK, info, &[("flux-2-klein-9b-Q4_0.gguf", 5.2)]).repo("unsloth/Qwen3-8B-GGUF", json!({}), &[("Qwen3-8B-Q4_K_M.gguf", 4.7)]).repo("Comfy-Org/flux2-klein-9B", json!({}), &[("split_files/vae/flux2-vae.safetensors", 0.3)]);
        if let Some(o) = original { m.repo(BIG, o, &[]); }
        async move { let (d, m) = (dir(), Arc::new(m)); let l = picks(&finder(&d, &m, card(24.0), OLD), "image").await; let p = by(&l, "repo", REPACK); (p["license"].as_str().unwrap().to_string(), p["nc"] == true, m.times(&format!("/{BIG}"))) }
    };
    let theirs = json!({ "gated": "auto", "cardData": { "license": "other", "license_name": "flux-non-commercial-license" } });
    let tag = json!({ "tags": [format!("base_model:quantized:{BIG}")] });
    let nc = |n| ("flux-non-commercial-license".to_string(), true, n);
    assert_eq!(ask(tag.clone(), Some(theirs.clone()), &[]).await, nc(1), "it states none: the original's, asked for once");
    assert_eq!(ask(json!({}), Some(theirs.clone()), &[]).await, nc(1), "also when it doesn't say what it is a repack of");
    let free = json!({ "tags": tag["tags"], "cardData": { "license": "apache-2.0" } });
    assert_eq!(ask(free.clone(), Some(theirs.clone()), &[]).await, nc(1), "it can't make it freer");
    assert_eq!(ask(json!({ "cardData": { "license": "apache-2.0" } }), Some(theirs.clone()), &[]).await, ("apache-2.0".into(), true, 1), "a fine-tune that says its own: shown, and still not for paid work");
    assert_eq!(ask(tag.clone(), None, &[]).await, (String::new(), false, 1), "an original that can't be read leaves it open, and the pick stays");
    assert_eq!(ask(free, Some(json!({ "cardData": { "license": "other" } })), &[]).await, ("apache-2.0".into(), false, 1), "one without a name says nothing");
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
/// The same laptop with the real rule: every kind has something, honestly labelled, and nothing calls a big chat model quick.
#[tokio::test]
async fn find_for_the_laptop_with_the_real_rule() {
    let (d, mut m) = (dir(), studio());
    m.repo("city96/t5-v1_1-xxl-encoder-gguf", json!({}), &[("t5-v1_1-xxl-encoder-Q4_K_M.gguf", 2.9), ("t5-v1_1-xxl-encoder-Q3_K_S.gguf", 2.1)]).repo("QuantStack/FLUX.1-Kontext-dev-GGUF", json!({ "downloads": 900 }), &[("flux1-kontext-dev-Q4_K_M.gguf", 6.9), ("flux1-kontext-dev-Q2_K.gguf", 4.0)]);
    let six = Room { card: gb(6.0), ram: gb(16.0) };
    let f = finder(&d, &Arc::new(m), six, Judge { picture: fit::picture, together: fit::together });
    for (feature, runs) in [("image", vec!["well", "slowly"]), ("edit", vec!["slowly"]), ("video", vec!["well", "slowly"])] {
        let l = picks(&f, feature).await;
        assert!(l.iter().any(|p| runs.contains(&p["runs"].as_str().unwrap())) && l.iter().all(|p| !p["why"].as_str().unwrap().is_empty()), "{feature}: {:#?}", l.iter().map(|p| format!("{} {} {} {}", p["label"], p["quant"], p["runs"], p["why"])).collect::<Vec<_>>());
    }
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
    assert_eq!(f.order(id, &json!({})).await.unwrap_err(), (404, "This result has expired. Search again.".into()));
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

// ---- music and voice: as in picker_audio_test.ps1 ----
fn sounds() -> Made {
    let mut m = Made::default();
    let mit = |n: u64| json!({ "cardData": { "license": "mit" }, "downloads": n });
    let today = crate::platform::local(crate::data::now());
    m.repo("ACE-Music/Ace-Step1.5", mit(90000), &[("README.md", 0.0), (".gitattributes", 0.0), ("acestep-v15-turbo/model.safetensors", 4.7), ("acestep-v15-turbo/config.json", 0.0), ("acestep-v15-turbo/silence_latent.pt", 0.01), ("acestep-5Hz-lm-1.7B/model.safetensors", 3.5), ("acestep-5Hz-lm-1.7B/tokenizer.json", 0.0),
            ("vae/diffusion_pytorch_model.safetensors", 0.3), ("vae/config.json", 0.0), ("Qwen3-Embedding-0.6B/model.safetensors", 1.2), ("Qwen3-Embedding-0.6B/config.json", 0.0), ("docs/notes.md", 0.0)])
        .repo("ACE-Music/acestep-v15-xl-turbo", json!({ "cardData": { "license": "mit" }, "createdAt": format!("{}-{:02}-{:02}T00:00:00Z", today.year, today.month, today.day) }), &[("model.safetensors", 9.0), ("config.json", 0.0), ("README.md", 0.0)])
        .repo("ACE-Music/acestep-v15-sft", mit(8000), &[("model.safetensors", 4.7), ("config.json", 0.0)])
        .repo("ACE-Music/acestep-5Hz-lm-0.6B", json!({}), &[("model.safetensors", 1.2), ("config.json", 0.0)])
        .repo("ACE-Music/acestep-5Hz-lm-4B", json!({}), &[("model.safetensors", 8.0), ("config.json", 0.0)])
        .repo("ACE-Music/acestep-v15-xl-turbo-diffusers", json!({}), &[("model.safetensors", 9.0)])
        .repo("ResembleAI/chatterbox-turbo", mit(20000), &[("ve.safetensors", 0.01), ("t3_turbo_v1.safetensors", 0.9), ("s3gen_meanflow.safetensors", 0.5), ("tokenizer.json", 0.0), ("conds.pt", 0.001), ("README.md", 0.0), ("sub/x.json", 0.0)])
        .repo("ResembleAI/chatterbox", mit(90000), &[("ve.pt", 0.01), ("t3_cfg.safetensors", 2.0), ("s3gen.pt", 1.0), ("tokenizer.json", 0.0), ("conds.pt", 0.001), ("t3_mtl23ls_v2.safetensors", 2.1), ("grapheme_mtl_merged_expanded_v1.json", 0.0), ("Cangjie5_TC.json", 0.0)]);
    m.makers.insert("ACE-Music".into(), ["Ace-Step1.5", "acestep-v15-xl-turbo", "acestep-v15-sft", "acestep-5Hz-lm-0.6B", "acestep-5Hz-lm-4B", "acestep-v15-xl-turbo-diffusers", "acestep-captioner", "ACE-Music-V1-Flash"].map(|n| format!("ACE-Music/{n}")).to_vec());
    m
}
fn put(d: &Dir, rel: &str, bytes: usize) { let p = d.0.join(rel); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, vec![b'x'; bytes]).unwrap(); }
#[tokio::test]
async fn find_music() {
    let (d, m) = (dir(), Arc::new(sounds()));
    let of = |n: f64| finder(&d, &m, card(n), OLD).free(|_| Some(gb(300.0)));
    let f = of(12.0);
    let l = picks(&f, "music").await;
    let mut names: Vec<&str> = l.iter().map(|p| p["dit"].as_str().unwrap()).collect(); names.sort();
    assert_eq!(names, ["acestep-v15-sft", "acestep-v15-turbo", "acestep-v15-xl-turbo"], "no other build, no captioner, no other engine's model");
    let (t, x) = (by(&l, "dit", "acestep-v15-turbo"), by(&l, "dit", "acestep-v15-xl-turbo"));
    assert!(t["lm"] == "acestep-5Hz-lm-0.6B" && t["fit"] == "fits" && t["quant"] == "with 0.6B song planner" && t["label"] == "ACE-Step 1.5 Turbo" && t["official"] == true && t["license"] == "mit" && t["open"] == false, "{t:#}");
    assert!(x["lm"] == "" && x["fit"] == "tight" && x["runs"] == "slowly" && x["label"] == "ACE-Step 1.5 XL Turbo" && x["new"] == true, "{x:#}");
    assert_eq!(t["bytes"].as_u64().unwrap(), [4.7, 0.01, 3.5, 0.3, 1.2, 1.2].map(gb).iter().sum::<u64>() + 900 * 5);
    let id = |p: &Value| p["id"].as_str().unwrap().to_string();
    assert_eq!(f.order(&id(t), &json!({})).await.unwrap_err(), (409, "Music isn't added yet. Add it in Settings > Add or remove features.".into()), "no music engine here: nothing is fetched");
    std::fs::create_dir_all(d.0.join("audio/ace-step/.venv")).unwrap();
    std::fs::create_dir_all(d.0.join("install")).unwrap();
    std::fs::write(d.0.join("install/music.json"), r#"{"state":"running"}"#).unwrap();
    assert_eq!(f.order(&id(t), &json!({})).await.unwrap_err(), (409, "Music is still being installed. Try again when it is in.".into()), "its folder is there before the rest of it");
    std::fs::write(d.0.join("install/music.json"), r#"{"state":"done"}"#).unwrap();
    let o = f.order(&id(t), &json!({})).await.unwrap();
    let rels: Vec<&str> = o.parts.iter().map(|p| p.rel.as_str()).collect();
    for r in ["acestep-v15-turbo/model.safetensors", "acestep-5Hz-lm-1.7B/model.safetensors", "vae/config.json", "Qwen3-Embedding-0.6B/model.safetensors", "acestep-5Hz-lm-0.6B/model.safetensors"] { assert!(rels.contains(&r), "{r}"); }
    assert!(!rels.iter().any(|r| r.contains("README") || r.contains("docs/") || r.contains(".gitattributes")));
    assert_eq!(o.then, json!({ "do": "sound", "feature": "music", "label": "ACE-Step 1.5 Turbo", "dit": "acestep-v15-turbo", "lm": "acestep-5Hz-lm-0.6B", "offload": false }));
    let o = f.order(&id(by(&l, "dit", "acestep-v15-sft")), &json!({})).await.unwrap();
    let p = o.parts.iter().find(|p| p.rel == "acestep-v15-sft/model.safetensors").unwrap();
    assert!(p.url == format!("https://huggingface.co/ACE-Music/acestep-v15-sft/resolve/rev-{}/model.safetensors", "ACE-Music/acestep-v15-sft".len()) && p.kind == "music" && p.sha.len() == 64, "{p:?}");
    assert_eq!(by(&picks(&of(24.0), "music").await, "dit", "acestep-v15-turbo")["lm"], "acestep-5Hz-lm-4B");
    assert_eq!(by(&picks(&of(4.0), "music").await, "dit", "acestep-v15-turbo")["quant"], "with no song planner");
    // What is here already isn't fetched again: ACE-Step's own downloads leave no mark, so the size counts.
    put(&d, "audio/ace-step/checkpoints/vae/config.json", 900);
    put(&d, "audio/ace-step/checkpoints/acestep-v15-turbo/config.json", 3);
    let after = by(&picks(&f, "music").await, "dit", "acestep-v15-turbo")["bytes"].as_u64().unwrap();
    assert_eq!(t["bytes"].as_u64().unwrap() - after, 900);
}
#[tokio::test]
async fn find_music_for_a_small_card() {
    let (d, m) = (dir(), Arc::new(sounds()));
    std::fs::create_dir_all(d.0.join("audio/ace-step/.venv")).unwrap();
    let at_once = Judge { picture: |r, s, _| added(r, s.all * 9), ..OLD };
    assert!(picks(&finder(&d, &m, card(6.0), at_once), "music").await.iter().all(|p| p["runs"] == "no"), "the fault");
    // 6 GB: no planner, as ACE-Step's own table has it. 8 GB: the small one.
    for (n, lm) in [(6.0, ""), (8.0, "acestep-5Hz-lm-0.6B")] {
        let f = finder(&d, &m, card(n), TURNS);
        let l = picks(&f, "music").await;
        let t = by(&l, "dit", "acestep-v15-turbo");
        assert!(t["runs"] == "slowly" && t["lm"] == lm, "{n} GB: {t:#}");
        assert_eq!(f.order(t["id"].as_str().unwrap(), &json!({})).await.unwrap().then["offload"], true);
    }
}
#[tokio::test]
async fn find_music_without_a_list() {
    let (d, mut m) = (dir(), sounds());
    m.makers.clear();
    let m = Arc::new(m);
    assert_eq!(picks(&finder(&d, &m, card(12.0), OLD), "music").await.len(), 3, "the known names are tried");
    assert!(m.times("ACE-Step/acestep-v15-base") > 0);
    let mut none = Made::default();
    none.repo("ACE-Step/Ace-Step1.5", json!({}), &[]);
    none.repos.insert("ACE-Music/Ace-Step1.5".into(), none.repos["ACE-Step/Ace-Step1.5"].clone());
    let (_, v) = finder(&d, &Arc::new(none), card(12.0), OLD).answer("/gw/picker", "feature=music").await;
    assert!(v["picks"] == json!([]) && v["families"][0]["ok"] == false && !v["families"][0]["why"].as_str().unwrap().is_empty() && v["engine"] == false && v["own"] == false);
}
#[tokio::test]
async fn find_voices() {
    let (d, m) = (dir(), Arc::new(sounds()));
    let f = finder(&d, &m, card(12.0), OLD);
    let l = picks(&f, "voice").await;
    assert_eq!(l.iter().map(|p| p["class"].as_str().unwrap()).collect::<Vec<_>>(), ["turbo", "original", "multilingual"]);
    let exe = format!("audio/voice/.venv/{}", crate::platform::PYTHON);
    put(&d, &exe, 1);
    let o = f.order("voice|chatterbox", &json!({ "language": "fr" })).await.unwrap();
    assert_eq!(o.parts.iter().map(|p| p.rel.as_str()).collect::<Vec<_>>(), ["chatterbox/ve.pt", "chatterbox/t3_cfg.safetensors", "chatterbox/s3gen.pt", "chatterbox/tokenizer.json", "chatterbox/conds.pt"]);
    assert_eq!(o.then["language"], "", "a language counts only for the model that has several");
    let id = "voice|chatterbox-multilingual";
    assert!(l[2]["languages"].as_array().unwrap().len() == 23 && l[0]["languages"] == json!([]));
    for bad in [json!("xx"), json!(5), json!(["en"])] { assert_eq!(f.order(id, &json!({ "language": bad })).await.unwrap_err().0, 400); }
    assert_eq!(f.order(id, &json!({})).await.unwrap().then, json!({ "do": "sound", "feature": "voice", "label": "Chatterbox Multilingual", "variant": "chatterbox-multilingual", "class": "multilingual", "language": "en" }));
    std::fs::write(d.0.join("config/northstar.json"), r#"{ "mine": 1.50, "skipped": ["voice", "image"] }"#).unwrap();
    f.order(id, &json!({ "language": "fr" })).await.unwrap();
    let c: Value = serde_json::from_slice(&std::fs::read(d.0.join("config/northstar.json")).unwrap()).unwrap();
    assert_eq!(c.to_string(), r#"{"mine":1.50,"skipped":["image"]}"#, "picking a skipped one brings its tab back, and nothing else changes");
    let mut half = sounds(); half.repos.remove("ResembleAI/chatterbox");
    let (_, v) = finder(&d, &Arc::new(half), card(12.0), OLD).answer("/gw/picker", "feature=voice").await;
    assert!(v["picks"].as_array().unwrap().len() == 1 && v["families"].as_array().unwrap().iter().filter(|f| f["ok"] == false && !f["why"].as_str().unwrap().is_empty()).count() == 2);
}

// ---- Chat and Code ----
#[test]
fn find_the_parts_of_an_answer() {
    let b = br#" { "system" : {"a":[1,2,{"b":"}"}]} , "x":"a\"]," , "models":[ {"n":1}, {"n":[2]} ,3 ] }  "#;
    let v = language::values(b);
    assert_eq!(v.iter().map(|(k, v)| (std::str::from_utf8(k).unwrap(), std::str::from_utf8(v).unwrap())).collect::<Vec<_>>(), [("\"system\"", r#"{"a":[1,2,{"b":"}"}]}"#), ("\"x\"", r#""a\"],""#), ("\"models\"", r#"[ {"n":1}, {"n":[2]} ,3 ]"#)]);
    assert_eq!(language::values(v[2].1).len(), 3);
    for odd in [&b""[..], b"null", b"[", b"{\"a", b"]]]", b"[]", b"{}"] { assert!(language::values(odd).len() <= 1); }
}
fn model(name: &str, params: f64, more: Value) -> Value { let mut m = json!({ "name": name, "parameter_count": format!("{params}B"), "params_b": params, "is_moe": false, "category": "Chat", "fit_level": "perfect", "run_mode": "gpu", "score": 90, "estimated_tps": 88.8, "memory_required_gb": 5.0, "best_quant": "Q4_K_M", "context_length": 32768, "release_date": "2026-10-01", "license": "apache-2.0", "capability_ids": ["vision"], "runnable": true, "score_components": { "quality": 80 }, "measured_tps": null, "gguf_sources": [{ "repo": format!("unsloth/{}-GGUF", name.split('/').next_back().unwrap()) }] }); for (k, v) in more.as_object().unwrap() { m[k] = v.clone(); } m }
#[test]
fn find_labels_that_are_ours() {
    let rules: Value = serde_json::from_str(include_str!("../../../desktop/gw/picker-families.json")).unwrap();
    let o = open::Open::new(&rules);
    let answer = json!({ "system": { "gpu_name": "RTX 3060", "gpu_vram_gb": 6.0, "total_ram_gb": 32.0, "backend": "cuda" }, "models": [model("p-e-w/Big-35B-heretic", 35.0, json!({ "is_moe": true })), model("Qwen/Qwen3-4B", 4.0, json!({})), model("x/none", 4.0, json!({ "gguf_sources": [] })), model("x/cant", 4.0, json!({ "runnable": false })), 5, model("google/gemma-140b", 140.0, json!({})), model("x/evil", 4.0, json!({ "gguf_sources": [{ "repo": "../../etc" }] }))] });
    let (s, l) = language::read(answer.to_string().as_bytes(), Room { card: gb(6.0), ram: gb(32.0) }, language::coarse, &o).unwrap();
    assert!(s["gpu"] == "RTX 3060" && l.len() == 3);
    let m: Vec<&Value> = l.iter().map(|m| &m.shown).collect();
    assert!(m[0]["runs"] == "slowly" && m[0]["open"] == true && m[0]["fit"] == "perfect", "a 35B model is no fast one on 6 GB: {}", m[0]);
    assert!(m[1]["runs"] == "well" && m[1]["open"] == false && m[2]["runs"] == "no" && m.iter().all(|m| m["tps"].is_null() && m["bytes"].is_null() && !m["why"].as_str().unwrap().is_empty()));
    for bad in ["", "null", "[]", "{}", "{\"system\":5}", "oops"] { assert!(language::read(bad.as_bytes(), card(6.0), language::coarse, &o).is_err(), "{bad}"); }
}
#[test]
fn find_the_newest_llmfit() {
    assert_eq!(language::versions("/AlexsJones/llmfit/releases/tag/v1.4.2"), ["v1.4.2", "v1.4.1", "v1.4.0"]);
    for bad in ["", "/tag/v1.2", "/tag/vx.y.z", "/tag/v1.2.3.4", "/releases"] { assert!(language::versions(bad).is_empty(), "{bad}"); }
}
#[test]
fn find_the_list_only_when_turned_on() {
    let d = dir();
    assert!(!language::weekly(&d.0), "off until a person turns it on");
    language::set_weekly(&d.0, true).unwrap(); assert!(language::weekly(&d.0));
    language::set_weekly(&d.0, false).unwrap(); assert!(!language::weekly(&d.0));
    put(&d, "tools/llmfit/weekly-list", 0); put(&d, "tools/llmfit/no-weekly-list", 0);
    assert!(!language::weekly(&d.0), "turned off before this version: it stays off");
    let good = format!("[{}]", vec!["{\"a\":1}"; 1000].join(","));
    assert_eq!(language::keep_list(&d.0, good.as_bytes()), Ok(1000));
    for bad in ["<html>", "[]", &good.replacen("{\"a\":1}", "{a}", 1), &good[..good.len() / 2]] { assert!(language::keep_list(&d.0, bad.as_bytes()).is_err()); }
    assert_eq!(std::fs::read(d.0.join("tools/llmfit/catalog.json")).unwrap(), good.as_bytes(), "the old one is kept");
}
#[cfg(unix)]
fn script(d: &Dir, text: &str) -> PathBuf { use std::os::unix::fs::PermissionsExt; let p = d.0.join("tools/llmfit/llmfit"); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(&p, format!("#!/bin/sh\n{text}\n")).unwrap(); std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap(); p }
/// Review finding 213: the time limit was looked at only after the program had ended.
#[cfg(unix)]
#[tokio::test]
async fn find_never_waits_for_a_program_that_hangs() {
    let d = dir();
    let mark = d.0.join("alive");
    let run = |t: &str, ms: u64, most: u64| { let p = script(&d, t); async move { language::run(&p, &[], &[], Duration::from_millis(ms), most).await } };
    let begun = Instant::now();
    // It starts one of its own that holds the pipe open, and hangs.
    let e = run(&format!("(sleep 2; echo x > {}) & echo half; sleep 60", mark.display()), 400, 1000).await.unwrap_err();
    assert!(e.contains("did not finish") && begun.elapsed() < Duration::from_secs(2), "{e}");
    tokio::time::sleep(Duration::from_millis(2200)).await;
    assert!(!mark.exists(), "what it started ended with it");
    assert!(run("yes", 5000, 100_000).await.unwrap_err().contains("far too much"));
    assert!(run("echo no luck >&2; exit 3", 5000, 1000).await.unwrap_err().contains("no luck"));
    assert_eq!(run("echo fine", 5000, 1000).await.unwrap(), b"fine\n");
}
#[cfg(unix)]
#[tokio::test]
async fn find_chat_models() {
    let (d, mut m) = (dir(), Made::default());
    m.repo("unsloth/Qwen3-4B-GGUF", json!({ "sha": "r1" }), &[("Qwen3-4B-Q4_K_M.gguf", 2.5), ("Qwen3-4B-Q8_0.gguf", 4.3), ("mmproj-F16.gguf", 0.6), ("README.md", 0.0)]).repo("unsloth/Big-35B-heretic-GGUF", json!({}), &[("Big-Q4_K_M.gguf", 20.0)]);
    let m = Arc::new(m);
    let room = Room { card: gb(12.0), ram: gb(32.0) };
    let f = finder(&d, &m, room, TURNS);
    if language::program(&d.0).is_none() { assert_eq!(f.answer("/gw/models/fit", "").await, (200, json!({ "installed": false, "models": [], "open_first": false }))); }
    let answer = json!({ "system": { "gpu_name": "RTX 3080 Ti", "gpu_vram_gb": 12.0, "total_ram_gb": 32.0, "backend": "cuda" }, "models": [model("p-e-w/Big-35B-heretic", 35.0, json!({})), model("x/Unknown-4B", 4.0, json!({})), model("Qwen/Qwen3-4B", 4.0, json!({}))] });
    std::fs::write(d.0.join("answer.json"), answer.to_string()).unwrap();
    script(&d, &format!("echo \"$@\" >> {0}/args; cat {0}/answer.json", d.0.display()));
    let (c, v) = f.answer("/gw/models/fit", "use=chat").await;
    let names = |v: &Value| v["models"].as_array().unwrap().iter().map(|m| m["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    // The desktop's top suggestion was an uncensored one, and nobody had asked for that.
    assert!(c == 200 && names(&v) == ["Qwen/Qwen3-4B", "x/Unknown-4B", "p-e-w/Big-35B-heretic"] && v["open_first"] == false && v["weekly"] == false, "{v:#}");
    assert!(v["models"][0]["bytes"].is_null() && v["models"][0]["runs"] == "well" && m.asked.lock().unwrap().is_empty(), "no site is asked before somebody presses Download");
    assert_eq!(std::fs::read_to_string(d.0.join("args")).unwrap(), "recommend --json --codes --runtime llamacpp -n 1000000 --use-case chat --ram 32768M\n");
    f.remember(true).unwrap();
    let (_, v) = f.answer("/gw/models/fit", "use=chat").await;
    assert!(names(&v)[0] == "p-e-w/Big-35B-heretic" && v["open_first"] == true && std::fs::read_to_string(d.0.join("args")).unwrap().lines().count() == 1, "kept for a day, only the order changes");
    assert_eq!(f.answer("/gw/models/fit", "use=;rm").await.0, 400);
    let (c, v) = f.answer("/gw/models/hf", "repo=unsloth%2FQwen3-4B-GGUF").await;
    assert_eq!((c, v), (200, json!({ "repo": "unsloth/Qwen3-4B-GGUF", "rev": "r1", "files": [{ "path": "Qwen3-4B-Q4_K_M.gguf", "bytes": gb(2.5), "sha": oid("Qwen3-4B-Q4_K_M.gguf") }, { "path": "Qwen3-4B-Q8_0.gguf", "bytes": gb(4.3), "sha": oid("Qwen3-4B-Q8_0.gguf") }, { "path": "mmproj-F16.gguf", "bytes": gb(0.6), "sha": oid("mmproj-F16.gguf") }] })));
    for (q, c) in [("repo=a", 400), ("repo=..%2Fx", 400), ("repo=a%2Fb%3Fc", 400), ("", 400), ("repo=not%2Fthere", 502)] { assert_eq!(f.answer("/gw/models/hf", q).await.0, c, "{q}"); }
}
/// llmfit as a visible download: the newest version that has a build for Windows, with its checksum. Through the real way out (net.rs).
#[tokio::test]
async fn find_llmfit_itself() {
    fn sent<T: Send>(t: T) -> T { t } // the server may move it to another thread while it waits
    use axum::{Router, http::{StatusCode, header}, response::IntoResponse};
    let zip = "/github.com/AlexsJones/llmfit/releases/download/v1.4.1/llmfit-v1.4.1-x86_64-pc-windows-msvc.zip";
    let app = Router::new().fallback(move |u: axum::http::Uri| async move {
        let p = u.path();
        if p == "/github.com/AlexsJones/llmfit/releases/latest" { (StatusCode::FOUND, [(header::LOCATION, "https://github.com/AlexsJones/llmfit/releases/tag/v1.4.2")]).into_response() }
        else if p.ends_with("/tag/v1.4.2") { "<html>".into_response() }
        else if p == zip { (StatusCode::PARTIAL_CONTENT, [(header::CONTENT_RANGE, "bytes 0-0/10485760")], "P").into_response() }
        else if p == format!("{zip}.sha256") { format!("{}  llmfit.zip\n", "AB".repeat(32)).into_response() }
        else if p.ends_with("hf_models.json") { format!("[{}]", vec!["{\"a\":1}"; 1200].join(",")).into_response() }
        else { StatusCode::NOT_FOUND.into_response() }
    });
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap(); });
    let d = dir();
    let data = Arc::new(crate::data::Data::open(crate::settings::Settings::new(d.0.join("Northstar/Engine")).places().unwrap()).unwrap());
    let f = Finder::new(&d.0, Arc::new(Net::new(&d.0, data, Some(at)).unwrap()), card(12.0));
    let o = sent(f.order("tool|llmfit", &json!({}))).await.unwrap();
    assert_eq!(sent(f.answer("/gw/other", "")).await.0, 404);
    assert_eq!((o.name.as_str(), o.feature.as_str(), o.then), ("llmfit 1.4.1", "tool", json!({ "do": "tool", "name": "llmfit" })));
    let p = &o.parts[0];
    assert!(p.url == format!("https:/{zip}") && p.kind == "tool" && p.rel == "llmfit/llmfit-v1.4.1.zip" && p.bytes == Some(10_485_760) && p.sha == "ab".repeat(32), "{p:?}");
    assert!(place(&d.0, "tool", &p.rel).is_some());
    assert_eq!(sent(f.get_list()).await, Ok(1200));
    assert!(d.0.join("tools/llmfit/catalog.json").is_file());
}

/// Measured on a laptop on January 1, 2027 (RTX 3060 Laptop, 6 GB, and 23 GB of memory): the first pick of that day, a 26B mixture in llmfit's file of
/// some 23 GB, left 0.3 GB of memory free, thought 29 seconds before its first word and then wrote 3.3 to 4.7 words a second. It had been called "Best
/// for this computer" and "Fast". The list is as llmfit gives it for that laptop, with its choice of files.
#[test]
fn find_what_a_laptop_can_carry() {
    let m = |name: &str, b: f64, quant: &str, quality: f64, from: &[&str], more: Value| { let mut v = model(name, b, json!({ "best_quant": quant, "context_length": 262_144, "category": "Multimodal", "release_date": "2026-08-01", "score_components": { "quality": quality }, "gguf_sources": from.iter().map(|f| json!({ "repo": format!("{f}/{}-GGUF", name.split('/').next_back().unwrap()) })).collect::<Vec<_>>() })); for (k, x) in more.as_object().unwrap() { v[k] = x.clone(); } v };
    let (both, one) = (&["unsloth", "mradermacher"][..], &["mradermacher"][..]);
    let answer = json!({ "system": { "gpu_name": "NVIDIA GeForce RTX 3060 Laptop GPU", "gpu_vram_gb": 6.0, "total_ram_gb": 23.0, "backend": "cuda" }, "models": [
        m("google/gemma-4-26B-A4B-it", 25.8, "Q8_0", 70.0, both, json!({ "is_moe": true, "run_mode": "moe_offload" })), m("Qwen/Qwen3.6-35B-A3B", 36.0, "Q5_K_M", 67.8, both, json!({ "is_moe": true, "run_mode": "moe_offload" })),
        m("huihui-ai/Huihui-Qwen3.5-4B-Claude-4.6-Opus-abliterated", 4.66, "Q6_K", 68.5, one, json!({})), m("huihui-ai/Huihui-Qwen3.5-2B-abliterated", 2.3, "Q8_0", 54.5, one, json!({})),
        m("Qwen/Qwen3.8-27B", 27.8, "Q4_K_M", 95.9, both, json!({ "run_mode": "cpu_offload" })), m("google/gemma-4-12B-it", 12.0, "Q8_0", 93.5, both, json!({ "run_mode": "cpu_offload" })),
        m("Qwen/Qwen3.5-4B", 4.66, "Q6_K", 68.5, both, json!({})), m("Qwen/Qwen3.5-2B", 2.3, "Q8_0", 54.5, both, json!({})), m("google/gemma-4-31B-it-qat", 31.0, "MXFP4", 90.0, both, json!({})),
        m("somebody/ToolSpace-Qwen3-8B", 8.2, "Q4_K_M", 79.5, one, json!({ "context_length": 4096 })), m("HuggingFaceTB/qwen3-1.7b-gsm8k-sft", 1.7, "Q8_0", 60.0, one, json!({}))] });
    let (rules, room) = (serde_json::from_str::<Value>(include_str!("../../../desktop/gw/picker-families.json")).unwrap(), Room { card: gb(6.0), ram: gb(23.0) });
    let (_, l) = language::read(answer.to_string().as_bytes(), room, super::super::routes::suits, &open::Open::new(&rules)).unwrap();
    let of = |name: &str| l.iter().map(|m| &m.shown).find(|m| m["name"].as_str().unwrap().ends_with(name)).unwrap();
    let three = |open: bool| { let mut r: Vec<_> = l.iter().map(|m| &m.shown).filter(|m| (m["open"] == true) == open && m.get("tag").is_some()).map(|m| (m["tag"].as_str().unwrap(), m["name"].as_str().unwrap().rsplit('/').next().unwrap(), m["runs"].as_str().unwrap())).collect(); r.sort_unstable(); r };
    assert_eq!(three(false), [("large", "gemma-4-26B-A4B-it", "slowly"), ("recommended", "Qwen3.5-4B", "well"), ("small", "Qwen3.5-2B", "well")]);
    // Changed so that it refuses nothing: it says so, and stands among those only.
    assert_eq!(three(true), [("recommended", "Huihui-Qwen3.5-4B-Claude-4.6-Opus-abliterated", "well"), ("small", "Huihui-Qwen3.5-2B-abliterated", "well")]);
    // The two big mixtures run slowly, and only as a smaller file. What the laptop got doesn't fit beside Windows at all.
    for n in ["gemma-4-26B-A4B-it", "Qwen3.6-35B-A3B"] { assert_eq!((&of(n)["runs"], &of(n)["quant"]), (&json!("slowly"), &json!("Q4_K_M")), "{n}"); }
    let there = |b: f64, active: f64, quant: &str, ctx: u64| { let bytes = language::guess(b, quant); fit::chat(room, &fit::guess(bytes, b, active, 262_144), 0, fit::Way::usual(ctx)) };
    assert_eq!(there(25.8, 4.0, "Q8_0", 32_768).runs, Runs::No);
    // Whatever is offered leaves Windows and Northstar their 5 GB, at every length that can be chosen.
    for m in l.iter().map(|m| &m.shown).filter(|m| m["runs"] != "no") {
        let active = if m["moe"] == true { if m["name"].as_str().unwrap().contains("A4B") { 4.0 } else { 3.0 } } else { 0.0 };
        for c in m["contexts"].as_array().unwrap() { let f = there(m["params_b"].as_f64().unwrap(), active, m["quant"].as_str().unwrap(), c["ctx"].as_u64().unwrap()); assert!(f.ram + gb(5.0) <= room.ram, "{} at {}: {} MB", m["name"], c["ctx"], f.ram >> 20); }
    }
    // Made in one size only: nothing to choose, and too big.
    assert_eq!((&of("31B-it-qat")["quant"], &of("31B-it-qat")["runs"]), (&json!("MXFP4"), &json!("no")));
    // A bigger computer gets the better file again.
    let (_, l) = language::read(answer.to_string().as_bytes(), Room { card: gb(24.0), ram: gb(64.0) }, super::super::routes::suits, &open::Open::new(&rules)).unwrap();
    assert!(l.iter().any(|m| m.shown["name"] == "Qwen/Qwen3.5-4B" && m.shown["quant"] == "Q8_0" && m.shown["quality"] == 69.5), "{:?}", l.iter().map(|m| (&m.shown["name"], &m.shown["quant"], &m.shown["quality"])).collect::<Vec<_>>());
}
