//! Windows shows a program's icon from inside the program. This turns an .ico file into the form the linker takes as it is
//! (a .res file: each picture as one resource, and a list that names them), so the build needs no other tool. Only build.rs
//! uses it; the program is built with it here just so its tests run.

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?))
}
fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

const PICTURE: u16 = 3; // RT_ICON
const LIST: u16 = 14; // RT_GROUP_ICON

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
