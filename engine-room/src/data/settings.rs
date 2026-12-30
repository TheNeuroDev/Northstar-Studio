//! Every setting in one list, read from the files in config\. Those files stay the truth while the old gateway still writes them:
//! the list follows. What it adds: settings nobody knows are kept and can be seen, and a file that was broken by a slip of
//! the hand or a power cut gets its last good content back at the next start, instead of Northstar opening empty.
use super::{Data, Fault, ME, Res, at, json, now};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// Files that this computer's own set-up makes. They are no choices of yours.
const NOT_SETTINGS: [&str; 2] = ["engine-room.json", "agent-sandbox.json"];
/// The settings that today's Northstar reads, per file. A file that is not in here: all of it is "not known", and kept.
const MODEL: &str = "name gguf mmproj ctx cpu_moe kv_type extra_args server";
const KNOWN: [(&str, &str); 14] = [
    ("northstar.json", "publicHost brand startView setupDone skipped llmEngine magnitude voiceControl bodyMaxMb importMaxMb downloadStallSec downloadAllowLan allowedTailnetUsers allowOtherWindowsUsers allowTailnetFromThisPC ownerOnlySwitches"),
    ("paths.json", "code studio chats data"), ("chat-model.json", MODEL), ("code-model.json", MODEL), ("freefall-model.json", MODEL),
    ("models.json", "profiles preload ui"), ("mesh-models.json", "models"), ("talk.json", "fallback fallbackVoice cpuThreads idleMinutes"),
    ("code-settings.json", "websearch webfetch webfetch_ask bash explain fence admin folders habits bigjobs loopguard loop_reads loop_compactions mcp_share freshsummary aboutpc pastchats studio github mcp"),
    ("electricity.json", "enabled count price_c supply_c delivery_c edited updated cpu_idle_w cpu_max_w gpu_fallback_w psu_eff rest_w"),
    ("notify.json", "on server topic details detailsSet quiet types"), ("search.json", "enabled route proxy preview fetch chatPages engines idleStopMin timeoutSec perMinute"),
    ("voice.json", "variant language"), ("music.json", "dit lm"),
];
fn known(file: &str, name: &str) -> bool { name.starts_with('_') || KNOWN.iter().any(|(f, n)| *f == file && n.split(' ').any(|k| k == name)) }

pub fn set(c: &Connection, file: &str, name: &str, value: &Value) -> Res<()> {
    c.execute("INSERT INTO settings(owner, file, name, value, known, changed) VALUES(?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT(owner, file, name) DO UPDATE SET value = excluded.value, known = excluded.known, changed = excluded.changed WHERE value <> excluded.value OR known <> excluded.known",
        (ME, file, name, json::write(value), file == "memory" || known(file, name), now()))?;
    Ok(())
}
#[allow(dead_code)] // the memory switches, next step
pub fn get(c: &Connection, file: &str, name: &str) -> Res<Option<Value>> {
    Ok(c.query_row("SELECT value FROM settings WHERE owner = ?1 AND file = ?2 AND name = ?3", (ME, file, name), |r| r.get::<_, String>(0)).optional()?.and_then(|t| json::read(t.as_bytes())).map(|v| v.0))
}
/// A file's settings as they were last good, in their order.
fn last_good(c: &Connection, file: &str) -> Res<Map<String, Value>> {
    let mut q = c.prepare("SELECT name, value FROM settings WHERE owner = ?1 AND file = ?2 ORDER BY n")?;
    let l = q.query_map((ME, file), |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?.collect::<Result<Vec<_>, _>>()?;
    Ok(l.into_iter().filter_map(|(n, v)| Some((n, json::read(v.as_bytes())?.0))).collect())
}

impl Data {
    /// Reads every settings file. `mend`: a file that can't be read gets its last good content back, and the broken one is kept beside it.
    /// Ok: the files that can't be read and have no good content to go back to.
    pub fn read_settings(&self, mend: bool) -> Res<Vec<String>> {
        let mut lost = Vec::new();
        let dir = &self.places.config;
        let mut files = BTreeMap::new();
        for e in at(dir, std::fs::read_dir(dir))?.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.ends_with(".json") && !NOT_SETTINGS.contains(&n.as_str()) { files.insert(n, e.path()); }
        }
        let mut c = self.db()?;
        let t = c.transaction()?;
        for (n, path) in &files {
            if let Some((Value::Object(o), false)) = std::fs::read(path).ok().and_then(|b| json::read(&b)) {
                for (k, v) in &o { set(&t, n, k, v)?; }
                let mut q = t.prepare("SELECT n, name FROM settings WHERE owner = ?1 AND file = ?2")?;
                let gone: Vec<i64> = q.query_map((ME, n), |r| Ok((r.get(0)?, r.get::<_, String>(1)?)))?.collect::<Result<Vec<_>, _>>()?.into_iter().filter(|(_, k)| !o.contains_key(k)).map(|(i, _)| i).collect();
                for i in gone { t.execute("DELETE FROM settings WHERE n = ?1", [i])?; }
                continue;
            }
            let good = last_good(&t, n)?;
            if good.is_empty() { lost.push(n.clone()); continue; }
            if !mend { continue; }
            let aside = path.with_file_name(format!("{n}.broken-{}", now()));
            let text = serde_json::to_string_pretty(&Value::Object(good)).map_err(|e| Fault(e.to_string()))?;
            match std::fs::rename(path, &aside).and_then(|()| std::fs::write(path, text)) {
                Ok(()) => self.notice(format!("config\\{n} could not be read, so its last good settings are back. The file as it was: config\\{}.", aside.file_name().unwrap_or_default().display())),
                Err(e) => { let _ = std::fs::rename(&aside, path); self.notice(format!("config\\{n} can't be read, and putting its last good settings back failed: {e}")); }
            }
        }
        // A file that is gone was taken away on purpose (the old gateway goes back to its defaults).
        let mut q = t.prepare("SELECT DISTINCT file FROM settings WHERE owner = ?1 AND file LIKE '%.json'")?;
        let had = q.query_map([ME], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?;
        drop(q);
        for n in had.iter().filter(|n| !files.contains_key(*n)) { t.execute("DELETE FROM settings WHERE owner = ?1 AND file = ?2", (ME, n))?; }
        t.commit()?;
        Ok(lost)
    }
    /// All of them, for the page and the import's report.
    pub fn settings(&self) -> Res<Value> {
        let c = self.db()?;
        let mut q = c.prepare("SELECT file, name, value, known, changed FROM settings WHERE owner = ?1 ORDER BY file, n")?;
        let l = q.query_map([ME], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, bool>(3)?, r.get::<_, i64>(4)?)))?.collect::<Result<Vec<_>, _>>()?;
        Ok(l.into_iter().map(|(file, name, value, known, changed)| serde_json::json!({ "file": file, "name": name, "value": json::read(value.as_bytes()).map(|v| v.0), "known": known, "changed": changed })).collect())
    }
}
