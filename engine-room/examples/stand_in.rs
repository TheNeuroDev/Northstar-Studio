//! A stand-in for every engine, for the tests: it takes the same arguments and answers the same addresses as llama-server, sd-server,
//! the voice server and ACE-Step, without a model. Which one it is it tells by what it is told. What goes wrong is written in a file
//! `stand-in.json` beside the program, read again at each request:
//!   {"load_ms": 300, "refuse": "CUDA error: out of memory", "job_ms": 500, "die": "job", "hang": true, "child": true}
//! "refuse_if": "--an-option" refuses only when it is told that. `--help` lists the options of "knows", or two new ones.
//! What the chat model says is "word0 word1 ..." ("words" of them), or goes by a "script": one step for each time that it is asked for an
//! answer, in turn: {"text": "...", "think": "...", "tool": "web_search", "args": {...}, "finish": "length", "error": "...", "code": 400}.
//! {"no_tools": true}, {"no_more": true}: it refuses tools, or to go on from half an answer. Every ask is a line of `asks.jsonl` there.
//! It writes one line per start, job and end into `stand-in.log` there. (Not part of Northstar: `cargo build` leaves it out.)
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing, clippy::possible_missing_else, clippy::zombie_processes)]
use serde_json::{Value, json};
use std::{collections::HashMap, io::{BufRead, BufReader, Read, Write}, net::{TcpListener, TcpStream}, path::PathBuf, sync::{Arc, Mutex}, time::{Duration, Instant}};

struct Job { kind: String, ask: Value, begun: Option<Instant>, state: &'static str, ms: u64 }
struct Me { what: &'static str, key: String, home: PathBuf, born: Instant, jobs: Mutex<HashMap<String, Job>>, loaded: Mutex<Value>, talks: Mutex<u32>, busy: Mutex<()>, script: Mutex<(String, usize)> }
impl Me {
    fn set(&self, name: &str) -> Value { std::fs::read(self.home.join("stand-in.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).map(|v| v.get(self.what).and_then(|w| w.get(name)).or(v.get(name)).cloned().unwrap_or_default()).unwrap_or_default() }
    fn ms(&self, name: &str, usual: u64) -> u64 { self.set(name).as_u64().unwrap_or(usual) }
    /// The whole line at once: two that write at the same moment would tear each other's apart, and a test would miss one.
    fn note(&self, t: &str) { let mut f = std::fs::OpenOptions::new().create(true).append(true).open(self.home.join("stand-in.log")).unwrap(); f.write_all(format!("{} {} {t}\n", self.what, std::process::id()).as_bytes()).unwrap(); }
    fn dies(&self, when: &str) { if self.set("die") == when { self.note("dies"); eprintln!("error: made up trouble during {when}"); std::process::exit(9); } }
}
fn wav(seconds: u32) -> Vec<u8> { let n = 8000 * seconds; let mut b = b"RIFF".to_vec(); b.extend((36 + n).to_le_bytes()); b.extend(b"WAVEfmt "); b.extend(16u32.to_le_bytes()); b.extend([1, 0, 1, 0]); b.extend(8000u32.to_le_bytes()); b.extend(8000u32.to_le_bytes()); b.extend([1, 0, 8, 0]); b.extend(b"data"); b.extend(n.to_le_bytes()); b.resize(44 + n as usize, 128); b }
/// A real picture, small and in one color, whose color says which job it came from.
fn png(seed: u64) -> Vec<u8> { let mut o = std::io::Cursor::new(Vec::new()); image::RgbImage::from_pixel(64, 48, image::Rgb([(seed % 251) as u8, 90, 120])).write_to(&mut o, image::ImageFormat::Png).unwrap(); o.into_inner() }
fn b64(b: &[u8]) -> String { use base64::Engine; base64::engine::general_purpose::STANDARD.encode(b) }

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let home = std::env::current_exe().unwrap().parent().unwrap().to_path_buf();
    let after = |n: &str| a.iter().position(|x| x == n).and_then(|i| a.get(i + 1)).cloned();
    if a.iter().any(|x| x == "--sleep") { std::thread::sleep(Duration::from_secs(600)); return; } // a child of an engine
    if a.iter().any(|x| x == "--list-devices") { println!("Available devices:\n  Vulkan0: Built in (512 MiB)\n  Vulkan1: Red (12288 MiB, 12000 MiB free)"); return; }
    let env = |n: &str| std::env::var(n).unwrap_or_default();
    if a.iter().any(|x| x == "--help") {
        let me = Me { what: "llm", key: String::new(), home, born: Instant::now(), jobs: Mutex::default(), loaded: Mutex::default(), talks: Mutex::default(), busy: Mutex::default(), script: Mutex::default() };
        me.note("helps");
        println!("----- common params -----\n-c,    --ctx-size N   size of the context\n{}", me.set("knows").as_str().unwrap_or("-ub,   --ubatch-size N   physical batch\n--moe-cache-mib N   GPU cache size in MiB"));
        return;
    }
    let (what, port, key) = if a.iter().any(|x| x == "-m") { ("llm", after("--port"), env("LLAMA_API_KEY")) } else if a.iter().any(|x| x == "--listen-port") { ("image", after("--listen-port"), String::new()) } else if a.iter().any(|x| x.contains("acestep.api_server")) { ("music", after("--port"), env("ACESTEP_API_KEY")) } else if a.iter().any(|x| x.contains("speech_server")) { ("speech", Some(env("NORTHSTAR_ENGINE_PORT")), env("NORTHSTAR_ENGINE_KEY")) } else { ("voice", Some(env("NORTHSTAR_ENGINE_PORT")), env("NORTHSTAR_ENGINE_KEY")) };
    let me = Arc::new(Me { what, key, home, born: Instant::now(), jobs: Mutex::default(), loaded: Mutex::default(), talks: Mutex::default(), busy: Mutex::default(), script: Mutex::default() });
    me.note(&format!("starts {}", json!({ "args": a[1..], "cuda": env("CUDA_VISIBLE_DEVICES"), "vulkan": env("GGML_VK_VISIBLE_DEVICES"), "offline": env("HF_HUB_OFFLINE"), "door": env("NORTHSTAR_DOOR_KEY") })));
    if me.set("child") == true { std::process::Command::new(std::env::current_exe().unwrap()).arg("--sleep").spawn().unwrap(); }
    if me.set("refuse_if").as_str().is_some_and(|o| a.iter().any(|x| x == o)) { println!("load: CUDA error: out of memory"); std::process::exit(1); }
    if let Some(why) = me.set("refuse").as_str() { std::thread::sleep(Duration::from_millis(me.ms("load_ms", 50))); println!("load: {why}"); std::process::exit(1); }
    // Another program was faster: only at the first start.
    if me.set("taken") == true && std::fs::read_to_string(me.home.join("stand-in.log")).unwrap().matches(" starts ").count() == 1 { println!("couldn't bind HTTP server socket"); std::process::exit(1); }
    let l = match TcpListener::bind(("127.0.0.1", port.unwrap().parse().unwrap())) { Ok(l) => l, Err(e) => { println!("couldn't bind: {e}"); std::process::exit(1); } };
    for s in l.incoming().flatten() { let me = me.clone(); std::thread::spawn(move || { let _ = serve(&me, s); }); }
}
fn serve(me: &Me, s: TcpStream) -> std::io::Result<()> {
    let mut r = BufReader::new(s.try_clone()?);
    let mut w = s;
    loop {
        let mut first = String::new();
        if r.read_line(&mut first)? == 0 { return Ok(()); }
        let (mut len, mut auth) = (0, String::new());
        loop { let mut h = String::new(); r.read_line(&mut h)?; let h = h.trim(); if h.is_empty() { break; } if let Some((k, v)) = h.split_once(':') { match k.to_ascii_lowercase().as_str() { "content-length" => len = v.trim().parse().unwrap(), "authorization" => auth = v.trim().into(), _ => {} } } }
        let mut body = vec![0; len];
        r.read_exact(&mut body)?;
        while me.set("hang") == true { std::thread::sleep(Duration::from_millis(100)); }
        let ask: Value = serde_json::from_slice(&body).unwrap_or_default();
        let path = first.split(' ').nth(1).unwrap().to_string();
        let loading = me.born.elapsed() < Duration::from_millis(me.ms("load_ms", 100));
        let open = path == "/health";
        if !open && !me.key.is_empty() && auth != format!("Bearer {}", me.key) { send(&mut w, 401, &json!({ "error": "no key" }))?; continue; }
        if loading { me.dies("load"); send(&mut w, 503, &json!({ "error": "loading" }))?; continue; }
        if me.what == "llm" && path.contains("/chat/completions") { return talk(me, &mut w, &ask); }
        let (code, v) = answer(me, first.starts_with("POST"), &path, &ask);
        if let Value::String(t) = &v && path.starts_with("/v1/audio") { let b = t.as_bytes(); write!(w, "HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nContent-Length: {}\r\n\r\n", b.len())?; w.write_all(b)?; continue; }
        send(&mut w, code, &v)?;
    }
}
fn send(w: &mut TcpStream, code: u16, v: &Value) -> std::io::Result<()> { let b = v.to_string(); write!(w, "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{b}", b.len()) }
/// A word every so often, like a model does.
fn talk(me: &Me, w: &mut TcpStream, ask: &Value) -> std::io::Result<()> {
    *me.talks.lock().unwrap() += 1;
    me.note("answers");
    if let Some(t) = me.set("blurts").as_str() { println!("srv: unparsed output: {t}\nValueError: {t}"); eprintln!("{t}"); }   // as real engines do
    let (n, each) = (me.ms("words", 5), me.ms("word_ms", 20));
    std::fs::OpenOptions::new().create(true).append(true).open(me.home.join("asks.jsonl"))?.write_all(format!("{ask}\n").as_bytes())?;
    if ask.get("stream") != Some(&Value::Bool(true)) { std::thread::sleep(Duration::from_millis(each)); return send(w, 200, &json!({ "choices": [{ "message": { "content": if ask["messages"][0]["content"].as_str().is_some_and(|t| t.starts_with("Write search words")) { me.set("search").as_str().unwrap_or("own words").to_string() } else { me.set("title").as_str().unwrap_or("a title").to_string() } } }] })); }
    if me.set("no_tools") == true && ask.get("tools").is_some() { return send(w, 400, &json!({ "error": { "code": 400, "message": "this template knows no tools" } })); }
    if me.set("no_more") == true && ask["messages"].as_array().and_then(|l| l.last()).is_some_and(|m| m["role"] == "assistant") { return send(w, 400, &json!({ "error": { "code": 400, "message": "the last one is the assistant" } })); }
    let step = { let s = me.set("script"); let mut at = me.script.lock().unwrap(); let t = s.to_string(); if at.0 != t { *at = (t, 0); } at.1 += 1; s.get(at.1 - 1).cloned() };
    if let Some(e) = step.as_ref().and_then(|s| s["error"].as_str()) { return send(w, step.as_ref().and_then(|s| s["code"].as_u64()).unwrap_or(500) as u16, &json!({ "error": { "message": e } })); }
    write!(w, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n")?;
    let mut chunk = |t: String| -> std::io::Result<()> { write!(w, "{:x}\r\n{t}\r\n", t.len())?; w.flush() };
    let said: Vec<Value> = match &step {
        Some(s) => s["think"].as_str().unwrap_or_default().split_inclusive(' ').map(|t| json!({ "reasoning_content": t })).chain(s["text"].as_str().unwrap_or_default().split_inclusive(' ').map(|t| json!({ "content": t }))).collect(),
        None => (0..n).map(|i| json!({ "content": format!("word{i} ") })).collect(),
    };
    for (i, d) in said.iter().enumerate() {
        if i == 2 { me.dies("answer"); }
        if let Err(e) = chunk(format!("data: {}\n\n", json!({ "choices": [{ "delta": d }] }))) { me.note("hung up"); return Err(e); }
        std::thread::sleep(Duration::from_millis(each));
    }
    if let Some(s) = &step {
        // The name first and its words in two pieces, as the real one sends them.
        if let Some(t) = s["tool"].as_str() { let a = s["args"].to_string(); let (x, y) = a.split_at(a.char_indices().nth(a.chars().count() / 2).map_or(0, |c| c.0)); for d in [json!({ "id": "call1", "type": "function", "function": { "name": t, "arguments": "" } }), json!({ "function": { "arguments": x } }), json!({ "function": { "arguments": y } })] { let mut d = d; d["index"] = json!(0); chunk(format!("data: {}\n\n", json!({ "choices": [{ "delta": { "tool_calls": [d] } }] })))?; } }
        chunk(format!("data: {}\n\n", json!({ "choices": [{ "delta": {}, "finish_reason": s["finish"].as_str().unwrap_or(if s["tool"].is_string() { "tool_calls" } else { "stop" }) }] })))?;
        chunk(format!("data: {}\n\n", json!({ "choices": [], "usage": { "prompt_tokens": 40, "completion_tokens": said.len(), "total_tokens": 40 + said.len() }, "timings": { "predicted_per_second": 50.4 } })))?;
    }
    chunk("data: [DONE]\n\n".into())?;
    chunk(String::new())?;
    me.note("answered");
    // Some servers close the connection after an answer without a word about it, and a moment late.
    std::thread::sleep(Duration::from_millis(me.ms("close_ms", 0)));
    Ok(())
}
fn answer(me: &Me, post: bool, path: &str, ask: &Value) -> (u16, Value) {
    let job_ms = me.ms("job_ms", 200);
    let fail = me.set("fail").as_str().map(str::to_string);
    let sync = |name: &str| { let _one = me.busy.lock().unwrap(); me.note(name); let end = Instant::now() + Duration::from_millis(job_ms); while Instant::now() < end { me.dies("job"); std::thread::sleep(Duration::from_millis(20)); } };
    match (me.what, post, path) {
        ("llm", false, "/props") => (200, json!({ "default_generation_settings": { "n_ctx": me.ms("n_ctx", 8192) }, "modalities": { "vision": me.set("blind") != true, "audio": me.set("hears") == true } })),
        ("llm", true, "/tokenize") => (200, json!({ "tokens": vec![7; ask["content"].as_str().unwrap_or_default().chars().count().div_ceil(4)] })),
        ("image", false, "/v1/models") | (_, false, "/health") => (200, json!({ "ok": true, "status": "ok" })),
        ("image", false, "/sdcpp/v1/models/status") => (200, me.loaded.lock().unwrap().clone()),
        ("image", true, "/sdcpp/v1/models/refresh") => { me.note("looks again"); *me.talks.lock().unwrap() = 1; (200, json!({})) }
        ("image", true, "/sdcpp/v1/models/load") => {
            std::thread::sleep(Duration::from_millis(me.ms("model_ms", 30)));
            if let Some(e) = me.set("model").as_str() { return (500, json!({ "error": e })); }
            if me.set("unknown") == true && *me.talks.lock().unwrap() == 0 { return (400, json!({ "error": "unknown model file" })); }
            me.note(&format!("loads {}", ask["recipe"]));
            *me.loaded.lock().unwrap() = ask.clone();
            (200, json!({ "ok": true }))
        }
        ("image", true, "/sdcpp/v1/img_gen" | "/sdcpp/v1/vid_gen") => {
            if ask["prompt"] == "refuse me" { return (400, json!({ "error": "width must be a multiple of 64" })); }
            let mut l = me.jobs.lock().unwrap();
            let id = format!("job_{}", l.len());
            me.note(&format!("makes {}", ask["prompt"]));
            l.insert(id.clone(), Job { kind: path.rsplit('/').next().unwrap().into(), ask: ask.clone(), begun: Some(Instant::now()), state: "generating", ms: job_ms });
            (202, json!({ "id": id, "status": "queued" }))
        }
        ("image", true, "/sdcpp/v1/upscale") => { sync("upscales"); if let Some(e) = fail { return (500, json!({ "error": e })); } (200, json!({ "images": [{ "b64_json": b64(&png(4)) }], "scale": 4, "repeats": ask["repeats"], "width": 256, "height": 192 })) }
        ("image", true, p) if p.ends_with("/cancel") => {
            if me.set("deaf") == true { return (200, json!({ "ok": true })); }
            let id = p.split('/').nth(4).unwrap();
            me.note("stops the job");
            match me.jobs.lock().unwrap().get_mut(id) { Some(j) => { j.state = "cancelled"; (200, json!({ "ok": true })) } None => (404, json!({})) }
        }
        ("image", false, p) if p.starts_with("/sdcpp/v1/jobs/") => {
            me.dies("job");
            let mut l = me.jobs.lock().unwrap();
            let Some(j) = l.get_mut(p.rsplit('/').next().unwrap()) else { return (404, json!({ "error": "job not found" })) };
            let part = (j.begun.unwrap().elapsed().as_millis() as f64 / j.ms.max(1) as f64).min(1.0);
            if j.state == "generating" && part >= 1.0 { j.state = if fail.is_some() { "failed" } else { "completed" }; }
            let steps = j.ask["sample_params"]["sample_steps"].as_u64().unwrap_or(4);
            let mut v = json!({ "id": p, "kind": j.kind, "status": j.state, "created": 1, "started": 1000, "completed": 1000 + j.ms, "progress": { "stage": "sampling", "completed": (part * steps as f64) as u64, "total": steps }, "error": fail });
            if j.state == "generating" { v["preview"] = json!({ "b64_json": b64(&png(1)) }); }
            if j.state == "completed" {
                let seed = j.ask["seed"].as_u64().unwrap_or(7);
                let n = j.ask["batch_count"].as_u64().unwrap_or(1);
                v["result"] = if j.kind == "vid_gen" { json!({ "output_format": "webm", "mime_type": "video/webm", "b64_json": b64(b"a made-up film"), "fps": 16, "frame_count": 33 }) } else { json!({ "output_format": "png", "images": (0..n).map(|i| json!({ "index": i, "b64_json": b64(&png(seed + i)), "generation_info": { "seed": seed + i, "width": 64, "height": 48, "sample_params": { "sample_steps": steps, "sample_method": "euler" }, "models": { "diffusion_model": "made-up.gguf" } } })).collect::<Vec<_>>() }) };
            }
            (200, v)
        }
        ("voice" | "speech", true, "/tts") => { sync("speaks"); if let Some(e) = fail { return (500, json!({ "error": e })); } (200, json!({ "wav": b64(&wav(1)), "sr": 8000, "seconds": 1.0, "ms": job_ms, "engine": "chatterbox" })) }
        ("voice" | "speech", _, "/voices" | "/voices/delete") => (200, json!({ "voices": [{ "name": "made up" }] })),
        ("music", true, "/v1/create_sample") => { sync("writes"); (200, json!({ "data": { "caption": "a made-up song", "lyrics": "la la", "bpm": 120, "keyscale": "C major", "timesignature": "4" } })) }
        ("music", true, "/release_task") => { me.note("composes"); me.jobs.lock().unwrap().insert("t1".into(), Job { kind: "song".into(), ask: ask.clone(), begun: Some(Instant::now()), state: "", ms: job_ms }); (200, json!({ "data": { "task_id": "t1" } })) }
        ("music", true, "/query_result") => {
            me.dies("job");
            let l = me.jobs.lock().unwrap();
            let j = &l["t1"];
            if j.begun.unwrap().elapsed() < Duration::from_millis(j.ms) { return (200, json!({ "data": [{ "status": 0, "progress_text": "Composing" }] })); }
            if let Some(e) = fail { return (200, json!({ "data": [{ "status": 2, "result": e }] })); }
            (200, json!({ "data": [{ "status": 1, "result": json!([{ "file": "/v1/audio?path=x.mp3", "prompt": "a made-up song", "lyrics": j.ask["lyrics"], "metas": { "duration": 12.0, "bpm": 120, "keyscale": "C major" }, "seed_value": "5" }]).to_string() }] }))
        }
        ("music", false, p) if p.starts_with("/v1/audio") => (200, Value::String("a made-up song file".into())),
        _ => (404, json!({ "error": format!("{} has no {path}", me.what) })),
    }
}
