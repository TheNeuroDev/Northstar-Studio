//! `northstar data import`: the one-time move of your data into the store. First a full copy of the old files, checked byte by byte.
//! Then everything is read in and held against the originals, item by item. A trial (`--trial`) does the same into a folder that is
//! thrown away afterwards. The old files are only read.
use super::{Data, Fault, Places, Res, at, list, now, settings, there};
use serde_json::json;
use std::path::{Path, PathBuf};

const LONGEST: usize = 40;

/// Copies a folder's files that `want` picks, and reads each copy back. The number of files.
fn copy(from: &Path, to: &Path, want: &dyn Fn(&str) -> bool) -> Res<usize> {
    let mut n = 0;
    for p in list(from)? {
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let Some(kind) = there(&p, |p| std::fs::metadata(p))? else { continue };
        if kind.is_dir() && want(&name) { n += copy(&p, &to.join(&name), want)?; }
        if !kind.is_file() || !want(&name) { continue; }
        at(to, std::fs::create_dir_all(to))?;
        let new = to.join(p.file_name().unwrap_or_default());
        there(&p, |p| std::fs::copy(p, &new))?; // keeps its date on Windows; the date of a deleted chat is read from the original
        if super::read_file(&p)? != super::read_file(&new)? { return Err(Fault(format!("the copy of {} is not the same", p.display()))); }
        n += 1;
    }
    Ok(n)
}
/// The full copy. The pictures, videos and songs of Studio are not in it: they stay where they are and nothing touches them.
fn keep_all(p: &Places, to: &Path) -> Res<usize> {
    let list = |n: &str| n.contains(".jsonl"); // the lists, and copies of them
    let config = |n: &str| n.ends_with(".json");
    let n = copy(&p.chats, &to.join("Chats"), &|_| true)? + copy(&p.studio, &to.join("Studio"), &list)? + copy(&p.config, &to.join("config"), &config)?;
    Ok(n + copy(&p.voices, &to.join("cloned voices"), &|_| true)?) // an uninstall of today's version deletes them
}

pub fn done(d: &Data) -> Res<bool> { Ok(settings::get(&*d.db()?, "store", "imported")?.is_some()) }

/// A copy of everything for a test copy of Northstar: change what you like in it. Nothing in it is written back.
pub fn copy_to(places: Places, to: &Path) -> Res<(String, bool)> {
    if to.join("northstar.db").exists() { return Err(Fault(format!("{} is there already. Remove it first, or take another name.", to.display()))); }
    for d in ["Chats", "Studio"] { at(to, std::fs::create_dir_all(to.join(d)))?; }
    keep_all(&places, to)?;
    let p = places.clone().copy(to);
    let d = Data::open(p)?;
    settings::set(&*d.db()?, "store", "imported", &json!(now()))?;
    drop(d);
    run(places.copy(to), false)
}
/// How the way back stands: the old files have everything; something could not be read or written now; or the store can't be used, and then
/// the old files are untouched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Back { Current, Owed, NoStore }
/// Before the way back, while Northstar is stopped: a full copy of the old files, then what the old gateway wrote while it was alone comes
/// into the store, then the old files get what they lack. In this order nothing newer is ever written over.
pub fn way_back(p: Places) -> (String, Back) {
    let no_store = |why: String| (format!("{why}\nThe old files were left as they are. Whatever only the store has stays in the store."), Back::NoStore);
    for d in [&p.chats, &p.studio] { if !d.is_dir() { return (format!("{} is not there. Is its drive on? Nothing was changed.", d.display()), Back::Owed); } }
    let to = p.data.join("before").join(format!("{}-way-back", now()));
    let mut text = match keep_all(&p, &to) {
        Ok(n) => format!("A full copy of the old files first: {n} files, each read back and the same. It stays until you delete it:\n       {}\n", to.display()),
        Err(e) if super::disk_is_full(&e) => return no_store(format!("The disk is full, so no full copy of the old files could be made ({e}).")),
        Err(e) => return (format!("No full copy of the old files could be made, so nothing was changed: {e}"), Back::Owed),
    };
    if !p.db().exists() && !p.backups().exists() { return no_store(format!("{text}There is no store in {}. Is its drive on?", p.data.display())); }
    // A program that looks at the database for a moment (a backup, a virus scanner) is waited for.
    let mut d = Data::open(p.clone());
    for _ in 0..4 { if d.is_ok() { break; } std::thread::sleep(std::time::Duration::from_millis(500)); d = Data::open(p.clone()); }
    let d = match d { Ok(d) => d, Err(e) => return no_store(format!("{text}{}The store can't be opened: {e}", put_aside(&p))) };
    // What the engine room was just saving when it ended goes into the gallery now: nobody else would do it.
    let done = d.bring_together().and_then(|()| d.pick_up_jobs(None)).and_then(|_| d.waiting());
    let cost = d.write_ledger(&d.places.ledger());
    for n in d.notices() { text.push_str(&n); text.push('\n'); }
    text.push_str(&put_aside(&p));
    if let Err(e) = &cost { text.push_str(&format!("The cost history could not be written into the old list ({e}). Nothing in it was changed, and the store keeps it all.\n")); }
    match done {
        Ok(l) if l.is_empty() => { text.push_str("The old files have everything that is in the store."); (text, Back::Current) }
        Ok(l) => { text.push_str(&format!("{} old files could not be written: {}", l.len(), l.join(", "))); (text, Back::Owed) }
        Err(e) if e.0.starts_with("database: ") => (format!("{text}The store can't be used: {e}\nNothing newer in the old files was written over. Whatever only the store has stays in the store."), Back::NoStore),
        Err(e) => { text.push_str(&format!("The old files could not be brought up to date: {e}")); (text, Back::Owed) }
    }
}
/// Every damaged database that was put aside, also at an earlier start: only there may be a change that never reached the old files.
fn put_aside(p: &Places) -> String {
    let l = match list(&p.data) { Ok(l) => l, Err(e) => return format!("Whether a damaged database lies there could not be looked up: {e}\n") };
    l.iter().filter(|f| f.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("northstar.damaged-") && n.ends_with(".db"))).map(|f| format!("Keep this file: {}. It is a damaged database that was put aside. A change that had not reached the old files by then may be only in it.\n", f.display())).collect()
}
/// The report as text, and whether everything matched.
pub fn run(places: Places, trial: bool) -> Res<(String, bool)> {
    let begun = std::time::Instant::now();
    let real = places.data.clone();
    let p = Places { data: if trial { real.with_file_name(format!("Northstar-trial-{}", now())) } else { real.clone() }, ..places };
    let bin = Bin(trial.then(|| p.data.clone()));
    if trial { clear_old_trials(&real); }
    let d = Data::open(p.clone())?;
    let mut o = String::new();
    let mut say = |t: String| { o.push_str(&t); o.push('\n'); };
    say(format!("{} of Northstar's data into its store\n", if trial { "A trial run" } else { "The move" }));
    say(format!("From:  {}\n       {}\n       {}\nTo:    {}\n", p.chats.display(), p.studio.display(), p.config.display(), real.display()));
    let again = done(&d)?;
    if !trial {
        if again { super::copy_of(&*d.db()?, &p)?; } // the store as it was, too
        let to = p.data.join("before").join(now().to_string());
        let n = keep_all(&p, &to)?;
        say(format!("A full copy of the old files first: {n} files, each read back and the same. It stays until you delete it:\n       {}\n", to.display()));
    }
    let lost = d.read_settings(false)?;
    if lost.iter().any(|f| f == "paths.json") { return Err(Fault("config\\paths.json can't be read, so it isn't clear where your data is. Mend that file first.".into())); }
    let look = d.catch_up()?;
    if again { d.write_old()?; } // what the store still owed the old files
    let (counts, off) = d.compare()?;
    say("What is in the store now:".into());
    for (k, v) in counts.as_object().into_iter().flatten() { say(format!("  {k:<26}{v}")); }
    let all = d.settings()?;
    let list = all.as_array().map(Vec::as_slice).unwrap_or_default();
    say(format!("  {:<26}{}", "settings", list.len()));
    let unknown: Vec<String> = list.iter().filter(|s| s.get("known") == Some(&json!(false))).map(|s| format!("{} in {}", super::json::text(s.get("name")), super::json::text(s.get("file")))).collect();
    if !unknown.is_empty() { say(format!("\nSettings that Northstar doesn't know. They are kept: {}", unknown.join(", "))); }
    let known: Vec<String> = lost.iter().map(|f| format!("config\\{f} can't be read.")).chain(look.parts.iter().flat_map(|p| p.problems.iter().map(move |t| format!("{}: {t}", p.what)))).chain(d.notices()).collect();
    if !known.is_empty() {
        say(format!("\nGood to know ({}):", known.len()));
        for k in known.iter().take(LONGEST) { say(format!("  - {k}")); }
        if known.len() > LONGEST { say(format!("  - and {} more of the same kind", known.len() - LONGEST)); }
    }
    let left: Vec<&String> = look.parts.iter().flat_map(|p| &p.left).collect();
    if !left.is_empty() {
        say(format!("\nNot taken over ({}). Northstar can't open these files today either. They stay where they are, and the full copy has them too:", left.len()));
        for l in left.iter().take(LONGEST) { say(format!("  - {l}")); }
        if left.len() > LONGEST { say(format!("  - and {} more", left.len() - LONGEST)); }
    }
    let files = look.parts.first().map_or(0, |p| p.found);
    say(format!("\nChat files found, with the deleted ones: {files}."));
    let ok = off.is_empty();
    say(if ok { "\nCompared item by item with the old files: everything that can be read is the same.".into() } else { format!("\nNOT THE SAME as the old files ({}):", off.len()) });
    for l in off.iter().take(LONGEST) { say(format!("  - {l}")); }
    say(format!("\n{:.1} seconds. {}", begun.elapsed().as_secs_f64(), if trial { "The old files were only read. Nothing was kept from this run." } else if again { "" } else { "The old files were only read." }));
    if ok && !trial { settings::set(&*d.db()?, "store", "imported", &json!(now()))?; }
    drop(d);
    drop(bin);
    if !trial { super::chats::write_whole(&real.join("reports").join(format!("import-{}.txt", now())), o.as_bytes())?; }
    Ok((o, ok))
}
/// What a trial left that was ended in the middle. Only its own folders (thirteen digits, and a store in it), and never one of the last day: that one may still be at work.
fn clear_old_trials(data: &Path) {
    for f in data.parent().map(super::list).and_then(Result::ok).unwrap_or_default() {
        let made = f.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_prefix("Northstar-trial-")).filter(|n| n.len() == 13 && f.join("in-use").is_file()).and_then(|n| n.parse::<i64>().ok());
        if made.is_some_and(|m| now() - m > 86_400_000) { let _ = std::fs::remove_dir_all(f); }
    }
}
/// A trial's folder is gone when the trial is over, unless the computer stopped in the middle (`clear_old_trials`).
struct Bin(Option<PathBuf>);
impl Drop for Bin { fn drop(&mut self) { if let Some(p) = &self.0 { let _ = std::fs::remove_dir_all(p); } } }
