//! Files in a chat that are longer than what the model can hold: the parts that fit the question go to it, and the answer names their
//! pages. Which ones fit is worked out from the words of the question (BM25, the way search engines rank), here and at once.
use crate::{data::json, engines::card::Card, models::{config, fit, gguf}, platform};
use serde_json::{Value, json};
use std::{collections::{BTreeMap, HashMap, HashSet}, path::Path};

/// About so many letters in one piece: a few paragraphs.
const PIECE: usize = 1200;
pub struct Piece { pub file: usize, pub page: usize, pub text: String }
/// A text with its pages kept apart by form feeds, in pieces that end where a paragraph or a sentence does.
pub fn pieces(file: usize, text: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    for (i, page) in text.split('\u{c}').enumerate() {
        let mut rest = page.trim();
        while !rest.is_empty() {
            let end = rest.char_indices().nth(PIECE).map_or(rest.len(), |c| c.0);
            let cut = if end == rest.len() { end } else {
                let part = rest.get(..end).unwrap_or(rest);
                // The last good place in its second half.
                ["\n\n", "\n", ". ", " "].iter().find_map(|s| part.rfind(s).filter(|i| *i > end / 2).map(|i| i + s.len())).unwrap_or(end)
            };
            let (a, b) = rest.split_at(cut);
            out.push(Piece { file, page: i + 1, text: a.trim().to_string() });
            rest = b.trim_start();
        }
    }
    out
}
const SMALL: &str = " a an and are as at be but by can did do does for from has have how i if in into is it its me my no not of on or our she so than that the their them then there these they this to was we were what when where which who why will with you your please tell about page pages file document ";
fn words(t: &str) -> Vec<String> {
    t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).filter(|w| !SMALL.contains(&format!(" {w} "))).map(|w| {
        // "leases" and "lease", "signed" and "sign": near enough for a look.
        for e in ["ings", "ing", "ies", "ed", "es", "s"] { if let Some(s) = w.strip_suffix(e) && s.chars().count() >= 4 { return s.to_string(); } }
        w
    }).collect()
}
/// The pages that a question names: "page 12", "p. 3".
fn named(q: &str) -> HashSet<usize> {
    let l: Vec<String> = q.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
    l.windows(2).filter(|w| matches!(w.first().map(String::as_str), Some("page" | "pages" | "p" | "pg" | "seite"))).filter_map(|w| w.get(1)?.parse().ok()).collect()
}
/// Which pieces go to the model, in reading order. `cost`: what one takes of `room`.
pub fn pick(l: &[Piece], question: &str, room: usize, cost: impl Fn(&str) -> usize) -> Vec<usize> {
    let (q, pages) = (words(question).into_iter().collect::<HashSet<_>>(), named(question));
    let texts: Vec<Vec<String>> = l.iter().map(|p| words(&p.text)).collect();
    let usual = texts.iter().map(Vec::len).sum::<usize>() as f64 / texts.len().max(1) as f64;
    let mut has: HashMap<&str, f64> = HashMap::new();
    for t in &texts { for w in t.iter().collect::<HashSet<_>>() { if q.contains(w) { *has.entry(w).or_default() += 1.0; } } }
    let n = l.len() as f64;
    let mut score: Vec<(usize, f64)> = texts.iter().enumerate().map(|(i, t)| {
        let mut s = 0.0;
        for (w, df) in &has { let f = t.iter().filter(|x| x == w).count() as f64; if f > 0.0 { s += ((n - df + 0.5) / (df + 0.5) + 1.0).ln() * f * 2.2 / (f + 1.2 * (0.25 + 0.75 * t.len() as f64 / usual.max(1.0))); } }
        if l.get(i).is_some_and(|p| pages.contains(&p.page)) { s += 1000.0; }
        (i, s)
    }).collect();
    if score.iter().all(|s| s.1 == 0.0) {
        // The question has none of its words ("What is this about?"): the beginning, and then evenly over all of it.
        let whole: usize = l.iter().map(|p| cost(&p.text)).sum();
        let step = (whole as f64 / room.max(1) as f64).max(1.0);
        let mut next = 0.0;
        for (i, s) in &mut score { if *i as f64 >= next { *s = 1.0; next += step; } }
    }
    // The beginning of a file says what it is.
    for (i, s) in &mut score { if *i == 0 || l.get(*i).map(|p| p.file) != l.get(*i - 1).map(|p| p.file) { *s += 0.5; } }
    score.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let (mut left, mut out) = (room, Vec::new());
    for (i, s) in score { if s <= 0.0 { break; } let Some(p) = l.get(i) else { continue }; let c = cost(&p.text); if c > left { continue; } left -= c; out.push(i); }
    out.sort_unstable();
    out
}
/// [3, 4, 9] for each file.
pub fn pages_of(l: &[Piece], picked: &[usize]) -> BTreeMap<usize, Vec<usize>> {
    let mut m: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for p in picked.iter().filter_map(|i| l.get(*i)) { let v = m.entry(p.file).or_default(); if v.last() != Some(&p.page) { v.push(p.page); } }
    m
}

/// The lengths that the Chat model can have on this computer beyond the one it has now.
pub fn longer(root: &Path, card: &Card) -> Vec<Value> {
    let Ok(m) = crate::engines::spec::model(root, card, "chat") else { return Vec::new() };
    let Some(h) = gguf::read(&m.gguf).ok().filter(|h| !h.layers.is_empty()) else { return Vec::new() };
    let eyes = m.mmproj.as_deref().and_then(|p| std::fs::metadata(p).ok()).map_or(0, |m| m.len());
    let Some(room) = fit::Room::of(card, platform::ram().map_or(0, |r| r.1), "chat") else { return Vec::new() };
    fit::contexts(room, &h, eyes).iter().filter(|c| c.fits.runs != fit::Runs::No && c.ctx as i64 > m.ctx).map(fit::Context::write).collect()
}
/// Gives it that length. It is loaded anew with the next answer.
pub fn lengthen(root: &Path, card: &Card, ctx: u64) -> Result<(), String> {
    if !longer(root, card).iter().any(|c| c.get("ctx").and_then(Value::as_u64) == Some(ctx)) { return Err("The model cannot use that context length on this PC.".into()); }
    let m = crate::engines::spec::model(root, card, "chat")?;
    let rel = config::rel(root, "llm", &m.gguf).ok_or("This model is stored outside Northstar's folder, so its context length cannot be changed here.")?;
    // Code with the same model gets it too: so both still share one engine, and going between them loads nothing.
    let both = crate::engines::spec::model(root, card, "code").is_ok_and(|c| config::same(&c.gguf, &m.gguf));
    config::use_model(root, card, if both { &["chat", "code"] } else { &["chat"] }, &rel, Some(ctx)).map(|_| ())
}
/// Fits this many tokens? What the page is told about a file that was just added.
pub fn told(id: &str, f: &serde_json::Map<String, Value>, tokens: usize, room: usize, more: &[Value]) -> Value {
    let fits = tokens <= room;
    // The shortest one that is enough, or the longest there is.
    let enough = more.iter().find(|c| c.get("ctx").and_then(Value::as_u64).is_some_and(|n| n as usize * 3 / 4 >= tokens)).or(more.last());
    json!({ "id": id, "kind": f.get("kind"), "name": f.get("name"), "pages": f.get("pages"), "chars": f.get("chars"), "tokens": tokens, "room": room, "fits": fits, "scans": json::yes(f.get("scans").map(|_| &Value::Bool(true))), "longer": if fits { Value::Null } else { enough.cloned().unwrap_or_default() } })
}
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;
    fn book() -> Vec<Piece> {
        let pages: Vec<String> = (1..=200).map(|n| match n { 57 => "The tenant pays a deposit of 900 dollars. It is given back within 30 days.".into(), 120 => "Pets are allowed when the landlord has agreed in writing.".into(), n => format!("Section {n}. {}", "General words that say very little about anything in particular. ".repeat(30)) }).collect();
        pieces(0, &pages.join("\u{c}"))
    }
    #[test]
    fn a_longer_memory_for_the_model_and_for_code_that_shares_it() {
        use crate::models::{config::tests::{Home, card}, gguf::tests::made};
        let h = Home::new();
        let small = made().into_iter().next_back().unwrap().1.head();
        h.put("models/small.gguf", small);
        let of = |ctx: u64| json!({ "name": "Small", "gguf": h.at("small.gguf"), "ctx": ctx });
        for r in ["chat", "code"] { h.set(&format!("{r}-model.json"), of(4096)); }
        let l = longer(&h.0, &card());
        assert!(!l.is_empty() && l.iter().all(|c| c["ctx"].as_u64().unwrap() > 4096), "{l:?}");
        let to = l[0]["ctx"].as_u64().unwrap();
        assert!(lengthen(&h.0, &card(), to + 1).is_err());
        lengthen(&h.0, &card(), to).unwrap();
        for r in ["chat", "code"] { assert_eq!(h.get(&format!("{r}-model.json"))["ctx"], to, "{r}"); }
    }
    #[test]
    fn the_parts_that_fit_the_question() {
        let l = book();
        let cost = |t: &str| t.len() / 4;
        for (q, page) in [("How much is the deposit?", 57), ("Am I allowed to have pets?", 120), ("What does page 88 say?", 88)] {
            let p = pick(&l, q, 2000, cost);
            let pages = &pages_of(&l, &p)[&0];
            assert!(pages.contains(&page) && pages.contains(&1), "{q}: {pages:?}");
            assert!(p.iter().map(|i| cost(&l[*i].text)).sum::<usize>() <= 2000 && p.windows(2).all(|w| w[0] < w[1]));
        }
        let all = pages_of(&l, &pick(&l, "What is this about?", 5000, cost))[&0].clone();
        assert!(all.len() > 5 && *all.last().unwrap() > 150, "spread over all of it: {all:?}");
        assert!(pick(&[], "x", 10, cost).is_empty());
    }
    #[test]
    fn nothing_of_a_text_is_lost() {
        let t = format!("{}\n\n{}\u{c}   \u{c}é{}", "one two. ".repeat(300), "x".repeat(5000), "ß".repeat(2000));
        let l = pieces(3, &t);
        let same = |s: &str| s.chars().filter(|c| !c.is_whitespace() && *c != '\u{c}').collect::<String>();
        assert_eq!(same(&l.iter().map(|p| p.text.as_str()).collect::<String>()), same(&t));
        assert!(l.iter().all(|p| p.text.chars().count() <= PIECE && p.file == 3) && l.last().unwrap().page == 3);
    }
}
