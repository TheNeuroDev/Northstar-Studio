//! The addresses of the model finders (find.rs), with those that the page of before uses. What they find is fetched by src\fetch.
use super::{find::{Finder, language::{About, Suits}}, fit::{self, Room}};
use crate::{Door, data::{downloads::State, json}, engines::{card::Card, routes::say}, fetch::{Fetch, net::Net}, files, log, platform};
use axum::{body::Body, http::{Method, Request, Response}};
use http_body_util::{BodyExt, Limited};
use serde_json::{Value, json};
use std::{path::Path, sync::Arc, time::Duration};

pub fn finder(root: &Path, net: Arc<Net>, card: &Card) -> Finder {
    let (card, ram) = (card.clone(), platform::ram().map_or(0, |r| r.1));
    let room = Room { card: card.memory, ram };
    Finder::new(root, net, room).rooms(move |f| Room::of(&card, ram, f)).free(|p| platform::space(p).map(|s| s.1)).language(suits)
}
/// The label of a chat model from what a list says of it, with the lengths that it can have here.
pub(super) fn suits(room: Room, m: &About) -> Suits {
    if m.bytes == 0 { return super::find::language::coarse(room, m); }
    let h = fit::guess(m.bytes, m.params_b, m.active, m.ctx);
    let l = fit::contexts(room, &h, 0);
    let Some(best) = l.iter().find(|c| c.best).or(l.first()) else { return super::find::language::coarse(room, m) };
    Suits { runs: best.fits.runs, why: format!("{} Estimated from name and size.", best.fits.why), contexts: l.iter().map(fit::Context::write).collect() }
}

pub fn mine(door: &Door, path: &str) -> Option<(Arc<Finder>, Arc<Fetch>)> {
    let p = path.to_ascii_lowercase();
    door.finder.clone().zip(door.fetch.clone()).filter(|_| matches!(p.as_str(), "/gw/picker" | "/gw/picker/install" | "/gw/picker/install-audio" | "/gw/models/fit" | "/gw/models/hf" | "/gw/models/fit/install" | "/gw/models/fit/catalog" | "/gw/models/fit/weekly" | "/gw/models/fit/here" | "/api/v1/models/open"))
}
pub async fn serve(f: Arc<Finder>, get: Arc<Fetch>, req: Request<Body>) -> Response<Body> {
    let low = req.uri().path().to_ascii_lowercase();
    let looks = matches!(low.as_str(), "/gw/picker" | "/gw/models/fit" | "/gw/models/fit/here" | "/gw/models/fit/weekly" | "/gw/models/hf");
    // The two switches can be set and the sizes are worked out here; everything else asks the internet, or leads there.
    if get.offline() && !matches!(low.as_str(), "/gw/models/fit/here" | "/gw/models/fit/weekly" | "/api/v1/models/open") { return crate::fetch::routes::offline(); }
    match *req.method() {
        Method::GET if looks => {
            let q = req.uri().query().unwrap_or_default().to_string();
            // On its own: a page that is closed doesn't break off a search that the next one can use.
            let r = tokio::spawn(async move { f.answer(&low, &q).await }).await;
            return match r { Ok((c, v)) => say(c, &v), Err(e) => { log::line(&format!("the model finder: {e}")); files::problem(500, "The search was interrupted. Retry.") } };
        }
        Method::POST if !looks || low == "/gw/models/fit/weekly" => {}
        _ => return files::problem(405, "method"),
    }
    let Ok(b) = Limited::new(req.into_body(), 1 << 16).collect().await else { return files::problem(413, "Request too large.") };
    let b = b.to_bytes();
    let Some(a) = (if b.is_empty() { Some(json!({})) } else { json::read(&b).map(|v| v.0) }).filter(Value::is_object) else { return files::problem(400, "Invalid request.") };
    let flag = |k: &str| a.get(k).and_then(Value::as_bool);
    let done = |r: Result<(), String>, v: Value| match r { Ok(()) => say(200, &v), Err(e) => files::problem(500, &e) };
    match low.as_str() {
        "/api/v1/models/open" => match flag("open") { Some(y) => done(f.remember(y), json!({ "ok": true })), None => files::problem(400, "open must be true or false.") },
        "/gw/models/fit/weekly" => match flag("on") { Some(y) => done(f.weekly(y), json!({ "ok": true, "weekly": y })), None => files::problem(400, "on must be true or false.") },
        "/gw/models/fit/catalog" => match f.get_list().await { Ok(n) => say(200, &json!({ "ok": true, "models": n })), Err((c, e)) => files::problem(c, &e) },
        "/gw/models/fit/install" => match pick(&f, &get, "tool|llmfit", &a).await {
            // The page of before waits for the end of it. The download is on the list meanwhile.
            Ok((id, name)) => match ended(&get, &id).await { Some((State::Done, _)) => say(200, &json!({ "ok": true, "id": id, "version": name.trim_start_matches("llmfit ") })), Some((_, why)) => files::problem(502, if why.is_empty() { "The download was cancelled." } else { &why }), None => say(202, &json!({ "ok": true, "id": id, "version": name.trim_start_matches("llmfit ") })) },
            Err((c, e)) => files::problem(c, &e),
        },
        _ => match pick(&f, &get, json::text(a.get("id")), &a).await { Ok((id, name)) => say(202, &json!({ "id": id, "group": id, "tasks": [id], "label": name })), Err((c, e)) => files::problem(c, &e) },
    }
}
/// Starts the download of a pick. Its number on the list, and its name.
pub async fn pick(f: &Finder, get: &Arc<Fetch>, id: &str, a: &Value) -> Result<(String, String), (u16, String)> {
    let o = f.order(id, a).await?;
    let name = o.name.clone();
    Ok((get.add(o, None).await?, name))
}
async fn ended(get: &Fetch, id: &str) -> Option<(State, String)> {
    for _ in 0..1500 { match get.stands(id).await { Some((s, why)) if !s.open() => return Some((s, why)), None => return None, _ => tokio::time::sleep(Duration::from_millis(400)).await } }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::fit::Runs;
    const GB: u64 = 1 << 30;
    #[test]
    fn what_a_chat_model_is_called_here() {
        let of = |card: u64, ram: u64, bytes: f64, params_b: f64, active: f64| suits(Room { card: card * GB, ram: ram * GB }, &About { bytes: (bytes * GB as f64) as u64, params_b, active, ctx: 262_144 });
        // The laptop: a 35B mixture was called "Fast" there.
        for ram in [16, 24, 32] { assert_ne!(of(6, ram, 20.0, 35.0, 3.0).runs, Runs::Well, "{ram} GB"); }
        let small = of(6, 16, 2.5, 4.0, 0.0);
        assert!(small.runs == Runs::Well && small.contexts.iter().filter(|c| c.get("best").is_some()).count() == 1, "{:?}", small.contexts);
        assert_eq!(of(24, 64, 5.0, 8.0, 0.0).contexts.len(), 3);
        assert_eq!(of(6, 16, 40.0, 70.0, 0.0).runs, Runs::No);
        // A computer without a card still gets its small models.
        assert_ne!(of(0, 16, 1.1, 1.7, 0.0).runs, Runs::No);
    }
}
