// The commit this program was built from and its date, so `northstar version` and the page can say it, and which keys may sign a release.
use std::process::Command;
#[path = "src/manage/keys.rs"]
mod keys;
fn main() -> Result<(), String> {
    let git = |a: &[&str]| Command::new("git").args(a).env("TZ", "UTC0").output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    println!("cargo:rustc-env=NORTHSTAR_COMMIT={}", git(&["rev-parse", "--short", "HEAD"]));
    println!("cargo:rustc-env=NORTHSTAR_DATE={}", git(&["log", "-1", "--format=%cd", "--date=format-local:%Y-%m-%dT%H:%M:%SZ"]));
    println!("cargo:rustc-env=NORTHSTAR_SIGNERS={}", keys::of(&std::fs::read_to_string("../get.ps1").unwrap_or_default())?.join(" "));
    for f in ["../.git/HEAD", "../.git/index", "../get.ps1", "src/manage/keys.rs"] { println!("cargo:rerun-if-changed={f}"); }
    Ok(())
}
