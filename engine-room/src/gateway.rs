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
        c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(&script).env("NORTHSTAR_BEHIND_DOOR", port.to_string()).env("NORTHSTAR_DOOR_KEY", &door.key).env("NORTHSTAR_DATA", if door.data.is_some() || (door.wanted && door.login.on()) { "new" } else { "old" }).stdin(std::process::Stdio::null()).kill_on_drop(true);
        if let Some(i) = &door.inside { c.env("NORTHSTAR_ENGINES", i.gateway()).env("NORTHSTAR_MODEL_URL", i.model()).env("NORTHSTAR_MODEL_KEY", &i.key); }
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
/// Opens Code's workspace on the model that is loaded: mode.ps1 writes OpenCode's settings and starts it. Elsewhere there is none yet.
pub fn code_opener(root: std::path::PathBuf, url: String, key: String) -> Option<crate::engines::OpenCode> {
    if !cfg!(windows) || !root.join("mode.ps1").is_file() { return None; }
    Some(Box::new(move || {
        let mut c = tokio::process::Command::new("powershell.exe");
        c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(root.join("mode.ps1")).arg("code").env("NORTHSTAR_ROOT", &root).env("NORTHSTAR_MODEL_URL", &url).env("NORTHSTAR_MODEL_KEY", &key).stdin(std::process::Stdio::null()).kill_on_drop(true);
        platform::hide(&mut c);
        Box::pin(async move {
            let o = tokio::time::timeout(Duration::from_secs(180), c.output()).await.map_err(|_| "Code's workspace did not start within 3 minutes.".to_string())?.map_err(|e| format!("Code's workspace could not be started: {e}"))?;
            let t = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if t.lines().any(|l| l.starts_with("ok")) { return Ok(()); }
            log::line(&format!("mode.ps1 code: {t} {}", String::from_utf8_lossy(&o.stderr).trim()));
            Err(t.strip_prefix("error:").map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).unwrap_or_else(|| "Code's workspace could not be started.".into()))
        })
    }))
}
/// Code's agent reads the memory notes from its house rules: mode.ps1 writes those again.
pub fn rules_again(door: &Door) {
    let script = door.settings.root.join("mode.ps1");
    if !cfg!(windows) || !script.is_file() { return; }
    let mut c = tokio::process::Command::new("powershell.exe");
    c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(script).arg("rules").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    if let Some(i) = &door.inside { c.env("NORTHSTAR_MODEL_URL", i.model()).env("NORTHSTAR_MODEL_KEY", &i.key); } // or Code's settings would lose the way to the model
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
