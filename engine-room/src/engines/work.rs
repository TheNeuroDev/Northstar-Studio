//! Making one thing with an engine that is ready: a picture, an edit, a video, an upscale, a piece of speech or a song.
use super::{run::At, save::Made};
use crate::data::{Data, gallery, jobs::Job, json, read_file};
use axum::http::{Method, StatusCode};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use serde_json::{Map, Value, json};
use std::{sync::Mutex, time::{Duration, Instant}};
use tokio_util::sync::CancellationToken;

/// How long an engine may take to let go of a job that was stopped. After that it is ended.
const LET_GO: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 10 });
/// An engine that says nothing for this long during a job hangs.
const SILENT: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 90 });
/// The longest that something made within one request may take. No sign of life comes in between, so an engine that hangs holds the card
/// for as long. Generous: for speech five minutes and a third of a second for each letter.
const UPSCALE: u64 = 1800;
const LYRICS: u64 = 900;
fn speech(text: &str) -> u64 { 300 + text.chars().count() as u64 / 3 }

pub enum End {
    Made(Vec<Made>),
    Failed(String),
    /// The engine did not answer any more: it has to be started again.
    Hangs(String),
    /// `clean`: the engine is free again.
    Stopped { clean: bool },
}
/// What the page shows while it is being made.
pub type Progress = Mutex<Map<String, Value>>;
fn say(p: &Progress, k: &str, v: impl Into<Value>) { if let Ok(mut p) = p.lock() { p.insert(k.into(), v.into()); } }

/// How long the steps that are left take, measured on this very job: from one step to another, never from what earlier jobs took. Nothing is said
/// before two steps were timed (the first one also warms the engine up), and nothing about what comes after the steps, which nobody measures.
#[derive(Default)]
struct Pace { first: Option<(f64, Instant)>, last: Option<(f64, Instant)>, of: f64 }
impl Pace {
    /// Seconds for the remaining steps, or None.
    fn left(&mut self, done: f64, of: f64, now: Instant) -> Option<u64> {
        if of != self.of || self.last.is_some_and(|(d, _)| done < d) { *self = Pace { of, ..Pace::default() }; } // the next picture, or another pass
        if done <= 0.0 || done >= of { return None; }
        if self.last.is_none_or(|(d, _)| done > d) { self.last = Some((done, now)); }
        let ((a, t), (b, u)) = (*self.first.get_or_insert((done, now)), self.last?);
        if b - a < 2.0 { return None; }
        let step = u.duration_since(t).as_secs_f64() / (b - a);
        Some((step * (of - b) - now.duration_since(u).as_secs_f64()).max(0.0).ceil() as u64)
    }
}

/// The engine's own words, short enough to read.
fn words(b: &[u8]) -> String {
    let v = json::read(b).map(|v| v.0).unwrap_or_default();
    let e = v.get("error").unwrap_or(&Value::Null);
    let t = if let Some(t) = e.as_str() { t.to_string() } else if let Some(t) = e.get("message").and_then(Value::as_str) { t.to_string() } else { String::from_utf8_lossy(b).into_owned() };
    t.chars().filter(|c| !c.is_control()).take(300).collect()
}
fn refused(what: &str, code: StatusCode, b: &[u8]) -> End { let w = words(b); End::Failed(if w.is_empty() { format!("{what} refused the request (HTTP {}).", code.as_u16()) } else { format!("{what} reported: {w}") }) }
/// Memory that runs out in the middle of a job reads like any other error of the engine: say what helps.
fn plain(what: &str, why: &str) -> String {
    let l = why.to_ascii_lowercase();
    if ["out of memory", "outofdevicememory", "alloc"].iter().any(|t| l.contains(t)) { return "This needs more memory than the graphics card has. Use a smaller size, a shorter video or fewer images at once.".into(); }
    format!("{what} reported: {}", why.chars().filter(|c| !c.is_control()).take(300).collect::<String>())
}

/// One request that the engine works on until it answers. When it is stopped it gets a moment to come back.
async fn whole(at: &At, path: &str, body: &Value, what: &str, most: u64, stop: &CancellationToken) -> Result<Vec<u8>, End> {
    let ask = at.ask(Method::POST, path, Some(body), Duration::from_secs(if cfg!(test) { 8 } else { most }));
    tokio::pin!(ask);
    let r = tokio::select! { r = &mut ask => r, () = stop.cancelled() => return Err(End::Stopped { clean: tokio::time::timeout(LET_GO, ask).await.is_ok_and(|r| r.is_ok()) }) };
    match r { Ok((StatusCode::OK, b)) => Ok(b.to_vec()), Ok((c, b)) => Err(refused(what, c, &b)), Err(e) => Err(End::Hangs(format!("{what} closed the connection ({e})."))) }
}
fn read(b: &[u8], what: &str) -> Result<Value, End> { json::read(b).map(|v| v.0).ok_or_else(|| End::Failed(format!("{what} returned an unreadable response."))) }
fn bytes(v: Option<&Value>, what: &str) -> Result<Vec<u8>, End> { v.and_then(Value::as_str).and_then(|t| B64.decode(t.trim()).ok()).filter(|b| !b.is_empty()).ok_or_else(|| End::Failed(format!("{what} finished without a result."))) }
fn n(v: Option<&Value>) -> Option<i64> { json::number(v).map(|n| n as i64) }

pub async fn make(d: &Data, job: &Job, ask: Value, at: &At, model: &str, p: &Progress, stop: &CancellationToken) -> End {
    let r = match job.kind.as_str() {
        "img_gen" | "vid_gen" => picture(job, &ask, at, model, p, stop).await,
        "upscale" => upscale(d, &ask, at, stop).await,
        "voice" => voice(&ask, at, model, stop).await,
        "music" => song(&ask, at, model, p, stop).await,
        k => Err(End::Failed(format!("This version of Northstar can't create \"{k}\"."))),
    };
    r.map_or_else(|e| e, End::Made)
}
type Got = Result<Vec<Made>, End>;

async fn picture(job: &Job, ask: &Value, at: &At, model: &str, p: &Progress, stop: &CancellationToken) -> Got {
    const WHAT: &str = "The image engine";
    let (code, b) = at.ask(Method::POST, &format!("/sdcpp/v1/{}", job.kind), Some(ask), SILENT).await.map_err(|e| End::Hangs(format!("{WHAT} did not accept the job ({e}).")))?;
    if !code.is_success() { return Err(refused(WHAT, code, &b)); }
    let id = json::text(read(&b, WHAT)?.get("id")).to_string();
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b)) { return Err(End::Failed(format!("{WHAT} returned no job ID."))); }
    let (mut heard, mut begun, mut face, mut stopping) = (Instant::now(), None, None, None::<Instant>);
    let mut pace = Pace::default();
    let done = loop {
        let wait = tokio::time::sleep(Duration::from_millis(400));
        if stopping.is_none() { tokio::select! { () = wait => {} () = stop.cancelled() => {} } } else { wait.await; }
        if stop.is_cancelled() && stopping.is_none() { stopping = Some(Instant::now()); let _ = at.ask(Method::POST, &format!("/sdcpp/v1/jobs/{id}/cancel"), Some(&json!({})), LET_GO).await; }
        if stopping.is_some_and(|t| t.elapsed() > LET_GO) { return Err(End::Stopped { clean: false }); }
        let v = match at.ask(Method::GET, &format!("/sdcpp/v1/jobs/{id}"), None, SILENT.min(Duration::from_secs(20))).await {
            Ok((StatusCode::OK, b)) => { heard = Instant::now(); read(&b, WHAT)? }
            Ok((StatusCode::NOT_FOUND | StatusCode::GONE, _)) => return Err(if stopping.is_some() { End::Stopped { clean: true } } else { End::Failed(format!("{WHAT} no longer has this job.")) }),
            _ if heard.elapsed() > SILENT => return Err(End::Hangs(format!("{WHAT} stopped answering."))),
            _ => continue,
        };
        let state = json::text(v.get("status"));
        if state == "generating" && begun.is_none() { begun = Some(Instant::now()); }
        if let Some(b) = v.get("preview").and_then(|p| p.get("b64_json")).and_then(Value::as_str) { face = Some(b.to_string()); say(p, "preview", json!({ "b64_json": b })); }
        if let Some(s) = v.get("progress").filter(|s| !s.is_null()) { say(p, "progress", s.clone()); }
        let step = v.get("progress").filter(|s| json::text(s.get("stage")) == "sampling").and_then(|s| Some((json::number(s.get("completed"))?, json::number(s.get("total"))?)));
        say(p, "left", step.and_then(|(done, of)| pace.left(done, of, Instant::now())));
        match state {
            "completed" => break v,
            "cancelled" => return Err(End::Stopped { clean: true }),
            "failed" => return Err(if stopping.is_some() { End::Stopped { clean: true } } else { End::Failed(plain(WHAT, &words(json::write(&v).as_bytes()))) }),
            _ => {}
        }
    };
    if stopping.is_some() { return Err(End::Stopped { clean: true }); }
    let ms = match (n(done.get("started")), n(done.get("completed"))) { (Some(a), Some(b)) if a > 0 && b > a => b - a, _ => begun.map_or(0, |b| b.elapsed().as_millis() as i64) };
    let result = done.get("result").ok_or_else(|| End::Failed(format!("{WHAT} finished without a result.")))?;
    let meta = |k: &str| job.body.get("meta").and_then(|m| m.get(k)).filter(|v| !v.is_null() && v.as_str() != Some("")).cloned();
    let label = |other: Option<&Value>| meta("model").unwrap_or_else(|| if model.is_empty() { other.cloned().unwrap_or_default() } else { model.into() });
    let sample = |k: &str| ask.get("sample_params").and_then(|s| s.get(k));
    let mut out = Vec::new();
    if job.kind == "vid_gen" {
        let format = json::text(result.get("output_format"));
        let format = if format.is_empty() { "webm" } else { format };
        let (fps, frames) = (json::number(result.get("fps")).unwrap_or(0.0), json::number(result.get("frame_count")).unwrap_or(0.0));
        let e = json!({ "kind": "video", "mime": result.get("mime_type"), "prompt": ask.get("prompt"), "width": n(ask.get("width")), "height": n(ask.get("height")), "seed": seed(ask.get("seed")), "steps": n(sample("sample_steps")), "fps": fps, "frames": frames as i64, "duration": if fps > 0.0 { (frames / fps * 100.0).round() / 100.0 } else { 0.0 }, "model": label(None), "parent": meta("parent"), "format": format, "ms": ms });
        out.push(Made { bytes: bytes(result.get("b64_json"), WHAT)?, ext: format.into(), entry: object(e), face: face.and_then(|f| B64.decode(f).ok()) });
        return Ok(out);
    }
    let format = json::text(result.get("output_format"));
    let format = if format.is_empty() { "png" } else { format };
    for i in result.get("images").and_then(Value::as_array).into_iter().flatten() {
        let info = i.get("generation_info").unwrap_or(&Value::Null);
        let own = |k: &str| info.get(k).filter(|v| !v.is_null()).or_else(|| ask.get(k));
        let used = |k: &str| info.get("sample_params").and_then(|s| s.get(k));
        let b = bytes(i.get("b64_json"), WHAT)?;
        let e = json!({ "kind": "image", "prompt": own("prompt"), "width": n(own("width")), "height": n(own("height")), "seed": seed(own("seed")), "steps": n(used("sample_steps").or_else(|| sample("sample_steps"))), "sampler": used("sample_method"), "model": label(info.get("models").and_then(|m| m.get("diffusion_model"))), "mode": meta("mode").unwrap_or_else(|| "create".into()), "parent": meta("parent"), "format": format, "ms": ms });
        out.push(Made { face: Some(b.clone()), bytes: b, ext: if format == "jpeg" { "jpg".into() } else { format.into() }, entry: object(e) });
    }
    if out.is_empty() { return Err(End::Failed(format!("{WHAT} finished without an image."))); }
    Ok(out)
}
/// The gallery keeps seeds as text: some are longer than a browser can count.
fn seed(v: Option<&Value>) -> Value { match v { Some(Value::String(s)) => s.clone().into(), Some(Value::Number(n)) => n.to_string().into(), _ => "".into() } }
fn object(v: Value) -> Map<String, Value> { if let Value::Object(o) = v { o } else { Map::new() } }

async fn upscale(d: &Data, ask: &Value, at: &At, stop: &CancellationToken) -> Got {
    const WHAT: &str = "The upscaler";
    let src = ask.get("source").cloned().unwrap_or_default();
    let rel = json::text(src.get("file"));
    let path = crate::files::inside(&d.places.pictures, rel).ok_or_else(|| End::Failed("The image to upscale is not in your Studio folder.".into()))?;
    let b = match read_file(&path) { Ok(Some(b)) => b, Ok(None) => return Err(End::Failed("The image to upscale no longer exists.".into())), Err(e) => return Err(End::Failed(format!("The image to upscale can't be read: {e}."))) };
    let mut body = json!({ "image": format!("data:{};base64,{}", crate::files::kind(&path), B64.encode(b)), "repeats": n(ask.get("repeats")).unwrap_or(1).clamp(1, 2), "output_format": "png" });
    let with = json::text(ask.get("upscaler"));
    if !with.is_empty() && let Some(o) = body.as_object_mut() { o.insert("upscaler".into(), with.into()); }
    let t = Instant::now();
    let v = read(&whole(at, "/sdcpp/v1/upscale", &body, WHAT, UPSCALE, stop).await?, WHAT)?;
    let ms = t.elapsed().as_millis() as i64;
    let b = bytes(v.get("images").and_then(|i| i.get(0)).and_then(|i| i.get("b64_json")), WHAT)?;
    let times = n(v.get("scale")).unwrap_or(4) * n(v.get("repeats")).unwrap_or(1);
    let e = json!({ "kind": "image", "prompt": json::text(src.get("prompt")), "width": n(v.get("width")), "height": n(v.get("height")), "seed": seed(src.get("seed")), "steps": src.get("steps"), "model": format!("{} {times}x", if with.is_empty() { "Real-ESRGAN" } else { with }), "mode": "upscale", "parent": gallery::id(&src), "format": "png", "ms": ms });
    Ok(vec![Made { face: Some(b.clone()), bytes: b, ext: "png".into(), entry: object(e) }])
}
async fn voice(ask: &Value, at: &At, model: &str, stop: &CancellationToken) -> Got {
    const WHAT: &str = "The voice engine";
    let who = json::text(ask.get("voice"));
    let v = read(&whole(at, "/tts", ask, WHAT, speech(json::text(ask.get("text"))), stop).await?, WHAT)?;
    let ms = n(v.get("ms")).unwrap_or(0);
    let e = json!({ "kind": "voice", "mime": "audio/wav", "prompt": json::text(ask.get("text")), "voice": if who.is_empty() { "Default" } else { who }, "duration": v.get("seconds"), "model": model, "format": "wav", "ms": ms });
    Ok(vec![Made { bytes: bytes(v.get("wav"), WHAT)?, ext: "wav".into(), entry: object(e), face: None }])
}
async fn song(ask: &Value, at: &At, model: &str, p: &Progress, stop: &CancellationToken) -> Got {
    const WHAT: &str = "The music engine";
    let t = Instant::now();
    let mut body = ask.get("body").cloned().unwrap_or_default();
    let wants = |k: &str| json::text(ask.get("body").and_then(|b| b.get(k))).to_string();
    if json::yes(ask.get("write_lyrics")) {
        // ACE-Step's own writer turns the style into a description, words, speed and key. Only the length stays the person's.
        say(p, "stage", "writing");
        let long = n(body.get("audio_duration")).unwrap_or(60);
        let v = read(&whole(at, "/v1/create_sample", &json!({ "query": format!("{} (a {long}-second song)", wants("prompt")), "instrumental": false, "vocal_language": "en" }), WHAT, LYRICS, stop).await?, WHAT)?;
        let s = v.get("data").unwrap_or(&Value::Null);
        if json::text(s.get("lyrics")).is_empty() { return Err(End::Failed(format!("{WHAT} could not generate lyrics. Last error: {}", words(json::write(&v).as_bytes()).chars().take(120).collect::<String>()))); }
        if let Some(o) = body.as_object_mut() { for (from, to) in [("caption", "prompt"), ("lyrics", "lyrics"), ("bpm", "bpm"), ("keyscale", "key_scale"), ("timesignature", "time_signature")] { if let Some(v) = s.get(from).filter(|v| json::yes(Some(v))) { o.insert(to.into(), v.clone()); } } }
    }
    say(p, "stage", "composing");
    // Stopped while it takes the song: it may be composing already, and it has no way to stop in the middle. Its engine goes then.
    let taken = whole(at, "/release_task", &body, WHAT, LYRICS, stop).await.map_err(|e| if let End::Stopped { .. } = e { End::Stopped { clean: false } } else { e })?;
    let v = read(&taken, WHAT)?;
    let id = json::text(v.get("data").and_then(|d| d.get("task_id"))).to_string();
    if id.is_empty() { return Err(End::Failed(format!("{WHAT} did not accept the song. Last error: {}", words(json::write(&v).as_bytes())))); }
    let mut heard = Instant::now();
    let first = loop {
        tokio::select! { () = tokio::time::sleep(Duration::from_millis(1000)) => {} () = stop.cancelled() => return Err(End::Stopped { clean: false }) }
        let b = match at.ask(Method::POST, "/query_result", Some(&json!({ "task_id_list": [id] })), Duration::from_secs(30)).await { Ok((StatusCode::OK, b)) => { heard = Instant::now(); b } _ if heard.elapsed() > SILENT => return Err(End::Hangs(format!("{WHAT} stopped answering."))), _ => continue };
        let v = read(&b, WHAT)?;
        let Some(i) = v.get("data").and_then(|d| d.get(0)) else { continue };
        match n(i.get("status")) {
            Some(1) => { let r = i.get("result").cloned().unwrap_or_default(); let r = match r { Value::String(t) => read(t.as_bytes(), WHAT)?, r => r }; break r.get(0).cloned().unwrap_or(r); }
            Some(2) => return Err(End::Failed(plain(WHAT, &words(json::write(i.get("result").unwrap_or(&Value::Null)).as_bytes())))),
            _ => if let Some(t) = i.get("progress_text").and_then(Value::as_str) { say(p, "text", t); },
        }
    };
    let url = json::text(first.get("file"));
    if !url.starts_with('/') || url.starts_with("//") { return Err(End::Failed(format!("{WHAT} finished without a song. Details are in its log (music-server.log)."))); }
    let b = match at.ask(Method::GET, url, None, Duration::from_secs(120)).await { Ok((StatusCode::OK, b)) if !b.is_empty() => b.to_vec(), Ok((c, b)) => return Err(refused(WHAT, c, &b)), Err(e) => return Err(End::Hangs(format!("{WHAT} did not return the song ({e})."))) };
    let ext = url.rsplit('.').next().map(|e| e.split('&').next().unwrap_or(e)).filter(|e| (3..=4).contains(&e.len()) && e.bytes().all(|b| b.is_ascii_alphanumeric())).unwrap_or("mp3").to_ascii_lowercase();
    let m = first.get("metas").unwrap_or(&Value::Null);
    let or = |v: Option<&Value>, other: Value| v.filter(|v| json::yes(Some(v))).cloned().unwrap_or(other);
    let ms = t.elapsed().as_millis() as i64;
    let e = json!({ "kind": "music", "mime": if ext == "mp3" { "audio/mpeg".to_string() } else { format!("audio/{ext}") }, "prompt": wants("prompt"), "caption": json::text(first.get("prompt")), "lyrics": or(first.get("lyrics"), or(body.get("lyrics"), "".into())), "duration": or(m.get("duration"), or(body.get("audio_duration"), 0.into())), "bpm": m.get("bpm"), "key": json::text(m.get("keyscale")), "seed": json::text(first.get("seed_value")), "model": model, "format": ext, "ms": ms });
    Ok(vec![Made { bytes: b, ext, entry: object(e), face: None }])
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    #[test]
    fn the_time_left_is_measured_on_the_job_itself() {
        let (mut p, t) = (Pace::default(), Instant::now());
        let at = |s: u64| t + Duration::from_secs(s);
        assert_eq!((p.left(0.0, 20.0, at(0)), p.left(1.0, 20.0, at(60))), (None, None), "the first step took a minute: it says nothing about the others");
        assert_eq!((p.left(2.0, 20.0, at(63)), p.left(2.0, 20.0, at(65))), (None, None), "one step isn't enough");
        assert_eq!(p.left(3.0, 20.0, at(66)), Some(51), "3 seconds a step, 17 to go");
        assert_eq!((p.left(3.0, 20.0, at(68)), p.left(3.0, 20.0, at(900))), (Some(49), Some(0)), "it goes down between two steps, and not below nothing");
        assert_eq!(p.left(5.0, 20.0, at(74)), Some(53), "slower since: 14 seconds for four steps, 15 to go");
        assert_eq!(p.left(20.0, 20.0, at(120)), None, "the steps are done: what follows is not measured");
        assert_eq!((p.left(1.0, 20.0, at(121)), p.left(2.0, 20.0, at(122)), p.left(3.0, 20.0, at(123))), (None, None, Some(17)), "the next picture is measured anew");
        assert_eq!(p.left(1.0, 8.0, at(124)), None, "and so is a pass with other steps");
    }
}
