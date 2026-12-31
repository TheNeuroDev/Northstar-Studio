//! The waiting list, cut off at every point where a crash or a power cut can cut it off.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::{jobs::*, tests::{Home, home, shut}, *};
use crate::engines::Need;
use serde_json::{Map, Value, json};

fn ask(d: &Data, n: u32) -> Job { d.add_job(&format!("j_{n:08}"), "image", &Need::Image("fast".into()), Map::new(), &json!({ "prompt": format!("made up {n}"), "picture": "x".repeat(1000) })).unwrap() }
fn ids(d: &Data) -> Vec<String> { d.line().unwrap().into_iter().map(|j| j.id[2..].trim_start_matches('0').to_string()).collect() }
/// The program ends here, without a word, and starts again.
fn cut(h: &Home, d: Data) -> Data { drop(d); h.open() }
fn entry(id: &str, file: &str) -> Value { json!({ "id": id, "kind": "image", "file": file, "prompt": "made up", "created": now() }) }
fn saving(d: &Data, id: &str, files: &[(&str, &str)]) {
    let list: Vec<Value> = files.iter().map(|(rel, text)| json!({ "rel": rel, "hash": crate::sha256_hex(text.as_bytes()) })).collect();
    d.move_job(id, State::Saving, |j| { j.body.insert("files".into(), list.into()); j.body.insert("entries".into(), json!([entry(&format!("{id}-0"), files[0].0)])); }).unwrap().unwrap();
}
fn gallery(d: &Data) -> usize { d.gallery().unwrap().len() }

#[test]
fn a_store_from_part_2_gets_the_new_list_and_a_copy_first() {
    let h = home();
    std::fs::create_dir_all(h.0.join("Data")).unwrap();
    let c = Connection::open(h.0.join("Data/northstar.db")).unwrap();
    c.execute_batch(STEPS[0]).unwrap();
    c.execute_batch("INSERT INTO owners VALUES(1, 'owner', 1); INSERT INTO chats(owner, id, device, head, listed, updated, count, preview) SELECT 1, 'c_abcdef', 1, '{}', 1, 1, 0, '' WHERE 0; PRAGMA user_version = 1;").unwrap();
    drop(c);
    let d = h.open();
    ask(&d, 1);
    assert_eq!((ids(&d), super::list(&h.0.join("Data/backups")).unwrap().len()), (vec!["1".to_string()], 1));
}
#[test]
fn an_ask_that_comes_twice_is_one_job() {
    let h = home();
    let d = h.open();
    let (a, b) = (ask(&d, 1), ask(&d, 1));
    assert_eq!((a.n, ids(&d).len()), (b.n, 1));
    d.fail_job(&a.id, "made up").unwrap();
    assert_eq!(ask(&d, 1).state, State::Failed, "a late repeat doesn't start it again");
    for bad in ["", "j_", "j_1234567", "j_12345678; DROP", "s_12345678", "j_../../etc", &format!("j_{}", "a".repeat(41))] { assert!(!good_id(bad), "{bad}"); }
    assert!(d.add_job("j_a", "image", &Need::Voice, Map::new(), &json!({})).is_err());
}
#[test]
fn everything_that_waits_is_there_after_a_crash_in_its_order() {
    let h = home();
    let mut d = h.open();
    for n in 1..=4 { ask(&d, n); }
    assert!(d.job_first("j_00000003").unwrap());
    assert!(!d.job_first("j_00000099").unwrap());
    d = cut(&h, d);
    assert!(d.pick_up_jobs(None).unwrap().is_empty());
    assert_eq!(ids(&d), ["3", "1", "2", "4"]);
    assert_eq!(d.job_ask("j_00000002").unwrap().unwrap()["prompt"], "made up 2");
    let j = d.job("j_00000002").unwrap().unwrap();
    assert_eq!((j.state, j.need()), (State::Waiting, Some(Need::Image("fast".into()))));
}
#[test]
fn a_job_cut_off_while_loading_or_running_waits_again_at_its_place_but_not_for_ever() {
    for state in [State::Loading, State::Running] {
        let h = home();
        let mut d = h.open();
        for n in 1..=2 { ask(&d, n); }
        for round in 1..=3 {
            // A load is only counted once it was cut off.
            d.move_job("j_00000001", state, |j| if state == State::Running { let n = j.tries() + 1; j.body.insert("tries".into(), n.into()); }).unwrap().unwrap();
            d = cut(&h, d);
            d.pick_up_jobs(None).unwrap();
            let j = d.job("j_00000001").unwrap().unwrap();
            if round < 3 { assert_eq!((j.state, ids(&d)), (State::Waiting, vec!["1".into(), "2".into()]), "{state:?} {round}"); } else { assert_eq!((j.state, j.text("why"), ids(&d)), (State::Failed, TOO_OFTEN, vec!["2".into()]), "{state:?}"); }
        }
    }
}
#[test]
fn a_job_that_gives_way_goes_right_behind_the_other_and_that_is_no_crash() {
    let h = home();
    let d = h.open();
    for n in 1..=4 { ask(&d, n); }
    for _ in 0..5 {
        d.move_job("j_00000001", State::Running, |j| { let n = j.tries() + 1; j.body.insert("tries".into(), n.into()); }).unwrap().unwrap();
        d.job_first("j_00000003").unwrap();
        d.job_back("j_00000001", Some("j_00000003")).unwrap();
        assert_eq!(ids(&d), ["3", "1", "2", "4"]);
        assert_eq!(d.job("j_00000001").unwrap().unwrap().tries(), 0);
    }
    d.job_back("j_00000004", None).unwrap();
    assert_eq!(ids(&d), ["3", "1", "2", "4"]);
}
#[test]
fn cut_off_while_saving_it_is_in_the_gallery_once_or_made_again() {
    let (a, b) = ("2026-12/a.png", "2026-12/b.png");
    // What is on the disk: nothing, half of it, one of two, both. And whether it counts as made.
    for (disk, made) in [(vec![], false), (vec![(a, "who")], false), (vec![(a, "whole a")], false), (vec![(a, "whole a"), (b, "")], false), (vec![(b, "whole b")], false), (vec![(a, "whole a"), (b, "who")], false), (vec![(a, "who"), (b, "whole b")], false), (vec![(a, "whole a"), (b, "whole b")], true)] {
        let h = home();
        let mut d = h.open();
        ask(&d, 1);
        h.write("Studio/2026-12/other.png", "somebody else's");
        d.move_job("j_00000001", State::Running, |_| {}).unwrap();
        saving(&d, "j_00000001", &[(a, "whole a"), (b, "whole b")]);
        for (rel, text) in &disk { h.write(&format!("Studio/{rel}"), text); }
        for _ in 0..3 { // a second and third restart change nothing more
            d = cut(&h, d);
            d.pick_up_jobs(None).unwrap();
            let j = d.job("j_00000001").unwrap().unwrap();
            assert_eq!((j.state, gallery(&d)), if made { (State::Done, 1) } else { (State::Waiting, 0) }, "{disk:?}");
            assert_eq!(h.0.join("Studio").join(a).exists(), made, "half a file is not left behind");
        }
        assert_eq!(h.read("Studio/2026-12/other.png"), "somebody else's");
        assert_eq!(std::fs::read_to_string(h.0.join("Studio/gallery.jsonl")).map_or(0, |t| t.lines().count()), usize::from(made), "the old list has it too");
    }
}
#[test]
fn another_program_that_writes_is_waited_for() {
    let h = home();
    let d = h.open();
    let other = rusqlite::Connection::open(h.0.join("Data/northstar.db")).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    let t = std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(600)); other.execute_batch("COMMIT").unwrap(); });
    ask(&d, 1); // not refused at once
    t.join().unwrap();
    assert_eq!(ids(&d), ["1"]);
}
#[test]
fn a_file_that_cant_be_read_now_is_no_reason_to_make_it_again() {
    let h = home();
    let d = h.open();
    ask(&d, 1);
    saving(&d, "j_00000001", &[("2026-12/a.png", "whole a")]);
    h.write("Studio/2026-12/a.png", "whole a");
    let s = shut(h.0.join("Studio/2026-12/a.png"));
    let d = cut(&h, d);
    d.pick_up_jobs(None).unwrap();
    assert_eq!((d.job("j_00000001").unwrap().unwrap().state, gallery(&d)), (State::Saving, 0));
    drop(s);
    assert_eq!(d.pick_up_jobs(Some("j_00000001")).unwrap().len(), 0, "the one that is being saved right now is left alone");
    assert_eq!(d.pick_up_jobs(None).unwrap().len(), 1);
    assert_eq!((d.job("j_00000001").unwrap().unwrap().state, gallery(&d)), (State::Done, 1));
}
#[test]
fn a_finished_job_keeps_no_text_and_cant_be_changed_by_a_late_word() {
    let h = home();
    let d = h.open();
    ask(&d, 1);
    saving(&d, "j_00000001", &[("2026-12/a.png", "whole a")]);
    h.write("Studio/2026-12/a.png", "whole a");
    let e = [entry("j_00000001-0", "2026-12/a.png")];
    let j = d.job_done("j_00000001", &e).unwrap().unwrap();
    assert_eq!(j.made(), ["j_00000001-0"]);
    assert!(d.job_done("j_00000001", &e).unwrap().is_none() && d.fail_job("j_00000001", "late").unwrap().is_none() && d.move_job("j_00000001", State::Waiting, |_| {}).unwrap().is_none());
    assert_eq!((d.job("j_00000001").unwrap().unwrap().state, gallery(&d)), (State::Done, 1));
    d.delete_items(&["j_00000001-0".into()]).unwrap();
    d.db().unwrap().execute("DELETE FROM gallery", []).unwrap();
    let all: String = d.db().unwrap().query_row("SELECT group_concat(body || ask) FROM jobs", [], |r| r.get(0)).unwrap();
    assert!(!all.contains("made up"), "{all}");
}
#[test]
fn what_ended_is_forgotten_after_a_while_and_what_waits_never_is() {
    let h = home();
    let d = h.open();
    for n in 1..=4 { ask(&d, n); }
    d.fail_job("j_00000001", "x").unwrap();
    d.move_job("j_00000002", State::Stopped, |_| {}).unwrap();
    d.job_done("j_00000003", &[]).unwrap();
    let old = |days: i64| { d.db().unwrap().execute("UPDATE jobs SET changed = ?1", [now() - days * 86_400_000]).unwrap(); d.prune_jobs().unwrap(); (d.ended_jobs(0).unwrap().len(), ids(&d).len()) };
    assert_eq!((old(6), old(8), old(31)), ((3, 1), (1, 1), (0, 1)));
}
#[test]
fn what_failed_stays_in_view_until_it_is_put_away() {
    let h = home();
    let d = h.open();
    for n in 1..=4 { ask(&d, n); }
    d.fail_job("j_00000001", "x").unwrap();
    d.move_job("j_00000002", State::Stopped, |_| {}).unwrap();
    d.job_done("j_00000003", &[]).unwrap();
    assert_eq!(d.ended_lately().unwrap().len(), 3);
    d.db().unwrap().execute("UPDATE jobs SET changed = ?1", [now() - 2 * 86_400_000]).unwrap();
    assert_eq!(d.ended_lately().unwrap().iter().map(|j| j.id.clone()).collect::<Vec<_>>(), ["j_00000001"]);
    assert_eq!((d.clear_failed().unwrap(), d.clear_failed().unwrap(), d.ended_lately().unwrap().len(), ids(&d).len()), (1, 0, 0, 1));
}
#[test]
fn what_failed_can_be_asked_for_once_more() {
    let h = home();
    let d = h.open();
    for n in 1..=3 { ask(&d, n); }
    let asked = d.job_ask("j_00000001").unwrap();
    assert!(d.job_again("j_00000001").unwrap().is_none(), "it still waits");
    d.fail_job("j_00000001", "x").unwrap();
    let j = d.job_again("j_00000001").unwrap().unwrap();
    assert!(good_id(&j.id) && j.id != "j_00000001" && j.state == State::Waiting && j.text("why").is_empty(), "{j:?}");
    assert_eq!((d.job_ask(&j.id).unwrap(), d.line().unwrap().last().map(|l| l.id.clone())), (asked, Some(j.id)), "the same again, behind the others");
    assert!(d.job_again("j_00000001").unwrap().is_none() && d.ended_lately().unwrap().is_empty(), "a second press makes no second one");
}
#[test]
fn the_way_back_finishes_a_picture_that_was_just_being_saved() {
    let h = home();
    {
        let d = h.open();
        d.begin().unwrap();
        d.add_job("j_00000001", "img_gen", &Need::Image("fast".into()), Map::new(), &json!({ "prompt": "made up" })).unwrap();
        saving(&d, "j_00000001", &[("2026-12/x.png", "pixels")]);
        h.write("Studio/2026-12/x.png", "pixels");
        d.add_job("j_00000002", "img_gen", &Need::Image("fast".into()), Map::new(), &json!({ "prompt": "later" })).unwrap();
    }
    for _ in 0..2 { import::way_back(h.places()); }
    assert_eq!(h.read("Studio/gallery.jsonl").matches("2026-12/x.png").count(), 1);
    assert_eq!(h.open().line().unwrap().iter().map(|j| (j.id.clone(), j.state)).collect::<Vec<_>>(), [("j_00000002".to_string(), State::Waiting)]);
}
