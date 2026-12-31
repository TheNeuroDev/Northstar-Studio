//! Starts the old gateway (gateway.ps1) behind this door, keeps it running, and ends it with this program.
use crate::{Door, log, platform};
use std::{sync::Arc, time::{Duration, Instant}};

/// Runs until the program ends. `ready` is told once whether the first start came up.
pub async fn keep(door: Arc<Door>, port: u16, ready: tokio::sync::oneshot::Sender<bool>) {
    let together = platform::Together::new();
    let mut ready = Some(ready);
    let mut quick = 0u32;
    loop {
        let begun = Instant::now();
        let script = door.settings.root.join("gateway.ps1");
        let mut c = tokio::process::Command::new(if cfg!(windows) { "powershell.exe" } else { "pwsh" });
        c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(&script).env("NORTHSTAR_BEHIND_DOOR", port.to_string()).env("NORTHSTAR_DOOR_KEY", &door.key).env("NORTHSTAR_DATA", if door.data.is_some() { "new" } else { "old" }).stdin(std::process::Stdio::null()).kill_on_drop(true);
        platform::hide(&mut c);
        match c.spawn() {
            Ok(mut child) => {
                if let Some(t) = &together && !t.add(&child) { log::line("the gateway could not be tied to this program"); }
                let up = tokio::select! {
                    up = answers(&door) => up,
                    s = child.wait() => { log::line(&format!("the gateway ended while starting: {s:?}")); false }
                };
                if up { log::line(&format!("the gateway answers after {} ms", begun.elapsed().as_millis())); }
                if let Some(r) = ready.take() { let _ = r.send(up); if !up { return; } }
                if up { let s = child.wait().await; log::line(&format!("the gateway ended: {s:?}")); } else { let _ = child.kill().await; }
            }
            Err(e) => { log::line(&format!("the gateway could not be started: {e}")); if let Some(r) = ready.take() { let _ = r.send(false); return; } }
        }
        quick = if begun.elapsed() > Duration::from_secs(60) { 0 } else { quick + 1 };
        tokio::time::sleep(Duration::from_secs(u64::from(quick.min(6)) * 5)).await;
    }
}
async fn answers(door: &Door) -> bool {
    let end = Instant::now() + Duration::from_secs(90);
    while Instant::now() < end {
        if tokio::time::timeout(Duration::from_secs(10), door.ask("/gw/whoami")).await.ok().flatten().is_some() { return true; }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    false
}
/// Code's agent reads the memory notes from its house rules: mode.ps1 writes those again.
pub fn rules_again(door: &Door) {
    let script = door.settings.root.join("mode.ps1");
    if !cfg!(windows) || !script.is_file() { return; }
    let mut c = tokio::process::Command::new("powershell.exe");
    c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(script).arg("rules").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    platform::hide(&mut c);
    match c.spawn() { Ok(mut p) => { tokio::spawn(async move { let _ = p.wait().await; }); } Err(e) => log::line(&format!("Code's house rules could not be written again: {e}")) }
}
/// Starts Northstar's task again, once nothing is being made. From outside the task: stopping it ends this program too.
pub fn start_again(root: &std::path::Path) -> std::io::Result<()> {
    let script = root.join("tools").join("start-again.ps1");
    if !cfg!(windows) || !script.is_file() { return Err(std::io::Error::other("tools\\start-again.ps1 is missing")); }
    let mut c = tokio::process::Command::new("powershell.exe");
    c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(script).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    platform::hide(&mut c);
    c.spawn().map(|mut p| { tokio::spawn(async move { let _ = p.wait().await; }); })
}
