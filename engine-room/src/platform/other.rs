//! Macs (and Linux, for the tests). Tracing a caller and the job object come with the Mac version: until then they say so.
use super::{Adapter, Ends, Local, Program, Trace};
use std::path::PathBuf;

pub fn trace(_: Ends) -> Trace { Trace::NotHere }
pub fn own_user() -> Option<String> { None }
pub fn elevated() -> bool { false }
/// Only asked where Northstar can start before its user has signed in.
pub fn sign_ins() -> Vec<i64> { Vec::new() }
/// The tailscale command, if it is installed.
pub fn tailscale() -> Option<PathBuf> {
    ["/Applications/Tailscale.app/Contents/MacOS/Tailscale", "/usr/local/bin/tailscale", "/opt/homebrew/bin/tailscale", "/usr/bin/tailscale"].iter().map(PathBuf::from).find(|p| p.is_file())
}
/// Programs put in here end when this one does.
pub struct Together;
impl Together {
    pub fn new() -> Option<Self> { None }
    pub fn add(&self, _: &tokio::process::Child) -> bool { false }
}
/// One engine with everything it starts, as a process group. It ends with this value. When this program is cut off (a crash), the
/// engine stays: ending it then too comes with the Mac version.
pub struct Group(std::sync::atomic::AtomicI32);
impl Group {
    pub fn new() -> std::io::Result<Group> { Ok(Group(0.into())) }
    pub fn start(&self, c: &mut tokio::process::Command) -> std::io::Result<tokio::process::Child> {
        let child = c.process_group(0).kill_on_drop(true).spawn()?;
        self.0.store(child.id().and_then(|p| i32::try_from(p).ok()).unwrap_or(0), std::sync::atomic::Ordering::SeqCst);
        Ok(child)
    }
    fn send(&self, signal: i32) -> bool { let g = self.0.load(std::sync::atomic::Ordering::SeqCst); g > 1 && unsafe { libc::kill(-g, signal) } == 0 }
    pub fn end(&self) { self.send(libc::SIGKILL); }
    /// The processes that still run: here only the first one's number, for as long as any of them does.
    pub fn pids(&self) -> Option<Vec<u32>> { Some(if self.send(0) { vec![self.0.load(std::sync::atomic::Ordering::SeqCst).unsigned_abs()] } else { Vec::new() }) }
}
impl Drop for Group { fn drop(&mut self) { self.end(); } }
pub fn adapters() -> Vec<Adapter> { Vec::new() }
pub fn card_in_use(_: &str) -> Option<(u64, u64)> { None }
/// This computer's memory in bytes: what programs can have right now, and all of it. On a Mac: comes with the Mac version.
pub fn ram() -> Option<(u64, u64)> {
    let t = std::fs::read_to_string("/proc/meminfo").ok()?;
    let of = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)?.trim().strip_suffix("kB")?.trim().parse::<u64>().ok()).map(|k| k * 1024);
    Some((of("MemAvailable:")?, of("MemTotal:")?))
}
/// The computer doesn't go to sleep by itself while this lives: comes with the Mac version.
pub struct Awake;
impl Awake { pub fn new(_: &str) -> Option<Awake> { None } }
pub fn only_mine(d: &std::path::Path) -> Result<(), String> { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string()) }
/// Comes with the Mac version.
pub fn rights(_: &std::path::Path) -> Option<Vec<super::Right>> { None }
pub fn hide(_: &mut tokio::process::Command) {}
/// Waits until that process has ended.
pub fn wait_for_end(pid: u32) {
    // A parent that ended hands its children to another process, so asking for our own parent is enough here.
    while std::os::unix::process::parent_id() == pid { std::thread::sleep(std::time::Duration::from_millis(500)); }
}
/// A link that could lead out of a folder.
pub fn is_link(m: &std::fs::Metadata) -> bool { m.file_type().is_symlink() }
/// Not known here yet.
pub fn peers() -> Vec<(u32, std::net::IpAddr)> { Vec::new() }
/// `ms` since 1970, in this computer's time zone.
pub fn local(ms: i64) -> Local {
    let t = libc::time_t::from(ms.div_euclid(1000));
    let mut o = unsafe { std::mem::zeroed::<libc::tm>() };
    unsafe { libc::localtime_r(&t, &mut o); }
    let u = |n: i32| n.unsigned_abs();
    Local { year: o.tm_year + 1900, month: u(o.tm_mon + 1), day: u(o.tm_mday), hour: u(o.tm_hour), minute: u(o.tm_min), second: u(o.tm_sec) }
}
/// Every running program: comes with the Mac version (it has no older engines to look for).
pub fn programs() -> Vec<Program> { Vec::new() }
pub fn end_program(_: &Program) -> bool { false }
/// Python's place in one of its environments.
pub const PYTHON: &str = "bin/python";
/// What this computer calls itself.
pub fn name() -> String { std::process::Command::new("hostname").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| "this computer".into()) }
/// Which disk a folder is on (or will be), how much of it is free for this user, and how big it is.
pub fn disk(folder: &std::path::Path) -> Option<(String, u64, u64)> {
    use std::os::unix::{ffi::OsStrExt, fs::MetadataExt};
    let at = folder.ancestors().find(|p| p.exists())?;
    let c = std::ffi::CString::new(at.as_os_str().as_bytes()).ok()?;
    let mut s = unsafe { std::mem::zeroed::<libc::statvfs>() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 { return None; }
    #[allow(clippy::useless_conversion, clippy::unnecessary_cast)] // they are of another size on a Mac
    let (free, all) = (u64::from(s.f_bavail) * (s.f_frsize as u64), u64::from(s.f_blocks) * (s.f_frsize as u64));
    Some((std::fs::metadata(at).ok()?.dev().to_string(), free, all))
}
/// The disk itself that a folder is on. Two of them here can still be two parts of one disk: a Mac doesn't say.
pub fn pieces(folder: &std::path::Path) -> Vec<String> { if cfg!(target_os = "macos") { Vec::new() } else { disk(folder).map(|d| d.0).into_iter().collect() } }
/// The biggest file that a folder's drive can hold. Here nobody is asked: a file that is too big ends with the system's own error.
pub fn largest_file(_: &std::path::Path) -> Option<u64> { None }
/// Every file takes whole blocks of this size on a folder's drive.
pub fn block(folder: &std::path::Path) -> Option<u64> { Some(std::os::unix::fs::MetadataExt::blksize(&std::fs::metadata(folder).ok()?)) }
/// Only Windows asks for a disk.
pub fn no_windows() {}
/// What is plugged in: a Mac shows each in a folder of its own.
pub fn drives() -> Vec<super::Drive> {
    let own = disk(std::path::Path::new("/")).map(|d| d.0);
    std::fs::read_dir("/Volumes").into_iter().flatten().flatten().filter_map(|e| { let (id, free, total) = disk(&e.path())?; (Some(id) != own).then(|| super::Drive { path: e.path(), name: e.file_name().to_string_lossy().into_owned(), free, total }) }).collect()
}
/// Only Windows is asked for the number of a drive.
pub fn volume(_: &std::path::Path) -> Option<String> { None }
pub fn connected(folder: &std::path::Path) -> bool { folder.is_dir() }
/// A file that was unpacked may be run.
pub fn runnable(p: &std::path::Path) { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)); }
/// Starts a program that goes on when this one and everything it belongs to is ended.
pub fn detached(exe: &std::path::Path, args: &[String]) -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    std::process::Command::new(exe).args(args).process_group(0).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map(|_| ()).map_err(|e| e.to_string())
}
/// Ends and starts Northstar itself: there is no service for it here yet.
pub fn northstar(_: &std::path::Path, _: bool) -> Result<(), String> { Err("that comes with the Mac version".into()) }
/// The folder that browsers save into.
pub fn downloads() -> Option<PathBuf> { std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Downloads")).filter(|p| p.is_dir()) }
/// Can this program open a window on the desktop? Comes with the Mac version.
pub fn has_desktop() -> bool { false }
pub fn show(_: &std::path::Path) -> bool { false }
