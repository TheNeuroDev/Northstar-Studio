//! Macs (and Linux, for the tests). Tracing a caller and the job object come with the Mac version: until then they say so.
use super::{Ends, Trace};
use std::path::PathBuf;

pub fn trace(_: Ends) -> Trace { Trace::NotHere }
pub fn own_user() -> Option<String> { None }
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
pub fn hide(_: &mut tokio::process::Command) {}
/// Waits until that process has ended.
pub fn wait_for_end(pid: u32) {
    // A parent that ended hands its children to another process, so asking for our own parent is enough here.
    while std::os::unix::process::parent_id() == pid { std::thread::sleep(std::time::Duration::from_millis(500)); }
}
/// A link that could lead out of a folder.
pub fn is_link(m: &std::fs::Metadata) -> bool { m.file_type().is_symlink() }
/// What this computer calls itself.
pub fn name() -> String { std::process::Command::new("hostname").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| "this computer".into()) }
