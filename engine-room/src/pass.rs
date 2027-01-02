//! Passing a request on to the old gateway, unchanged, and its answer back. The gateway answers from one loop, so this side
//! always takes its answers off its hands at once: a device that reads slowly waits here, alone.
use crate::{Door, access::Caller, files, log};
use axum::{body::{Body, Bytes}, http::{HeaderMap, HeaderName, HeaderValue, Method, Request, Response, StatusCode, Uri, header}};
use http_body_util::BodyExt;
use std::{pin::Pin, sync::Arc, task::{Context, Poll}};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc};

/// An answer of known size up to this is taken whole. Bigger ones and streams go through a buffer of AHEAD.
const WHOLE: u64 = 64 * 1024 * 1024;
const AHEAD: usize = 4 * 1024 * 1024;
/// Only for one connection, or set by this program alone: never passed on as they came.
const MINE: [&str; 9] = ["x-northstar-door", "x-northstar-caller", "x-northstar-login", "x-northstar-host", "connection", "keep-alive", "proxy-connection", "transfer-encoding", "upgrade"];

fn clean(h: &mut HeaderMap) {
    let named: Vec<HeaderName> = h.get_all(header::CONNECTION).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(',')).filter_map(|n| n.trim().parse().ok()).collect();
    for n in named { h.remove(n); }
    for n in MINE { h.remove(n); }
}
fn set(h: &mut HeaderMap, name: &'static str, v: &str) { if let Ok(v) = HeaderValue::from_str(v) { h.insert(name, v); } }

impl Door {
    pub async fn pass(self: &Arc<Self>, req: Request<Body>, who: &Caller) -> Response<Body> {
        let gzip = files::takes_gzip(req.headers());
        let (mut p, body) = req.into_parts();
        let head = p.method == Method::HEAD;
        // Another device's change, or one of the page's: the page's settings may be different now (page.rs).
        let changes = !matches!(p.method, Method::GET | Method::HEAD | Method::OPTIONS);
        let host = p.headers.get(header::HOST).cloned();
        clean(&mut p.headers);
        // Compressing is this side's work, off the gateway's one loop. A part of a file is never compressed.
        p.headers.remove(header::ACCEPT_ENCODING);
        p.headers.remove(header::EXPECT);
        // It knows its versions by the name it gave them, without the mark that `weaken` adds.
        if let Some(v) = p.headers.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()).filter(|v| v.contains("W/")).and_then(|v| HeaderValue::from_str(&v.replace("W/", "")).ok()) { p.headers.insert(header::IF_NONE_MATCH, v); }
        if let Some(h) = host { p.headers.insert("x-northstar-host", h); }
        set(&mut p.headers, "x-northstar-door", &self.key);
        set(&mut p.headers, "x-northstar-caller", who.word());
        if let Caller::Tailnet { login } = who { set(&mut p.headers, "x-northstar-login", login); }
        let Some(uri) = self.address(p.uri.path_and_query().map_or("/", |q| q.as_str())) else { return files::problem(400, "not an address") };
        if let Ok(v) = HeaderValue::from_str(&self.upstream) { p.headers.insert(header::HOST, v); }
        p.uri = uri;
        let (method, path) = (p.method.clone(), p.uri.path().to_string());
        let r = self.client.request(Request::from_parts(p, body)).await;
        if changes { self.page.changes.fetch_add(1, std::sync::atomic::Ordering::SeqCst); }
        match r {
            Ok(r) => take(r.map(Body::new), gzip, head).await,
            Err(e) => {
                if !e.is_connect() { log::line(&format!("{method} {path}: the gateway broke off: {e}")); }
                files::problem(503, "Northstar's engine room is starting. Try again in a moment.")
            }
        }
    }
    fn address(&self, path_and_query: &str) -> Option<Uri> { Uri::builder().scheme("http").authority(self.upstream.as_str()).path_and_query(path_and_query).build().ok() }
    /// A question of this program's own to the gateway. None unless it answers 200.
    pub async fn ask(&self, path: &str) -> Option<Bytes> {
        let r = Request::builder().uri(self.address(path)?).header(header::HOST, &self.upstream).header("x-northstar-door", &self.key).header("x-northstar-caller", "owner").header("x-northstar-host", "127.0.0.1").body(Body::empty()).ok()?;
        let r = self.client.request(r).await.ok()?;
        if r.status() != StatusCode::OK { return None; }
        Some(r.into_body().collect().await.ok()?.to_bytes())
    }
    /// The same with what it says when it isn't 200, for the private web search (gw\search.ps1). `ask`: None is a GET. None: no answer in time.
    pub async fn gateway(&self, path: &str, ask: Option<&serde_json::Value>, wait: std::time::Duration) -> Option<(u16, serde_json::Value)> {
        let r = Request::builder().method(if ask.is_some() { Method::POST } else { Method::GET }).uri(self.address(path)?).header(header::HOST, &self.upstream).header(header::CONTENT_TYPE, "application/json").header("x-northstar-door", &self.key).header("x-northstar-caller", "owner").header("x-northstar-host", "127.0.0.1").header(header::ORIGIN, "http://127.0.0.1").body(Body::from(ask.map(ToString::to_string).unwrap_or_default())).ok()?;
        let get = async { let r = self.client.request(r).await.ok()?; let code = r.status().as_u16(); let b = http_body_util::Limited::new(r.into_body(), 8 << 20).collect().await.ok()?.to_bytes(); Some((code, crate::data::json::read(&b).map(|v| v.0).unwrap_or_default())) };
        tokio::time::timeout(wait, get).await.ok().flatten()
    }
    /// Tells the gateway something (gw\engineroom.ps1). It may be starting again just now: then it is told a little later.
    pub async fn tell(&self, path: &str, what: &serde_json::Value) {
        for wait in [0, 3, 15, 60] {
            tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
            let Some(r) = self.address(path).and_then(|u| Request::builder().method(Method::POST).uri(u).header(header::HOST, &self.upstream).header(header::CONTENT_TYPE, "application/json").header("x-northstar-door", &self.key).header("x-northstar-caller", "owner").header("x-northstar-host", "127.0.0.1").header(header::ORIGIN, "http://127.0.0.1").body(Body::from(what.to_string())).ok()) else { return };
            if self.client.request(r).await.is_ok_and(|r| r.status().is_success()) { return; }
        }
        log::line(&format!("the gateway could not be told: {path}"));
    }
}

async fn take(r: Response<Body>, gzip: bool, head: bool) -> Response<Body> {
    let (mut p, body) = r.into_parts();
    clean(&mut p.headers);
    let len = p.headers.get(header::CONTENT_LENGTH).and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok());
    let kind = p.headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
    if head || len == Some(0) { return Response::from_parts(p, Body::empty()); }
    let text = files::compressible(&kind) && p.status != StatusCode::PARTIAL_CONTENT && !p.headers.contains_key(header::CONTENT_ENCODING);
    if len.is_some_and(|n| n <= WHOLE) && text {
        let (tx, rx) = tokio::sync::oneshot::channel();
        tokio::spawn(async move { let _ = tx.send(body.collect().await.map(|b| b.to_bytes())); }); // goes on when the device hangs up
        let Ok(Ok(b)) = rx.await else { return files::problem(502, "The answer broke off. Try again.") };
        p.headers.insert(header::VARY, HeaderValue::from_static("Accept-Encoding"));
        let b = if gzip && files::worth_gzip(b.len()) { p.headers.insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip")); weaken(&mut p.headers); if b.len() > 256 * 1024 { tokio::task::spawn_blocking(move || Bytes::from(files::gzip(&b, false))).await.unwrap_or_default() } else { Bytes::from(files::gzip(&b, false)) } } else { b };
        p.headers.insert(header::CONTENT_LENGTH, HeaderValue::from(b.len()));
        return Response::from_parts(p, Body::from(b));
    }
    Response::from_parts(p, Body::new(ahead(body)))
}
/// The compressed copy is the same version, but not the same bytes.
fn weaken(h: &mut HeaderMap) { if let Some(t) = h.get(header::ETAG).and_then(|t| t.to_str().ok()).filter(|t| !t.starts_with("W/")).and_then(|t| HeaderValue::from_str(&format!("W/{t}")).ok()) { h.insert(header::ETAG, t); } }

/// Reads on while the device is still busy with what it has, up to AHEAD bytes.
struct Ahead { rx: mpsc::UnboundedReceiver<Result<(hyper::body::Frame<Bytes>, OwnedSemaphorePermit), axum::Error>>, size: hyper::body::SizeHint }
fn ahead(mut body: Body) -> Ahead {
    let size = hyper::body::Body::size_hint(&body);
    let (tx, rx) = mpsc::unbounded_channel();
    let room = Arc::new(Semaphore::new(AHEAD));
    tokio::spawn(async move {
        loop {
            // The device hung up: stop, which tells the gateway (a chat answer's stream ends there).
            let f = tokio::select! { f = body.frame() => f, () = tx.closed() => return };
            let Some(f) = f else { return };
            match f {
                Ok(f) => {
                    let n = f.data_ref().map_or(1, |d| d.len().clamp(1, AHEAD)) as u32;
                    let permit = tokio::select! { p = room.clone().acquire_many_owned(n) => p, () = tx.closed() => return };
                    let Ok(permit) = permit else { return };
                    if tx.send(Ok((f, permit))).is_err() { return; }
                }
                Err(e) => { let _ = tx.send(Err(e)); return; }
            }
        }
    });
    Ahead { rx, size }
}
impl hyper::body::Body for Ahead {
    type Data = Bytes;
    type Error = axum::Error;
    fn poll_frame(mut self: Pin<&mut Self>, c: &mut Context<'_>) -> Poll<Option<Result<hyper::body::Frame<Bytes>, axum::Error>>> { self.rx.poll_recv(c).map(|f| f.map(|f| f.map(|(f, _room)| f))) }
    fn size_hint(&self) -> hyper::body::SizeHint { self.size }
}
