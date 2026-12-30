//! Reading and writing JSON so that what comes out is what went in: the order of the fields, every digit of a number, and
//! half an emoji too. A browser cuts text by its 16-bit units, so a title can end in the middle of an emoji. JSON writes
//! that half as \ud83d, which is no character of its own, and a Rust string can't hold it. It is kept as two characters of
//! Unicode's private range, SIGN and one that says which half, and becomes \ud83d again on the way out. A SIGN that was in the
//! text is kept as two of them, so every text comes out as it went in.
use serde_json::Value;

const HALVES: u32 = 0xD800;
const KEPT: u32 = 0x10_F800;
pub const SIGN: char = '\u{10F7FF}'; // \udbfd\udfff

fn code(t: &str, at: usize) -> Option<u32> { t.get(at..at + 6).and_then(|s| s.strip_prefix("\\u")).and_then(|h| u32::from_str_radix(h, 16).ok()) }
fn is_sign(t: &str, at: usize) -> bool { code(t, at) == Some(0xDBFD) && code(t, at + 6) == Some(0xDFFF) }
/// The value, and whether some bytes were no text at all (they show as question marks then).
pub fn read(b: &[u8]) -> Option<(Value, bool)> {
    let b = b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(b); // Notepad and older PowerShell write this mark
    let t = String::from_utf8_lossy(b);
    let garbled = matches!(t, std::borrow::Cow::Owned(_));
    let signs = t.contains(SIGN) || t.match_indices("\\u").any(|(i, _)| is_sign(&t, i));
    let v = if signs { None } else { serde_json::from_str(&t).ok() }.or_else(|| serde_json::from_str(&keep_halves(&t)?).ok())?;
    Some((v, garbled))
}
pub fn write(v: &Value) -> String { give_halves_back(v.to_string()) }

fn keep_halves(t: &str) -> Option<String> {
    let (mut out, mut from, mut at) = (String::with_capacity(t.len()), 0, 0);
    while let Some(i) = t.get(at..)?.find(['\\', SIGN]) {
        let here = at + i;
        let (len, new) = match code(t, here) {
            _ if t.get(here..)?.starts_with(SIGN) => (SIGN.len_utf8(), Some(SIGN)),
            Some(0xD800..0xDC00) if matches!(code(t, here + 6), Some(0xDC00..0xE000)) => (12, is_sign(t, here).then_some(SIGN)),
            Some(c @ 0xD800..0xE000) => (6, char::from_u32(c - HALVES + KEPT)),
            Some(_) => (6, None),
            None => (2, None), // \\ and \" and the like
        };
        at = here + len;
        if let Some(c) = new { out.push_str(t.get(from..here)?); out.push(SIGN); out.push(c); from = at; }
    }
    out.push_str(t.get(from..)?);
    Some(out)
}
pub fn give_halves_back(t: String) -> String {
    if !t.contains(SIGN) { return t; }
    let mut out = String::with_capacity(t.len() + 16);
    let mut l = t.chars();
    while let Some(c) = l.next() {
        if c != SIGN { out.push(c); continue; }
        match l.next() { Some(h) if h as u32 >= KEPT => out.push_str(&format!("\\u{:04x}", h as u32 - KEPT + HALVES)), Some(o) => out.push(o), None => {} }
    }
    out
}

pub fn text(v: Option<&Value>) -> &str { v.and_then(Value::as_str).unwrap_or_default() }
/// What PowerShell's [bool] makes of it.
pub fn yes(v: Option<&Value>) -> bool {
    match v { None | Some(Value::Null) => false, Some(Value::Bool(b)) => *b, Some(Value::Number(n)) => n.as_f64() != Some(0.0), Some(Value::String(s)) => !s.is_empty(), Some(_) => true }
}
/// A number, also one that was written as text. None for anything else, so one bad date never spoils a whole list.
pub fn number(v: Option<&Value>) -> Option<f64> { match v? { Value::Number(n) => n.as_f64(), Value::String(s) => s.trim().parse().ok(), _ => None }.filter(|n: &f64| n.is_finite()) }

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    #[test]
    fn it_comes_out_as_it_went_in() {
        for t in [
            r#"{"z":1,"a":2,"m":[1,null,true,{"k":"v"}]}"#, r#"{"n":0.1,"big":123456789012345678901234567890,"e":1e+21,"neg":-0.0,"exact":1.10}"#,
            "{\"t\":\"é ß 漢字 العربية 👩‍👩‍👧 \u{202e}x\u{0301}\"}", r#"{"t":"\u0000\u001f \\ \" / \n"}"#, r#"{"cut":"hello \ud83d"}"#, r#"{"cut":"\ude00 and \\ud83d stays text"}"#, r#"["\ud83d\ud83d","\ud83dx"]"#,
            // The characters that this uses itself, alone, beside a half and at the end.
            "[\"\u{10f7ff}\"]", "[\"\u{10f7ff}\u{10f800}\u{10ffff}\"]", "[\"\u{10f800}\"]", "[\"\\ud83d\u{10f7ff}\u{10f7ff}\\ud83d\"]",
        ] { let v = read(t.as_bytes()).unwrap(); assert!(!v.1); assert_eq!(write(&v.0), t); }
        // A pair is one character, whichever way it is written.
        assert_eq!(write(&read(br#"["\ud83d\ude00","\ud83d"]"#).unwrap().0), "[\"\u{1f600}\",\"\\ud83d\"]");
        assert_eq!(write(&read(br#"["\uDBFD\udfff\ud83d","\\udbfd\\udfff"]"#).unwrap().0), "[\"\u{10f7ff}\\ud83d\",\"\\\\udbfd\\\\udfff\"]");
        assert_eq!(read(b"\xef\xbb\xbf{\"a\":1}").unwrap().0["a"], 1);
        assert!(read(b"{\"a\":\"\xff\"}").unwrap().1);
        for bad in ["", "{", "{\"a\":\"cut o", "nul", "{}x", "\u{0}\u{0}\u{0}"] { assert!(read(bad.as_bytes()).is_none(), "{bad:?}"); }
    }
}
