#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::*;
use std::{io::Cursor, path::PathBuf, process::Command};

const AT: i64 = 1_798_712_430_000; // 31.12.2026, an even second as DOS keeps it
fn made() -> Vec<u8> {
    let mut w = Writer::new(Vec::new());
    w.text("about.json", AT, b"{\"a\":1}").unwrap();
    let p = w.add("gallery/files/2026-12/b\u{e9} \u{1f4f7}.png", AT, false, 5120, &mut (0..=255u8).cycle().take(5120).collect::<Vec<_>>().as_slice(), &mut |_| Ok(())).unwrap();
    assert!(p.bytes == 5120 && p.broken.is_none() && p.sha256 == crate::sha256_hex(&(0..=255u8).cycle().take(5120).collect::<Vec<_>>()));
    w.text("long/one.txt", AT, &[b'x'; 5000]).unwrap();
    w.text("long/none.txt", AT, b"").unwrap();
    w.folder("code/empty", AT).unwrap();
    w.end().unwrap()
}
fn open(b: &[u8]) -> io::Result<Reader<Cursor<Vec<u8>>>> { Reader::open(Cursor::new(b.to_vec())) }
fn why(b: &[u8]) -> String { match open(b) { Err(e) => e.to_string(), Ok(mut r) => { for i in 0..r.entries.len() { if let Err(e) = r.whole(i, 1 << 40) { return e.to_string(); } } "fine".into() } } }

#[test]
fn what_is_written_is_read() {
    let mut r = open(&made()).unwrap();
    assert_eq!(r.entries.iter().map(|e| (e.name.as_str(), e.bytes, e.ms)).collect::<Vec<_>>(), [("about.json", 7, AT), ("gallery/files/2026-12/b\u{e9} \u{1f4f7}.png", 5120, AT), ("long/one.txt", 5000, AT), ("long/none.txt", 0, AT), ("code/empty/", 0, AT)]);
    assert_eq!((r.json(0, 100).unwrap()["a"].clone(), r.whole(1, 1 << 20).unwrap(), r.whole(3, 5).unwrap()), (1.into(), (0..=255u8).cycle().take(5120).collect(), Vec::new()));
    assert!(r.whole(1, 5119).unwrap_err().to_string().contains("too big"));
    assert_eq!((r.find("long/one.txt"), r.find("nope")), (Some(2), None));
}
#[test]
fn pythons_file_is_read() {
    let mut r = open(include_bytes!("fixtures/python.zip")).unwrap();
    assert_eq!(r.entries.iter().map(|e| (e.name.as_str(), e.bytes)).collect::<Vec<_>>(), [("about.json", 7), ("gallery/files/2026-12/b\u{e9} \u{1f4f7}.png", 5120), ("long/one.txt", 5000), ("code/empty/", 0)]);
    assert_eq!((r.whole(1, 1 << 20).unwrap(), r.whole(2, 5000).unwrap()), ((0..=255u8).cycle().take(5120).collect(), vec![b'x'; 5000]));
    let days = |t: &str| Command::new("date").args(["-u", "-d", t, "+%s"]).output().ok().and_then(|o| String::from_utf8(o.stdout).ok()?.trim().parse::<i64>().ok());
    if let Some(s) = days("2026-12-31 10:20:30") { assert_eq!(r.entries[0].ms, s * 1000); }
    assert_eq!(moment(33, 0), 315_532_800_000, "the first day of 1980");
}
/// Other programs read what is written here: Python's own module and `unzip -t`, where they are.
fn others(p: &std::path::Path, n: usize) {
    let said = |c: &mut Command| match c.output() { Ok(o) => Some((o.status.success(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))), Err(_) => None };
    for py in ["python3", "python"] { if let Some((ok, t)) = said(Command::new(py).args(["-I", "-c", "import sys, zipfile; z = zipfile.ZipFile(sys.argv[1]); print(z.testzip(), len(z.namelist()), z.infolist()[0].date_time[0])"]).arg(p)) && !t.contains("not found") { assert!(ok && t.trim() == format!("None {n} 2026"), "{t}"); println!("python read it"); break; } }
    if let Some((ok, t)) = said(Command::new("unzip").arg("-tqq").arg(p)) { assert!(ok, "{t}"); println!("unzip read it"); }
}
fn file(name: &str) -> PathBuf { std::env::temp_dir().join(format!("ns-zip-{}-{name}.zip", std::process::id())) }
#[test]
fn other_programs_read_it() {
    let p = file("small");
    std::fs::write(&p, made()).unwrap();
    others(&p, 5);
    // More files than the short numbers can count.
    let mut w = Writer::new(io::BufWriter::new(std::fs::File::create(&p).unwrap()));
    for i in 0..70_000 { w.add(&format!("a/{i}.txt"), AT, false, 1, &mut &b"x"[..], &mut |_| Ok(())).unwrap(); }
    w.end().unwrap();
    assert_eq!(Reader::open(std::fs::File::open(&p).unwrap()).unwrap().entries.len(), 70_000);
    others(&p, 70_000);
    std::fs::remove_file(p).unwrap();
}
/// Over 4 GB, one big file and one behind it. Takes a minute and 9 GB: `cargo test over_four -- --ignored`.
#[test]
#[ignore = "9 GB"]
fn over_four_gigabytes() {
    let p = file("big");
    let mut w = Writer::new(io::BufWriter::with_capacity(1 << 20, std::fs::File::create(&p).unwrap()));
    let big = (4u64 << 30) + 12_345;
    w.add("models/llm/big.gguf", AT, false, big, &mut io::repeat(7), &mut |_| Ok(())).unwrap();
    w.add("packed.txt", AT, true, big, &mut io::repeat(b'x'), &mut |_| Ok(())).unwrap();
    w.text("behind.txt", AT, b"still here").unwrap();
    w.end().unwrap();
    let mut r = Reader::open(std::fs::File::open(&p).unwrap()).unwrap();
    assert_eq!((r.entries[0].bytes, r.entries[1].bytes, r.whole(2, 100).unwrap()), (big, big, b"still here".to_vec()));
    assert_eq!(io::copy(&mut r.read(0).unwrap(), &mut io::sink()).unwrap(), big);
    others(&p, 3);
    std::fs::remove_file(p).unwrap();
}
#[test]
fn a_file_that_changes_while_it_is_read() {
    let mut w = Writer::new(Vec::new());
    assert!(w.add("grew.txt", AT, true, 3, &mut &b"abcdef"[..], &mut |_| Ok(())).unwrap().broken.is_none());
    assert!(w.add("shrank.txt", AT, true, 9, &mut &b"abc"[..], &mut |_| Ok(())).unwrap().broken.is_some());
    assert!(w.add("stop.txt", AT, true, 3, &mut &b"abc"[..], &mut |_| Err(io::Error::other("stopped"))).is_err());
    let mut w = Writer::new(Vec::new());
    w.add("a.txt", AT, true, 9, &mut &b"abc"[..], &mut |_| Ok(())).unwrap();
    w.text("b.txt", AT, b"whole").unwrap();
    let mut r = open(&w.end().unwrap()).unwrap();
    assert_eq!((r.whole(0, 9).unwrap(), r.whole(1, 9).unwrap()), (b"abc".to_vec(), b"whole".to_vec()));
}
#[test]
fn names_that_lead_somewhere_else() {
    for bad in ["", "/etc/passwd", "../x", "a/../../x", "a/./b", "a//b", "C:/x", "c:x", "a\\b", "..\\x", "\\\\host\\x", "a/b.", "a/b ", "a:stream", "x\u{0}y", "x\ny", "nul", "a/CON.txt", "com1", "a/lpt9.x", "com\u{b9}", "a/LPT\u{b3}.txt", " nul", "conout$", "a?b", "a*", "a|b", "<a", &"x".repeat(2001)] { assert!(!good(bad), "{bad:?}"); }
    for fine in ["a", "a/b c/d.e", ".git/HEAD", "a/.env", "com10", "com", "comb", "com\u{e9}", "console.log", "b\u{e9}/\u{1f4f7}.png", "..a", "a..b"] { assert!(good(fine), "{fine:?}"); }
    for bad in ["../x", "C:/x", "a/CON", "a\\b"] {
        let mut w = Writer::new(Vec::new());
        w.text(bad, AT, b"x").unwrap();
        assert!(why(&w.end().unwrap()).contains("no plain name"), "{bad}");
    }
    for two in [["a.txt", "a.txt"], ["a.txt", "A.TXT"], ["a", "a/b"], ["A", "a/b/c"], ["a/b/c", "a/B"]] {
        let mut w = Writer::new(Vec::new());
        for n in two { w.text(n, AT, b"x").unwrap(); }
        let t = why(&w.end().unwrap());
        assert!(t.contains("twice") || t.contains("name of a folder"), "{two:?}: {t}");
    }
}
/// Changes one number in the list of a file with one thing in it. `at`: counted from the list's mark.
fn with(at: usize, b: &[u8]) -> String {
    let mut w = Writer::new(Vec::new());
    w.text("aa.txt", AT, &[b'x'; 300]).unwrap();
    let mut z = w.end().unwrap();
    let i = z.windows(4).rposition(|w| w == CENTRAL.to_le_bytes()).unwrap() + at;
    z[i..i + b.len()].copy_from_slice(b);
    why(&z)
}
#[test]
fn what_it_says_of_itself_has_to_be_true() {
    assert_eq!(with(0, &CENTRAL.to_le_bytes()), "fine");
    for (at, b, want) in [
        (38, (0o120_777u32 << 16).to_le_bytes().to_vec(), "a link"), (38, (0o20_666u32 << 16).to_le_bytes().to_vec(), "a link"), (8, vec![1, 8], "lock of its own"), (10, vec![14, 0], "isn't known"),
        (24, 299u32.to_le_bytes().to_vec(), "longer than it says"), (24, 301u32.to_le_bytes().to_vec(), "shorter than it says"), (24, 4_000_000_000u32.to_le_bytes().to_vec(), "can't be true"), (16, vec![0, 0, 0, 0], "damaged"),
        (20, 60_000u32.to_le_bytes().to_vec(), "isn't where"), (42, 1u32.to_le_bytes().to_vec(), "damaged"), (42, 5000u32.to_le_bytes().to_vec(), "isn't where"), (46, b"ab.txt".to_vec(), "damaged"),
    ] { let t = with(at, &b); assert!(t.contains(want), "{at}: {t}"); }
}
/// A file that says it has a million and one things in it is refused before any room is made for them.
#[test]
fn more_than_any_file_of_ours() {
    let ends = |n: u64, size: u64| { let mut h = Vec::new(); put!(h, END64, 44u64, 45u16, 45u16, 0u32, 0u32, n, n, size, 0u64, FIND64, 0u32, 0u64, 1u32, END, 0u16, 0u16, u16::MAX, u16::MAX, u32::MAX, u32::MAX, 0u16); why(&h) };
    for (n, size) in [(THINGS + 1, 0), (u64::MAX, 0), (1, LIST + 1), (1, u64::MAX)] { assert!(ends(n, size).contains("more files in it than"), "{n} {size}"); }
    assert!(ends(THINGS, 46).contains("damaged"));
}
/// A size bomb: a million times nothing, that says it is small.
#[test]
fn a_bomb_stops_at_the_size_it_says() {
    let mut w = Writer::new(Vec::new());
    w.add("a.txt", AT, true, 200 << 20, &mut io::repeat(0), &mut |_| Ok(())).unwrap();
    let mut z = w.end().unwrap();
    let i = z.windows(4).rposition(|w| w == CENTRAL.to_le_bytes()).unwrap() + 24;
    z[i..i + 4].copy_from_slice(&1000u32.to_le_bytes());
    let mut r = open(&z).unwrap();
    let mut got = Vec::new();
    assert!(r.read(0).unwrap().read_to_end(&mut got).unwrap_err().to_string().contains("longer") && got.len() == 1000);
    // Two entries that share one content.
    let mut w = Writer::new(Vec::new());
    for n in ["a.txt", "b.txt"] { w.text(n, AT, &[b'x'; 300]).unwrap(); }
    let mut z = w.end().unwrap();
    let i = z.windows(4).rposition(|w| w == CENTRAL.to_le_bytes()).unwrap() + 42;
    z[i..i + 4].copy_from_slice(&0u32.to_le_bytes());
    assert!(open(&z).unwrap_err_text().contains("isn't where"));
}
trait Text { fn unwrap_err_text(self) -> String; }
impl<T> Text for io::Result<T> { fn unwrap_err_text(self) -> String { match self { Err(e) => e.to_string(), Ok(_) => "fine".into() } } }
#[test]
fn cut_off_or_changed_anywhere() {
    let z = made();
    for n in 0..z.len() { assert_ne!(why(&z[..n]), "fine", "cut at {n}"); }
    assert_ne!(why(b""), "fine");
    // One changed byte: never a panic, and never another content under a name that was there.
    let was: Vec<_> = { let mut r = open(&z).unwrap(); (0..5).map(|i| (r.entries[i].name.clone(), r.whole(i, 1 << 20).unwrap())).collect() };
    for i in 0..z.len() { for x in [1u8, 0x80] {
        let mut b = z.clone();
        b[i] ^= x;
        let Ok(mut r) = open(&b) else { continue };
        for k in 0..r.entries.len() { let n = r.entries[k].name.clone(); if let Ok(c) = r.whole(k, 1 << 20) && let Some(w) = was.iter().find(|w| w.0 == n) { assert_eq!(c, w.1, "byte {i}"); } }
    } }
}
