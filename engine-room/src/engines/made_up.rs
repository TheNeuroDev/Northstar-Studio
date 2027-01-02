//! Northstar's Engine folder with stand-ins (examples/stand_in.rs) for all its engines. Shared with tests\engines.rs.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic, dead_code)]
use serde_json::{Value, json};
use std::{path::PathBuf, sync::atomic::{AtomicUsize, Ordering::SeqCst}, time::Duration};

const PYTHON: &str = if cfg!(windows) { "Scripts/python.exe" } else { "bin/python" };

/// Northstar's Engine folder with stand-ins for all its engines, gone at the end.
pub struct Root(pub PathBuf);
impl Drop for Root { fn drop(&mut self) { for _ in 0..40 { if std::fs::remove_dir_all(self.0.parent().unwrap()).is_ok() { return; } std::thread::sleep(Duration::from_millis(100)); } } }
/// Cargo builds the examples before it runs the tests.
fn stand_in() -> PathBuf {
    let name = format!("stand_in{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe().unwrap().ancestors().map(|d| d.join("examples").join(&name)).find(|p| p.is_file()).expect("cargo build --example stand_in")
}
pub fn root() -> Root {
    static N: AtomicUsize = AtomicUsize::new(0);
    // Only a folder that wasn't there: one that an earlier run couldn't remove still has that run's log, and process numbers come back.
    let name = || std::env::temp_dir().join(format!("ns-room-{}-{}", std::process::id(), N.fetch_add(1, SeqCst)));
    let r = std::iter::repeat_with(name).take(10_000).find(|d| std::fs::create_dir(d).is_ok()).expect("a folder for the test").join("Engine");
    let x = std::env::consts::EXE_SUFFIX;
    for f in [format!("llama.cpp/llama-server{x}"), format!("sd/sd-server{x}"), format!("audio/voice/.venv/{}", PYTHON), format!("audio/speech/.venv/{}", PYTHON), format!("audio/ace-step/.venv/{}", PYTHON)] { let p = r.join(f); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); if std::fs::hard_link(stand_in(), &p).is_err() { std::fs::copy(stand_in(), &p).unwrap(); } }
    for d in ["config", "web"] { std::fs::create_dir_all(r.join(d)).unwrap(); }
    let r = Root(r);
    for f in ["models/chat.gguf", "models/code.gguf", "image-models/fast.gguf", "image-models/fine.gguf", "image-models/film.gguf", "image-models/upscale_models/up4.pth", "image-models/upscale_models/up4.pth.done"] { r.write(f, "model"); }
    r.set("chat-model.json", &json!({ "name": "Made up", "gguf": r.0.join("models/chat.gguf"), "extra_args": "--host 0.0.0.0" }));
    r.set("code-model.json", &json!({ "name": "Qwen made up", "gguf": r.0.join("models/code.gguf"), "cpu_moe": -1, "ctx": "40000" }));
    let p = |n: &str| json!({ "label": n.to_uppercase(), "recipe": format!("{n}-recipe"), "models": { "diffusion_model": format!("{n}.gguf") } });
    r.set("models.json", &json!({ "profiles": { "fast": p("fast"), "fine": p("fine"), "video": p("film") } }));
    r
}
impl Root {
    pub fn write(&self, name: &str, text: &str) { let p = self.0.join(name); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); let half = p.with_extension("w"); std::fs::write(&half, text).unwrap(); std::fs::rename(half, p).unwrap(); }
    pub fn set(&self, name: &str, v: &Value) { self.write(&format!("config/{name}"), &v.to_string()); }
    const HOMES: [&str; 4] = ["llama.cpp", "sd", "audio/ace-step/.venv", "audio/voice/.venv"];
    /// What every stand-in does from now on.
    pub fn do_this(&self, v: &Value) { for d in Self::HOMES { let d = if d.ends_with(".venv") { self.0.join(d).join(PYTHON).parent().unwrap().to_path_buf() } else { self.0.join(d) }; let half = d.join("w"); std::fs::write(&half, v.to_string()).unwrap(); std::fs::rename(half, d.join("stand-in.json")).unwrap(); } }
    /// What the stand-ins did, one line each.
    pub fn log(&self) -> Vec<String> { Self::HOMES.iter().flat_map(|d| { let d = if d.ends_with(".venv") { self.0.join(d).join(PYTHON).parent().unwrap().to_path_buf() } else { self.0.join(d) }; std::fs::read_to_string(d.join("stand-in.log")).unwrap_or_default().lines().map(str::to_string).collect::<Vec<_>>() }).collect() }
}
