//! Northstar's folder and what the front door reads from its config files. A file is read again when it changed, so a setting
//! counts at once. A file that is missing or broken counts as empty: the safe answer for every setting in here.
use crate::{access::Rules, platform};
use serde_json::Value;
use std::{collections::HashMap, path::{Path, PathBuf}, sync::Mutex, time::{Duration, Instant, SystemTime}};

type Stamp = Option<(SystemTime, u64)>;
pub fn stamp(p: &Path) -> Stamp { std::fs::metadata(p).ok().and_then(|m| Some((m.modified().ok()?, m.len()))) }

pub struct Settings {
    pub root: PathBuf,
    own_user: Option<String>,
    files: Mutex<HashMap<&'static str, (Stamp, Value)>>,
    pub tailnet_owner: Mutex<String>,
    here: Mutex<(Option<Instant>, Vec<std::net::IpAddr>)>,
}
impl Settings {
    pub fn new(root: PathBuf) -> Self { Settings { root, own_user: platform::own_user(), files: Mutex::default(), tailnet_owner: Mutex::default(), here: Mutex::new((None, Vec::new())) } }
    pub fn config(&self, name: &'static str) -> Value {
        let path = self.root.join("config").join(name);
        let now = stamp(&path);
        let Ok(mut files) = self.files.lock() else { return Value::Null };
        if let Some((then, v)) = files.get(name) && *then == now { return v.clone(); }
        // A byte-order mark: Notepad and older PowerShell write one.
        let v = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()).unwrap_or(Value::Null);
        files.insert(name, (now, v.clone()));
        v
    }
    pub fn rules(&self) -> Rules {
        let c = self.config("northstar.json");
        let list = |v: &Value| match v { Value::Array(a) => a.iter().filter_map(Value::as_str).map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).collect(), Value::String(s) if !s.trim().is_empty() => vec![s.trim().to_lowercase()], _ => Vec::new() };
        let agent = self.root.join("config").join("agent-sandbox.json");
        let agent_user = self.config("agent-sandbox.json").get("sid").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string)
            .or_else(|| agent.exists().then(|| "unreadable".to_string())); // the file is there but says nothing: the account is set up all the same
        Rules {
            public_host: c.get("publicHost").and_then(Value::as_str).unwrap_or_default().trim().to_string(),
            own_user: self.own_user.clone(),
            agent_user,
            tailnet_owner: self.tailnet_owner.lock().map(|o| o.clone()).unwrap_or_default(),
            tailnet_allowed: list(c.get("allowedTailnetUsers").unwrap_or(&Value::Null)),
            tailnet_from_here: c.get("allowTailnetFromThisPC") == Some(&Value::Bool(true)),
            other_users: c.get("allowOtherWindowsUsers") == Some(&Value::Bool(true)),
            helpers: Vec::new(),
        }
    }
    /// Is this address one of this computer's own? Read again every 30 seconds.
    pub fn is_here(&self, ip: &str) -> bool {
        let Ok(ip) = ip.parse::<std::net::IpAddr>() else { return false };
        if ip.to_canonical().is_loopback() { return true; }
        let Ok(mut h) = self.here.lock() else { return true };
        if h.0.is_none_or(|t| t.elapsed() > Duration::from_secs(30)) { *h = (Some(Instant::now()), if_addrs::get_if_addrs().unwrap_or_default().into_iter().map(|i| i.ip().to_canonical()).collect()); }
        h.1.contains(&ip.to_canonical())
    }
    /// A folder from config\paths.json, or its usual place: beside the Engine folder, or in Northstar when that one is at the top of a drive.
    fn folder(&self, name: &str, usual: &str) -> Option<PathBuf> {
        let set = self.config("paths.json").get(name).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(PathBuf::from);
        set.or_else(|| { let up = self.root.parent()?; Some(if up.parent().is_some() { up.join(usual) } else { up.join("Northstar").join(usual) }) })
    }
    /// Where the store and what it is made from are. The store lies beside the chats, never in the Engine folder: that one goes with an
    /// uninstall. The same rule stands in llm-config.ps1 (Get-NorthstarPaths), for the scripts.
    pub fn places(&self) -> Option<crate::data::Places> {
        let chats = self.folder("chats", "Chats")?;
        let data = self.config("paths.json").get("data").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(PathBuf::from).or_else(|| { let up = chats.parent()?; Some(up.join(if up.parent().is_some() { "Data" } else { "Northstar Data" })) })?;
        let studio = self.studio()?;
        Some(crate::data::Places { data, config: self.root.join("config"), chats, feed: studio.join("gallery-new.jsonl"), pictures: studio.clone(), studio, voices: self.root.join("audio").join("voices") })
    }
    /// Where the pictures, videos and songs are (config\paths.json).
    pub fn studio(&self) -> Option<PathBuf> {
        self.folder("studio", "Studio")
    }
}

/// The account this computer is signed in to Tailscale with. Empty: signed out, or a tagged device, which belongs to nobody.
pub fn read_owner(status: &str) -> String {
    let v: Value = serde_json::from_str(status).unwrap_or(Value::Null);
    let me = v.get("Self").unwrap_or(&Value::Null);
    if v.get("BackendState").and_then(Value::as_str) != Some("Running") || me.get("Tags").and_then(Value::as_array).is_some_and(|t| !t.is_empty()) { return String::new(); }
    let id = me.get("UserID").map(|i| i.to_string()).unwrap_or_default();
    let login = v.get("User").and_then(|u| u.get(&id)).and_then(|u| u.get("LoginName")).and_then(Value::as_str).unwrap_or_default().trim().to_lowercase();
    if login == "tagged-devices" || login.len() > 254 || login.contains(char::is_whitespace) { String::new() } else { login }
}
/// Asks Tailscale who that is, and writes it down for Code's sign-in gate (config\tailnet-owner.txt), which has the same rule.
pub async fn refresh_owner(s: &Settings) {
    let Some(exe) = platform::tailscale() else { return };
    let mut c = tokio::process::Command::new(exe);
    c.args(["status", "--json"]).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).kill_on_drop(true);
    platform::hide(&mut c);
    let Ok(Ok(out)) = tokio::time::timeout(Duration::from_secs(8), c.output()).await else { return };
    if !out.status.success() { return; }
    let login = read_owner(&String::from_utf8_lossy(&out.stdout));
    let changed = s.tailnet_owner.lock().map(|mut o| std::mem::replace(&mut *o, login.clone()) != login).unwrap_or(false);
    if changed { let _ = tokio::fs::write(s.root.join("config").join("tailnet-owner.txt"), &login).await; }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    #[test]
    fn tailscales_answer() {
        let ok = r#"{"BackendState":"Running","Self":{"UserID":123},"User":{"123":{"LoginName":" Me@Example.Test "}}}"#;
        assert_eq!(read_owner(ok), "me@example.test");
        for bad in ["", "[]", "{}", &ok.replace("Running", "Stopped"), &ok.replace("\"UserID\":123", "\"UserID\":124"), &ok.replace("\"UserID\":123", "\"UserID\":123,\"Tags\":[\"tag:x\"]"), &ok.replace("Me@Example.Test", "tagged-devices"), &ok.replace("Me@", "Me @")] { assert_eq!(read_owner(bad), "", "{bad}"); }
    }
    #[test]
    fn a_setting_counts_at_once_and_a_broken_file_is_empty() {
        let root = std::env::temp_dir().join(format!("ns-settings-{}", std::process::id()));
        std::fs::create_dir_all(root.join("config")).unwrap();
        let s = Settings::new(root.clone());
        assert!(s.rules().public_host.is_empty() && s.rules().agent_user.is_none() && !s.rules().other_users);
        std::fs::write(root.join("config/northstar.json"), "\u{feff}{\"publicHost\":\"studio.example.test\",\"allowedTailnetUsers\":[\" A@B.test \",\"\",5],\"allowOtherWindowsUsers\":\"true\"}").unwrap();
        let r = s.rules();
        assert_eq!((r.public_host.as_str(), r.tailnet_allowed, r.other_users), ("studio.example.test", vec!["a@b.test".to_string()], false));
        std::fs::write(root.join("config/northstar.json"), "{broken").unwrap();
        std::fs::write(root.join("config/agent-sandbox.json"), "{broken").unwrap();
        assert!(s.rules().public_host.is_empty() && s.rules().agent_user.is_some());
        let of = |t: &str| { std::fs::write(root.join("config/paths.json"), t).unwrap(); s.places().unwrap().data };
        let up = root.parent().unwrap();
        assert_eq!((of("{}"), of(r#"{"chats":"/x/y/Chats"}"#), of(r#"{"chats":"/Chats", "z":1}"#), of(r#"{"chats":"/Chats","data":"/z/D"}"#)), (up.join("Data"), "/x/y/Data".into(), "/Northstar Data".into(), "/z/D".into()));
        let top = Settings::new("/Engine".into());
        assert_eq!((top.studio(), top.places().unwrap().data), (Some("/Northstar/Studio".into()), "/Northstar/Data".into()));
        assert!(s.is_here("127.0.0.1") && s.is_here("::ffff:127.0.0.1") && !s.is_here("203.0.113.9") && !s.is_here("x"));
        std::fs::remove_dir_all(root).unwrap();
    }
}
