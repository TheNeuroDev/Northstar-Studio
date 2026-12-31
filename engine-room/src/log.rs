//! logs\front-door.log: one line per thing worth knowing, kept under 2 MB (the older half moves to front-door.log.1).
use std::{io::Write, path::PathBuf, sync::{Mutex, OnceLock}, time::{Duration, SystemTime, UNIX_EPOCH}};

static FILE: OnceLock<Mutex<PathBuf>> = OnceLock::new();
pub fn start(root: &std::path::Path) { let d = root.join("logs"); let _ = std::fs::create_dir_all(&d); let _ = FILE.set(Mutex::new(d.join("front-door.log"))); }
/// Universal time, as 2026-12-30 04:15:09Z.
fn now() -> String { at(SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO).as_secs()) }
/// The same for a moment that is `s` seconds after 1970.
pub fn at(s: u64) -> String {
    let (days, t) = ((s / 86400) as i64, s % 86400);
    let z = days + 719_468; let era = z.div_euclid(146_097); let doe = z.rem_euclid(146_097); // days to a date, Howard Hinnant's method
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{d:02} {:02}:{:02}:{:02}Z", yoe + era * 400 + i64::from(m <= 2), t / 3600, t / 60 % 60, t % 60)
}
pub fn line(text: &str) {
    let clean: String = text.chars().take(600).map(|c| if c.is_control() { ' ' } else { c }).collect();
    let Some(f) = FILE.get().and_then(|f| f.lock().ok()) else { eprintln!("{clean}"); return };
    if std::fs::metadata(&*f).is_ok_and(|m| m.len() > 2_000_000) { let _ = std::fs::rename(&*f, f.with_extension("log.1")); }
    if let Ok(mut o) = std::fs::OpenOptions::new().create(true).append(true).open(&*f) { let _ = writeln!(o, "{} {clean}", now()); }
}
#[cfg(test)]
mod tests { #[test] fn looks_like_a_date() { let n = super::now(); assert!(n.len() == 20 && n.starts_with("20") && n.ends_with('Z'), "{n}"); } }
