//! Puts a new version of a program in the place of the old one so that no moment, however it is cut off, leaves neither. What is under way
//! stands in Engine\manage\swap.json before it is done, and `mend` finishes or takes back at the next start what was cut off.
//!
//!   <at>          what is used.   <at>.new-<version>  the new one, ready beside it.   <at>.was  the one in use until now, while the new one is tried
//!   <at>.before   the version before, kept until the next update.                     <at>.bad  on its way out: may be deleted at any time
use crate::{data::chats::write_whole, log};
use serde_json::{Value, json};
use std::{path::{Path, PathBuf}, time::Duration};

pub type Told<T> = Result<T, String>;
/// One folder that changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place { /// Below the Engine folder, with "/".
    pub at: String, /// What takes its place. None: a set-up makes it there, once the old one has moved.
    pub new: Option<String>, /// Big folders in it that go along (models), so that nothing is fetched twice.
    pub carry: Vec<String> }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Swap { pub key: String, pub from: String, pub to: String, pub places: Vec<Place>, /// The new one is good: only the tidying up is left.
    pub good: bool, /// What was really carried over.
    carried: Vec<String> }

pub fn dir(root: &Path) -> PathBuf { root.join("manage") }
fn journal(root: &Path) -> PathBuf { dir(root).join("swap.json") }
fn beside(root: &Path, at: &str, end: &str) -> PathBuf { root.join(format!("{at}.{end}")) }
/// Only for the tests: the program falls over right here (NORTHSTAR_TEST_DIE). A finished program never listens to this.
pub fn point(name: &str) { if cfg!(debug_assertions) && std::env::var("NORTHSTAR_TEST_DIE").is_ok_and(|n| n == name) { log::line(&format!("a test ends the program at {name}")); std::process::exit(97); } }

/// A virus scanner, or the program that has just ended, may hold a folder for a moment.
fn mv(a: &Path, b: &Path) -> Told<()> {
    let mut last = String::new();
    for wait in [0u64, 50, 100, 250, 500, 1000, 2000, 3000] {
        std::thread::sleep(Duration::from_millis(wait));
        match std::fs::rename(a, b) { Ok(()) => return Ok(()), Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(format!("{}: {e}", a.display())), Err(e) => last = e.to_string() }
    }
    Err(format!("{} could not be moved: {last}", a.display()))
}
/// The same with deleting. A link in it goes as a link.
pub fn clear(d: &Path) -> std::io::Result<()> {
    for wait in [50u64, 100, 250, 500, 1000] {
        match std::fs::remove_dir_all(d) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => std::thread::sleep(Duration::from_millis(wait)), _ => return Ok(()) }
    }
    std::fs::remove_dir_all(d)
}
/// Out of the way first, in one step: a folder that is half deleted must not look like a whole one.
fn drop_it(root: &Path, p: &Path, at: &str) -> Told<()> {
    if !p.exists() { return Ok(()); }
    let all: Vec<PathBuf> = (0..5).map(|i| beside(root, at, &if i == 0 { "bad".into() } else { format!("bad{i}") })).collect();
    for b in &all { let _ = std::fs::remove_dir_all(b); }
    let bad = all.into_iter().find(|b| !b.exists()).ok_or_else(|| format!("{} is in use", p.display()))?;
    mv(p, &bad)?;
    if let Err(e) = clear(&bad) { log::line(&format!("{} could not be deleted yet: {e}", bad.display())); } // the next update tries again
    Ok(())
}

impl Swap {
    pub fn new(key: &str, from: &str, to: &str, places: Vec<Place>) -> Swap { Swap { key: key.into(), from: from.into(), to: to.into(), places, good: false, carried: Vec::new() } }
    fn write(&self, root: &Path) -> Told<()> {
        let places: Vec<Value> = self.places.iter().map(|p| json!({ "at": p.at, "new": p.new, "carry": p.carry })).collect();
        write_whole(&journal(root), json!({ "key": self.key, "from": self.from, "to": self.to, "places": places, "good": self.good, "carried": self.carried }).to_string().as_bytes()).map_err(|e| e.0)
    }
    /// Err: it is there and can't be read. Then nothing is touched.
    fn read(root: &Path) -> Told<Option<Swap>> {
        let Some(b) = crate::data::read_file(&journal(root)).map_err(|e| e.0)? else { return Ok(None) };
        let v: Value = serde_json::from_slice(&b).map_err(|e| format!("manage\\swap.json: {e}"))?;
        let t = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let l = |v: &Value, k: &str| v.get(k).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>();
        let places = v.get("places").and_then(Value::as_array).into_iter().flatten().map(|p| Place { at: t(p, "at"), new: Some(t(p, "new")).filter(|n| !n.is_empty()), carry: l(p, "carry") }).collect();
        Ok(Some(Swap { key: t(&v, "key"), from: t(&v, "from"), to: t(&v, "to"), places, good: v.get("good") == Some(&Value::Bool(true)), carried: l(&v, "carried") }))
    }
    /// The one in use steps aside, the new one takes its place. Whatever fails, the old one is back when this comes back.
    pub fn go(&mut self, root: &Path) -> Told<()> {
        for p in &self.places {
            let (at, was) = (root.join(&p.at), beside(root, &p.at, "was"));
            // The only one that is left (its journal was lost): that is the one in use, with the models in it.
            if was.exists() && !at.exists() { mv(&was, &at)?; }
            drop_it(root, &was, &p.at)?; // nothing of an update that is over may be taken for this one's
        }
        self.write(root)?;
        point("written");
        let r = self.move_in(root);
        if r.is_err() { self.back(root)?; }
        r
    }
    fn move_in(&mut self, root: &Path) -> Told<()> {
        for p in &self.places {
            let (at, was) = (root.join(&p.at), beside(root, &p.at, "was"));
            mv(&at, &was)?;
            point("aside");
            if let Some(n) = &p.new { mv(&root.join(n), &at)?; }
            point("in");
        }
        Ok(())
    }
    /// The models go along, once the new folder is there.
    pub fn carry(&mut self, root: &Path) -> Told<()> {
        for p in self.places.clone() {
            for c in &p.carry {
                let (a, b) = (beside(root, &p.at, "was").join(c), root.join(&p.at).join(c));
                if !a.exists() || b.exists() { continue; }
                self.carried.push(format!("{}/{c}", p.at));
                self.write(root)?; // first: what stands here is taken back
                point("carry");
                mv(&a, &b)?;
                point("carried");
            }
        }
        Ok(())
    }
    /// The new one didn't work: everything as it was. Can be done again and again.
    pub fn back(&self, root: &Path) -> Told<()> {
        for p in &self.places {
            let (at, was) = (root.join(&p.at), beside(root, &p.at, "was"));
            if !was.exists() { continue; } // it never moved, or is back already
            for c in &p.carry {
                let (a, b) = (at.join(c), was.join(c));
                if self.carried.contains(&format!("{}/{c}", p.at)) && a.exists() && !b.exists() { mv(&a, &b)?; } // or the models would go with the new one
            }
            // One that was the version before goes back to being that.
            let keep = p.new.as_ref().filter(|n| **n == format!("{}.before", p.at) && !root.join(n).exists());
            if at.exists() { if let Some(n) = keep { mv(&at, &root.join(n))?; } else { drop_it(root, &at, &p.at)?; } }
            point("out");
            mv(&was, &at)?;
            point("back");
        }
        for p in &self.places { if let Some(n) = p.new.as_ref().filter(|n| **n != format!("{}.before", p.at)) { let _ = std::fs::remove_dir_all(root.join(n)); } }
        self.over(root)
    }
    /// The new one works: the one it took over from is the version before now.
    pub fn keep(&mut self, root: &Path) -> Told<()> {
        self.good = true;
        self.write(root)?;
        point("good");
        for p in &self.places {
            let (was, before) = (beside(root, &p.at, "was"), beside(root, &p.at, "before"));
            if !was.exists() { continue; }
            drop_it(root, &before, &p.at)?;
            point("tidy");
            mv(&was, &before)?;
        }
        self.over(root)
    }
    fn over(&self, root: &Path) -> Told<()> { let j = journal(root); if j.exists() { std::fs::remove_file(&j).map_err(|e| format!("{}: {e}", j.display()))?; } Ok(()) }
}
/// At a start, before any engine runs: what a power cut left half done. Some((what it was, whether the new one stays)).
pub fn mend(root: &Path) -> Told<Option<(Swap, bool)>> {
    let Some(mut s) = Swap::read(root)? else { return Ok(None) };
    let good = s.good;
    if good { s.keep(root)?; } else { s.back(root)?; }
    log::line(&format!("an update of {} was cut off: {}", s.key, if good { "the new version was good and stays" } else { "the version from before is back" }));
    Ok(Some((s, good)))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]
    use super::*;
    fn root(name: &str) -> PathBuf {
        let r = std::env::temp_dir().join(format!("ns-swap-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        for (d, t) in [("llama.cpp", "old"), ("llama.cpp.new-2", "new"), ("llama.cpp.before", "older"), ("music", "old")] { std::fs::create_dir_all(r.join(d)).unwrap(); std::fs::write(r.join(d).join("is"), t).unwrap(); }
        std::fs::create_dir_all(r.join("music/models")).unwrap();
        std::fs::write(r.join("music/models/big"), "big").unwrap();
        r
    }
    fn is(r: &Path, d: &str) -> String { std::fs::read_to_string(r.join(d).join("is")).unwrap_or_default() }
    fn all(r: &Path) -> Vec<String> { let mut l: Vec<_> = std::fs::read_dir(r).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n != "manage").collect(); l.sort(); l }
    fn place(at: &str, new: Option<&str>) -> Place { Place { at: at.into(), new: new.map(str::to_string), carry: Vec::new() } }
    fn swap() -> Swap { Swap::new("llm", "1", "2", vec![place("llama.cpp", Some("llama.cpp.new-2"))]) }

    #[test]
    fn a_good_one_stays_and_the_one_before_is_kept() {
        let r = root("good");
        let mut s = swap();
        s.go(&r).unwrap();
        assert_eq!((is(&r, "llama.cpp"), is(&r, "llama.cpp.was"), is(&r, "llama.cpp.before")), ("new".into(), "old".into(), "older".into()), "the oldest goes only once the new one is good");
        s.keep(&r).unwrap();
        assert_eq!((is(&r, "llama.cpp"), is(&r, "llama.cpp.before"), all(&r)), ("new".into(), "old".into(), vec!["llama.cpp".into(), "llama.cpp.before".into(), "music".into()]));
        assert_eq!(mend(&r), Ok(None));
        // Back to the version before, and a second thought.
        let mut b = Swap::new("llm", "2", "1", vec![place("llama.cpp", Some("llama.cpp.before"))]);
        b.go(&r).unwrap();
        assert_eq!(is(&r, "llama.cpp"), "old");
        b.back(&r).unwrap();
        assert_eq!((is(&r, "llama.cpp"), is(&r, "llama.cpp.before")), ("new".into(), "old".into()), "the version before is still offered");
        b.go(&r).unwrap();
        b.keep(&r).unwrap();
        assert_eq!((is(&r, "llama.cpp"), is(&r, "llama.cpp.before"), all(&r).len()), ("old".into(), "new".into(), 3));
        let _ = std::fs::remove_dir_all(r);
    }
    #[test]
    fn a_bad_one_leaves_nothing_behind() {
        let r = root("bad");
        let mut s = swap();
        s.go(&r).unwrap();
        s.back(&r).unwrap();
        s.back(&r).unwrap(); // twice does no harm
        assert_eq!((is(&r, "llama.cpp"), is(&r, "llama.cpp.before"), all(&r)), ("old".into(), "older".into(), vec!["llama.cpp".into(), "llama.cpp.before".into(), "music".into()]));
        // The new one isn't there: the old one is back at once.
        assert!(swap().go(&r).is_err());
        assert_eq!((is(&r, "llama.cpp"), mend(&r)), ("old".into(), Ok(None)));
        let _ = std::fs::remove_dir_all(r);
    }
    /// Windows doesn't delete a program that has ended only just now, nor what a virus scanner looks at.
    #[cfg(windows)]
    #[test]
    fn what_is_held_for_a_moment_goes_too() {
        use std::os::windows::fs::OpenOptionsExt;
        let r = root("held");
        let f = std::fs::File::options().read(true).share_mode(1).open(r.join("llama.cpp/is")).unwrap();
        let _ = std::fs::remove_dir_all(r.join("llama.cpp"));
        assert!(r.join("llama.cpp/is").exists(), "it is held");
        let t = std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(300)); drop(f); });
        clear(&r.join("llama.cpp")).unwrap();
        t.join().unwrap();
        assert!(!r.join("llama.cpp").exists() && clear(&r.join("llama.cpp")).is_ok());
        let _ = std::fs::remove_dir_all(r);
    }
    #[test]
    fn the_models_go_along_and_come_back() {
        for good in [true, false] {
            let r = root(if good { "carry" } else { "carry-back" });
            let mut s = Swap::new("music", "1", "2", vec![Place { at: "music".into(), new: None, carry: vec!["models".into(), "nothing".into()] }]);
            s.go(&r).unwrap();
            assert!(!r.join("music").exists());
            std::fs::create_dir_all(r.join("music")).unwrap();
            std::fs::write(r.join("music/is"), "new").unwrap();
            s.carry(&r).unwrap();
            assert!(r.join("music/models/big").is_file() && !r.join("music.was/models").exists());
            if good { s.keep(&r).unwrap(); } else { drop(s); assert!(matches!(mend(&r), Ok(Some((_, false))))); }
            assert_eq!((is(&r, "music"), r.join("music/models/big").is_file()), (if good { "new" } else { "old" }.into(), true));
            let _ = std::fs::remove_dir_all(r);
        }
    }
    #[test]
    fn the_only_one_that_is_left_is_never_thrown_away() {
        let r = root("lost");
        std::fs::rename(r.join("music"), r.join("music.was")).unwrap(); // cut off right here, and the journal is gone
        let mut s = Swap::new("music", "1", "2", vec![Place { at: "music".into(), new: None, carry: vec!["models".into()] }]);
        s.go(&r).unwrap();
        s.back(&r).unwrap(); // the new one didn't work
        assert_eq!((is(&r, "music"), r.join("music/models/big").is_file(), r.join("music.was").exists()), ("old".into(), true, false));
        let _ = std::fs::remove_dir_all(r);
    }
    #[test]
    fn a_journal_that_cannot_be_read_touches_nothing() {
        let r = root("torn");
        std::fs::create_dir_all(dir(&r)).unwrap();
        std::fs::write(journal(&r), "{ half").unwrap();
        assert!(mend(&r).is_err());
        assert_eq!(is(&r, "llama.cpp"), "old");
        let _ = std::fs::remove_dir_all(r);
    }
}
