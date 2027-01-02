//! A made-up internet for the tests: http://127.0.0.1:<port>/<host>/<path> stands for https://<host>/<path>. It can do all that a site can
//! do wrong.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic, dead_code)]
use std::{collections::HashMap, sync::{Arc, Mutex}, time::Duration};
use tokio::{io::{AsyncReadExt, AsyncWriteExt}, net::{TcpListener, TcpStream}};

/// What the site does with one file.
#[derive(Clone)]
pub struct Made { pub body: Vec<u8>, /// Hugging Face says the checksum before it sends you on.
    pub sha: Option<String>, pub tag: String, /// The connection is cut after so many bytes, each time.
    pub cut: Option<usize>, /// Only the first so many times.
    pub cuts: usize, /// Knows no parts: always sends all of it.
    pub whole_only: bool, /// Goes on so far from where it was asked to, once.
    pub off: usize, pub code: u16, pub more: String, /// Says it is this long.
    pub says: Option<usize>, pub slow: Duration }
impl Made { pub fn of(body: &[u8]) -> Made { Made { body: body.into(), sha: None, tag: "v1".into(), cut: None, cuts: usize::MAX, whole_only: false, off: 0, code: 200, more: String::new(), says: None, slow: Duration::ZERO } } }
pub type Post = (String, String, Vec<u8>);
#[derive(Clone)]
pub struct Site { pub at: String, files: Arc<Mutex<HashMap<String, Made>>>, pub asked: Arc<Mutex<Vec<String>>>, /// What was sent here: the path, the head, the content.
    pub sent: Arc<Mutex<Vec<Post>>> }
impl Site {
    pub async fn new() -> Site {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let s = Site { at: format!("http://{}", l.local_addr().unwrap()), files: Arc::default(), asked: Arc::default(), sent: Arc::default() };
        let me = s.clone();
        tokio::spawn(async move { while let Ok((c, _)) = l.accept().await { let me = me.clone(); tokio::spawn(async move { let _ = me.talk(c).await; }); } });
        s
    }
    pub fn put(&self, path: &str, m: Made) { self.files.lock().unwrap().insert(path.into(), m); }
    pub fn change(&self, path: &str, f: impl FnOnce(&mut Made)) { f(self.files.lock().unwrap().get_mut(path).unwrap()); }
    pub fn asked(&self, path: &str) -> Vec<String> { self.asked.lock().unwrap().iter().filter(|a| a.starts_with(&format!("{path} "))).cloned().collect() }
    async fn talk(&self, mut c: TcpStream) -> std::io::Result<()> {
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") { let mut b = [0]; if c.read(&mut b).await? == 0 { return Ok(()); } head.push(b[0]); }
        let head = String::from_utf8(head).unwrap();
        let path = head.split(' ').nth(1).unwrap().to_string();
        let line = |n: &str| head.lines().find_map(|l| l.split_once(": ").filter(|(k, _)| k.eq_ignore_ascii_case(n))).map(|(_, v)| v.to_string());
        let range = line("range");
        self.asked.lock().unwrap().push(format!("{path} {} {}", range.clone().unwrap_or_default(), line("authorization").unwrap_or_default()));
        // As Hugging Face does it: the first address says what it is, and sends you on to where it lies.
        let known = self.files.lock().unwrap().get(&path).cloned();
        if head.starts_with("POST ") { let mut b = vec![0; line("content-length").and_then(|n| n.parse().ok()).unwrap_or(0)]; c.read_exact(&mut b).await?; self.sent.lock().unwrap().push((path.clone(), head.clone(), b)); }
        if let Some(name) = path.strip_prefix("/huggingface.co/") && let Some(m) = known.clone() && m.code == 200 && !name.is_empty() {
            let sha = m.sha.clone().unwrap_or_default();
            let mut s = m.clone();
            s.sha = None;
            self.files.lock().unwrap().insert(format!("/cdn.example/{name}"), s);
            return c.write_all(format!("HTTP/1.1 302 Found\r\nlocation: https://cdn.example/{name}\r\nx-linked-etag: \"{sha}\"\r\nx-linked-size: {}\r\nx-repo-commit: abc\r\ncontent-length: 0\r\nconnection: close\r\n\r\n", m.body.len()).as_bytes()).await;
        }
        let Some(m) = known else { return c.write_all(b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n").await };
        if m.code != 200 { return c.write_all(format!("HTTP/1.1 {} No\r\n{}content-length: 0\r\nconnection: close\r\n\r\n", m.code, m.more).as_bytes()).await; }
        if range.is_some() && let Some(m) = self.files.lock().unwrap().get_mut(&path) { m.off = 0; }
        let all = m.body.len();
        let r = range.filter(|_| !m.whole_only).and_then(|r| { let (a, b) = r.strip_prefix("bytes=")?.split_once('-')?; Some((a.parse::<usize>().ok()? + m.off, b.parse::<usize>().map_or(all, |b| (b + 1).min(all)))) });
        let (code, a, b, extra) = match r { Some((a, _)) if a >= all => return c.write_all(format!("HTTP/1.1 416 No\r\ncontent-range: bytes */{all}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n").as_bytes()).await, Some((a, b)) => ("206 Partial Content", a, b, format!("content-range: bytes {a}-{}/{all}\r\n", b - 1)), None => ("200 OK", 0, all, String::new()) };
        let body = &m.body[a..b];
        c.write_all(format!("HTTP/1.1 {code}\r\netag: \"{}\"\r\n{extra}{}content-length: {}\r\nconnection: close\r\n\r\n", m.tag, m.more, m.says.unwrap_or(body.len())).as_bytes()).await?;
        let cut = m.cut.filter(|_| m.cuts > 0 && body.len() > 1);
        if cut.is_some() && let Some(m) = self.files.lock().unwrap().get_mut(&path) { m.cuts = m.cuts.saturating_sub(1); }
        for p in body[..cut.unwrap_or(body.len()).min(body.len())].chunks(if m.slow.is_zero() { 65536 } else { 4096 }) { c.write_all(p).await?; if !m.slow.is_zero() { tokio::time::sleep(m.slow).await; } }
        c.flush().await
    }
}

pub fn model(n: usize, seed: u8) -> Vec<u8> { b"GGUF".iter().copied().chain((0..n).map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed).wrapping_add((i >> 8) as u8))).collect() }
