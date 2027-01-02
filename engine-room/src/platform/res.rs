//! Windows shows a program's icon and its name from inside the program. This turns an .ico file and a few words into the
//! form the linker takes as it is (a .res file: each picture as one resource, a list that names them, and the words), so the
//! build needs no other tool. Only build.rs uses it; the program is built with it here just so its tests run.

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

#[cfg(test)]
mod tests {
    use super::*;

    /// Every resource of a .res file: kind, number, bytes.
    fn read(res: &[u8]) -> Vec<(u16, u16, Vec<u8>)> {
        let (mut at, mut all) = (0, Vec::new());
        while at < res.len() {
            let (size, head) = (u32_at(res, at).unwrap_or(u32::MAX) as usize, u32_at(res, at + 4).unwrap_or(0) as usize);
            assert_eq!(head, 32, "a head of another size at {at}");
            assert_eq!((u16_at(res, at + 8), u16_at(res, at + 12)), (Some(0xFFFF), Some(0xFFFF)));
            let data = res.get(at + 32..at + 32 + size).map(<[u8]>::to_vec).unwrap_or_default();
            assert_eq!(data.len(), size, "the file ends inside a resource");
            all.push((u16_at(res, at + 10).unwrap_or(0), u16_at(res, at + 14).unwrap_or(0), data));
            at += 32 + size.div_ceil(4) * 4;
        }
        assert_eq!(at, res.len(), "the file ends between two resources");
        all
    }
    /// An .ico file with these pictures (their bytes are made up: nothing here looks inside a picture).
    fn ico(pictures: &[&[u8]]) -> Vec<u8> {
        let mut b: Vec<u8> = [0u16, 1, pictures.len() as u16].iter().flat_map(|v| v.to_le_bytes()).collect();
        let mut from = 6 + 16 * pictures.len();
        for (i, p) in pictures.iter().enumerate() {
            b.extend([16 + i as u8, 16 + i as u8, 0, 0, 1, 0, 32, 0]);
            b.extend((p.len() as u32).to_le_bytes());
            b.extend((from as u32).to_le_bytes());
            from += p.len();
        }
        for p in pictures {
            b.extend(*p);
        }
        b
    }

    #[test]
    fn each_picture_becomes_a_resource_and_the_list_names_them() {
        let res = icon(&ico(&[b"first", b"the second one"])).unwrap_or_default();
        let all = read(&res);
        assert_eq!(all.iter().map(|r| (r.0, r.1)).collect::<Vec<_>>(), [(0, 0), (PICTURE, 1), (PICTURE, 2), (LIST, 1)]);
        assert_eq!((all.get(1).map(|r| r.2.as_slice()), all.get(2).map(|r| r.2.as_slice())), (Some(&b"first"[..]), Some(&b"the second one"[..])));
        let list = all.get(3).map(|r| r.2.clone()).unwrap_or_default();
        assert_eq!(list.len(), 6 + 2 * 14);
        assert_eq!((u16_at(&list, 0), u16_at(&list, 2), u16_at(&list, 4)), (Some(0), Some(1), Some(2)));
        // The second picture's line: its width, its size, its number.
        assert_eq!((list.get(20).copied(), u32_at(&list, 28), u16_at(&list, 32)), (Some(17), Some(14), Some(2)));
    }
    #[test]
    fn northstars_own_icon_goes_in_whole() {
        let star = include_bytes!("../../../northstar-icon.ico");
        let all = read(&icon(star).unwrap_or_default());
        let pictures: Vec<&(u16, u16, Vec<u8>)> = all.iter().filter(|r| r.0 == PICTURE).collect();
        assert!(pictures.len() >= 4, "the star has pictures in several sizes");
        assert_eq!(all.iter().filter(|r| r.0 == LIST).count(), 1);
        assert_eq!(pictures.iter().map(|p| p.2.len()).sum::<usize>(), star.len() - 6 - 16 * pictures.len());
    }
    /// The knots of a tree as (depth, name, text or bytes of the value), read back the way Windows does.
    fn knots(tree: &[u8], depth: usize, all: &mut Vec<(usize, String, Vec<u8>)>) {
        let mut at = 0;
        while at + 6 <= tree.len() {
            let (whole, length, text) = (usize::from(u16_at(tree, at).unwrap_or(0)), usize::from(u16_at(tree, at + 2).unwrap_or(0)), u16_at(tree, at + 4) == Some(1));
            assert!(whole >= 6 && at + whole <= tree.len(), "a knot that runs past its tree at {at}");
            let mut name = Vec::new();
            let mut i = at + 6;
            while let Some(c) = u16_at(tree, i).filter(|c| *c != 0) {
                name.push(c);
                i += 2;
            }
            let from = (i + 2).div_ceil(4) * 4;
            let bytes = if text { length * 2 } else { length };
            let value = tree.get(from..from + bytes).map(<[u8]>::to_vec).unwrap_or_default();
            assert_eq!(value.len(), bytes, "a value that runs past its knot");
            all.push((depth, String::from_utf16_lossy(&name), value));
            let below = (from + bytes).div_ceil(4) * 4;
            if below < at + whole {
                knots(tree.get(below..at + whole).unwrap_or_default(), depth + 1, all);
            }
            at = (at + whole).div_ceil(4) * 4;
        }
    }
    fn said(value: &[u8]) -> String {
        let units: Vec<u16> = value.chunks(2).filter_map(|c| u16_at(c, 0)).collect();
        String::from_utf16_lossy(&units).trim_end_matches('\0').to_string()
    }

    #[test]
    fn the_words_say_northstar_and_its_version() {
        let tree = words("Northstar", "northstar.exe", "1.2.3-dev.4");
        assert!(tree.len().is_multiple_of(2) && usize::from(u16_at(&tree, 0).unwrap_or(0)) == tree.len());
        let mut all = Vec::new();
        knots(&tree, 0, &mut all);
        let names: Vec<(usize, &str)> = all.iter().map(|k| (k.0, k.1.as_str())).collect();
        assert_eq!(names.first(), Some(&(0, "VS_VERSION_INFO")));
        assert!(names.contains(&(1, "StringFileInfo")) && names.contains(&(2, "040904B0")) && names.contains(&(1, "VarFileInfo")) && names.contains(&(2, "Translation")));
        let line = |name: &str| all.iter().find(|k| k.0 == 3 && k.1 == name).map(|k| said(&k.2));
        assert_eq!(line("FileDescription").as_deref(), Some("Northstar"));
        assert_eq!(line("ProductName").as_deref(), Some("Northstar"));
        assert_eq!(line("FileVersion").as_deref(), Some("1.2.3-dev.4"));
        assert_eq!(line("OriginalFilename").as_deref(), Some("northstar.exe"));
        assert_eq!(line("InternalName").as_deref(), Some("northstar"));
        // The fixed part: its signature, then 1.2 and 3.0 as two numbers each.
        let fixed = all.first().map(|k| k.2.clone()).unwrap_or_default();
        assert_eq!(fixed.len(), 52);
        assert_eq!((u32_at(&fixed, 0), u32_at(&fixed, 8), u32_at(&fixed, 12)), (Some(0xFEEF_04BD), Some(0x0001_0002), Some(0x0003_0000)));
        assert_eq!(all.iter().find(|k| k.1 == "Translation").map(|k| k.2.clone()), Some(vec![0x09, 0x04, 0xB0, 0x04]));
    }
    #[test]
    fn the_face_is_the_icon_and_the_words() {
        let res = face(&ico(&[b"first"]), "Northstar", "northstar.exe", "1.0.0").unwrap_or_default();
        assert_eq!(read(&res).iter().map(|r| (r.0, r.1)).collect::<Vec<_>>(), [(0, 0), (PICTURE, 1), (LIST, 1), (WORDS, 1)]);
        assert!(face(b"no icon", "Northstar", "northstar.exe", "1.0.0").is_err());
    }
    #[test]
    fn a_file_that_is_no_icon_is_refused() {
        let cut = ico(&[b"x"]);
        for junk in [b"".as_slice(), b"hello, I am a text", &[0, 0, 1, 0, 0, 0], &[0, 0, 1, 0, 2, 0, 1, 2, 3], cut.get(..20).unwrap_or_default()] {
            assert!(icon(junk).is_err());
        }
        // A picture that claims to lie beyond the end of the file.
        let mut long = ico(&[b"x"]);
        if let Some(b) = long.get_mut(14) { *b = 200; }
        assert!(icon(&long).is_err());
    }
}
