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
fn nobody_here_comes_in_through_the_tailnet_name() {
    let a = |f| Ask { forwarded_for: f, ..phone("/gw/status", "me@example.test") };
    for f in [Some("203.0.113.9"), None, Some("nonsense"), Some("198.51.100.7, 203.0.113.9")] {
        assert_eq!(code(go(&a(f), &Trace::Tailscale, &with_agent())), 403, "{f:?}");
        assert_eq!(code(go(&a(f), &Trace::Tailscale, &Rules { tailnet_from_here: true, ..with_agent() })), 200);
        // Without the agent's account it could be another account of this computer: the owner's Tailscale account counts for the whole computer.
        assert_eq!(code(go(&a(f), &Trace::Tailscale, &rules())), 403, "{f:?}");
        assert_eq!(code(go(&a(f), &Trace::NotHere, &rules())), 403);
        assert_eq!(code(go(&a(f), &Trace::Tailscale, &Rules { tailnet_from_here: true, ..rules() })), 200);
    }
}
#[test]
fn the_agent_reaches_its_few_addresses() {
    for t in [user(AGENT), unreadable()] {
        for p in AGENT_PATHS { assert_eq!(go(&Ask { origin: None, ..post(p) }, &t, &with_agent()), Ok(Caller::Agent), "{p}"); }
        for a in [get("/"), get("/gw/status"), get("/gw/memory"), get("/gw/memory/add"), post("/gw/code/settings"), post("/gw/memory/delete"), post("/gw/memory/add/"), post("/GW/memory/add")] { assert_eq!(code(go(&a, &t, &with_agent())), 403, "{a:?}"); }
    }
}
#[test]
fn changes_only_from_the_page() {
    let p = "/gw/chats/save";
    assert_eq!(code(go(&post(p), &user(OWN), &rules())), 200);
    for o in [None, Some("null"), Some(""), Some("http://evil.example"), Some("http://127.0.0.1:3000"), Some("http://localhost:1240"), Some("http://127.0.0.1:1240.evil.example"), Some("ftp://127.0.0.1:1240"), Some("127.0.0.1:1240"), Some("https://127.0.0.1:1240")] {
        for m in ["POST", "PUT", "DELETE", "PATCH", "WEIRD"] { assert_eq!(code(go(&Ask { origin: o, method: m, ..post(p) }, &user(OWN), &rules())), 403, "{m} {o:?}"); }
    }
    assert_eq!(code(go(&Ask { origin: Some("https://studio.example.test"), method: "POST", ..phone(p, "me@example.test") }, &Trace::Tailscale, &rules())), 200);
    // The same name without the protection is not this page: anybody on the way could have written it. Nor is an https page at this computer.
    assert_eq!(code(go(&Ask { origin: Some("http://studio.example.test"), method: "POST", ..phone(p, "me@example.test") }, &Trace::Tailscale, &rules())), 403);
    for (host, o, c) in [("localhost:1240", "http://localhost:1240", 200), ("LOCALHOST:1240", "http://localhost:1240", 200), ("localhost:1240", "https://localhost:1240", 403), ("studio.example.test:8444", "https://studio.example.test:8444", 200), ("Studio.example.test", "https://studio.example.test", 200)] { assert_eq!(code(go(&Ask { origin: Some(o), host, ..post(p) }, &user(OWN), &rules())), c, "{o}"); }
    // Code's workspace on the same name, another port
    assert_eq!(code(go(&Ask { origin: Some("https://studio.example.test:8443"), method: "POST", ..phone(p, "me@example.test") }, &Trace::Tailscale, &rules())), 403);
    // Programs with an exception
    for p in ["/gw/voice-control/hello", "/gw/voice-control/v1/chat/completions", "/gw/memory/add"] { assert_eq!(code(go(&Ask { origin: None, ..post(p) }, &user(OWN), &rules())), 200, "{p}"); }
    for p in ["/gw/voice-control/key", "/GW/voice-control/hello", "/gw/voice-control/v1/chat/completions/"] { assert_eq!(code(go(&Ask { origin: None, ..post(p) }, &user(OWN), &rules())), 403, "{p}"); }
}
#[test]
fn a_browser_that_does_not_say_who_asks_starts_nothing_from_another_page() { // L14
    const SAFARI: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/15.6 Safari/605.1.15";
    let r = rules();
    for p in ["updates", "remote", "storage", "uninstall", "parts", "move"] {
        let p = format!("/api/v1/manage/{p}");
        let a = |from, agent| code(go(&Ask { referer: from, agent, ..get(&p) }, &user(OWN), &r));
        // Another page's address, none because that page hid it, or one that only begins like Northstar's.
        for from in [Some("https://evil.example/"), None, Some("http://127.0.0.1:1240.evil.example/"), Some("http://127.0.0.1:4097/"), Some("")] { assert_eq!(a(from, Some(SAFARI)), 403, "{from:?} {p}"); }
        for from in ["http://127.0.0.1:1240/", "http://127.0.0.1:1240/?inside=1", "http://127.0.0.1:1240"] { assert_eq!(a(Some(from), Some(SAFARI)), 200, "{from} {p}"); }
        // A newer one says it in so many words, and a program is no page.
        assert_eq!(code(go(&Ask { site: Some("same-origin"), agent: Some(SAFARI), ..get(&p) }, &user(OWN), &r)), 200);
        for agent in [None, Some("curl/8"), Some("Mozilla/5.0 (Windows NT; Windows NT 10.0; en-US) WindowsPowerShell/5.1.26100.1")] { assert_eq!(a(None, agent), 200, "{agent:?} {p}"); }
    }
    assert_eq!(code(go(&Ask { agent: Some(SAFARI), ..get("/") }, &user(OWN), &r)), 200, "opening Northstar itself");
    assert_eq!(code(go(&Ask { agent: Some(SAFARI), referer: Some("https://studio.example.test/"), ..phone("/api/v1/manage/updates", "me@example.test") }, &Trace::Tailscale, &r)), 200);
}
#[test]
fn reads_from_other_pages() { // finding 40
    let a = |path, site, mode, dest| Ask { site: Some(site), mode: Some(mode), dest: Some(dest), ..get(path) };
    for site in ["cross-site", "same-site"] {
        for (m, d) in [("no-cors", "image"), ("cors", "empty"), ("navigate", "iframe"), ("navigate", "document"), ("no-cors", "script")] { assert_eq!(code(go(&a("/gw/uninstall", site, m, d), &user(OWN), &rules())), 403, "{site} {m} {d}"); }
        assert_eq!(code(go(&a("/", site, "navigate", "document"), &user(OWN), &rules())), 200);
        assert_eq!(code(go(&a("/", site, "navigate", "iframe"), &user(OWN), &rules())), 403);
        assert_eq!(code(go(&a("/gw/file/2026-12/a%20b.png", site, "navigate", "document"), &user(OWN), &rules())), 200); // a link to a picture
        for (p, m, d) in [("/gw/file/2026-12/a.png", "no-cors", "image"), ("/gw/file/2026-12/a.png", "navigate", "iframe")] { assert_eq!(code(go(&a(p, site, m, d), &user(OWN), &rules())), 403, "{p} {m} {d}"); }
        assert_eq!(code(go(&a("/gw/code/raw/My%20App/app.js", site, "no-cors", "script"), &user(OWN), &rules())), 200);
    }
    for site in ["same-origin", "none"] { assert_eq!(code(go(&a("/gw/uninstall", site, "cors", "empty"), &user(OWN), &rules())), 200); }
    // An old browser says only the address of the page that asks.
    for (o, c) in [("https://evil.example", 403), ("null", 403), ("http://127.0.0.1:4097", 403), ("https://127.0.0.1:1240", 403), ("http://127.0.0.1:1240", 200)] {
        for p in ["/gw/uninstall", "/gw/ui.js", "/gw/models/hf"] { assert_eq!(code(go(&Ask { origin: Some(o), ..get(p) }, &user(OWN), &rules())), c, "{o} {p}"); }
        assert_eq!(code(go(&Ask { origin: Some(o), ..get("/gw/code/raw/My%20App/app.js") }, &user(OWN), &rules())), 200, "{o}"); // a preview has no address of its own
    }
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
    for p in ["/gw/status", "/", "/api/v1/helperx"] { assert_eq!(code(go(&a(p), &Trace::Tailscale, &paired)), 403, "{p}"); }
    assert_eq!(code(go(&Ask { login: Some("friend@example.test"), ..a("/api/v1/helper/hello") }, &Trace::Tailscale, &paired)), 403);
}
#[test]
fn a_system_that_cannot_trace_yet() {
    assert_eq!(go(&get("/"), &Trace::NotHere, &rules()), Ok(Caller::Unknown));
    assert_eq!(code(go(&get("/"), &Trace::NotHere, &with_agent())), 403);
    assert_eq!(code(go(&phone("/", "me@example.test"), &Trace::NotHere, &rules())), 200);
    assert_eq!(code(go(&phone("/", "friend@example.test"), &Trace::NotHere, &rules())), 403);
}
#[test]
fn an_address_that_can_be_read_in_two_ways() { // A5: Windows reads /gw/%63hats as /gw/chats, and the tables here did not
    let everybody = [(user(OWN), rules()), (user(AGENT), with_agent()), (Trace::Ssh, rules())];
    for p in [
        "/gw/%63hats/save", "/gw/%69nside/notify", "/gw/x/../inside/notify", "/gw/./chats", "/gw/chats/.", "/gw/chats/..", "//gw/chats", "/gw//chats", "/gw/chats//", "/gw\\chats", "/gw/file/a%5cb.png", "/gw/file/a%5Cb.png", "/gw/file/a%2fb.png", "/gw/file/a%2Fb.png",
        "/gw/file/x%00.png", "/gw/file/x%0a.png", "/gw/file/%2e%2e/uninstall", "/gw/file/%2E./uninstall", "/gw/file/a%2Epng", "/gw/file/a%2Db.png", "/gw/file/a%5Fb.png", "/gw/file/a%7Eb.png", "/gw/%2563hats", "/gw/%252e%252e/chats", "/gw/%25252e%25252e/chats", "/gw/%u0063hats", "/gw/%25u0063hats", "/gw/file/%zz.png", "/gw/file/%", "/gw/file/%4",
        "/gw/code/raw/../../uninstall", "/gw/code/raw/%2e%2e/%2E%2e/uninstall", "/gw/code/raw/x/..%2f..%2f..%2funinstall", "/gw/code/raw/..%5c..%5cuninstall", "/gw/voice-control/v1/chat/completions/../../../../llm/v1/chat/completions", "/api/v1/helper/../../../gw/status",
    ] { for (t, r) in &everybody { assert_eq!((code(go(&get(p), t, r)), code(go(&post(p), t, r)), code(go(&Ask { host: "evil.test", ..get(p) }, t, r))), (400, 400, 400), "{p}"); } }
    // What the page really asks for (fileUrl in core.js, rawUrl in code.js: encodeURIComponent, which leaves A-Z a-z 0-9 - _ . ! ~ * ' ( ) alone).
    for p in [
        "/", "/index.html", "/core.js", "/icon.svg", "/startup-1179x2556.png", "/gw/chats/c_Ab12", "/gw/chats/", "/gw/task/3f2504e0-4f89-11d3-9a0c-0305e82c3301", "/sdcpp/v1/jobs/j_12/cancel", "/api/v1/downloads/d_1a2b/go-on", "/gw/voice-control/v1/chat/completions",
        "/gw/file/2026-12/a%20b.png", "/gw/file/2026-12/K%C3%BCche%20am%20See.png", "/gw/file/2026-12/v1.2.final.png", "/gw/file/.thumbs/x.svg", "/gw/file/2026-12/50%25.png", "/gw/file/2026-12/50%25%20off.png", "/gw/file/2026-12/50%25up.png", "/gw/file/2026-12/a%2520b.png", "/gw/file/2026-12/it's%20(1)~!*.png", "/gw/file/2026-12/a%26b%3Dc%23d%2Be%3F.png", "/gw/file/2026-12/%E6%98%9F.png", "/gw/file/2026-12/...png",
        "/gw/code/raw/My%20App/src/..hidden/app.js", "/gw/code/raw/My%20App/img//logo.png", "/gw/code/raw/caf\u{e9}/a.js", "/gw/code/raw/x/[id]/page.tsx", "/gw/code/raw/x/%5Bid%5D/page.tsx", "/gw/code/raw/x/@scope/a,b;c=1.js",
    ] { assert_eq!(code(go(&get(p), &user(OWN), &rules())), 200, "{p}"); }
}
#[test]
fn what_only_the_owner_may_do() {
    for p in ["/gw/models", "/gw/models/delete", "/GW/Models/x", "/gw/%6dodels/x", "/gw//models/x", "/gw/./models/x", "/gw/a/../models/x", "/gw%2fmodels%2fx", "/gw/a/%2E%2e/models/x", "\\gw\\models\\x", "/gw/picker/install", "/gw/install", "/gw/setup/remove", "/GW/Setup/Remove", "/api/v1/downloads/d_1/stop", "/api/v1/models/open", "/api/v1/network", "/gw/%zz"] {
        assert!(owners_only("POST", p) && owners_only("DELETE", p), "{p}");
        assert!(!owners_only("GET", p), "{p}: reading is another thing");
    }
    for p in ["/gw/modelsx", "/gw/setup", "/gw/chats", "/gw/models/../chats", "/sdcpp/v1/img_gen", "/api/v1/jobs", "/"] { assert!(!owners_only("POST", p), "{p}"); }
    assert!(owners_only("GET", "/api/v1/connections"));
    let r = Rules { tailnet_owner: "me@example.test".into(), tailnet_allowed: vec!["friend@example.test".into()], ..rules() };
    let t = |l: &str| Caller::Tailnet { login: l.into() };
    assert!(Caller::Owner.owns(&r) && t("me@example.test").owns(&r) && !t("me@example.test").here());
    for c in [t("friend@example.test"), t(""), Caller::Agent, Caller::Other, Caller::Helper { id: "x".into() }] { assert!(!c.owns(&r) && !c.here(), "{c:?}"); }
    assert!(!t("").owns(&Rules { tailnet_owner: String::new(), ..r }), "nobody is signed in to Tailscale here");
}
