//! What lies on the disk, read as a stranger would: a sentence that was written into Northstar is in none of the store's files, also when
//! the program is ended in the middle of anything. And the recovery code, as a person uses it.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use serde_json::json;
use std::{io::{Read, Write}, net::TcpStream, path::{Path, PathBuf}, process::{Child, Command, Stdio}, time::Duration};

const SAID: &str = "Nine herons keep the blue buttons of Odelia Quist";
const EXE: &str = env!("CARGO_BIN_EXE_northstar");

struct Room(PathBuf);
impl Drop for Room { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn all(dir: &Path, out: &mut Vec<PathBuf>) { for e in std::fs::read_dir(dir).into_iter().flatten().flatten() { if e.path().is_dir() { all(&e.path(), out) } else { out.push(e.path()) } } }
/// No picture at all, but bytes that are easy to find again.
fn picture() -> Vec<u8> { b"PICTURE-of-the-heron-".iter().copied().cycle().take(40_000).collect() }
/// The sentence and the picture, in every shape in which a program could have written them down.
fn shapes() -> Vec<Vec<u8>> {
    let hash = { use sha2::Digest; sha2::Sha256::digest(picture()).to_vec() };
    let mut l = vec![SAID.into(), SAID[5..30].into(), SAID.encode_utf16().flat_map(u16::to_le_bytes).collect(), b"PICTURE-of-the-heron-".to_vec(), B64.encode(picture())[..60].into(), hash.iter().map(|b| format!("{b:02x}")).collect::<String>().into_bytes(), hash];
    for i in 0..3 { l.push(B64.encode(&SAID[i..i + 36])[..44].into()); }
    l
}
fn found(files: &[PathBuf]) -> Vec<String> {
    let l = shapes();
    files.iter().filter_map(|f| { let b = std::fs::read(f).ok()?; let name = f.display().to_string(); (l.iter().any(|s| b.windows(s.len()).any(|w| w == &s[..])) || name.contains("heron")).then_some(name) }).collect()
}
impl Room {
    /// A made-up Northstar whose old files hold the sentence in every place where a person can write one.
    fn new(name: &str) -> Room {
        let r = Room(std::env::temp_dir().join(format!("ns-sealed-{name}-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&r.0);
        for d in ["Engine/web", "Engine/config", "Mine/Chats/.trash", "Mine/Studio/.trash"] { std::fs::create_dir_all(r.0.join(d)).unwrap(); }
        let w = |n: &str, t: String| std::fs::write(r.0.join(n), t).unwrap();
        w("Engine/web/index.html", "<html></html>".into());
        w("Engine/config/paths.json", json!({ "chats": r.0.join("Mine/Chats"), "studio": r.0.join("Mine/Studio") }).to_string());
        w("Engine/config/northstar.json", json!({ "myOwn": SAID }).to_string());
        for i in 0..8 { w(&format!("Mine/Chats/c_sealed{i:03}.json"), chat(i, 3)); }
        w("Mine/Chats/.trash/c_gone00001.json", chat(9, 3).replace("c_sealed009", "c_gone00001"));
        w("Mine/Chats/c_broken001.json", format!("{{\"id\":\"c_broken001\",\"title\":\"{SAID}\","));
        w("Mine/Chats/memory.json", json!({ "enabled": true, "items": [{ "id": "m_0123456789ab", "text": SAID, "at": 5, "topic": "other", "from": "you" }] }).to_string());
        w("Mine/Studio/gallery.jsonl", format!("{}\r\n{{\"id\":\"j2-0\",\"prompt\":\"{SAID}\",\r\n", json!({ "id": "j1-0", "file": "2026-12/a.png", "prompt": SAID, "created": 1 })));
        r
    }
    fn data(&self) -> PathBuf { self.0.join("Mine/Data") }
    fn command(&self, a: &[&str]) -> Command { let mut c = Command::new(EXE); c.arg("data").args(a).arg("--root").arg(self.0.join("Engine")).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()); c }
    fn run(&self, a: &[&str], typed: &str) -> (Option<i32>, String) {
        let mut p = self.command(a).stdin(Stdio::piped()).spawn().unwrap();
        p.stdin.take().unwrap().write_all(typed.as_bytes()).unwrap();
        let o = p.wait_with_output().unwrap();
        assert!(!String::from_utf8_lossy(&o.stderr).contains(&SAID[5..30]), "the log says what somebody wrote");
        (o.status.code(), String::from_utf8(o.stdout).unwrap())
    }
    /// Everything that isn't an old file, a full copy of those, or a settings file.
    fn stored(&self) -> Vec<PathBuf> {
        let mut l = Vec::new();
        all(&self.0, &mut l);
        l.retain(|p| !["Mine/Chats", "Mine/Studio", "Mine/Data/before", "Engine/config", "Engine/web"].iter().any(|d| p.starts_with(self.0.join(d))));
        l
    }
    fn serve(&self) -> (Child, u16) {
        std::fs::write(self.0.join("Engine/config/engine-room.json"), "{}").unwrap();
        let copy = self.0.join("Copy");
        let mut c = Command::new(EXE).args(["serve", "--port", "0", "--beside", "1", "--root"]).arg(self.0.join("Engine")).arg("--data").arg(copy).stdout(Stdio::piped()).spawn().unwrap();
        let (mut out, mut b) = (String::new(), [0u8; 1]);
        while !out.ends_with('\n') { if c.stdout.as_mut().unwrap().read(&mut b).unwrap() == 0 { break; } out.push(b[0] as char); }
        let port = out.trim().strip_prefix("listening on ").unwrap_or_else(|| panic!("{out}")).parse().unwrap();
        (c, port)
    }
}
fn chat(i: usize, n: usize) -> String {
    let m: Vec<_> = (0..n).map(|j| json!({ "id": format!("m{j}"), "role": if j % 2 == 0 { "user" } else { "assistant" }, "text": format!("{SAID} {i} {j}"), "images": if j == 0 { json!([format!("data:image/png;base64,{}", B64.encode(picture()))]) } else { json!([]) } })).collect();
    json!({ "id": format!("c_sealed{i:03}"), "title": format!("{SAID} {i}"), "created": 1, "updated": n, "messages": m }).to_string()
}
/// One request. None: it was cut off.
fn ask(port: u16, method: &str, path: &str, body: &str) -> Option<(u16, String)> {
    let mut c = TcpStream::connect(("127.0.0.1", port)).ok()?;
    c.set_read_timeout(Some(Duration::from_secs(20))).ok()?;
    write!(c, "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).ok()?;
    let mut t = String::new();
    c.read_to_string(&mut t).ok()?;
    let (head, body) = t.split_once("\r\n\r\n")?;
    Some((head.split(' ').nth(1)?.parse().ok()?, body.to_string()))
}

#[test]
fn the_sentence_is_in_no_file_after_the_move_a_check_and_damage() {
    let r = Room::new("move");
    let (code, t) = r.run(&["import"], "");
    assert!(code == Some(0), "{t}");
    let l = r.stored();
    let has = |n: &str| l.iter().any(|p| p.to_str().unwrap().replace('\\', "/").contains(n));
    for n in ["Data/northstar.db", "Data/northstar.key", "Data/attachments/", "Data/unreadable/", "Data/reports/"] { assert!(has(n), "{n} is not among {l:?}"); }
    assert_eq!(found(&l), [""; 0]);
    // The search itself works: it finds all of it in the old files.
    let mut old = Vec::new();
    all(&r.0.join("Mine/Chats"), &mut old);
    assert_eq!(found(&old).len(), 11);
    // The day's copy, and a damaged database that was put aside.
    assert_eq!(r.run(&["check"], "").0, Some(0));
    let p = r.data().join("northstar.db");
    let mut b = std::fs::read(&p).unwrap();
    let n = b.len();
    b[n / 2..].fill(7);
    std::fs::write(&p, b).unwrap();
    let (code, t) = r.run(&["check"], "");
    assert!(code == Some(0) && t.contains("took its place"), "{t}");
    let l = r.stored();
    assert!(l.iter().any(|p| p.to_str().unwrap().contains("damaged-")) && l.iter().any(|p| p.to_str().unwrap().contains("backups")));
    assert_eq!(found(&l), [""; 0]);
    // A sealed file can be taken out again, by this account.
    let aside = l.iter().find(|p| p.to_str().unwrap().contains("c_broken001")).unwrap();
    let name = format!("unreadable/{}", aside.file_name().unwrap().to_str().unwrap());
    let to = r.0.join("Mine/Chats/out.txt");
    assert_eq!(r.run(&["take-out", &name, to.to_str().unwrap()], "").0, Some(0));
    assert_eq!(std::fs::read(&to).unwrap(), std::fs::read(r.0.join("Mine/Chats/c_broken001.json")).unwrap());
    // A wrong name does no harm, least of all that of the database.
    let names = || { let mut l = r.stored(); l.sort(); l };
    let was = names();
    for bad in ["northstar.db", "unreadable/../northstar.db", "backups/northstar.key", "unreadable/none"] { let (code, t) = r.run(&["take-out", bad, r.0.join("Mine/Chats/no.txt").to_str().unwrap()], ""); assert!(code == Some(1) && !t.contains("readable copy is"), "{bad}: {t}"); }
    assert!(names() == was && !r.0.join("Mine/Chats/no.txt").exists());
}
/// Ended at every moment of the move, and in the middle of saving: nothing readable is left anywhere, and the next start goes on.
#[test]
fn the_sentence_is_in_no_file_wherever_the_program_is_ended() {
    let r = Room::new("ended");
    let begun = std::time::Instant::now();
    assert_eq!(r.command(&["import"]).status().unwrap().code(), Some(0));
    let whole = begun.elapsed().as_micros() as u64;
    for i in 0..40 {
        std::fs::remove_dir_all(r.data()).unwrap();
        let mut p = r.command(&["import"]).spawn().unwrap();
        std::thread::sleep(Duration::from_micros(whole * i / 38));
        let _ = p.kill();
        let _ = p.wait();
        assert_eq!(found(&r.stored()), [""; 0], "ended after {i}/38 of the move");
        let (code, t) = r.run(&["import"], "");
        assert!(code == Some(0), "after {i}/38: {t}");
    }
    // The same while it answers. Every save that was answered is there afterwards, and opens.
    let to = r.0.join("Copy");
    assert_eq!(r.run(&["import", "--copy-to", to.to_str().unwrap()], "").0, Some(0));
    // The copies of the old lists in there are old files as well.
    let ours = || { let mut l = r.stored(); l.retain(|p| ["Chats", "Studio", "before", "config"].iter().all(|d| !p.starts_with(to.join(d)))); l };
    let (mut answered, mut log) = (0, false);
    for round in 0..25u64 {
        let (mut p, port) = r.serve();
        if answered > 0 { let (code, b) = ask(port, "GET", "/gw/chats/c_sealed001", "").unwrap(); let v: serde_json::Value = serde_json::from_str(&b).unwrap(); assert!(code == 200 && v["messages"].as_array().unwrap().len() >= answered && v["messages"][0]["images"][0].as_str().unwrap().ends_with(&B64.encode(picture())), "round {round}: {}", v["messages"].as_array().unwrap().len()); }
        let end = std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(3 + round * 7)); let _ = p.kill(); let _ = p.wait(); });
        for n in answered + 1.. { match ask(port, "POST", "/gw/chats/save", &chat(1, n)) { Some((200, _)) => answered = n, Some(o) => panic!("{o:?}"), None => break } }
        end.join().unwrap();
        let l = ours();
        log |= l.iter().any(|p| p.to_str().unwrap().ends_with("-wal") && std::fs::metadata(p).unwrap().len() > 0);
        assert_eq!(found(&l), [""; 0], "round {round}");
    }
    assert!(log && answered > 25, "the database's own log was among them, {answered} saves");
}
/// As a person does it: the code once from the screen, typed back, and on another computer.
#[test]
fn a_person_makes_a_code_checks_it_and_opens_the_store_elsewhere_with_it() {
    let r = Room::new("code");
    let (code, t) = r.run(&["recovery-code"], "");
    assert!(code == Some(1) && t.contains("not been moved") && !r.data().exists(), "{t}");
    let (code, t) = r.run(&["locks"], "");
    assert!(code == Some(0) && t.contains(": it would") && !r.data().exists(), "{t}");
    assert_eq!(r.run(&["import"], "").0, Some(0));
    assert!(r.run(&["locks"], "").1.contains(": yes"));
    let shown = |t: &str| t.lines().map(str::trim).find(|l| l.len() == 34 && l.matches('-').count() == 6).unwrap().to_string();
    let (code, t) = r.run(&["recovery-code"], "");
    assert!(code == Some(1) && t.contains("It was not checked"), "{t}");
    let unchecked = shown(&t);
    let mut p = r.command(&["recovery-code"]).stdin(Stdio::piped()).spawn().unwrap();
    let (mut t, mut b) = (String::new(), [0u8; 256]);
    while !t.contains("to check it:") { let n = p.stdout.as_mut().unwrap().read(&mut b).unwrap(); t.push_str(std::str::from_utf8(&b[..n]).unwrap()); }
    let paper = shown(&t);
    writeln!(p.stdin.as_mut().unwrap(), "{}\n{}", &paper[..20], paper.to_lowercase()).unwrap();
    let o = p.wait_with_output().unwrap();
    let t = String::from_utf8(o.stdout).unwrap();
    assert!(o.status.success() && t.contains("28 letters") && t.contains("counts from now on"), "{t}");
    // Neither code is written down anywhere, whole or in part, or said to the log.
    assert!(!String::from_utf8_lossy(&o.stderr).contains(&paper[..9]));
    let mut l = Vec::new();
    all(&r.0, &mut l);
    for f in &l { let b = std::fs::read(f).unwrap(); for c in [&unchecked, &paper] { for s in [c.clone(), c.replace('-', ""), c[..14].into()] { assert!(!b.windows(s.len()).any(|w| w == s.as_bytes()), "{}", f.display()); } } }
    // Ended anywhere while a newer code is made: the one on paper still counts, below.
    let begun = std::time::Instant::now();
    assert_eq!(r.command(&["recovery-code"]).output().unwrap().status.code(), Some(1));
    let whole = begun.elapsed().as_micros() as u64;
    for i in 0..30 {
        let mut p = r.command(&["recovery-code"]).spawn().unwrap();
        std::thread::sleep(Duration::from_micros(whole * i / 28));
        let _ = p.kill();
        let _ = p.wait();
        assert!(r.run(&["locks"], "").1.contains(": yes"), "ended after {i}/28");
    }
    assert_eq!(r.run(&["check"], "").0, Some(0));
    // Another computer: the system's lock opens nothing there.
    for f in ["northstar.key", "backups/northstar.key"] { let p = r.data().join(f); let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap(); for l in v["locks"].as_array_mut().unwrap() { if l["kind"] != "recovery" { l["sealed"] = json!("AAAA"); } } std::fs::write(&p, v.to_string()).unwrap(); }
    let (code, t) = r.run(&["check"], "");
    assert!(code == Some(1) && t.contains("The store is locked") && t.contains("northstar data recover"), "{t}");
    let (code, t) = r.run(&["recover"], &format!("{unchecked}\n{unchecked}\n"));
    assert!(code == Some(1) && t.contains("doesn't open this store") && t.contains("stays closed"), "{t}");
    assert_eq!(r.run(&["check"], "").0, Some(1));
    let (code, t) = r.run(&["recover"], &format!("{paper}\n"));
    assert!(code == Some(0), "{t}");
    let (code, t) = r.run(&["check"], "");
    assert!(code == Some(0) && t.contains("\"recovery\": \"checked\"") && t.contains("\"chats\": 8"), "{t}");
}
