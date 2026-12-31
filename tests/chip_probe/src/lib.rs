#![allow(dead_code)]
#[path = "../../../engine-room/src/platform/mod.rs"]
mod platform;
#[cfg(test)]
mod data { mod key_test {
#[cfg(windows)]
#[test]
#[ignore = "one at a time, and with accounts of its own: tests\\data_chip_test.ps1 runs it"]
fn the_way_of_the_chip() {
    use crate::platform::{keep::windows::{open_as_other, open_to_all, open_with, seal_with}, own_user};
    let soft = windows::Win32::Security::Cryptography::MS_KEY_STORAGE_PROVIDER;
    let file = std::path::PathBuf::from(std::env::var("NS_CHIP_FILE").unwrap());
    let owner = file.with_extension("owner");
    match std::env::var("NS_CHIP").unwrap().as_str() {
        "seal" => { std::fs::write(file, seal_with(soft, &[7; 32]).unwrap()).unwrap(); std::fs::write(owner, own_user().unwrap()).unwrap(); }
        "open" => assert_eq!(open_with(soft, &std::fs::read(file).unwrap()).unwrap(), [7; 32]),
        "refused" => println!("refused: {}", open_with(soft, &std::fs::read(file).unwrap()).unwrap_err()),
        "as-owner" => println!("refused: {}", open_as_other(soft, &std::fs::read_to_string(owner).unwrap(), &std::fs::read(file).unwrap()).unwrap_err()),
        // Somebody made a key under our name that everybody may use: it is replaced, not used.
        "foreign" => { open_to_all(soft).unwrap(); let b = seal_with(soft, &[7; 32]).unwrap(); assert_eq!(open_with(soft, &b).unwrap(), [7; 32]); std::fs::write(file, b).unwrap(); }
        // What a cleared chip leaves behind: a lock that no key opens any more. Sealing again makes a new one.
        "lost" => { open_to_all(soft).unwrap(); /* a new key under the old name */ assert!(open_with(soft, &std::fs::read(&file).unwrap()).is_err()); std::fs::write(file, seal_with(soft, &[7; 32]).unwrap()).unwrap(); }
        x => panic!("{x}"),
    }
}
} }
