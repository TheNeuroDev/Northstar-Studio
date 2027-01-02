//! Northstar's own files as one piece inside the program: the name and the bytes of everything under `desktop/`, one after
//! the other, with gzip over all of it. `build.rs` writes it and `install` reads it. Nothing else knows how it is laid out.
use std::io::{Read, Write};

/// For each file: how long its name is (2 bytes), the name with `/` between folders, how long it is (8 bytes), its bytes.
#[allow(dead_code)] // only build.rs and the tests make one
pub fn write(files: &[(String, Vec<u8>)]) -> std::io::Result<Vec<u8>> {
    let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    for (name, bytes) in files {
        let n = u16::try_from(name.len()).map_err(|_| std::io::Error::other(format!("{name}: the name is too long")))?;
        z.write_all(&n.to_be_bytes())?;
        z.write_all(name.as_bytes())?;
        z.write_all(&(bytes.len() as u64).to_be_bytes())?;
        z.write_all(bytes)?;
    }
    z.finish()
}

#[allow(dead_code)] // build.rs only writes
pub fn read(pack: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut all = Vec::new();
    flate2::read::GzDecoder::new(pack).read_to_end(&mut all).map_err(|e| format!("The files inside this program can't be read: {e}"))?;
    let cut = || "The files inside this program are cut off.".to_string();
    let (mut rest, mut out) = (all.as_slice(), Vec::new());
    while !rest.is_empty() {
        let (n, r) = rest.split_first_chunk::<2>().ok_or_else(cut)?;
        let (name, r) = r.split_at_checked(usize::from(u16::from_be_bytes(*n))).ok_or_else(cut)?;
        let (len, r) = r.split_first_chunk::<8>().ok_or_else(cut)?;
        let (bytes, r) = r.split_at_checked(usize::try_from(u64::from_be_bytes(*len)).map_err(|_| cut())?).ok_or_else(cut)?;
        out.push((String::from_utf8(name.to_vec()).map_err(|_| cut())?, bytes.to_vec()));
        rest = r;
    }
    Ok(out)
}
