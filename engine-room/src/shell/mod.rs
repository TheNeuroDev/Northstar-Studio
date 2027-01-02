//! Northstar's own window: the page, and nothing of a browser around it.
//!
//!   northstar window --root C:\Northstar\Engine [--port 1240] [--data <folder>]
//!
//! A program of its own beside the front door, so closing it gives its memory back. It shows one address, this computer's
//! front door, and shows the door its key once (secrets\shell-key.txt, made new at each start of the door). With
//! `"shell": "new"` in config\engine-room.json the door then answers, at this computer, only this window (access.rs).
//! Every other address is handed to the person's everyday browser and never shown in here.
//!
//! What is in this file runs and is tested on every system. The window itself (window.rs) is for Windows, on the engine
//! that Windows brings (WebView2), in a folder of its own: `--data`, by default %LOCALAPPDATA%\Northstar\Window.
#![cfg_attr(not(windows), allow(dead_code))]
use std::{io::{Read, Write}, net::{Ipv4Addr, SocketAddr, TcpStream}, path::{Path, PathBuf}, process::ExitCode, time::{Duration, Instant}};

#[cfg(windows)]
mod window;

#[derive(Debug, PartialEq, Eq)]
pub struct Ask {
    pub root: PathBuf,
    pub port: u16,
    /// The folder the window's engine keeps its own things in: nothing of the person's everyday browser is in it or near it.
    pub data: PathBuf,
}
/// `local`: this account's own folder for programs' data (%LOCALAPPDATA%).
fn args(mut a: impl Iterator<Item = String>, local: Option<PathBuf>) -> Result<Ask, String> {
    let (mut root, mut port, mut data) = (None, 1240, None);
    while let Some(k) = a.next() {
        let v = a.next().ok_or_else(|| format!("{k} needs a value"))?;
        match k.as_str() { "--root" => root = Some(PathBuf::from(&v)), "--port" => port = v.parse().map_err(|_| format!("{k}: {v} is not a number"))?, "--data" => data = Some(PathBuf::from(&v)), _ => return Err(format!("{k} is not known")) }
    }
    let data = data.or_else(|| local.map(|l| l.join("Northstar").join("Window"))).ok_or("--data is missing, and this account has no folder for programs' own data")?;
    Ok(Ask { root: root.ok_or("--root is missing")?, port, data })
}
/// The address the window shows, and the only one.
pub fn origin(port: u16) -> String { format!("http://localhost:{port}") }
/// Is this address Northstar's own? Only then may it be shown in the window. A longer port number or a name that merely
/// begins like Northstar's is another place.
pub fn inside(url: &str, origin: &str) -> bool { url.strip_prefix(origin).is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '?', '#'])) }
/// An address that may be handed to the person's everyday browser: a web page, and nothing that starts a program.
pub fn for_the_browser(url: &str) -> bool { let u = url.to_ascii_lowercase(); (u.starts_with("https://") || u.starts_with("http://")) && !url.contains(|c: char| c.is_control() || c == '"') }
/// The key of this start of the front door, if the door wrote one (it does while the window rule is on).
pub fn key(root: &Path) -> Option<String> {
    std::fs::read_to_string(root.join("secrets").join("shell-key.txt")).ok().map(|k| k.trim().to_string()).filter(|k| k.len() == 64 && k.bytes().all(|b| b.is_ascii_hexdigit()))
}
/// Does anything answer at the front door's place? The question is one that tells nothing and that the door answers anyone
/// at this computer; it is also what makes a door whose switch was just turned write the key.
fn answers(port: u16) -> bool {
    let Ok(mut s) = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), Duration::from_secs(1)) else { return false };
    let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
    if s.write_all(format!("GET /api/v1/version HTTP/1.1\r\nHost: localhost:{port}\r\nConnection: close\r\n\r\n").as_bytes()).is_err() { return false; }
    let mut first = [0u8; 7];
    s.read_exact(&mut first).is_ok() && &first == b"HTTP/1."
}
/// Northstar may still be starting: the window waits for it, and gives up with a plain sentence.
fn wait_for_door(port: u16, patience: Duration) -> Result<(), String> {
    let since = Instant::now();
    loop {
        if answers(port) { return Ok(()); }
        if since.elapsed() >= patience { return Err(format!("Northstar isn't running at {}. Start Northstar, then open its window again.", origin(port))); }
        std::thread::sleep(Duration::from_millis(400));
    }
}

pub fn command() -> ExitCode {
    let ask = match args(std::env::args().skip(2), std::env::var_os("LOCALAPPDATA").map(PathBuf::from)) { Ok(a) => a, Err(m) => { println!("{m}"); return ExitCode::from(2); } };
    if !ask.root.join("web").join("index.html").is_file() { println!("{} is not Northstar's Engine folder", ask.root.display()); return ExitCode::from(2); }
    #[cfg(not(windows))]
    { println!("Northstar's own window is for Windows for now."); ExitCode::from(2) }
    #[cfg(windows)]
    {
        if window::show_the_open_one() { return ExitCode::SUCCESS; }
        crate::log::start(&ask.root);
        match wait_for_door(ask.port, Duration::from_secs(20)).and_then(|()| window::open(&ask)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(m) => { crate::log::line(&format!("window: {m}")); println!("{m}"); ExitCode::FAILURE }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    fn words(a: &[&str]) -> impl Iterator<Item = String> { a.iter().map(|s| (*s).to_string()).collect::<Vec<_>>().into_iter() }
    #[test]
    fn what_it_is_started_with() {
        let local = Some(PathBuf::from("L"));
        assert_eq!(args(words(&["--root", "E"]), local.clone()), Ok(Ask { root: "E".into(), port: 1240, data: PathBuf::from("L").join("Northstar").join("Window") }));
        assert_eq!(args(words(&["--port", "1250", "--data", "D", "--root", "E"]), None), Ok(Ask { root: "E".into(), port: 1250, data: "D".into() }));
        for bad in [&[][..], &["--root"], &["--root", "E", "--port", "x"], &["--root", "E", "--what", "1"]] { assert!(args(words(bad), local.clone()).is_err(), "{bad:?}"); }
        assert!(args(words(&["--root", "E"]), None).is_err()); // nowhere to keep the engine's own things
    }
    #[test]
    fn only_northstars_own_address_is_shown_inside() {
        let o = origin(1240);
        for u in ["http://localhost:1240", "http://localhost:1240/", "http://localhost:1240/files?x=1", "http://localhost:1240?x", "http://localhost:1240#top", "http://localhost:1240/gw/file/a%20b.png"] { assert!(inside(u, &o), "{u}"); }
        for u in ["", "http://localhost:12400/", "http://localhost:1240.evil.example/", "http://localhost:1240@evil.example/", "https://localhost:1240/", "http://127.0.0.1:1240/", "http://localhost/", "http://evil.example/http://localhost:1240/", "about:blank", "file:///C:/x", "HTTP://LOCALHOST:1240/"] { assert!(!inside(u, &o), "{u}"); }
    }
    #[test]
    fn only_web_pages_go_to_the_everyday_browser() {
        for u in ["https://example.test/", "http://example.test/a?b=c#d", "HTTPS://EXAMPLE.TEST"] { assert!(for_the_browser(u), "{u}"); }
        for u in ["", "file:///C:/Windows/System32/calc.exe", "ms-settings:", "javascript:alert(1)", "mailto:a@example.test", "C:\\x.exe", "https://example.test/\" & calc", "https://example.test/\n"] { assert!(!for_the_browser(u), "{u}"); }
    }
    #[test]
    fn the_key_is_read_only_when_it_looks_like_one() {
        let root = std::env::temp_dir().join(format!("ns-shell-{}", std::process::id()));
        std::fs::create_dir_all(root.join("secrets")).unwrap();
        assert_eq!(key(&root), None);
        let k = "0123456789abcdef".repeat(4);
        for (text, want) in [(format!("{k}\r\n"), Some(k.clone())), (k.clone(), Some(k.clone())), (String::new(), None), ("short".into(), None), (format!("{k}0"), None), (k.replace('0', "x"), None)] {
            std::fs::write(root.join("secrets/shell-key.txt"), &text).unwrap();
            assert_eq!(key(&root), want, "{text:?}");
        }
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn it_waits_for_the_front_door_and_says_when_none_comes() {
        let l = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = l.local_addr().unwrap().port();
        let t = std::thread::spawn(move || { let (mut s, _) = l.accept().unwrap(); let mut b = [0u8; 512]; let n = s.read(&mut b).unwrap(); s.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n").unwrap(); String::from_utf8_lossy(&b[..n]).into_owned() });
        assert!(wait_for_door(port, Duration::from_secs(5)).is_ok()); // any answer: somebody is there
        let asked = t.join().unwrap();
        assert!(asked.starts_with("GET /api/v1/version HTTP/1.1\r\n") && asked.contains(&format!("Host: localhost:{port}\r\n")), "{asked}");
        let said = wait_for_door(port, Duration::ZERO).unwrap_err(); // the listener is gone
        assert!(said.contains("isn't running") && said.contains(&format!("localhost:{port}")), "{said}");
    }
}
