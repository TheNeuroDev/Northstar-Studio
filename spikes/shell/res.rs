//! A copy of engine-room\src\platform\res.rs from draft 187 (without its tests), so that this throwaway program carries the
//! star and the name "Northstar" the way the real program does, and the taskbar and Task Manager show what they would show.

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?))
}
fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

const PICTURE: u16 = 3; // RT_ICON
const LIST: u16 = 14; // RT_GROUP_ICON
const WORDS: u16 = 16; // RT_VERSION

/// One resource: its size, its kind and number, then its bytes, filled up to four.
fn entry(out: &mut Vec<u8>, kind: u16, id: u16, flags: u16, data: &[u8]) {
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes()); // this head is always 32 bytes: kind and number are numbers, never names
    for n in [0xFFFF, kind, 0xFFFF, id] {
        out.extend(n.to_le_bytes());
    }
    out.extend(0u32.to_le_bytes()); // data version
    out.extend(flags.to_le_bytes());
    out.extend(0u16.to_le_bytes()); // no language
    out.extend([0u8; 8]); // version, characteristics
    out.extend(data);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}

/// The .res file for one .ico file. Its list gets the number 1, so it is the icon Windows shows for the program.
pub fn icon(ico: &[u8]) -> Result<Vec<u8>, String> {
    let bad = || "the icon is not an .ico file".to_string();
    if u16_at(ico, 0) != Some(0) || u16_at(ico, 2) != Some(1) {
        return Err(bad());
    }
    let n = u16_at(ico, 4).filter(|n| *n > 0).ok_or_else(bad)?;
    let mut out = Vec::new();
    entry(&mut out, 0, 0, 0, &[]); // every .res file begins with an empty one
    let mut list = Vec::new();
    for v in [0u16, 1, n] {
        list.extend(v.to_le_bytes());
    }
    for i in 0..n {
        // In the file: width, height, colors, a zero, planes, bits (8 bytes), the picture's size, where it begins.
        let at = 6 + 16 * usize::from(i);
        let head = ico.get(at..at + 12).ok_or_else(bad)?;
        let (size, from) = (u32_at(ico, at + 8).ok_or_else(bad)? as usize, u32_at(ico, at + 12).ok_or_else(bad)? as usize);
        let picture = ico.get(from..from.checked_add(size).ok_or_else(bad)?).filter(|p| !p.is_empty()).ok_or_else(bad)?;
        entry(&mut out, PICTURE, i + 1, 0x1010, picture);
        // In the list: the same 12 bytes, then the picture's number in place of where it begins.
        list.extend(head);
        list.extend((i + 1).to_le_bytes());
    }
    entry(&mut out, LIST, 1, 0x1030, &list);
    Ok(out)
}

fn fill(out: &mut Vec<u8>) {
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}

/// One knot of the tree Windows reads a program's words from: its length, the length of its value, whether the value is
/// text, its name, the value, then the knots below it. Each part begins at a multiple of four bytes.
fn knot(name: &str, text: Option<&str>, value: &[u8], below: &[Vec<u8>]) -> Vec<u8> {
    let written: Vec<u8> = text.map(|t| t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()).unwrap_or_default();
    let (value, length) = if text.is_some() { (written.as_slice(), written.len() / 2) } else { (value, value.len()) };
    let mut out = vec![0, 0];
    out.extend((length as u16).to_le_bytes());
    out.extend(u16::from(text.is_some() || (value.is_empty() && !below.is_empty())).to_le_bytes());
    out.extend(name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    fill(&mut out);
    out.extend(value);
    for b in below {
        fill(&mut out);
        out.extend(b);
    }
    let whole = (out.len() as u16).to_le_bytes();
    out.splice(0..2, whole);
    out
}

/// The words Windows shows for the program: Task Manager and the firewall's question use `says` as its name, where they
/// would show the file's name otherwise. `version` is like 1.0.0 or 1.0.0-dev.1; what follows the three numbers is only shown.
fn words(says: &str, file: &str, version: &str) -> Vec<u8> {
    let mut n = version.split(['-', '+']).next().unwrap_or("").split('.').map(|p| p.parse::<u16>().unwrap_or(0));
    let (major, minor, patch) = (n.next().unwrap_or(0), n.next().unwrap_or(0), n.next().unwrap_or(0));
    let (high, low) = ((u32::from(major) << 16) | u32::from(minor), u32::from(patch) << 16);
    // Signature, layout version, the file's version, the product's version, which flags count, flags,
    // made for 32-bit Windows and later, a program, no kind below that, no date.
    let fixed: Vec<u8> = [0xFEEF_04BD, 0x0001_0000, high, low, high, low, 0x3F, 0, 0x0004_0004, 1, 0, 0, 0].iter().flat_map(|v: &u32| v.to_le_bytes()).collect();
    let lines: Vec<Vec<u8>> = [
        ("FileDescription", says),
        ("ProductName", says),
        ("FileVersion", version),
        ("ProductVersion", version),
        ("InternalName", file.trim_end_matches(".exe")),
        ("OriginalFilename", file),
    ]
    .iter()
    .map(|(name, text)| knot(name, Some(text), &[], &[]))
    .collect();
    // 0409 and 04B0: the words are in English, written in Unicode. Windows looks them up under that pair.
    let texts = knot("StringFileInfo", None, &[], &[knot("040904B0", None, &[], &lines)]);
    let pair = knot("VarFileInfo", None, &[], &[knot("Translation", None, &[0x09, 0x04, 0xB0, 0x04], &[])]);
    knot("VS_VERSION_INFO", None, &fixed, &[texts, pair])
}

/// The .res file for the whole face of the program: its icon, and the name Windows shows for it.
pub fn face(ico: &[u8], says: &str, file: &str, version: &str) -> Result<Vec<u8>, String> {
    let mut out = icon(ico)?;
    entry(&mut out, WORDS, 1, 0x0030, &words(says, file, version));
    Ok(out)
}
