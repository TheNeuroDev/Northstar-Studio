//! What the sign-in remembers, in two files in the folder `secrets` (only this account, administrators and Windows itself may read it; Code's
//! agent may not). Not in the store: that one can be locked while somebody signs in.
//!
//!   secrets\login.json           there: the sign-in is on. How to check your password, and your passkeys' public halves. Written in one step
//!   secrets\login-devices.json   who is signed in (only the hash of each one's cookie), and wrong tries. Lost: everybody signs in once more
//!   secrets\login-in-use         there while the sign-in is on, and held by the Northstar that may write these files. While it is there the
//!                                old gateway never answers by itself (gw\door.ps1), and scripts\engine-room.ps1 doesn't go back to it
//!   secrets\program-key.txt      new at each start, for Northstar's own scripts: whoever can read it could read all the rest too
use super::password::Way;
use crate::data::{Res, at, chats::write_whole, read_file};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::{Path, PathBuf}};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Password { pub way: Way, pub check: [u8; 32], pub made: i64 }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passkey { pub id: Vec<u8>, pub key: Vec<u8>, /// The name it belongs to: localhost.
    pub at: String, pub count: u32, pub name: String, pub made: i64, pub used: i64 }
/// `id`: another one each time the sign-in is turned on, so no old cookie ever counts again. `user`: what passkeys know you by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keys { pub id: String, /// So many minutes without use, then a device has to sign in again. 0: never by itself.
    pub after: i64, pub user: Vec<u8>, pub password: Option<Password>, pub passkeys: Vec<Passkey> }
#[derive(Clone, Debug)]
pub struct Device { pub hash: String, /// Who it was when it signed in: a cookie counts for nobody else.
    pub who: String, pub name: String, pub made: i64, pub used: i64, pub how: String, /// The passkey it came in with.
    pub by: String, /// When `used` was last written down.
    pub saved: i64, /// Ends what it is still being sent when it is signed out.
    pub end: CancellationToken }
impl Device {
    /// Does its sign-in still count? `idle`: for so long it may rest. A clock that was turned back ends nothing.
    pub fn counts(&self, now: i64, idle: i64) -> bool { now - self.made < super::KEPT && (idle == 0 || now - self.used < idle) }
}
pub type Tries = BTreeMap<String, (u32, i64)>;

fn text(v: &Value, k: &str) -> Option<String> { v.get(k)?.as_str().map(String::from) }
fn num(v: &Value, k: &str) -> i64 { v.get(k).and_then(Value::as_i64).unwrap_or_default() }
fn bin(v: &Value, k: &str) -> Option<Vec<u8>> { B64.decode(v.get(k)?.as_str()?).ok() }
impl Keys {
    /// None: something in it is not as it was written. Then nobody comes in, rather than everybody.
    pub fn read(b: &[u8]) -> Option<Keys> {
        let v: Value = serde_json::from_slice(b).ok()?;
        let password = match v.get("password")? { Value::Null => None, p => Some(Password { way: Way::read(p)?, check: bin(p, "check")?.try_into().ok()?, made: num(p, "made") }) };
        let passkeys = v.get("passkeys")?.as_array()?.iter().map(|p| Some(Passkey { id: bin(p, "id")?, key: bin(p, "key")?, at: text(p, "at")?, count: u32::try_from(p.get("count")?.as_u64()?).ok()?, name: text(p, "name")?, made: num(p, "made"), used: num(p, "used") })).collect::<Option<Vec<_>>>()?;
        Some(Keys { id: text(&v, "id").filter(|i| i.len() == 32)?, after: num(&v, "after").clamp(0, 60 * 24 * 30), user: bin(&v, "user")?, password, passkeys }).filter(|k| k.password.is_some() || !k.passkeys.is_empty())
    }
    pub fn write(&self) -> Vec<u8> {
        let password = self.password.as_ref().map(|p| { let mut v = p.way.write(); super::put(&mut v, "check", B64.encode(p.check)); super::put(&mut v, "made", p.made); v });
        let keys: Vec<_> = self.passkeys.iter().map(|p| json!({ "id": B64.encode(&p.id), "key": B64.encode(&p.key), "at": p.at, "count": p.count, "name": p.name, "made": p.made, "used": p.used })).collect();
        serde_json::to_vec_pretty(&json!({ "about": "Northstar's sign-in. If you can't sign in any more: stop Northstar, then northstar login off", "version": 1, "id": self.id, "after": self.after, "user": B64.encode(&self.user), "password": password, "passkeys": keys })).unwrap_or_default()
    }
}
pub struct Files(pub PathBuf);
impl Files {
    pub fn of(root: &Path) -> Files { Files(root.join("secrets")) }
    pub fn keys(&self) -> PathBuf { self.0.join("login.json") }
    pub fn devices(&self) -> PathBuf { self.0.join("login-devices.json") }
    pub fn program(&self) -> PathBuf { self.0.join("program-key.txt") }
    pub fn in_use(&self) -> PathBuf { self.0.join("login-in-use") }
    pub fn write_keys(&self, k: &Keys) -> Res<()> { write_whole(&self.keys(), &k.write()) }
    /// The file that says "on" goes first.
    pub fn off(&self) -> Res<()> { for f in [self.keys(), self.devices(), self.program()] { match std::fs::remove_file(&f) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => at(&f, Err(e))?, _ => {} } } Ok(()) }
    /// Nobody keeps the door any more: the old gateway may answer by itself again, when it has to.
    pub fn unmark(&self) -> Res<()> { match std::fs::remove_file(self.in_use()) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => at(&self.in_use(), Err(e)), _ => Ok(()) } }
    pub fn write_devices(&self, id: &str, d: &[Device], t: &Tries) -> Res<()> {
        let l: Vec<_> = d.iter().map(|d| json!({ "hash": d.hash, "who": d.who, "name": d.name, "made": d.made, "used": d.used, "how": d.how, "by": d.by })).collect();
        write_whole(&self.devices(), &serde_json::to_vec_pretty(&json!({ "login": id, "devices": l, "tries": t.iter().map(|(k, (n, at))| (k.clone(), json!([n, at]))).collect::<serde_json::Map<_, _>>() })).unwrap_or_default())
    }
    /// What can't be read counts as nobody signed in. The wrong tries of a sign-in that was on before count on.
    pub fn read_devices(&self, id: &str) -> (Vec<Device>, Tries) {
        let v: Value = read_file(&self.devices()).ok().flatten().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let tries = v.get("tries").and_then(Value::as_object).into_iter().flatten().filter_map(|(k, t)| Some((k.clone(), (u32::try_from(t.get(0)?.as_u64()?).ok()?, t.get(1)?.as_i64()?)))).collect();
        if text(&v, "login").as_deref() != Some(id) { return (Vec::new(), tries); }
        let one = |d: &Value| Some(Device { hash: text(d, "hash").filter(|h| h.len() == 64)?, who: text(d, "who")?, name: text(d, "name")?, made: num(d, "made"), used: num(d, "used"), how: text(d, "how")?, by: text(d, "by").unwrap_or_default(), saved: num(d, "used"), end: CancellationToken::new() });
        (v.get("devices").and_then(Value::as_array).into_iter().flatten().filter_map(one).collect(), tries)
    }
}
