//! The cost history: what is kept, and that going back and forth between the two ways never counts anything twice or loses it.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::{*, power::{Used, Work}, tests::{Home, home, shut}};
use serde_json::{Value, json};
use std::collections::HashMap;

fn work(kind: &'static str, item: &str) -> Work { Work { kind, item: item.into(), sub: String::new() } }
fn add(d: &Data, day: &str, l: &[(&'static str, &str, f64)]) { d.add_power(day, &l.iter().map(|(k, i, wh)| (work(k, i), Used { wh: *wh, ms: 1000, first: 5, last: 9 })).collect::<HashMap<_, _>>()).unwrap(); }
fn list(h: &Home) -> Value { serde_json::from_str(&h.read("Engine/energy/ledger.json")).unwrap() }
fn all(d: &Data) -> f64 { let t = d.power("").unwrap(); t.idle + t.kinds.values().sum::<f64>() }
fn near(a: f64, b: f64) { assert!((a - b).abs() < 1e-6, "{a} is not {b}"); }
const BEFORE: &str = r#"{"v":1,"items":{"job:a":{"key":"job:a","kind":"image","sub":"create","label":"a secret picture","wh":4.0,"start":1000,"end":3000,"status":"done","entries":["a-0"]},"chat:c_x000001":{"key":"chat:c_x000001","kind":"chat","chat":"c_x000001","label":"","wh":2.0,"start":1,"end":4000,"status":"running"}},"days":{"2026-12-01":{"wh":10.0,"idle":4.0,"jobs":6.0,"image":4.0,"chat":2.0}}}"#;

#[test]
fn what_was_before_stays_and_is_kept_apart() {
    let h = home();
    h.write("Engine/energy/ledger.json", BEFORE);
    let (d, p) = (h.open(), h.0.join("Engine/energy/ledger.json"));
    assert!(d.take_ledger(&p).unwrap() && !d.take_ledger(&p).unwrap());
    add(&d, "2026-12-01", &[("image", "job:j_1", 1.0), ("idle", "", 0.5)]);
    add(&d, "2026-12-02", &[("chat", "chat:c_x000001", 3.0)]);
    let t = d.power("").unwrap();
    near(t.kinds["image"], 5.0); near(t.kinds["chat"], 5.0); near(t.idle, 4.5); near(t.old, 10.0);
    // A chat that went on for days shows today's part today (review problem 105).
    let today = d.power_items("2026-12-02").unwrap();
    assert_eq!((today.len(), today[0].item.as_str(), today[0].wh), (1, "chat:c_x000001", 3.0));
    assert_eq!(d.power_since().unwrap().as_deref(), Some("2026-12-01"));
    let l = d.power_items("").unwrap();
    assert_eq!(l.iter().find(|i| i.item == "job:a").map(|i| (i.old, i.made.clone())), Some((true, vec!["a-0".to_string()])));
    let kept: String = d.db().unwrap().query_row("SELECT group_concat(body) FROM power_old", [], |r| r.get(0)).unwrap();
    assert!(!kept.contains("secret"), "no text of yours is kept here");
}
/// No estimates in Manage: what the old gateway counted is partly guessed, so it stays out there.
#[test]
fn only_what_was_measured_is_told_by_day() {
    let h = home();
    h.write("Engine/energy/ledger.json", BEFORE);
    let d = h.open();
    assert_eq!(d.power_measured().unwrap(), (None, false));
    d.take_ledger(&h.0.join("Engine/energy/ledger.json")).unwrap();
    assert_eq!((d.power_measured().unwrap(), d.power_days("").unwrap()), ((None, true), Vec::new()));
    add(&d, "2026-12-01", &[("image", "job:j_1", 1.0), ("image", "job:j_2", 2.0), ("idle", "", 0.5)]);
    d.add_power("2026-12-02", &HashMap::from([(Work { kind: "video", item: String::new(), sub: "clip".into() }, Used { wh: 4.0, ..Used::default() }), (work("video", "job:j_3"), Used { wh: 8.0, ..Used::default() })])).unwrap();
    let l = |a: &str, b: &str, n| (a.to_string(), b.to_string(), n);
    assert_eq!(d.power_days("").unwrap(), [l("2026-12-01", "idle", 0.5), l("2026-12-01", "image", 3.0), l("2026-12-02", "clip", 4.0), l("2026-12-02", "video", 8.0)]);
    assert_eq!((d.power_days("2026-12-02").unwrap().len(), d.power_measured().unwrap()), (2, (Some("2026-12-01".into()), true)));
}
#[test]
fn back_and_forth_counts_everything_once() {
    let h = home();
    h.write("Engine/energy/ledger.json", BEFORE);
    let p = h.0.join("Engine/energy/ledger.json");
    let d = h.open();
    d.take_ledger(&p).unwrap();
    let mut sum = 10.0;
    for round in 0..4 {
        // Measured here, and written for the way back, twice.
        add(&d, "2026-12-01", &[("image", "job:j_1", 1.0), ("idle", "", 0.25)]);
        add(&d, "2026-12-03", &[("chat", "chat:c_x000001", 0.5)]);
        sum += 1.75;
        for _ in 0..2 { d.write_ledger(&p).unwrap(); }
        let l = list(&h);
        near(l["days"]["2026-12-01"]["wh"].as_f64().unwrap() + l["days"]["2026-12-03"]["wh"].as_f64().unwrap(), sum);
        near(l["days"]["2026-12-01"]["jobs"].as_f64().unwrap(), l["days"]["2026-12-01"]["image"].as_f64().unwrap() + l["days"]["2026-12-01"]["chat"].as_f64().unwrap());
        // The old way goes on with it for a while.
        let mut l = l;
        l["days"]["2026-12-01"]["image"] = json!(l["days"]["2026-12-01"]["image"].as_f64().unwrap() + 2.0);
        l["items"]["chat:c_x000001"]["wh"] = json!(l["items"]["chat:c_x000001"]["wh"].as_f64().unwrap() + 2.0);
        sum += 2.0;
        h.write("Engine/energy/ledger.json", l.to_string());
        assert!(d.take_ledger(&p).unwrap(), "{round}");
        near(all(&d), sum);
        near(d.power_items("").unwrap().iter().filter(|i| i.item == "chat:c_x000001").map(|i| i.wh).sum(), 2.0 + 2.5 * f64::from(round + 1));
    }
}
#[test]
fn a_write_that_was_cut_off_is_told_apart() {
    for there in [false, true] {
        let h = home();
        h.write("Engine/energy/ledger.json", BEFORE);
        let p = h.0.join("Engine/energy/ledger.json");
        let d = h.open();
        d.take_ledger(&p).unwrap();
        add(&d, "2026-12-01", &[("image", "job:j_1", 1.0)]);
        d.write_ledger(&p).unwrap();
        let first = h.read("Engine/energy/ledger.json");
        add(&d, "2026-12-01", &[("image", "job:j_1", 5.0)]);
        d.write_ledger(&p).unwrap();
        // As it is when the power went off before the store wrote down that the file is written.
        d.db().unwrap().execute_batch("UPDATE power_old SET given = given - 5 WHERE (name = '2026-12-01' AND kind = 'image') OR name = 'job:j_1'; UPDATE old_files SET stamp = 'x' WHERE name = 'energy/ledger.json';").unwrap();
        if !there { h.write("Engine/energy/ledger.json", &first); }
        for _ in 0..2 { d.take_ledger(&p).unwrap(); near(all(&d), 16.0); }
        d.write_ledger(&p).unwrap();
        near(list(&h)["days"]["2026-12-01"]["wh"].as_f64().unwrap(), 16.0);
        near(all(&d), 16.0);
    }
}
#[test]
fn an_old_list_that_cant_be_read_is_never_written_over() {
    let h = home();
    h.write("Engine/energy/ledger.json", BEFORE);
    let p = h.0.join("Engine/energy/ledger.json");
    let d = h.open();
    add(&d, "2026-12-05", &[("image", "job:j_1", 1.0)]);
    { let _s = shut(p.clone()); assert!(d.take_ledger(&p).is_err() && d.write_ledger(&p).is_err()); near(all(&d), 1.0); }
    h.write("Engine/energy/ledger.json", "{\"v\":1,\"da");
    assert!(d.write_ledger(&p).is_err());
    assert_eq!(h.read("Engine/energy/ledger.json"), "{\"v\":1,\"da");
    h.write("Engine/energy/ledger.json", BEFORE);
    d.write_ledger(&p).unwrap();
    near(all(&d), 11.0);
    // None there yet: it is made.
    let h = home();
    let d = h.open();
    std::fs::create_dir_all(h.0.join("Engine/energy")).unwrap();
    add(&d, "2026-12-05", &[("music", "job:j_1", 1.0)]);
    d.write_ledger(&h.0.join("Engine/energy/ledger.json")).unwrap();
    near(list(&h)["days"]["2026-12-05"]["music"].as_f64().unwrap(), 1.0);
}
#[test]
fn old_details_go_and_the_totals_stay() {
    let h = home();
    let d = h.open();
    add(&d, "2024-01-01", &[("image", "job:j_1", 1.0), ("image", "job:j_2", 2.0), ("chat", "", 1.0)]);
    d.prune_power().unwrap();
    d.prune_power().unwrap();
    near(d.power("").unwrap().kinds["image"], 3.0);
    assert!(d.power_items("").unwrap().iter().all(|i| i.item.is_empty()));
}
#[test]
fn the_way_back_writes_the_old_list() {
    let h = home();
    h.write("Engine/energy/ledger.json", BEFORE);
    { let d = h.open(); add(&d, "2026-12-05", &[("image", "job:j_1", 1.0)]); d.add_connection("203.0.113.7", "sd").unwrap(); assert_eq!(d.connections().unwrap()[0]["host"], "203.0.113.7"); }
    import::way_back(h.places());
    near(list(&h)["days"]["2026-12-05"]["image"].as_f64().unwrap(), 1.0);
    near(list(&h)["days"]["2026-12-01"]["wh"].as_f64().unwrap(), 10.0);
    // A test copy never touches the real one.
    assert_ne!(h.places().copy(&h.0.join("copy")).ledger(), h.places().ledger());
}
#[test]
fn a_list_that_was_begun_anew_takes_nothing_away() {
    let h = home();
    h.write("Engine/energy/ledger.json", BEFORE);
    let (d, p) = (h.open(), h.0.join("Engine/energy/ledger.json"));
    d.take_ledger(&p).unwrap();
    let was = all(&d);
    // The old gateway could not read its list and began a new one the same day.
    h.write("Engine/energy/ledger.json", r#"{"days":{"2026-12-01":{"image":0.5,"wh":0.5,"jobs":0.5}},"items":{}}"#);
    d.take_ledger(&p).unwrap();
    assert!(all(&d) >= was, "{} of {was}", all(&d));
}
#[test]
fn a_long_history_is_written_in_a_moment() {
    let h = home();
    let d = h.open();
    d.db().unwrap().execute_batch("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 6000) INSERT INTO power(owner, day, kind, item, sub, wh, ms, first, last) SELECT 1, '2026-12-01', 'image', 'job:j_' || i, '', 1, 1, 1, 1 FROM n").unwrap();
    let t = std::time::Instant::now();
    d.write_ledger(&h.0.join("Engine/energy/ledger.json")).unwrap();
    assert!(t.elapsed() < std::time::Duration::from_secs(3), "{:?}: the store stands still for as long", t.elapsed());
}
