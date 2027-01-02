//! Who may come in, and with what. No network, no clock and no operating system in here: `decide` gets what is known about
//! a request and answers, so every rule can be tested on every system.
//!
//! - The owner: programs that run as the same user as Northstar (the browser here, Northstar's own tools), and an SSH tunnel.
//! - Tailnet: devices through `tailscale serve`, only with the owner's own account or one from allowedTailnetUsers.
//! - The agent: Code's own user account. Four exact addresses, each only while its switch is on (the gateway checks that).
//! - Helper: a paired second computer. It has its own key and its own addresses. In 1.0 no key can exist.
//! - Anyone else is refused.
//!
//! One more rule, behind its own switch (`"shell": "new"` in config\engine-room.json): at this computer, pages are answered only
//! in Northstar's own window. The owner's everyday browser, and so every extension in it, gets nothing (`window`).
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
    /// At this computer, only Northstar's own window gets an answer.
    pub window_only: bool,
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
const FROM_HERE: &str = "At this computer, open Northstar at http://127.0.0.1:1240. Its tailnet name isn't answered from this computer while Code's agent user is set up, because Northstar can't tell which program is asking. allowTailnetFromThisPC in config\\northstar.json lifts this.";

/// name, name:port. The names this program answers to: this computer's, and the tailnet name. A web page whose own name was
/// pointed at this computer (DNS rebinding) carries its own name, so it is refused.
fn known_host(host: &str, public: &str) -> bool {
    let (name, port) = host.split_once(':').unwrap_or((host, "0"));
    !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) && (name == "127.0.0.1" || name.eq_ignore_ascii_case("localhost") || (!public.is_empty() && name.eq_ignore_ascii_case(public)))
}
/// The page's own address: the very host this request came in on. Another port is another program's page.
fn own_origin(origin: &str, host: &str) -> bool { origin.strip_prefix("https://").or_else(|| origin.strip_prefix("http://")).is_some_and(|h| h.eq_ignore_ascii_case(host)) }
/// No part that the old gateway would read differently: "..", "." or a backslash, plain or encoded.
pub fn plain_path(path: &str) -> bool {
    let p = path.to_ascii_lowercase().replace("%2e", ".").replace("%5c", "\\").replace("%2f", "/");
    !p.contains('\\') && !p.split('/').any(|s| s == "." || s == "..")
}
/// Voice Control's bridge and Freefall are programs with a key of their own: three exact addresses. The gateway checks the key.
fn voice_control(method: &str, path: &str) -> bool { matches!((method, path), ("POST", "/gw/voice-control/hello" | "/gw/voice-control/v1/chat/completions") | ("GET", "/gw/voice-control/v1/models")) }
fn agent_path(method: &str, path: &str) -> bool { method == "POST" && AGENT_PATHS.contains(&path) }

/// `here`: is this address one of this computer's own?
pub fn decide(ask: &Ask, trace: &Trace, rules: &Rules, here: impl Fn(&str) -> bool) -> Result<Caller, Refused> {
    if !known_host(ask.host, &rules.public_host) { return Err(no(HOST, format!("unknown host name '{}'", ask.host.chars().take(80).map(|c| if c.is_ascii_alphanumeric() || ".:[]_-".contains(c) { c } else { '?' }).collect::<String>()))); }
    let who = account(ask, trace, rules, here)?;

    // A paired computer's key opens its own addresses and nothing else, and only for a caller who may come in anyway.
    if let Some(key) = ask.authorization.filter(|a| a.starts_with(HELPER_KEY)) {
        let Some((id, _)) = rules.helpers.iter().find(|(_, hash)| *hash == crate::sha256_hex(key.trim_start_matches("Bearer ").as_bytes())) else { return Err(Refused { code: 401, ..no("That key is not known here.", "a helper key that is not known") }) };
        if !ask.path.starts_with(HELPER_PATHS) || !plain_path(ask.path) { return Err(no("This key only opens the helper's own addresses.", format!("helper {id} outside its addresses"))); }
        return Ok(Caller::Helper { id: id.clone() });
    }
    if who == Caller::Agent && !agent_path(ask.method, ask.path) { return Err(no("Not allowed from the Code agent.", "Northstar Code agent")); }

    // Changes only from Northstar's own page. The agent's tools and Voice Control's bridge are programs and send no Origin.
    let reads = matches!(ask.method, "GET" | "HEAD" | "OPTIONS");
    if !reads && !voice_control(ask.method, ask.path) && !match ask.origin { Some(o) => own_origin(o, ask.host), None => agent_path(ask.method, ask.path) } { return Err(no("cross-origin request refused", "a change from another page or program")); }
    // Reading can be work too (GET /gw/uninstall starts a program). A browser says when another page asks: that page may open
    // Northstar or one of your pictures as a page of its own, a preview in its sandbox may load its own files, and that is all.
    if reads && matches!(ask.site, Some("cross-site" | "same-site")) {
        let opens = ask.mode == Some("navigate") && ask.dest == Some("document") && (matches!(ask.path, "/" | "/index.html") || (ask.path.starts_with("/gw/file/") && plain_path(ask.path)));
        let preview = ask.path.starts_with("/gw/code/raw/") && plain_path(ask.path);
        if !opens && !preview { return Err(no("cross-origin request refused", "a read from another page")); }
    }
    Ok(who)
}

fn account(ask: &Ask, trace: &Trace, rules: &Rules, here: impl Fn(&str) -> bool) -> Result<Caller, Refused> {
    let tailnet = |here: &dyn Fn(&str) -> bool| {
        // tailscale serve puts the sender's address last, and drops any copy the sender made. None that can be read: count it as from here.
        let from = ask.forwarded_for.and_then(|f| f.rsplit(',').next()).map(str::trim).unwrap_or_default();
        if rules.agent_user.is_some() && !rules.tailnet_from_here && (from.parse::<std::net::IpAddr>().is_err() || here(from)) { return Err(no(FROM_HERE, "a program on this computer through the tailnet name")); }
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

/// What the window rule says of a request that `decide` let in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    /// The rule has nothing to say, or the caller holds the window's cookie.
    Pass,
    /// The window showed its key: it is let in and gets the cookie with the answer.
    Welcome,
    Refuse,
}
pub const WINDOW_ONLY: &str = "Northstar runs in its own window.";
pub const WINDOW_KEY: &str = "x-northstar-window";
pub const WINDOW_COOKIE: &str = "nsw";
/// The same text? Takes the same time wherever the first difference is. Nothing is the same as an empty secret.
pub fn same(a: &str, b: &str) -> bool { !b.is_empty() && a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0 }
/// Does the request carry the window's cookie? `cookie` is the Cookie header as it came.
pub fn has_cookie(cookie: Option<&str>, secret: &str) -> bool {
    cookie.unwrap_or_default().split(';').filter_map(|c| c.trim_start().split_once('=')).any(|(n, v)| n == WINDOW_COOKIE && same(v.trim_end(), secret))
}
/// The Cookie header without the window's cookie: what is behind the door gets the rest. None when nothing is left.
pub fn other_cookies(all: &str) -> Option<String> {
    let rest: Vec<&str> = all.split(';').map(str::trim).filter(|c| !c.is_empty() && c.split_once('=').is_none_or(|(n, _)| n != WINDOW_COOKIE)).collect();
    (!rest.is_empty()).then(|| rest.join("; "))
}
/// `key`: the request showed the window's key of this start. `cookie`: it carries the cookie the window got for it.
///
/// The rule is for pages at this computer. A phone or a second computer has no window. A program with a key or an account of
/// its own (Code's agent, Voice Control's bridge, a paired computer) is no page. Where the system can't tell who asks, there is
/// no window yet. What it does not stop: a program that runs as the owner can read the key's file. Nothing in Northstar stops
/// such a program, and no browser extension is one.
pub fn window(ask: &Ask, who: &Caller, trace: &Trace, rules: &Rules, key: bool, cookie: bool, here: impl Fn(&str) -> bool) -> Window {
    if !rules.window_only { return Window::Pass; }
    let direct = *who == Caller::Owner && matches!(trace, Trace::User { .. });
    // This computer's own tailnet name leads to this computer too: otherwise that would be the way round, in any browser.
    let round = matches!(who, Caller::Tailnet { .. }) && { let from = ask.forwarded_for.and_then(|f| f.rsplit(',').next()).map(str::trim).unwrap_or_default(); from.parse::<std::net::IpAddr>().is_err() || here(from) };
    if !direct && !round { return Window::Pass; }
    let program = voice_control(ask.method, ask.path) || (ask.origin.is_none() && agent_path(ask.method, ask.path));
    if program || (ask.method, ask.path) == ("GET", "/api/v1/version") || cookie { return Window::Pass; }
    if key && direct { Window::Welcome } else { Window::Refuse }
}

#[cfg(test)]
#[path = "access_test.rs"]
mod tests;
