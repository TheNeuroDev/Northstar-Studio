#![allow(clippy::unwrap_used, clippy::indexing_slicing)]
use super::*;
#[path = "made_phone.rs"]
mod made_phone;
use made_phone::Phone;

fn b(t: &str) -> Vec<u8> { B64.decode(t).unwrap() }
/// The examples that the standards themselves give: RFC 8188 section 3.1, RFC 8291 section 5 and appendix A.
#[test]
fn the_examples_of_the_standards() {
    let salt = |t: &str| <[u8; 16]>::try_from(b(t)).unwrap();
    assert_eq!(B64.encode(seal(&b("yqdlZ-tYemfogSmv7Ws5PQ"), &salt("I1BsxtFttlv3u_Oo94xnmw"), b"", b"I am the walrus").unwrap()), "I1BsxtFttlv3u_Oo94xnmwAAEAAA-NAVub2qFgBEuQKRapoZu-IxkIva3MEB1PD-ly8Thjg");
    let (ours, device) = (b("BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8"), b("BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4"));
    let k = shared(&b("kyrL1jIIOHEzg3sM2ZWRHDRB62YACZhhSlknJ672kSs"), &b("BTBZMqHH6r4Tts7J_aSIgg"), &device, &ours).unwrap();
    assert_eq!(B64.encode(k), "S4lYMb_L0FxCeq0WhDx813KgSYqU26kOyzWUdsXYyrg");
    assert_eq!(B64.encode(seal(&k, &salt("DGv6ra1nlYgDCS1FRnbzlw"), &ours, b"When I grow up, I want to be a watermelon").unwrap()),
        "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN");
}
#[test]
fn only_the_device_it_is_for_can_open_it() {
    let (a, other) = (Phone::new(""), Phone::new(""));
    let text = "A picture is ready: a made-up title with ü and 🎈";
    let made = |p: &Phone| encrypt(&B64.encode(&p.public), &B64.encode(p.auth), text.as_bytes()).unwrap();
    let (one, two) = (made(&a), made(&a));
    assert!(one != two && one[21..86] != two[21..86], "a new key for every message");
    assert_eq!((a.open(&one).unwrap(), a.open(&two).unwrap(), other.open(&one)), (text.as_bytes().to_vec(), text.as_bytes().to_vec(), None));
    assert!(!one.windows(9).any(|w| w == b"A picture"));
    let mut bad = one; *bad.last_mut().unwrap() ^= 1;
    assert_eq!(a.open(&bad), None);
    for (k, auth) in [(String::new(), B64.encode(a.auth)), (B64.encode([4u8; 65]), B64.encode(a.auth)), (B64.encode(&a.public), B64.encode(b"short")), ("not base64!".into(), B64.encode(a.auth))] { assert!(encrypt(&k, &auth, b"x").is_none()); }
}
#[test]
fn the_signature_is_northstars() {
    let root = std::env::temp_dir().join(format!("ns-push-{}", std::process::id()));
    let (k, new) = signer(&root).unwrap();
    assert!(new);
    let (again, new) = signer(&root).unwrap();
    assert!(!new && again.public_key().as_ref() == k.public_key().as_ref() && k.public_key().as_ref().len() == 65);
    let s = signed(&k, "https://web.push.apple.com", 1_800_000_000).unwrap();
    let (t, key) = s.strip_prefix("vapid t=").unwrap().split_once(", k=").unwrap();
    let (said, sign) = t.rsplit_once('.').unwrap();
    signature::UnparsedPublicKey::new(&signature::ECDSA_P256_SHA256_FIXED, b(key)).verify(said.as_bytes(), &b(sign)).unwrap();
    let (head, claims) = said.split_once('.').unwrap();
    let v: Value = serde_json::from_slice(&b(claims)).unwrap();
    assert_eq!((b(head), &v["aud"], &v["exp"]), (br#"{"typ":"JWT","alg":"ES256"}"#.to_vec(), &json!("https://web.push.apple.com"), &json!(1_800_000_000)));
    assert!(v["sub"].as_str().unwrap().starts_with("https://"));
    std::fs::write(root.join(KEY), "broken").unwrap();
    assert!(signer(&root).unwrap().1, "one that can't be read is made again");
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn only_push_services_we_know() {
    for (u, who) in [("https://web.push.apple.com/Qabc", Some("Apple")), ("https://fcm.googleapis.com/fcm/send/x:y", Some("Google")), ("https://updates.push.services.mozilla.com/wpush/v2/x", Some("Mozilla")), ("https://wns2-am3p.notify.windows.com/w/?token=x", Some("Microsoft")),
        ("http://web.push.apple.com/x", None), ("https://web.push.apple.com.evil.example/x", None), ("https://web.push.apple.com@evil.example/x", None), (concat!("https://me:pw", "@web.push.apple.com/x"), None), ("https://web.push.apple.com:8443/x", None), ("https://notify.windows.com/x", None), ("https://evilnotify.windows.com/x", None), ("https://192.168.1.2/x", None), ("https://127.0.0.1/x", None), ("https://push.example/x", None), ("", None)] { assert_eq!(carrier(u).map(|c| c.0), who, "{u}"); }
    assert!(carrier(&format!("https://web.push.apple.com/{}", "a".repeat(2000))).is_none());
}
/// A moment of today, at this time on this computer's clock.
fn today(h: i64, m: i64) -> i64 { let n = now(); let l = platform::local(n); n - i64::from(l.hour) * HOUR - i64::from(l.minute) * MINUTE - i64::from(l.second) * 1000 + h * HOUR + m * MINUTE }
/// The same answers as Test-QuietNow and Get-Notify (gw\notify.ps1).
#[test]
fn the_settings_of_todays_pings() {
    let q = |from: &str, to: &str, on: bool| Rules::of(&json!({ "quiet": { "on": on, "from": from, "to": to } }));
    let r = q("22:00", "07:00", true);
    assert_eq!([(23, 30), (6, 59), (22, 0), (7, 0), (12, 0)].map(|(h, m)| r.quiet(today(h, m))), [true, true, true, false, false]);
    assert!(q("13:00", "14:00", true).quiet(today(13, 30)) && !q("13:00", "14:00", false).quiet(today(13, 30)) && !q("13:00", "13:00", true).quiet(today(13, 0)) && !q("x", "14:00", true).quiet(today(13, 0)));
    let r = Rules::of(&Value::Null);
    assert!(!r.quiet(today(23, 0)) && !r.details && r.off.is_empty(), "without a file: every kind, no names, no quiet hours");
    assert!(!Rules::of(&json!({ "details": true })).details && Rules::of(&json!({ "details": true, "detailsSet": true })).details);
    assert_eq!(Rules::of(&json!({ "types": { "studio": false, "codeAsk": true } })).off, ["studio"]);
}
fn quiet() -> Rules { Rules::of(&json!({ "quiet": { "on": true, "from": "22:00", "to": "07:00" } })) }
#[test]
fn fifty_over_three_days_and_none_at_night() {
    let from = today(16, 20);
    let t = Trial::new(&Device::default(), from, &quiet());
    assert_eq!((t.shots.len(), t.shots[0].at), (50, from));
    assert!(t.shots.iter().all(|s| !quiet().quiet(s.at)) && t.shots.windows(2).all(|w| w[1].at - w[0].at >= 30 * MINUTE) && t.shots[49].at - from > 60 * HOUR && t.shots[49].at - from < TRIAL);
    assert_eq!(Trial::new(&Device::default(), from, &Rules::of(&json!({ "quiet": { "on": true, "from": "00:01", "to": "00:00" } }))).shots.len(), 50, "hardly any time left is no reason to stop");
}
#[test]
fn what_was_missed_comes_one_after_the_other() {
    let from = today(9, 0);
    let r = Rules::of(&Value::Null);
    let mut t = Trial::new(&Device::default(), from, &r);
    assert_eq!((t.wait(from - 5, &r), t.wait(from, &r)), (Some(5), Some(0)));
    t.shots[0].sent = from;
    let late = from + 30 * HOUR; // the computer was off
    assert_eq!(t.wait(late, &r), Some(0));
    t.shots[1].sent = late;
    assert_eq!((t.wait(late, &r), t.wait(today(23, 0) + 48 * HOUR, &quiet())), (Some(2 * MINUTE), Some(5 * MINUTE)), "never all at once, and never at night, whatever the plan was");
    t.stopped = late;
    assert_eq!(t.wait(late + HOUR, &r), None);
}
#[test]
fn the_result_is_plain() {
    let from = today(9, 0);
    let mut t = Trial::new(&Device { name: "iPhone".into(), ..Device::default() }, from, &Rules::of(&Value::Null));
    for s in &mut t.shots[..38] { s.sent = s.at; s.came = s.at + 900; }
    (t.shots[3].came, t.shots[5].came) = (0, t.shots[5].at + 4000);
    let end = t.shots[49].at;
    let v = t.view(t.shots[37].at + HOUR);
    assert_eq!((&v["sent"], &v["came"], &v["slowest"], &v["state"], &v["missing"][0]["n"], v["next"].is_number()), (&json!(38), &json!(37), &json!(4000), &json!("runs"), &json!(4), true));
    for s in &mut t.shots[38..] { s.sent = s.at; s.came = s.at + 900; }
    assert_eq!((&t.view(end + MINUTE)["state"], &t.view(end + 2 * HOUR)["state"]), (&json!("waits"), &json!("missing")));
    t.shots[3].came = t.shots[3].at + 5 * HOUR; // late, and it counts
    assert_eq!((&t.view(end + 2 * HOUR)["state"], &t.view(end)["slowest"], &t.view(end)["missing"]), (&json!("all"), &json!(5 * HOUR), &json!([])));
    let s = Store { devices: vec![Device { id: "a".into(), endpoint: "https://x".into(), key: "k".into(), auth: "s".into(), name: "n".into(), added: 1, ok: 2, came: 3, trouble: "t".into() }], trial: Some(t) };
    assert_eq!(Store::read(&serde_json::from_str(&s.write().to_string()).unwrap()), s, "what is written comes back");
}
/// A device's clock can be wrong, and it can report later than it got something.
#[test]
fn the_time_it_came() { assert_eq!([real(1500, 1000, 9000), real(500, 1000, 9000), real(99_000, 1000, 9000), real(0, 0, 9000)], [1500, 9000, 9000, 9000]); }
