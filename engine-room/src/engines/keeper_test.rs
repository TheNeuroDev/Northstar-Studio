//! The whole engine room with stand-in engines: every state of northstar/part-3/states.md, and every way to interrupt it.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::{*, run::tests::{Root, http, no_card, root}};
use crate::data::{jobs::State, tests::{Home, home}};
use axum::http::{Method, StatusCode};

struct Room { h: Home, r: Root, e: Arc<Engines>, heard: mpsc::UnboundedReceiver<Event> }
fn begin(h: Home, r: Root) -> Room { with_watts(h, r, None) }
fn with_watts(h: Home, r: Root, w: Option<power::Watts>) -> Room { let d = Arc::new(h.open()); let (e, heard) = Engines::start(r.0.clone(), d, http(), no_card(), w, None).unwrap(); Room { h, r, e, heard } }
fn room(does: Value) -> Room { let (h, r) = (home(), root()); r.do_this(&does); begin(h, r) }
fn id(n: u32) -> String { format!("j_{n:08}") }
fn image(p: &str) -> Need { Need::Image(p.into()) }
fn picture(n: u32) -> Value { json!({ "prompt": format!("made up {n}"), "width": 64, "height": 48, "seed": n, "batch_count": 1, "sample_params": { "sample_steps": 4 } }) }
impl Room {
    async fn ask(&self, n: u32, p: &str) { self.e.add(id(n), "img_gen", image(p), Map::new(), picture(n)).await.unwrap(); }
    async fn until(&self, what: &str, f: impl Fn(&Seen) -> bool) -> Arc<Seen> {
        let mut w = self.e.watch();
        let r = tokio::time::timeout(Duration::from_secs(20), w.wait_for(|s| f(s))).await;
        match r { Ok(r) => r.unwrap().clone(), Err(_) => { let s = self.e.now(); panic!("never: {what}. {:?} {:?} working {:?} trouble {:?} line {:?}\n{}", s.stage, s.loaded, s.working, s.trouble, s.line.iter().map(|j| (&j.id, j.state)).collect::<Vec<_>>(), self.r.log().join("\n")) } }
    }
    /// Asks until it is there.
    async fn gets(&self, need: Need) {
        for _ in 0..400 { if self.e.want(need.clone(), false, None).await == UseSay::Ready { return; } tokio::time::sleep(Duration::from_millis(50)).await; }
        panic!("never: {need:?}\n{}", self.r.log().join("\n"))
    }
    fn job(&self, n: u32) -> Job { self.e.data.job(&id(n)).unwrap().unwrap() }
    async fn ends(&self, n: u32) -> Job {
        for _ in 0..400 { let j = self.job(n); if !j.state.open() { return j; } tokio::time::sleep(Duration::from_millis(50)).await; }
        panic!("job {n} never ended: {:?}\n{}", self.job(n), self.r.log().join("\n"))
    }
    async fn runs(&self, n: u32) { self.until(&format!("job {n} runs"), |s| s.working.as_ref().is_some_and(|w| w.0 == id(n))).await; for _ in 0..100 { if self.job(n).state == State::Running && !self.e.progress.lock().unwrap().is_empty() { return; } tokio::time::sleep(Duration::from_millis(20)).await; } }
    async fn quiet(&self) { self.until("nothing left to do", |s| s.line.is_empty() && s.working.is_none() && !matches!(s.stage, Stage::Loading | Stage::Stopping)).await; }
    fn entries(&self) -> Vec<Value> { self.e.data.gallery().unwrap().iter().map(|t| serde_json::from_str(t).unwrap()).collect() }
    fn did(&self, what: &str) -> usize { self.r.log().iter().filter(|l| l.contains(what)).count() }
    fn events(&mut self) -> Vec<String> { let mut l = Vec::new(); while let Ok(e) = self.heard.try_recv() { l.push(match e { Event::Made(j) => format!("made {}", j.id), Event::Failed(j, w) => format!("failed {}: {w}", j.id), Event::LetGo => "let go".into() }); } l }
}
/// The names of the engines that run right now, seen from outside.
#[cfg(target_os = "linux")]
fn alive(r: &Root) -> Vec<String> {
    let mut l: Vec<String> = std::fs::read_dir("/proc").unwrap().flatten().filter_map(|d| { let c = std::fs::read(d.path().join("cmdline")).ok()?; let first = String::from_utf8_lossy(c.split(|b| *b == 0).next()?).into_owned(); Some(first.strip_prefix(r.0.to_str()?)?.trim_matches('/').split('/').next()?.to_string()) }).collect();
    l.sort();
    l.dedup();
    l
}

#[tokio::test(flavor = "multi_thread")]
async fn all_kinds_of_work_one_after_the_other_whoever_asks() {
    let mut m = room(json!({ "job_ms": 150 }));
    m.h.write("Studio/2026-12/old.png", "an old picture");
    #[cfg(target_os = "linux")]
    let both = { let (p, t) = (Arc::new(Mutex::new(Vec::<String>::new())), m.r.0.clone()); let q = p.clone(); std::thread::spawn(move || { let r = std::mem::ManuallyDrop::new(Root(t)); while Arc::strong_count(&q) > 1 { let a = alive(&r); if a.len() > 1 { q.lock().unwrap().push(a.join("+")); } std::thread::sleep(Duration::from_millis(3)); } }); p };
    let meta = |v: Value| { let mut o = Map::new(); o.insert("meta".into(), v); o };
    // Six devices press at the same moment.
    let e = &m.e;
    let (a, b, c, d, f, g) = tokio::join!(
        e.add(id(1), "img_gen", image("fast"), meta(json!({ "model": "Fast", "mode": "edit", "parent": "p1" })), json!({ "prompt": "one", "width": 64, "height": 48, "seed": "77", "batch_count": 3, "sample_params": { "sample_steps": 4 } })),
        e.add(id(2), "vid_gen", image("video"), Map::new(), json!({ "prompt": "two", "width": 64, "height": 48, "sample_params": { "sample_steps": 4 } })),
        e.add(id(3), "upscale", image(""), Map::new(), json!({ "source": { "id": "x-0", "file": "2026-12/old.png", "prompt": "old", "seed": "5" }, "repeats": 2, "upscaler": "up4" })),
        e.add(id(4), "voice", Need::Voice, Map::new(), json!({ "text": "hello", "voice": "" })),
        e.add(id(5), "music", Need::Music, Map::new(), json!({ "body": { "prompt": "calm", "lyrics": "", "audio_duration": 12.0 }, "write_lyrics": true })),
        e.add(id(6), "img_gen", image("fine"), Map::new(), picture(6)));
    for r in [a, b, c, d, f, g] { r.unwrap(); }
    for n in 1..=6 { let j = m.ends(n).await; assert_eq!((j.state, j.text("why")), (State::Done, ""), "{n}"); }
    let all = m.entries();
    let of = |n: u32| all.iter().filter(|e| e["job"] == id(n)).collect::<Vec<_>>();
    assert_eq!((1..=6).map(|n| of(n).len()).collect::<Vec<_>>(), [3, 1, 1, 1, 1, 1]);
    for e in &all { let b = std::fs::read(m.h.0.join("Studio").join(e["file"].as_str().unwrap())).unwrap(); assert_eq!((b.len() as u64, e["ms"].as_i64().unwrap() > 0), (e["bytes"].as_u64().unwrap(), true), "{e}"); }
    let one = of(1).into_iter().find(|e| e["id"] == format!("{}-0", id(1))).unwrap();
    assert_eq!((&one["prompt"], &one["model"], &one["mode"], &one["parent"], &one["kind"], &one["width"], &one["steps"]), (&json!("one"), &json!("Fast"), &json!("edit"), &json!("p1"), &json!("image"), &json!(64), &json!(4)));
    assert!(m.h.0.join("Studio").join(one["thumb"].as_str().unwrap()).is_file());
    assert_eq!((&of(2)[0]["model"], &of(2)[0]["mime"], &of(2)[0]["duration"]), (&json!("FILM"), &json!("video/webm"), &json!(2.06)), "the model that made it, not a fixed name (review problem 233)");
    assert_eq!((&of(3)[0]["mode"], &of(3)[0]["model"], &of(3)[0]["parent"]), (&json!("upscale"), &json!("up4 8x"), &json!("x-0")));
    assert_eq!((&of(4)[0]["voice"], &of(4)[0]["model"]), (&json!("Default"), &json!("Chatterbox Turbo")));
    assert_eq!((&of(5)[0]["prompt"], &of(5)[0]["lyrics"], &of(5)[0]["duration"], &of(5)[0]["seed"]), (&json!("calm"), &json!("la la"), &json!(12.0), &json!("5")));
    m.quiet().await; // the store has it a moment before the others hear of it
    assert_eq!(m.events().iter().filter(|e| e.starts_with("made")).count(), 6);
    #[cfg(target_os = "linux")]
    assert!(both.lock().unwrap().is_empty(), "two engines at once: {:?}", both.lock().unwrap());
}
#[tokio::test(flavor = "multi_thread")]
async fn the_same_ask_twice_is_made_once() {
    let m = room(json!({}));
    for _ in 0..3 { m.ask(1, "fast").await; }
    m.ends(1).await;
    m.ask(1, "fast").await;
    m.quiet().await;
    assert_eq!((m.entries().len(), m.did("makes")), (1, 1));
    // The next one with the same model starts no engine and loads nothing.
    m.ask(2, "fast").await;
    m.ends(2).await;
    assert_eq!((m.did("starts"), m.did("loads")), (1, 1));
    m.ask(3, "fine").await;
    m.ends(3).await;
    assert_eq!((m.did("starts"), m.did("loads")), (1, 2), "another picture model needs no new engine");
}
#[tokio::test(flavor = "multi_thread")]
async fn a_job_that_goes_wrong_says_why_and_the_next_one_goes_on() {
    // What the engine does, and what the person reads.
    for (does, says) in [
        (json!({ "die": "job", "job_ms": 5000 }), "stopped unexpectedly"),
        (json!({ "fail": "ggml: failed to allocate buffer" }), "more memory than the graphics card has"),
        (json!({ "fail": "something new" }), "The image engine reported: something new"),
        (json!({ "refuse": "unknown model architecture: 'x'" }), "newer than the engine"),
        (json!({ "model": "no such recipe" }), "no such recipe"),
    ] {
        let mut m = room(does.clone());
        m.ask(1, "fast").await;
        let j = m.ends(1).await;
        assert_eq!(j.state, State::Failed, "{does}");
        assert!(j.text("why").contains(says), "{does}: {}", j.text("why"));
        assert!(!crate::log::kind(j.text("why")).contains("something new"), "the engine's own words stay out of the log: {}", j.text("why"));
        m.r.do_this(&json!({}));
        m.ask(2, "fast").await;
        assert_eq!(m.ends(2).await.state, State::Done, "{does}");
        m.quiet().await;
        assert_eq!(m.entries().len(), 1);
        let l = m.events();
        assert!(l.len() == 2 && l[0].starts_with("failed j_00000001") && l[1] == "made j_00000002", "{l:?}");
    }
    let m = room(json!({}));
    m.e.add(id(1), "img_gen", image("fast"), Map::new(), json!({ "prompt": "refuse me" })).await.unwrap();
    m.e.add(id(2), "upscale", image(""), Map::new(), json!({ "source": { "file": "2026-12/gone.png" } })).await.unwrap();
    m.e.add(id(3), "upscale", image(""), Map::new(), json!({ "source": { "file": "../../secrets/key.txt" } })).await.unwrap();
    m.e.add(id(4), "img_gen", image("not in the list"), Map::new(), picture(4)).await.unwrap();
    for (n, says) in [(1, "multiple of 64"), (2, "no longer exists"), (3, "not in your Studio folder")] { assert!(m.ends(n).await.text("why").contains(says), "{n}: {}", m.job(n).text("why")); }
    // No such model and nothing given at the start: the engine has nothing to work with.
    assert!(!m.ends(4).await.state.open());
}
#[tokio::test(flavor = "multi_thread")]
async fn an_engine_that_hangs_is_started_again() {
    let m = room(json!({ "job_ms": 3000 }));
    m.ask(1, "fast").await;
    m.runs(1).await;
    m.r.do_this(&json!({ "hang": true }));
    let j = m.ends(1).await;
    assert!(j.state == State::Failed && j.text("why").contains("stopped answering"), "{j:?}");
    m.r.do_this(&json!({}));
    m.ask(2, "fast").await;
    assert_eq!(m.ends(2).await.state, State::Done);
    // Idle and hanging: seen without a job, and Chat's "Try again" helps (review problem 231).
    m.e.want(Need::Chat, false, None).await;
    m.until("Chat is ready", |s| s.stage == Stage::Ready && s.loaded == Some(Need::Chat)).await;
    let was = m.e.now().at["llm"].port;
    m.r.do_this(&json!({ "hang": true }));
    m.until("it is seen", |s| s.stage == Stage::Stuck).await;
    m.r.do_this(&json!({}));
    // What hung comes back to life here, so its next look may say so. Asking again must work either way.
    m.e.want(Need::Chat, false, None).await;
    let s = m.until("Chat is ready again", |s| s.stage == Stage::Ready).await;
    assert!(s.at["llm"].port != was || s.at["llm"].ask(Method::GET, "/health", None, Duration::from_secs(2)).await.is_ok());
}
#[tokio::test(flavor = "multi_thread")]
async fn stop_in_every_state() {
    let m = room(json!({ "job_ms": 3000, "load_ms": 1500 }));
    for n in 1..=3 { m.ask(n, "fast").await; }
    m.until("it loads", |s| s.stage == Stage::Loading).await;
    assert!(m.e.stop_job(id(3)).await.unwrap(), "waiting");
    assert!(m.e.stop_job(id(1)).await.unwrap(), "loading");
    assert_eq!((m.job(1).state, m.job(3).state), (State::Stopped, State::Stopped));
    m.runs(2).await;
    assert!(m.e.stop_job(id(2)).await.unwrap(), "running");
    assert_eq!(m.ends(2).await.state, State::Stopped);
    m.quiet().await;
    assert_eq!((m.entries().len(), m.did("stops the job"), m.did("makes \"made up 1\"")), (0, 1, 0));
    assert_eq!(m.e.now().stage, Stage::Ready, "it let go of the job, so it stays");
    for n in [1, 2, 3, 9] { assert!(!m.e.stop_job(id(n)).await.unwrap(), "{n}: too late"); }
    // One that doesn't listen is ended, and the next job gets a new one.
    m.r.do_this(&json!({ "job_ms": 60_000, "deaf": true }));
    m.ask(4, "fast").await;
    m.runs(4).await;
    m.e.stop_job(id(4)).await.unwrap();
    assert_eq!(m.ends(4).await.state, State::Stopped);
    m.r.do_this(&json!({}));
    m.ask(5, "fast").await;
    assert_eq!(m.ends(5).await.state, State::Done);
    // A song can't be stopped in the middle: its engine goes.
    m.r.do_this(&json!({ "job_ms": 60_000 }));
    m.e.add(id(6), "music", Need::Music, Map::new(), json!({ "body": { "prompt": "x" } })).await.unwrap();
    m.runs(6).await;
    m.e.stop_job(id(6)).await.unwrap();
    assert_eq!(m.ends(6).await.state, State::Stopped);
    m.until("the music engine is gone", |s| s.stage == Stage::Off).await;
}
#[tokio::test(flavor = "multi_thread")]
async fn run_now_puts_the_other_one_back_and_loses_nothing() {
    let m = room(json!({ "job_ms": 1500 }));
    for n in 1..=3 { m.ask(n, "fast").await; }
    m.runs(1).await;
    assert!(m.e.job_now(id(3)).await.unwrap());
    m.runs(3).await;
    assert_eq!(m.e.now().line.iter().map(|j| j.id.clone()).collect::<Vec<_>>(), [id(3), id(1), id(2)]);
    m.r.do_this(&json!({ "job_ms": 100 }));
    for n in 1..=3 { assert_eq!(m.ends(n).await.state, State::Done); }
    assert_eq!(m.entries().iter().rev().map(|e| e["job"].as_str().unwrap().to_string()).collect::<Vec<_>>(), [id(3), id(1), id(2)]);
    assert!(!m.e.job_now(id(3)).await.unwrap() && !m.e.job_now(id(99)).await.unwrap());
}
#[tokio::test(flavor = "multi_thread")]
async fn freeing_the_card() {
    let m = room(json!({ "job_ms": 1500 }));
    assert_eq!(m.e.free(false, None).await, FreeSay::Free);
    for n in 1..=2 { m.ask(n, "fast").await; }
    m.runs(1).await;
    assert_eq!(m.e.free(false, None).await, FreeSay::Busy);
    assert_eq!(m.e.free(true, None).await, FreeSay::Coming);
    let s = m.until("the card is free", |s| s.stage == Stage::Off && s.working.is_none()).await;
    assert_eq!((s.stopped, s.line.len(), m.job(1).state), (true, 2, State::Waiting));
    #[cfg(target_os = "linux")]
    assert_eq!(alive(&m.r), Vec::<String>::new());
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert_eq!((m.e.now().stage, m.did("starts")), (Stage::Off, 1), "it stays free");
    m.r.do_this(&json!({ "job_ms": 50 }));
    m.ask(3, "fast").await; // somebody asks for something: the line goes on
    for n in 1..=3 { assert_eq!(m.ends(n).await.state, State::Done); }
    assert_eq!(m.entries().len(), 3);
    // While something loads.
    m.r.do_this(&json!({ "load_ms": 60_000 }));
    m.quiet().await;
    m.e.want(Need::Voice, false, None).await;
    m.until("it loads", |s| s.stage == Stage::Loading).await;
    assert_eq!(m.e.free(false, None).await, FreeSay::Coming);
    m.until("the card is free", |s| s.stage == Stage::Off).await;
    // And the end of the program in the middle of a load.
    m.e.want(Need::Chat, false, None).await;
    m.until("it loads", |s| s.stage == Stage::Loading).await;
    tokio::time::timeout(Duration::from_secs(10), m.e.end()).await.unwrap();
    #[cfg(target_os = "linux")]
    assert_eq!(alive(&m.r), Vec::<String>::new());
}
#[tokio::test(flavor = "multi_thread")]
async fn chat_and_the_line_take_turns() {
    let m = room(json!({ "job_ms": 1200, "words": 40, "word_ms": 50 }));
    m.ask(1, "fast").await;
    m.runs(1).await;
    // Somebody opens Chat meanwhile: it waits its turn, and says so.
    assert_eq!(m.e.want(Need::Chat, false, None).await, UseSay::Busy);
    m.ask(2, "fast").await;
    // The page asks again every few seconds as long as it is open.
    let page = tokio::spawn({ let e = m.e.clone(); async move { while e.want(Need::Chat, false, None).await != UseSay::Ready { tokio::time::sleep(Duration::from_millis(300)).await; } } });
    assert_eq!(m.ends(1).await.state, State::Done);
    m.until("Chat has its turn", |s| s.stage == Stage::Ready && s.loaded == Some(Need::Chat)).await;
    assert_eq!(m.job(2).state, State::Waiting, "first come, first served");
    page.await.unwrap();
    assert_eq!(m.e.want(Need::Chat, false, None).await, UseSay::Ready);
    let t = m.e.talking("chat:x", CancellationToken::new());
    tokio::time::sleep(CHAT_PAUSE + Duration::from_millis(600)).await;
    assert_eq!((m.job(2).state, m.e.now().loaded.clone()), (State::Waiting, Some(Need::Chat)), "an answer is finished first");
    drop(t);
    assert_eq!(m.ends(2).await.state, State::Done, "an idle Chat gives way without a question");
    // By force: the picture goes back into the line and is made after that.
    m.ask(3, "fast").await;
    m.runs(3).await;
    assert_eq!(m.e.want(Need::Chat, true, None).await, UseSay::Coming);
    // Asked again like the page does: an idle Chat gives way to the picture so soon that a busy computer could miss it.
    m.gets(Need::Chat).await;
    assert_eq!((m.ends(3).await.state, m.did("makes \"made up 3\"")), (State::Done, 2));
    // And the other way round: Run now stops an answer.
    m.e.want(Need::Chat, false, None).await;
    m.until("Chat", |s| s.loaded == Some(Need::Chat) && s.stage == Stage::Ready).await;
    let t = m.e.talking("chat:x", CancellationToken::new());
    m.ask(4, "fast").await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(m.job(4).state == State::Waiting && !t.stop.is_cancelled());
    m.e.job_now(id(4)).await.unwrap();
    assert!(t.stop.is_cancelled());
    drop(t);
    assert_eq!(m.ends(4).await.state, State::Done);
    // A page that closed doesn't get its model later.
    m.r.do_this(&json!({ "job_ms": 5000 }));
    m.ask(5, "fast").await;
    m.runs(5).await;
    assert_eq!(m.e.want(Need::Voice, false, None).await, UseSay::Busy);
    m.ends(5).await;
    m.quiet().await;
    assert_eq!(m.did("voice "), 0);
}
#[tokio::test(flavor = "multi_thread")]
async fn what_a_person_opens_and_what_goes_wrong_with_it() {
    let m = room(json!({}));
    let ready = |n: Need| move |s: &Seen| s.stage == Stage::Ready && s.loaded.as_ref() == Some(&n);
    // Chat and Code on two models, then on the same one: no loading between them.
    m.e.want(Need::Chat, false, None).await;
    m.until("Chat", ready(Need::Chat)).await;
    m.e.want(Need::Code, false, None).await;
    m.until("Code", ready(Need::Code)).await;
    assert_eq!(m.did("starts"), 2);
    m.r.set("chat-model.json", &serde_json::from_str(&std::fs::read_to_string(m.r.0.join("config/code-model.json")).unwrap()).unwrap());
    // Code runs without knowing Chat's name yet, but the settings are the same: that is enough.
    assert_eq!(m.e.want(Need::Chat, false, None).await, UseSay::Ready);
    assert_eq!((m.did("starts"), m.e.now().loaded.clone()), (2, Some(Need::Chat)));
    // Another model was picked: what is loaded isn't it any more.
    let page = keeper::By::person("page:a");
    assert_eq!(m.e.want(Need::Chat, false, page.clone()).await, UseSay::Ready);
    m.r.set("chat-model.json", &json!({ "gguf": m.r.0.join("models/chat.gguf") }));
    assert_eq!(m.e.want(Need::Chat, false, page.clone()).await, UseSay::Coming, "loaded a moment ago for this very page: nothing to wait for");
    m.until("the new model", |s| s.stage == Stage::Ready && s.same.contains("chat.gguf")).await;
    // Talk: the voice first, the Chat model beside it. Chat goes on in it.
    m.e.want(Need::Talk, false, None).await;
    let s = m.until("Talk", ready(Need::Talk)).await;
    assert_eq!((s.at.len(), m.e.want(Need::Chat, false, None).await), (2, UseSay::Ready));
    let order: Vec<String> = m.r.log().iter().filter(|l| l.contains("starts")).map(|l| l.split(' ').next().unwrap().to_string()).collect();
    assert!(order.contains(&"voice".to_string()));
    // A model that can't be loaded: said at once when it can be seen before, and after trying otherwise.
    std::fs::remove_file(m.r.0.join("models/code.gguf")).unwrap();
    assert!(matches!(m.e.want(Need::Code, false, None).await, UseSay::No(t) if t.contains("file is missing")));
    assert_eq!(m.e.now().loaded, Some(Need::Talk), "what works stays");
    m.r.do_this(&json!({ "refuse": "CUDA error: out of memory" }));
    m.e.want(Need::Voice, false, page.clone()).await; // the voice is there already: Talk
    assert_eq!(m.e.want(image("fast"), false, page).await, UseSay::Coming);
    let s = m.until("it says why", |s| s.trouble.is_some() && s.stage == Stage::Off).await;
    assert!(s.trouble.as_ref().unwrap().why.contains("too big"), "{:?}", s.trouble);
    assert!(s.wish.is_none(), "it isn't tried for ever");
    // Ended from outside while nobody uses it.
    m.r.do_this(&json!({}));
    m.e.want(Need::Voice, false, None).await;
    m.until("the voice", ready(Need::Voice)).await;
    m.r.do_this(&json!({ "die": "job" }));
    let at = m.e.now().at["voice"].clone();
    let _ = at.ask(Method::POST, "/tts", Some(&json!({})), Duration::from_secs(5)).await;
    let s = m.until("it is seen", |s| s.stage == Stage::Off).await;
    assert!(s.trouble.as_ref().unwrap().why.contains("made up trouble"), "{:?}", s.trouble);
}
#[tokio::test(flavor = "multi_thread")]
async fn a_program_of_the_old_gateway_holds_the_card() {
    let mut m = room(json!({ "job_ms": 800 }));
    assert!(!m.e.hold("clip".into(), Some(Need::Chat)).await, "Chat isn't loaded");
    m.e.want(Need::Chat, false, None).await;
    m.until("Chat", |s| s.loaded == Some(Need::Chat) && s.stage == Stage::Ready).await;
    assert!(m.e.hold("clip".into(), Some(Need::Chat)).await);
    assert!(!m.e.hold("mesh".into(), None).await, "one at a time");
    m.ask(1, "fast").await;
    tokio::time::sleep(CHAT_PAUSE + Duration::from_millis(500)).await;
    assert_eq!((m.job(1).state, m.e.want(Need::Voice, false, None).await, m.e.free(false, None).await), (State::Waiting, UseSay::Busy, FreeSay::Busy));
    m.e.send(Msg::Holds(vec!["clip".into()])); // still at it
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(m.job(1).state, State::Waiting);
    // By force: it is told, and the card changes hands only once it has let go (review problem 264).
    assert_eq!(m.e.want(image("fast"), true, None).await, UseSay::Coming);
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert!(m.events().contains(&"let go".to_string()) && m.e.now().loaded == Some(Need::Chat));
    m.e.send(Msg::Holds(vec![]));
    assert_eq!(m.ends(1).await.state, State::Done);
    m.quiet().await;
    // The Code agent's job: it holds the card and changes what is on it.
    assert!(m.e.hold("agent".into(), None).await);
    m.ask(2, "fast").await;
    assert_eq!(m.e.want(Need::Voice, false, Some("agent".into())).await, UseSay::Coming);
    m.until("the voice for the agent", |s| s.loaded == Some(Need::Voice) && s.stage == Stage::Ready).await;
    assert_eq!(m.job(2).state, State::Waiting);
    // A 3D model wants the whole card for itself.
    m.e.send(Msg::Holds(vec![]));
    m.ends(2).await;
    m.quiet().await;
    assert!(m.e.hold("mesh".into(), None).await);
    assert_eq!(m.e.free(false, Some("mesh".into())).await, FreeSay::Coming);
    let s = m.until("the card is free", |s| s.stage == Stage::Off).await;
    assert!(!s.stopped, "the line goes on afterwards");
    m.ask(3, "fast").await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(m.e.now().stage, Stage::Off);
    m.e.send(Msg::Holds(vec![]));
    assert_eq!(m.ends(3).await.state, State::Done);
}
#[tokio::test(flavor = "multi_thread")]
async fn what_cant_be_saved_is_never_called_finished() {
    let mut m = room(json!({}));
    let t = platform::local(now());
    m.h.write(&format!("Studio/{:04}-{:02}", t.year, t.month), "a file where this month's folder should be");
    m.ask(1, "fast").await;
    let j = m.ends(1).await;
    assert!(j.state == State::Failed && j.text("why").contains("could not be saved"), "{j:?}");
    m.quiet().await;
    let l = m.events();
    assert!(l.len() == 1 && l[0].starts_with("failed"), "{l:?}");
    assert_eq!(m.entries().len(), 0);
}
#[tokio::test(flavor = "multi_thread")]
async fn a_start_after_a_crash_goes_on_and_after_a_long_time_asks_first() {
    let (h, r) = (home(), root());
    r.do_this(&json!({ "job_ms": 50 }));
    let d = h.open();
    for n in 1..=2 { d.add_job(&id(n), "img_gen", &image("fast"), Map::new(), &picture(n)).unwrap(); }
    d.move_job(&id(1), State::Running, |j| { j.body.insert("tries".into(), 1.into()); }).unwrap();
    settings::set(&d.db().unwrap(), "store", "engines in use", &json!(now() - 60_000)).unwrap();
    drop(d);
    let m = begin(h, r);
    for n in 1..=2 { assert_eq!(m.ends(n).await.state, State::Done); }
    m.ask(3, "fast").await;
    m.ends(3).await;
    m.r.do_this(&json!({ "job_ms": 60_000 }));
    m.ask(4, "fast").await;
    m.runs(4).await;
    m.e.end().await;
    #[cfg(target_os = "linux")]
    assert_eq!(alive(&m.r), Vec::<String>::new());
    let Room { h, r, e, heard } = m;
    drop((e, heard));
    let d = loop { if let Ok(d) = Data::open(h.places()) { break d; } };
    assert_eq!(d.job(&id(4)).unwrap().unwrap().state, State::Running, "as after a crash");
    settings::set(&d.db().unwrap(), "store", "engines in use", &json!(now() - 13 * 3_600_000)).unwrap();
    drop(d);
    r.do_this(&json!({}));
    let m = begin(h, r);
    tokio::time::sleep(Duration::from_millis(900)).await;
    assert_eq!((m.job(4).state, m.e.now().stopped, m.e.now().stage), (State::Waiting, true, Stage::Off), "nobody expects it any more");
    m.e.want(image("fast"), false, None).await;
    assert_eq!(m.ends(4).await.state, State::Done);
}
#[tokio::test(flavor = "multi_thread")]
async fn the_speech_server_runs_beside_everything() {
    let m = room(json!({ "job_ms": 50 }));
    m.e.send(Msg::Speech);
    let s = m.until("it speaks", |s| s.speech.0 == "ready").await;
    assert_eq!((s.stage, s.speech_at.as_ref().unwrap().ask(Method::POST, "/tts", Some(&json!({})), Duration::from_secs(5)).await.unwrap().0), (Stage::Off, StatusCode::OK));
    m.ask(1, "fast").await;
    assert_eq!(m.ends(1).await.state, State::Done);
    m.e.free(true, None).await;
    m.until("free", |s| s.stage == Stage::Off).await;
    assert_eq!(m.e.now().speech.0, "ready");
}
#[tokio::test(flavor = "multi_thread")]
async fn freed_in_the_moment_a_job_is_done() {
    let m = room(json!({ "job_ms": 30 }));
    for n in 1..=8 {
        m.ask(n, "fast").await;
        while m.job(n).state.open() { tokio::task::yield_now().await; }
        m.e.free(true, None).await;
        m.until("free", |s| s.stage == Stage::Off).await;
        assert_eq!((m.job(n).state, m.entries().len()), (State::Done, n as usize), "it stays made, once");
    }
}
#[tokio::test(flavor = "multi_thread")]
async fn a_store_that_fails_for_a_while_loses_no_job_and_makes_none_twice() {
    let m = room(json!({ "load_ms": 300, "job_ms": 300 }));
    let under_way = async |n: u32| for _ in 0..400 { if m.job(n).state == State::Running { return; } tokio::time::sleep(Duration::from_millis(5)).await; };
    let sql = |t: &str| m.e.data.db().unwrap().execute_batch(t).unwrap();
    // What it asked for can't be read for a while: that is no reason to give it up.
    m.ask(1, "fast").await;
    sql("ALTER TABLE jobs RENAME COLUMN ask TO away");
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(m.job(1).state.open(), "{:?}", m.job(1));
    sql("ALTER TABLE jobs RENAME COLUMN away TO ask");
    assert_eq!(m.ends(1).await.state, State::Done);
    // Nothing can be written while it is being made, and for a while after that.
    m.ask(2, "fast").await;
    m.ask(3, "fast").await;
    under_way(2).await;
    sql("CREATE TRIGGER full BEFORE UPDATE ON jobs BEGIN SELECT RAISE(FAIL, 'made up trouble'); END");
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(m.job(2).state.open() && m.job(3).state.open(), "{:?} {:?}", m.job(2), m.job(3));
    sql("DROP TRIGGER full");
    for n in 2..=3 { assert_eq!(m.ends(n).await.state, State::Done); }
    // Its files are on the disk, and only the last word can't be written: it isn't made a second time.
    let before = m.did("makes");
    sql("CREATE TRIGGER last BEFORE UPDATE ON jobs WHEN NEW.state = 'done' BEGIN SELECT RAISE(FAIL, 'made up trouble'); END");
    m.ask(4, "fast").await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(m.job(4).state.open(), "{:?}", m.job(4));
    sql("DROP TRIGGER last");
    assert_eq!(m.ends(4).await.state, State::Done);
    assert_eq!(m.did("makes"), before + 1);
    // A person's stop holds, also when it can't be written down at once.
    m.ask(5, "fast").await;
    under_way(5).await;
    sql("CREATE TRIGGER stop BEFORE UPDATE ON jobs WHEN NEW.state = 'stopped' BEGIN SELECT RAISE(FAIL, 'made up trouble'); END");
    let _ = m.e.stop_job(id(5)).await;
    tokio::time::sleep(Duration::from_millis(1000)).await;
    sql("DROP TRIGGER stop");
    assert_eq!(m.ends(5).await.state, State::Stopped);
    m.quiet().await;
    assert_eq!(m.entries().len(), 4);
}
#[test]
fn two_jobs_whose_names_begin_the_same_are_both_kept() {
    let h = home();
    let d = h.open();
    for n in 1..=2 {
        let id = format!("j_thesamebeginning{n}");
        d.add_job(&id, "img_gen", &image("fast"), Map::new(), &picture(n)).unwrap();
        let j = d.move_job(&id, State::Running, |_| {}).unwrap().unwrap();
        assert_eq!(super::save::keep(&d, &j, vec![super::save::Made { ext: "png".into(), bytes: vec![n as u8; 9], face: None, entry: Map::new() }]).unwrap().unwrap().unwrap().state, State::Done);
    }
    assert_eq!(d.gallery().unwrap().len(), 2);
}

/// A card that draws 3600 watts: one watt-hour a second.
fn hungry() -> Option<power::Watts> { Some(Arc::new(|| Some(3600.0))) }
fn kinds(m: &Room) -> Vec<String> { m.e.data.power("").unwrap().kinds.into_keys().collect() }
async fn energy(m: &Room, path: &str, range: &str, set: Option<Value>) -> (u16, Value) {
    let r = power::serve(&m.e, path, range.into(), set.map(|v| v.as_object().unwrap().clone())).await;
    let c = r.status().as_u16();
    (c, serde_json::from_slice(&http_body_util::BodyExt::collect(r.into_body()).await.unwrap().to_bytes()).unwrap())
}
#[tokio::test(flavor = "multi_thread")]
async fn the_cost_counts_work_and_whose_it_is() {
    let (h, r) = (home(), root());
    // Long enough to be seen by a computer that stands still for a moment.
    r.do_this(&json!({ "job_ms": 1500, "load_ms": 1500 }));
    let m = with_watts(h, r, hungry());
    m.ask(1, "fast").await;
    m.ends(1).await;
    m.quiet().await;
    let t = std::time::Instant::now();
    let both = || { let k = m.e.data.power("").unwrap().kinds; ["chat", "code"].iter().filter_map(|n| k.get(*n)).sum::<f64>() };
    {
        let (_a, _b) = (m.e.talking("chat:c_x000001", CancellationToken::new()), m.e.talking("code", CancellationToken::new()));
        // A second, or longer on a computer that is too busy to look at its card.
        for i in 0..200 { if i >= 20 && both() > 0.3 { break; } tokio::time::sleep(Duration::from_millis(50)).await; }
    }
    // What was used is written down a moment later, and then it stays as it is.
    let (mut before, mut still) = (m.e.data.power("").unwrap(), false);
    for _ in 0..20 { tokio::time::sleep(Duration::from_millis(300)).await; let l = m.e.data.power("").unwrap(); still = l.kinds == before.kinds; before = l; if still { break; } }
    assert!(still, "nothing is counted while nothing works");
    let most = t.elapsed().as_secs_f64();
    assert_eq!((before.idle, kinds(&m)), (0.0, ["chat", "code", "image", "load"].map(String::from).to_vec()));
    // Two at once share it.
    let (chat, code) = (before.kinds["chat"], before.kinds["code"]);
    assert!((chat - code).abs() < 0.05 && chat + code > 0.3 && chat + code < most + 0.2, "{chat} {code} {most}");
    let (_, d) = energy(&m, "/gw/energy/details", "today", None).await;
    assert_eq!((d["studio"][0]["key"].as_str().unwrap(), d["studio"][0]["label"].as_str().unwrap(), d["studio"][0]["status"].as_str().unwrap()), (format!("job:{}", id(1)).as_str(), "made up 1", "done"));
    assert_eq!((d["chats"][0]["chat"].as_str(), d["chats"][0]["exists"].as_bool()), (Some("c_x000001"), Some(false)));
    // A deleted picture keeps its cost and loses its words (review problem 41).
    m.e.data.delete_items(&[format!("{}-0", id(1))]).unwrap();
    let (_, d) = energy(&m, "/gw/energy/details", "today", None).await;
    assert_eq!((d["studio"][0]["label"].as_str(), d["studio"][0]["status"].as_str()), (Some(""), Some("deleted")));
    // The old list has it as well, for the way back.
    m.e.end().await;
    let l: Value = serde_json::from_str(&m.h.read("Engine/energy/ledger.json")).unwrap();
    let day = l["days"].as_object().unwrap().values().next().unwrap().clone();
    assert!((day["image"].as_f64().unwrap() - m.e.data.power("").unwrap().kinds["image"]).abs() < 1e-6 && l.to_string().find("made up").is_none(), "{l}");
}
#[tokio::test(flavor = "multi_thread")]
async fn the_cost_can_count_all_the_time_or_nothing() {
    let (h, r) = (home(), root());
    r.write("config/electricity.json", "{\"supply_c\":10,\"delivery_c\":8,\"mine\":\"stays\"}");
    let m = with_watts(h, r, hungry());
    let (_, s) = energy(&m, "/gw/energy", "", None).await;
    assert_eq!((s["rate"]["price_c"].as_f64(), s["rate"]["count"].as_str(), s["power"]["available"].as_bool()), (Some(18.0), Some("work"), Some(true)));
    for (bad, why) in [(json!({}), "Send"), (json!({ "price_c": 201 }), "between"), (json!({ "price_c": "x" }), "between"), (json!({ "on": "yes" }), "on must"), (json!({ "count": "some" }), "count must")] {
        let (c, v) = energy(&m, "/gw/energy/rate", "", Some(bad)).await;
        assert!(c == 400 && v["error"].as_str().unwrap().contains(why), "{v}");
    }
    assert_eq!(energy(&m, "/gw/energy/rate", "", Some(json!({ "count": "all", "price_c": "20" }))).await.0, 200);
    tokio::time::sleep(Duration::from_millis(500)).await;
    let c = m.e.cost();
    assert!(c["idle_c"].as_f64().unwrap() > 0.0 && c["today_c"].as_f64() == Some(0.0) && c["w"].as_f64() == Some(3600.0), "{c}");
    let set: Value = serde_json::from_str(&std::fs::read_to_string(m.r.0.join("config/electricity.json")).unwrap()).unwrap();
    assert_eq!((set["mine"].as_str(), set["price_c"].as_f64(), set.get("supply_c")), (Some("stays"), Some(20.0), None));
    // Off: the page hides it, and nothing is measured.
    energy(&m, "/gw/energy/rate", "", Some(json!({ "on": false }))).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    let was = m.e.data.power("").unwrap().idle;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(m.e.cost().is_null() && m.e.data.power("").unwrap().idle == was);
    // A settings file that can't be read is not written over, and the last price stays.
    m.r.write("config/electricity.json", "{\"pri");
    assert_eq!(energy(&m, "/gw/energy/rate", "", Some(json!({ "on": true }))).await.0, 500);
    assert_eq!(energy(&m, "/gw/energy", "", None).await.1["rate"]["price_c"].as_f64(), Some(20.0));
}
/// Finding 132: any currency, and a price as people say it. Finding 305: each total once, and a 3D model by a name the page knows.
#[tokio::test(flavor = "multi_thread")]
async fn a_price_in_any_currency() {
    let m = with_watts(home(), root(), hungry());
    m.r.write("config/electricity.json", "{\"mine\":\"stays\"}");
    let v = m.e.measured().unwrap();
    assert_eq!((v["currency"].as_str(), v["price"].as_f64(), v["own"].as_bool(), v["available"].as_bool()), (Some("USD"), Some(0.25), Some(false), Some(true)));
    let set = |v: Value| m.e.set_rate(v.as_object().unwrap()).unwrap();
    for (bad, why) in [(json!({ "price": -1 }), "number"), (json!({ "price": "a" }), "number"), (json!({ "price": 1e9 }), "number"), (json!({ "currency": "euro" }), "three"), (json!({ "currency": "eur" }), "three"), (json!({ "currency": 5 }), "three")] { assert!(set(bad.clone()).is_err_and(|e| e.contains(why)), "{bad}"); }
    set(json!({ "price": 0.1712, "currency": "EUR" })).unwrap();
    let f: Value = serde_json::from_str(&std::fs::read_to_string(m.r.0.join("config/electricity.json")).unwrap()).unwrap();
    assert_eq!((f["price_c"].as_f64(), f["currency"].as_str(), f["mine"].as_str()), (Some(17.12), Some("EUR"), Some("stays")), "today's page and the old gateway read it as before");
    assert_eq!((m.e.cost()["currency"].as_str(), energy(&m, "/gw/energy", "", None).await.1["rate"]["currency"].as_str().map(str::to_string)), (Some("EUR"), Some("EUR".to_string())));
    set(json!({ "price": 31, "currency": "JPY" })).unwrap();
    { let _a = m.e.talking("chat", CancellationToken::new()); tokio::time::sleep(Duration::from_millis(600)).await; }
    let v = m.e.measured().unwrap();
    let wh = |k: &str| v["sums"][k]["chat"].as_f64().unwrap();
    assert!(v["price"] == 31.0 && v["own"] == true && wh("today") > 0.0 && wh("today") == wh("all") && wh("week") == wh("month") && v["days"].as_array().unwrap().len() == 31 && v["days"][30]["wh"]["chat"].as_f64() == Some(wh("today")) && v["days"][0]["wh"] == json!({}), "{v}");
    assert!(v.get("all").is_none() && v["guessed"] == false && v["since"] == v["days"][30]["day"] && v["from"]["today"] == v["since"]);
    set(json!({ "on": false })).unwrap();
    assert!(m.e.cost().is_null() && m.e.measured().unwrap()["on"] == false, "off hides it in the Status window too");
}
#[tokio::test(flavor = "multi_thread")]
async fn a_card_that_reports_nothing_has_no_cost() {
    for w in [None, Some(Arc::new(|| None) as power::Watts)] {
        let m = with_watts(home(), root(), w);
        m.ask(1, "fast").await;
        m.ends(1).await;
        assert!(m.e.cost().is_null());
        let (_, s) = energy(&m, "/gw/energy", "", None).await;
        assert_eq!((s["power"]["available"].as_bool(), s["all"]["wh"].as_f64()), (Some(false), Some(0.0)));
    }
}
#[tokio::test(flavor = "multi_thread")]
async fn a_card_that_stops_reporting_is_not_guessed_at() {
    let n = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let c = n.clone();
    let m = with_watts(home(), root(), Some(Arc::new(move || (c.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0).then_some(3600.0))));
    { let _a = m.e.talking("chat", CancellationToken::new()); tokio::time::sleep(Duration::from_millis(300)).await; }
    m.e.end().await;
    let c = m.e.cost();
    assert!(n.load(std::sync::atomic::Ordering::SeqCst) > 2 && m.e.data.power("").unwrap().kinds.is_empty() && c["w"].is_null() && !c.is_null(), "{c}");
}
#[tokio::test(flavor = "multi_thread")]
async fn hold_and_free_ask_first() {
    let m = room(json!({ "job_ms": 1500, "load_ms": 800, "words": 40, "word_ms": 50 }));
    m.ask(1, "fast").await;
    m.until("it loads", |s| s.stage == Stage::Loading).await;
    assert!(!m.e.hold("clip".into(), None).await, "an engine is loading");
    m.runs(1).await;
    assert!(!m.e.hold("clip".into(), None).await, "a picture is being made");
    assert_eq!(m.ends(1).await.state, State::Done);
    m.quiet().await;
    m.e.want(Need::Chat, false, None).await;
    m.until("Chat", |s| s.loaded == Some(Need::Chat) && s.stage == Stage::Ready).await;
    let t = m.e.talking("chat:x", CancellationToken::new());
    assert_eq!(m.e.free(false, None).await, FreeSay::Busy, "an answer is being written");
    assert!(!t.stop.is_cancelled());
}
#[tokio::test(flavor = "multi_thread")]
async fn the_tries_are_counted_and_a_hung_engine_is_replaced() {
    let m = room(json!({ "job_ms": 3000 }));
    m.ask(1, "fast").await;
    m.runs(1).await;
    assert_eq!(m.job(1).tries(), 1);
    m.r.do_this(&json!({ "hang": true }));
    m.ends(1).await;
    m.r.do_this(&json!({}));
    m.ask(2, "fast").await;
    m.ends(2).await;
    assert_eq!(m.did("starts"), 2, "the engine that hung is not used again");
}
#[tokio::test(flavor = "multi_thread")]
async fn a_song_that_fails_and_one_that_is_stopped_in_the_middle() {
    let m = room(json!({ "fail": "something new" }));
    m.e.add(id(1), "music", Need::Music, Map::new(), json!({ "body": { "prompt": "x" } })).await.unwrap();
    let j = m.ends(1).await;
    assert!(j.state == State::Failed && j.text("why").contains("something new"), "{j:?}");
    m.r.do_this(&json!({ "job_ms": 60_000 }));
    m.e.add(id(2), "music", Need::Music, Map::new(), json!({ "body": { "prompt": "x" } })).await.unwrap();
    for _ in 0..400 { if m.e.progress.lock().unwrap().contains_key("text") { break; } tokio::time::sleep(Duration::from_millis(20)).await; }
    m.e.stop_job(id(2)).await.unwrap();
    m.ends(2).await;
    m.until("its engine is gone", |s| s.stage == Stage::Off).await;
}
#[tokio::test(flavor = "multi_thread")]
async fn a_model_file_that_came_since_the_engine_started() {
    let m = room(json!({ "unknown": true }));
    m.ask(1, "fast").await;
    assert_eq!((m.ends(1).await.state, m.did("looks again")), (State::Done, 1));
}
#[tokio::test(flavor = "multi_thread")]
async fn stop_on_a_waiting_job_leaves_the_load_alone_and_force_keeps_the_place() {
    let m = room(json!({ "job_ms": 1500, "load_ms": 1000 }));
    for n in 1..=3 { m.ask(n, "fast").await; }
    m.until("it loads", |s| s.stage == Stage::Loading).await;
    tokio::time::sleep(Duration::from_millis(400)).await; // the engine's program runs by now
    m.e.stop_job(id(3)).await.unwrap();
    m.runs(1).await;
    assert_eq!(m.did("starts"), 1);
    m.e.want(Need::Chat, true, None).await;
    m.until("Chat", |s| s.loaded == Some(Need::Chat) && s.stage == Stage::Ready).await;
    assert_eq!(m.e.data.line().unwrap().iter().map(|j| j.id.clone()).collect::<Vec<_>>(), [id(1), id(2)]);
}
#[tokio::test(flavor = "multi_thread")]
async fn an_answer_is_kept_while_it_is_written_and_says_when_it_was_cut_off() {
    let m = room(json!({ "words": 80, "word_ms": 50 }));
    let ask = async |i: &str| answers::start(&m.e, i.into(), None, axum::body::Body::from("{\"stream\":true}"), 1 << 20).await;
    ask("s_aaaaaaaaaa").await;
    m.until("Chat", |s| s.loaded == Some(Need::Chat) && s.stage == Stage::Ready).await;
    tokio::time::sleep(Duration::from_millis(2500)).await;
    let (l, over) = m.e.data.answer("s_aaaaaaaaaa").unwrap().unwrap();
    assert!(!over && l.len() > 5, "{} lines are kept so far", l.len());
    m.e.answers.stop("s_aaaaaaaaaa");
    m.r.do_this(&json!({ "die": "answer" }));
    ask("s_bbbbbbbbbb").await;
    for _ in 0..200 { if m.e.data.answer("s_bbbbbbbbbb").unwrap().unwrap().1 { break; } tokio::time::sleep(Duration::from_millis(50)).await; }
    let (l, _) = m.e.data.answer("s_bbbbbbbbbb").unwrap().unwrap();
    assert!(l.len() == 3 && l[2].contains("stopped before finishing"), "{l:?}");
}
#[test]
fn only_this_computer_and_nothing_online() {
    let r = root();
    for (n, open) in [(Need::Chat, "--host"), (image("fast"), "--listen-ip"), (Need::Music, "--host")] {
        for s in spec::of(&r.0, &no_card(), &n).unwrap() {
            let i = s.args.iter().rposition(|a| a == open).unwrap();
            assert_eq!(s.args[i + 1], "127.0.0.1", "{}", s.name);
            for k in ["HF_HUB_OFFLINE", "TRANSFORMERS_OFFLINE"] { assert!(s.env.iter().any(|(a, b)| a == k && b == "1"), "{}", s.name); }
        }
    }
    let before = spec::same(&spec::of(&r.0, &no_card(), &Need::Chat).unwrap());
    r.set("chat-model.json", &json!({ "name": "Made up", "gguf": r.0.join("models/chat.gguf"), "extra_args": "--host 0.0.0.0", "ctx": 8192 }));
    assert_ne!(before, spec::same(&spec::of(&r.0, &no_card(), &Need::Chat).unwrap()));
}

/// ACE-Step keeps every song and its words in files of its own, outside the sealed store and also after the song is deleted in Studio.
#[tokio::test(flavor = "multi_thread")]
async fn the_music_engine_keeps_no_song_and_no_words() {
    let m = room(json!({ "job_ms": 50, "load_ms": 20 }));
    let own = |f: &str| m.r.0.join("audio/ace-step/.cache/acestep").join(f);
    let (song, words, quick, before) = (own("tmp/api_audio/one.mp3"), own("local_redis/cache.db"), own("triton/kernel.bin"), own("before/tmp/api_audio/old.mp3"));
    let plant = || for f in [&song, &words, &quick, &before] { std::fs::create_dir_all(f.parent().unwrap()).unwrap(); std::fs::write(f, "la la la").unwrap(); };
    let sing = |n: u32| m.e.add(id(n), "music", Need::Music, Map::new(), json!({ "body": { "prompt": "calm", "lyrics": "la la la", "audio_duration": 12.0 }, "write_lyrics": false }));
    // What an older version left isn't put aside yet: it is the owner's, and may hold a song that Studio never got.
    plant(); sing(1).await.unwrap();
    assert_eq!(m.ends(1).await.state, State::Done);
    m.quiet().await; m.e.want(Need::Chat, true, None).await;
    m.until("Chat", |s| s.loaded == Some(Need::Chat) && s.stage == Stage::Ready).await;
    assert!(song.exists() && words.exists(), "nothing was taken for new");
    m.r.write("logs/music-put-aside.txt", "since then");
    sing(2).await.unwrap();
    assert_eq!(m.ends(2).await.state, State::Done);
    for _ in 0..100 { if !song.exists() { break; } tokio::time::sleep(Duration::from_millis(50)).await; }
    assert!(!song.exists(), "its copy goes once it is in Studio");
    assert!(words.exists(), "the engine holds them open while it runs");
    plant();
    m.e.want(Need::Chat, true, None).await;
    m.until("Chat", |s| s.loaded == Some(Need::Chat) && s.stage == Stage::Ready).await;
    assert!(!own("tmp").exists() && !own("local_redis").exists(), "once it is stopped, no song and no words are left");
    assert!(quick.exists() && before.exists(), "what makes its next start quick stays, and what was put aside");
}
#[tokio::test(flavor = "multi_thread")]
async fn what_waits_for_an_install_keeps_its_place_and_the_others_go_on() {
    let mut m = room(json!({ "job_ms": 100 }));
    let part = |k: &str, state: &str| m.r.write(&format!("install/{k}.json"), &json!({ "state": state, "text": "", "error": "The download was cut off." }).to_string());
    part("voice", "waiting"); part("music", "running"); part("image", "ok");
    let say = json!({ "text": "hello", "voice": "" });
    m.e.add(id(1), "voice", Need::Voice, Map::new(), say.clone()).await.unwrap();
    m.e.add(id(2), "music", Need::Music, Map::new(), json!({ "body": { "prompt": "calm", "lyrics": "", "audio_duration": 12.0 }, "write_lyrics": false })).await.unwrap();
    m.ask(3, "fast").await;
    assert_eq!(m.ends(3).await.state, State::Done, "it does not wait for an engine that it doesn't need");
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert_eq!((m.job(1).state, m.job(1).tries(), m.job(2).state, m.e.now().stage), (State::Waiting, 0, State::Waiting, Stage::Ready), "and nothing was tried with half an engine");
    let no = |n: &Need| spec::of(&m.r.0, &no_card(), n).err().unwrap_or_default();
    assert_eq!(no(&Need::Talk), "Voice is still being installed. Try again when it is in.");
    assert_eq!(spec::speech(&m.r.0).err().unwrap_or_default(), no(&Need::Talk));
    // In now, and the other one could not be installed.
    part("music", "failed"); part("voice", "ok");
    assert_eq!(m.ends(1).await.state, State::Done);
    let j = m.ends(2).await;
    assert_eq!((j.state, j.text("why")), (State::Failed, "Music could not be installed: The download was cut off."));
    // Here from an older Northstar, and nobody has asked for it since.
    part("music", "old"); assert_eq!(no(&Need::Music), "Music isn't added yet. Add it in Settings > Add or remove features."); part("music", "failed");
    // A file that is cut off this moment is one that somebody writes: no reason to start its engine.
    m.r.write("install/voice.json", "{\"state\":");
    assert!(parts::coming(&m.r.0, &Need::Voice) && !parts::coming(&m.r.0, &Need::Music) && !parts::coming(&m.r.0, &Need::Chat));
    m.e.add(id(4), "voice", Need::Voice, Map::new(), say).await.unwrap();
    m.e.stop_job(id(4)).await.unwrap();
    assert_eq!(m.ends(4).await.state, State::Stopped, "it can be taken out meanwhile");
    assert_eq!(m.events().iter().filter(|e| e.starts_with("failed")).count(), 1);
}
