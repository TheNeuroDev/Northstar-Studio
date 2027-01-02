//! What the open pages hear without asking (live.rs): how your computer stands ("status") and what is made, waits or failed ("jobs").
//! Worked out once for all of them, and only while somebody looks. Downloads say theirs themselves (fetch).
use crate::{Door, data::json, engines::routes, log};
use serde_json::{Value, json as object};
use std::{sync::{Arc, atomic::Ordering}, time::{Duration, Instant}};

/// While something is made, loads or answers.
const BUSY: Duration = Duration::from_millis(1000);
/// Otherwise. The old gateway's part changes without a word from it.
const REST: Duration = Duration::from_secs(4);

pub async fn tell(door: Arc<Door>) {
    let mut seen = door.engines.as_ref().map(|e| e.watch());
    let mut said_why = String::new();
    loop {
        door.live.wanted().await;
        if let Some(s) = &mut seen { s.borrow_and_update(); }
        let changes = door.page.changes.load(Ordering::SeqCst);
        let status = if let Some(e) = &door.engines {
            match routes::jobs_told(e).await {
                Ok(v) => { door.live.say("jobs", &v); said_why.clear(); }
                Err(f) => if f.0 != said_why { log::line(&format!("the waiting list can't be told: {}", log::kind(&f.0))); said_why = f.0; },
            }
            Some(routes::status(&door, e).await)
        } else {
            tokio::time::timeout(Duration::from_secs(10), door.ask("/gw/status")).await.ok().flatten().and_then(|b| json::read(&b)).map(|v| v.0).filter(Value::is_object)
        };
        let nap = if status.as_ref().is_some_and(moves) { BUSY } else { REST };
        if let Some(s) = status { crate::manage::parts::heard(&door, &s); door.live.say("status", &short(s)); }
        // Sooner when the engines say something, or somebody pressed something. Never twice within a moment.
        let since = Instant::now();
        while since.elapsed() < nap {
            let bit = tokio::time::sleep(Duration::from_millis(200));
            match &mut seen { Some(s) => { tokio::select! { () = bit => {}, c = s.changed() => { if c.is_err() { return; } tokio::time::sleep(Duration::from_millis(60)).await; break; } } } None => bit.await }
            if door.page.changes.load(Ordering::SeqCst) != changes || !door.live.watched() { break; }
        }
    }
}
fn moves(s: &Value) -> bool {
    let n = |k: &str| s.get(k).and_then(Value::as_f64).unwrap_or(0.0) > 0.0;
    n("busy") || n("answering") || crate::manage::parts::installs(s) || s.get("switching").and_then(|w| w.get("stage")).and_then(Value::as_str).is_some_and(|w| !matches!(w, "done" | "error"))
        || (s.get("engine").and_then(Value::as_str).is_some_and(|e| e != "off") && s.get("ready") == Some(&Value::Bool(false)))
}
/// What a job was asked for can hold a whole picture. The page needs only the words of it, and has those in "jobs" too.
fn short(mut s: Value) -> Value {
    for j in s.get_mut("running").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_object_mut) {
        if let Some(b) = j.get("body").and_then(Value::as_object) {
            let few = b.iter().filter(|(_, v)| !v.is_array() && !v.is_object() && v.as_str().is_none_or(|t| t.len() <= 4000)).map(|(k, v)| (k.clone(), v.clone())).collect();
            j.insert("body".into(), Value::Object(few));
        }
    }
    if s.is_null() { object!({}) } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_picture_that_was_handed_in_is_not_told_again_and_again() {
        let s = short(object!({ "running": [{ "id": "j_1", "body": { "prompt": "made up", "steps": 4, "init_images": ["x"], "mask": "y".repeat(5000) } }, { "id": "clip" }], "busy": 1 }));
        assert_eq!(s, object!({ "running": [{ "id": "j_1", "body": { "prompt": "made up", "steps": 4 } }, { "id": "clip" }], "busy": 1 }));
    }
    #[test]
    fn it_looks_often_only_while_something_moves() {
        for (s, is) in [(object!({}), false), (object!({ "engine": "off", "busy": 0 }), false), (object!({ "engine": "llm", "ready": true }), false), (object!({ "engine": "llm", "ready": false }), true), (object!({ "busy": 1 }), true), (object!({ "answering": 1 }), true),
            (object!({ "switching": { "stage": "engine" } }), true), (object!({ "switching": { "stage": "error" } }), false), (object!({ "switching": null }), false),
            (object!({ "install": { "parts": [{ "key": "voice", "state": "running" }] } }), true), (object!({ "install": { "parts": [{ "key": "voice", "state": "failed" }] } }), false), (object!({ "install": null }), false)] { assert_eq!(moves(&s), is, "{s}"); }
    }
}
