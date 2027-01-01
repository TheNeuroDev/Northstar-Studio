//! The one way out of this computer for everything about models, and for notifications to your phone: every connection goes through here,
//! so the rules stand in one place.
//! No address on this computer or the home network (a pasted link can't lead Northstar into its own services), no step from https to
//! http, the Hugging Face token to huggingface.co only, and a line in the log of connections.
use crate::{data::Data, log};
use axum::http::{HeaderMap, StatusCode, header};
use hyper_util::client::proxy::matcher::Matcher;
use reqwest::{Client, Response, Url, dns::{Addrs, Name, Resolve, Resolving}, redirect::Policy};
use serde_json::Value;
use std::{collections::HashMap, net::{IpAddr, SocketAddr}, path::PathBuf, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::SeqCst}}, time::{Duration, Instant}};

/// Why something could not be fetched. `code` is for the page (northstar/part-4/api.md), `say` for the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fail { pub code: &'static str, pub say: String, /// It can pass by itself: try again.
    pub again: bool, /// The site said how long to wait.
    pub wait: Option<Duration> }
impl Fail {
    pub fn new(code: &'static str, say: impl Into<String>) -> Fail { Fail { code, say: say.into(), again: false, wait: None } }
    pub fn passing(say: impl Into<String>) -> Fail { Fail { again: true, ..Fail::new("connection", say) } }
}
impl std::fmt::Display for Fail { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str(&self.say) } }
pub type Got<T> = Result<T, Fail>;

const HERE: &str = "That link leads to this computer itself, so it isn't followed.";
const HOME: &str = "That link leads to a computer on your own network. To allow that, set downloadAllowLan to true in config\\northstar.json.";
const HOPS: usize = 5;
const HF: &str = "huggingface.co";

/// None: anybody on the internet may be at this address. Else why it is refused.
fn refused(ip: IpAddr, home: bool) -> Option<&'static str> {
    match ip.to_canonical() {
        ip if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() => Some(HERE),
        IpAddr::V4(a) if a.is_link_local() || a.is_broadcast() || a.octets()[0] == 0 => Some(HERE),
        // 100.64/10: Tailscale, this computer's own tailnet address too.
        IpAddr::V4(a) if a.is_private() || (a.octets()[0] == 100 && a.octets()[1] & 0xc0 == 64) => (!home).then_some(HOME),
        IpAddr::V6(a) if a.is_unicast_link_local() => Some(HERE),
        IpAddr::V6(a) if a.is_unique_local() => (!home).then_some(HOME),
        _ => None,
    }
}
#[derive(Debug)]
struct No(&'static str);
impl std::fmt::Display for No { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str(self.0) } }
impl std::error::Error for No {}
/// Looks a name up and leaves out what is refused. The very addresses that were looked at are the ones that are connected to.
#[derive(Clone)]
struct Careful(Arc<AtomicBool>);
impl Resolve for Careful {
    fn resolve(&self, name: Name) -> Resolving {
        let home = self.0.load(SeqCst);
        Box::pin(async move {
            let all: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0)).await?.collect();
            let good: Vec<SocketAddr> = all.iter().filter(|a| refused(a.ip(), home).is_none()).copied().collect();
            match all.iter().find_map(|a| refused(a.ip(), home)) { Some(why) if good.is_empty() => Err(Box::new(No(why)) as Box<dyn std::error::Error + Send + Sync>), _ => Ok(Box::new(good.into_iter()) as Addrs) }
        })
    }
}

/// What Hugging Face says about a file before it sends you to where it lies.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct About { pub sha: Option<String>, pub bytes: Option<u64>, pub revision: Option<String> }
pub struct Opened { pub code: StatusCode, pub headers: HeaderMap, pub about: About, pub body: Response }
impl Opened {
    /// The size of the whole file, also when only a part of it is sent.
    pub fn whole(&self) -> Option<u64> {
        let h = |n: header::HeaderName| self.headers.get(n).and_then(|v| v.to_str().ok());
        if self.code == StatusCode::PARTIAL_CONTENT || self.code == StatusCode::RANGE_NOT_SATISFIABLE { return h(header::CONTENT_RANGE)?.rsplit('/').next()?.parse().ok(); }
        h(header::CONTENT_LENGTH)?.parse().ok()
    }
    pub fn text(&self, n: header::HeaderName) -> &str { self.headers.get(n).and_then(|v| v.to_str().ok()).unwrap_or_default() }
}

/// What a site said to something that was sent. `wait`: how long it wants to be left alone.
pub struct Sent { pub code: u16, pub wait: Option<Duration>, pub says: String }
pub struct Net {
    /// With its own look at every address, and the way out that the computer's settings name (a company's proxy), which looks names up itself.
    direct: Client,
    through: Client,
    proxies: Matcher,
    home: Arc<AtomicBool>,
    token: PathBuf,
    data: Arc<Data>,
    said: Mutex<HashMap<(String, String), Instant>>,
    /// The tests: every site is at this address, as http://127.0.0.1:1234/<host>/<path>.
    made_up: Option<String>,
}
impl Net {
    /// `made_up`: only a debug build takes it (main.rs), so a release can't be led astray by a setting.
    pub fn new(root: &std::path::Path, data: Arc<Data>, made_up: Option<String>) -> Result<Net, String> {
        #[allow(deprecated)] // only because it has no keys that a quantum computer can't break; the others need a C compiler
        let _ = rustls::crypto::ring::default_provider().install_default(); // Err: it is already
        let home = Arc::new(AtomicBool::new(false));
        let all = || Client::builder().redirect(Policy::none()).user_agent("Northstar-Studio/1.0").connect_timeout(Duration::from_secs(20)).pool_idle_timeout(Duration::from_secs(30)).tcp_nodelay(true);
        let e = |e: reqwest::Error| format!("the way to the internet: {}", chain(&e));
        Ok(Net { direct: all().no_proxy().dns_resolver(Careful(home.clone())).build().map_err(e)?, through: all().build().map_err(e)?, proxies: Matcher::from_system(), home, token: root.join("secrets").join("huggingface-token.txt"), data, said: Mutex::default(), made_up })
    }
    /// May a download come from the home network (northstar.json downloadAllowLan)?
    pub fn allow_home(&self, yes: bool) { self.home.store(yes, SeqCst); }
    pub fn has_token(&self) -> bool { self.token().is_some() }
    fn token(&self) -> Option<String> { std::fs::read_to_string(&self.token).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) }
    /// One line per place and reason in ten minutes: a list is read in many small asks.
    fn note(&self, host: &str, why: &str) {
        let Ok(mut s) = self.said.lock() else { return };
        s.retain(|_, t| t.elapsed() < Duration::from_secs(600));
        if s.insert((host.into(), why.into()), Instant::now()).is_some() { return; }
        drop(s);
        let (d, host, why) = (self.data.clone(), host.to_string(), why.to_string());
        tokio::task::spawn_blocking(move || if let Err(f) = d.add_connection(&host, &why) { log::line(&format!("the connections: {f}")); });
    }
    /// Where a connection may go, and which way: the rules at the top of this file, and the row in the log.
    async fn way(&self, at: &Url, why: &str) -> Got<(String, Url, &Client)> {
        let host = at.host_str().unwrap_or_default().to_ascii_lowercase();
        if at.scheme() != "https" { return Err(Fail::new("address", "Only https:// links are followed.")); }
        let home = self.home.load(SeqCst);
        let number = host.trim_start_matches('[').trim_end_matches(']').parse::<IpAddr>().ok();
        if let Some(no) = number.and_then(|ip| refused(ip, home)) { return Err(Fail::new("address", no)); }
        self.note(&host, why);
        if let Some(m) = &self.made_up { let to = Url::parse(&format!("{m}/{host}{}{}", at.path(), at.query().map(|q| format!("?{q}")).unwrap_or_default())).map_err(|e| Fail::new("address", e.to_string()))?; return Ok((host, to, &self.through)); }
        if at.as_str().parse::<axum::http::Uri>().is_ok_and(|u| self.proxies.intercept(&u).is_some()) {
            // The proxy connects, so the look at the address is only as good as what this computer can look up.
            if let Ok(l) = tokio::net::lookup_host((host.as_str(), 443)).await && let Some(no) = l.map(|a| refused(a.ip(), home)).find_map(|r| r) { return Err(Fail::new("address", no)); }
            return Ok((host, at.clone(), &self.through));
        }
        Ok((host, at.clone(), &self.direct))
    }
    /// Sends something there: a notification to your phone (manage\push.rs), nothing else. By the same rules as `open`, and no step to
    /// another address is followed. An answer that says no is an answer.
    pub async fn send(&self, url: &str, more: &[(&str, &str)], body: Vec<u8>, why: &str) -> Got<Sent> {
        let at = Url::parse(url).map_err(|_| Fail::new("address", "That is no address."))?;
        let (host, to, client) = self.way(&at, why).await?;
        let mut r = client.post(to).body(body);
        for (k, v) in more { r = r.header(*k, *v); }
        let r = tokio::time::timeout(Duration::from_secs(30), r.send()).await.map_err(|_| Fail::passing(format!("{host} doesn't answer.")))?.map_err(|e| went_wrong(&host, &e))?;
        let (code, wait) = (r.status().as_u16(), asked_to_wait(r.headers()));
        let says = if r.status().is_success() { String::new() } else { tokio::time::timeout(Duration::from_secs(5), r.text()).await.ok().and_then(Result::ok).unwrap_or_default().chars().filter(|c| !c.is_control()).take(200).collect() };
        Ok(Sent { code, wait, says })
    }
    /// Asks for an address and follows it to where the file lies. `from`: only from this byte on.
    pub async fn open(&self, url: &str, from: Option<(u64, Option<u64>)>, why: &str) -> Got<Opened> {
        let mut at = Url::parse(url).map_err(|_| Fail::new("address", "That is no address."))?;
        let mut about = About::default();
        for _ in 0..=HOPS {
            let (host, to, client) = self.way(&at, why).await?;
            let mut r = client.get(to);
            if let Some((a, b)) = from { r = r.header(header::RANGE, format!("bytes={a}-{}", b.map(|b| b.to_string()).unwrap_or_default())); }
            r = r.header(header::ACCEPT_ENCODING, "identity");
            if host == HF && let Some(t) = self.token() { r = r.bearer_auth(t); }
            let r = tokio::time::timeout(Duration::from_secs(90), r.send()).await.map_err(|_| Fail::passing(format!("{host} doesn't answer.")))?.map_err(|e| went_wrong(&host, &e))?;
            let (code, headers) = (r.status(), r.headers().clone());
            let h = |n: &str| headers.get(n).and_then(|v| v.to_str().ok()).map(|t| t.trim_start_matches("W/").trim_matches('"').to_string());
            if host == HF {
                about.sha = h("x-linked-etag").filter(|t| t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit())).map(|t| t.to_ascii_lowercase()).or(about.sha);
                about.bytes = h("x-linked-size").and_then(|t| t.parse().ok()).or(about.bytes);
                about.revision = h("x-repo-commit").or(about.revision);
            }
            if code.is_redirection() {
                let to = headers.get(header::LOCATION).and_then(|v| v.to_str().ok()).and_then(|l| at.join(l).ok()).ok_or_else(|| Fail::new("gone", format!("{host} sends you on, but not where to.")))?;
                if to.scheme() != "https" { return Err(Fail::new("address", format!("{host} sends you on to an address without encryption, so it isn't followed."))); }
                at = to;
                continue;
            }
            if let Some(f) = said_no(&host, code, &headers) { return Err(f); }
            return Ok(Opened { code, headers, about, body: r });
        }
        Err(Fail::new("address", "That link leads from one address to the next without an end."))
    }
    /// A small answer, whole. `most`: more than this is refused.
    pub async fn bytes(&self, url: &str, from: Option<(u64, Option<u64>)>, most: usize, why: &str) -> Got<Vec<u8>> {
        let mut o = self.open(url, from, why).await?;
        let mut all = Vec::new();
        loop {
            match tokio::time::timeout(Duration::from_secs(30), o.body.chunk()).await {
                Err(_) => return Err(Fail::passing("The connection stopped in the middle of an answer.")),
                Ok(Err(e)) => return Err(went_wrong("the site", &e)),
                Ok(Ok(None)) => return Ok(all),
                Ok(Ok(Some(b))) => { if all.len() + b.len() > most { return Err(Fail::new("wrong", "That answer is far bigger than it should be.")); } all.extend_from_slice(&b); }
            }
        }
    }
    pub async fn json(&self, url: &str, why: &str) -> Got<Value> { serde_json::from_slice(&self.bytes(url, None, 96 << 20, why).await?).map_err(|_| Fail::new("wrong", "The site sent something that can't be read.")) }
}

/// The innermost reason, where the useful words are.
pub fn chain(e: &dyn std::error::Error) -> String { let mut e = e; while let Some(s) = e.source() { e = s; } e.to_string() }
fn went_wrong(host: &str, e: &reqwest::Error) -> Fail {
    let mut s: Option<&(dyn std::error::Error + 'static)> = Some(e);
    while let Some(x) = s { if let Some(n) = x.downcast_ref::<No>() { return Fail::new("address", n.0); } s = x.source(); }
    let t = chain(e);
    log::line(&format!("{host}: {t}"));
    if t.to_ascii_lowercase().contains("certificate") { return Fail::new("connection", format!("The encrypted connection to {host} can't be trusted: {t}. A virus scanner or the computer's date can be the reason.")); }
    Fail::passing(if e.is_connect() { format!("{host} can't be reached. Is the computer online?") } else { "The connection dropped.".to_string() })
}
fn asked_to_wait(h: &HeaderMap) -> Option<Duration> { h.get(header::RETRY_AFTER).and_then(|v| v.to_str().ok()?.trim().parse().ok()).map(|s: u64| Duration::from_secs(s.min(900))) }
fn said_no(host: &str, code: StatusCode, h: &HeaderMap) -> Option<Fail> {
    Some(match code.as_u16() {
        200..=299 | 416 => return None,
        401 | 403 => Fail::new("login", format!("{host} says no. Some models ask you to accept their terms on their page first, and need your own key in secrets\\huggingface-token.txt.")),
        404 | 410 => Fail::new("gone", format!("{host} doesn't have this file any more.")),
        408 | 429 | 500..=599 => Fail { wait: asked_to_wait(h), ..Fail::passing(format!("{host} is too busy right now.")) },
        c => Fail::new("gone", format!("{host} doesn't send this file (HTTP {c}).")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_way_into_this_computer_or_the_home() {
        for (ip, home, no) in [
            ("127.0.0.1", true, true), ("127.8.8.8", true, true), ("::1", true, true), ("::ffff:127.0.0.1", true, true), ("0.0.0.0", true, true), ("::", true, true), ("169.254.169.254", true, true), ("fe80::1", true, true), ("255.255.255.255", true, true), ("224.0.0.1", true, true),
            ("192.168.1.2", false, true), ("10.0.0.1", false, true), ("172.16.0.1", false, true), ("::ffff:192.168.1.2", false, true),
            ("192.168.1.2", true, false), ("fd00::2", true, false),
            ("8.8.8.8", false, false), ("172.32.0.1", false, false), ("2606:4700::1", false, false),
        ] { assert_eq!(refused(ip.parse().unwrap_or(IpAddr::from([0, 0, 0, 0])), home).is_some(), no, "{ip}, home network allowed: {home}"); }
        // Tailscale's own addresses: 100.64 to 100.127. (Not written out: the check before a push looks for them.)
        for (second, home, no) in [(64, false, true), (127, false, true), (100, true, false), (128, false, false), (63, false, false)] { assert_eq!(refused(IpAddr::from([100, second, 1, 1]), home).is_some(), no, "{second}"); }
    }
}
