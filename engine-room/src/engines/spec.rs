//! How each engine is started: its program, what it is told, and how to see that it is ready. The settings are today's files in
//! config\. A file that can't be read is said, never taken for an empty one.
use super::{Need, card::{Card, Vendor}, parts::{self, NotIn}};
use crate::{data::{json, read_file}, models::launch::Worked, platform};
use serde_json::{Map, Value};
use std::{path::{Path, PathBuf}, time::Duration};

/// Stands for the port and the key in `args` and `env`: both are made when the engine starts.
pub const PORT: &str = "{port}";
pub const KEY: &str = "{key}";

#[derive(Clone, Debug)]
pub struct Spec {
    /// llm, image, voice, music or speech.
    pub name: &'static str,
    /// For sentences: "The voice engine".
    pub title: &'static str,
    pub exe: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub folder: PathBuf,
    pub log: PathBuf,
    /// Answers 200 once the engine can work.
    pub ready: &'static str,
    /// ACE-Step's says other things below 500 too.
    pub loose: bool,
    pub within: Duration,
    /// Two that are the same can stand in for each other.
    pub same: String,
    /// What the page and the gallery call the model.
    pub model: String,
    /// A language model's own settings and the names it answers to: src\models\launch.rs can work out others from them.
    pub talks: Option<(Model, String)>,
    /// It is started with settings that were worked out, and this is what is written down when it doesn't work with them.
    pub tuned: Option<String>,
}
pub type Told<T> = Result<T, String>;

pub fn settings(root: &Path, name: &str) -> Told<Option<Map<String, Value>>> {
    let Some(b) = read_file(&root.join("config").join(name)).map_err(|e| format!("config\\{name} can't be read right now ({e}). Try again."))? else { return Ok(None) };
    match json::read(&b) { Some((Value::Object(o), _)) => Ok(Some(o)), _ => Err(format!("config\\{name} can't be read: it is not written the way a settings file is. Pick the model again in Settings.")) }
}
/// "a b" "c d" as Windows splits a command line: quotes keep words together.
pub fn split(line: &str) -> Vec<String> {
    let (mut out, mut word, mut quoted, mut any) = (Vec::new(), String::new(), false, false);
    for c in line.chars() {
        match c { '"' => { quoted = !quoted; any = true; } c if c.is_whitespace() && !quoted => { if any || !word.is_empty() { out.push(std::mem::take(&mut word)); any = false; } } c => word.push(c) }
    }
    if any || !word.is_empty() { out.push(word); }
    out
}
/// The line without one option and its value. A cache of experts that was set by hand fills the card as if the model were alone there: beside a
/// voice both would crawl.
fn without(line: &str, option: &str) -> String {
    let l = split(line);
    let Some(i) = l.iter().position(|a| a.split('=').next() == Some(option)) else { return line.into() };
    let n = if l.get(i).is_some_and(|a| a.contains('=')) { 1 } else { 2 };
    l.iter().enumerate().filter(|(k, _)| !(i..i + n).contains(k)).map(|(_, a)| if a.is_empty() || a.contains(char::is_whitespace) { format!("\"{a}\"") } else { a.clone() }).collect::<Vec<_>>().join(" ")
}
fn exe(name: &str) -> String { format!("{name}{}", std::env::consts::EXE_SUFFIX) }
fn shown(p: &Path) -> String { p.display().to_string() }
fn missing(what: &str, p: &Path) -> Told<()> {
    match std::fs::metadata(p) { Ok(m) if m.is_file() => Ok(()), Ok(_) => Err(format!("{what}: {} is a folder.", p.display())), Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(format!("{what}: {} is not there.", p.display())), Err(e) => Err(format!("{what}: {} can't be opened ({e}).", p.display())) }
}

/// Chat's, Code's or Voice Control's model (chat-model.json, code-model.json, freefall-model.json).
#[derive(Clone, Debug, PartialEq)]
pub struct Model { pub name: String, pub gguf: PathBuf, pub mmproj: Option<PathBuf>, pub ctx: i64, pub cpu_moe: i64, pub kv: String, pub extra: String, pub server: PathBuf }
impl Model {
    /// Everything that needs another start of llama-server when it differs.
    pub fn same(&self) -> String { format!("{}|{}|{}|{}|{}|{}|{}", self.server.display(), self.gguf.display(), self.mmproj.as_deref().map(shown).unwrap_or_default(), self.ctx, self.cpu_moe, self.kv, self.extra) }
}
fn server(root: &Path, card: &Card, given: String) -> PathBuf { match given { s if s.is_empty() || Path::new(&s) == root.join("llama.cpp").join(exe("llama-server")) => root.join(format!("llama.cpp{}", card.vendor.folder())).join(exe("llama-server")), s => root.join(s) } }
/// The build that the page adds. Another card's lies in a folder of its own, and then the message names that.
fn usual(card: &Card) -> bool { card.vendor.folder().is_empty() }
/// Chat's own program, there or not: Code, Talk and Clip use it too. Someone's own (`server` in the settings) is another matter.
pub fn chat_is_added(root: &Path, card: &Card) -> bool {
    let given = settings(root, "chat-model.json").ok().flatten().map(|o| json::text(o.get("server")).trim().to_string()).unwrap_or_default();
    !usual(card) || server(root, card, given).is_file()
}
pub fn model(root: &Path, card: &Card, role: &str) -> Told<Model> {
    let has = |o: &Map<String, Value>| !json::text(o.get("gguf")).trim().is_empty();
    let own = settings(root, &format!("{role}-model.json"))?;
    let o = match own { Some(o) if role != "freefall" || has(&o) => o, _ if role == "freefall" => settings(root, "chat-model.json")?.unwrap_or_default(), o => o.unwrap_or_default() };
    let text = |k: &str| json::text(o.get(k)).trim().to_string();
    let whole = |k: &str, usual: i64| json::number(o.get(k)).map_or(usual, |n| n as i64); // a slip in the file must not take Chat down
    if !has(&o) { return Err("No model is picked yet. Choose one in Settings.".into()); }
    let gguf = root.join(text("gguf"));
    let or = |k: &str, usual: String| { let t = text(k); if t.is_empty() { usual } else { t } };
    let server = server(root, card, text("server"));
    Ok(Model { name: or("name", gguf.file_stem().unwrap_or_default().to_string_lossy().into_owned()), mmproj: Some(text("mmproj")).filter(|m| !m.is_empty()).map(|m| root.join(m)), gguf, ctx: whole("ctx", 32768), cpu_moe: whole("cpu_moe", 0), kv: or("kv_type", "q8_0".into()), extra: text("extra_args"), server })
}
/// Is there anything in the way before minutes go into loading? The reason, in a sentence.
fn model_files(root: &Path, card: &Card, m: &Model) -> Told<()> {
    if usual(card) && m.server == server(root, card, String::new()) && !m.server.exists() { return Err(parts::not_added("llm")); }
    missing("The program that runs Chat and Code is missing", &m.server)?;
    missing("The model's file is missing", &m.gguf)?;
    let file = m.gguf.file_name().unwrap_or_default().to_string_lossy().into_owned();
    // A model in parts: name-00001-of-00003.gguf.
    if let Some((stem, of)) = file.strip_suffix(".gguf").and_then(|f| f.rsplit_once("-of-")).and_then(|(a, of)| Some((a.strip_suffix("-00001")?.to_string(), of.parse::<u32>().ok()?))) {
        for i in 2..=of { missing("A part of the model is missing", &m.gguf.with_file_name(format!("{stem}-{i:05}-of-{of:05}.gguf")))?; }
    }
    m.mmproj.as_deref().map_or(Ok(()), |p| missing("The model's file for pictures is missing", p))
}
/// What llama-server is told. `worked`: settings that were worked out for this moment, in place of the model's own cpu_moe.
pub fn arguments(card: &Card, m: &Model, names: &str, worked: Option<&Worked>) -> Vec<String> {
    let mut a: Vec<String> = vec!["-m".into(), shown(&m.gguf), "-a".into(), names.into()];
    // -1: llama.cpp decides itself what fits on the card.
    if card.vendor == Vendor::None { a.extend(["--device".into(), "none".into()]); } else if let Some(w) = worked { a.extend(["-ngl".into(), "99".into()]); a.extend(w.arguments()); } else if m.cpu_moe >= 0 { a.extend(["-ngl".into(), "99".into(), "--n-cpu-moe".into(), m.cpu_moe.to_string()]); }
    a.extend(["-c".into(), m.ctx.to_string(), "-ctk".into(), m.kv.clone(), "-ctv".into(), m.kv.clone()]);
    a.extend(["--jinja", "-fa", "on", "--parallel", "1", "--offline"].map(String::from));
    // The numbers that Qwen's makers give for their models. Any other model keeps its own (review problem 234).
    if [m.name.as_str(), &shown(m.gguf.file_name().unwrap_or_default().as_ref())].iter().any(|n| n.to_ascii_lowercase().contains("qwen")) { a.extend(["--temp", "0.6", "--top-p", "0.95", "--top-k", "20", "--min-p", "0"].map(String::from)); }
    if let Some(p) = &m.mmproj { a.extend(["--mmproj".into(), shown(p)]); }
    a.extend(split(&m.extra));
    a.extend(["--host", "127.0.0.1", "--port", PORT].map(String::from)); // last: nothing in extra_args opens it to the network
    a
}
fn llm(root: &Path, card: &Card, m: &Model, names: &str) -> Told<Spec> {
    model_files(root, card, m)?;
    Ok(Spec { name: "llm", title: "The Chat model", exe: m.server.clone(), args: arguments(card, m, names, None), env: vec![("LLAMA_API_KEY".into(), KEY.into())], folder: root.to_path_buf(), log: root.join("logs").join("llama-server.log"), ready: "/health", loose: false, within: Duration::from_secs(1200), same: m.same(), model: m.name.clone(), talks: Some((m.clone(), names.into())), tuned: None })
}

/// models.json: a picture or video model (recipe and files), the one that is given at the start, and what the page shows.
#[derive(Clone, Debug, Default)]
pub struct Models(Map<String, Value>);
impl Models {
    pub fn read(root: &Path) -> Told<Models> { Ok(Models(settings(root, "models.json")?.unwrap_or_default())) }
    fn part(&self, name: &str) -> Option<&Map<String, Value>> { self.0.get(name)?.as_object() }
    pub fn profile(&self, name: &str) -> Option<&Map<String, Value>> { self.part("profiles")?.get(name)?.as_object() }
    pub fn label(&self, name: &str) -> String { self.profile(name).map(|p| json::text(p.get("label")).to_string()).filter(|l| !l.is_empty()).unwrap_or_else(|| name.into()) }
    pub fn names(&self) -> Vec<String> { self.part("profiles").map(|p| p.keys().cloned().collect()).unwrap_or_default() }
    pub fn upscaler(&self) -> String { json::text(self.part("ui").and_then(|u| u.get("upscaler"))).to_string() }
    fn preload(&self) -> Vec<(&'static str, String)> { [("diffusion_model", "--diffusion-model"), ("vae", "--vae"), ("llm", "--llm")].into_iter().filter_map(|(k, flag)| Some((flag, json::text(self.part("preload")?.get(k)).to_string())).filter(|(_, v)| !v.is_empty())).collect() }
    /// What the page calls the one that the engine gets at its start.
    pub fn first(&self) -> String { if self.preload().is_empty() { return "none".into(); } Some(json::text(self.part("ui").and_then(|u| u.get("preloadProfile"))).to_string()).filter(|p| !p.is_empty()).unwrap_or_else(|| "turbo".into()) }
    pub fn known(&self, name: &str) -> bool { self.profile(name).is_some() || self.first() == name }
    /// This model is one that the engine gets at its start, not one that it loads afterwards.
    pub fn at_start(&self, name: &str) -> bool { self.profile(name).is_none() }
    /// What the engine is asked to load, once every file is there.
    pub fn load(&self, root: &Path, name: &str) -> Told<Value> {
        let p = self.profile(name).ok_or_else(|| format!("There is no picture model called \"{name}\" any more. Pick one in Settings."))?;
        for f in p.get("models").and_then(Value::as_object).into_iter().flat_map(|m| m.values()).filter_map(Value::as_str) {
            let path = root.join("image-models").join(f);
            if !path.exists() && path.with_file_name(format!("{}.part", path.file_name().unwrap_or_default().to_string_lossy())).exists() { return Err(format!("{} is still downloading.", self.label(name))); }
            missing(&format!("A file of {} is missing", self.label(name)), &path)?;
        }
        Ok(serde_json::json!({ "recipe": p.get("recipe"), "models": p.get("models") }))
    }
}
/// The upscale model that Upscale uses, without its ending: the one picked (models.json names it that way), else the first that is there. Only a
/// file that has arrived whole counts, as in gw\picker.ps1 Upscaler-File.
pub fn upscaler(root: &Path, m: &Models) -> Told<Option<String>> {
    let dir = root.join("image-models").join("upscale_models");
    let all: Vec<String> = crate::data::list(&dir).map_err(|e| e.0)?.into_iter().filter(|p| p.extension().is_some_and(|e| ["pth", "safetensors"].iter().any(|k| e.eq_ignore_ascii_case(k)))).filter(|p| { let mut d = p.clone().into_os_string(); d.push(".done"); Path::new(&d).is_file() }).filter_map(|p| Some(p.file_stem()?.to_string_lossy().into_owned())).collect();
    let want = m.upscaler();
    Ok(all.iter().find(|f| f.eq_ignore_ascii_case(&want)).or(all.first()).cloned())
}
/// An upscale that waited: its upscaler can have been renamed or deleted meanwhile. Then it is made with the one that Upscale uses now.
pub fn upscaler_now(root: &Path, asked: &str) -> Told<String> {
    let dir = root.join("image-models").join("upscale_models");
    if ["pth", "safetensors"].iter().any(|e| dir.join(format!("{asked}.{e}")).is_file()) { return Ok(asked.into()); }
    Models::read(root).and_then(|m| upscaler(root, &m))?.ok_or_else(|| "No upscaler yet. Pick one in Settings.".into())
}
fn image(root: &Path, card: &Card, m: &Models, profile: &str) -> Told<Spec> {
    let dir = root.join("image-models");
    let exe = root.join(format!("sd{}", card.vendor.folder())).join(exe("sd-server"));
    if usual(card) && !exe.exists() { return Err(parts::not_added("image")); }
    missing("The image engine is missing", &exe)?;
    let mut a = vec!["--model-dir".to_string(), shown(&dir), "--hires-upscalers-dir".into(), shown(&dir.join("upscale_models"))];
    let pre = m.preload();
    // Guidance 1.0 is right for the fast models that are given at the start. Said here it would go before every other model's own number
    // too, and make their pictures washed out (review problem 118): a model from the list is loaded later, with its recipe's.
    if m.at_start(profile) && !pre.is_empty() { for (flag, f) in &pre { missing("A file of the image model is missing", &dir.join(f))?; a.extend([(*flag).into(), shown(&dir.join(f))]); } a.extend(["--cfg-scale".into(), "1.0".into()]); }
    else if !profile.is_empty() { m.load(root, profile)?; } // files first, engine second
    else if m.part("profiles").is_none_or(Map::is_empty) && upscaler(root, m)?.is_none() { return Err("No image model yet. Pick one in Settings.".into()); }
    a.extend(["--listen-ip", "127.0.0.1", "--listen-port", PORT, "--offload-to-cpu", "--flash-attn", "off,diffusion=on", "--completed-ttl-seconds", "1800"].map(String::from));
    Ok(Spec { name: "image", title: "The image engine", exe, args: a, env: Vec::new(), folder: root.to_path_buf(), log: root.join("logs").join("sd-server.log"), ready: "/v1/models", loose: false, within: Duration::from_secs(600), same: format!("image|{}", m.at_start(profile) && !pre.is_empty()), model: m.label(profile), talks: None, tuned: None })
}
/// The voice and the music are Python. They never ask the internet for anything: what they need is on the disk since setup.
fn python(root: &Path, name: &'static str, title: &'static str, script: &str, folder: &str, log: &str) -> Told<Spec> {
    let folder = root.join("audio").join(folder);
    let exe = folder.join(".venv").join(platform::PYTHON);
    if !exe.is_file() { return Err(parts::not_added("voice")); }
    let env = [("NORTHSTAR_ENGINE_PORT", PORT), ("NORTHSTAR_SPEECH_PORT", PORT), ("NORTHSTAR_ENGINE_KEY", KEY)].map(|(k, v)| (k.to_string(), v.to_string())).to_vec();
    Ok(Spec { name, title, exe, args: vec!["-u".into(), shown(&root.join("audio").join(script))], env, folder, log: root.join("logs").join(log), ready: "/health", loose: false, within: Duration::from_secs(600), same: name.into(), model: String::new(), talks: None, tuned: None })
}
fn voice(root: &Path) -> Told<Spec> {
    let mut s = python(root, "voice", "The voice engine", "voice_server.py", "voice", "voice-server.log")?;
    let cfg = settings(root, "voice.json")?.unwrap_or_default();
    s.model = Some(json::text(cfg.get("label")).to_string()).filter(|l| !l.is_empty()).unwrap_or_else(|| "Chatterbox Turbo".into());
    s.same = format!("voice|{}", json::write(&Value::Object(cfg)));
    Ok(s)
}
/// Talk's hearing and its stand-in voice, on the processor. It is no engine of the card, so it runs beside any of them.
pub fn speech(root: &Path) -> Told<Spec> { all_in(root, &["voice"])?; python(root, "speech", "Talk's speech server", "speech_server.py", "speech", "speech-server.log") }
/// Its own Python, which is signed. Not acestep-api.exe: uv made that file on this computer, and Windows' Smart App Control blocks such a file.
fn music(root: &Path) -> Told<Spec> {
    let folder = root.join("audio").join("ace-step");
    let exe = folder.join(".venv").join(platform::PYTHON);
    if !exe.is_file() { return Err(parts::not_added("music")); }
    let env = vec![("ACESTEP_API_KEY".into(), KEY.into())];
    let cfg = settings(root, "music.json")?.unwrap_or_default();
    Ok(Spec { name: "music", title: "The music engine", exe, args: ["-u", "-c", "from acestep.api_server import main; main()", "--host", "127.0.0.1", "--port", PORT].map(String::from).to_vec(), env, folder, log: root.join("logs").join("music-server.log"), ready: "/health", loose: true, within: Duration::from_secs(900), same: format!("music|{}", json::write(&Value::Object(cfg))), model: "ACE-Step 1.5".into(), talks: None, tuned: None })
}

/// What ACE-Step keeps for itself: a copy of every song, and its words. Studio has its own, in the sealed store, so nobody reads them, and they would
/// outlive a song that is deleted. The songs go once one is saved, all of it when the engine has ended (it holds the words open until then).
/// The same as llm-config.ps1's Clear-MusicLeftovers, which the gateway runs at its start: it puts aside once what older versions left, and until
/// it has said so, nothing here is deleted.
pub fn music_leaves(root: &Path, ended: bool) {
    if !root.join("logs").join("music-put-aside.txt").is_file() { return; }
    let own = root.join("audio").join("ace-step").join(".cache").join("acestep");
    for d in if ended { ["tmp", "local_redis"].as_slice() } else { ["tmp/api_audio"].as_slice() } {
        if let Err(e) = std::fs::remove_dir_all(own.join(d)) && e.kind() != std::io::ErrorKind::NotFound { crate::log::line(&format!("the music engine's own files stay for now ({d}: {e})")); }
        if !ended { let _ = std::fs::create_dir_all(own.join(d)); } // it goes on writing there
    }
}

/// A part that is still being installed can have its folder already.
fn all_in(root: &Path, keys: &[&'static str]) -> Told<()> { match parts::missing(root, keys) { Some(NotIn::Coming(k)) => Err(parts::soon(k)), Some(NotIn::Failed(t)) => Err(t), None => Ok(()) } }
/// The programs that this needs, in the order they start.
pub fn of(root: &Path, card: &Card, need: &Need) -> Told<Vec<Spec>> {
    all_in(root, parts::of(need))?;
    let mut l = match need {
        Need::Chat | Need::Code | Need::Freefall => {
            let role = match need { Need::Chat => "chat", Need::Code => "code", _ => "freefall" };
            let m = model(root, card, role)?;
            // The same model for Chat and Code answers to both names, so going from one to the other loads nothing.
            let both = role != "freefall" && model(root, card, if role == "chat" { "code" } else { "chat" }).is_ok_and(|o| o.same() == m.same());
            vec![llm(root, card, &m, if both { "northstar-chat,northstar-code" } else if role == "code" { "northstar-code" } else { "northstar-chat" })?]
        }
        // The voice first. The Chat model then takes the room that is left on the card, as llama.cpp sees fit.
        Need::Talk => { let v = voice(root)?; let mut m = model(root, card, "chat")?; m.cpu_moe = -1; m.extra = without(&m.extra, crate::models::launch::CACHE); vec![v, llm(root, card, &m, "northstar-chat")?] }
        Need::Image(p) => vec![image(root, card, &Models::read(root)?, p)?],
        Need::Voice => vec![voice(root)?],
        Need::Music if card.vendor.runs("music") == "no" => return Err("Songs don't run on an AMD card yet.".into()),
        Need::Music => vec![music(root)?],
    };
    for s in &mut l { s.env.extend(shared(root)); }
    Ok(l)
}
/// What every engine gets.
pub fn shared(root: &Path) -> Vec<(String, String)> {
    [("NORTHSTAR_ROOT", shown(root).as_str()), ("PYTHONUTF8", "1"), ("PYTHONIOENCODING", "utf-8"), ("HF_HUB_OFFLINE", "1"), ("TRANSFORMERS_OFFLINE", "1"), ("HF_HUB_DISABLE_TELEMETRY", "1"), ("DO_NOT_TRACK", "1")].map(|(k, v)| (k.to_string(), v.to_string())).to_vec()
}
/// What the running programs are when seen from outside: two needs with the same answer are both served by them.
pub fn same(l: &[Spec]) -> String { l.iter().map(|s| s.same.as_str()).collect::<Vec<_>>().join("\n") }
