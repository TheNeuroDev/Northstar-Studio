//! Manage > Sign-in: GET and POST under /api/v1/manage/login, and the same under /api/v1/login/settings (login.js). Whoever comes here has
//! signed in, when it is on. Turning it off, a new password, a passkey more or less, the files, locking later or never, and signing others
//! out: each asks once more who you are ("proof": the password, or a passkey), because a page that was left open is no proof.
//!
//! Turning it on, with a password or a passkey, is done at this computer alone. Done from a phone it would shut out whoever sits at the computer
//! and doesn't know that password: they would need the recovery code, or `northstar login off`.
//!
//!   GET                                     how it stands
//!   POST password {password, proof?}        turns it on, or a new password. Every other device is signed out
//!   POST ask {for: "new" | "again"}         the question for a passkey: for a new one, or as a proof
//!   POST add {passkey, proof?}              a new passkey for this address. Turns it on too, once there is a recovery code
//!   POST remove {id, proof}    off {proof}
//!   POST files {on, proof}                  "Password locks files too"
//!   POST after {minutes, proof?}            so long without use, then a device has to sign in again. 0: never, as at first. Longer than
//!                                           before, or never: with a proof
//!   POST invite {proof}                     the code for "Add a device": {code, ends}. In no other answer, log line or news
//!   POST lock {all?, proof?}                signs out this browser, or everybody, with a proof
//!   POST device {id, proof?}                signs out that device, with a proof when it isn't this browser
use super::{keep::{Keys, Passkey, Password}, *};
use crate::data::key;

/// Never, 5 minutes, 15 minutes, 1 hour, 4 hours.
const AFTER: [i64; 5] = [0, 5, 15, 60, 240];
pub struct Proof { root: Option<password::Root> }
fn text<'a>(b: &'a Value, k: &str) -> &'a str { b.get(k).and_then(Value::as_str).unwrap_or_default() }
fn blank_keys(user: Vec<u8>) -> Result<Keys, No> { Ok(Keys { id: hex(&random::<16>()?), after: 0, user, password: None, passkeys: Vec::new() }) }

impl At<'_> { fn safe(&self, name: &str) -> bool { name == "localhost" || !here(self.who) } } // over the tailnet it is https
impl Login {
    /// `path`: below /api/v1/manage/login.
    pub async fn answer(self: &Arc<Self>, at: &At<'_>, post: bool, path: &str, b: &Value) -> Result<Said, No> {
        if !post { return if path.is_empty() { Ok(self.stands(at).await?.into()) } else { Err(no(404, "not found")) }; }
        if path == "lock" {
            let all = b.get("all") == Some(&Value::Bool(true));
            if all && !at.own { return Err(not_yours()); }
            if all { self.prove(at, b).await?; self.no_invite(); }
            let n = self.sign_out(|d| all || at.cookies.iter().any(|(_, h)| *h == d.hash)).await?;
            log::line(if all { "every device was signed out" } else { "this browser was signed out" });
            return Ok(Said { value: json!({ "ok": true, "out": n }), cookie: Some(cookie("", at.https(), 0)), forget: true });
        }
        if !at.own { return Err(not_yours()); }
        match path {
            "password" => self.new_password(at, b).await,
            "ask" => {
                if text(b, "for") == "again" { let (c, name) = self.question(at, What::Again)?; return Ok(self.ask(&c, &name).into()); }
                let user = match self.keys() { Some(k) => k.user, None => random::<16>()?.to_vec() };
                let (c, name) = self.question(at, What::New { user: user.clone() })?;
                let known: Vec<_> = self.keys().iter().flat_map(|k| &k.passkeys).filter(|p| p.at == name).map(|p| json!({ "type": "public-key", "id": b64(&p.id) })).collect();
                Ok(json!({ "challenge": c, "rp": { "id": name, "name": "Northstar" }, "user": { "id": b64(&user), "name": "Northstar", "displayName": "Northstar" }, "pubKeyCredParams": [{ "type": "public-key", "alg": -7 }, { "type": "public-key", "alg": -257 }],
                    "attestation": "none", "authenticatorSelection": { "residentKey": "preferred", "userVerification": "required" }, "excludeCredentials": known, "timeout": FRESH }).into())
            }
            "add" => self.new_passkey(at, b).await,
            "remove" => {
                self.prove(at, b).await?;
                let _one = self.changing.lock().await;
                let mut k = self.keys().ok_or_else(|| no(409, "App lock is off."))?;
                self.no_invite(); // whoever lost a device may have lost one that had just made a code
                let n = k.passkeys.len();
                k.passkeys.retain(|p| b64(&p.id) != text(b, "id"));
                if k.passkeys.len() == n { return Err(no(404, "This passkey no longer exists.")); }
                if k.passkeys.is_empty() && k.password.is_none() { return Err(no(409, "This is the only sign-in method. Set a password first, or turn off App lock.")); }
                self.keep(k).await?;
                // Whoever came in with it is out. Not this browser: it just proved who it is.
                self.sign_out(|d| d.by == text(b, "id") && !at.cookies.iter().any(|(_, h)| *h == d.hash)).await?;
                Ok(self.stands(at).await?.into())
            }
            "off" => {
                self.prove(at, b).await?;
                let _one = self.changing.lock().await;
                if let Some((d, p)) = self.closed(at).await? { self.beside(move |_| key::reopen(&p, &d.key)).await?.map_err(says)?; } // the files first: cut off here, the sign-in is still on
                self.turn_off().await?;
                log::line("the sign-in was turned off");
                Ok(Said { value: self.stands(at).await?, cookie: Some(cookie("", at.https(), 0)), forget: false })
            }
            "invite" => { self.prove(at, b).await?; Ok(self.new_invite()?.into()) }
            "device" => {
                let id = text(b, "id").to_string();
                let is = |hash: &str| id.len() == 16 && hash.starts_with(&id);
                if !at.cookies.iter().any(|(_, h)| is(h)) { self.prove(at, b).await?; }
                self.no_invite();
                if self.sign_out(|d| is(&d.hash)).await? == 0 { return Err(no(404, "This device is already signed out.")); }
                Ok(self.stands(at).await?.into())
            }
            "files" => self.files(at, b).await,
            "after" => {
                let Some(n) = b.get("minutes").and_then(Value::as_i64).filter(|n| AFTER.contains(n)) else { return Err(no(400, "Select one of the listed times.")) };
                if self.keys().is_some_and(|k| k.after > 0 && (n == 0 || n > k.after)) { self.prove(at, b).await?; }
                let _one = self.changing.lock().await;
                let mut k = self.keys().ok_or_else(|| no(409, "App lock is off."))?;
                k.after = n;
                self.used(at.who, &at.cookies).await; // from now on, and not from when this page was opened
                self.keep(k).await?;
                log::line(&if n == 0 { "devices stay signed in until their 30 days are over".to_string() } else { format!("a device that isn't used for {n} minutes has to sign in again") });
                Ok(self.stands(at).await?.into())
            }
            _ => Err(no(404, "not found")),
        }
    }
    async fn stands(self: &Arc<Self>, at: &At<'_>) -> Result<Value, No> {
        let name = passkey::name_of(&at.host).filter(|n| at.safe(n));
        let port = at.host.split_once(':').map(|(_, p)| format!(":{p}")).unwrap_or_default();
        let (paper, can, closed) = match at.places.clone() {
            Some(p) if at.data.is_some() => self.beside(move |_| (key::recovery(&p).unwrap_or("none"), !key::readable(&p) || for_tests(), key::closed(&p).unwrap_or(false))).await?,
            Some(p) => (self.beside(move |_| if p.data.is_dir() { key::recovery(&p).unwrap_or("none") } else { "none" }).await?, false, false),
            None => ("none", false, false),
        };
        let s = self.state();
        let idle = s.idle();
        let password = s.keys.as_ref().is_some_and(|k| k.password.is_some());
        let why = if at.data.is_none() { "Chats are not in the encrypted data store yet." } else if !can { "Until Northstar 1.0, chats are also kept as unencrypted files for recovery, so locking the store alone would not protect them." } else if paper != "checked" { "Create and verify a recovery code first. Without one, a lost password makes the data unrecoverable." } else if !password { "Requires a password; a passkey is not sufficient." } else { "" };
        let mut v = json!({ "on": self.on(), "own": at.own, "here": here(at.who), "password": password, "recovery": paper, "after": s.keys.as_ref().map_or(0, |k| k.after),
            // Until when a code for a new device counts, never the code. null: none waits, or it was used.
            "invite": s.invite.as_ref().filter(|i| at.own && i.counts(now())).map(|i| i.ends),
            // Where a passkey can be made: this address, or the one that has to be opened for it.
            "address": { "name": name, "open": if name.is_none() && here(at.who) { format!("http://localhost{port}") } else { String::new() } },
            "files": { "on": closed, "can": closed || why.is_empty(), "why": if closed { "" } else { why } }, "passkeys": [], "devices": [] });
        if at.own && let Some(k) = &s.keys {
            put(&mut v, "passkeys", k.passkeys.iter().map(|p| json!({ "id": b64(&p.id), "name": p.name, "at": p.at, "here": Some(&p.at) == name.as_ref(), "made": p.made, "used": p.used })).collect::<Vec<_>>());
            let mut l: Vec<_> = s.devices.iter().filter(|d| d.counts(now(), idle)).collect();
            l.sort_by_key(|d| std::cmp::Reverse(d.used));
            put(&mut v, "devices", l.iter().map(|d| json!({ "id": d.hash.get(..16), "name": d.name, "where": if d.who == "owner" || d.who == "unknown" { "On this PC" } else if d.who.starts_with("tailnet") { "Over Tailscale" } else { "Another account on this PC" }, "how": d.how, "made": d.made, "used": d.used, "this": at.cookies.iter().any(|(_, h)| *h == d.hash) })).collect::<Vec<_>>());
        }
        Ok(v)
    }
    /// Once more: is it you? Without a sign-in there is nothing to ask for.
    pub(super) async fn prove(self: &Arc<Self>, at: &At<'_>, b: &Value) -> Result<Proof, No> {
        if !self.on() { return Ok(Proof { root: None }); }
        let p = b.get("proof").unwrap_or(&Value::Null);
        if let Some(k) = p.get("passkey") { self.passkey_is(at, k, What::Again).await?; return Ok(Proof { root: None }); }
        match p.get("password").and_then(Value::as_str) { Some(t) => Ok(Proof { root: Some(self.password_is(at, t).await?) }), None => Err(No { more: json!({ "again": true }), ..no(403, "Confirm with your password or passkey.") }) }
    }
    /// Which sign-in this is, and may this device change it? Asked before the proof, and once more when it is this one's turn (`was`): of two that
    /// turn it on at the same moment the second has shown nothing yet, and what was proven for another sign-in counts for none.
    fn which(&self, at: &At, was: Option<&Option<String>>) -> Result<Option<String>, No> {
        let id = self.keys().map(|k| k.id);
        if was.is_some_and(|w| *w != id) { return Err(No { more: json!({ "again": true }), ..no(403, "App lock was changed on another page or device. Reload the page and try again.") }); }
        if !self.on() && !here(at.who) { return Err(no(403, "App lock can be turned on only on the PC that runs Northstar.")); }
        Ok(id)
    }
    /// The store, while only the password opens it.
    async fn closed(self: &Arc<Self>, at: &At<'_>) -> Result<Option<(Arc<Data>, Places)>, No> {
        let (Some(d), Some(p)) = (at.data.cloned(), at.places.clone()) else { return Ok(None) };
        let q = p.clone();
        Ok(self.beside(move |_| key::closed(&q)).await?.map_err(trouble)?.then_some((d, p)))
    }
    async fn new_password(self: &Arc<Self>, at: &At<'_>, b: &Value) -> Result<Said, No> {
        let was = self.which(at, None)?;
        let new = text(b, "password").to_string();
        if let Some(why) = password::too_weak(&new) { return Err(no(400, why)); }
        self.prove(at, b).await?;
        let _one = self.changing.lock().await;
        self.which(at, Some(&was))?;
        let mut k = match self.keys() { Some(k) => k, None => blank_keys(random::<16>()?.to_vec())? };
        let (way, root) = self.beside(move |_| password::Way::new().and_then(|w| Ok((w.clone(), w.work(&new)?)))).await?.map_err(broke)?;
        let (check, files) = (root.check().map_err(broke)?, root.files().map_err(broke)?);
        // Closed files: both passwords open them until the new one is kept, then only that one. wait.rs knows what to do when it was cut off between.
        let closed = self.closed(at).await?;
        if let Some((d, p)) = closed.clone() { let w = way.clone(); self.beside(move |_| key::also(&p, &d.key, &w, &files)).await?.map_err(says)?; }
        k.password = Some(Password { way: way.clone(), check, made: now() });
        self.keep(k).await?;
        if let Some((d, p)) = closed { self.beside(move |_| key::only(&p, &d.key, &way)).await?.map_err(trouble)?; }
        self.no_invite();
        self.sign_out(|_| true).await?;
        log::line("the sign-in has a new password");
        self.back_in(at, "password", "").await
    }
    /// You just proved it: this browser stays, with a sign-in of its own.
    async fn back_in(self: &Arc<Self>, at: &At<'_>, how: &str, by: &str) -> Result<Said, No> {
        let mut said = self.let_in(at, how, by).await?;
        said.value = self.stands(at).await?;
        if let Some(l) = said.value.get_mut("devices").and_then(Value::as_array_mut) && let Some(d) = l.first_mut() { put(d, "this", true); } // its cookie is only on the way
        Ok(said)
    }
    async fn new_passkey(self: &Arc<Self>, at: &At<'_>, b: &Value) -> Result<Said, No> {
        let was = self.which(at, None)?;
        let (was_on, v) = (self.on(), b.get("passkey").cloned().unwrap_or_default());
        if !was_on && !self.beside({ let p = at.places.clone(); move |_| p.is_some_and(|p| p.data.is_dir() && key::recovery(&p).is_ok_and(|r| r == "checked")) }).await? { return Err(no(409, "Set a password or create a recovery code first. Otherwise a lost passkey would lock you out.")); }
        // A device that just came in with a code has nothing else to show yet.
        let welcome = b.get("proof").is_none_or(Value::is_null) && self.is_welcome(at);
        if !welcome { self.prove(at, b).await?; }
        let _one = self.changing.lock().await;
        self.which(at, Some(&was))?;
        if welcome && !self.is_welcome(at) { return Err(no(403, "This device already has a passkey.")); } // two at the same moment
        let q = self.answered(at, &v, |w| matches!(w, What::New { .. })).ok_or_else(|| no(403, "The request timed out. Try again."))?;
        let n = passkey::new(&v, &passkey::Asked { challenge: &q.bytes, name: &q.name, origin: &at.origin }).map_err(|e| { log::line(&format!("a new passkey was refused: {e}")); no(400, "This passkey is not supported. Try again, or use a password.") })?;
        let mut k = match self.keys() { Some(k) => k, None => blank_keys(if let What::New { user } = &q.what { user.clone() } else { Vec::new() })? };
        if k.passkeys.iter().any(|p| p.id == n.id) { return Err(no(409, "This passkey is already registered.")); }
        if k.passkeys.len() >= 50 { return Err(no(409, "The limit of 50 passkeys is reached. Remove one first.")); }
        let by = b64(&n.id);
        k.passkeys.push(Passkey { id: n.id, key: n.key, at: q.name, count: n.count, name: device_name(&at.agent), made: now(), used: now() });
        self.keep(k).await?;
        if welcome { self.welcomed(at, &by).await?; }
        log::line("the sign-in has a new passkey");
        if was_on { Ok(self.stands(at).await?.into()) } else { self.back_in(at, "passkey", &by).await }
    }
    async fn files(self: &Arc<Self>, at: &At<'_>, b: &Value) -> Result<Said, No> {
        let on = b.get("on") == Some(&Value::Bool(true));
        let Some(root) = self.prove(at, b).await?.root else { return Err(no(409, "Requires the password; a passkey is not sufficient.")) };
        let _one = self.changing.lock().await;
        let was = self.closed(at).await?;
        if on == was.is_some() { return Ok(self.stands(at).await?.into()); }
        let (Some(d), Some(p)) = (at.data.cloned(), at.places.clone()) else { return Err(no(409, "Chats are not in the encrypted data store yet.")) };
        if on {
            let now = self.stands(at).await?;
            if let Some(why) = now.pointer("/files/why").and_then(Value::as_str).filter(|w| !w.is_empty()) { return Err(no(409, why)); }
            let (way, with) = (self.keys().and_then(|k| k.password).map(|p| p.way).ok_or_else(|| no(409, "Requires a password."))?, root.files().map_err(broke)?);
            self.beside(move |_| key::close(&p, &d.key, &way, &with)).await?.map_err(says)?;
            log::line("the store opens only with the password from now on");
        } else {
            self.beside(move |_| key::reopen(&p, &d.key)).await?.map_err(says)?;
            log::line("the store opens by itself again");
        }
        Ok(self.stands(at).await?.into())
    }
}
fn not_yours() -> No { no(403, "Only the owner of this PC can change this, on the PC or on a device with the same Tailscale account.") }
/// What key.rs says to a person goes to that person. The rest is for the log.
fn says(e: Fault) -> No { if e.0.starts_with("This computer can't keep") || e.0.starts_with("Make a recovery code") { no(409, e.0) } else { trouble(e) } }
/// The tests have chats beside their store, and want to see the rest all the same.
fn for_tests() -> bool { cfg!(debug_assertions) && std::env::var_os("NORTHSTAR_TEST_FILES").is_some() }
