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
#[test]
fn settings_switches_each_come_back_as_they_were() {
    let h = home(); let r = &h.0.join("Engine"); let set = |n: &str, v: Value| { std::fs::create_dir_all(r.join("config")).unwrap(); std::fs::write(r.join("config").join(n), v.to_string()).unwrap(); };
    assert!(keys(&now(r, None)).is_empty(), "no Code and no phone here: no row");
    // Code added later, in Offline first: it doesn't begin with the web on, and Connected gives it back.
    switch(r, true).unwrap(); assert!(keys(&now(r, None)).is_empty() && !code(r, "websearch") && !code(r, "webfetch"));
    std::fs::create_dir_all(r.join("tools/opencode")).unwrap(); std::fs::create_dir_all(r.join("manage")).unwrap();
    assert_eq!(keys(&now(r, None)), ["code_web off on", "code_pages off on"]); switch(r, false).unwrap();
    assert_eq!(keys(&now(r, None)), ["code_web on off", "code_pages on off"], "Code's are on where nothing is written down");
    set("code-settings.json", json!({ "websearch": false, "webfetch": true, "bash": "ask" }));
    updates::set_auto(r, true).unwrap();
    std::fs::write(r.join("manage/push.json"), json!({ "devices": [{ "id": "a", "endpoint": "https://web.push.apple.com/x" }] }).to_string()).unwrap();
    assert_eq!(keys(&now(r, None)), ["code_pages on off", "updates on off", "phone on unavailable"]);
    switch(r, true).unwrap(); settle(r);
    assert!(!code(r, "webfetch") && !updates::auto(r) && push::devices(r), "the devices stay signed up");
    assert_eq!(keys(&now(r, None)), ["code_pages off on", "updates off on", "phone unavailable on"]);
    switch(r, false).unwrap();
    assert!(!code(r, "websearch") && code(r, "webfetch") && updates::auto(r) && !offline(r), "the search in Code was off before, and stays off");
    assert_eq!(config::change(r, "code-settings.json", |c| { assert_eq!(c.get("bash"), Some(&json!("ask"))); Ok(()) }), Ok(()), "the rest of the file is as it was");
    // Today's pings count as phone notifications too, without any device here.
    std::fs::remove_file(r.join("manage/push.json")).unwrap(); set("notify.json", json!({ "on": true }));
    assert_eq!(keys(&now(r, None)).last().unwrap(), "phone on unavailable");
}
#[test]
fn what_the_gateway_was_told_counts_as_chosen() {
    let h = home(); let r = &h.0.join("Engine"); std::fs::create_dir_all(r.join("tools/opencode")).unwrap();
    assert!(before(r, "/gw/code/settings").is_none(), "in Connected nothing is remembered");
    switch(r, true).unwrap();
    let w = before(r, "/gw/code/settings").unwrap(); set_code(r, "websearch", true).unwrap(); after(r, w);
    let w = before(r, "/gw/code/settings").unwrap(); set_code(r, "websearch", false).unwrap(); after(r, w);
    switch(r, false).unwrap();
    assert!(!code(r, "websearch") && code(r, "webfetch"), "turned off by hand in Offline first: it stays off");
}
