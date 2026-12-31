// Makes ZIPs for the tests, good ones and bad ones (unzip.rs, tests\updates.rs).
use std::io::Write;
pub struct One<'a> { pub name: &'a str, pub body: &'a [u8], pub squeeze: bool, pub kind: u32, /// Says it is this long.
    pub says: Option<u32> }
pub fn one<'a>(name: &'a str, body: &'a [u8]) -> One<'a> { One { name, body, squeeze: body.len() > 40, kind: 0, says: None } }
pub fn zip(l: &[One]) -> Vec<u8> {
    let (mut b, mut list) = (Vec::new(), Vec::new());
    for o in l {
        let mut c = Crc::new();
        c.update(o.body);
        let packed = if o.squeeze { let mut d = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast()); let _ = d.write_all(o.body); d.finish().unwrap_or_default() } else { o.body.to_vec() };
        let at = b.len() as u32;
        let mut h = Vec::new();
        h.extend(20u16.to_le_bytes()); h.extend(0u16.to_le_bytes()); h.extend((if o.squeeze { 8u16 } else { 0 }).to_le_bytes()); h.extend([0; 4]);
        h.extend(c.sum().to_le_bytes()); h.extend((packed.len() as u32).to_le_bytes()); h.extend(o.says.unwrap_or(o.body.len() as u32).to_le_bytes()); h.extend((o.name.len() as u16).to_le_bytes()); h.extend(0u16.to_le_bytes());
        b.extend(b"PK\x03\x04"); b.extend(&h); b.extend(o.name.as_bytes()); b.extend(&packed);
        list.extend(b"PK\x01\x02"); list.extend(20u16.to_le_bytes()); list.extend(&h); list.extend([0; 6]); list.extend(o.kind.to_le_bytes()); list.extend(at.to_le_bytes()); list.extend(o.name.as_bytes());
    }
    let at = b.len() as u32;
    b.extend(&list);
    b.extend(b"PK\x05\x06"); b.extend([0; 4]); b.extend((l.len() as u16).to_le_bytes()); b.extend((l.len() as u16).to_le_bytes()); b.extend((list.len() as u32).to_le_bytes()); b.extend(at.to_le_bytes()); b.extend([0; 2]);
    b
}
