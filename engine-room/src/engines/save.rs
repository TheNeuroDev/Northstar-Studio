//! From what an engine made to an entry in the gallery. The names and contents of all files are written down in the store before the
//! first one is written, and the entry goes in together with "done": a crash at any point leaves no half picture and no second one.
use crate::{data::{Data, Fault, Res, at, disk_is_full, jobs::{Job, State}, now}, files, platform};
use serde_json::{Map, Value, json};
use std::{io::Write, path::Path};

/// One thing that was made.
pub struct Made { pub bytes: Vec<u8>, pub ext: String, pub entry: Map<String, Value>, /// The picture to make the small one from. None: it has none (a song).
    pub face: Option<Vec<u8>> }

/// Today's look for a small picture: the long side 640, JPEG.
fn small(picture: &[u8]) -> Option<Vec<u8>> {
    let mut r = image::ImageReader::new(std::io::Cursor::new(picture)).with_guessed_format().ok()?;
    r.limits(image::Limits::default());
    let i = r.decode().ok()?;
    let i = if i.width().max(i.height()) > 640 { i.resize(640, 640, image::imageops::FilterType::CatmullRom) } else { i };
    let mut o = Vec::new();
    i.to_rgb8().write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut o, 84)).ok()?;
    Some(o)
}
/// 2026-12/20261230-091500-<mark>.png: today's way of naming. The mark comes from the job, so no two jobs ever want the same name.
fn name(mark: &str, ext: &str) -> String {
    let t = platform::local(now());
    let ext: String = ext.chars().filter(char::is_ascii_alphanumeric).take(5).collect();
    format!("{:04}-{:02}/{:04}{:02}{:02}-{:02}{:02}{:02}-{mark}.{ext}", t.year, t.month, t.year, t.month, t.day, t.hour, t.minute, t.second)
}
fn write(p: &Path, b: &[u8]) -> Res<()> {
    if let Some(d) = p.parent() { at(d, std::fs::create_dir_all(d))?; }
    at(p, std::fs::File::create_new(p).and_then(|mut f| { f.write_all(b)?; f.sync_all() }))
}
/// The sentence for the person when something could not be saved.
pub fn trouble(e: &Fault) -> String {
    if disk_is_full(e) { "Your computer's disk is full, so this could not be saved. Make room and press Generate again.".into() } else { "This was made, but it could not be saved. Is the drive with your Studio folder on? The log (front-door.log) says more.".into() }
}
/// None: the job was stopped meanwhile.
pub fn keep(d: &Data, job: &Job, made: Vec<Made>) -> Res<Result<Option<Job>, Fault>> {
    let mark = crate::sha256_hex(job.id.as_bytes()).chars().take(12).collect::<String>(); // a page may give two jobs names that begin the same
    let (mut todo, mut entries) = (Vec::new(), Vec::new());
    for (i, m) in made.into_iter().enumerate() {
        let rel = name(&format!("{mark}-{i}"), &m.ext);
        let thumb = m.face.as_deref().and_then(small).map(|b| (format!(".thumbs/{rel}.jpg"), b));
        let mut e = Map::new();
        e.insert("id".into(), format!("{}-{i}", job.id).into());
        e.insert("job".into(), job.id.clone().into());
        for (k, v) in m.entry { e.insert(k, v); }
        e.insert("file".into(), rel.clone().into());
        if m.face.is_some() { e.insert("thumb".into(), thumb.as_ref().map(|(t, _)| t.clone()).or((e.get("kind") == Some(&json!("image"))).then(|| rel.clone())).into()); }
        e.insert("bytes".into(), m.bytes.len().into());
        e.insert("created".into(), now().into());
        entries.push(Value::Object(e));
        todo.push((rel, m.bytes));
        todo.extend(thumb);
    }
    if todo.is_empty() { return Ok(Err(Fault("the engine made nothing".into()))); }
    let list: Vec<Value> = todo.iter().map(|(rel, b)| json!({ "rel": rel, "hash": crate::sha256_hex(b) })).collect();
    if d.move_job(&job.id, State::Saving, |j| { j.body.insert("files".into(), list.into()); j.body.insert("entries".into(), entries.clone().into()); })?.is_none() { return Ok(Ok(None)); }
    for (n, (rel, b)) in todo.iter().enumerate() {
        let r = files::inside(&d.places.pictures, rel).ok_or_else(|| Fault(format!("{rel} is no name for a file"))).and_then(|p| write(&p, b));
        if let Err(e) = r { for (rel, _) in todo.iter().take(n + 1) { if let Some(p) = files::inside(&d.places.pictures, rel) { let _ = std::fs::remove_file(p); } } return Ok(Err(e)); }
    }
    d.job_done(&job.id, &entries).map(Ok)
}
