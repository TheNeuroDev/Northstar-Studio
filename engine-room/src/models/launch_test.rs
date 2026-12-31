//! The settings that are worked out, the way back to today's, and that nothing changes while the switch is off.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::{*, super::{fit::GB, gguf::tests::{Made, made, mixed}}};
use crate::{data::tests::{Home, home}, engines::{Need, Stage, card::{self, Card}, run::tests::{Root, http, no_card, root}}};
use serde_json::json;
use std::sync::{Arc, atomic::{AtomicU64, Ordering::SeqCst}};

fn gb(n: f64) -> u64 { (n * GB as f64) as u64 }
/// 33 GB in 40 layers, as on the computer that was measured.
fn big() -> Made { let mut m = mixed(256); for t in &mut m.t { if t.0.contains("_exps") { t.2 = 8; } } m }
fn model(extra: &str) -> Model { Model { name: "Made up".into(), gguf: "m.gguf".into(), mmproj: None, ctx: 32_768, cpu_moe: 28, kv: "q8_0".into(), extra: extra.into(), server: "s".into() } }

#[test]
fn worked_out_from_what_is_free() {
    let h = big().read();
    let m = model("");
    let w = |free: f64| work_out(&h, &m, 0, gb(free), gb(36.0));
    // 11 GB free of 12: all experts in the memory, the card keeps 8 GB of them, and 1024 words are read at once.
    let x = w(11.0).unwrap();
    assert_eq!((x.aside, x.batch, x.cache_mib % 64), (40, Some(1024), 0));
    assert!((7600..9000).contains(&x.cache_mib), "{x:?}");
    assert_eq!(x.arguments()[..5], ["--n-cpu-moe".to_string(), "40".into(), "--moe-cache-mib".into(), x.cache_mib.to_string(), "-ub".into()]);
    // Whatever it says fits into what is free, with what a browser needs left over, and less room never means more.
    let mut last = u64::MAX;
    for i in (0..=240).rev() {
        let Some(x) = w(f64::from(i) / 10.0) else { last = 0; continue };
        assert!(last > 0, "a gap at {i}");
        let n = fit::needs(&h, Way { ctx: 32_768, kept: Kept::Q8, batch: x.batch.unwrap(), aside: x.aside });
        assert!(n.card() + (x.cache_mib << 20) + assumed::CUDA + table::LEFT <= gb(f64::from(i) / 10.0), "{i}: {x:?}");
        assert!((x.cache_mib << 20) >= h.expert_bytes() / 11 && x.batch.unwrap() <= 1024);
        assert!(n.card() + (x.cache_mib << 20) <= last);
        last = n.card() + (x.cache_mib << 20);
    }
    assert_eq!((w(5.0), w(0.0), w(48.0)), (None, None, None), "no room, and room for everything");
    assert_eq!(work_out(&h, &m, 0, gb(11.0), gb(16.0)), None, "the memory can't hold the experts");
    // Windows needs some of it too. On the desktop 28.8 of 32 GB are in use, and that stays possible.
    let least = h.expert_bytes() + 2 * GB;
    assert!(work_out(&h, &m, 0, gb(11.0), least).is_some() && work_out(&h, &m, 0, gb(11.0), least - 1).is_none() && gb(28.82) + 2 * GB < gb(31.9) && gb(15.6) + 2 * GB > gb(16.0));
    assert!(work_out(&h, &m, gb(1.0), gb(11.0), gb(36.0)).unwrap().cache_mib + 1300 < x.cache_mib, "the file for pictures needs room too");
    assert!(work_out(&h, &Model { ctx: 262_144, ..m.clone() }, 0, gb(11.0), gb(36.0)).unwrap().cache_mib < x.cache_mib, "a long context too");
    assert_eq!(work_out(&made().remove(0).1.read(), &m, 0, gb(4.0), gb(36.0)), None, "no mixture");
    assert_eq!(work_out(&h, &Model { ctx: 0, ..m }, 0, gb(11.0), gb(36.0)), None, "the model's own length, which can be anything");
}
#[test]
fn what_a_person_wrote_wins() {
    let h = big().read();
    let w = |extra: &str| work_out(&h, &model(extra), 0, gb(11.0), gb(36.0));
    let usual = w("").unwrap();
    assert_eq!(w("--temp 0.3 --cache-ram 2048 -t 8").unwrap(), usual);
    for own in ["--n-cpu-moe 30", "-ncmoe 30", "-cmoe", "--moe-cache-mib 4000", "-ngl 20", "-ot \"exps=CPU\"", "-c 8192", "--fit on", "-ctk f16", "-ub nonsense", "-ub", "-b 0", "--moe-cache-fit"] { assert_eq!(w(own), None, "{own}"); }
    let x = w("-ub 512").unwrap();
    assert_eq!((x.batch, x.arguments().iter().any(|a| a == "-ub")), (None, false));
    assert!(x.cache_mib > usual.cache_mib, "the room that 1024 would have taken");
    assert_eq!((w("--ubatch-size 512").unwrap().batch, w("-b 1024").unwrap().batch, w("--batch-size 256").unwrap().batch), (None, Some(1024), Some(256)));
    // No option twice, whatever stands there.
    for extra in ["", "-ub 1024", "-b 1024", "--temp 0.3"] {
        let m = model(extra);
        let a = spec::arguments(&no_card(), &m, "northstar-chat", Some(&w(extra).unwrap()));
        for o in ["-ub", "--n-cpu-moe", "--moe-cache-mib", "-ngl", "-c", "-b"] { assert!(a.iter().filter(|x| *x == o).count() <= 1, "{o} {a:?}"); }
    }
}
/// llama.cpp itself (tests/measure_llama.cpp, with --no-repack because the stand-in for the card has no memory of its own to share): model, KV with
/// the cache, and compute, in KiB. The cache takes what it is told, and nothing else grows.
#[test]
fn the_cache_takes_what_it_is_told() {
    let h = mixed(256).read();
    for (batch, cache, m) in [(512, 4096, [1_281_370u64, 4_609_056, 114_692]), (2048, 4096, [1_281_370, 4_609_056, 458_768]), (2048, 2048, [1_281_370, 2_511_264, 458_768])] {
        let n = fit::needs(&h, Way { ctx: 32_768, kept: Kept::Q8, batch, aside: 40 }).card() + (cache << 20);
        let real = m.iter().sum::<u64>() * 1024;
        assert!(n.abs_diff(real) * 200 < real, "-ub {batch}, {cache} MB: {n} {real}");
    }
}
/// Exactly what llama-server was told before there was any of this, word for word.
#[test]
fn nothing_changes_without_worked_out_settings() {
    let r = root();
    let (g, c) = (r.0.join("models/chat.gguf").display().to_string(), r.0.join("models/code.gguf").display().to_string());
    let of = |n| spec::of(&r.0, &no_card(), n).unwrap().remove(0).args;
    let l = |t: &str, g: &str| t.replace("GGUF", g).split(' ').map(str::to_string).collect::<Vec<_>>();
    assert_eq!(of(&Need::Chat), l("-m GGUF -a northstar-chat -ngl 99 --n-cpu-moe 0 -c 32768 -ctk q8_0 -ctv q8_0 --jinja -fa on --parallel 1 --offline --host 0.0.0.0 --host 127.0.0.1 --port {port}", &g));
    assert_eq!(of(&Need::Code), l("-m GGUF -a northstar-code -c 40000 -ctk q8_0 -ctv q8_0 --jinja -fa on --parallel 1 --offline --temp 0.6 --top-p 0.95 --top-k 20 --min-p 0 --host 127.0.0.1 --port {port}", &c));
    let none = card::choose(&[], &[], "none", "");
    assert_eq!(spec::of(&r.0, &none, &Need::Code).unwrap()[0].args[4..6], ["--device", "none"]);
}

struct Room { r: Root, e: Arc<Engines>, _h: Home, used: Arc<AtomicU64> }
/// 12 GB of which 1 is used, a made-up 33 GB model for Chat, and what config\northstar.json says.
fn begin(h: Home, r: Root, card: Card, reads: bool) -> Room {
    let (e, _) = Engines::start(r.0.clone(), Arc::new(h.open()), http(), card, None, None).unwrap();
    e.knows.ram.set(36 * GB).unwrap();
    let used = Arc::new(AtomicU64::new(GB));
    let u = used.clone();
    if reads { e.memory.set(Box::new(move || Some((u.load(SeqCst), 12 * GB)))); }
    Room { r, e, _h: h, used }
}
fn files(on: Value, does: Value) -> Root {
    let r = root();
    std::fs::write(r.0.join("models/chat.gguf"), big().head()).unwrap();
    r.set("chat-model.json", &json!({ "name": "Made up", "gguf": "models/chat.gguf", "cpu_moe": 28 }));
    r.set("northstar.json", &json!({ "tuneMixtures": on }));
    r.do_this(&does);
    r
}
impl Room {
    /// Loads Chat's model (again) and gives what the program was told, once for each start since the last look.
    async fn loads(&self) -> Vec<Vec<String>> {
        self.e.free(true, None).await;
        self.until(Stage::Off).await;
        let had = self.starts().len();
        self.e.want(Need::Chat, false, None).await;
        self.until(Stage::Ready).await;
        self.starts().split_off(had)
    }
    async fn until(&self, s: Stage) { let mut w = self.e.watch(); let r = tokio::time::timeout(Duration::from_secs(20), w.wait_for(|x| x.stage == s && x.to.is_none())).await; assert!(r.is_ok(), "never {s:?}: {:?} {:?}", self.e.now().trouble, self.r.log()); }
    fn starts(&self) -> Vec<Vec<String>> { self.r.log().iter().filter_map(|l| serde_json::from_str::<Value>(l.split_once(" starts ")?.1).ok()).map(|v| v["args"].as_array().unwrap().iter().map(|a| a.as_str().unwrap().to_string()).collect()).collect() }
    fn helped(&self) -> usize { self.r.log().iter().filter(|l| l.ends_with(" helps")).count() }
}
fn after(a: &[String], o: &str) -> Option<String> { a.iter().position(|x| x == o).and_then(|i| a.get(i + 1)).cloned() }
fn is_new(a: &[String]) -> bool { after(a, "--moe-cache-mib").is_some() && after(a, "--n-cpu-moe").as_deref() == Some("40") && after(a, "-ub").is_some() }
fn is_old(a: &[String]) -> bool { after(a, "--moe-cache-mib").is_none() && after(a, "-ub").is_none() && after(a, "--n-cpu-moe").as_deref() == Some("28") }

#[tokio::test(flavor = "multi_thread")]
async fn off_until_somebody_turns_it_on() {
    for on in [json!(false), json!("yes"), json!(null), json!(1)] { let m = begin(home(), files(on.clone(), json!({})), no_card(), true); let l = m.loads().await; assert!(l.len() == 1 && is_old(&l[0]), "{on}: {l:?}"); assert_eq!(m.helped(), 0); }
    let m = begin(home(), files(json!(true), json!({})), no_card(), true);
    let l = m.loads().await;
    assert!(l.len() == 1 && is_new(&l[0]), "{l:?}");
    // Other room, other settings: it is looked at again at every start, and the program is asked once what it knows.
    m.used.store(4 * GB, SeqCst);
    let k = m.loads().await;
    let cache = |a: &[String]| after(a, "--moe-cache-mib").unwrap().parse::<u64>().unwrap();
    assert!(is_new(&k[0]) && cache(&k[0]) + 2500 < cache(&l[0]), "{k:?}");
    assert_eq!(m.helped(), 1);
    // What is loaded still counts as this model: nothing is loaded a second time.
    assert_eq!((m.e.want(Need::Chat, false, None).await, m.starts().len()), (crate::engines::keeper::UseSay::Ready, 2));
}
#[tokio::test(flavor = "multi_thread")]
async fn todays_settings_when_it_doesnt_load_and_from_then_on() {
    let m = begin(home(), files(json!(true), json!({ "refuse_if": "--moe-cache-mib" })), no_card(), true);
    let l = m.loads().await;
    assert!(l.len() == 2 && is_new(&l[0]) && is_old(&l[1]), "{l:?}");
    assert!(m.e.now().trouble.is_none(), "the person sees no error: it works");
    let l = m.loads().await;
    assert!(l.len() == 1 && is_old(&l[0]), "straight to today's: {l:?}");
    // Also after Northstar was started again. Another length of context is another thing.
    m.e.end().await;
    let Room { r, _h: h, e, .. } = m;
    drop(e);
    let m = begin(h, r, no_card(), true);
    let l = m.loads().await;
    assert!(l.len() == 1 && is_old(&l[0]), "{l:?}");
    m.r.set("chat-model.json", &json!({ "name": "Made up", "gguf": "models/chat.gguf", "cpu_moe": 28, "ctx": 65536 }));
    assert_eq!(m.loads().await.len(), 2);
    // Off and on again: a clean start. After 30 days too.
    m.r.set("northstar.json", &json!({}));
    assert!(is_old(&m.loads().await[0]) && failed(&m.e).is_empty());
    m.r.set("northstar.json", &json!({ "tuneMixtures": true }));
    assert_eq!(m.loads().await.len(), 2);
    let o = failed(&m.e).into_iter().map(|(k, v)| (k, json!([when(&v) - 31 * 86_400_000, "long ago"]))).collect();
    write(&m.e, o);
    m.r.do_this(&json!({}));
    let l = m.loads().await;
    assert!(l.len() == 1 && is_new(&l[0]), "{l:?}");
}
#[tokio::test(flavor = "multi_thread")]
async fn a_model_that_never_loads_blames_nothing() {
    let m = begin(home(), files(json!(true), json!({ "refuse": "unknown model architecture" })), no_card(), true);
    m.e.want(Need::Chat, false, None).await;
    for _ in 0..200 { if m.e.now().trouble.is_some() { break; } tokio::time::sleep(Duration::from_millis(50)).await; }
    assert!(m.e.now().trouble.as_ref().unwrap().why.contains("newer than the engine"));
    assert_eq!((m.starts().len(), failed(&m.e).len()), (2, 0));
}
#[tokio::test(flavor = "multi_thread")]
async fn an_engine_that_ends_by_itself_later_goes_back_too() {
    let m = begin(home(), files(json!(true), json!({})), no_card(), true);
    assert!(is_new(&m.loads().await[0]));
    m.r.do_this(&json!({ "die": "answer" }));
    let at = m.e.now().at["llm"].clone();
    let _ = at.ask(axum::http::Method::POST, "/v1/chat/completions", Some(&json!({ "stream": true })), Duration::from_secs(10)).await;
    for _ in 0..200 { if !failed(&m.e).is_empty() { break; } tokio::time::sleep(Duration::from_millis(50)).await; }
    m.r.do_this(&json!({}));
    m.until(Stage::Off).await;
    assert!(is_old(&m.loads().await[0]));
}
/// Whatever isn't sure means today's settings.
#[tokio::test(flavor = "multi_thread")]
async fn not_sure_means_todays() {
    let amd = || card::choose(&[crate::platform::Adapter { vendor: "1002".into(), name: "Red".into(), memory: 12 * GB }], &[], "", "");
    for (what, does, card, reads) in [("an older build", json!({ "knows": "-ub N  physical batch" }), no_card(), true), ("the card doesn't say", json!({}), no_card(), false), ("AMD", json!({}), amd(), true)] {
        let r = files(json!(true), does);
        let _ = std::fs::create_dir_all(r.0.join("llama.cpp-vulkan"));
        for f in std::fs::read_dir(r.0.join("llama.cpp")).unwrap().flatten() { std::fs::copy(f.path(), r.0.join("llama.cpp-vulkan").join(f.file_name())).unwrap(); }
        let old = card.vendor != Vendor::Nvidia;
        let m = begin(home(), r, card, reads);
        if old { m.e.want(Need::Chat, false, None).await; m.until(Stage::Ready).await; assert!(m.starts().is_empty()); let t = std::fs::read_to_string(m.r.0.join("llama.cpp-vulkan/stand-in.log")).unwrap(); assert!(!t.contains("moe-cache"), "{what}: {t}"); continue; }
        let l = m.loads().await;
        assert!(l.len() == 1 && is_old(&l[0]), "{what}: {l:?}");
    }
    // A file whose head can't be read is llama-server's business.
    let r = files(json!(true), json!({}));
    r.write("models/chat.gguf", "model");
    let m = begin(home(), r, no_card(), true);
    assert!(is_old(&m.loads().await[0]));
}
/// Voice chat with a voice on the card: whatever the cache was set to for Chat alone, there it leaves room for the voice.
#[tokio::test(flavor = "multi_thread")]
async fn beside_a_voice_the_cache_is_smaller() {
    let cache = |a: &[String]| after(a, "--moe-cache-mib").and_then(|n| n.parse::<u64>().ok());
    async fn talks(m: &Room) -> Vec<String> {
        m.e.free(true, None).await;
        m.until(Stage::Off).await;
        let had = m.starts().len();
        m.e.want(Need::Talk, false, None).await;
        m.until(Stage::Ready).await;
        m.starts().split_off(had).into_iter().find(|a| after(a, "-m").is_some()).unwrap()
    }
    let m = begin(home(), files(json!(true), json!({})), no_card(), true);
    let (alone, beside) = (cache(&m.loads().await[0]).unwrap(), cache(&talks(&m).await).unwrap());
    assert!(beside + 700 < alone && beside > 2000, "{alone} {beside}");
    // Set by hand, as on the desktop: Chat alone gets just that, Voice chat doesn't.
    for on in [true, false] {
        let r = files(json!(on), json!({}));
        r.set("chat-model.json", &json!({ "name": "Made up", "gguf": "models/chat.gguf", "cpu_moe": 99, "extra_args": "-ub 1024 --moe-cache-mib 4864 --jinja" }));
        let m = begin(home(), r, no_card(), true);
        assert_eq!(cache(&m.loads().await[0]), Some(4864));
        let t = talks(&m).await;
        assert!(cache(&t) == on.then_some(cache(&t).unwrap_or(0)) && cache(&t) != Some(4864) && t.iter().filter(|a| *a == "-ub").count() == 1 && t.iter().any(|a| a == "--jinja"), "{on}: {t:?}");
    }
}
