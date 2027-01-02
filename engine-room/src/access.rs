//! Who may come in, and with what. No network, no clock and no operating system in here: `decide` gets what is known about
//! a request and answers, so every rule can be tested on every system.
//!
//! - The owner: programs that run as the same user as Northstar (the browser here, Northstar's own tools), and an SSH tunnel.
//! - Tailnet: devices through `tailscale serve`, only with the owner's own account or one from allowedTailnetUsers.
//! - The agent: Code's own user account. Four exact addresses, each only while its switch is on (the gateway checks that).
//! - Helper: a paired second computer. It has its own key and its own addresses. In 1.0 no key can exist.
//! - Anyone else is refused.
use crate::platform::Trace;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Caller {
    Owner,
    Tailnet { login: String },
    Agent,
    Helper { id: String },
    /// Another account of this computer, let in by allowOtherWindowsUsers.
    Other,
    /// This system can't tell who is asking.
    Unknown,
}
impl Caller {
    /// At this computer, in the account that runs Northstar. (The tests run on systems that can't tell.)
    pub fn here(&self) -> bool { matches!(self, Caller::Owner) || (cfg!(debug_assertions) && matches!(self, Caller::Unknown)) }
    /// Here, or on a device that is signed in to Tailscale with this computer's own account.
    pub fn owns(&self, r: &Rules) -> bool { self.here() || matches!(self, Caller::Tailnet { login } if !login.is_empty() && *login == r.tailnet_owner) }
    /// The word the old gateway gets (gw\agentguard.ps1) and /gw/whoami shows.
    pub fn word(&self) -> &'static str {
        match self { Caller::Owner => "owner", Caller::Tailnet { .. } => "tailnet", Caller::Agent => "agent", Caller::Helper { .. } => "helper", Caller::Other => "other", Caller::Unknown => "unknown" }
    }
}

/// What the rules need from the settings.
#[derive(Clone, Debug, Default)]
pub struct Rules {
    pub public_host: String,
    /// The user this program runs as.
    pub own_user: Option<String>,
    /// Code's own user account, when it is set up.
    pub agent_user: Option<String>,
    /// The tailnet account this computer is signed in with. Empty: not known.
    pub tailnet_owner: String,
    /// allowedTailnetUsers, lower case.
    pub tailnet_allowed: Vec<String>,
    pub tailnet_from_here: bool,
    pub other_users: bool,
    /// Paired computers: (id, SHA-256 of the key). Always empty in 1.0.
    pub helpers: Vec<(String, String)>,
}

/// What a request says about itself. Everything in here can be made up by the caller, except what tailscale serve sets.
#[derive(Clone, Debug, Default)]
pub struct Ask<'a> {
    pub method: &'a str,
    pub path: &'a str,
    pub host: &'a str,
    pub origin: Option<&'a str>,
    pub authorization: Option<&'a str>,
    pub forwarded_for: Option<&'a str>,
    pub login: Option<&'a str>,
    pub site: Option<&'a str>,
    pub mode: Option<&'a str>,
    pub dest: Option<&'a str>,
    /// The page that asks, and the program that asks for it.
    pub referer: Option<&'a str>,
    pub agent: Option<&'a str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub code: u16,
    /// Shown to the caller.
    pub say: String,
    /// For the log.
    pub why: String,
}
fn no(say: &str, why: impl Into<String>) -> Refused { Refused { code: 403, say: say.into(), why: why.into() } }

pub const HELPER_KEY: &str = "Bearer nsh_";
pub const HELPER_PATHS: &str = "/api/v1/helper/";
const AGENT_PATHS: [&str; 5] = ["/gw/memory/add", "/gw/notify/send", "/gw/agent/job", "/gw/agent/search", "/gw/agent/fetch"];
const HOST: &str = "Northstar only answers to this computer's own address and the tailnet name in config\\northstar.json (publicHost). Open it at http://127.0.0.1:1240 or set publicHost.";
const ACCOUNT: &str = "Only this computer's own Tailscale account may use Northstar through the tailnet. To let another account in, add its login (open /gw/whoami on that device to see it) to allowedTailnetUsers in config\\northstar.json, or [\"*\"] for everyone on your tailnet, then restart the gateway.";
const OTHER_USER: &str = "Only the account that runs Northstar on this computer may use it. To let the computer's other accounts in, set allowOtherWindowsUsers to true in config\\northstar.json.";
const FROM_HERE: &str = "At this computer, open Northstar at http://127.0.0.1:1240. Its tailnet name isn't answered from this computer, because Northstar can't tell which account or program is asking. allowTailnetFromThisPC in config\\northstar.json lifts this.";

/// name, name:port. The names this program answers to: this computer's, and the tailnet name. A web page whose own name was
/// pointed at this computer (DNS rebinding) carries its own name, so it is refused.
fn known_host(host: &str, public: &str) -> bool {
    let (name, port) = host.split_once(':').unwrap_or((host, "0"));
    !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) && (at_home(name) || (!public.is_empty() && name.eq_ignore_ascii_case(public)))
}
/// The page's own address: the very host this request came in on. Another port is another program's page, and the same name with http instead
/// of https is another page too. This program itself only speaks http, so the name says which one it is: at this computer http, and under the
/// tailnet name https, which `tailscale serve --https` has unwrapped before it hands the request on.
fn own_origin(origin: &str, host: &str) -> bool { origin.strip_prefix(if at_home(host.split(':').next().unwrap_or_default()) { "http://" } else { "https://" }).is_some_and(|h| h.eq_ignore_ascii_case(host)) }
fn at_home(name: &str) -> bool { name == "127.0.0.1" || name.eq_ignore_ascii_case("localhost") }
/// Is this address written the one way that everybody reads alike? The rules in here and every table behind them compare its text, while
/// Windows, in front of the old gateway, first makes `%63` a `c` and folds `/x/../` (it may do so twice, so `%2563` counts as well). What a
/// browser or this page's own encodeURIComponent writes is never refused: a space, an umlaut, %, & and the like, whatever a file is called.
pub fn plain_path(path: &str) -> bool {
    // A page in a project may name its own files with "//". Behind this beginning that changes nothing.
    if path.contains('\\') || path.split('/').any(|s| s == "." || s == "..") || (path.contains("//") && !path.starts_with("/gw/code/raw/")) { return false; }
    let hex = |h: Option<&str>| h.filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit())).is_some();
    let mut p = path.to_string();
    for round in 0..4 {
        for (i, _) in p.match_indices('%') {
            match p.get(i + 1..i + 3).and_then(|h| h.bytes().all(|b| b.is_ascii_hexdigit()).then(|| u8::from_str_radix(h, 16).ok())?) {
                Some(b) => if b.is_ascii_alphanumeric() || b.is_ascii_control() || b"-._~/\\".contains(&b) { return false; },
                None => if round == 0 || (p.get(i + 1..i + 2).is_some_and(|u| u.eq_ignore_ascii_case("u")) && hex(p.get(i + 2..i + 6))) { return false; }, // %u0063 is Windows' own way
            }
        }
        if !p.contains("%25") { return true; }
        p = p.replace("%25", "%");
    }
    false // nobody writes it that often over
}
/// Voice Control's bridge and Freefall are programs with a key of their own: three exact addresses. The gateway checks the key.
pub fn voice_control(method: &str, path: &str) -> bool { matches!((method, path), ("POST", "/gw/voice-control/hello" | "/gw/voice-control/v1/chat/completions") | ("GET", "/gw/voice-control/v1/models")) }
pub fn agent_path(method: &str, path: &str) -> bool { method == "POST" && AGENT_PATHS.contains(&path) }

/// What only the owner may do: change models and downloads, add or remove a whole feature, and read where Northstar was connected to. It stands here in one place, before any
/// of it is reached and for the old gateway too, so an address that is added later is closed from the start.
pub fn owners_only(method: &str, path: &str) -> bool {
    let low = crate::files::decode(path).unwrap_or_default().to_ascii_lowercase();
    let mut at: Vec<&str> = Vec::new(); // as the gateway behind reads it: %6D, //, /./ and /../
    for p in low.split(['/', '\\']) { match p { "" | "." => {} ".." => { at.pop(); } p => at.push(p) } }
    let reads = matches!(method, "GET" | "HEAD" | "OPTIONS");
    let under = |l: &[&[&str]]| l.iter().any(|a| at.starts_with(a));
    (!reads && (under(&[&["gw", "models"], &["gw", "picker"], &["gw", "install"], &["gw", "setup", "remove"], &["api", "v1", "downloads"], &["api", "v1", "models"], &["api", "v1", "network"], &["gw", "code", "settings"], &["gw", "notify", "newtopic"], &["gw", "notify", "test"]]) || at == ["gw", "notify"] || crate::files::decode(path).is_none())) || under(&[&["api", "v1", "connections"]])
}
/// `here`: is this address one of this computer's own?
pub fn decide(ask: &Ask, trace: &Trace, rules: &Rules, here: impl Fn(&str) -> bool) -> Result<Caller, Refused> {
    if !plain_path(ask.path) { return Err(Refused { code: 400, ..no("Northstar can't read that address.", "an address that can be read in two ways") }); }
    if !known_host(ask.host, &rules.public_host) { return Err(no(HOST, format!("unknown host name '{}'", ask.host.chars().take(80).map(|c| if c.is_ascii_alphanumeric() || ".:[]_-".contains(c) { c } else { '?' }).collect::<String>()))); }
    let who = account(ask, trace, rules, here)?;

    // A paired computer's key opens its own addresses and nothing else, and only for a caller who may come in anyway.
    if let Some(key) = ask.authorization.filter(|a| a.starts_with(HELPER_KEY)) {
        let Some((id, _)) = rules.helpers.iter().find(|(_, hash)| *hash == crate::sha256_hex(key.trim_start_matches("Bearer ").as_bytes())) else { return Err(Refused { code: 401, ..no("That key is not known here.", "a helper key that is not known") }) };
        if !ask.path.starts_with(HELPER_PATHS) { return Err(no("This key only opens the helper's own addresses.", format!("helper {id} outside its addresses"))); }
        return Ok(Caller::Helper { id: id.clone() });
    }
    if who == Caller::Agent && !agent_path(ask.method, ask.path) { return Err(no("Not allowed from the Code agent.", "Northstar Code agent")); }

    // Changes only from Northstar's own page. The agent's tools and Voice Control's bridge are programs and send no Origin.
    let reads = matches!(ask.method, "GET" | "HEAD" | "OPTIONS");
    if !reads && !voice_control(ask.method, ask.path) && !match ask.origin { Some(o) => own_origin(o, ask.host), None => agent_path(ask.method, ask.path) } { return Err(no("cross-origin request refused", "a change from another page or program")); }
    // Reading can be work too (GET /gw/uninstall starts a program). A browser says when another page asks: that page may open
    // Northstar or one of your pictures as a page of its own, a preview in its sandbox may load its own files, and that is all.
    // An older one (Safari before 16.4) only sends the other page's address along, and only with what that page could read.
    let other = match ask.site { Some(s) => matches!(s, "cross-site" | "same-site"), None => ask.origin.is_some_and(|o| !own_origin(o, ask.host)) };
    if reads && other {
        let opens = ask.mode == Some("navigate") && ask.dest == Some("document") && (matches!(ask.path, "/" | "/index.html") || ask.path.starts_with("/gw/file/"));
        let preview = ask.path.starts_with("/gw/code/raw/");
        if !opens && !preview { return Err(no("cross-origin request refused", "a read from another page")); }
    }
    // That older browser says nothing at all of an <img> or a <script> in another page, and that page can hide its address too. So where
    // reading starts programs and counts folders (Settings), such a browser has to name Northstar's own page, as it does for everything
    // that page asks (Referrer-Policy: same-origin, main.rs). Only there, and only a browser: a page can't give itself another name than
    // the browser's, a script of the owner's has none, and everything else stays as it was.
    let browser = ask.agent.is_some_and(|a| a.contains("AppleWebKit/") || a.contains("Gecko/"));
    let ours = ask.origin.is_some() || ask.referer.and_then(|r| r.split_once("://")).is_some_and(|(_, r)| r.split(['/', '?', '#']).next().is_some_and(|h| h.eq_ignore_ascii_case(ask.host)));
    if reads && browser && ask.site.is_none() && !ours && ask.path.starts_with("/api/v1/manage/") { return Err(no("cross-origin request refused", "a read that starts something, from a page that is not named")); }
    Ok(who)
}

fn account(ask: &Ask, trace: &Trace, rules: &Rules, here: impl Fn(&str) -> bool) -> Result<Caller, Refused> {
    let tailnet = |here: &dyn Fn(&str) -> bool| {
        // tailscale serve puts the sender's address last, and drops any copy the sender made. None that can be read: count it as from here.
        let from = ask.forwarded_for.and_then(|f| f.rsplit(',').next()).map(str::trim).unwrap_or_default();
        // From here it could be any account of this computer, or Code's agent: Tailscale's login is the whole computer's, and says nothing of who asks.
        if !rules.tailnet_from_here && (from.parse::<std::net::IpAddr>().is_err() || here(from)) { return Err(no(FROM_HERE, "a program on this computer through the tailnet name")); }
        let login = ask.login.unwrap_or_default().trim().to_lowercase();
        if rules.tailnet_allowed.iter().any(|a| a == "*") { return Ok(Caller::Tailnet { login }); }
        if login.is_empty() { return Err(no(ACCOUNT, "a tailnet device with no account (a tagged device)")); }
        if login == rules.tailnet_owner || rules.tailnet_allowed.contains(&login) { return Ok(Caller::Tailnet { login }); }
        Err(no(ACCOUNT, if rules.tailnet_owner.is_empty() { "a tailnet account, while this computer's own is not known (signed out or a tagged device)" } else { "a tailnet account that is not this computer's owner and not in allowedTailnetUsers" }))
    };
    match trace {
        Trace::Tailscale => tailnet(&here),
        Trace::Ssh => Ok(Caller::Owner),
        Trace::User { id, .. } if rules.own_user.as_ref() == Some(id) => Ok(Caller::Owner),
        Trace::User { id, .. } if rules.agent_user.as_ref() == Some(id) => Ok(Caller::Agent),
        // With the agent's account set up, a program whose account can't be read may be the agent: it gets no more than that,
        // allowOtherWindowsUsers or not.
        Trace::Unreadable { .. } if rules.agent_user.is_some() => Ok(Caller::Agent),
        Trace::User { program, .. } | Trace::Unreadable { program } => if rules.other_users { Ok(Caller::Other) } else { Err(no(OTHER_USER, format!("another account or a system program ({program})"))) },
        Trace::NoOne => Err(no("Northstar could not tell which program is asking. Try again.", "no program holds this connection")),
        // Not on this system yet: what tailscale serve adds still counts, so another tailnet account stays out.
        Trace::NotHere if ask.login.is_some() || ask.forwarded_for.is_some() => tailnet(&here),
        Trace::NotHere if rules.agent_user.is_some() => Err(no("Northstar could not tell which program is asking. Try again.", "the caller can't be traced, and Code's agent has an account of its own")),
        Trace::NotHere => Ok(Caller::Unknown),
    }
}

#[cfg(test)]
#[path = "access_test.rs"]
mod tests;
