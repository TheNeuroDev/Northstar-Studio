//! Reads the two sites that have models: Hugging Face, and ModelScope with the same repo names. Many small asks side by side, never more
//! than SIDE at once, and one end time for all of them: after it every ask fails at once, so a search ends with what has come in by then.
use crate::{data::json, fetch::net::{Fail, Got}};
use serde_json::Value;
use std::{collections::HashMap, future::{Future, poll_fn}, pin::Pin, sync::{Arc, Mutex}, task::Poll, time::Duration};
use tokio::{sync::{OnceCell, Semaphore}, time::Instant};

const SIDE: usize = 6;
pub type Later<T> = Pin<Box<dyn Future<Output = T> + Send>>;
/// One ask to the outside: an address in, JSON out. In the program that is `Net::json`, in the tests a made-up site.
pub type Get = Arc<dyn Fn(String) -> Later<Got<Value>> + Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place { HuggingFace, ModelScope, /// A file that its maker put on a GitHub release: written down in the rules, never searched for.
    GitHub }
impl Place {
    pub fn word(self) -> &'static str { match self { Place::HuggingFace => "huggingface", Place::ModelScope => "modelscope", Place::GitHub => "github" } }
    pub fn page(self, repo: &str) -> String { match self { Place::HuggingFace => format!("https://huggingface.co/{repo}"), Place::ModelScope => format!("https://modelscope.cn/models/{repo}"), Place::GitHub => format!("https://github.com/{repo}") } }
    /// Where a file lies, at the very version that was read. ModelScope has no such address: there the checksum says that it is the same file.
    pub fn file(self, repo: &str, rev: &str, path: &str) -> String {
        match self { Place::HuggingFace => format!("https://huggingface.co/{}/resolve/{}/{}", esc(repo), if rev.is_empty() { "main".into() } else { esc(rev) }, esc(path)), Place::ModelScope => format!("https://modelscope.cn/models/{}/resolve/master/{}", esc(repo), esc(path)),
            Place::GitHub => format!("https://github.com/{}/releases/download/{}/{}", esc(repo), esc(rev), esc(path)) }
    }
}
/// %20 and its like for everything that isn't plain; "/" stays.
pub fn esc(s: &str) -> String { let mut o = String::with_capacity(s.len()); for b in s.bytes() { if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) { o.push(b as char); } else { o.push_str(&format!("%{b:02X}")); } } o }
fn esc_all(s: &str) -> String { esc(s).replace('/', "%2F") }

/// A file of a repo. `sha` is empty when the site doesn't say it (a repo behind a login shows stars).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File { pub path: String, pub bytes: u64, pub sha: String }
impl File { pub fn name(&self) -> &str { self.path.rsplit('/').next().unwrap_or_default() } }
#[derive(Clone, Debug, Default)]
pub struct Repo {
    /// As the site calls it now: a maker that changed its name answers with the new one.
    pub id: String, pub rev: String, pub files: Vec<File>, pub tags: Vec<String>, pub license: String, pub gated: bool, pub downloads: u64,
    /// As the site writes it; milliseconds at ModelScope.
    pub updated: Value, /// Days since 1970.
    pub made: Option<i64>, /// What it was made from may not be used in paid work, whatever its own page says.
    pub tied: bool,
}
fn count(v: Option<&Value>) -> u64 { json::number(v).filter(|n| *n >= 0.0).map_or(0, |n| n as u64) }
pub fn sha(v: Option<&Value>) -> String { let t = json::text(v).to_ascii_lowercase(); if t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit()) { t } else { String::new() } }
/// "2026-12-10T..." in days since 1970.
pub fn day(t: &str) -> Option<i64> {
    let n = |a: usize, b: usize| t.get(a..b)?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) { return None; }
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    Some(y * 365 + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + (m * 153 + 2) / 5 + d - 1 - 719_468)
}
/// The names of a repo come from outside: one that leads out of its folder is no file.
pub fn plain(path: &str) -> bool { !path.is_empty() && path.len() <= 300 && !path.contains(['\\', ':']) && !path.chars().any(char::is_control) && path.split('/').all(|p| !p.is_empty() && p != "." && p != "..") }
pub fn is_repo(r: &str) -> bool { let ok = |p: &str| (1..=96).contains(&p.len()) && !p.contains("..") && p != "." && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)); r.split_once('/').is_some_and(|(a, b)| ok(a) && ok(b)) }

/// Hugging Face: "other", with its name beside it.
fn license(i: &Value) -> String {
    let card = |k: &str| i.pointer(&format!("/cardData/{k}")).map(|v| v.as_str().or_else(|| v.get(0)?.as_str()).unwrap_or_default().to_string()).filter(|t| !t.is_empty());
    let l = card("license").or_else(|| i.get("tags")?.as_array()?.iter().filter_map(Value::as_str).find_map(|t| t.strip_prefix("license:")).map(str::to_string)).unwrap_or_default();
    if l == "other" { card("license_name").unwrap_or(l) } else { l }
}
type Read = Arc<OnceCell<Got<Arc<Repo>>>>;
pub struct Site {
    pub place: Place,
    get: Get,
    until: Instant,
    gate: Semaphore,
    repos: Mutex<HashMap<String, Read>>,
    licenses: Mutex<HashMap<String, Arc<OnceCell<String>>>>,
    /// The last ask that failed by itself (no connection, too busy, too late), not because something isn't there.
    trouble: Mutex<Option<Fail>>,
}
impl Site {
    pub fn new(place: Place, get: Get, until: Instant) -> Site { Site { place, get, until, gate: Semaphore::new(SIDE), repos: Mutex::default(), licenses: Mutex::default(), trouble: Mutex::default() } }
    pub fn trouble(&self) -> Option<Fail> { self.trouble.lock().ok().and_then(|t| t.clone()) }
    async fn ask(&self, url: String) -> Got<Value> {
        // One that hangs may not keep the others waiting until the end: a fifth of the time that the search has left.
        let once = async {
            let _one = self.gate.acquire().await;
            let most = self.until.saturating_duration_since(Instant::now()) / 5;
            let get = |url| async move { tokio::time::timeout(most, (self.get)(url)).await.unwrap_or_else(|_| Err(Fail { wait: Some(Duration::MAX), ..Fail::passing("The site took too long to answer.") })) };
            match get(url.clone()).await {
                Err(f) if f.again && f.wait != Some(Duration::MAX) => { tokio::time::sleep(f.wait.unwrap_or(Duration::from_millis(500)).min(Duration::from_secs(5))).await; get(url).await }
                r => r,
            }
        };
        let r = tokio::time::timeout_at(self.until, once).await.unwrap_or_else(|_| Err(Fail::passing("The search took too long.")));
        if let Err(f) = &r && f.again && let Ok(mut t) = self.trouble.lock() { *t = Some(f.clone()); }
        r
    }
    /// Can this site be reached at all, and does it answer?
    pub async fn try_it(&self, repo: &str) -> Got<()> { self.about(repo).await.map(|_| ()) }
    async fn about(&self, repo: &str) -> Got<Value> { self.ask(match self.place { Place::HuggingFace => format!("https://huggingface.co/api/models/{}", esc(repo)), _ => format!("https://modelscope.cn/api/v1/models/{}", esc(repo)) }).await }
    /// The license that a model's own page states; empty when it names none or can't be read. Asked for once in a search.
    pub async fn license(&self, repo: &str) -> String {
        if !is_repo(repo) { return String::new(); }
        let cell = match self.licenses.lock() { Ok(mut m) => m.entry(repo.to_string()).or_default().clone(), Err(_) => Arc::default() };
        cell.get_or_init(|| async { self.about(repo).await.map(|i| if self.place == Place::ModelScope { json::text(i.pointer("/Data/License")).into() } else { license(&i) }).ok().filter(|l| l != "other").unwrap_or_default() }).await.clone()
    }
    /// What a repo is and what is in it. Asked for once in a search, however many families share it.
    pub async fn repo(&self, repo: &str) -> Got<Arc<Repo>> {
        let cell = match self.repos.lock() { Ok(mut m) => m.entry(repo.to_string()).or_default().clone(), Err(_) => Arc::default() };
        cell.get_or_init(|| async { self.read(repo).await.map(Arc::new) }).await.clone()
    }
    async fn read(&self, repo: &str) -> Got<Repo> {
        if !is_repo(repo) { return Err(Fail::new("gone", "That is no name of a model page.")); }
        let i = self.about(repo).await?;
        if self.place == Place::ModelScope {
            let d = i.get("Data").cloned().unwrap_or_default();
            let t = self.ask(format!("https://modelscope.cn/api/v1/models/{}/repo/files?Revision=master&Recursive=true", esc(repo))).await?;
            let files = t.pointer("/Data/Files").and_then(Value::as_array).into_iter().flatten().filter(|f| json::text(f.get("Type")) != "tree").map(|f| File { path: json::text(f.get("Path")).into(), bytes: count(f.get("Size")), sha: sha(f.get("Sha256")) }).filter(|f| plain(&f.path)).collect();
            let when = |k: &str| count(d.get(k)); // seconds since 1970
            return Ok(Repo { id: repo.into(), rev: "master".into(), files, license: json::text(d.get("License")).into(), downloads: count(d.get("Downloads")), updated: if when("LastUpdatedTime") > 0 { (when("LastUpdatedTime") * 1000).into() } else { "".into() }, made: Some(when("CreatedTime")).filter(|n| *n > 0).map(|n| (n / 86400) as i64), ..Repo::default() });
        }
        let id = Some(json::text(i.get("id"))).filter(|n| is_repo(n)).unwrap_or(repo).to_string();
        let rev = json::text(i.get("sha")).to_string();
        let t = self.ask(format!("https://huggingface.co/api/models/{}/tree/{}?recursive=true", esc(&id), if rev.is_empty() { "main".into() } else { esc_all(&rev) })).await?;
        let files = t.as_array().into_iter().flatten().filter(|f| json::text(f.get("type")) == "file").map(|f| { let big = f.get("lfs"); File { path: json::text(f.get("path")).into(), bytes: count(big.and_then(|b| b.get("size")).or_else(|| f.get("size"))), sha: sha(big.and_then(|b| b.get("oid"))) } }).filter(|f| plain(&f.path)).collect();
        let tags: Vec<String> = i.get("tags").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
        let gated = match i.get("gated") { None | Some(Value::Null | Value::Bool(false)) => false, Some(Value::String(s)) => !s.is_empty() && !s.eq_ignore_ascii_case("false"), Some(_) => true };
        Ok(Repo { id, rev, files, license: license(&i), tags, gated, downloads: count(i.get("downloads")), updated: i.get("lastModified").filter(|v| v.is_string()).cloned().unwrap_or_else(|| "".into()), made: day(json::text(i.get("createdAt"))), tied: false })
    }
    async fn list(&self, query: String) -> Got<Vec<(String, u64)>> {
        if self.place == Place::ModelScope { return Ok(Vec::new()); } // its search wants an account
        let v = self.ask(format!("https://huggingface.co/api/models?{query}")).await?;
        Ok(v.as_array().into_iter().flatten().map(|h| (json::text(h.get("id")).to_string(), count(h.get("downloads")))).filter(|(id, _)| is_repo(id)).collect())
    }
    /// Names and how often each was downloaded.
    pub async fn search(&self, filter: &str, sort: &str) -> Vec<(String, u64)> { self.list(format!("filter={}&sort={sort}&direction=-1&limit=6", esc_all(filter))).await.unwrap_or_default() }
    pub async fn of_maker(&self, maker: &str) -> Vec<(String, u64)> { self.list(format!("author={}&sort=downloads&direction=-1&limit=100", esc_all(maker))).await.unwrap_or_default() }
}
/// All of them side by side; the answers in the order of the questions.
pub async fn all<T, F: Future<Output = T>>(l: impl IntoIterator<Item = F>) -> Vec<T> {
    let mut l: Vec<_> = l.into_iter().map(|f| (Box::pin(f), None)).collect();
    poll_fn(|c| {
        let mut open = false;
        for (f, r) in l.iter_mut().filter(|(_, r)| r.is_none()) { match f.as_mut().poll(c) { Poll::Ready(v) => *r = Some(v), Poll::Pending => open = true } }
        if open { Poll::Pending } else { Poll::Ready(()) }
    }).await;
    l.into_iter().filter_map(|(_, r)| r).collect()
}
