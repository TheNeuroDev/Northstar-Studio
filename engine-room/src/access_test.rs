use super::*;
const OWN: &str = "S-1-5-21-1-2-3-1001";
const AGENT: &str = "S-1-5-21-1-2-3-1009";
fn user(id: &str) -> Trace { Trace::User { id: id.into(), program: "p.exe".into() } }
fn unreadable() -> Trace { Trace::Unreadable { program: "p.exe".into() } }
fn rules() -> Rules { Rules { public_host: "studio.example.test".into(), own_user: Some(OWN.into()), tailnet_owner: "me@example.test".into(), ..Default::default() } }
fn with_agent() -> Rules { Rules { agent_user: Some(AGENT.into()), ..rules() } }
fn get(path: &str) -> Ask<'_> { Ask { method: "GET", path, host: "127.0.0.1:1240", ..Default::default() } }
fn post(path: &str) -> Ask<'_> { Ask { method: "POST", origin: Some("http://127.0.0.1:1240"), ..get(path) } }
fn go(a: &Ask, t: &Trace, r: &Rules) -> Result<Caller, Refused> { decide(a, t, r, |ip| ip == "203.0.113.9") }
fn code(r: Result<Caller, Refused>) -> u16 { r.map_or_else(|e| e.code, |_| 200) }
fn phone<'a>(path: &'a str, login: &'a str) -> Ask<'a> { Ask { host: "studio.example.test", login: Some(login), forwarded_for: Some("198.51.100.7"), ..get(path) } }

#[test]
fn names_it_answers_to() {
    for h in ["127.0.0.1:1240", "localhost:1240", "LOCALHOST", "studio.example.test", "Studio.Example.Test:8444"] { assert_eq!(code(go(&Ask { host: h, ..get("/") }, &user(OWN), &rules())), 200, "{h}"); }
    for h in ["", "evil.example", "127.0.0.1.evil.example", "studio.example.test.evil.example", "127.0.0.1:12x", "127.0.0.1:", "127.0.0.2:1240", "evil.example:1240", "127.0.0.1:1240@evil.example"] { assert_eq!(code(go(&Ask { host: h, ..get("/") }, &user(OWN), &rules())), 403, "{h}"); }
    assert_eq!(code(go(&Ask { host: "", ..get("/") }, &user(OWN), &Rules { public_host: String::new(), ..rules() })), 403);
}
#[test]
fn the_owner_and_other_accounts() {
    assert_eq!(go(&get("/"), &user(OWN), &rules()), Ok(Caller::Owner));
    assert_eq!(go(&get("/"), &Trace::Ssh, &rules()), Ok(Caller::Owner));
    for t in [user("S-1-5-21-9"), user("S-1-5-18"), unreadable()] { // finding 11: an account that can't be read was let in
        assert_eq!(code(go(&get("/gw/status"), &t, &rules())), 403, "{t:?}");
        assert_eq!(go(&get("/gw/status"), &t, &Rules { other_users: true, ..rules() }), Ok(Caller::Other));
    }
    assert_eq!(code(go(&get("/"), &Trace::NoOne, &rules())), 403);
}
#[test]
fn the_tailnet_lets_in_its_owner_and_the_list() {
    let t = Trace::Tailscale;
    for r in [rules(), with_agent()] { // finding 23: with the agent's account set up, phones were refused
        assert_eq!(go(&phone("/gw/status", "Me@Example.Test"), &t, &r), Ok(Caller::Tailnet { login: "me@example.test".into() }));
        assert_eq!(code(go(&phone("/gw/status", "friend@example.test"), &t, &r)), 403);
        assert_eq!(code(go(&phone("/gw/status", ""), &t, &r)), 403);
        let more = Rules { tailnet_allowed: vec!["friend@example.test".into()], ..r.clone() };
        assert_eq!(code(go(&phone("/gw/status", "friend@example.test"), &t, &more)), 200);
        assert_eq!(code(go(&phone("/gw/status", ""), &t, &Rules { tailnet_allowed: vec!["*".into()], ..r.clone() })), 200);
        assert_eq!(code(go(&phone("/gw/status", "me@example.test"), &t, &Rules { tailnet_owner: String::new(), ..r })), 403);
    }
    // A program that only claims to be the tailnet: its headers count for nothing.
    assert_eq!(go(&phone("/gw/status", "me@example.test"), &user(OWN), &rules()), Ok(Caller::Owner));
    assert_eq!(code(go(&phone("/gw/status", "me@example.test"), &user("S-1-5-21-9"), &rules())), 403);
    assert_eq!(code(go(&phone("/gw/status", "me@example.test"), &unreadable(), &rules())), 403);
}
#[test]
fn a_program_here_cannot_use_the_tailnet_name_past_the_agents_wall() {
    let a = |f| Ask { forwarded_for: f, ..phone("/gw/status", "me@example.test") };
    for f in [Some("203.0.113.9"), None, Some("nonsense"), Some("198.51.100.7, 203.0.113.9")] {
        assert_eq!(code(go(&a(f), &Trace::Tailscale, &with_agent())), 403, "{f:?}");
        assert_eq!(code(go(&a(f), &Trace::Tailscale, &Rules { tailnet_from_here: true, ..with_agent() })), 200);
        assert_eq!(code(go(&a(f), &Trace::Tailscale, &rules())), 200);
    }
}
#[test]
fn the_agent_reaches_its_few_addresses() {
    for t in [user(AGENT), unreadable()] {
        for p in AGENT_PATHS { assert_eq!(go(&Ask { origin: None, ..post(p) }, &t, &with_agent()), Ok(Caller::Agent), "{p}"); }
        for a in [get("/"), get("/gw/status"), get("/gw/memory"), get("/gw/memory/add"), post("/gw/code/settings"), post("/gw/memory/delete"), post("/gw/memory/add/"), post("/GW/memory/add"), post("/gw/x/../memory/add")] { assert_eq!(code(go(&a, &t, &with_agent())), 403, "{a:?}"); }
    }
}
#[test]
fn changes_only_from_the_page() {
    let p = "/gw/chats/save";
    assert_eq!(code(go(&post(p), &user(OWN), &rules())), 200);
    for o in [None, Some("null"), Some(""), Some("http://evil.example"), Some("http://127.0.0.1:3000"), Some("http://localhost:1240"), Some("http://127.0.0.1:1240.evil.example"), Some("ftp://127.0.0.1:1240"), Some("127.0.0.1:1240")] {
        for m in ["POST", "PUT", "DELETE", "PATCH", "WEIRD"] { assert_eq!(code(go(&Ask { origin: o, method: m, ..post(p) }, &user(OWN), &rules())), 403, "{m} {o:?}"); }
    }
    assert_eq!(code(go(&Ask { origin: Some("https://studio.example.test"), method: "POST", ..phone(p, "me@example.test") }, &Trace::Tailscale, &rules())), 200);
    // Code's workspace on the same name, another port
    assert_eq!(code(go(&Ask { origin: Some("https://studio.example.test:8443"), method: "POST", ..phone(p, "me@example.test") }, &Trace::Tailscale, &rules())), 403);
    // Programs with an exception
    for p in ["/gw/voice-control/hello", "/gw/voice-control/v1/chat/completions", "/gw/memory/add"] { assert_eq!(code(go(&Ask { origin: None, ..post(p) }, &user(OWN), &rules())), 200, "{p}"); }
    for p in ["/gw/voice-control/key", "/GW/voice-control/hello", "/gw/voice-control/v1/chat/completions/../../../../llm/v1/chat/completions"] { assert_eq!(code(go(&Ask { origin: None, ..post(p) }, &user(OWN), &rules())), 403, "{p}"); }
}
#[test]
fn reads_from_other_pages() { // finding 40
    let a = |path, site, mode, dest| Ask { site: Some(site), mode: Some(mode), dest: Some(dest), ..get(path) };
    for site in ["cross-site", "same-site"] {
        for (m, d) in [("no-cors", "image"), ("cors", "empty"), ("navigate", "iframe"), ("navigate", "document"), ("no-cors", "script")] { assert_eq!(code(go(&a("/gw/uninstall", site, m, d), &user(OWN), &rules())), 403, "{site} {m} {d}"); }
        assert_eq!(code(go(&a("/", site, "navigate", "document"), &user(OWN), &rules())), 200);
        assert_eq!(code(go(&a("/", site, "navigate", "iframe"), &user(OWN), &rules())), 403);
        assert_eq!(code(go(&a("/gw/file/2026-12/a%20b.png", site, "navigate", "document"), &user(OWN), &rules())), 200); // a link to a picture
        for (p, m, d) in [("/gw/file/2026-12/a.png", "no-cors", "image"), ("/gw/file/2026-12/a.png", "navigate", "iframe"), ("/gw/file/../uninstall", "navigate", "document"), ("/gw/file/%2e%2e/uninstall", "navigate", "document")] { assert_eq!(code(go(&a(p, site, m, d), &user(OWN), &rules())), 403, "{p} {m} {d}"); }
        assert_eq!(code(go(&a("/gw/code/raw/My%20App/app.js", site, "no-cors", "script"), &user(OWN), &rules())), 200);
        for p in ["/gw/code/raw/../../uninstall", "/gw/code/raw/%2e%2e/%2E%2e/uninstall", "/gw/code/raw/x/..%2f..%2f..%2funinstall", "/gw/code/raw/..%5c..%5cuninstall"] { assert_eq!(code(go(&a(p, site, "no-cors", "image"), &user(OWN), &rules())), 403, "{p}"); }
    }
    for site in ["same-origin", "none"] { assert_eq!(code(go(&a("/gw/uninstall", site, "cors", "empty"), &user(OWN), &rules())), 200); }
    assert_eq!(code(go(&get("/gw/uninstall"), &user(OWN), &rules())), 200); // an old browser or a program of the owner's says nothing
}
#[test]
fn a_helper_key_opens_nothing_yet() {
    let key = format!("{HELPER_KEY}{}", "a".repeat(64));
    for t in [user(OWN), Trace::Tailscale, unreadable()] { for r in [rules(), with_agent()] { for p in ["/", "/gw/status", "/api/v1/helper/hello", "/gw/voice-control/v1/models"] {
        let c = code(go(&Ask { authorization: Some(&key), ..phone(p, "me@example.test") }, &t, &r)); assert!(c == 401 || c == 403, "{t:?} {p}: {c}");
    } } }
    // What 1.1 needs: a known key, from a caller who may come in, on its own addresses only.
    let paired = Rules { helpers: vec![("laptop".into(), crate::sha256_hex(key.trim_start_matches("Bearer ").as_bytes()))], ..rules() };
    let a = |p| Ask { authorization: Some(&key), ..phone(p, "me@example.test") };
    assert_eq!(go(&a("/api/v1/helper/hello"), &Trace::Tailscale, &paired), Ok(Caller::Helper { id: "laptop".into() }));
    for p in ["/gw/status", "/", "/api/v1/helper/../../../gw/status", "/api/v1/helperx"] { assert_eq!(code(go(&a(p), &Trace::Tailscale, &paired)), 403, "{p}"); }
    assert_eq!(code(go(&Ask { login: Some("friend@example.test"), ..a("/api/v1/helper/hello") }, &Trace::Tailscale, &paired)), 403);
}
#[test]
fn a_system_that_cannot_trace_yet() {
    assert_eq!(go(&get("/"), &Trace::NotHere, &rules()), Ok(Caller::Unknown));
    assert_eq!(code(go(&get("/"), &Trace::NotHere, &with_agent())), 403);
    assert_eq!(code(go(&phone("/", "me@example.test"), &Trace::NotHere, &rules())), 200);
    assert_eq!(code(go(&phone("/", "friend@example.test"), &Trace::NotHere, &rules())), 403);
}

fn shell() -> Rules { Rules { window_only: true, ..rules() } }
fn win(a: &Ask, who: &Caller, t: &Trace, r: &Rules, key: bool, cookie: bool) -> Window { window(a, who, t, r, key, cookie, |ip| ip == "203.0.113.9") }
#[test]
fn at_this_computer_only_northstars_own_window() {
    let me = Caller::Owner;
    // Switched off: as before, whoever asks.
    assert_eq!(win(&get("/"), &me, &user(OWN), &rules(), false, false), Window::Pass);
    // Switched on: the owner's everyday browser, and every extension in it, gets nothing.
    for p in ["/", "/core.js", "/gw/status", "/gw/file/2026-12/a.png", "/api/v1/anything", "/gw/whoami"] { assert_eq!(win(&get(p), &me, &user(OWN), &shell(), false, false), Window::Refuse, "{p}"); }
    assert_eq!(win(&post("/gw/chat/send"), &me, &user(OWN), &shell(), false, false), Window::Refuse);
    // The window shows its key and gets the cookie; from then on the cookie is what counts.
    assert_eq!(win(&get("/"), &me, &user(OWN), &shell(), true, false), Window::Welcome);
    assert_eq!(win(&get("/gw/status"), &me, &user(OWN), &shell(), false, true), Window::Pass);
    assert_eq!(win(&post("/gw/chat/send"), &me, &user(OWN), &shell(), false, true), Window::Pass);
    // Loading the page again shows the key again: nothing happens, and nothing is held against it.
    assert_eq!(win(&get("/"), &me, &user(OWN), &shell(), true, true), Window::Pass);
}
#[test]
fn the_window_rule_is_for_pages_at_this_computer_and_for_nothing_else() {
    let me = Caller::Owner;
    let friend = Caller::Tailnet { login: "me@example.test".into() };
    // A phone or a second computer has no window: as before.
    assert_eq!(win(&phone("/", "me@example.test"), &friend, &Trace::Tailscale, &shell(), false, false), Window::Pass);
    assert_eq!(win(&get("/"), &me, &Trace::Ssh, &shell(), false, false), Window::Pass);
    // This computer through its own tailnet name is this computer: no way round, and the key opens nothing there.
    let round = Ask { forwarded_for: Some("203.0.113.9"), ..phone("/", "me@example.test") };
    assert_eq!(win(&round, &friend, &Trace::Tailscale, &shell(), false, false), Window::Refuse);
    assert_eq!(win(&round, &friend, &Trace::Tailscale, &shell(), true, false), Window::Refuse);
    assert_eq!(win(&Ask { forwarded_for: None, ..round.clone() }, &friend, &Trace::Tailscale, &shell(), false, false), Window::Refuse);
    // Programs with a key or an account of their own are not pages: Code's agent, Voice Control, a paired computer.
    assert_eq!(win(&Ask { origin: None, ..post("/gw/memory/add") }, &Caller::Agent, &user(AGENT), &shell(), false, false), Window::Pass);
    assert_eq!(win(&Ask { origin: None, ..post("/gw/memory/add") }, &me, &user(OWN), &shell(), false, false), Window::Pass);
    assert_eq!(win(&post("/gw/memory/add"), &me, &user(OWN), &shell(), false, false), Window::Refuse); // a page says where it comes from
    assert_eq!(win(&Ask { origin: None, ..post("/gw/voice-control/hello") }, &me, &user(OWN), &shell(), false, false), Window::Pass);
    assert_eq!(win(&get("/api/v1/helper/x"), &Caller::Helper { id: "a".into() }, &user(OWN), &shell(), false, false), Window::Pass);
    // Another account of this computer, let in by the owner's own setting, has no window either.
    assert_eq!(win(&get("/"), &Caller::Other, &user("S-1-5-21-9"), &shell(), false, false), Window::Pass);
    // "Is Northstar up, and which version?" tells nothing of the person, and scripts ask it.
    assert_eq!(win(&get("/api/v1/version"), &me, &user(OWN), &shell(), false, false), Window::Pass);
    // A system that can't tell who asks has no window yet.
    assert_eq!(win(&get("/"), &Caller::Unknown, &Trace::NotHere, &shell(), false, false), Window::Pass);
}
#[test]
fn the_cookie_in_a_request() {
    assert!(has_cookie(Some("nsw=abc"), "abc") && has_cookie(Some("a=1; nsw=abc; b=2"), "abc") && has_cookie(Some("a=1;nsw=abc"), "abc"));
    for c in [None, Some(""), Some("nsw=abd"), Some("nsw=ab"), Some("nsw=abcd"), Some("xnsw=abc"), Some("nsw =abc"), Some("a=nsw=abc")] { assert!(!has_cookie(c, "abc"), "{c:?}"); }
    assert!(!has_cookie(Some("nsw="), "") && same("abc", "abc") && !same("abc", "abd") && !same("abc", "ab") && !same("", ""));
    // What is behind the door never sees it.
    assert_eq!(other_cookies("nsw=abc"), None);
    assert_eq!(other_cookies("a=1; nsw=abc;b=2").as_deref(), Some("a=1; b=2"));
    assert_eq!(other_cookies("a=1; xnsw=2").as_deref(), Some("a=1; xnsw=2"));
}
