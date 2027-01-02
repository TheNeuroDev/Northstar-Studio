//! What the independent check of Part 3 found (northstar/part-3/independent-check.md): each of these failed before it was fixed.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::{*, keeper::By, run::tests::{Root, http, no_card, root}};
use crate::data::{jobs::State, tests::{Home, home}};
use axum::body::Body;

struct Room { h: Home, r: Root, e: Arc<Engines>, _heard: mpsc::UnboundedReceiver<Event> }
fn begin(h: Home, r: Root, o: Option<OpenCode>) -> Room { let d = Arc::new(h.open()); let (e, heard) = Engines::start(r.0.clone(), d, http(), no_card(), None, o).unwrap(); Room { h, r, e, _heard: heard } }
fn room(does: Value) -> Room { let (h, r) = (home(), root()); r.do_this(&does); begin(h, r, None) }
fn id(n: u32) -> String { format!("j_{n:08}") }
fn image(p: &str) -> Need { Need::Image(p.into()) }
fn picture(n: u32) -> Value { json!({ "prompt": format!("made up {n}"), "width": 64, "height": 48, "seed": n, "batch_count": 1, "sample_params": { "sample_steps": 4 } }) }
async fn ms(n: u64) { tokio::time::sleep(Duration::from_millis(n)).await; }
impl Room {
    async fn ask(&self, n: u32, p: &str) { self.e.add(id(n), "img_gen", image(p), Map::new(), picture(n)).await.unwrap(); }
    async fn until(&self, what: &str, f: impl Fn(&Seen) -> bool) { let mut w = self.e.watch(); let ok = tokio::time::timeout(Duration::from_secs(15), w.wait_for(|s| f(s))).await.is_ok(); assert!(ok, "never: {what}\n{}", self.now()); }
    fn now(&self) -> String { let s = self.e.now(); format!("{:?} loaded {:?} to {:?} wish {:?} stopped {} trouble {:?} line {:?}\n{}", s.stage, s.loaded, s.to.as_ref().map(|t| &t.0), s.wish, s.stopped, s.trouble, s.line.iter().map(|j| (&j.id, j.state)).collect::<Vec<_>>(), self.r.log().join("\n")) }
    fn job(&self, n: u32) -> State { self.e.data.job(&id(n)).unwrap().unwrap().state }
    async fn ends(&self, n: u32) -> State { for _ in 0..300 { let j = self.job(n); if !j.open() { return j; } ms(50).await; } panic!("job {n} never ended\n{}", self.now()) }
    async fn runs(&self, n: u32) { self.until("runs", |s| s.working.as_ref().is_some_and(|w| w.0 == id(n))).await; while self.job(n) != State::Running || self.e.progress.lock().unwrap().is_empty() { ms(20).await; } }
    fn did(&self, what: &str) -> usize { self.r.log().iter().filter(|l| l.contains(what)).count() }
    async fn chat(&self, n: u32) -> u16 { answers::start(&self.e, format!("s_{n:08}"), None, Body::from(r#"{"stream":true,"messages":[]}"#), 1 << 20).await.status().as_u16() }
    fn answer(&self, n: u32) -> Option<(Vec<String>, bool)> { self.e.data.answer(&format!("s_{n:08}")).unwrap() }
}

/// An answer that waits for its model asks the keeper again at every step, and its asking is a step: a loop without a pause.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_waiting_answer_leaves_the_processor_alone() {
    let m = room(json!({ "load_ms": 60_000 }));
    m.chat(1).await;
    m.until("loading", |s| s.stage == Stage::Loading).await;
    // SAFETY: only reads the clock of this process.
    let cpu = || unsafe { let mut t = std::mem::zeroed::<libc::timespec>(); libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut t); t.tv_sec as f64 + t.tv_nsec as f64 / 1e9 };
    // Other tests run in this process too, so the quietest half second counts. A loop without a pause takes a whole core in every one.
    let (mut w, mut n, mut least) = (m.e.watch(), 0u32, f64::MAX);
    for _ in 0..8 {
        let (from, end) = (cpu(), Instant::now() + Duration::from_millis(500));
        while Instant::now() < end { if tokio::time::timeout(Duration::from_millis(100), w.changed()).await.is_ok() { n += 1; } }
        least = least.min((cpu() - from) * 2.0);
    }
    assert!(n < 50 && least < 0.6, "{n} steps in 4 s, {:.0}% of one core, only by waiting", least * 100.0);
}
/// The power button while an answer waits for its model.
#[tokio::test(flavor = "multi_thread")]
async fn the_power_button_ends_an_answer_that_waits() {
    for force in [false, true] {
        let m = room(json!({ "load_ms": 1500 }));
        m.chat(1).await;
        m.until("loading", |s| s.stage == Stage::Loading).await;
        m.e.free(force, None).await;
        ms(4000).await;
        let s = m.e.now();
        assert!(s.stage == Stage::Off && s.stopped, "force {force}: the card was freed, and 4 s later:\n{}", m.now());
    }
}
/// The same with a job in the line: the freed line starts again by itself.
#[tokio::test(flavor = "multi_thread")]
async fn a_freed_line_stays_stopped_while_an_answer_waits() {
    let m = room(json!({ "job_ms": 60_000 }));
    m.ask(1, "fast").await;
    m.runs(1).await;
    m.chat(1).await;
    ms(300).await;
    m.e.free(true, None).await;
    ms(4000).await;
    assert!(m.e.now().stopped && m.job(1) == State::Waiting, "job 1 is {:?}\n{}", m.job(1), m.now());
}
/// A Chat model that can't load is loaded again and again, for up to an hour.
#[tokio::test(flavor = "multi_thread")]
async fn a_chat_model_that_cant_load_is_tried_once() {
    let m = room(json!({ "refuse": "CUDA error: out of memory", "load_ms": 200 }));
    m.chat(1).await;
    ms(8000).await;
    let a = m.answer(1);
    assert!(m.did("starts") <= 2 && a.as_ref().unwrap().1, "{} starts in 8 s, answer {a:?}", m.did("starts"));
}
/// Stop on a job, then something else that puts it back, before the engine has let go.
#[tokio::test(flavor = "multi_thread")]
async fn a_stopped_job_stays_stopped() {
    let mut bad = Vec::new();
    for then in ["run now on another", "free the card", "open Chat now"] {
        let m = room(json!({ "job_ms": 5000, "deaf": true }));
        m.ask(1, "fast").await;
        m.ask(2, "fast").await;
        m.runs(1).await;
        assert!(m.e.stop_job(id(1)).await.unwrap());
        match then { "run now on another" => { m.e.job_now(id(2)).await.unwrap(); } "free the card" => { m.e.free(true, None).await; } _ => { m.e.want(Need::Chat, true, None).await; } }
        for _ in 0..80 { if m.job(1) != State::Running { break; } ms(50).await; }
        if m.job(1) != State::Stopped { bad.push(format!("{then}: job 1 is {:?}", m.job(1))); }
    }
    assert!(bad.is_empty(), "stopped by the person, and then: {bad:?}");
}
/// The power button while Code's workspace is being opened.
#[tokio::test(flavor = "multi_thread")]
async fn the_power_button_while_code_opens() {
    let (h, r) = (home(), root());
    r.do_this(&json!({}));
    let m = begin(h, r, Some(Box::new(|| Box::pin(async { ms(2000).await; Ok(()) }))));
    m.e.want(Need::Code, false, None).await;
    for _ in 0..200 { if m.did("starts") == 1 { break; } ms(20).await; }
    ms(700).await;
    let said = m.e.free(true, None).await;
    ms(5000).await;
    assert!(m.e.now().stage == Stage::Off, "free said {said:?}, and 5 s later:\n{}", m.now());
}
/// The computer stops while a model loads (too big, a driver that falls over). At each start the same again.
#[test]
fn a_load_that_ends_the_computer_is_not_tried_for_ever() {
    let h = home();
    let d = h.open();
    d.add_job(&id(1), "img_gen", &image("fast"), Map::new(), &picture(1)).unwrap();
    for _ in 0..10 { d.move_job(&id(1), State::Loading, |_| {}).unwrap(); d.pick_up_jobs(None).unwrap(); }
    assert_eq!(d.job(&id(1)).unwrap().unwrap().state, State::Failed, "ten times cut off while its model loaded");
}
/// "Not in use for 12 hours" is counted from the last start, not from the last use.
#[tokio::test(flavor = "multi_thread")]
async fn a_restart_goes_on_also_when_northstar_ran_for_long() {
    let m = room(json!({ "job_ms": 100 }));
    // As if this one had been started 13 hours ago.
    settings::set(&m.e.data.db().unwrap(), "store", "engines in use", &json!(now() - 13 * 3_600_000)).unwrap();
    m.ask(1, "fast").await;
    m.ends(1).await; // in use, right now
    m.r.do_this(&json!({ "job_ms": 60_000 }));
    m.ask(2, "fast").await;
    m.runs(2).await;
    m.e.end().await;
    let Room { h, r, e, _heard } = m;
    drop((e, _heard));
    r.do_this(&json!({}));
    let d = loop { if let Ok(d) = Data::open(h.places()) { break d; } };
    drop(d);
    let m = begin(h, r, None);
    m.ends(2).await; // however slow this computer is
    assert!(m.job(2) == State::Done, "restarted a moment after it was at work, and the job is {:?}\n{}", m.job(2), m.now());
}
/// Run now while another job's model loads.
#[tokio::test(flavor = "multi_thread")]
async fn run_now_while_another_loads() {
    let m = room(json!({ "load_ms": 1500, "job_ms": 3000 }));
    m.ask(1, "fast").await;
    m.e.add(id(2), "voice", Need::Voice, Map::new(), json!({ "text": "hello" })).await.unwrap();
    m.until("loading", |s| s.stage == Stage::Loading && s.line.iter().any(|j| j.id == id(1) && j.state == State::Loading)).await;
    m.e.job_now(id(2)).await.unwrap();
    m.until("2 runs", |s| s.working.as_ref().is_some_and(|w| w.0 == id(2))).await;
    let first = m.job(1);
    let again = m.e.job_now(id(1)).await.unwrap();
    assert!(first == State::Waiting && again, "job 1 waits, but the list says {first:?}, and Run now on it: {again}");
}
/// A question in Chat while Code's own, other model is loaded.
#[tokio::test(flavor = "multi_thread")]
async fn chat_is_answered_by_the_chat_model() {
    let m = room(json!({}));
    m.e.want(Need::Code, false, None).await;
    m.until("code", |s| s.stage == Stage::Ready).await;
    m.chat(1).await;
    for _ in 0..100 { if m.answer(1).is_some_and(|a| a.1) { break; } ms(50).await; }
    assert!(m.did("chat.gguf") == 1, "answered, and the Chat model never ran: {:?}", m.answer(1));
}
/// "Use it now" on a picture model while an answer waits behind a long job.
#[tokio::test(flavor = "multi_thread")]
async fn what_a_person_asks_for_now_is_not_forgotten() {
    let m = room(json!({ "job_ms": 60_000 }));
    m.ask(1, "fast").await;
    m.runs(1).await;
    m.chat(1).await;
    ms(300).await;
    m.e.want(Need::Voice, true, None).await;
    let mut got = false;
    for _ in 0..100 { if m.e.now().loaded == Some(Need::Voice) || m.e.now().to.as_ref().is_some_and(|t| t.0 == Need::Voice) { got = true; break; } ms(50).await; }
    assert!(got, "asked for the voice now, and 5 s later:\n{}", m.now());
}
/// The page's question arrives twice (the phone lost the first answer).
#[tokio::test(flavor = "multi_thread")]
async fn the_same_question_twice_is_one_answer() {
    let m = room(json!({}));
    assert_eq!((m.chat(1).await, m.chat(1).await), (202, 202));
}
/// Run now on another job, and the engine falls over while it lets go.
#[tokio::test(flavor = "multi_thread")]
async fn run_now_loses_no_job_when_the_engine_falls_over() {
    let m = room(json!({ "job_ms": 5000, "deaf": true }));
    m.ask(1, "fast").await;
    m.ask(2, "fast").await;
    m.runs(1).await;
    m.e.job_now(id(2)).await.unwrap();
    m.r.do_this(&json!({ "die": "job", "job_ms": 5000 }));
    for _ in 0..100 { if m.job(1) != State::Running { break; } ms(20).await; }
    m.r.do_this(&json!({}));
    assert!(m.job(1) != State::Failed, "nobody stopped job 1, and it is {:?}: {}", m.job(1), m.e.data.job(&id(1)).unwrap().unwrap().text("why"));
}
/// Asked twice for different things by two devices that both wait: does either get its turn?
#[tokio::test(flavor = "multi_thread")]
async fn two_devices_that_wait_for_different_models() {
    let m = room(json!({ "load_ms": 300 }));
    let end = Instant::now() + Duration::from_secs(12);
    let (mut a, mut b) = (false, false);
    while Instant::now() < end && !(a && b) {
        if !a { a = m.e.want(Need::Chat, false, None).await == UseSay::Ready; }
        ms(250).await;
        if !b { b = m.e.want(Need::Code, false, None).await == UseSay::Ready; }
        ms(250).await;
    }
    assert!(a && b && m.did("starts") <= 4, "chat {a}, code {b}, {} starts", m.did("starts"));
}
/// Something waits for its turn: whoever asks hears "busy", asks again, and is told the truth.
#[tokio::test(flavor = "multi_thread")]
async fn nobody_is_told_that_a_model_comes_while_something_else_goes_first() {
    // Code's agent is being answered.
    let m = room(json!({}));
    m.e.want(Need::Code, false, By::person("page:a")).await;
    m.until("code", |s| s.stage == Stage::Ready).await;
    let t = m.e.talking("code", CancellationToken::new());
    assert_eq!(m.e.want(Need::Chat, false, By::person("page:b")).await, UseSay::Busy, "an answer is being written");
    drop(t);
    assert_eq!(m.e.want(Need::Chat, false, By::person("page:b").again(true)).await, UseSay::Busy, "the agent works between two questions");
    // A picture's model is loading.
    let m = room(json!({ "load_ms": 1500 }));
    m.ask(1, "fast").await;
    m.until("loading", |s| s.stage == Stage::Loading && s.line.iter().any(|j| j.state == State::Loading)).await;
    assert_eq!(m.e.want(Need::Chat, false, By::person("page:b")).await, UseSay::Busy, "the picture goes first");
}
/// Asked again (a page asks every few seconds) after the card was freed, or after its model could not load: no new press.
#[tokio::test(flavor = "multi_thread")]
async fn asking_again_is_no_new_press() {
    let m = room(json!({ "load_ms": 1500 }));
    let (page, agent) = (By::person("page:a"), By::program("agent"));
    m.e.want(Need::Chat, false, page.clone()).await;
    m.until("loading", |s| s.stage == Stage::Loading).await;
    m.e.free(false, None).await;
    for by in [page.clone().again(true), agent.clone(), agent.again(true)] { assert_eq!(m.e.want(Need::Chat, false, by.clone()).await, UseSay::No(keeper::FREED.into()), "{by:?}"); }
    m.until("free", |s| s.stage == Stage::Off).await;
    assert!(m.e.now().stopped);
    m.r.do_this(&json!({ "refuse": "CUDA error: out of memory" }));
    assert_eq!(m.e.want(Need::Chat, false, page.clone()).await, UseSay::Coming, "a new press starts it");
    m.until("it can't", |s| s.trouble.is_some()).await;
    let n = m.did("starts");
    for _ in 0..3 { assert!(matches!(m.e.want(Need::Chat, false, page.clone().again(true)).await, UseSay::No(t) if t.contains("too big"))); ms(200).await; }
    assert_eq!(m.did("starts"), n, "and it is not loaded again for that");
    m.e.want(Need::Chat, false, page).await;
    m.until("once more", |s| s.trouble.is_some() && s.stage == Stage::Off).await;
    assert_eq!(m.did("starts"), n + 1);
    // It takes its wish back: nothing is loaded for it later.
    let m = room(json!({ "job_ms": 1500 }));
    m.ask(1, "fast").await;
    m.runs(1).await;
    assert_eq!(m.e.want(Need::Voice, false, By::person("page:a")).await, UseSay::Busy);
    m.e.send(Msg::Unwish("page:a".into()));
    m.ends(1).await;
    ms(700).await;
    assert_eq!((m.did("starts"), m.e.now().loaded.clone()), (1, Some(image("fast"))));
}
/// "Start the mesh model anyway": the picture that gives way is made after it, not before it again.
#[tokio::test(flavor = "multi_thread")]
async fn a_card_that_was_freed_for_a_program_goes_to_that_program() {
    let m = room(json!({ "job_ms": 5000 }));
    m.ask(1, "fast").await;
    m.runs(1).await;
    assert!(!m.e.hold("mesh".into(), None).await);
    m.e.free(true, Some("mesh".into())).await;
    let mut got = false;
    for _ in 0..100 { if m.e.hold("mesh".into(), None).await && m.e.free(false, Some("mesh".into())).await == keeper::FreeSay::Free { got = true; break; } ms(50).await; }
    assert!(got && m.did("makes") == 1 && m.job(1) == State::Waiting && !m.e.now().stopped, "{}", m.now());
    m.r.do_this(&json!({}));
    m.e.send(Msg::Holds(vec![]));
    assert_eq!(m.ends(1).await, State::Done);
    // It never came for it (cancelled meanwhile): the line goes on by itself.
    m.r.do_this(&json!({ "job_ms": 5000 }));
    m.ask(2, "fast").await;
    m.runs(2).await;
    m.e.free(true, Some("mesh".into())).await;
    m.r.do_this(&json!({}));
    assert_eq!(m.ends(2).await, State::Done);
}
/// Code's workspace can't be opened: its model is there all the same, and can be used and freed.
#[tokio::test(flavor = "multi_thread")]
async fn a_workspace_that_cant_open_leaves_its_model_in_sight() {
    let (h, r) = (home(), root());
    r.do_this(&json!({}));
    let m = begin(h, r, Some(Box::new(|| Box::pin(async { Err("OpenCode did not start.".into()) }))));
    m.e.want(Need::Code, false, By::person("page:a")).await;
    m.until("it says why", |s| s.trouble.is_some()).await;
    let s = m.e.now();
    assert!((s.stage, s.loaded.clone()) == (Stage::Ready, Some(Need::Code)) && s.trouble.as_ref().unwrap().why.contains("OpenCode"), "{}", m.now());
    assert!(matches!(m.e.want(Need::Code, false, By::person("page:a").again(true)).await, UseSay::No(_)));
    m.e.free(false, None).await;
    m.until("free", |s| s.stage == Stage::Off).await;
}
/// An engine that can't be ended: nothing starts beside it, and no job is lost to it.
#[tokio::test(flavor = "multi_thread")]
async fn an_engine_that_cant_be_ended_stops_the_line_and_loses_nothing() {
    let m = room(json!({}));
    m.e.want(Need::Chat, false, None).await;
    m.until("chat", |s| s.stage == Stage::Ready).await;
    m.r.write("logs/cant-end", "");
    for n in 1..=3 { m.ask(n, "fast").await; }
    m.e.job_now(id(1)).await.unwrap();
    let mut w = m.e.watch();
    tokio::time::timeout(Duration::from_secs(20), w.wait_for(|s| s.stopped && s.trouble.as_ref().is_some_and(|t| t.why.contains(run::STAYS)))).await.expect("it says so").unwrap();
    m.until("it is still there", |s| s.stage == Stage::Stuck).await;
    assert_eq!((m.did("starts"), [1, 2, 3].map(|n| m.job(n))), (1, [State::Waiting; 3]), "{}", m.now());
    std::fs::remove_file(m.r.0.join("logs/cant-end")).unwrap();
    m.e.send(Msg::Look);
    for n in 1..=3 { assert_eq!(m.ends(n).await, State::Done); }
}
/// Speech, upscales and lyrics are made within one request: an engine that hangs then doesn't hold the card for ever.
#[tokio::test(flavor = "multi_thread")]
async fn an_engine_that_hangs_in_one_long_request_is_given_up() {
    let m = room(json!({}));
    m.e.want(Need::Voice, false, None).await;
    m.until("voice", |s| s.stage == Stage::Ready).await;
    m.r.do_this(&json!({ "hang": true }));
    m.e.add(id(1), "voice", Need::Voice, Map::new(), json!({ "text": "hello" })).await.unwrap();
    m.until("it is given up", |s| s.line.is_empty() && s.stage == Stage::Off).await;
    assert_eq!(m.job(1), State::Failed);
}
/// What cuts an answer off says so. A person's own Stop doesn't.
#[tokio::test(flavor = "multi_thread")]
async fn an_answer_that_was_cut_off_says_so() {
    let m = room(json!({ "words": 200, "word_ms": 50 }));
    for (n, own) in [(1, false), (2, true)] {
        m.chat(n).await;
        let mut w = m.e.watch();
        w.wait_for(|s| s.stage == Stage::Ready).await.unwrap();
        for _ in 0..100 { if m.e.talks.now() == 1 { break; } ms(20).await; }
        ms(400).await;
        if own { m.e.answers.stop(&format!("s_{n:08}")); } else { m.e.free(true, None).await; }
        for _ in 0..100 { if m.answer(n).is_some_and(|a| a.1) { break; } ms(50).await; }
        let (l, over) = m.answer(n).unwrap();
        assert!(over && l.len() > 2 && l.last().unwrap().contains("needed for something else") != own, "{l:?}");
    }
}
/// A program that stops reading its answer (a laptop that sleeps) lets go of the model after a while, and at once when it is needed.
#[tokio::test(flavor = "multi_thread")]
async fn an_answer_that_nobody_reads_does_not_hold_the_model() {
    for needed in [false, true] {
        let m = room(json!({ "words": 5000, "word_ms": 1 }));
        m.e.want(Need::Chat, false, None).await;
        m.until("chat", |s| s.stage == Stage::Ready).await;
        let at = answers::model_now(&m.e).unwrap();
        let t = m.e.talking("program", CancellationToken::new());
        let req = axum::http::Request::post("/v1/chat/completions").header("content-type", "application/json").body(Body::from(r#"{"stream":true}"#)).unwrap();
        let _unread = answers::relay(&at, req, "/v1/chat/completions", Some(t)).await;
        ms(500).await;
        assert_eq!(m.e.talks.now(), 1);
        let from = Instant::now();
        if needed { m.e.talks.stop_all(); }
        for _ in 0..200 { if m.e.talks.now() == 0 { break; } ms(20).await; }
        assert!(m.e.talks.now() == 0 && (!needed || from.elapsed() < Duration::from_millis(500)), "needed {needed}: still held after {:?}", from.elapsed());
    }
}
/// Stop on a message that still waits: its model is not loaded for nobody.
#[tokio::test(flavor = "multi_thread")]
async fn a_stopped_answer_loads_nothing() {
    let m = room(json!({ "job_ms": 1500 }));
    m.ask(1, "fast").await;
    m.runs(1).await;
    m.chat(1).await;
    ms(300).await;
    m.e.answers.stop("s_00000001");
    m.ends(1).await;
    ms(2500).await;
    assert!(m.did("chat.gguf") == 0 && m.e.now().loaded == Some(image("fast")), "{}", m.now());
}
/// A long video: Northstar is in use all the time, not only at its end.
#[tokio::test(flavor = "multi_thread")]
async fn the_time_of_use_is_written_while_it_works() {
    let m = room(json!({ "job_ms": 60_000 }));
    m.ask(1, "fast").await;
    m.runs(1).await;
    settings::set(&m.e.data.db().unwrap(), "store", "engines in use", &json!(1)).unwrap();
    ms(3500).await;
    let at = settings::get(&m.e.data.db().unwrap(), "store", "engines in use").unwrap().unwrap().as_i64().unwrap();
    assert!(now() - at < 10_000, "written {} s ago", (now() - at) / 1000);
}
/// The card was freed: a restart leaves it free, and Run now on what waits is a press like any other.
#[tokio::test(flavor = "multi_thread")]
async fn a_freed_card_stays_free_over_a_restart_and_run_now_ends_that() {
    let m = room(json!({ "job_ms": 100 }));
    m.e.free(true, None).await;
    m.e.end().await;
    let Room { h, r, e, _heard } = m;
    drop((e, _heard));
    let d = loop { if let Ok(d) = Data::open(h.places()) { break d; } };
    for n in 1..=2 { d.add_job(&id(n), "img_gen", &image("fast"), Map::new(), &picture(n)).unwrap(); }
    drop(d);
    let m = begin(h, r, None);
    ms(1500).await;
    assert!(m.e.now().stopped && m.e.now().stage == Stage::Off && m.job(1) == State::Waiting, "{}", m.now());
    m.e.job_now(id(2)).await.unwrap();
    assert_eq!(m.ends(2).await, State::Done, "{}", m.now());
}
/// Code's agent runs a tool between two questions. Its model stays a minute, a chat's 20 seconds (shorter here).
#[tokio::test(flavor = "multi_thread")]
async fn codes_model_stays_longer_between_two_questions() {
    let m = room(json!({}));
    drop(m.e.talking("chat", CancellationToken::new()));
    ms(1200).await;
    assert!(!m.e.talks.busy(None));
    drop(m.e.talking("code", CancellationToken::new()));
    ms(1200).await;
    assert!(m.e.talks.busy(None));
}
/// Now means now: a slow load for something else is not waited for.
#[tokio::test(flavor = "multi_thread")]
async fn a_press_for_now_ends_the_load_of_another() {
    let m = room(json!({ "image": { "load_ms": 60_000 } }));
    m.ask(1, "fast").await;
    m.until("loading", |s| s.stage == Stage::Loading).await;
    m.e.want(Need::Voice, true, None).await;
    for _ in 0..60 { if m.did("voice_server") == 1 { break; } ms(50).await; }
    assert!(m.did("voice_server") == 1 && m.job(1).open(), "3 s later:\n{}", m.now());
}
/// Run now on a job, while a page waits for another model: the job goes first.
#[tokio::test(flavor = "multi_thread")]
async fn run_now_goes_before_a_page_that_waits() {
    let m = room(json!({ "job_ms": 60_000 })); // however slow this computer is: it still runs when the presses come
    m.ask(1, "fast").await;
    m.runs(1).await;
    m.r.do_this(&json!({ "voice": { "load_ms": 60_000 } })); // would the voice go first, the picture could not end in time
    for page in ["page:a", "page:b"] { m.e.want(Need::Voice, true, By::person(page)).await; } // both want it now: before all that waits
    m.ask(2, "fine").await; // not what is loaded: that would go first anyway
    m.e.job_now(id(2)).await.unwrap();
    assert_eq!(m.ends(2).await, State::Done, "{}", m.now());
}
/// The card is freed while a job's model loads: the job waits, and says so.
#[tokio::test(flavor = "multi_thread")]
async fn a_job_whose_load_was_called_off_waits() {
    let m = room(json!({ "load_ms": 60_000 }));
    m.ask(1, "fast").await;
    m.until("loading", |s| s.stage == Stage::Loading).await;
    m.e.free(false, None).await;
    m.until("off", |s| s.stage == Stage::Off).await;
    ms(300).await;
    assert_eq!(m.job(1), State::Waiting, "{}", m.now());
}
/// Stop on a job whose model loads: nobody needs that model, so the load ends.
#[tokio::test(flavor = "multi_thread")]
async fn stop_while_its_model_loads_ends_the_load() {
    let m = room(json!({ "load_ms": 60_000 }));
    m.ask(1, "fast").await;
    m.until("loading", |s| s.stage == Stage::Loading).await;
    assert!(m.e.stop_job(id(1)).await.unwrap());
    m.until("off", |s| s.stage == Stage::Off && s.line.is_empty()).await;
    assert_eq!(m.job(1), State::Stopped);
}
/// Run now cuts an answer off. Nobody reads that one, so the job doesn't wait out the pause that a finished answer gets (a minute for Code).
#[tokio::test(flavor = "multi_thread")]
async fn run_now_goes_on_at_once_after_it_cut_an_answer_off() {
    for press in ["run now", "load it now"] {
        let m = room(json!({ "words": 5000, "word_ms": 5 }));
        m.e.want(Need::Chat, false, None).await;
        m.until("chat", |s| s.stage == Stage::Ready).await;
        let at = answers::model_now(&m.e).unwrap();
        let req = axum::http::Request::post("/v1/chat/completions").header("content-type", "application/json").body(Body::from(r#"{"stream":true}"#)).unwrap();
        let _r = answers::relay(&at, req, "/v1/chat/completions", Some(m.e.talking("code", CancellationToken::new()))).await;
        if press == "run now" { m.ask(1, "fast").await; m.e.job_now(id(1)).await.unwrap(); } else { m.e.want(image("fast"), true, By::person("page:b")).await; }
        m.until(press, |s| s.loaded == Some(image("fast"))).await; // 15 s at most: far less than Code's pause
        assert!(!m.e.talks.busy(None), "{press}");
    }
    // One that ended by itself is read: a job waits for that.
    let m = room(json!({}));
    drop(m.e.talking("code", CancellationToken::new()));
    assert!(m.e.talks.busy(None));
}
/// Upscale uses the upscaler that was picked, not the first by name, and none that hasn't arrived whole. One that was renamed or deleted
/// while its job waited: the job is made with the one that is picked now.
#[tokio::test(flavor = "multi_thread")]
async fn upscale_uses_what_was_picked() {
    let m = room(json!({}));
    let pick = |name: &str| { let mut c: Value = serde_json::from_slice(&std::fs::read(m.r.0.join("config/models.json")).unwrap()).unwrap(); c["ui"] = json!({ "upscaler": name }); m.r.set("models.json", &c); };
    let now = || spec::upscaler(&m.r.0, &spec::Models::read(&m.r.0).unwrap()).unwrap();
    for f in ["zz_photo.pth", "zz_photo.pth.done", "aa_half.pth", "zz_new.safetensors", "zz_new.safetensors.done"] { m.r.write(&format!("image-models/upscale_models/{f}"), "x"); }
    assert_eq!(now().as_deref(), Some("up4"), "nothing picked: the first whole one");
    for p in ["zz_photo", "zz_new"] { pick(p); assert_eq!(now().as_deref(), Some(p)); }
    pick("aa_half");
    assert_eq!(now().as_deref(), Some("up4"), "still arriving");
    pick("zz_photo");
    std::fs::create_dir_all(m.h.0.join("Studio/2026-12")).unwrap();
    std::fs::write(m.h.0.join("Studio/2026-12/old.png"), "p").unwrap();
    for (n, with) in [(1, "up4"), (2, "renamed_since")] {
        m.e.add(id(n), "upscale", image(""), Map::new(), json!({ "source": { "id": "x-0", "file": "2026-12/old.png" }, "repeats": 1, "upscaler": with })).await.unwrap();
        assert_eq!(m.ends(n).await, State::Done, "{}", m.now());
        let made = m.e.data.job(&id(n)).unwrap().unwrap().made();
        let e = m.e.data.gallery_entry(&made[0]).unwrap().unwrap();
        assert_eq!(e["model"], format!("{} 4x", if n == 1 { "up4" } else { "zz_photo" }));
    }
}
