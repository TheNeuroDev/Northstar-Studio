//! A made-up tailscale program for tests\remote.rs. What it says and what is shared lies in `tailscale.json` beside it, read again each time:
//!   { "status": {...}, "serve": {...}, "consent": true, "signed": false, "plain": true, "refuse": "words", "hang": "status" }
//! `up` shows a link and waits for "signed". `serve` with "consent" shows one and waits until that is gone. "plain": it doesn't know --unattended.
//! Every call is a line in `tailscale.log`. (Not part of Northstar: `cargo build` leaves it out.)
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
use serde_json::{Value, json};
use std::{io::Write, path::PathBuf, process::exit, time::Duration};

fn home() -> PathBuf { std::env::current_exe().unwrap().parent().unwrap().to_path_buf() }
fn read() -> Value { for _ in 0..50 { if let Some(v) = std::fs::read(home().join("tailscale.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()) { return v; } std::thread::sleep(Duration::from_millis(5)); } json!({}) }
fn write(v: &Value) { let half = home().join(format!("half-{}", std::process::id())); std::fs::write(&half, v.to_string()).unwrap(); let to = home().join("tailscale.json"); for wait in [5, 20, 100, 300] { if std::fs::rename(&half, &to).is_ok() { return; } std::thread::sleep(Duration::from_millis(wait)); } panic!("tailscale.json is in use"); }
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let l = a.join(" ");
    std::fs::OpenOptions::new().create(true).append(true).open(home().join("tailscale.log")).unwrap().write_all(format!("{l}\n").as_bytes()).unwrap();
    let v = read();
    if v["hang"].as_str().is_some_and(|h| l.starts_with(h)) { std::thread::sleep(Duration::from_secs(600)); }
    if let Some(t) = v["refuse"].as_str() { eprintln!("{t}"); exit(1); }
    match l.as_str() {
        "status --json" => println!("{}", v["status"]),
        "serve status --json" => println!("{}", v["serve"]),
        "up --json" | "up --json --unattended" => {
            if l.ends_with("unattended") && v["plain"] == true { eprintln!("flag provided but not defined: -unattended"); exit(2); }
            println!("{{\n  \"AuthURL\": \"https://login.tailscale.com/a/0123456789ab\",\n  \"BackendState\": \"NeedsLogin\"\n}}");
            while read()["signed"] != true { std::thread::sleep(Duration::from_millis(20)); }
            let mut v = read();
            v["status"]["BackendState"] = "Running".into();
            write(&v);
            println!("{{ \"BackendState\": \"Running\" }}");
        }
        _ if a[0] == "serve" => {
            let port = a.iter().find_map(|x| x.strip_prefix("--https=")).unwrap().to_string();
            let name = format!("{}:{port}", v["status"]["Self"]["DNSName"].as_str().unwrap().trim_end_matches('.'));
            if a.last().unwrap() == "off" {
                let mut v = read();
                let serve = v["serve"].as_object_mut().unwrap();
                if a.iter().any(|x| x == "--set-path=/") { serve["Web"][&name]["Handlers"].as_object_mut().unwrap().remove("/"); } else { serve["Web"].as_object_mut().unwrap().remove(&name); serve["TCP"].as_object_mut().unwrap().remove(&port); }
                return write(&v);
            }
            if v["consent"] == true {
                println!("\nServe is not enabled on your tailnet.\nTo enable, visit:\n\n         https://login.tailscale.com/f/serve?node=n0123\n");
                while read()["consent"] == true { std::thread::sleep(Duration::from_millis(20)); }
            }
            let mut v = read();
            v["serve"]["TCP"][&port] = json!({ "HTTPS": true });
            v["serve"]["Web"][&name]["Handlers"]["/"] = json!({ "Proxy": a.last().unwrap() });
            write(&v);
            println!("Available within your tailnet:\n\nhttps://{name}/");
        }
        _ => { eprintln!("what is {l}?"); exit(2); }
    }
}
