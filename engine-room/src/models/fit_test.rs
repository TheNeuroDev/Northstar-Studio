//! The fit rule: against what llama.cpp itself says that made-up models need, and on computers of every size.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::{*, super::gguf::tests::{made, mixed, unseen}};

/// Made by tests/measure_llama.cpp with llama.cpp of Dec 2026 (ggml f5e6915), in KiB: what lies on the card (model, KV, compute) and in the memory
/// (model, compute). The card was a stand-in: these are the sizes that llama.cpp asks a card for, not what a driver takes besides.
/// name, context, kv_type, -ub, --n-cpu-moe
type Row = (&'static str, u64, &'static str, u64, usize, [u64; 5]);
const MEASURED: &[Row] = &[
    ("llama-8b", 32768, "q8_0", 512, 0, [4255736, 2230784, 151566, 288576, 65554]),
    ("llama-8b", 32768, "f16", 512, 0, [4255736, 4194304, 151566, 288576, 65554]),
    ("llama-8b", 65536, "q8_0", 512, 0, [4255736, 4459008, 184334, 288576, 98322]),
    ("llama-8b", 65536, "q8_0", 2048, 0, [4255736, 4459008, 737336, 288576, 393288]),
    ("llama-8b", 131072, "q8_0", 512, 0, [4255736, 8915456, 249870, 288576, 163858]),
    ("qwen3moe-30b", 32768, "q8_0", 512, 0, [16722158, 1675008, 118798, 170928, 49170]),
    ("qwen3moe-30b", 32768, "q8_0", 512, 99, [796910, 1675008, 81934, 16096176, 86034]),
    ("qwen3moe-30b", 32768, "f16", 512, 0, [16722158, 3145728, 118798, 170928, 49170]),
    ("qwen3moe-30b", 32768, "f16", 512, 99, [796910, 3145728, 81934, 16096176, 86034]),
    ("qwen3moe-30b", 65536, "q8_0", 512, 0, [16722158, 3346176, 151566, 170928, 81938]),
    ("qwen3moe-30b", 65536, "q8_0", 512, 99, [796910, 3346176, 114702, 16096176, 106514]),
    ("qwen3moe-30b", 65536, "q8_0", 2048, 0, [16722158, 3346176, 606264, 170928, 327752]),
    ("qwen3moe-30b", 65536, "q8_0", 2048, 99, [796910, 3346176, 458808, 16096176, 426056]),
    ("qwen3moe-30b", 131072, "q8_0", 512, 0, [16722158, 6688512, 217102, 170928, 147474]),
    ("qwen3moe-30b", 131072, "q8_0", 512, 99, [796910, 6688512, 180238, 16096176, 147474]),
    ("qwen3moe-30b", 65536, "q8_0", 512, 10, [13404398, 3346176, 151566, 3488688, 106514]),
    ("qwen3moe-30b", 65536, "q8_0", 512, 24, [8759534, 3346176, 151566, 8133552, 106514]),
    ("gemma3-12b", 32768, "q8_0", 512, 0, [6465846, 1388288, 157208, 553095, 65052]),
    ("gemma3-12b", 32768, "f16", 512, 0, [6465846, 2588672, 157208, 553095, 65052]),
    ("gemma3-12b", 65536, "q8_0", 512, 0, [6465846, 2502400, 189976, 553095, 97820]),
    ("gemma3-12b", 65536, "q8_0", 2048, 0, [6465846, 2763520, 766048, 553095, 397424]),
    ("gemma3-12b", 131072, "q8_0", 512, 0, [6465846, 4730624, 255512, 553095, 163356]),
    ("glm4-9b", 32768, "q8_0", 512, 0, [4946576, 699520, 146958, 340992, 65554]),
    ("glm4-9b", 32768, "f16", 512, 0, [4946576, 1310720, 146958, 340992, 65554]),
    ("glm4-9b", 65536, "q8_0", 512, 0, [4946576, 1395840, 179726, 340992, 98322]),
    ("glm4-9b", 65536, "q8_0", 2048, 0, [4946576, 1395840, 718904, 340992, 393288]),
    ("glm4-9b", 131072, "q8_0", 512, 0, [4946576, 2788480, 245262, 340992, 163858]),
    ("qwen35moe-35b", 32768, "q8_0", 512, 0, [18976090, 415200, 106516, 279360, 49176]),
    ("qwen35moe-35b", 32768, "q8_0", 512, 99, [1281370, 415200, 114692, 17974080, 98839]),
    ("qwen35moe-35b", 32768, "f16", 512, 0, [18976090, 719680, 106516, 279360, 49176]),
    ("qwen35moe-35b", 32768, "f16", 512, 99, [1281370, 719680, 114692, 17974080, 98839]),
    ("qwen35moe-35b", 65536, "q8_0", 512, 0, [18976090, 763360, 139284, 279360, 81944]),
    ("qwen35moe-35b", 65536, "q8_0", 512, 99, [1281370, 763360, 147460, 17974080, 131607]),
    ("qwen35moe-35b", 65536, "q8_0", 2048, 0, [18976090, 763360, 557136, 279360, 327776]),
    ("qwen35moe-35b", 65536, "q8_0", 2048, 99, [1281370, 763360, 589840, 17974080, 526431]),
    ("qwen35moe-35b", 131072, "q8_0", 512, 0, [18976090, 1459680, 204820, 279360, 147480]),
    ("qwen35moe-35b", 131072, "q8_0", 512, 99, [1281370, 1459680, 212996, 17974080, 197143]),
    ("qwen35moe-35b", 32768, "q8_0", 512, 10, [14552410, 415200, 114692, 4703040, 98839]),
    ("qwen35moe-35b", 32768, "q8_0", 512, 24, [8359258, 415200, 114692, 10896192, 98839]),
    ("qwen3-4b", 32768, "q8_0", 512, 0, [2210266, 2509632, 111630, 213660, 53266]),
    ("qwen3-4b", 32768, "f16", 512, 0, [2210266, 4718592, 111630, 213660, 53266]),
    ("qwen3-4b", 65536, "q8_0", 512, 0, [2210266, 5016384, 144398, 213660, 86034]),
    ("qwen3-4b", 65536, "q8_0", 2048, 0, [2210266, 5016384, 577592, 213660, 344136]),
    ("qwen3-4b", 131072, "q8_0", 512, 0, [2210266, 10029888, 209934, 213660, 151570]),
    // The next two were not looked at when the rule was written.
    ("gpt-oss-20b", 32768, "q8_0", 512, 0, [11211657, 428352, 125718, 600907, 56602]),
    ("gpt-oss-20b", 65536, "q8_0", 512, 0, [11211657, 846144, 158486, 600907, 89370]),
    ("gpt-oss-20b", 131072, "q8_0", 512, 0, [11211657, 1681728, 224022, 600907, 154906]),
    ("gpt-oss-20b", 65536, "q8_0", 2048, 0, [11211657, 865728, 640088, 600907, 363624]),
    ("gpt-oss-20b", 65536, "q8_0", 512, 99, [1271337, 846144, 112398, 10541227, 146970]),
    ("phi4-14b", 32768, "f16", 512, 0, [7901220, 6553600, 181262, 282240, 73746]),
    ("phi4-14b", 65536, "f16", 512, 0, [7901220, 13107200, 214030, 282240, 106514]),
    ("phi4-14b", 131072, "f16", 512, 0, [7901220, 26214400, 279566, 282240, 172050]),
    ("phi4-14b", 65536, "f16", 2048, 0, [7901220, 13107200, 856120, 282240, 426056]),
];
const KB: u64 = 1024;

#[test]
fn as_much_as_llama_cpp_says() {
    let all: Vec<_> = made().into_iter().chain(unseen()).collect();
    let mut worst = (0.0f64, String::new());
    for (name, ctx, kept, batch, aside, m) in MEASURED {
        let h = all.iter().find(|a| a.0 == *name).unwrap().1.read();
        let n = needs(&h, Way { ctx: *ctx, kept: Kept::of(kept), batch: *batch, aside: *aside });
        let off = |a: u64, b: u64| (a as f64 / b as f64 - 1.0) * 100.0;
        let (card, ram) = ((m[0] + m[1] + m[2]) * KB, (m[3] + m[4]) * KB);
        let (c, r) = (off(n.card(), card), off(n.ram + n.ram_work, ram));
        println!("{name:14} {ctx:6} {kept:4} -ub {batch:4} moe {aside:2}: card {:6.2} GB, said {:6.2} ({c:+.1} %) model {:+.1} KV {:+.1} compute {:+.1}; ram {:6.2}, said {:6.2} ({r:+.1} %)", card as f64 / GB as f64, n.card() as f64 / GB as f64, off(n.weights, m[0] * KB), off(n.talk, m[1] * KB), off(n.work, m[2] * KB), ram as f64 / GB as f64, (n.ram + n.ram_work) as f64 / GB as f64);
        if c.abs() > worst.0 { worst = (c.abs(), format!("{name} {ctx}")); }
        assert!(c.abs() < 10.0 && r.abs() < 10.0, "{name} {ctx} {kept} {batch} {aside}: {n:?}");
    }
    println!("the furthest off on the card: {worst:?}");
}

fn gb(n: f64) -> u64 { (n * GB as f64) as u64 }
fn room(card: f64, ram: f64) -> Room { Room { card: gb(card), ram: gb(ram) } }
fn stages(text: f64, main: f64, vae: f64) -> Stages { Stages { text: gb(text), main: gb(main), vae: gb(vae), all: gb(text + main + vae) } }
/// Until Dec 2026 (desktop\gw\picker.ps1): everything together on the card, and with less than a twentieth of it left it was not suggested.
fn before(card: f64, s: Stages, work: f64) -> bool { (s.all as f64 / GB as f64) + work <= card * 0.95 }

/// The laptop on Dec 30: 6 GB on the card, and not one picture, edit, video or music model was suggested.
#[test]
fn a_small_card_gets_picture_models() {
    use Runs::{No, Slowly, Well};
    // Sizes as the files on Hugging Face have them: text, model, VAE, and what drawing takes beside them (picker-families.json).
    let l = [
        ("SDXL, one file", stages(0.0, 6.5, 0.0), 2.0, [Slowly, Slowly, Well, Well]),
        ("SDXL Q4", stages(1.6, 2.6, 0.2), 2.0, [Well, Well, Well, Well]),
        ("Z-Image Turbo Q4", stages(2.5, 3.9, 0.33), 1.5, [Slowly, Slowly, Well, Well]),
        ("FLUX.2 Klein 4B Q4", stages(2.5, 2.6, 0.33), 2.0, [Well, Well, Well, Well]),
        ("Qwen Image Edit Q4", stages(4.7, 13.0, 0.25), 3.0, [No, Slowly, Slowly, Well]),
        ("Wan 2.2 5B Q4", stages(3.7, 3.4, 1.4), 4.0, [Slowly, Slowly, Well, Well]),
        ("Wan 2.2 A14B", Stages { text: gb(3.7), main: gb(9.0), vae: gb(0.25), all: gb(3.7 + 18.0 + 0.25) }, 5.0, [No, Slowly, Slowly, Well]),
        ("a model of 40 GB", stages(5.0, 40.0, 0.3), 3.0, [No, No, No, Slowly]),
    ];
    let suggested = l.iter().filter(|m| before(6.0, m.1, m.2)).count();
    assert_eq!(suggested, 0, "what the laptop showed");
    for (name, s, work, expect) in l {
        let got = [room(6.0, 16.0), room(6.0, 32.0), room(12.0, 32.0), room(24.0, 64.0)].map(|r| picture(r, s, gb(work)));
        assert_eq!(got.each_ref().map(|f| f.runs), expect, "{name}: {got:#?}");
        assert!(got.iter().all(|f| !f.why.is_empty() && f.card >= s.main && f.ram >= s.all));
    }
    // Ten bytes too many on the card is slower, not impossible. Too much for the memory is.
    assert_eq!((picture(room(6.0, 8.0), stages(2.5, 3.9, 0.33), gb(1.5)).runs, picture(room(4.0, 32.0), stages(3.7, 9.0, 0.25), gb(5.0)).runs), (No, No));
    assert!(picture(room(6.0, 8.0), stages(2.5, 3.9, 0.33), gb(1.5)).why.starts_with("It needs about 7.3 GB of this computer's memory, and about 3.0 GB can be free"));
    // Without a card: small ones take minutes, a film would take a day.
    assert_eq!([(1.6, 2.6, 1.5), (3.7, 9.0, 5.0)].map(|(t, m, w)| picture(room(0.0, 32.0), stages(t, m, 0.3), gb(w)).runs), [Slowly, No]);
    // The memory can't be read: the card alone decides.
    assert_eq!(picture(room(12.0, 0.0), stages(2.5, 3.9, 0.33), gb(1.5)).runs, Well);
    // ACE-Step with its small planner, and Chatterbox.
    assert_eq!([6.0, 12.0, 0.0, 4.0].map(|c| together(room(c, 16.0), gb(7.5), gb(2.0)).runs), [Slowly, Well, No, No]);
    assert_eq!([6.0, 12.0, 0.0, 4.0].map(|c| together(room(c, 16.0), gb(3.0), gb(2.0)).runs), [Well, Well, Slowly, Slowly]);
}
/// The same laptop called a 35B chat model "Fast".
#[test]
fn a_big_chat_model_is_not_promised_to_a_small_card() {
    let h = mixed(256).read();
    assert!((17.0..20.0).contains(&(h.bytes() as f64 / GB as f64)));
    for ram in [16.0, 24.0, 32.0, 40.0, 64.0, 128.0, 0.0] {
        let l = contexts(room(6.0, ram), &h, gb(0.9));
        assert!(l.iter().all(|c| c.fits.runs != Runs::Well), "{ram}: {l:?}");
        assert_eq!(l[0].fits.runs, if (1.0..24.0).contains(&ram) { Runs::No } else { Runs::Slowly }, "{ram}: {l:?}");
    }

}
fn show(l: &[Context]) -> Vec<(&'static str, &'static str, bool)> { l.iter().map(|c| (c.name, c.fits.runs.word(), c.best)).collect() }
#[test]
fn labels_on_every_kind_of_computer() {
    let all: Vec<_> = made().into_iter().chain(unseen()).collect();
    let h = |n: &str| all.iter().find(|a| a.0 == n).unwrap().1.read();
    let on = |n: &str, card: f64, ram: f64| show(&contexts(room(card, ram), &h(n), 0));
    assert_eq!(on("llama-8b", 12.0, 32.0), [("Short", "well", false), ("Medium", "well", true), ("Long", "slowly", false)]);
    assert_eq!(on("llama-8b", 24.0, 32.0), [("Short", "well", false), ("Medium", "well", false), ("Long", "well", true)]);
    assert_eq!(on("glm4-9b", 6.0, 16.0), [("Short", "slowly", true), ("Medium", "slowly", false), ("Long", "slowly", false)], "0.8 GB too big");
    assert_eq!(on("qwen3-4b", 6.0, 16.0), [("Short", "well", true)], "made for 40,960");
    // A mixture that is bigger than the card runs well when the memory holds the rest easily, and a third of it is on the card.
    assert_eq!(on("qwen3moe-30b", 12.0, 32.0)[0], ("Short", "well", false));
    assert_eq!(on("qwen3moe-30b", 12.0, 16.0)[0], ("Short", "slowly", true));
    assert_eq!(on("qwen3moe-30b", 6.0, 16.0), [("Short", "no", true)], "always one, so that a person can try it anyway");
    // The desktop's own model: 33 GB, 12 GB on the card, 32 GB of memory. It works there, and nobody says that it does so well.
    let mut big = mixed(256); for t in &mut big.t { if t.0.contains("_exps") { t.2 = 8; } }
    let big = big.read();
    assert!((30.0..35.0).contains(&(big.bytes() as f64 / GB as f64)), "{}", big.bytes() >> 30);
    assert_eq!((chat(room(12.0, 32.0), &big, 0, Way::usual(32_768)).runs, chat(room(12.0, 24.0), &big, 0, Way::usual(32_768)).runs, chat(room(24.0, 64.0), &big, 0, Way::usual(32_768)).runs), (Runs::Slowly, Runs::No, Runs::Well));
    // Dense and far too big: two words a second is the least. A layer or two too big: the memory gives those in 25 thousandths of a second.
    assert_eq!((on("phi4-14b", 6.0, 64.0)[0].1, on("phi4-14b", 12.0, 32.0)[0].1), ("slowly", "well"));
    assert_eq!(chat(room(12.0, 128.0), &guess(gb(40.0), 70.0, 0.0, 131_072), 0, Way::usual(32_768)).runs, Runs::No);
    // No card at all.
    let tiny = guess(gb(1.1), 1.7, 0.0, 40_960);
    assert_eq!((show(&contexts(room(0.0, 16.0), &tiny, 0)), on("qwen3-4b", 0.0, 16.0), on("llama-8b", 0.0, 8.0)), (vec![("Short", "well", true)], vec![("Short", "slowly", true)], vec![("Short", "no", true)]));
    assert_eq!(on("llama-8b", 0.0, 32.0), [("Short", "slowly", true), ("Medium", "slowly", false), ("Long", "slowly", false)], "a long talk is never promised without a card");
    assert_eq!((on("qwen3moe-30b", 0.0, 32.0)[0].1, on("phi4-14b", 0.0, 64.0)[0].1), ("slowly", "slowly"));
}
#[test]
fn lengths_of_context() {
    let mut h = made().remove(0).1.read();
    let r = room(24.0, 64.0);
    let l = |h: &Head| contexts(r, h, 0).iter().map(|c| (c.ctx, c.name, c.pages)).collect::<Vec<_>>();
    assert_eq!(l(&h), [(32_768, "Short", 50), (65_536, "Medium", 100), (131_072, "Long", 200)]);
    h.ctx = 8192;
    assert_eq!(l(&h), [(8192, "Short", 13)]);
    h.ctx = 40_960;
    assert_eq!(l(&h).len(), 1);
    h.ctx = 0;
    assert_eq!(l(&h).len(), 3, "it doesn't say");
    h.ctx = 65_536;
    assert_eq!(serde_json::Value::from(contexts(r, &h, 0).iter().map(Context::write).collect::<Vec<_>>()), serde_json::json!([{ "ctx": 32768, "name": "Short", "pages": 50, "runs": "well" }, { "ctx": 65536, "name": "Medium", "pages": 100, "runs": "well", "best": true }]));
}
/// A list says how big a model is and no more. The label may differ from the one that the file's head gives, but not by two.
#[test]
fn a_guess_from_the_size_is_near() {
    let place = |r: Runs| match r { Runs::Well => 0i32, Runs::Slowly => 1, Runs::No => 2 };
    for (n, m) in made() {
        let (b, active) = match n { "llama-8b" => (8.0, 0.0), "qwen3moe-30b" => (30.5, 3.3), "gemma3-12b" => (12.0, 0.0), "glm4-9b" => (9.4, 0.0), "qwen35moe-35b" => (35.0, 3.0), _ => (4.0, 0.0) };
        let (h, mut same) = (m.read(), 0);
        let g = guess(h.bytes(), b, active, h.ctx);
        for (c, r) in [(6.0, 16.0), (6.0, 32.0), (8.0, 16.0), (12.0, 32.0), (16.0, 32.0), (24.0, 64.0), (0.0, 16.0)] {
            let (a, x) = (chat(room(c, r), &h, 0, Way::usual(32_768)).runs, chat(room(c, r), &g, 0, Way::usual(32_768)).runs);
            assert!((place(a) - place(x)).abs() < 2, "{n} on {c} and {r} GB: {a:?}, guessed {x:?}");
            same += i32::from(a == x);
        }
        assert!(same >= 5, "{n}: {same} of 7");
    }
    for (b, a) in [(f64::NAN, f64::NAN), (-1.0, 0.0), (0.0, 0.0), (f64::INFINITY, 1.0)] { let _ = contexts(room(12.0, 32.0), &guess(0, b, a, 0), 0); let _ = contexts(room(12.0, 32.0), &guess(u64::MAX / 4, b, a, 0), 0); }
}
#[test]
fn what_each_feature_can_use() {
    let c = |vendor, memory: f64| Card { vendor, name: "made up".into(), memory: gb(memory), uuid: String::new(), more: false };
    let ram = gb(32.0);
    let of = |v, m, f| Room::of(&c(v, m), ram, f).map(|r| (r.card >> 30, r.ram >> 30));
    assert_eq!(["chat", "image", "edit", "upscale", "video", "voice", "music"].map(|f| of(Vendor::Nvidia, 12.0, f)), [Some((12, 32)); 7]);
    assert_eq!([of(Vendor::Amd, 16.0, "chat"), of(Vendor::Amd, 16.0, "video"), of(Vendor::Amd, 16.0, "voice"), of(Vendor::Amd, 16.0, "music")], [Some((16, 32)), Some((16, 32)), Some((0, 32)), None]);
    assert_eq!(of(Vendor::None, 0.0, "chat"), Some((0, 32)));
    // Inside the processor: one memory for both, counted once.
    let r = Room::of(&c(Vendor::Amd, 0.5), ram, "chat").unwrap();
    // What Windows and Northstar need goes off once: 8 GB leave 3, of which 2 are for the model.
    assert_eq!((r.on_card() >> 20, (r.on_card() + r.in_ram() + SYSTEM) >> 20), (6144, 32 << 10));
    let small = Room::of(&c(Vendor::Amd, 0.5), gb(8.0), "chat").unwrap();
    assert_eq!((small.on_card() >> 20, small.in_ram() >> 20), (2048, 1024));
    assert_eq!(chat(small, &guess(gb(0.75), 1.2, 0.0, 131_072), 0, Way::usual(8192)).runs, Runs::Well);
    assert_eq!(Room::of(&c(Vendor::Amd, 0.5), gb(4.0), "chat").unwrap(), Room { card: 0, ram: gb(4.0) });
    assert_eq!((chat(r, &made().remove(0).1.read(), 0, Way::usual(8192)).runs, chat(r, &made().remove(2).1.read(), 0, Way::usual(8192)).runs), (Runs::Well, Runs::Slowly));
}

/// Everybody can run at least a small model (decided Dec 29): 8 GB of memory and no graphics card, or one inside the processor.
#[test]
fn a_small_computer_gets_small_models() {
    let none = room(0.0, 8.0);
    let show = |r: Room, bytes: f64, b: f64, ctx: u64| contexts(r, &guess(gb(bytes), b, 0.0, ctx), 0).into_iter().map(|c| (c.name, c.fits.runs.word(), c.best)).collect::<Vec<_>>();
    for (bytes, b, ctx) in [(0.6, 0.6, 40_960), (0.75, 1.24, 131_072), (1.1, 1.7, 40_960)] { let l = show(none, bytes, b, ctx); assert!(l.iter().any(|c| c.1 == "well" && c.2) && matches!(l[0].0, "Tiny" | "Small"), "{b}: {l:?}"); }
    assert_ne!(show(none, 1.9, 3.2, 131_072)[0].1, "no", "3B: slowly, but it runs");
    assert_eq!(show(none, 4.9, 8.0, 131_072), [("Short", "no", true)], "8B is too much for it at any length");
    let inside = Room::of(&Card { vendor: Vendor::Amd, name: "made up".into(), memory: gb(0.5), uuid: String::new(), more: false }, gb(8.0), "chat").unwrap();
    assert!(show(inside, 0.75, 1.24, 131_072).iter().any(|c| c.1 == "well"), "{:?}", show(inside, 0.75, 1.24, 131_072));
    // A computer that is strong enough for the usual lengths is offered no shorter ones.
    assert!(show(room(12.0, 32.0), 5.0, 8.0, 131_072).iter().all(|c| !matches!(c.0, "Tiny" | "Small")));
    // A 4 GB card: these said "slowly", because the guess took them for longer models than they are.
    for (bytes, b) in [(0.6, 0.6), (0.75, 1.24), (1.1, 1.7)] { let l = show(room(4.0, 8.0), bytes, b, 131_072); assert!(l.iter().any(|c| c.0 == "Short" && c.1 == "well"), "{b}: {l:?}"); }
}
