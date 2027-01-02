//! The addresses that the store answers: today's page's own (/gw/chats, /gw/memory, /gw/gallery, /gw/delete,
//! /gw/restore) and the new ones (/api/v1/data, /api/v1/settings, /api/v1/deleted).
//! Without a store none of them is ours, and the old gateway answers as before.
use super::{Data, Fault, Res, chats::Turn, json, memory::No};
use crate::{Door, access::Caller, files, log};
use axum::{body::{Body, Bytes}, http::{HeaderMap, HeaderValue, Method, Request, Response, StatusCode, header}};
use http_body_util::{BodyExt, Limited};
use serde_json::Value;
use std::sync::Arc;

enum Say { Json(String), No(u16, String) }
fn ok(v: &Value) -> Res<Say> { Ok(Say::Json(json::write(v))) }
fn no(code: u16, why: &str) -> Res<Say> { Ok(Say::No(code, why.into())) }

/// The store, when this address is one that it answers.
pub fn mine(door: &Door, path: &str) -> Option<Arc<Data>> {
    let path = path.to_ascii_lowercase(); // the old gateway doesn't tell /GW/chats from /gw/chats, and must not answer here behind the store's back
    let under = |p: &str| path.strip_prefix(p).is_some_and(|r| r.is_empty() || r.starts_with('/'));
    door.data.clone().filter(|_| ["/gw/chats", "/gw/memory", "/gw/gallery", "/gw/delete", "/gw/restore", "/api/v1/data", "/api/v1/settings", "/api/v1/deleted"].iter().any(|p| under(p)))
}
pub async fn serve(door: &Arc<Door>, data: Arc<Data>, who: &Caller, req: Request<Body>) -> Response<Body> {
    let path = req.uri().path().to_string();
    let agent = *who == Caller::Agent;
    let turn = req.extensions().get::<Turn>().copied().unwrap_or_else(Turn::next);
    let (p, body) = req.into_parts();
    let program = !p.headers.contains_key(header::ORIGIN); // the agent's tools send none, and the page always does
    let most = door.settings.body_most();
    let post = p.method == Method::POST;
    let body = if post { match Limited::new(body, most).collect().await { Ok(b) => b.to_bytes(), Err(_) => return files::problem(413, "That request is too big.") } } else { Bytes::new() };
    let gzip = files::takes_gzip(&p.headers);
    let what = format!("{} {path}", p.method);
    let low = path.to_ascii_lowercase();
    let notes = post && (low.starts_with("/gw/memory/") || low == "/api/v1/deleted/restore") && data.places.studio == data.places.pictures; // not in a test copy
    // Today's page on another device: the new Chat's pages hear of it.
    let chats = door.chats.clone().filter(|c| post && (matches!(low.as_str(), "/gw/chats/save" | "/gw/chats/delete" | "/api/v1/deleted/restore")) && c.on());
    let done = tokio::task::spawn_blocking(move || {
        let say = answer(&data, &path, post, &body, turn, agent, program).unwrap_or_else(|e| { log::line(&format!("{what}: {e}")); trouble(&e) });
        match say {
            Say::No(code, why) => files::problem(code, &why),
            Say::Json(t) => {
                let mut h = HeaderMap::new();
                for (k, v) in [(header::CONTENT_TYPE, "application/json; charset=utf-8"), (header::CACHE_CONTROL, "no-store"), (header::X_CONTENT_TYPE_OPTIONS, "nosniff"), (header::VARY, "Accept-Encoding")] { h.insert(k, HeaderValue::from_static(v)); }
                let b = if gzip && files::worth_gzip(t.len()) { h.insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip")); files::gzip(t.as_bytes(), false) } else { t.into_bytes() };
                let mut r = Response::new(Body::from(b));
                *r.headers_mut() = h;
                *r.status_mut() = StatusCode::OK;
                r
            }
        }
    }).await;
    let r = done.unwrap_or_else(|_| files::problem(500, "Northstar could not do that. Try again."));
    if let Some(c) = chats && r.status() == StatusCode::OK { c.changed_elsewhere(); }
    if notes && r.status() == StatusCode::OK { crate::gateway::rules_again(door); }
    r
}
/// The plain sentence for the person. The details are in the log.
fn trouble(e: &Fault) -> Say {
    if super::disk_is_full(e) { Say::No(507, "Your computer's disk is full, so this could not be saved. What was saved before is safe.".into()) } else { Say::No(500, "Northstar could not save or read this. What was saved before is safe. The log (front-door.log) says more.".into()) }
}

fn answer(d: &Data, asked: &str, post: bool, body: &[u8], turn: Turn, agent: bool, program: bool) -> Res<Say> {
    let low = asked.to_ascii_lowercase();
    let path = low.as_str();
    let ask = || if body.is_empty() { Some(Value::Object(Default::default())) } else { json::read(body).map(|v| v.0) };
    let ids = |a: &Value| -> Vec<String> { let mut l: Vec<String> = Vec::new(); for i in a.get("ids").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) { if !l.iter().any(|x| x == i) { l.push(i.into()); } } l };
    match (post, path) {
        (false, "/gw/gallery") => {
            d.take_new()?;
            let l = d.gallery()?;
            return Ok(Say::Json(format!("{{\"items\":[{}],\"count\":{}}}", l.join(","), l.len())));
        }
        (true, "/gw/delete") => {
            let Some(a) = ask() else { return no(400, "that is no list") };
            d.take_new()?;
            let (gone, stay) = d.delete_items(&ids(&a))?;
            return ok(&serde_json::json!({ "removed": gone.len(), "ids": gone, "failed": stay }));
        }
        (true, "/gw/restore" | "/api/v1/deleted/restore") => {
            let Some(a) = ask() else { return no(400, "that is no list") };
            let back = d.restore(if path == "/gw/restore" { "gallery" } else { json::text(a.get("kind")) }, &ids(&a))?;
            return ok(&serde_json::json!({ "restored": back.len(), "ids": back }));
        }
        (false, "/api/v1/deleted") => return ok(&serde_json::json!({ "items": d.deleted()? })),
        (false, "/gw/chats") => return Ok(Say::Json(d.chat_list()?)),
        (true, "/gw/chats/save") => return if d.save_chat_at(body, turn)? { ok(&serde_json::json!({ "ok": true })) } else { no(400, "bad chat") },
        (true, "/gw/chats/delete") => {
            let Some(a) = ask() else { return no(400, "that is no list of chats") };
            d.delete_chats_at(&ids(&a), turn)?;
            return ok(&serde_json::json!({ "ok": true }));
        }
        (false, "/gw/memory") => return ok(&d.memory()?),
        (false, "/api/v1/data") => return ok(&d.counts()?),
        (false, "/api/v1/settings") => { d.read_settings(false)?; return ok(&serde_json::json!({ "settings": d.settings()? })); }
        _ => {}
    }
    if let (false, Some(id)) = (post, asked.get("/gw/chats/".len()..).filter(|i| path.starts_with("/gw/chats/") && super::chats::good_id(i))) {
        return match d.chat(id, false)? {
            Some((v, missing)) => { if !missing.is_empty() { d.notice(format!("chat {id}: {} of its pictures are missing in the store's folder", missing.len())); } ok(&v) }
            None => no(404, "not found"),
        };
    }
    if let (true, Some(what)) = (post, path.strip_prefix("/gw/memory/")) {
        // A program may only add a note, and only while the models may save by themselves.
        if (agent || program) && !d.saves_by_itself()? { return no(403, if agent { "Not allowed from the Code agent." } else { "cross-origin request refused" }); }
        let Some(a) = ask().filter(Value::is_object) else { return no(400, "that is no note") };
        return match d.change_memory(what, &a, agent)? { Ok(v) => ok(&v), Err(No(code, why)) => no(code, why) };
    }
    no(404, "not found")
}
