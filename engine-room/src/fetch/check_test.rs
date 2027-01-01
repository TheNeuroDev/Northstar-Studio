//! What the independent check of Part 4 found or tried (Dec 31, 2026). Each test says what has to hold; most of them failed before the repair.
use super::*;
fn at_(host_file: &str) -> String { format!("https://models.example/{host_file}") }
fn piece(kind: &str, file: &str, rel: &str, b: &[u8]) -> Part { Part { kind: kind.into(), rel: rel.into(), ..part(&at_(file), rel, Some(b)) } }
fn put(w: &World, file: &str, b: &[u8], slow: u64) { w.site.put(&format!("/models.example/{file}"), Made { slow: Duration::from_millis(slow), ..Made::of(b) }); }

/// Two music models share the VAE. The first is paused after the VAE came, the second gets finished and is in use. Stop on the first.
#[tokio::test]
async fn stop_leaves_what_a_finished_music_model_needs() {
    let w = World::new().await;
    let (vae, a, b) = (model(200_000, 1), model(900_000, 2), model(200_000, 3));
    put(&w, "vae.gguf", &vae, 0); put(&w, "a.gguf", &a, 8); put(&w, "b.gguf", &b, 0);
    let r = w.start();
    let song = |n: &str, x: &[u8]| Order { feature: "music".into(), ..order(n, vec![piece("music", "vae.gguf", "vae/model.gguf", &vae), piece("music", &format!("{n}.gguf"), &format!("dit-{n}/model.gguf"), x)]) };
    let one = r.add(song("a", &a)).await;
    r.until(&one, |d| d["file"] == 2 && d["have"].as_u64() > Some(250_000)).await;
    r.f.act(&one, Act::Pause).await.unwrap();
    let two = r.add(song("b", &b)).await;
    r.state(&two, "done").await;
    let shared = models::place(&w.root(), "music", "vae/model.gguf").unwrap();
    assert!(shared.is_file());
    r.f.act(&one, Act::Stop).await.unwrap();
    assert!(shared.is_file(), "Stop on the paused one deleted a file that the finished one needs");
}
/// The same with two chat models whose picture file is shared, and with settings that name it (this one is protected).
#[tokio::test]
async fn stop_leaves_what_is_named_in_the_settings() {
    let w = World::new().await;
    let (eyes, a, b) = (model(200_000, 1), model(900_000, 2), model(200_000, 3));
    put(&w, "eyes.gguf", &eyes, 0); put(&w, "a.gguf", &a, 8); put(&w, "b.gguf", &b, 0);
    let r = w.start();
    let set = |n: &str, x: &[u8]| order(n, vec![piece("llm", "eyes.gguf", "eyes-mmproj.gguf", &eyes), piece("llm", &format!("{n}.gguf"), &format!("{n}.gguf"), x)]);
    let one = r.add(set("a", &a)).await;
    r.until(&one, |d| d["file"] == 2 && d["have"].as_u64() > Some(250_000)).await;
    r.f.act(&one, Act::Pause).await.unwrap();
    let two = r.add(set("b", &b)).await;
    r.state(&two, "done").await;
    // Not named anywhere: "Download" in Manage without "use it for Chat".
    r.f.act(&one, Act::Stop).await.unwrap();
    assert!(w.file("eyes-mmproj.gguf").is_some(), "the finished model lost its file for pictures");
}
/// A file of that name is there, with the mark of a whole one, but it is another file (an older version, or one that a person brought).
#[tokio::test]
async fn another_file_with_a_mark_is_not_taken_for_this_one() {
    let w = World::new().await;
    let (old, new) = (model(100_000, 1), model(150_000, 2));
    w.h.write("Engine/models/a.gguf", &old); w.h.write("Engine/models/a.gguf.done", "");
    put(&w, "a.gguf", &new, 0);
    let r = w.start();
    match r.f.add(order("A", vec![part(A, "a.gguf", Some(&new))]), None).await {
        Err((c, t)) => println!("refused: {c} {t}"),
        Ok(id) => { let d = r.until(&id, |d| matches!(d["state"].as_str(), Some("done" | "failed"))).await; println!("{} {} asked the site {} times", d["state"], d["why"], w.site.asked(PA).len()); assert!(d["state"] == "failed" || w.file("a.gguf").unwrap() == new, "it says Ready, and the old file is still there"); }
    }
}
/// The engine's own download left a small file without a mark, and the site has a newer one: today's gateway fetches it again.
#[tokio::test]
async fn a_small_file_that_changed_does_not_block_a_music_model() {
    let w = World::new().await;
    let (cfg, a) = (b"{\"version\": 2, \"and\": \"longer\", \"padding\": \"................................\"}".to_vec(), model(100_000, 2));
    w.h.write("Engine/audio/ace-step/checkpoints/vae/config.json", "{\"version\": 1}");
    put(&w, "config.json", &cfg, 0); put(&w, "a.gguf", &a, 0);
    let r = w.start();
    let o = Order { feature: "music".into(), ..order("Song", vec![piece("music", "config.json", "vae/config.json", &cfg), piece("music", "a.gguf", "dit/model.gguf", &a)]) };
    let x = r.f.add(o, None).await;
    assert!(x.is_ok(), "{x:?}");
}
/// Manage deletes a file while the download that brought it still goes on with the next one.
#[tokio::test]
async fn ready_means_that_all_files_are_there() {
    let w = World::new().await;
    let (a, b) = (model(100_000, 1), model(900_000, 2));
    put(&w, "a.gguf", &a, 0); put(&w, "b.gguf", &b, 5);
    let r = w.start();
    let id = r.add(order("Two", vec![piece("image", "a.gguf", "text_encoders/a.gguf", &a), piece("image", "b.gguf", "diffusion_models/b.gguf", &b)])).await;
    r.until(&id, |d| d["file"] == 2 && d["have"].as_u64() > Some(150_000)).await;
    let first = models::place(&w.root(), "image", "text_encoders/a.gguf").unwrap();
    std::fs::remove_file(&first).unwrap(); std::fs::remove_file(models::done(&first)).unwrap(); // what files.rs delete() does; it doesn't ask the downloads
    let d = r.until(&id, |d| matches!(d["state"].as_str(), Some("done" | "failed"))).await;
    assert!(d["state"] == "failed" || first.is_file(), "it says {} although {} is gone", d["state"], first.display());
}
/// Going back to an older program: a state it doesn't know.
#[tokio::test]
async fn a_state_from_a_newer_northstar_is_left_alone() {
    let w = World::new().await;
    let a = model(100_000, 1);
    w.h.write("Engine/models/a.gguf", &a); w.h.write("Engine/models/a.gguf.done", "");
    let r = w.start();
    r.f.data.add_download("d_aaaaaaaaaa", "A", "", vec![Part { whole: true, have: a.len() as u64, ..part(A, "a.gguf", Some(&a)) }], json!({})).unwrap();
    r.f.data.db().unwrap().execute("UPDATE downloads SET state = 'resting'", []).unwrap();
    r.cut().await;
    let r = w.start();
    tokio::time::sleep(Duration::from_millis(200)).await;
    println!("{}", r.see("d_aaaaaaaaaa").await);
    assert!(w.file("a.gguf").is_some(), "the model was deleted, because its state was not known");
}
/// A second download that needs a file of which a paused one has a part.
#[tokio::test]
async fn a_paused_part_is_not_thrown_away_by_another_one() {
    let w = World::new().await;
    let (text, a, b) = (model(1_000_000, 1), model(100_000, 2), model(100_000, 3));
    put(&w, "text.gguf", &text, 4); put(&w, "a.gguf", &a, 0); put(&w, "b.gguf", &b, 0);
    let r = w.start();
    let with = |n: &str, x: &[u8]| order(n, vec![part(&at_("text.gguf"), "text.gguf", Some(&text)), part(&at_(&format!("{n}.gguf")), &format!("{n}.gguf"), Some(x))]);
    let one = r.add(with("a", &a)).await;
    r.until(&one, |d| d["have"].as_u64() > Some(500_000)).await;
    r.f.act(&one, Act::Pause).await.unwrap();
    let two = r.add(with("b", &b)).await;
    r.state(&two, "done").await;
    r.f.act(&one, Act::GoOn).await.unwrap();
    r.state(&one, "done").await;
    let asked = w.site.asked("/models.example/text.gguf");
    assert_eq!(w.file("text.gguf").unwrap(), text);
    assert!(asked.iter().skip(1).all(|a| a.contains("bytes=")), "half of it was here, and it was fetched from its beginning: {asked:?}");
}
/// A site that gives no length, and the connection ends early. (HTTP allows it: the end of the connection is the end of the file.)
#[tokio::test]
async fn half_a_file_without_a_length_is_not_called_ready() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut w = World::new().await;
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    w.site.at = format!("http://{}", l.local_addr().unwrap());
    let body = model(500_000, 1);
    let half = body[..200_000].to_vec();
    tokio::spawn(async move { while let Ok((mut c, _)) = l.accept().await { let h = half.clone(); tokio::spawn(async move { let mut b = [0; 4096]; let _ = c.read(&mut b).await; let _ = c.write_all(b"HTTP/1.1 200 OK\r\nconnection: close\r\n\r\n").await; let _ = c.write_all(&h).await; }); } });
    let r = w.start();
    let id = r.add(order("A", vec![part(A, "a.gguf", None)])).await;
    let d = r.until(&id, |d| matches!(d["state"].as_str(), Some("done" | "failed"))).await;
    assert!(d["state"] == "failed" || w.file("a.gguf").unwrap().len() == body.len(), "{} with {} of {} bytes, and nothing says that it could not be checked", d["state"], w.file("a.gguf").unwrap().len(), body.len());
}
/// The file changed on the site between two connections, same size, and the site gives neither checksum nor ETag.
#[tokio::test]
async fn never_half_of_each() {
    let w = World::new().await;
    let (old, new) = (model(1_000_000, 8), model(1_000_000, 9));
    w.site.put(PA, Made { cut: Some(300_000), cuts: 1, tag: String::new(), more: "last-modified: Mon, 01 Dec 2026 00:00:00 GMT\r\n".into(), ..Made::of(&old) });
    let r = w.start();
    let id = r.add(order("A", vec![part(A, "a.gguf", None)])).await;
    r.until(&id, |d| d["have"].as_u64() >= Some(300_000)).await;
    w.site.put(PA, Made { tag: String::new(), more: "last-modified: Wed, 30 Dec 2026 00:00:00 GMT\r\n".into(), ..Made::of(&new) });
    let d = r.until(&id, |d| matches!(d["state"].as_str(), Some("done" | "failed"))).await;
    let f = w.file("a.gguf").unwrap_or_default();
    assert!(d["state"] == "failed" || f == new || f == old, "{}: half of the old file and half of the new one", d["state"]);
}
/// A real full disk: a small one of its own (needs root on Linux: a tmpfs of 3 MB on the models folder).
#[tokio::test]
async fn a_disk_that_is_really_full() {
    let w = World::new().await;
    let dir = w.root().join("models");
    std::fs::create_dir_all(&dir).unwrap();
    if !std::process::Command::new("mount").args(["-t", "tmpfs", "-o", "size=3m", "tmpfs"]).arg(&dir).status().is_ok_and(|s| s.success()) { println!("skipped: no mount"); return; }
    let body = model(5_000_000, 1);
    put(&w, "a.gguf", &body, 0);
    let r = w.start();
    let id = r.add(order("A", vec![part(A, "a.gguf", Some(&body))])).await;
    let d = r.until(&id, |d| matches!(d["state"].as_str(), Some("done" | "failed"))).await;
    println!("{} {} {} {}", d["state"], d["code"], d["why"], d["have"]);
    let first = (d["code"].clone(), d["have"].as_u64().unwrap());
    let _ = std::process::Command::new("mount").args(["-o", "remount,size=9m"]).arg(&dir).status();
    r.f.act(&id, Act::GoOn).await.unwrap();
    let d = r.until(&id, |d| matches!(d["state"].as_str(), Some("done" | "failed"))).await;
    let good = w.file("a.gguf").is_some_and(|f| f == body);
    r.cut().await;
    let _ = std::process::Command::new("umount").arg(&dir).status();
    assert!(first.0 == "space" && d["state"] == "done" && good, "{first:?} then {d}");
    println!("kept when it was full: {} of {}", first.1, body.len());
}
/// Everything at once, at random: four downloads that share a file, Pause, Go on, Stop, the same ask again, and the program cut off. Whatever has a
/// name is whole, and at the end all that was not stopped is there.
#[tokio::test(flavor = "multi_thread")]
async fn anything_in_any_order() {
    let mut seed: u64 = std::env::var("SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(1);
    let mut any = move |n: u64| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed % n };
    for round in 0..6 {
        let w = World::new().await;
        let text = model(400_000, 90);
        w.site.put("/models.example/text.gguf", Made { slow: Duration::from_micros(400), cut: Some(130_000), ..Made::of(&text) });
        let bodies: Vec<Vec<u8>> = (0..4).map(|i| model(300_000 + i * 70_000, i as u8)).collect();
        for (i, b) in bodies.iter().enumerate() { w.site.put(&format!("/models.example/m{i}.gguf"), Made { slow: Duration::from_micros(300), cut: (i % 2 == 0).then_some(90_000), ..Made::of(b) }); }
        let ask = |i: usize| order(&format!("m{i}"), if i < 3 { vec![part(&at_("text.gguf"), "text.gguf", Some(&text)), part(&at_(&format!("m{i}.gguf")), &format!("m{i}.gguf"), Some(&bodies[i]))] } else { vec![part(&at_("m3.gguf"), "m3.gguf", Some(&bodies[3]))] });
        let mut r = w.start();
        let mut ids: Vec<String> = Vec::new();
        for i in 0..4 { ids.push(r.add(ask(i)).await); }
        let mut said = Vec::new();
        for _ in 0..60 {
            tokio::time::sleep(Duration::from_millis(any(25))).await;
            let i = any(4) as usize;
            match any(9) {
                0 | 1 => { said.push(format!("pause {i}")); r.f.act(&ids[i], Act::Pause).await.unwrap(); }
                2..=4 => { said.push(format!("go on {i}")); r.f.act(&ids[i], Act::GoOn).await.unwrap(); }
                5 => { said.push(format!("stop {i}")); r.f.act(&ids[i], Act::Stop).await.unwrap(); }
                6 => { said.push(format!("ask {i}")); match r.f.add(ask(i), None).await { Ok(id) => ids[i] = id, Err(e) => panic!("round {round} {said:?}: {e:?}") } }
                _ => { said.push("cut".into()); r.cut().await; r = w.start(); }
            }
            for (n, b) in [("text.gguf", &text), ("m0.gguf", &bodies[0]), ("m1.gguf", &bodies[1]), ("m2.gguf", &bodies[2]), ("m3.gguf", &bodies[3])] { if let Some(f) = w.file(n) { assert!(f == *b, "round {round}: {n} is not whole after {said:?}"); } }
        }
        for (i, id) in ids.iter_mut().enumerate() { *id = r.add(ask(i)).await; r.f.act(id, Act::GoOn).await.unwrap(); }
        for (i, id) in ids.iter().enumerate() { for _ in 0..4000 {
            let d = r.see(id).await;
            if d["state"] == "done" { break; }
            if d["state"] == "failed" { panic!("round {round} {i}: {d} after {said:?}"); } tokio::time::sleep(Duration::from_millis(5)).await; } assert_eq!(r.see(id).await["state"], "done", "round {round} {i} {said:?}"); }
        assert!(w.file("text.gguf").as_ref() == Some(&text) && (0..4).all(|i| w.file(&format!("m{i}.gguf")).as_ref() == Some(&bodies[i])), "round {round}: something is missing after {said:?}, {:?}", w.names());
        assert!(!w.names().iter().any(|n| n.ends_with(".part")), "{:?}", w.names());
    }
}

// ---- the safeguards that nothing would have noticed breaking (its second look, T1). Each was taken out once, and its test failed.

/// One file of a pick was here before, by hand. Stop takes only what this download brought.
#[tokio::test]
async fn stop_leaves_a_file_that_was_there_before() {
    let w = World::new().await;
    let (mine, big) = (model(100_000, 1), model(900_000, 2));
    w.h.write("Engine/models/mine.gguf", &mine);
    put(&w, "mine.gguf", &mine, 0); put(&w, "big.gguf", &big, 8);
    let r = w.start();
    let id = r.add(order("A", vec![piece("llm", "mine.gguf", "mine.gguf", &mine), piece("llm", "big.gguf", "big.gguf", &big)])).await;
    r.until(&id, |d| d["file"] == 2 && d["have"].as_u64() > Some(150_000)).await;
    r.f.act(&id, Act::Stop).await.unwrap();
    assert_eq!((w.file("mine.gguf"), w.file("big.gguf"), w.site.asked("/models.example/mine.gguf").len()), (Some(mine), None, 0));
}
/// While the rest of a download comes, somebody already uses what is here. Stop leaves that.
#[tokio::test]
async fn stop_leaves_the_model_that_chat_uses() {
    let w = World::new().await;
    let (a, big) = (model(100_000, 1), model(900_000, 2));
    put(&w, "a.gguf", &a, 0); put(&w, "big.gguf", &big, 8);
    let r = w.start();
    let id = r.add(order("A", vec![piece("llm", "a.gguf", "a.gguf", &a), piece("llm", "big.gguf", "big.gguf", &big)])).await;
    r.until(&id, |d| d["file"] == 2 && d["have"].as_u64() > Some(150_000)).await;
    w.h.write("Engine/config/chat-model.json", json!({ "gguf": w.root().join("models/A.gguf") }).to_string());
    r.f.act(&id, Act::Stop).await.unwrap();
    assert_eq!((w.file("a.gguf"), w.file("big.gguf")), (Some(a), None));
}
/// Somebody copies a file of that name in while it is being fetched.
#[tokio::test]
async fn a_file_that_came_meanwhile_is_never_written_over() {
    let w = World::new().await;
    let (theirs, ours) = (model(50_000, 1), model(600_000, 2));
    put(&w, "a.gguf", &ours, 5);
    let r = w.start();
    let id = r.add(order("A", vec![part(&at_("a.gguf"), "a.gguf", Some(&ours))])).await;
    r.until(&id, |d| d["have"].as_u64() > Some(50_000)).await;
    w.h.write("Engine/models/a.gguf", &theirs);
    let d = r.state(&id, "failed").await;
    assert!(d["why"].as_str().unwrap().contains("another version of a.gguf") && w.file("a.gguf").unwrap() == theirs, "{d}");
    // Moved away by the person, then Go on: what was fetched is still good.
    std::fs::remove_file(w.root().join("models/a.gguf")).unwrap();
    r.f.act(&id, Act::GoOn).await.unwrap();
    r.state(&id, "done").await;
    assert_eq!((w.file("a.gguf").unwrap(), w.site.asked("/models.example/a.gguf").len()), (ours, 1));
}
/// There is room for one of them. The second one says so before it starts, and names the first.
#[tokio::test]
async fn the_space_counts_what_others_still_need_and_leaves_some_for_the_computer() {
    let w = World::new().await;
    let (a, b) = (model(600_000, 1), model(300_000, 2));
    put(&w, "a.gguf", &a, 60); put(&w, "b.gguf", &b, 0); // A is still coming when B is looked at, on a slow computer too
    w.free.store(800_000, SeqCst);
    let r = w.start();
    let one = r.add(order("A", vec![part(&at_("a.gguf"), "a.gguf", Some(&a))])).await;
    r.state(&one, "getting").await;
    let two = || order("B", vec![part(&at_("b.gguf"), "b.gguf", Some(&b))]);
    let id = r.add(two()).await;
    let d = r.state(&id, "failed").await;
    assert!(d["code"] == "space" && d["why"].as_str().unwrap().contains("the other downloads still need") && w.site.asked("/models.example/b.gguf").is_empty(), "{d}");
    // It would just fit, and nothing would be left for the computer (1000 bytes in these tests).
    r.f.act(&one, Act::Pause).await.unwrap();
    w.free.store(b.len() as u64 + 999, SeqCst);
    r.f.act(&id, Act::GoOn).await.unwrap();
    assert_eq!(r.until(&id, |d| d["state"] == "failed" || d["state"] == "done").await["state"], "failed");
    w.free.store(b.len() as u64 + 1000, SeqCst);
    r.f.act(&id, Act::GoOn).await.unwrap();
    assert_eq!(r.until(&id, |d| d["state"] == "failed" || d["state"] == "done").await["state"], "done");
    let p = Pace::usual(Duration::from_secs(60));
    assert_eq!((p.spare, p.least), (5 * GB, GB), "in real life");
}
/// The mark beside a file says which version it is.
#[tokio::test]
async fn the_checksum_in_the_mark_is_compared() {
    let w = World::new().await;
    let (old, new) = (model(100_000, 1), model(100_000, 2));
    w.h.write("Engine/models/a.gguf", &old); w.h.write("Engine/models/a.gguf.done", sha256_hex(&old));
    put(&w, "a.gguf", &new, 0);
    let r = w.start();
    let id = r.add(order("A", vec![part(&at_("a.gguf"), "a.gguf", Some(&new))])).await;
    let d = r.until(&id, |d| matches!(d["state"].as_str(), Some("done" | "failed"))).await;
    assert!(d["state"] == "failed" && d["why"].as_str().unwrap().contains("another version") && w.file("a.gguf").unwrap() == old, "{d}");
}
/// Asked to go on in the middle, the site goes on somewhere else. Without a checksum only the place that it names tells.
#[tokio::test]
async fn a_site_that_goes_on_at_another_place() {
    let w = World::new().await;
    let a = model(900_000, 1);
    w.site.put(PA, Made { cut: Some(300_000), cuts: 1, off: 7, ..Made::of(&a) });
    let r = w.start();
    let id = r.add(order("A", vec![Part { bytes: Some(a.len() as u64), ..part(A, "a.gguf", None) }])).await;
    let d = r.until(&id, |d| matches!(d["state"].as_str(), Some("done" | "failed"))).await;
    assert!(d["state"] == "done" && w.file("a.gguf").unwrap() == a, "{} and it is {}", d["state"], w.file("a.gguf").is_some_and(|f| f == a));
}

// ---- S2 and S3 of the second look
/// The finished one is off the list (cleared, or a week old). It still needs its files.
#[tokio::test]
async fn stop_after_the_finished_one_left_the_list() {
    let w = World::new().await;
    let (text, a, b) = (model(100_000, 1), model(900_000, 2), model(100_000, 3));
    put(&w, "text.gguf", &text, 0); put(&w, "a.gguf", &a, 8); put(&w, "b.gguf", &b, 0);
    let r = w.start();
    let set = |n: &str, x: &[u8]| order(n, vec![piece("llm", "text.gguf", "text.gguf", &text), piece("llm", &format!("{n}.gguf"), &format!("{n}.gguf"), x)]);
    let one = r.add(set("a", &a)).await;
    r.until(&one, |d| d["file"] == 2 && d["have"].as_u64() > Some(150_000)).await;
    r.f.act(&one, Act::Pause).await.unwrap();
    let two = r.add(set("b", &b)).await;
    r.state(&two, "done").await;
    r.f.clear().await.unwrap();
    r.f.act(&one, Act::Stop).await.unwrap();
    assert_eq!(w.file("text.gguf"), Some(text), "Stop took a part that a finished model needs");
}
/// A small text file has no checksum. Two versions of it can be equally long.
#[tokio::test]
async fn an_equally_long_version_without_a_checksum() {
    let w = World::new().await;
    let (old, new) = (br#"{"layers": 24, "and": "so on and so forth, a little longer than 64 bytes"}"#, br#"{"layers": 32, "and": "so on and so forth, a little longer than 64 bytes"}"#);
    w.h.write("Engine/audio/ace-step/checkpoints/vae/config.json", old);
    put(&w, "config.json", new, 0);
    let r = w.start();
    let id = r.add(Order { feature: "music".into(), ..order("Song", vec![Part { sha: String::new(), ..piece("music", "config.json", "vae/config.json", new) }]) }).await;
    r.state(&id, "done").await;
    assert_eq!(std::fs::read(models::place(&w.root(), "music", "vae/config.json").unwrap()).unwrap(), new);
    // From Hugging Face: it says the checksum when it is asked, so an equally big older model is seen.
    let (old, new) = (model(100_000, 1), model(100_000, 2));
    w.h.write("Engine/models/a.gguf", &old); w.h.write("Engine/models/a.gguf.done", "");
    w.site.put("/huggingface.co/m/r/resolve/main/a.gguf", Made { sha: Some(sha256_hex(&new)), ..Made::of(&new) });
    let id = r.add(order("A", vec![Part { bytes: Some(new.len() as u64), ..part("https://huggingface.co/m/r/resolve/main/a.gguf", "a.gguf", None) }])).await;
    assert!(r.state(&id, "failed").await["why"].as_str().unwrap().contains("another version"));
}
