//! Which keys may sign a release of Northstar. They stand in one place, get.ps1 at the top of the repo, where the install line looks too:
//!   $Signer = '<the public half, one line>'            or with a spare:   $Signer = '<the one in use>', '<the spare>'
//! build.rs reads them from there, so they are inside the program and nothing on this computer or online can change them. A line that isn't
//! there, or is empty, is no key. A slip in one stops the build: a program with a wrong key would refuse every release there will ever be.
pub fn of(get: &str) -> Result<Vec<String>, String> {
    let Some(line) = get.lines().find_map(|l| l.trim_start().strip_prefix("$Signer = ")) else { return Ok(Vec::new()) };
    // Every second piece stands between quotes.
    let keys: Vec<String> = line.split('#').next().unwrap_or_default().split('\'').skip(1).step_by(2).filter(|k| !k.is_empty()).map(str::to_string).collect();
    // RSA 3072 as scripts\release-list.ps1 writes it: 384 bytes in base64.
    if let Some(k) = keys.iter().find(|k| k.len() != 512 || !k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/')) { return Err(format!("get.ps1: $Signer holds something that is no key ({} characters instead of 512)", k.len())); }
    if keys.len() > 2 { return Err("get.ps1: $Signer holds more than two keys: the one in use and a spare".into()); }
    Ok(keys)
}
