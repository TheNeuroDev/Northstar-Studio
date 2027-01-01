//! Puts the star and the name "Northstar" inside the throwaway program, as draft 187 does for the real one.
#[path = "res.rs"]
mod res;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=res.rs");
    println!("cargo:rerun-if-changed=../../northstar-icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let to = std::path::Path::new(&std::env::var("OUT_DIR")?).join("face.res");
        std::fs::write(&to, res::face(&std::fs::read("../../northstar-icon.ico")?, "Northstar", "northstar.exe", "0.0.0")?)?;
        println!("cargo:rustc-link-arg-bins={}", to.display());
    }
    Ok(())
}
