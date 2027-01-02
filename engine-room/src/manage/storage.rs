//! Storage: every disk that Northstar uses, and what takes room there (GET /api/v1/manage/storage). Adding up the folders takes minutes on
//! a full computer, so nobody waits for it: one count goes on beside, and until it is done the last numbers stand. They are kept in
//! Engine\manage\storage.json, so the page has them at once after a restart too.
use super::{Ask, Said, no};
use crate::{Door, data::{Places, chats::write_whole, json, now}, log, models::{files::{below, code_folder}, folder}, platform};
use serde_json::{Map, Value, json};
use std::{collections::BTreeMap, path::{Path, PathBuf}, sync::{Arc, Mutex}, time::{Duration, Instant}};

/// Older numbers are counted again when somebody opens the page.
const OLD: i64 = 10 * 60_000;

/// Key, name, the section of the page where you can do something about it. In the order of the page.
const KINDS: [(&str, &str, &str); 11] = [
    ("studio", "Your creations", "gallery"), ("chats", "Chats and memory", "chat"), ("code", "Code projects", "code"), ("models", "Chat and Code models", "models"), ("image-models", "Image and video models", "models"),
    ("sound-models", "Voice, Music and Clip models", "models"), ("features", "Features", ""), ("deleted", "Recently deleted", ""), ("copies", "Copies and backups", ""), ("logs", "Logs", ""), ("northstar", "Northstar itself", ""),
];
/// A folder that belongs to one kind, with all below it that no other line here names.
struct Spot { dir: PathBuf, kind: &'static str }
/// The first line of a kind is the folder that the page shows for it.
fn spots(root: &Path, p: &Places) -> Vec<Spot> {
    let at = |k| folder(root, k).unwrap_or_default();
    let l = |kind, dirs: Vec<PathBuf>| dirs.into_iter().map(move |dir| Spot { dir, kind });
    let beside: Vec<PathBuf> = crate::data::list(root).unwrap_or_default().into_iter().filter(|d| d.is_dir() && ["llama.cpp", "sd"].iter().any(|n| d.file_name().unwrap_or_default().to_string_lossy().starts_with(n))).collect(); // an engine's older version stays beside it
    l("studio", vec![p.pictures.clone(), p.studio.clone(), p.voices.clone()]).chain(l("chats", vec![p.data.clone(), p.chats.clone()])).chain(l("code", vec![code_folder(root)])).chain(l("models", vec![at("llm")])).chain(l("image-models", vec![at("image")]))
        .chain(l("sound-models", vec![at("voice"), at("music"), root.join("audio").join("stt"), root.join("audio").join("tts"), root.join("clip").join("hf")]))
        .chain(l("features", [vec![root.join("tools"), root.join("audio"), root.join("clip"), root.join("cad"), root.join("install")], beside].concat()))
        .chain(l("deleted", vec![p.pictures.join(".trash"), p.studio.join(".trash"), p.chats.join(".trash")])).chain(l("copies", vec![p.data.join("backups"), p.data.join("before"), root.join("archive")]))
        .chain(l("logs", vec![root.join("logs")])).chain(l("northstar", vec![root.to_path_buf()])).collect()
}

/// What was counted. `ours`: by disk, as the system calls it. `parts`: each feature's own folders, whatever kind their files are.
#[derive(Clone, Default, PartialEq, Debug)]
struct Tally { at: i64, kinds: BTreeMap<String, (u64, u64)>, ours: BTreeMap<String, u64>, parts: BTreeMap<String, u64> }
impl Tally {
    fn write(&self) -> Value { json!({ "counted": self.at, "kinds": self.kinds.iter().map(|(k, (b, n))| (k.clone(), json!({ "bytes": b, "files": n }))).collect::<Map<_, _>>(), "ours": self.ours, "parts": self.parts }) }
    fn read(v: &Value) -> Option<Tally> {
        let n = |v: Option<&Value>| json::number(v).map(|n| n.max(0.0) as u64);
        let all = |k: &str| v.get(k).and_then(Value::as_object).cloned().unwrap_or_default();
        Some(Tally { at: json::number(v.get("counted"))? as i64, kinds: all("kinds").iter().filter_map(|(k, v)| Some((k.clone(), (n(v.get("bytes"))?, n(v.get("files"))?)))).collect(), ours: all("ours").iter().filter_map(|(k, v)| Some((k.clone(), n(Some(v))?))).collect(), parts: all("parts").iter().filter_map(|(k, v)| Some((k.clone(), n(Some(v))?))).collect() })
    }
}
#[derive(Default)]
pub struct Sizes(Mutex<State>);
#[derive(Default)]
struct State { read: bool, last: Option<Tally>, counting: bool, /// Something big came or went since.
    old: bool }
impl Sizes {
    /// So much a feature takes. None: nobody has counted it yet.
    pub fn part(&self, key: &str) -> Option<u64> { self.0.lock().ok()?.last.as_ref()?.parts.get(key).copied() }
    fn last(&self) -> (Option<Tally>, bool) { self.0.lock().map(|s| (s.last.clone(), s.counting)).unwrap_or_default() }
}
fn file(root: &Path) -> PathBuf { root.join("manage").join("storage.json") }
/// The numbers of before the restart. Once.
fn remember(door: &Door) {
    let Ok(mut s) = door.manage.sizes.0.lock() else { return };
    if std::mem::replace(&mut s.read, true) { return; }
    s.last = std::fs::read(file(&door.settings.root)).ok().and_then(|b| json::read(&b)).and_then(|v| Tally::read(&v.0));
}

/// The real place of each: a folder behind a link is counted once, where it really is.
fn walk(root: &Path, spots: &[Spot], mut tell: impl FnMut(&Tally)) -> Tally {
    let real: Vec<(PathBuf, &str)> = { let mut l: Vec<(PathBuf, &str)> = Vec::new(); for s in spots { if let Ok(d) = std::fs::canonicalize(&s.dir) && !l.iter().any(|(x, _)| *x == d) { l.push((d, s.kind)); } } l };
    let mut parts: Vec<(PathBuf, &str)> = super::parts::ALL.iter().flat_map(|f| f.dirs.iter().filter_map(|d| Some((std::fs::canonicalize(root.join(d)).ok()?, f.key)))).collect();
    // What lies in a feature's folder but stays when it goes: the models you picked for it.
    parts.extend(["audio/voice/models", "audio/ace-step/checkpoints"].iter().filter_map(|d| Some((std::fs::canonicalize(root.join(d)).ok()?, ""))));
    parts.sort_by_key(|p| std::cmp::Reverse(p.0.components().count()));
    let mut t = Tally { at: now(), kinds: KINDS.iter().map(|k| (k.0.to_string(), (0, 0))).collect(), parts: super::parts::ALL.iter().map(|f| (f.key.to_string(), 0)).collect(), ..Tally::default() };
    let mut told = Instant::now();
    for (top, _) in real.iter().filter(|(d, _)| !real.iter().any(|(o, _)| o != d && d.starts_with(o))) {
        let disk = disk_of(top).map(|d| d.0).unwrap_or_default();
        // All files of a folder are of one kind, and come one after the other.
        let mut here: (PathBuf, &str, Option<&str>) = Default::default();
        below(top, &mut |p, m| {
            let dir = p.parent().unwrap_or(p);
            if here.0 != dir { here = (dir.into(), real.iter().filter(|(d, _)| dir.starts_with(d)).max_by_key(|(d, _)| d.components().count()).map_or("northstar", |d| d.1), parts.iter().find(|(d, _)| dir.starts_with(d)).map(|d| d.1)); }
            let b = m.len();
            let e = t.kinds.entry(here.1.into()).or_default();
            e.0 += b;
            e.1 += 1;
            *t.ours.entry(disk.clone()).or_default() += b;
            if let Some(k) = here.2.filter(|k| !k.is_empty()) { *t.parts.entry(k.into()).or_default() += b; }
            if told.elapsed() > Duration::from_millis(700) { told = Instant::now(); tell(&t); }
        });
    }
    t
}

/// Windows writes the real place of a folder with a sign in front of it, and its disk then too.
fn disk_of(p: &Path) -> Option<(String, u64, u64)> { platform::disk(&std::fs::canonicalize(p).unwrap_or_else(|_| p.into())).map(|d| (match d.0.strip_prefix("\\\\?\\") { Some(t) if t.contains(':') => t.into(), _ => d.0 }, d.1, d.2)) }
/// A disk that Northstar uses, however many of its folders are there.
pub struct Disk { id: String, pub name: String, pub free: u64, pub total: u64 }
fn known(l: &[Spot]) -> Vec<Disk> {
    let mut out: Vec<Disk> = Vec::new();
    for s in l {
        let Some((id, free, total)) = disk_of(&s.dir) else { continue };
        if out.iter().any(|d| d.id == id) { continue; }
        // "c:\" is C:, a disk without a letter just the computer's.
        let name = if id.contains(':') { id.trim_end_matches('\\').to_uppercase() } else if out.is_empty() { "This computer".into() } else { format!("Disk {}", out.len() + 1) };
        out.push(Disk { id, name, free, total });
    }
    out
}
pub fn disks(door: &Door) -> Vec<Disk> { door.data.as_ref().map(|d| known(&spots(&door.settings.root, &d.places))).unwrap_or_default() }

/// How it stands: with the numbers of the last count, or of the one that goes on when there was none.
fn stands(root: &Path, p: &Places, t: Option<&Tally>, counted: bool, counting: bool) -> Value {
    let l = spots(root, p);
    let disks = known(&l);
    let kinds: Vec<Value> = KINDS.iter().filter_map(|(key, name, open)| {
        let (bytes, files) = t.and_then(|t| t.kinds.get(*key)).copied().unwrap_or_default();
        let at = &l.iter().find(|s| s.kind == *key)?.dir;
        let on = disk_of(at).and_then(|d| disks.iter().find(|x| x.id == d.0)).map_or("", |d| d.name.as_str());
        Some(json!({ "key": key, "name": name, "bytes": bytes, "files": files, "path": at.display().to_string(), "disk": on, "open": open }))
    }).collect();
    json!({ "disks": disks.iter().map(|d| json!({ "name": d.name, "total": d.total, "free": d.free, "ours": t.and_then(|t| t.ours.get(&d.id)).copied().unwrap_or(0) })).collect::<Vec<_>>(), "kinds": kinds, "counted": t.filter(|_| counted).map(|t| t.at), "counting": counting })
}
async fn told(door: &Arc<Door>) -> Value {
    let d = door.clone();
    tokio::task::spawn_blocking(move || { let (last, counting) = d.manage.sizes.last(); d.data.as_ref().map_or(Value::Null, |x| stands(&d.settings.root, &x.places, last.as_ref(), last.is_some(), counting)) }).await.unwrap_or_default()
}
/// Counts beside, one at a time. Every open page sees that it goes on, and the new numbers at its end.
fn count(door: &Arc<Door>) {
    let Some(data) = door.data.clone() else { return };
    { let Ok(mut s) = door.manage.sizes.0.lock() else { return }; if std::mem::replace(&mut s.counting, true) { return; } s.old = false; }
    let d = door.clone();
    tokio::spawn(async move {
        d.manage.works(&d.live, "storage", told(&d).await);
        let e = d.clone();
        let t = tokio::task::spawn_blocking(move || {
            let (root, none) = (&e.settings.root, e.manage.sizes.last().0.is_none());
            let since = Instant::now();
            let t = walk(root, &spots(root, &data.places), |t| if none && e.live.watched() { e.manage.works(&e.live, "storage", stands(root, &data.places, Some(t), false, true)); });
            if let Err(f) = write_whole(&file(root), json::write(&t.write()).as_bytes()) { log::line(&format!("manage\\storage.json: {f}")); }
            if since.elapsed() > Duration::from_secs(60) { log::line(&format!("counting the storage took {} s", since.elapsed().as_secs())); }
            t
        }).await.ok();
        if let Ok(mut s) = d.manage.sizes.0.lock() { s.counting = false; if t.is_some() { s.last = t; } }
        d.manage.works(&d.live, "storage", told(&d).await);
        if d.live.watched() && d.manage.sizes.0.lock().is_ok_and(|s| s.old) { return count(&d); } // something came or went meanwhile
        // The end is told long enough for every page to hear it; then nothing goes on any more.
        tokio::time::sleep(Duration::from_secs(5)).await;
        if !d.manage.sizes.last().1 { d.manage.works(&d.live, "storage", Value::Null); }
    });
}
/// A first count, for whoever needs a number from here.
pub fn first(door: &Arc<Door>) { remember(door); if door.manage.sizes.0.lock().is_ok_and(|s| s.last.is_none()) { count(door); } }
/// Something big came or went: counted again at once when somebody looks, else when the page is opened.
pub fn changed(door: &Arc<Door>) {
    if let Ok(mut s) = door.manage.sizes.0.lock() { s.old = true; }
    if door.live.watched() { count(door); }
}

pub async fn answer(door: &Arc<Door>, ask: &Ask<'_>) -> Said {
    if ask.path != "storage" { return Err(no(404, "not found")); }
    let d = door.clone();
    let _ = tokio::task::spawn_blocking(move || remember(&d)).await;
    if ask.post {
        match ask.text("do") {
            "count" => count(door),
            "empty" => {
                let Some(d) = door.data.clone() else { return Err(no(404, "not found")) };
                let r = tokio::task::spawn_blocking(move || d.empty_deleted()).await.map_err(|e| e.to_string()).and_then(|r| r.map_err(|f| f.0));
                changed(door);
                count(door);
                match r {
                    Ok((n, 0)) => log::line(&format!("recently deleted was emptied: {n}")),
                    Ok((_, left)) => return Err(no(409, format!("{left} of them could not be deleted, because another program uses a file. Close it and try again."))),
                    Err(e) => { log::line(&format!("recently deleted: {e}")); return Err(no(500, "That didn't work. What could not be deleted is still in Recently deleted.")); }
                }
            }
            _ => return Err(no(400, "use: count or empty")),
        }
    } else if door.manage.sizes.0.lock().is_ok_and(|s| s.old || s.last.as_ref().is_none_or(|t| !(0..OLD).contains(&(now() - t.at)))) { count(door); }
    Ok(told(door).await)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;
    use crate::data::tests::{Home, home};
    fn made() -> Home {
        let h = home();
        for (f, n) in [("Studio/2026/a.png", 1000), ("Studio/.trash/b.png", 300), ("Chats/c_1.json", 40), ("Chats/.trash/c_2.json", 5), ("Data/northstar.db", 700), ("Data/attachments/ab/x", 60), ("Data/backups/northstar-1.db", 650), ("Data/before/1-way-back/x", 9), ("Code/demo/main.py", 21), ("Code/demo/node_modules/x/y.js", 22),
            ("Engine/models/big.gguf", 90_000), ("Engine/image-models/vae/v.gguf", 8_000), ("Engine/audio/voice/models/turbo/m.pt", 3_000), ("Engine/audio/voice/.venv/x.dll", 2_000), ("Engine/audio/voices/me.wav", 11), ("Engine/audio/stt/p.onnx", 70), ("Engine/clip/hf/hub/w.bin", 500), ("Engine/clip/.venv/y", 400), ("Engine/llama.cpp/llama-server", 1_500), ("Engine/llama.cpp.before/llama-server", 1_400),
            ("Engine/tools/uv/uv", 30), ("Engine/logs/a.log", 12), ("Engine/web/index.html", 13), ("Engine/archive/deploy-1/x", 14), ("Elsewhere/huge", 1_000_000)] { h.write(f, vec![b'x'; n]); }
        h
    }
    fn counted(h: &Home) -> Tally { let root = h.0.join("Engine"); walk(&root, &spots(&root, &h.places()), |_| {}) }
    #[test]
    fn every_file_counts_once_and_as_what_it_is() {
        let h = made();
        let t = counted(&h);
        let of = |k: &str| t.kinds[k].0;
        assert_eq!(["studio", "chats", "code", "models", "image-models", "sound-models", "features", "deleted", "copies", "logs", "northstar"].map(of), [1011, 800, 43, 90_000, 8_000, 3_570, 5_330, 305, 673, 12, 13]);
        assert_eq!(t.kinds["code"].1, 2);
        assert_eq!((t.parts["voice"], t.parts["clip"], t.parts["llm"], t.parts["music"]), (2_070, 900, 1_500, 0), "a feature without the models you picked for it: they stay");
        assert_eq!(t.ours.values().sum::<u64>(), t.kinds.values().map(|k| k.0).sum::<u64>(), "the bar and the list say the same");
        assert_eq!(Tally::read(&json::read(json::write(&t.write()).as_bytes()).unwrap().0).unwrap(), t);
        assert!(Tally::read(&json!({})).is_none() && Tally::read(&json!([])).is_none());
        let v = stands(&h.0.join("Engine"), &h.places(), Some(&t), true, false);
        let d = &v["disks"][0];
        assert!(v["disks"].as_array().unwrap().len() == 1 && d["total"].as_u64() > d["free"].as_u64() && d["ours"] == json!(t.ours.values().sum::<u64>()));
        let row = v["kinds"].as_array().unwrap().iter().find(|k| k["key"] == "models").unwrap().clone();
        assert_eq!((&row["bytes"], &row["files"], &row["open"], &row["disk"]), (&json!(90_000), &json!(1), &json!("models"), &d["name"]));
        assert!(row["path"].as_str().unwrap().ends_with("models"));
    }
    #[cfg(unix)]
    #[test]
    fn a_folder_behind_a_link_counts_once_and_a_link_inside_never() {
        let h = made();
        std::fs::rename(h.0.join("Code"), h.0.join("Real code")).unwrap();
        std::os::unix::fs::symlink(h.0.join("Real code"), h.0.join("Code")).unwrap();
        std::os::unix::fs::symlink(h.0.join("Elsewhere"), h.0.join("Studio/way out")).unwrap();
        std::os::unix::fs::symlink(h.0.join("Real code"), h.0.join("Studio/twice")).unwrap();
        let t = counted(&h);
        assert_eq!((t.kinds["code"].0, t.kinds["studio"].0), (43, 1011));
    }
    #[test]
    fn deleted_for_good_when_you_say_so() {
        let h = made();
        std::fs::remove_file(h.0.join("Data/northstar.db")).unwrap(); // a real one takes its place
        std::fs::remove_dir_all(h.0.join("Data/backups")).unwrap();
        let d = h.open();
        d.save_chat(json!({ "id": "c_goodbye01", "title": "made up", "messages": [{ "role": "user", "text": "hello" }], "updated": now() }).to_string().as_bytes()).unwrap();
        d.save_chat(json!({ "id": "c_staying01", "title": "stays", "messages": [{ "role": "user", "text": "hello" }], "updated": now() }).to_string().as_bytes()).unwrap();
        d.delete_chats(&["c_goodbye01".into()]).unwrap();
        assert_eq!((d.prune().unwrap(), d.deleted().unwrap().as_array().unwrap().len()), (0, 1), "by itself only after 30 days");
        assert_eq!(d.empty_deleted().unwrap(), (1, 0));
        assert!(d.deleted().unwrap().as_array().unwrap().is_empty() && !h.0.join("Studio/.trash/b.png").exists() && !h.0.join("Chats/.trash/c_2.json").exists());
        let l = d.chat_list().unwrap();
        assert!(l.contains("c_staying01") && !l.contains("c_goodbye01") && h.0.join("Studio/2026/a.png").exists());
        assert!(d.restore("chats", &["c_goodbye01".into()]).unwrap().is_empty());
    }
}
