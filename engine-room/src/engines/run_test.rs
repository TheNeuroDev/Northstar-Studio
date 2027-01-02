//! Real programs (examples/stand_in.rs), started and ended for real.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::{*, super::{Need, card, spec}};
use hyper_util::rt::TokioExecutor;
use serde_json::json;

pub use super::super::made_up::{Root, root};
pub fn http() -> Http { let mut c = HttpConnector::new(); c.set_nodelay(true); Client::builder(TokioExecutor::new()).build(c) }
pub fn no_card() -> card::Card { card::choose(&[], &[card::Nv { uuid: "GPU-1".into(), name: "Made up".into(), memory: 1 << 33 }], "", "") }
fn specs(r: &Root, n: &Need) -> spec::Told<Vec<Spec>> { spec::of(&r.0, &no_card(), n) }
async fn go(r: &Root, n: &Need) -> Result<Running, String> { start(&specs(r, n)?[0], &http(), &CancellationToken::new()).await }
fn alive(at: &At) -> bool { std::net::TcpStream::connect(("127.0.0.1", at.port)).is_ok() }

#[tokio::test(flavor = "multi_thread")]
async fn every_engine_starts_with_its_own_port_and_key_and_ends_whole() {
    let r = root();
    r.do_this(&json!({ "child": true }));
    let mut all = Vec::new();
    for n in [Need::Chat, Need::Image("fast".into()), Need::Voice, Need::Music] { all.push(go(&r, &n).await.unwrap()); }
    let mut ports: Vec<u16> = all.iter().map(|a| a.at.port).collect();
    ports.dedup();
    assert_eq!((ports.len(), all.iter().map(|a| &a.at.key).collect::<std::collections::HashSet<_>>().len()), (4, 4));
    let wait = Duration::from_secs(5);
    for a in all {
        let stranger = At { key: "guess".into(), ..a.at.clone() };
        let path = if a.name == "llm" { "/slots" } else { "/voices" };
        // The image engine that Northstar is tied to (master-1117) knows no key: only its port is not known to others.
        assert_eq!(stranger.ask(Method::GET, path, None, wait).await.unwrap().0 == 401, a.name != "image", "{}", a.name);
        assert!(!a.pids().is_empty());
        let at = a.at.clone();
        a.stop().await.unwrap();
        assert!(!alive(&at));
    }
    #[cfg(target_os = "linux")]
    for d in std::fs::read_dir("/proc").unwrap().flatten() { let c = std::fs::read(d.path().join("cmdline")).unwrap_or_default(); let c = String::from_utf8_lossy(&c); assert!(!c.contains(r.0.to_str().unwrap()), "left behind: {c}"); }
}
/// Windows gives process numbers again, so a folder that an earlier run could not remove may have the very name a test would take.
#[test]
fn a_test_never_takes_over_the_folder_of_another() {
    let left: Vec<_> = (0..300).map(|n| std::env::temp_dir().join(format!("ns-room-{}-{n}", std::process::id()))).filter(|d| std::fs::create_dir(d).is_ok()).collect();
    for d in &left { let home = d.join("Engine/llama.cpp"); std::fs::create_dir_all(&home).unwrap(); std::fs::write(home.join("stand-in.log"), "llama-server 1 starts\nllama-server 2 starts\n").unwrap(); }
    let r = root();
    let (log, old) = (r.log(), left.contains(&r.0.parent().unwrap().to_path_buf()));
    drop(r);
    for d in left { let _ = std::fs::remove_dir_all(d); }
    assert!(log.is_empty() && !old, "{log:?}");
}
/// An engine takes a moment to listen: until then its port looks free to whoever asks next.
#[tokio::test(flavor = "multi_thread")]
async fn two_that_start_at_once_never_get_the_same_port() {
    let asked: Vec<_> = (0..400).map(|_| tokio::spawn(free_port())).collect();
    let mut got = std::collections::HashSet::new();
    for a in asked { let p = a.await.unwrap().unwrap(); assert!(got.insert(p), "{p} twice"); }
}
#[tokio::test(flavor = "multi_thread")]
async fn a_model_that_cant_load_says_why() {
    let r = root();
    for (engine_says, we_say) in [("ggml_vulkan: Device memory allocation failed: ErrorOutOfDeviceMemory", "too big for the memory"), ("error loading model architecture: unknown model architecture: 'made-up'", "newer than the engine"), ("tensor 'x' data is not within the file bounds, model is corrupted or incomplete", "not whole"), ("error: something new", "Last error: load: error: something new"), ("goodbye", "without an error message")] {
        r.do_this(&json!({ "refuse": engine_says }));
        let e = go(&r, &Need::Chat).await.err().unwrap();
        assert!(e.contains(we_say), "{engine_says}: {e}");
    }
    r.do_this(&json!({ "load_ms": 60_000, "die": "load" }));
    assert!(go(&r, &Need::Chat).await.err().unwrap().contains("made up trouble during load"));
}
#[tokio::test(flavor = "multi_thread")]
async fn what_it_was_asked_for_is_in_no_log() {
    let r = root();
    r.do_this(&json!({ "blurts": "my secret PLANTED sentence", "words": 5, "die": "answer" }));
    let a = go(&r, &Need::Chat).await.unwrap();
    let _ = a.at.ask(Method::POST, "/v1/chat/completions", Some(&json!({ "stream": true })), Duration::from_secs(5)).await;
    let mut e = a.ended.clone();
    tokio::time::timeout(Duration::from_secs(8), e.wait_for(Option::is_some)).await.unwrap().unwrap();
    let t = std::fs::read_to_string(r.0.join("logs/llama-server.log")).unwrap();
    assert!(t.contains("ValueError") && !t.contains("PLANTED"), "{t}");
    assert!(a.why().contains("made up trouble during answer"), "the page still hears its last words: {}", a.why());
}
#[tokio::test(flavor = "multi_thread")]
async fn what_is_missing_is_said_before_anything_starts() {
    let r = root();
    let why = |n: &Need| specs(&r, n).err().unwrap_or_else(|| "nothing".into());
    let gone = |f: &str| std::fs::remove_file(r.0.join(f)).unwrap();
    gone("models/chat.gguf");
    assert!(why(&Need::Chat).contains("model's file is missing"), "{}", why(&Need::Chat));
    r.write("models/big-00001-of-00003.gguf", "x");
    r.write("models/big-00002-of-00003.gguf", "x");
    r.set("chat-model.json", &json!({ "gguf": "models/big-00001-of-00003.gguf" }));
    assert!(why(&Need::Chat).contains("big-00003-of-00003.gguf"), "{}", why(&Need::Chat));
    r.set("chat-model.json", &json!({}));
    assert!(why(&Need::Chat).contains("No model is picked"));
    assert!(why(&Need::Freefall).contains("No model is picked"));
    r.write("config/chat-model.json", "{broken");
    assert!(why(&Need::Chat).contains("config\\chat-model.json can't be read"));
    assert_eq!(why(&Need::Code), "nothing", "a slip in Chat's file doesn't take Code down");
    gone("image-models/fine.gguf");
    assert!(why(&Need::Image("fine".into())).contains("A file of FINE is missing"));
    r.write("image-models/fine.gguf.part", "x");
    assert!(why(&Need::Image("fine".into())).contains("still downloading"));
    assert_eq!(why(&Need::Image("fast".into())), "nothing", "a file that was copied in by hand needs no .done");
    std::fs::remove_dir_all(r.0.join("audio/voice")).unwrap();
    assert!(why(&Need::Voice).starts_with("Voice isn't added yet") && why(&Need::Talk).starts_with("Voice isn't added yet"));
    std::fs::remove_dir_all(r.0.join("sd")).unwrap();
    assert!(why(&Need::Image("fast".into())).starts_with("Image and video isn't added yet"));
    let amd = card::choose(&[], &[], "amd", "");
    assert!(spec::of(&r.0, &amd, &Need::Music).err().unwrap().contains("AMD"));
    assert!(spec::of(&r.0, &amd, &Need::Code).err().unwrap().contains("llama.cpp-vulkan"));
}
#[test]
fn what_the_engines_are_told() {
    let r = root();
    let args = |n: &Need| specs(&r, n).unwrap().last().unwrap().args.join(" ");
    let (chat, code) = (args(&Need::Chat), args(&Need::Code));
    assert!(chat.contains("-ngl 99 --n-cpu-moe 0") && !chat.contains("--temp") && chat.contains("-a northstar-chat "), "{chat}");
    assert!(chat.ends_with("--host 0.0.0.0 --host 127.0.0.1 --port {port}"), "extra_args can't open it to the network: {chat}");
    assert!(!code.contains("-ngl") && code.contains("--temp 0.6") && code.contains("-c 40000") && code.contains("--offline"), "{code}");
    assert!(!args(&Need::Talk).contains("-ngl"));
    assert_eq!(specs(&r, &Need::Talk).unwrap().iter().map(|s| s.name).collect::<Vec<_>>(), ["voice", "llm"]);
    // The same model for both: nothing to load between them.
    r.set("code-model.json", &json!({ "name": "Another name", "gguf": r.0.join("models/chat.gguf"), "extra_args": "--host 0.0.0.0" }));
    assert!(args(&Need::Code).contains("-a northstar-chat,northstar-code"));
    assert_eq!(spec::same(&specs(&r, &Need::Chat).unwrap()), spec::same(&specs(&r, &Need::Code).unwrap()));
    // Guidance 1.0 only for a model that the engine gets at its start (review problem 118).
    assert!(!args(&Need::Image("fine".into())).contains("cfg-scale"));
    r.set("models.json", &json!({ "preload": { "diffusion_model": "fast.gguf" }, "profiles": { "fine": { "recipe": "x", "models": {} } } }));
    let (start, list) = (args(&Need::Image("turbo".into())), args(&Need::Image("fine".into())));
    assert!(start.contains("--cfg-scale 1.0") && start.contains("fast.gguf") && !list.contains("cfg-scale") && !list.contains("fast.gguf"), "{start} / {list}");
    assert_ne!(specs(&r, &Need::Image("turbo".into())).unwrap()[0].same, specs(&r, &Need::Image("fine".into())).unwrap()[0].same);
    assert_eq!(spec::split(r#" --a "b c"  -d"" "" x\y "#), ["--a", "b c", "-d", "", "x\\y"]);
    let none = card::choose(&[], &[], "none", "");
    assert!(spec::of(&r.0, &none, &Need::Chat).unwrap()[0].args.join(" ").contains("--device none"));
}
#[tokio::test(flavor = "multi_thread")]
async fn a_load_can_be_called_off_and_nothing_stays() {
    let r = root();
    r.do_this(&json!({ "load_ms": 60_000, "child": true }));
    let (stop, s) = (CancellationToken::new(), specs(&r, &Need::Chat).unwrap());
    let (s2, h) = (stop.clone(), http());
    tokio::spawn(async move { tokio::time::sleep(Duration::from_millis(400)).await; s2.cancel(); });
    let t = Instant::now();
    assert_eq!(start(&s[0], &h, &stop).await.err().unwrap(), CALLED_OFF);
    assert!(t.elapsed() < Duration::from_secs(5));
}
#[tokio::test(flavor = "multi_thread")]
async fn it_says_when_an_engine_ends_by_itself_and_only_ends_its_own() {
    let r = root();
    // Somebody else's llama-server: the same program with the same name, started by another hand.
    let (other, said) = (free_port().await.unwrap(), r.0.join("theirs.txt"));
    let mut theirs = std::process::Command::new(r.0.join("llama.cpp").join(format!("llama-server{}", std::env::consts::EXE_SUFFIX))).args(["-m", "x", "--port", &other.to_string()]).stdout(std::fs::File::create(&said).unwrap()).spawn().unwrap();
    let begun = Instant::now();
    while std::net::TcpStream::connect(("127.0.0.1", other)).is_err() { assert!(theirs.try_wait().unwrap().is_none() && begun.elapsed() < Duration::from_secs(20), "theirs never listened: {}", tail(&said)); tokio::time::sleep(Duration::from_millis(50)).await; }
    let mut a = go(&r, &Need::Chat).await.unwrap();
    a.group.end(); // from outside: Task Manager
    tokio::time::timeout(Duration::from_secs(5), a.ended.wait_for(Option::is_some)).await.unwrap().unwrap();
    assert!(a.why().contains("stopped unexpectedly"), "{}", a.why());
    a.stop().await.unwrap();
    let b = go(&r, &Need::Chat).await.unwrap();
    b.stop().await.unwrap();
    assert!(theirs.try_wait().unwrap().is_none(), "somebody else's program was ended: {}", tail(&said));
    theirs.kill().unwrap();
    theirs.wait().unwrap();
}
#[tokio::test(flavor = "multi_thread")]
async fn a_port_that_was_taken_meanwhile_and_an_engine_that_never_gets_ready() {
    let r = root();
    r.do_this(&json!({ "taken": true }));
    let a = go(&r, &Need::Chat).await.unwrap();
    assert!(alive(&a.at) && r.log().iter().filter(|l| l.contains(" starts ")).count() == 2, "once more, with another port: {:?}", r.log());
    a.stop().await.unwrap();
    r.do_this(&json!({ "load_ms": 60_000 }));
    let mut s = specs(&r, &Need::Chat).unwrap().remove(0);
    s.within = Duration::from_secs(1);
    let why = tokio::time::timeout(Duration::from_secs(20), start(&s, &http(), &CancellationToken::new())).await.expect("it is not waited for without end").err().unwrap();
    assert!(why.contains("not ready after"), "{why}");
}
