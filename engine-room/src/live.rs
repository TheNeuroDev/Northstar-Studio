//! One stream per page for everything that changes by itself (GET /api/v1/live). A browser keeps only a few connections to one address,
//! so all subjects share it. Every message is the whole present state of its subject, never a difference: a page that was cut off, however
//! often, is right again with the first messages after it is back. The chat that the page has open comes on it too (chat\mod.rs).
use crate::files;
use axum::{body::{Body, Bytes}, http::{HeaderMap, Response, StatusCode, header}};
use futures_core::Stream;
use serde_json::Value;
use std::{collections::BTreeMap, convert::Infallible, pin::Pin, sync::{Arc, Mutex}, task::{Context, Poll}, time::Duration};
use tokio::sync::watch;

/// How often a page hears that the stream still lives. Short: a connection that dies without a word (a phone that leaves the Wi-Fi) is
/// noticed only by the silence (frame-live.js, QUIET).
const HERE: Duration = Duration::from_millis(if cfg!(test) { 150 } else { 3_000 });

/// Subjects that only the owner hears.
const OWNERS: [&str; 1] = ["downloads"];
type Said = BTreeMap<&'static str, (u64, Arc<str>)>;
pub struct Live { /// This start of the program: another one counts from the beginning again.
    start: String, said: Mutex<(u64, Said)>, news: watch::Sender<u64>, came: tokio::sync::Notify }
impl Live {
    pub fn new() -> Arc<Live> {
        let mut b = [0u8; 4];
        let _ = getrandom::fill(&mut b);
        Arc::new(Live { start: b.iter().map(|b| format!("{b:02x}")).collect(), said: Mutex::default(), news: watch::channel(0).0, came: tokio::sync::Notify::new() })
    }
    /// What this subject is now. The same as before: nobody hears it twice.
    pub fn say(&self, subject: &'static str, now: &Value) {
        let text: Arc<str> = crate::data::json::write(now).into();
        let Ok(mut s) = self.said.lock() else { return };
        if s.1.get(subject).is_some_and(|(_, was)| *was == text) { return; }
        s.0 += 1;
        let n = s.0;
        s.1.insert(subject, (n, text));
        drop(s);
        self.news.send_replace(n);
    }
    /// Is somebody looking? Then it is worth working out what moves every second.
    pub fn watched(&self) -> bool { self.news.receiver_count() > 0 }
    /// Waits until somebody looks.
    pub async fn wanted(&self) { loop { let c = self.came.notified(); tokio::pin!(c); c.as_mut().enable(); if self.watched() { return; } c.await; } }
    /// Everything that is newer than `seen`, the oldest first.
    fn since(&self, seen: u64, own: bool) -> (u64, String) {
        let Ok(s) = self.said.lock() else { return (seen, String::new()) };
        let mut l: Vec<_> = s.1.iter().filter(|(subject, (n, _))| *n > seen && (own || !OWNERS.contains(*subject))).collect();
        l.sort_by_key(|(_, (n, _))| *n);
        (s.0, l.into_iter().map(|(subject, (n, text))| format!("id: {}-{n}\nevent: {subject}\ndata: {text}\n\n", self.start)).collect())
    }
    /// `chat`: the page has this chat open, and hears of it on the same line. `own`: the owner asks; anybody else doesn't hear what is downloaded.
    pub fn answer(self: &Arc<Self>, h: &HeaderMap, own: bool, mut chat: Option<crate::chat::Reader>) -> Response<Body> {
        let last = h.get("last-event-id").and_then(|v| v.to_str().ok()).and_then(|v| v.split_once('-')).filter(|(s, _)| *s == self.start).and_then(|(_, n)| n.parse().ok()).unwrap_or(0);
        let (live, mut news) = (self.clone(), self.news.subscribe());
        self.came.notify_waiters();
        let (tx, rx) = tokio::sync::mpsc::channel::<Bytes>(1); // a page that reads slowly gets the newest state then, never a pile of old ones
        tokio::spawn(async move {
            let mut seen = last;
            // Tells the page at once that it is connected, and to come back after a second when it is cut off.
            if tx.send(Bytes::from_static(b"retry: 1000\nevent: here\ndata: {}\n\n")).await.is_err() { return; }
            loop {
                news.borrow_and_update();
                let (n, mut text) = live.since(seen, own);
                seen = n;
                if let Some(c) = &mut chat { c.seen(); text.push_str(&c.more().await); }
                if !text.is_empty() && tx.send(text.into()).await.is_err() { return; }
                tokio::select! {
                    c = news.changed() => if c.is_err() { return; },
                    // A model writes up to a hundred words a second: they go out in a few handfuls.
                    () = async { match &mut chat { Some(c) => c.wait().await, None => std::future::pending().await } } => tokio::time::sleep(Duration::from_millis(40)).await,
                    () = tokio::time::sleep(HERE) => if tx.send(Bytes::from_static(b"event: here\ndata: {}\n\n")).await.is_err() { return; },
                    () = tx.closed() => return,
                }
            }
        });
        files::answer(StatusCode::OK, &[(header::CONTENT_TYPE, "text/event-stream; charset=utf-8"), (header::CACHE_CONTROL, "no-store"), (header::X_CONTENT_TYPE_OPTIONS, "nosniff")], Body::from_stream(Pieces(rx)))
    }
}
struct Pieces(tokio::sync::mpsc::Receiver<Bytes>);
impl Stream for Pieces {
    type Item = Result<Bytes, Infallible>;
    fn poll_next(mut self: Pin<&mut Self>, c: &mut Context<'_>) -> Poll<Option<Self::Item>> { self.0.poll_recv(c).map(|b| b.map(Ok)) }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
    use super::*;
    use http_body_util::BodyExt;
    use serde_json::json;
    async fn next(b: &mut Body) -> String { let f = tokio::time::timeout(Duration::from_secs(5), b.frame()).await.expect("nothing came").unwrap().unwrap(); String::from_utf8(f.into_data().unwrap().to_vec()).unwrap() }
    async fn news(b: &mut Body) -> String { loop { let t = next(b).await; if !t.contains("event: here") { return t; } } }
    fn with(id: &str) -> HeaderMap { let mut h = HeaderMap::new(); if !id.is_empty() { h.insert("last-event-id", id.parse().unwrap()); } h }
    #[tokio::test]
    async fn fifty_drops_and_nothing_is_missed() {
        let l = Live::new();
        l.say("still", &json!(1));
        let mut id = String::new();
        for i in 0..50 {
            l.say("moves", &json!({ "at": i }));
            let mut b = l.answer(&with(&id), true, None).into_body();
            assert!(next(&mut b).await.contains("event: here"), "it says at once that it is there");
            let t = news(&mut b).await;
            assert_eq!((t.contains("event: still"), t.matches("event: ").count()), (i == 0, if i == 0 { 2 } else { 1 }), "only what changed since: {t}");
            assert!(t.contains(&format!("data: {{\"at\":{i}}}")), "{t}");
            id = t.lines().rev().find_map(|x| x.strip_prefix("id: ")).unwrap().to_string();
            l.say("moves", &json!({ "at": format!("while {i} was away") }));
        }
        // Another start of Northstar counts anew: everything comes again.
        let mut b = Live { start: "other".into(), said: Mutex::new((90, l.said.lock().unwrap().1.clone())), news: watch::channel(0).0, came: tokio::sync::Notify::new() };
        b.start = "new".into();
        let mut b = Arc::new(b).answer(&with(&id), true, None).into_body();
        next(&mut b).await;
        assert!(news(&mut b).await.contains("event: still"));
    }
    #[tokio::test]
    async fn a_slow_page_gets_the_newest_state_and_not_a_pile() {
        let l = Live::new();
        assert!(!l.watched() && tokio::time::timeout(Duration::from_millis(50), l.wanted()).await.is_err(), "nobody looks yet");
        let w = tokio::spawn({ let l = l.clone(); async move { l.wanted().await } });
        tokio::task::yield_now().await;
        let mut b = l.answer(&with(""), true, None).into_body();
        tokio::time::timeout(Duration::from_secs(5), w).await.unwrap().unwrap();
        next(&mut b).await;
        for i in 0..1000 { l.say("x", &json!(i)); if i % 100 == 0 { tokio::task::yield_now().await; } }
        let mut n = 0;
        loop { n += 1; if news(&mut b).await.contains("data: 999\n") { break; } }
        assert!(n < 12, "{n} messages for 1000 changes");
        l.say("x", &json!(999));
        assert!(next(&mut b).await.contains("event: here"), "the same again is no news");
        assert!(l.watched());
        drop(b);
        for _ in 0..100 { if !l.watched() { return; } tokio::time::sleep(Duration::from_millis(20)).await; }
        panic!("a page that is gone is still kept");
    }
}
