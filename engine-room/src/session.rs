//! What Windows keeps for an account (DPAPI) opens only with the account's own sign-in, and Northstar's task never has one: it starts
//! with the computer, without a password. So when the security chip can't open the store's key, the task asks the session in which its
//! user is signed in. There a second northstar.exe opens the key for a moment and gives it to this one. It goes from the one to the
//! other inside this computer (loopback), each looks first whose program the other is, and it is never written to a disk.
use crate::{data::{Places, key}, platform::{self, Ends, Trace}};
use std::{io::{Read, Write}, net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream}, path::Path, process::Stdio, time::{Duration, Instant}};

/// Is the program at the other end one of this same account?
fn ours(s: &TcpStream) -> bool {
    let (Ok(caller), Ok(here)) = (s.peer_addr(), s.local_addr()) else { return false };
    matches!(platform::trace(Ends { caller, here }), Trace::User { id, .. } if Some(&id) == platform::own_user().as_ref())
}
/// The task's part. The key counts for this program from then on (`key::give`). What came with it: words for the user.
pub fn ask(root: &Path) -> Result<Vec<String>, String> {
    let script = root.join("tools").join("ask-session.ps1");
    if !script.is_file() { return Err("tools\\ask-session.ps1 is missing".into()); }
    let word = |e: std::io::Error| e.to_string();
    let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(word)?;
    l.set_nonblocking(true).map_err(word)?;
    let mut c = tokio::process::Command::new("powershell.exe");
    platform::hide(&mut c);
    let mut c = c.into_std();
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(script).arg("-Exe").arg(std::env::current_exe().map_err(word)?);
    let mut c = c.args(["-Port", &l.local_addr().map_err(word)?.port().to_string()]).spawn().map_err(word)?;
    let (from, mut ended) = (Instant::now(), None);
    let r = loop {
        match l.accept() {
            Ok((s, _)) => if let Some((k, n)) = take(s) { key::give(k); break Ok(n); },
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(e) => break Err(word(e)),
        }
        if ended.is_some() { break Err("nobody opened the key there".to_string()); } // looked once more after its end
        if from.elapsed() > Duration::from_secs(40) { break Err("the session didn't answer".into()); }
        ended = c.try_wait().ok().flatten();
        std::thread::sleep(Duration::from_millis(50));
    };
    std::thread::spawn(move || c.wait()); // it takes its own task away again
    r
}
fn take(mut s: TcpStream) -> Option<([u8; 32], Vec<String>)> {
    s.set_nonblocking(false).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    if !ours(&s) { return None; }
    let mut k = [0u8; 32];
    s.read_exact(&mut k).ok()?;
    let mut t = String::new();
    let _ = s.take(4000).read_to_string(&mut t);
    Some((k, t.lines().map(str::to_string).collect()))
}
/// The part of the program in the session: `northstar data unlock <port>`.
pub fn answer(p: &Places, port: u16) -> Result<(), String> {
    let (k, notices) = key::in_session(p).map_err(|e| e.0)?;
    let mut s = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), Duration::from_secs(5)).map_err(|e| e.to_string())?;
    if !ours(&s) { return Err("another account's program listens there".into()); }
    s.write_all(&k).and_then(|()| s.write_all(notices.join("\n").as_bytes())).map_err(|e| e.to_string())?;
    let _ = s.shutdown(std::net::Shutdown::Write);
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = s.read(&mut [0u8; 1]); // until the other one has it
    Ok(())
}
