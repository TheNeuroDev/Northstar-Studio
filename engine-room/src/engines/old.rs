//! Engines that still run when this program starts: from the way before it (mode.ps1), or because Windows was slow to end them. They
//! hold the graphics card, and nobody here knows their keys, so they end first. Only programs out of Northstar's own engine folders,
//! and what those started. A llama-server or a Python from anywhere else is somebody else's and stays.
use crate::{data::json, log, platform::{self, Program}};
use std::{collections::HashSet, path::Path};

/// Where the engines are, under Northstar's folder. OpenCode, Clip and the search have folders of their own and stay.
const HOMES: [&[&str]; 5] = [&["llama.cpp"], &["llama.cpp-vulkan"], &["sd"], &["sd-vulkan"], &["audio"]];

pub(crate) fn parts(p: &Path) -> Vec<String> { p.to_string_lossy().to_lowercase().split(['/', '\\']).filter(|s| !s.is_empty() && *s != "?").map(str::to_string).collect() }
/// `picked`: the process that mode.ps1 wrote down as its llama-server, and the program that the settings name, which can be anywhere.
fn left<'a>(all: &'a [Program], root: &Path, picked: Option<(u32, &Path)>) -> Vec<&'a Program> {
    let root = parts(root);
    let ours = |p: &Program| {
        let l = parts(&p.path);
        l.strip_prefix(root.as_slice()).is_some_and(|r| HOMES.iter().any(|h| r.len() > h.len() && r.iter().zip(h.iter()).all(|(a, b)| a == b))) || picked.is_some_and(|(pid, exe)| pid == p.pid && l == parts(exe))
    };
    let mut l: HashSet<u32> = all.iter().filter(|p| ours(p)).map(|p| p.pid).collect();
    // uv starts ACE-Step's Python and waits for it. Any other uv (a setup that runs) is not touched.
    let uv = [root.as_slice(), &["tools".to_string(), "uv".to_string()]].concat();
    l.extend(all.iter().filter(|p| parts(&p.path).starts_with(&uv) && all.iter().any(|c| c.parent == p.pid && l.contains(&c.pid))).map(|p| p.pid).collect::<Vec<_>>());
    loop { let more: Vec<u32> = all.iter().filter(|p| !l.contains(&p.pid) && l.contains(&p.parent)).map(|p| p.pid).collect(); if more.is_empty() { break; } l.extend(more); }
    // The parents first: they can't start another child then.
    let mut o: Vec<&Program> = all.iter().filter(|p| l.contains(&p.pid)).collect();
    o.sort_by_key(|p| l.contains(&p.parent));
    o
}
/// Err: one that this account may not end. Two engines at once would crash each other, so nothing is started beside it.
pub fn clear(root: &Path) -> Result<(), String> {
    let state = std::fs::read(root.join("logs").join("llm-state.json")).ok().and_then(|b| json::read(&b)).map(|v| v.0).unwrap_or_default();
    let server = ["chat-model.json", "code-model.json", "freefall-model.json"].iter().filter_map(|f| json::read(&std::fs::read(root.join("config").join(f)).ok()?)).map(|v| root.join(json::text(v.0.get("server")))).collect::<Vec<_>>();
    let pid = json::number(state.get("pid")).map(|n| n as u32);
    let all = platform::programs();
    let picked = pid.and_then(|n| { let p = all.iter().find(|p| p.pid == n)?; server.iter().find(|s| parts(s) == parts(&p.path)).map(|s| (n, s.as_path())) });
    let mut stay = Vec::new();
    // Windows names a program by its real place, also when Northstar's folder is reached through a link.
    let mut l = left(&all, root, picked);
    let real = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    if parts(&real) != parts(root) { for p in left(&all, &real, None) { if !l.iter().any(|x| x.pid == p.pid) { l.push(p); } } }
    for p in l { log::line(&format!("{} ({}) still ran from before: it is ended", p.name, p.pid)); if !platform::end_program(p) { stay.push(p.name.clone()); } }
    if stay.is_empty() { Ok(()) } else { Err(format!("{} still runs and can't be ended by this account. Restart your computer once, or end it in the Task Manager.", stay.join(", "))) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_northstars_own_engines_and_what_they_started() {
        let p = |pid, parent, path: &str| Program { pid, parent, name: path.rsplit('\\').next().unwrap_or_default().into(), path: path.into() };
        let all = [
            p(1, 0, "C:\\Northstar\\Engine\\llama.cpp\\llama-server.exe"), p(2, 0, "D:\\other\\llama.cpp\\llama-server.exe"), p(3, 0, "c:\\northstar\\engine\\SD\\sd-server.exe"),
            p(4, 0, "C:\\Northstar\\Engine\\tools\\uv\\uv.exe"), p(5, 4, "C:\\Northstar\\Engine\\audio\\ace-step\\.venv\\Scripts\\python.exe"), p(6, 5, "C:\\Northstar\\Engine\\tools\\python\\3.11\\python.exe"),
            p(7, 0, "C:\\Northstar\\Engine\\tools\\uv\\uv.exe"), p(8, 7, "C:\\Northstar\\Engine\\clip\\.venv\\Scripts\\python.exe"),
            p(9, 0, "C:\\Northstar\\Engine\\tools\\opencode\\opencode.exe"), p(10, 0, "C:\\Northstar\\Engine2\\sd\\sd-server.exe"), p(11, 0, "C:\\Northstar\\Engine\\sd-old\\sd-server.exe"),
            p(12, 0, "E:\\mine\\llama-server.exe"), p(13, 0, "E:\\mine\\llama-server.exe"), p(14, 0, ""), p(15, 1, "C:\\Windows\\System32\\conhost.exe"),
        ];
        assert_eq!(parts(Path::new("\\\\?\\C:\\Northstar\\Engine")), parts(Path::new("C:\\Northstar\\Engine")), "as Windows writes the real place of a folder");
        let ids = |picked| { let mut l: Vec<u32> = left(&all, Path::new("C:\\Northstar\\Engine"), picked).iter().map(|p| p.pid).collect(); l.sort_unstable(); l };
        assert_eq!(ids(None), [1, 3, 4, 5, 6, 15]);
        assert_eq!(ids(Some((12, Path::new("E:\\mine\\llama-server.exe")))), [1, 3, 4, 5, 6, 12, 15], "the one that mode.ps1 started, not its twin");
        assert_eq!(ids(Some((14, Path::new("E:\\mine\\llama-server.exe")))), [1, 3, 4, 5, 6, 15], "the number went to another program since");
        let order: Vec<u32> = left(&all, Path::new("C:\\Northstar\\Engine"), None).iter().map(|p| p.pid).collect();
        assert!(order.iter().position(|p| *p == 4) < order.iter().position(|p| *p == 5));
    }
}
