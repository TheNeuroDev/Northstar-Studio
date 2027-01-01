//! "Password locks files too": a start stops here, before the store and everything that needs it, until somebody typed the password (or the
//! recovery code). Only the sign-in page answers meanwhile, here and on your other devices. Then the start goes on with the key in hand, and
//! whoever asks something in those seconds waits for the answer, as at every start.
//!
//! A passkey can't do this: it says who you are, but it has no secret that could open a file.
use super::{keep::Password, *};
use crate::{Conn, data::key::{self, Key}, platform::Trace, settings};
use axum::{Router, extract::{ConnectInfo, State as Kept}};
use std::{sync::atomic::AtomicI64, time::Duration};
use tokio::{net::TcpListener, sync::{oneshot, watch}};

pub struct Room { login: Arc<Login>, settings: Arc<Settings>, places: Places, open: Mutex<Option<oneshot::Sender<Key>>>, asked: AtomicI64, door: watch::Sender<Option<Arc<Door>>> }

/// Answers on the door's own connections from now on, and after `opened` the door does, on the very same ones: nobody is turned away between.
pub fn room(l: Vec<TcpListener>, login: &Arc<Login>, settings: Arc<Settings>, places: Places) -> (Arc<Room>, oneshot::Receiver<Key>) {
    log::line("the store is locked with your password: waiting for it");
    let (tx, rx) = oneshot::channel();
    let room = Arc::new(Room { login: login.clone(), settings, places, open: Mutex::new(Some(tx)), asked: AtomicI64::new(0), door: watch::channel(None).0 });
    crate::listen(l, Router::new().fallback(enter).with_state(room.clone()));
    (room, rx)
}
async fn enter(Kept(room): Kept<Arc<Room>>, ConnectInfo(conn): ConnectInfo<Conn>, req: Request<Body>) -> Response<Body> {
    let mut door = room.door.subscribe();
    let now = door.borrow().clone();
    if let Some(d) = now { return crate::enter(Kept(d), ConnectInfo(conn), req).await; }
    if room.open.lock().is_ok_and(|o| o.is_some()) { return crate::framed(answer(&room, &conn, req).await); }
    // Somebody typed it: the rest of the start takes some seconds.
    let d = match tokio::time::timeout(Duration::from_secs(150), door.wait_for(Option::is_some)).await { Ok(Ok(d)) => d.clone(), _ => None };
    match d { Some(d) => crate::enter(Kept(d), ConnectInfo(conn), req).await, None => crate::framed(files::problem(503, "Northstar is starting. Try again in a moment.")) }
}
async fn answer(room: &Arc<Room>, conn: &Conn, req: Request<Body>) -> Response<Body> {
    let trace = conn.trace().await;
    // The rest of the start would have asked Tailscale whose computer this is. Here only when somebody comes from there, and not all the time.
    if trace == Trace::Tailscale || req.headers().contains_key("tailscale-user-login") {
        let (t, last) = (now(), room.asked.load(SeqCst));
        if t - last > 30_000 && room.asked.compare_exchange(last, t, SeqCst, SeqCst).is_ok() { settings::refresh_owner(&room.settings).await; }
    }
    let rules = room.settings.rules();
    let who = match crate::who(&room.settings, &trace, &rules, &req) { Ok(w) => w, Err(e) => { log::line(&format!("refused {} {}: {}", req.method(), req.uri().path(), e.why)); return files::problem(e.code, &e.say); } };
    let (p, body) = req.into_parts();
    let at = At::new(&who, &rules, &p.headers, None, Some(room.places.clone()));
    let path = p.uri.path();
    if let Some(r) = room.login.while_shut(&who, &rules, &p.method, path, &p.headers) { return r; }
    if path == "/login" { return page::page(&room.settings, &p.method, StatusCode::OK, &p.headers, false).await; }
    let Some(sub) = path.strip_prefix("/api/v1/login").filter(|r| r.is_empty() || r.starts_with('/')) else { return page::instead(&room.settings, &p.method, path, &p.headers, false).await };
    let (post, b) = match read(&p.method, body).await { Ok(v) => v, Err(r) => return r };
    let word = |k: &str| b.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let r = match (post, sub.trim_start_matches('/')) {
        (false, "" | "state") => { let mut v = room.login.looks(&at, true); put(&mut v, "wait", (room.login.left(&whose(&at)) + 999) / 1000); Ok(v.into()) }
        (true, "in") => room.by_password(&at, word("password")).await,
        (true, "recover") => room.by_paper(&at, word("code")).await,
        _ => return first(),
    };
    say(r)
}
impl Room {
    /// The start is over.
    pub fn opened(&self, d: Arc<Door>) { log::line("the store is open"); self.door.send_replace(Some(d)); }
    /// Hands the key on. Only the first one counts: two people may type it at once.
    fn hand_on(&self, k: Key) { if let Some(tx) = self.open.lock().ok().and_then(|mut o| o.take()) { let _ = tx.send(k); } }
    async fn by_password(&self, at: &At<'_>, typed: String) -> Result<Said, No> {
        let l = &self.login;
        let which = whose(at);
        let _turn = l.turn(&which).await?;
        l.may_try(&which).await?;
        let p = self.places.clone();
        let Some((key, way, root)) = l.beside(move |_| if typed.len() > 1024 { Ok(None) } else { key::by_password(&p, &typed) }).await?.map_err(trouble)? else { return Err(l.wrong(&which, "That password isn't right.")) };
        l.was_right(&which).await;
        // The key file is what counts here. A new password that was cut off, or a sign-in file that is gone, follows it.
        let check = root.check().map_err(broke)?;
        let _change = l.changing.lock().await;
        let was = l.keys();
        if was.as_ref().and_then(|k| k.password.as_ref()).is_none_or(|p| p.check != check) {
            let mut k = match was { Some(k) => k, None => keep::Keys { id: hex(&random::<16>()?), after: 0, user: random::<16>()?.to_vec(), password: None, passkeys: Vec::new() } };
            k.password = Some(Password { way, check, made: now() });
            if let Err(e) = l.keep(k).await { log::line(&format!("the sign-in could not be written again: {}", e.say)); }
        }
        let said = l.let_in(at, "password", "").await;
        self.hand_on(key);
        said
    }
    async fn by_paper(&self, at: &At<'_>, typed: String) -> Result<Said, No> {
        let l = &self.login;
        if !here(at.who) { return Err(no(403, "The recovery code opens your files only at the computer that Northstar runs on.")); }
        l.paper_is(self.places.clone(), typed.clone()).await?;
        let p = self.places.clone();
        let k = l.beside(move |_| if key::recover(&p, &typed)? { key::get(&p) } else { Err(Fault("the code did not open it".into())) }).await?.map_err(trouble)?;
        if l.on() { l.turn_off().await?; }
        log::line("the recovery code opened the store, and the sign-in is off");
        self.hand_on(k);
        Ok(Said { value: json!({ "ok": true, "off": true }), cookie: Some(cookie("", at.https(), 0)), forget: false })
    }
}
