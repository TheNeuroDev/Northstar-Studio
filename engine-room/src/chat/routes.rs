//! The new Chat's addresses, all below /api/v1/chat/. A page says what was pressed and gets a short yes; what comes of it, it hears on its
//! stream like every other page (mod.rs). What an address takes and gives is written down in northstar/part-6/contract.md of the plan.
use super::{Chats, ask, files as papers, good_id, on, tools};
use crate::{Door, data::{Fault, Res, chats::private_id, disk_is_full, json, tree::{No, Said, Say, Told, good_file}}, engines::{Need, answers, keeper::By, routes::say, spec}, files, log};
use axum::{body::Body, http::{Method, Request, Response, StatusCode, header}};
use http_body_util::{BodyExt, Limited};
use serde_json::{Map, Value, json};
use std::{sync::{Arc, atomic::Ordering::Relaxed}, time::Duration};

fn no(code: u16, word: &str, why: &str) -> Response<Body> { say(code, &json!({ "error": why, "code": word })) }
fn trouble(e: &Fault) -> Response<Body> {
    log::line(&format!("chat: {e}"));
    if disk_is_full(e) { no(507, "full", "The disk is full, so this could not be saved. Previously saved data is intact.") } else { no(500, "store", "Northstar could not save or read this. Previously saved data is intact. Details are in front-door.log.") }
}
fn yes<T>(r: Told<T>, f: impl FnOnce(T) -> Value) -> Response<Body> { match r { Ok(Ok(t)) => say(200, &f(t)), Ok(Err(No(code, word, why))) => no(code, word, why), Err(e) => trouble(&e) } }
fn ended() -> Response<Body> { no(410, "gone", "This private chat has ended. Nothing was saved.") }
fn good_ask(a: &str) -> bool { a.strip_prefix("a_").is_some_and(|r| (8..=40).contains(&r.len()) && r.bytes().all(|b| b.is_ascii_alphanumeric())) }
fn list(v: Option<&Value>) -> Vec<String> { v.and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect() }
fn places(v: Option<&Value>) -> Vec<usize> { v.and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_u64).map(|n| n as usize).collect() }

pub async fn serve(door: &Arc<Door>, c: Arc<Chats>, req: Request<Body>) -> Response<Body> {
    c.begin().await;
    let path = req.uri().path().get("/api/v1/chat/".len()..).unwrap_or_default().to_string();
    let query = req.uri().query().unwrap_or_default().to_string();
    let arg = |n: &str| query.split('&').find_map(|p| p.strip_prefix(n)?.strip_prefix('=')).and_then(|v| files::decode(&v.replace('+', " "))).unwrap_or_default();
    let get = matches!(*req.method(), Method::GET | Method::HEAD);
    if get {
        return match path.as_str() {
            "list" => match c.store(|d| d.talks()).await { Ok(mut l) => { let w = c.writing(); for t in &mut l { if let Some(o) = t.as_object_mut() { let is = w.iter().any(|w| o.get("id").is_some_and(|i| i == w)); o.insert("writing".into(), is.into()); } } packed(&req, &json!({ "sync": c.sync.load(Relaxed), "chats": l })) } Err(e) => trouble(&e) },
            "before" => { let (id, n) = (arg("chat"), arg("n").parse::<i64>().unwrap_or(0)); match c.of(&id.clone(), move |d| d.window(&id, Some(n), crate::data::tree::WINDOW)).await { Ok(Some(v)) => packed(&req, &v), Ok(None) => no(404, "gone", "This chat no longer exists."), Err(e) => trouble(&e) } }
            "look" => { let (id, n, i) = (arg("chat"), arg("n").parse::<i64>().unwrap_or(0), arg("i").parse::<usize>().unwrap_or(usize::MAX)); match c.of(&id.clone(), move |d| d.look(&id, n, i)).await { Ok(Some(v)) => packed(&req, &v), Ok(None) => no(404, "gone", "This file no longer exists."), Err(e) => trouble(&e) } }
            "find" => { let q = arg("q"); match c.store(move |d| d.find(&q)).await { Ok(l) => say(200, &json!({ "found": l })), Err(e) => trouble(&e) } }
            "export" => export(&c, arg("chat")).await,
            "settings" => settings(door, &c).await,
            "models" => {
                let (d, e) = (door.clone(), c.engines.clone());
                let l = tokio::task::spawn_blocking(move || crate::models::files::for_chat(&e.root, &e.card, &d.shelf)).await.unwrap_or_default();
                say(200, &json!({ "models": l, "coming": coming(door).await }))
            }
            p => match p.strip_prefix("file/").filter(|f| good_file(f)) {
                Some(f) => {
                    // Opened here and nowhere else: what is sealed in the store isn't left readable in a browser's own store either.
                    let name = f.to_string();
                    let b = match c.private_file(f) { Some(b) => Some(b), None => match c.store(move |d| d.bytes_of(&name)).await { Ok(b) => b, Err(e) => return trouble(&e) } };
                    let Some(b) = b else { return files::problem(404, "not found") };
                    let mut r = files::answer(StatusCode::OK, &[(header::CACHE_CONTROL, "no-store"), (header::CONTENT_LENGTH, &b.len().to_string())], b);
                    dressed(f, r.headers_mut());
                    r
                }
                None => files::problem(404, "not found"),
            },
        };
    }
    if req.method() != Method::POST { return files::problem(405, "method"); }
    let most = door.settings.body_most();
    let b = match Limited::new(req.into_body(), most).collect().await { Ok(b) => b.to_bytes(), Err(_) => return no(413, "big", "The message is too large.") };
    let Some((Value::Object(a), _)) = json::read(&b) else { return no(400, "bad", "The request could not be read.") };
    drop(b);
    let id = json::text(a.get("chat")).to_string();
    let n = a.get("n").and_then(Value::as_i64);
    let ask = json::text(a.get("ask")).to_string();
    if !(matches!(path.as_str(), "settings" | "file" | "longer") || path == "draft" && id.is_empty()) && !good_id(&id) { return no(400, "bad", "The chat is not valid."); }
    // What is meant for a private chat never falls back to what is kept: not with a name that is none, and not once the chat has ended.
    if matches!(path.as_str(), "file" | "draft") && !id.is_empty() && !good_id(&id) { return no(400, "bad", "The chat is not valid."); }
    if private_id(&id) && !matches!(path.as_str(), "stop" | "delete") && c.has_ended(&id) { return ended(); }
    if matches!(path.as_str(), "send" | "edit" | "again") && !good_ask(&ask) { return no(400, "bad", "The request could not be read."); }
    let net = c.data.offline.load(std::sync::atomic::Ordering::Relaxed);
    let mut how: Map<String, Value> = ["web", "think"].iter().filter_map(|k| Some(((*k).to_string(), Value::Bool(json::yes(Some(a.get(*k)?)))))).collect();
    // A page that hasn't heard of the other network mode yet: what it says of the web is from before.
    if a.get("net").and_then(Value::as_i64).is_some_and(|n| n != net) { how.shift_remove("web"); }
    let ok = |()| json!({ "ok": true });
    let begun = |s: Said| json!({ "ok": true, "n": s.n, "answer": s.answer });
    match path.as_str() {
        "send" | "edit" => {
            if path == "edit" && n.is_none() { return no(400, "bad", "No message was specified."); }
            let s = Say { chat: id.clone(), ask, text: json::text(a.get("text")).to_string(), images: list(a.get("images")), files: list(a.get("files")), keep: (list(a.get("keep")), places(a.get("keep"))), beside: if path == "edit" { n } else { None }, after: a.get("after").and_then(Value::as_i64), how: { let mut h = how.clone(); if h.contains_key("web") { h.insert("net".into(), net.into()); } h } };
            let mut set = how;
            if !set.is_empty() { set.insert("sent".into(), true.into()); }
            let i = id.clone();
            let d = match c.begun_in(&id) { Ok(Some(d)) => d, Ok(None) => return ended(), Err(e) => return trouble(&e) };
            let r = on(d, move |d| { let r = d.say(s)?; if r.is_ok() && !set.is_empty() { let _ = d.set_talk(&i, &set, true)?; } Ok(r) }).await;
            if let Ok(Ok(s)) = &r { if let Some(n) = n.filter(|_| path == "edit") { replaced(&c, &id, n, s).await; } moved(&c, &id); }
            yes(r, begun)
        }
        "again" => {
            let Some(n) = n else { return no(400, "bad", "No answer was specified.") };
            let i = id.clone();
            let r = c.of(&id, move |d| d.say_again(&i, &ask, n, &how)).await;
            if let Ok(Ok(s)) = &r { replaced(&c, &id, n, s).await; moved(&c, &id); }
            yes(r, begun)
        }
        "go-on" => { let Some(n) = n else { return no(400, "bad", "No answer was specified.") }; let i = id.clone(); let r = c.of(&id, move |d| d.go_on(&i, n)).await; if matches!(r, Ok(Ok(()))) { moved(&c, &id); } yes(r, ok) }
        "stop" => match c.stop(&id, n).await { Ok(()) => say(200, &ok(())), Err(e) => trouble(&e) },
        "show" => { let (Some(n), i) = (n, id.clone()) else { return no(400, "bad", "No message was specified.") }; let step = a.get("step").and_then(Value::as_i64).unwrap_or(0); let r = c.of(&id, move |d| d.show_branch(&i, n, step)).await; c.room(&id).changed(); c.told(); yes(r, ok) }
        "set" => { let i = id.clone(); let r = c.of(&id, move |d| d.set_talk(&i, &a, true)).await; c.room(&id).changed(); c.told(); yes(r, ok) }
        "draft" => if private_id(&id) { say(200, &ok(())) } else { yes(c.store(move |d| d.set_draft(&id, &a)).await, ok) },
        "delete" => {
            let _ = c.stop(&id, None).await;
            let i = id.clone();
            // A private one is gone for good, and at once.
            let r = if private_id(&id) { c.forget(&id); Ok(()) } else { c.store(move |d| d.delete_chats_at(&[i], crate::data::chats::Turn::next())).await };
            c.room(&id).changed();
            c.told();
            match r { Ok(()) => say(200, &ok(())), Err(e) => trouble(&e) }
        }
        "note" => { let (Some(n), Some(i)) = (n, a.get("i").and_then(Value::as_u64)) else { return no(400, "bad", "No note was specified.") }; let r = note(&c, &id, n, i as usize, json::text(a.get("do")).to_string()).await; c.room(&id).changed(); yes(r, ok) }
        "preview" => { let Some(n) = n else { return no(400, "bad", "No search was specified.") }; let q = a.get("q").and_then(Value::as_str).map(str::to_string); if c.answered(&id, n, q) { say(200, &ok(())) } else { no(409, "late", "This search is no longer waiting for approval.") } }
        "file" => file(&c, a).await,
        "longer" => {
            if !c.writing().is_empty() || c.engines.talks.now() > 0 { return no(409, "busy", "An answer is still being generated. Stop it or wait for it to finish, then try again."); }
            let Some(ctx) = a.get("ctx").and_then(Value::as_u64) else { return no(400, "bad", "No context length was specified.") };
            let e = c.engines.clone();
            match tokio::task::spawn_blocking(move || papers::lengthen(&e.root, &e.card, ctx)).await {
                Ok(Ok(())) => { door.shelf.changed(); door.tell("/gw/inside/models", &json!({})).await; let _ = c.engines.want(Need::Chat, false, By::person("chat")).await; say(200, &ok(())) }
                Ok(Err(e)) => no(409, "longer", &e),
                Err(_) => no(500, "store", "The action failed. Try again."),
            }
        }
        "settings" => {
            // The private search is one for all of Northstar: on in Chat means that it is switched on there too.
            if a.get("web").is_some_and(|v| json::yes(Some(v))) { let _ = door.gateway("/gw/search", Some(&json!({ "enabled": true })), Duration::from_secs(5)).await; }
            let s = c.clone();
            let notes = a.contains_key("memory");
            match tokio::task::spawn_blocking(move || s.set(&a)).await { Ok(Ok(Ok(()))) => { if notes { c.notes_changed(); } settings(door, &c).await } Ok(Ok(Err(e))) => no(400, "bad", &e), Ok(Err(e)) => trouble(&e), Err(_) => no(500, "store", "The action failed. Try again.") }
        }
        _ => files::problem(404, "not found"),
    }
}
/// It came from somewhere else: whatever it calls itself, it is what its ending says, and it never runs as a page of Northstar. What a browser
/// can show by itself shows, the rest is saved.
fn dressed(f: &str, h: &mut header::HeaderMap) {
    let (kind, shows) = match f.rsplit_once('.').map_or("", |e| e.1) { "png" => ("image/png", true), "jpg" => ("image/jpeg", true), "webp" => ("image/webp", true), "gif" => ("image/gif", true), "wav" => ("audio/wav", true), "txt" => ("text/plain; charset=utf-8", true), "pdf" => ("application/pdf", true), _ => ("application/octet-stream", false) };
    h.insert(header::CONTENT_TYPE, header::HeaderValue::from_static(kind));
    h.insert(header::X_CONTENT_TYPE_OPTIONS, header::HeaderValue::from_static("nosniff"));
    if !shows { h.insert(header::CONTENT_DISPOSITION, header::HeaderValue::from_static("attachment")); }
    // Not for a PDF: in a sandbox a browser's own viewer shows nothing. That viewer runs apart from this page in any case.
    if kind != "application/pdf" { h.insert(header::CONTENT_SECURITY_POLICY, header::HeaderValue::from_static("default-src 'none'; sandbox")); }
}
/// Is a model for Chat on its way?
pub async fn coming(door: &Door) -> bool {
    let Some(f) = &door.fetch else { return false };
    f.list().await.is_ok_and(|l| l.get("list").and_then(Value::as_array).is_some_and(|l| l.iter().any(|d| json::text(d.get("feature")) == "chat" && !["done", "stopped", "failed"].contains(&json::text(d.get("state"))))))
}
/// Another version took the place of message `n`: what was still being answered there is stopped, or the new answer would wait behind one that nobody sees.
async fn replaced(c: &Arc<Chats>, id: &str, n: i64, s: &Said) {
    if s.again { return; }
    let (i, but) = (id.to_string(), s.answer);
    match c.of(id, move |d| d.due_below(&i, n, but)).await { Ok(l) => for n in l { if let Err(e) = c.stop(id, Some(n)).await { log::line(&format!("an answer that was replaced: {e}")); } }, Err(e) => log::line(&format!("an answer that was replaced: {e}")) }
}
/// Something was said in it: the pages hear of it, and whoever writes the answers begins.
fn moved(c: &Arc<Chats>, id: &str) { c.room(id).changed(); c.told(); c.work(id); }
fn packed(req: &Request<Body>, v: &Value) -> Response<Body> {
    let t = json::write(v);
    if !files::takes_gzip(req.headers()) || !files::worth_gzip(t.len()) { return say(200, v); }
    files::answer(StatusCode::OK, &[(header::CONTENT_TYPE, "application/json; charset=utf-8"), (header::CACHE_CONTROL, "no-store"), (header::X_CONTENT_TYPE_OPTIONS, "nosniff"), (header::CONTENT_ENCODING, "gzip"), (header::VARY, "Accept-Encoding")], files::gzip(t.as_bytes(), false))
}

/// Undo, Keep and No on a note that an answer wanted to save.
async fn note(c: &Chats, id: &str, n: i64, i: usize, what: String) -> Told<()> {
    let gone = || Ok(Err(No(404, "gone", "This note no longer exists.")));
    let chat = id.to_string();
    let changed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let did = changed.clone();
    let r = c.of(id, move |d| {
        let Some(r) = d.message(&chat, n)? else { return gone() };
        let Some(x) = r.body.get("notes").and_then(Value::as_array).and_then(|l| l.get(i)).cloned() else { return gone() };
        let (state, kept) = (json::text(x.get("state")).to_string(), x.get("id").filter(|v| v.is_string()).cloned());
        let (to, new) = match (what.as_str(), state.as_str()) {
            ("undo", "saved" | "kept") => { if let Some(k) = &kept { let _ = d.change_memory("delete", &json!({ "ids": [k] }), false)?; did.store(true, Relaxed); } ("undone", kept) }
            ("keep", "asks" | "undone") => match d.change_memory("add", &json!({ "text": x.get("text"), "topic": x.get("topic"), "from": "you" }), false)? { Ok(v) => { did.store(true, Relaxed); ("kept", v.pointer("/item/id").cloned()) } Err(e) => return Ok(Err(No(e.0, "note", e.1))) },
            ("no", "asks") => ("undone", None),
            _ => return Ok(Ok(())), // pressed twice, or on another device a moment ago
        };
        d.change_message(&chat, n, |b| {
            if let Some(o) = b.get_mut("notes").and_then(Value::as_array_mut).and_then(|l| l.get_mut(i)).and_then(Value::as_object_mut) { o.insert("state".into(), to.into()); if let Some(k) = new { o.insert("id".into(), k); } }
            Ok(())
        })
    }).await;
    if changed.load(Relaxed) { c.notes_changed(); }
    r
}
async fn file(c: &Arc<Chats>, a: Map<String, Value>) -> Response<Body> {
    let d = match c.begun_in(json::text(a.get("chat"))) { Ok(Some(d)) => d, Ok(None) => return ended(), Err(e) => return trouble(&e) };
    let r = on(d, move |d| { let r = d.keep_file(&a)?; Ok(match r { Ok((id, f)) => { let t = d.text_of(json::text(f.get("text")))?.unwrap_or_default(); Ok((id, f, t)) } Err(e) => Err(e) }) }).await;
    let (id, f, t) = match r { Ok(Ok(x)) => x, Ok(Err(No(code, word, why))) => return no(code, word, why), Err(e) => return trouble(&e) };
    let at = answers::model_now(&c.engines).filter(|_| c.engines.now().loaded == Some(Need::Chat));
    let e = c.engines.clone();
    let (ctx, more) = tokio::task::spawn_blocking(move || (spec::model(&e.root, &e.card, "chat").map_or(0, |m| m.ctx.max(0) as usize), papers::longer(&e.root, &e.card))).await.unwrap_or_default();
    let ctx = match &at { Some(at) => match ask::props(at).await.ctx { 0 => ctx, n => n }, None => ctx };
    let tokens = if t.is_empty() { 0 } else { match &at { Some(at) if ask::about(&t) * 3 > ctx => ask::tokens(at, &t).await, _ => ask::about(&t) } };
    // The answer, the question and what was said before need room too.
    let room = if ctx == 0 { usize::MAX >> 12 } else { ctx * 7 / 10 };
    say(200, &papers::told(&id, &f, tokens, room, &more))
}
async fn settings(door: &Arc<Door>, c: &Arc<Chats>) -> Response<Body> {
    let me = c.clone();
    let e = c.engines.clone();
    let (s, m, voice, draft) = match tokio::task::spawn_blocking(move || -> Res<_> { Ok((me.settings()?, spec::model(&e.root, &e.card, "chat").ok(), spec::speech(&e.root).is_ok(), me.data.draft("")?)) }).await { Ok(Ok(x)) => x, Ok(Err(e)) => return trouble(&e), Err(_) => return no(500, "store", "The action failed. Try again.") };
    let at = answers::model_now(&c.engines).filter(|_| c.engines.now().loaded == Some(Need::Chat));
    let (p, web) = tokio::join!(async { match &at { Some(at) => ask::props(at).await, None => ask::Props::default() } }, tools::web(door));
    let sees = p.sees.or_else(|| m.as_ref().map(|m| m.mmproj.is_some()));
    let ctx = if p.ctx > 0 { p.ctx as i64 } else { m.as_ref().map_or(0, |m| m.ctx) };
    let mut v = json!({ "open": s.open, "memory": s.memory, "web": s.web, "net": c.data.offline.load(std::sync::atomic::Ordering::Relaxed), "web_ready": web.is_some(), "online": web.is_some(), "web_show": s.web_show.unwrap_or_else(|| web.as_ref().is_none_or(|w| w.shows)), "think": s.think, "persona": s.persona, "creativity": s.creativity, "longest": s.longest, "frames": s.frames, "sound_secs": s.sound_secs, "aloud": s.aloud, "model": { "name": m.map_or(String::new(), |m| m.name), "vision": sees, "audio": p.hears, "ctx": ctx }, "voice": voice });
    if let (Some(o), Some(d)) = (v.as_object_mut(), draft) { o.insert("draft".into(), d); }
    say(200, &v)
}
/// The branch that shows, as a text that any program can read.
async fn export(c: &Chats, id: String) -> Response<Body> {
    // A private chat leaves nothing behind, so none of it is saved as a file either.
    let w = match c.store(move |d| d.window(&id, None, usize::MAX)).await { Ok(Some(w)) => w, Ok(None) => return no(404, "gone", "This chat no longer exists."), Err(e) => return trouble(&e) };
    let title = json::text(w.get("title")).to_string();
    let mut t = format!("# {title}\n");
    for m in w.get("messages").and_then(Value::as_array).into_iter().flatten() {
        t.push_str(if m.get("role").is_some_and(|r| r == "user") { "\n## You\n\n" } else { "\n## Northstar\n\n" });
        for f in m.get("files").and_then(Value::as_array).into_iter().flatten() { t.push_str(&format!("*File: {}*\n\n", json::text(f.get("name")))); }
        if let Some(l) = m.get("images").and_then(Value::as_array) { t.push_str(&format!("*{} picture{}*\n\n", l.len(), if l.len() == 1 { "" } else { "s" })); }
        t.push_str(json::text(m.get("text")));
        t.push('\n');
        if let Some(c) = m.get("cut") { t.push_str(&format!("\n*{}*\n", json::text(c.get("say")))); }
        if let Some(l) = m.get("sources").and_then(Value::as_array) { t.push_str("\nSources:\n"); for s in l { t.push_str(&format!("{}. {}: {}\n", s.get("i").and_then(Value::as_i64).unwrap_or(0), json::text(s.get("title")), json::text(s.get("url")))); } }
    }
    let name: String = title.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { ' ' }).take(80).collect();
    let plain: String = name.chars().filter(char::is_ascii).collect();
    let coded: String = name.trim().bytes().map(|b| if b.is_ascii_alphanumeric() { char::from(b).to_string() } else { format!("%{b:02X}") }).collect();
    let plain = if plain.trim().is_empty() { "chat" } else { plain.trim() };
    files::answer(StatusCode::OK, &[(header::CONTENT_TYPE, "text/markdown; charset=utf-8"), (header::CACHE_CONTROL, "no-store"), (header::CONTENT_DISPOSITION, &format!("attachment; filename=\"{plain}.md\"; filename*=UTF-8''{coded}.md"))], t)
}
