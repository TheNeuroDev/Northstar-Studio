// What the program is built with: the commit it comes from, so `northstar version` and the page can say it, and Northstar's
// own files (everything under desktop/) as one piece, which `northstar install` unpacks.
use std::{path::Path, process::Command};

#[allow(dead_code)] // the program reads the pack, this script only writes it
#[path = "src/install/pack.rs"]
mod pack;

fn files(dir: &Path, under: &str, out: &mut Vec<(String, Vec<u8>)>) -> std::io::Result<()> {
    let mut all = std::fs::read_dir(dir)?.collect::<Result<Vec<_>, _>>()?;
    all.sort_by_key(std::fs::DirEntry::file_name); // the same pack from the same files, on every computer
    for e in all {
        let (name, kind) = (format!("{under}{}", e.file_name().to_string_lossy()), e.file_type()?);
        if kind.is_dir() {
            files(&e.path(), &format!("{name}/"), out)?;
        } else if kind.is_file() {
            out.push((name, std::fs::read(e.path())?));
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let git = |a: &[&str]| Command::new("git").args(a).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let commit = git(&["rev-parse", "--short", "HEAD"]);
    println!("cargo:rustc-env=NORTHSTAR_COMMIT={commit}");
    println!("cargo:rerun-if-changed=../.git/HEAD");
    println!("cargo:rerun-if-changed=../.git/index");
    println!("cargo:rerun-if-changed=../desktop");
    println!("cargo:rerun-if-changed=src/install/pack.rs");

    let (mut all, desktop) = (Vec::new(), Path::new("../desktop"));
    if desktop.is_dir() {
        files(desktop, "", &mut all)?;
    }
    // GitHub writes the commit into VERSION when it makes a ZIP of the source. Here nobody else does, and gw\setup.ps1 reads it.
    let version = format!("{commit} (tag: v{})\n", std::env::var("CARGO_PKG_VERSION")?);
    for (name, bytes) in &mut all {
        if name == "VERSION" {
            *bytes = version.clone().into_bytes();
        }
    }
    std::fs::write(Path::new(&std::env::var("OUT_DIR")?).join("desktop.pack"), pack::write(&all)?)?;
    Ok(())
}
