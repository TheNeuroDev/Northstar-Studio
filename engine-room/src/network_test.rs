#![allow(clippy::unwrap_used, clippy::indexing_slicing)]
use super::*;
use crate::data::tests::home;

fn keys(v: &Value) -> Vec<String> { v["changes"].as_array().unwrap().iter().map(|c| ["key", "from", "to"].map(|k| c[k].as_str().unwrap()).join(" ")).collect() }
fn weekly(r: &Path) -> bool { language::weekly(r) }

#[test]
fn it_goes_off_and_comes_back_as_it_was() {
    let h = home(); let r = &h.0.join("Engine");
    assert!(!offline(r) && keys(&now(r, Some(vec![]))) == ["links available files"], "what is off already is not in the list");
    // Nobody chose it, so Connected doesn't turn it on.
    switch(r, true).unwrap(); switch(r, false).unwrap();
    assert!(!offline(r) && !weekly(r));
    switch(r, true).unwrap(); assert!(now(r, None)["remembered"] == false && keys(&now(r, None)).is_empty()); switch(r, false).unwrap();
    language::set_weekly(r, true).unwrap();
    assert_eq!(keys(&now(r, Some(vec!["A model".into()]))), ["picks on off", "links available files", "download running paused"]);
    switch(r, true).unwrap();
    assert!(offline(r) && !weekly(r));
    let n = now(r, Some(vec!["A model".into()]));
    assert!(keys(&n) == ["picks off on", "links files available", "download paused running"] && n["changes"][2]["name"] == "A model" && n["remembered"] == true, "{n}");
    switch(r, false).unwrap();
    assert!(!offline(r) && weekly(r) && !was(r, "picks"));
}
#[test]
fn what_setup_asks_for() {
    let h = home(); let r = &h.0.join("Engine");
    first(r, false).unwrap(); assert!(!offline(r) && weekly(r), "Connected has on what its card says");
    first(r, true).unwrap(); assert!(offline(r) && !weekly(r) && was(r, "picks"));
    first(r, true).unwrap(); assert!(offline(r) && !weekly(r), "chosen once more, after Back");
    switch(r, false).unwrap(); assert!(!offline(r) && weekly(r), "Connected is the same when it is chosen later");
    // Offline first from the beginning.
    let h = home(); let r = &h.0.join("Engine");
    first(r, true).unwrap(); assert!(offline(r) && !weekly(r)); first(r, false).unwrap(); assert!(!offline(r) && weekly(r) && !was(r, "picks"));
}
#[test]
fn a_switch_that_a_person_turned_counts() {
    let h = home(); let r = &h.0.join("Engine");
    language::set_weekly(r, true).unwrap();
    switch(r, true).unwrap();
    // On again by hand, in Offline first: a start leaves it on, and off again by hand stays off in Connected.
    touched(r, "picks").unwrap(); language::set_weekly(r, true).unwrap();
    settle(r);
    assert!(weekly(r) && offline(r));
    touched(r, "picks").unwrap(); language::set_weekly(r, false).unwrap();
    switch(r, false).unwrap();
    assert!(!weekly(r));
}
#[test]
fn cut_off_in_the_middle() {
    let h = home(); let r = &h.0.join("Engine");
    language::set_weekly(r, true).unwrap();
    switch(r, true).unwrap();
    language::set_weekly(r, true).unwrap(); // as if the power went between the two steps, either way
    settle(r);
    assert!(offline(r) && !weekly(r));
    switch(r, false).unwrap();
    assert!(weekly(r));
}
#[test]
fn all_or_nothing() {
    let h = home(); let r = &h.0.join("Engine");
    language::set_weekly(r, true).unwrap();
    // A folder where its file should be: that switch can't be turned off.
    let block = language::folder(r).join("no-weekly-list"); std::fs::create_dir_all(block.join("x")).unwrap();
    assert_eq!(switch(r, true), Err("Weekly refresh of model recommendations"));
    assert!(!offline(r) && weekly(r) && !was(r, "picks"), "everything is as it was");
    std::fs::remove_dir_all(&block).unwrap();
    switch(r, true).unwrap();
    std::fs::remove_file(language::folder(r).join("no-weekly-list")).unwrap(); std::fs::create_dir_all(language::folder(r).join("weekly-list").join("x")).unwrap();
    assert!(switch(r, false).is_err() && offline(r) && was(r, "picks"), "and it is still remembered");
    // A settings file that somebody broke is not written over, and counts as Connected.
    h.write("Engine/config/network.json", "{broken");
    assert!(!offline(r) && switch(r, true) == Err("The mode setting"));
}
