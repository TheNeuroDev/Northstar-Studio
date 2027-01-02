//! The whole program, started as it is started for real, in front of a pretend gateway that answers one request at a time
//! like the real one.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
use axum::{body::{Body, Bytes}, http::{HeaderMap, Request, Response, StatusCode}};
use http_body_util::BodyExt;
use hyper_util::{client::legacy::{Client, connect::HttpConnector}, rt::TokioExecutor};
use std::{io::Read, path::PathBuf, process::{Child, Command, Stdio}, sync::{Arc, atomic::{AtomicUsize, Ordering::SeqCst}}, time::{Duration, Instant}};
use tokio::{io::{AsyncReadExt, AsyncWriteExt}, net::{TcpListener, TcpStream}};

const BIG: usize = 24 * 1024 * 1024;
struct Room { root: PathBuf, door: Child, port: u16, seen: Arc<AtomicUsize>, stream_open: Arc<AtomicUsize>, gateway: tokio::task::JoinHandle<()> }
impl Drop for Room { fn drop(&mut self) { let _ = self.door.kill(); let _ = self.door.wait(); self.gateway.abort(); let _ = std::fs::remove_dir_all(&self.root); } }

fn folder() -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!("ns-door-{}-{}", std::process::id(), N.fetch_add(1, SeqCst)));
    for d in ["Engine/web", "Engine/config", "Studio/2026-12", "Studio/.trash"] { std::fs::create_dir_all(root.join(d)).unwrap(); }
    let w = root.join("Engine/web");
    std::fs::write(w.join("index.html"), "<!doctype html>\n<html lang=\"en\">\n<link rel=\"stylesheet\" href=\"/base.css\"><a href=\"/files\"></a><script src=\"/gw/ui.js\"></script><script src=\"/core.js\"></script><p id=\"splashText\"></p></html>").unwrap();
    std::fs::write(w.join("base.css"), "body{}".repeat(500)).unwrap();
    std::fs::write(w.join("core.js"), "'use strict';\n").unwrap();
    std::fs::write(w.join("icon-192.png"), "png").unwrap();
    std::fs::write(w.join("manifest.webmanifest"), r#"{"name":"x","short_name":"x","icons":[]}"#).unwrap();
    std::fs::write(root.join("Studio/2026-12/a b.mp4"), (0..100u8).collect::<Vec<_>>()).unwrap();
    std::fs::write(root.join("Studio/.trash/gone.png"), "gone").unwrap();
    root
}
fn start(root: &std::path::Path, more: &[&str]) -> (Child, Option<u16>) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_northstar")).args(["serve", "--root"]).arg(root.join("Engine")).args(more).stdout(Stdio::piped()).spawn().unwrap();
    let mut out = String::new();
    let o = c.stdout.as_mut().unwrap();
    let mut b = [0u8; 1];
    while !out.ends_with('\n') { if o.read(&mut b).unwrap() == 0 { break; } out.push(b[0] as char); }
    let port = out.trim().strip_prefix("listening on ").map(|p| p.parse().unwrap());
    (c, port)
}
/// One request at a time, written out whole before the next one: gateway.ps1's way.
async fn gateway(l: TcpListener, key: Arc<PathBuf>, seen: Arc<AtomicUsize>, stream_open: Arc<AtomicUsize>) {
    let one = Arc::new(tokio::sync::Mutex::new(()));
    loop {
        let (s, _) = l.accept().await.unwrap();
        let (one, key, seen, stream_open) = (one.clone(), key.clone(), seen.clone(), stream_open.clone());
        tokio::spawn(async move {
            let (r, mut w) = s.into_split();
            let mut r = tokio::io::BufReader::new(r);
            loop {
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") { match r.read_u8().await { Ok(b) => head.push(b), Err(_) => return } }
                let head = String::from_utf8(head).unwrap();
                let field = |n: &str| head.lines().find_map(|l| l.split_once(": ").filter(|(k, _)| k.eq_ignore_ascii_case(n)).map(|(_, v)| v.to_string()));
                let mut body = vec![0; field("content-length").map_or(0, |n| n.parse().unwrap())];
                r.read_exact(&mut body).await.unwrap();
                seen.fetch_add(1, SeqCst);
                let path = head.split(' ').nth(1).unwrap().to_string();
                if field("x-northstar-door").as_deref() != Some(std::fs::read_to_string(&*key).unwrap().as_str()) { w.write_all(b"HTTP/1.1 403 No\r\nContent-Length: 0\r\n\r\n").await.unwrap(); continue; }
                let turn = one.lock().await;
                let send = |kind: &str, b: Vec<u8>| { let mut o = format!("HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nSet-Cookie: a=1\r\nSet-Cookie: b=2\r\nETag: \"t\"\r\nContent-Length: {}\r\n\r\n", b.len()).into_bytes(); o.extend(b); o };
                if path == "/gw/ui.js" { w.write_all(&send("text/javascript", br##"window.NORTHSTAR_UI = {"brand":{"accent":"#a1b2c3","appName":"Nova","shortName":"Nv"},"model":"</script><b>"};"##.to_vec())).await.unwrap(); }
                else if path == "/gw/page" { w.write_all(&send("text/html", b"<script>1</script>".to_vec())).await.unwrap(); }
                else if path.starts_with("/gw/code/raw/") { w.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Security-Policy: sandbox allow-scripts\r\nContent-Length: 1\r\n\r\nx").await.unwrap(); }
                else if path == "/gw/big" { if w.write_all(&send("application/json", vec![b' '; BIG])).await.is_err() { return; } }
                else if path == "/gw/video" { if w.write_all(&send("video/mp4", vec![7; BIG])).await.is_err() { return; } }
                else if path == "/gw/stream" {
                    drop(turn);
                    w.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n").await.unwrap();
                    stream_open.store(1, SeqCst);
                    loop { if w.write_all(b"8\r\ndata: x\n\r\n").await.is_err() { stream_open.store(2, SeqCst); return; } tokio::time::sleep(Duration::from_millis(100)).await; }
                }
                else { let sum: u64 = body.iter().map(|b| u64::from(*b)).sum(); w.write_all(&send("text/plain", format!("{head}|{}|{sum}", body.len()).into_bytes())).await.unwrap(); }
            }
        });
    }
}
async fn room() -> Room {
    let root = folder();
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let up = l.local_addr().unwrap().port().to_string();
    let (seen, stream_open) = (Arc::<AtomicUsize>::default(), Arc::<AtomicUsize>::default());
    let gateway = tokio::spawn(gateway(l, Arc::new(root.join("Engine/secrets/door-key.txt")), seen.clone(), stream_open.clone()));
    let (door, port) = start(&root, &["--port", "0", "--beside", &up]);
    Room { root, door, port: port.expect("a port"), seen, stream_open, gateway }
}
fn client() -> Client<HttpConnector, Body> { Client::builder(TokioExecutor::new()).build_http() }
impl Room {
    async fn raw(&self, method: &str, path: &str, headers: &[(&str, &str)], body: Vec<u8>) -> Response<hyper::body::Incoming> {
        let mut r = Request::builder().method(method).uri(format!("http://127.0.0.1:{}{path}", self.port));
        for (k, v) in headers { r = r.header(*k, *v); }
        client().request(r.body(Body::from(body)).unwrap()).await.unwrap()
    }
    async fn ask(&self, method: &str, path: &str, headers: &[(&str, &str)], body: Vec<u8>) -> (StatusCode, HeaderMap, Bytes) {
        let (p, b) = self.raw(method, path, headers, body).await.into_parts();
        (p.status, p.headers, b.collect().await.unwrap().to_bytes())
    }
    async fn get(&self, path: &str, headers: &[(&str, &str)]) -> (StatusCode, HeaderMap, Bytes) { self.ask("GET", path, headers, Vec::new()).await }
}
fn text(b: &[u8]) -> String { String::from_utf8_lossy(b).into_owned() }
fn unzip(b: &[u8]) -> Vec<u8> { let mut o = Vec::new(); flate2::read::GzDecoder::new(b).read_to_end(&mut o).unwrap(); o }

/// A browser sends a small body a moment after the headers. A no must reach it all the same: a connection that is closed on a body nobody
/// read takes the answer with it on Windows, and the page only hears that Northstar is gone.
#[tokio::test(flavor = "multi_thread")]
async fn a_no_arrives_when_the_body_comes_later() {
    let r = room().await;
    let mut c = TcpStream::connect(("127.0.0.1", r.port)).await.unwrap();
    for _ in 0..2 { // the connection is still good for the next one
        c.write_all(format!("POST /gw/chats/save HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nOrigin: http://127.0.0.1:9\r\nContent-Length: 2\r\n\r\n", r.port).as_bytes()).await.unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;
        c.write_all(b"{}").await.unwrap();
        let (mut got, mut b) = (String::new(), [0u8; 2048]);
        while !got.ends_with('}') { let n = tokio::time::timeout(Duration::from_secs(5), c.read(&mut b)).await.unwrap().unwrap(); assert!(n > 0, "closed after: {got}"); got += &text(&b[..n]); }
        assert!(got.starts_with("HTTP/1.1 403"), "{got}");
    }
    // One that never sends its body, or a large one, holds nobody up.
    for n in [2, 5_000_000] {
        let (t, mut c, mut b) = (Instant::now(), TcpStream::connect(("127.0.0.1", r.port)).await.unwrap(), [0u8; 12]);
        c.write_all(format!("POST /gw/chats/save HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nOrigin: http://127.0.0.1:9\r\nContent-Length: {n}\r\n\r\n", r.port).as_bytes()).await.unwrap();
        c.read_exact(&mut b).await.unwrap();
        assert!(&b == b"HTTP/1.1 403" && t.elapsed() < Duration::from_secs(4), "{n}: {:?}", t.elapsed());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_page_and_its_files() {
    let mut r = room().await;
    let (s, h, b) = r.get("/", &[]).await;
    let page = text(&b);
    assert_eq!((s.as_u16(), h["cache-control"].to_str().unwrap(), h["x-frame-options"].to_str().unwrap()), (200, "no-cache", "SAMEORIGIN"));
    assert!(page.contains("data-accent style=\"--accent:#a1b2c3\"") && page.contains("window.NORTHSTAR_UI = {") && page.contains("\\u003c/script>") && !page.contains("/gw/ui.js") && page.contains("href=\"/files\""), "{page}");
    // Its scripts are kept for good under the address the page gives, and compressed; under another address they are not kept.
    let css = page.split("href=\"").nth(1).unwrap().split('"').next().unwrap().to_string();
    assert!(css.starts_with("/base.css?v=") && css.len() == 24, "{css}");
    let (_, h, b) = r.get(&css, &[("accept-encoding", "gzip")]).await;
    assert!(h["cache-control"].to_str().unwrap().contains("immutable") && h["content-encoding"] == "gzip" && unzip(&b) == "body{}".repeat(500).into_bytes());
    let tag = h["etag"].to_str().unwrap().to_string();
    assert_eq!(r.get("/base.css", &[]).await.1["cache-control"], "no-cache");
    assert_eq!(r.get(&css, &[("accept-encoding", "gzip"), ("if-none-match", &tag)]).await.0, 304);
    // A deploy counts at the next opening.
    std::fs::write(r.root.join("Engine/web/base.css"), "a{}").unwrap();
    let page2 = text(&r.get("/index.html", &[]).await.2);
    assert!(!page2.contains(&css) && text(&r.get("/base.css", &[]).await.2) == "a{}");
    assert!(text(&r.get("/manifest.webmanifest", &[]).await.2).contains("Nova Studio"));
    assert_eq!(text(&r.get("/icon-192.png", &[]).await.2), "png");
    // What is being installed stands under the star from the first picture on, as text and nothing else.
    assert!(page.contains("<p id=\"splashText\"></p>"));
    let part = |k: &str, v: &str| { std::fs::create_dir_all(r.root.join("Engine/install")).unwrap(); std::fs::write(r.root.join(format!("Engine/install/{k}.json")), v).unwrap(); };
    part("llm", r#"{"state":"ok","text":"old"}"#); part("voice", r#"{"state":"waiting"}"#); part("clip", r#"{"state":"running","text":"<b>PyTorch & co","done":1999,"total":4000}"#);
    assert!(text(&r.get("/", &[]).await.2).contains("<p id=\"splashText\">Installing Clip: &lt;b&gt;PyTorch &amp; co, 49%</p>"));
    part("clip", r#"{"state":"running","text":"","done":5,"total":0}"#); assert!(text(&r.get("/", &[]).await.2).contains(">Installing Clip</p>"));
    part("clip", r#"{"state":"ok"}"#); assert!(text(&r.get("/", &[]).await.2).contains("<p id=\"splashText\"></p>"));
    // The settings are asked for once, and again after a change.
    let n = r.seen.load(SeqCst);
    r.get("/", &[]).await;
    assert_eq!(r.seen.load(SeqCst), n);
    let own = format!("http://127.0.0.1:{}", r.port);
    r.ask("POST", "/gw/prefs", &[("origin", &own)], b"{}".to_vec()).await;
    r.get("/", &[]).await;
    assert_eq!(r.seen.load(SeqCst), n + 2);
    // With the gateway gone the page still opens, and the rest says what is up.
    r.gateway.abort();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let _ = std::fs::write(r.root.join("Engine/config/northstar.json"), "{}");
    let t = Instant::now();
    let _ = r.door.try_wait();
    let (s, _, b) = r.get("/", &[]).await;
    assert!(s == 200 && text(&b).contains("#a1b2c3") && t.elapsed() < Duration::from_secs(5));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_new_frame_is_there_only_when_it_is_switched_on() {
    let r = room().await;
    let web = r.root.join("Engine/web");
    std::fs::write(web.join("index.html"), "<!doctype html>\n<html lang=\"en\">\n<head><title>today</title><!-- end of what frame.html takes over --></head><body>todays page<script src=\"/gw/ui.js\"></script></body></html>").unwrap();
    std::fs::write(web.join("frame.html"), "<!doctype html>\n<html lang=\"en\">\n<head>\n<!-- The head of index.html -->\n<script type=\"importmap\">{ \"imports\": { \"kit\": \"/core.js\" } }</script></head><body>the frame<script src=\"/gw/ui.js\"></script></body></html>").unwrap();
    let set = |w: &str| std::fs::write(r.root.join("Engine/config/engine-room.json"), format!(r#"{{"door":"new","frame":"{w}"}}"#)).unwrap();
    let own = format!("http://127.0.0.1:{}", r.port);
    let page = async |path: &str, cookie: &str| { let h: Vec<(&str, &str)> = if cookie.is_empty() { vec![] } else { vec![("cookie", cookie)] }; text(&r.get(path, &h).await.2) };
    let use_it = async |body: &str| r.ask("POST", "/api/v1/frame", &[("origin", &own), ("content-type", "application/json")], body.as_bytes().to_vec()).await;
    // Without a word in the settings, and with "old": as before, also for a device that chose the new one once.
    assert!(page("/", "northstar-frame=new").await.contains("todays page") && !page("/", "").await.contains("data-frame"));
    assert_eq!(use_it(r#"{"use":"new"}"#).await.0, 409);
    // "try": each device decides, and a script can't lose that choice.
    set("try");
    assert!(page("/", "").await.contains("todays page") && page("/", "").await.contains("<html lang=\"en\" data-accent style=\"--accent:#a1b2c3\" data-frame=\"try\">"));
    let (s, h, _) = use_it(r#"{"use":"new"}"#).await;
    let cookie = h["set-cookie"].to_str().unwrap().to_string();
    assert!(s == 200 && cookie.starts_with("northstar-frame=new; ") && cookie.contains("Max-Age=31536000") && cookie.contains("HttpOnly"), "{cookie}");
    let t = page("/", "a=b; northstar-frame=new").await;
    assert!(t.contains("the frame") && t.contains("<title>today</title>") && t.contains("\"kit\": \"/core.js?v=") && t.contains("--accent:#a1b2c3"), "{t}");
    // Today's page inside it, and as the way out.
    let (inside, full) = (page("/?inside=1", "northstar-frame=new").await, page("/?full=1", "northstar-frame=new").await);
    assert!(inside.contains("todays page") && full.contains("todays page"));
    // The frame and the page inside it are kept on the device: no settings in them. They are asked for, and come as data that no other site can load as a script.
    assert!(!t.contains("Nova") && t.contains("fetch('/gw/ui.js'") && !inside.contains("Nova") && inside.contains("parent.NorthstarFrame") && full.contains("\"appName\":\"Nova\""), "{t}{inside}");
    let (s, h, b) = r.get("/gw/ui.js", &[]).await;
    assert!(s == 200 && h["content-type"].to_str().unwrap().starts_with("application/json") && h["x-content-type-options"] == "nosniff" && h["cache-control"] == "no-store");
    assert_eq!(serde_json::from_slice::<serde_json::Value>(&b).unwrap()["brand"]["appName"], "Nova");
    assert_eq!(use_it(r#"{"use":"else"}"#).await.0, 400);
    // "new": everybody, but for who chose the old one.
    set("new");
    assert!(page("/", "").await.contains("the frame") && page("/", "northstar-frame=old").await.contains("todays page"));
    // A frame that can't be used is no reason to show nothing.
    std::fs::write(web.join("frame.html"), "<html lang=\"en\">").unwrap();
    assert!(page("/", "").await.contains("todays page"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_goes_through_unchanged() {
    let r = room().await;
    let own = format!("http://127.0.0.1:{}", r.port);
    let (s, h, b) = r.ask("POST", "/gw/a%3Fb%20c?x=1+2&y=%26&e=", &[("origin", &own), ("x-thing", "kept"), ("x-northstar-caller", "owner-made-up"), ("x-northstar-door", "made-up"), ("x-northstar-login", "me@example.test"), ("accept-encoding", "gzip")], vec![1; 3_000_000]).await;
    let t = text(&if h.contains_key("content-encoding") { unzip(&b) } else { b.to_vec() });
    assert_eq!(s, 200);
    assert!(t.starts_with("POST /gw/a%3Fb%20c?x=1+2&y=%26&e= HTTP/1.1") && t.ends_with("|3000000|3000000"), "{t}");
    assert!(t.contains("x-thing: kept") && !t.contains("made-up") && !t.contains("me@example.test") && t.matches("x-northstar-caller: ").count() == 1 && t.contains(&format!("x-northstar-host: 127.0.0.1:{}", r.port)), "{t}");
    assert_eq!(h.get_all("set-cookie").iter().count(), 2);
    let (_, h, b) = r.get("/gw/long", &[("accept-encoding", "gzip"), ("x-pad", &"p".repeat(2000)), ("if-none-match", "W/\"t\"")]).await;
    assert!(h["etag"] == "W/\"t\"" && text(&unzip(&b)).contains("if-none-match: \"t\""));
    if cfg!(windows) { assert!(t.contains("x-northstar-caller: owner\r"), "{t}"); }
    // Who may not come in
    assert_eq!(r.get("/gw/x", &[("host", "evil.test")]).await.0, 403);
    assert_eq!(r.ask("POST", "/gw/x", &[("origin", "http://evil.test")], vec![]).await.0, 403);
    assert_eq!(r.ask("POST", "/gw/x", &[], vec![]).await.0, 403);
    assert_eq!(r.get("/api/v1/helper/x", &[("authorization", "Bearer nsh_abc")]).await.0, 401);
    assert_eq!(r.get("/api/v1/helper/x", &[]).await.0, 404);
    assert!(text(&r.get("/api/v1/version", &[]).await.2).contains(env!("CARGO_PKG_VERSION")));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_slow_device_slows_nobody() {
    let r = room().await;
    for path in ["/gw/big", "/gw/video"] {
        // It asks, then reads nothing at all. (/gw/video is larger than what is read ahead, so only that one keeps its turn.)
        let mut slow = TcpStream::connect(("127.0.0.1", r.port)).await.unwrap();
        slow.write_all(format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").as_bytes()).await.unwrap();
        tokio::time::sleep(Duration::from_millis(700)).await;
        if path == "/gw/big" {
            let t = Instant::now();
            assert_eq!(r.get("/gw/quick", &[]).await.0, 200);
            assert!(t.elapsed() < Duration::from_millis(500), "waited {:?} for a slow device", t.elapsed());
        }
        let mut b = vec![0; 1 << 20];
        let mut n = 0;
        while n < BIG { let k = slow.read(&mut b).await.unwrap(); assert!(k > 0); n += k; } // and it still gets all of it
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stream_arrives_at_once_and_ends_when_the_device_leaves() {
    let r = room().await;
    let t = Instant::now();
    let mut s = r.raw("GET", "/gw/stream", &[("accept-encoding", "gzip")], vec![]).await;
    assert!(!s.headers().contains_key("content-encoding"));
    assert_eq!(&s.body_mut().frame().await.unwrap().unwrap().into_data().unwrap()[..], b"data: x\n");
    assert!(t.elapsed() < Duration::from_secs(1));
    drop(s);
    for _ in 0..50 { if r.stream_open.load(SeqCst) == 2 { return; } tokio::time::sleep(Duration::from_millis(100)).await; }
    panic!("the gateway was not told");
}

#[tokio::test(flavor = "multi_thread")]
async fn pictures_and_videos_come_from_the_disk() {
    let r = room().await;
    let n = r.seen.load(SeqCst);
    let (s, h, b) = r.get("/gw/file/2026-12/a%20b.mp4", &[("range", "bytes=10-19")]).await;
    assert_eq!((s.as_u16(), h["content-range"].to_str().unwrap(), &b[..]), (206, "bytes 10-19/100", &(10..20u8).collect::<Vec<_>>()[..]));
    let (_, h, b) = r.get("/gw/file/2026-12/a%20b.mp4", &[]).await;
    assert!(b.len() == 100 && h["cache-control"].to_str().unwrap().starts_with("private") && h["content-type"] == "video/mp4");
    for bad in ["/gw/file/.trash/gone.png", "/gw/file/.TRASH/gone.png", "/gw/file/none.png", "/gw/file/", "/gw/file/2026-12"] { assert_eq!(r.get(bad, &[]).await.0, 404, "{bad}"); }
    // An address that the gateway would read in another way reaches neither it nor a file.
    for bad in ["/gw/file/..%2F..%2FEngine%2Fweb%2Findex.html", "/gw/file/%2e%2e/Engine/web/core.js", "/gw/%69nside/notify", "/gw/%63hats/save", "/gw//chats", "/gw/%u0063hats"] { assert_eq!(r.get(bad, &[]).await.0, 400, "{bad}"); }
    let mut s = TcpStream::connect(("127.0.0.1", r.port)).await.unwrap(); // as it is, with nothing in between that tidies it up
    s.write_all(format!("GET /gw/x/../inside/notify HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n", r.port).as_bytes()).await.unwrap();
    let mut b = [0; 12];
    s.read_exact(&mut b).await.unwrap();
    assert_eq!(&b, b"HTTP/1.1 400");
    assert_eq!(r.seen.load(SeqCst), n);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_runs_only_its_own_scripts_and_a_file_is_never_a_page() {
    let r = room().await;
    let rule = |h: &HeaderMap| h.get("content-security-policy").map(|v| v.to_str().unwrap().to_string()).unwrap_or_default();
    // The page (A4): its own files and what stands in it, here the settings. Kept by the browser it has the same rule again.
    let (_, h, b) = r.get("/", &[]).await;
    let (page, csp) = (text(&b), rule(&h));
    let hash = |t: &str| { use base64::Engine; use sha2::Digest; format!("'sha256-{}'", base64::engine::general_purpose::STANDARD.encode(sha2::Sha256::digest(t.as_bytes()))) };
    let inside = page.split("<script>").nth(1).unwrap().split("</script>").next().unwrap();
    assert!(inside.starts_with("window.NORTHSTAR_UI") && csp.contains(&format!("script-src 'self' {};", hash(inside))) && csp.contains("frame-src 'self' http://127.0.0.1:4097;") && csp.contains("frame-ancestors 'self'") && csp.contains("base-uri 'none'"), "{csp}");
    let (s, h, _) = r.get("/", &[("if-none-match", h["etag"].to_str().unwrap())]).await;
    assert_eq!((s.as_u16(), rule(&h)), (304, csp));
    // With Windows' line endings a browser works the hash out from what it reads, not from what was sent.
    std::fs::write(r.root.join("Engine/web/index.html"), "<html lang=\"en\">\r\n<script>\r\nlet a;\r\n</script>").unwrap();
    assert!(rule(&r.get("/", &[]).await.1).contains(&hash("\nlet a;\n")));
    assert_eq!(rule(&r.get("/gw/status", &[]).await.1), "");
    assert!(rule(&r.get("/gw/page", &[]).await.1).starts_with("sandbox; default-src 'none'"), "a page of the gateway's or an engine's");
    assert_eq!(rule(&r.get("/gw/code/raw/demo/index.html", &[]).await.1), "sandbox allow-scripts", "a preview keeps the rule of its own");
    // Files (A3).
    let d = r.root.join("Studio/2026-12");
    for (n, b) in [("page.html", "<script>1</script>"), ("x.xhtml", "<html/>"), ("m.svg", "<svg/>"), ("part.stl", "solid"), ("m.json", "{}"), ("K\u{fc}che.png", "png"), ("s.mp3", "mp3")] { std::fs::write(d.join(n), b).unwrap(); }
    // An older Safari says nothing of who asks. Where reading starts something in Settings, Northstar's own page has to be named (L14).
    let old = |from: &'static str| [("user-agent", "Mozilla/5.0 (Macintosh) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/15.6 Safari/605.1.15"), ("referer", from)];
    let own = Box::leak(format!("http://127.0.0.1:{}/", r.port).into_boxed_str());
    assert_eq!((r.get("/api/v1/manage/updates", &old("https://evil.example/")).await.0.as_u16(), r.get("/api/v1/manage/updates", &old(own)).await.0.as_u16()), (403, 404), "Settings is off here, so the second one only gets that far");
    let link: [(&str, &str); 3] = [("sec-fetch-site", "cross-site"), ("sec-fetch-mode", "navigate"), ("sec-fetch-dest", "document")];
    for base in ["/gw/file/", "/GW/File/"] { for more in [&[][..], &link[..]] {
        if base != "/gw/file/" && !more.is_empty() { continue; } // another site may only link to the address as it is
        for (n, shown) in [("page.html", false), ("x.xhtml", false), ("part.stl", false), ("m.json", false), ("m.svg", true), ("K%C3%BCche.png", true), ("s.mp3", true), ("a%20b.mp4", true)] {
            let (s, h, _) = r.get(&format!("{base}2026-12/{n}"), more).await;
            let (kind, csp) = (h["content-type"].to_str().unwrap(), rule(&h));
            assert!(s == 200 && csp.starts_with("sandbox") && !csp.contains("allow-scripts") && csp.contains("default-src 'none'") && h["x-content-type-options"] == "nosniff", "{n}: {csp}");
            assert_eq!((kind != "application/octet-stream", h.get("content-disposition").is_none()), (shown, shown), "{n}: {kind}");
        }
    } }
}

/// A refused change whose content comes a moment after the question: the refusal arrives, and the connection is not cut (Windows
/// would throw the answer away). What is too big, or never comes, is not waited for.
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_change_gets_its_answer() {
    let r = room().await;
    for (promised, sent, kept) in [(2, 2, true), (200_000, 200_000, true), (2, 0, false), (50_000_000, 0, false)] {
        let mut s = TcpStream::connect(("127.0.0.1", r.port)).await.unwrap();
        let ask = format!("POST /gw/chats/save HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nOrigin: http://127.0.0.1:9\r\nContent-Length: {promised}\r\n\r\n", r.port);
        for _ in 0..2 {
            let t = Instant::now();
            s.write_all(ask.as_bytes()).await.unwrap();
            tokio::time::sleep(Duration::from_millis(20)).await;
            s.write_all(&vec![b'x'; sent]).await.unwrap();
            let mut b = [0u8; 12];
            s.read_exact(&mut b).await.unwrap();
            assert_eq!(&b, b"HTTP/1.1 403", "{promised}");
            assert!(t.elapsed() < Duration::from_secs(4), "{promised}: after {:?}", t.elapsed());
            if !kept { break; }
            let mut rest = [0u8; 4096];
            loop { let n = s.read(&mut rest).await.unwrap(); assert!(n > 0, "{promised}: closed"); if rest[..n].contains(&b'}') { break; } }
        }
    }
    assert_eq!(r.seen.load(SeqCst), 0); // none of it reached the gateway
}

#[test]
fn it_says_when_it_cannot_start_and_ends_with_its_parent() {
    let root = folder();
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let (mut c, port) = start(&root, &["--port", &taken.local_addr().unwrap().port().to_string(), "--beside", "1"]);
    assert_eq!((port, c.wait().unwrap().code()), (None, Some(75)));
    if !cfg!(windows) { std::fs::remove_dir_all(root).unwrap(); return; } // elsewhere only its real parent counts, and that is this test
    let mut parent = Command::new("ping").args(["-n", "30", "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap();
    let (mut c, port) = start(&root, &["--port", "0", "--beside", "1", "--parent", &parent.id().to_string()]);
    assert!(port.is_some());
    std::thread::sleep(Duration::from_millis(300));
    assert!(c.try_wait().unwrap().is_none());
    parent.kill().unwrap(); parent.wait().unwrap();
    let t = Instant::now();
    while c.try_wait().unwrap().is_none() { assert!(t.elapsed() < Duration::from_secs(5), "still there"); std::thread::sleep(Duration::from_millis(50)); }
    std::fs::remove_dir_all(root).unwrap();
}
/// A page that says who it is first and what it wants a moment later (.NET does that) still hears why it was refused. Closing with half a
/// question unread would show it as "the connection was closed".
#[tokio::test(flavor = "multi_thread")]
async fn a_refusal_arrives_although_the_question_was_not_read() {
    let m = room().await;
    let mut s = TcpStream::connect(("127.0.0.1", m.port)).await.unwrap();
    for (origin, len) in [("http://127.0.0.1:9", 2000), ("http://127.0.0.1:9", 60_000)] {
        s.write_all(format!("POST /gw/chats/save HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nOrigin: {origin}\r\nContent-Length: {len}\r\n\r\n", m.port).as_bytes()).await.unwrap();
        tokio::time::sleep(Duration::from_millis(150)).await;
        s.write_all(&vec![b' '; len]).await.unwrap();
        let mut said = Vec::new();
        while !said.ends_with(b"}") { let mut b = [0; 4096]; let n = tokio::time::timeout(Duration::from_secs(5), s.read(&mut b)).await.unwrap().unwrap(); assert!(n > 0, "closed: {}", String::from_utf8_lossy(&said)); said.extend(&b[..n]); }
        assert!(said.starts_with(b"HTTP/1.1 403"), "{}", String::from_utf8_lossy(&said));
    }
    // One that never sends the rest, or says that there is a lot of it, waits for nothing.
    for len in [500, 900_000_000] {
        let t = Instant::now();
        let mut s = TcpStream::connect(("127.0.0.1", m.port)).await.unwrap();
        s.write_all(format!("POST /gw/chats/save HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nOrigin: http://127.0.0.1:9\r\nContent-Length: {len}\r\n\r\n", m.port).as_bytes()).await.unwrap();
        let mut b = [0; 12];
        s.read_exact(&mut b).await.unwrap();
        assert!(&b == b"HTTP/1.1 403" && t.elapsed() < Duration::from_secs(3), "{:?}", t.elapsed());
    }
}
