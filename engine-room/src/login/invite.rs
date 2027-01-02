//! "Add a device": how a device gets in that has no passkey for its address yet, when there is no password either. A device that is signed in
//! shows a code after one more proof. The new one types it on the sign-in page, is in, and is offered its own passkey at once.
//!
//! The code is in one answer and nowhere else. Here, in memory, is only its hash, so a restart ends it. One at a time, for five minutes, for
//! one device. Whoever types a wrong one waits like after a wrong password, and five wrong ones, whoever typed them, end it.
use super::*;

/// Nothing that looks like something else: no 0, O, 1, I, L, U. Of 2 and Z, 5 and S, 8 and B only the digit, and the letter is read as it.
const LETTERS: &[u8; 27] = b"23456789ACDEFGHJKMNPQRTVWXY";
const LONG: usize = 8; // 27 to the 8th: 280 thousand millions, for five tries
const ENDS: i64 = 5 * MINUTE;
const TRIES: u32 = 5;

pub struct Invite { hash: String, pub ends: i64, wrong: u32 }
impl Invite { pub fn counts(&self, now: i64) -> bool { (1..=ENDS).contains(&(self.ends - now)) } } // a clock that was turned back gives no more time

fn new_code() -> Result<String, No> {
    let mut code = String::new();
    while code.len() < LONG { for b in random::<32>()? { if code.len() < LONG && b < 243 && let Some(c) = LETTERS.get(usize::from(b % 27)) { code.push(char::from(*c)); } } } // 243 = 9 x 27: each as likely as the others
    Ok(code)
}
/// As it was meant: small letters, spaces and dashes are all the same.
fn plain(typed: &str) -> String { typed.chars().take(64).filter(|c| c.is_ascii_alphanumeric()).map(|c| match c.to_ascii_uppercase() { 'Z' => '2', 'S' => '5', 'B' => '8', c => c }).collect() }

impl Login {
    /// A new one, and the one before is over.
    pub(super) fn new_invite(&self) -> Result<Value, No> {
        if !self.on() { return Err(no(409, "The sign-in is off, so every device can open Northstar already.")); }
        let (code, ends) = (new_code()?, now() + ENDS);
        self.state().invite = Some(Invite { hash: crate::sha256_hex(code.as_bytes()), ends, wrong: 0 });
        log::line("a code for a new device was made. It counts once, for five minutes");
        Ok(json!({ "code": format!("{}-{}", code.get(..4).unwrap_or_default(), code.get(4..).unwrap_or_default()), "ends": ends }))
    }
    pub(super) fn no_invite(&self) { self.state().invite = None; }
    pub(super) async fn by_code(self: &Arc<Self>, at: &At<'_>, typed: &str) -> Result<Said, No> {
        let which = whose(at);
        self.may_try(&which).await?;
        let hash = crate::sha256_hex(plain(typed).as_bytes());
        // Looked at and used up in one step: of two that type it at the same moment one gets in.
        let (right, over) = {
            let (mut s, t) = (self.state(), now());
            let right = s.invite.as_mut().is_some_and(|i| i.counts(t) && { let r = password::same(i.hash.as_bytes(), hash.as_bytes()); if !r { i.wrong += 1; } r });
            let over = !right && s.invite.as_ref().is_some_and(|i| i.wrong >= TRIES);
            if right || over || s.invite.as_ref().is_some_and(|i| !i.counts(t)) { s.invite = None; }
            (right, over)
        };
        if over { log::line("the code for a new device is over: five wrong tries"); }
        if !right { return Err(self.wrong(&which, "That code doesn't count. Check it, or make a new one.")); }
        self.was_right(&which).await;
        let mut said = self.let_in(at, "code", "").await?;
        // It has nothing to prove itself with yet, so for a few minutes its first passkey needs no proof.
        // Also when this address has one already: that one is another phone's, or this device would have used it.
        let offer = at.own && at.names_a_passkey().is_some();
        let word = said.cookie.as_deref().and_then(|c| c.split(';').next()?.split_once('=')).map(|(_, w)| crate::sha256_hex(w.as_bytes()));
        if let Some(h) = word.filter(|_| offer) { self.state().welcome = Some((h, now())); }
        put(&mut said.value, "offer", offer);
        Ok(said)
    }
    pub(super) fn is_welcome(&self, at: &At) -> bool { let s = self.state(); s.welcome.as_ref().is_some_and(|(h, t)| (0..FRESH).contains(&(now() - t)) && at.cookies.iter().any(|(_, c)| c == h)) && { drop(s); self.is_in(at) } }
    /// Its passkey is here. When that one is removed, this device is out as well.
    pub(super) async fn welcomed(self: &Arc<Self>, at: &At<'_>, passkey: &str) -> Result<(), No> {
        { let mut s = self.state(); s.welcome = None; for d in s.devices.iter_mut().filter(|d| at.cookies.iter().any(|(_, h)| *h == d.hash)) { d.by = passkey.into(); } }
        self.save_devices().await
    }
}
