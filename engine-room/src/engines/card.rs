//! Which graphics card the engines run on, and which build of them. The two tables and the finder come from the AMD branch
//! (desktop\gw\gpu.ps1 there). A new kind of card is a new line in them.
use crate::platform::{self, Adapter};
use serde_json::{Value, json};
use std::{sync::{Arc, Mutex, OnceLock}, time::{Duration, Instant}};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vendor {
    /// CUDA builds, as always.
    Nvidia,
    /// Vulkan builds, which need only the card's normal driver.
    Amd,
    /// No card that an engine can use: the processor does it, slowly.
    None,
}
impl Vendor {
    pub fn word(self) -> &'static str { match self { Vendor::Nvidia => "nvidia", Vendor::Amd => "amd", Vendor::None => "none" } }
    /// The end of the engines' folder names (llama.cpp-vulkan, sd-vulkan).
    pub fn folder(self) -> &'static str { if self == Vendor::Amd { "-vulkan" } else { "" } }
    /// "gpu", "cpu" (works, slower) or "no".
    /// Voice needs PyTorch, whose AMD build is for Linux. Clip's Whisper uses a card through CUDA only. ACE-Step's AMD build is a separate
    /// set-up that Northstar doesn't do yet.
    pub fn runs(self, feature: &str) -> &'static str {
        match (self, feature) { (Vendor::Nvidia, _) => "gpu", (Vendor::Amd, "voice" | "clip") => "cpu", (Vendor::Amd, "music") => "no", (Vendor::Amd, _) => "gpu", (Vendor::None, _) => "cpu" }
    }
}
/// One NVIDIA card, as its own driver describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Nv { pub uuid: String, pub name: String, pub memory: u64 }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub vendor: Vendor,
    pub name: String,
    /// Bytes. 0: not known.
    pub memory: u64,
    /// NVIDIA's own number for this card, which never changes when another card is put in.
    pub uuid: String,
    /// More than one card could do it.
    pub more: bool,
}
impl Card {
    pub fn write(&self) -> Value {
        let with = |how: &str| ["chat", "clip", "image", "music", "voice"].into_iter().filter(|f| self.vendor.runs(f) == how).collect::<Vec<_>>();
        json!({ "vendor": self.vendor.word(), "name": self.name, "memory": self.memory, "cpu": with("cpu"), "no": with("no") })
    }
    /// Only this card is there for the engine, whatever else is in the computer. `vulkan`: its number in Vulkan's own list, when there
    /// is more than one.
    pub fn pin(&self, vulkan: Option<usize>) -> Vec<(String, String)> {
        let e = |k: &str, v: String| (k.to_string(), v);
        match self.vendor {
            Vendor::Nvidia if !self.uuid.is_empty() => vec![e("CUDA_VISIBLE_DEVICES", self.uuid.clone())],
            Vendor::Nvidia => Vec::new(),
            Vendor::Amd => { let mut l = vec![e("CUDA_VISIBLE_DEVICES", "-1".into())]; if let Some(n) = vulkan { l.push(e("GGML_VK_VISIBLE_DEVICES", n.to_string())); } l }
            Vendor::None => vec![e("CUDA_VISIBLE_DEVICES", "-1".into())],
        }
    }
}
/// config\northstar.json: "gpu" is auto (or left out), nvidia, amd or none. "gpuCard" is a part of the name of the card to use, when
/// there are two. Without it the one with the most memory of its own is taken, never the small one inside the processor.
pub fn choose(seen: &[Adapter], nvidia: &[Nv], want: &str, name: &str) -> Card {
    let of = |v: &str| seen.iter().filter(|a| a.vendor == v).collect::<Vec<_>>();
    let vendor = match want.trim().to_ascii_lowercase().as_str() {
        "nvidia" => Vendor::Nvidia, "amd" => Vendor::Amd, "none" => Vendor::None,
        // NVIDIA's driver can stay behind after its card was taken out. It then lists no card.
        _ if !nvidia.is_empty() || !of("10de").is_empty() => Vendor::Nvidia,
        _ if !of("1002").is_empty() => Vendor::Amd,
        _ => Vendor::None,
    };
    let part = name.trim().to_ascii_lowercase();
    let pick = |l: Vec<Nv>| -> Card {
        let best = l.iter().filter(|c| !part.is_empty() && c.name.to_ascii_lowercase().contains(&part)).max_by_key(|c| c.memory).or_else(|| l.iter().max_by_key(|c| c.memory));
        best.map_or(Card { vendor, name: String::new(), memory: 0, uuid: String::new(), more: false }, |c| Card { vendor, name: c.name.clone(), memory: c.memory, uuid: c.uuid.clone(), more: l.len() > 1 })
    };
    let plain = |l: Vec<&Adapter>| l.into_iter().map(|a| Nv { uuid: String::new(), name: a.name.clone(), memory: a.memory }).collect::<Vec<_>>();
    match vendor {
        Vendor::Nvidia if !nvidia.is_empty() => pick(nvidia.to_vec()),
        Vendor::Nvidia => pick(plain(of("10de"))),
        // "amd" set by hand on a computer without one: that is how the Vulkan builds are tried, on the card that is there.
        Vendor::Amd => { let l = of("1002"); pick(plain(if l.is_empty() { seen.iter().collect() } else { l })) }
        Vendor::None => pick(Vec::new()),
    }
}
/// The card's number in what `llama-server --list-devices` prints: "  Vulkan1: AMD Radeon ... (16368 MiB, 15800 MiB free)".
pub fn vulkan_number(list: &str, name: &str) -> Option<usize> {
    let name = name.trim().to_ascii_lowercase();
    list.lines().filter_map(|l| l.trim().strip_prefix("Vulkan")?.split_once(':')).find(|(_, n)| !name.is_empty() && n.to_ascii_lowercase().contains(&name)).and_then(|(n, _)| n.trim().parse().ok())
}

/// NVIDIA's own meter (NVML, part of the driver).
pub struct Nvidia(nvml_wrapper::Nvml);
impl Nvidia {
    pub fn open() -> Option<Nvidia> { nvml_wrapper::Nvml::init().ok().map(Nvidia) }
    pub fn cards(&self) -> Vec<Nv> {
        (0..self.0.device_count().unwrap_or(0)).filter_map(|i| { let d = self.0.device_by_index(i).ok()?; Some(Nv { uuid: d.uuid().ok()?, name: d.name().unwrap_or_default(), memory: d.memory_info().map_or(0, |m| m.total) }) }).collect()
    }
    /// What is used of this card's memory, by all programs together, and all it has.
    pub fn memory(&self, uuid: &str) -> Option<(u64, u64)> { let m = if uuid.is_empty() { self.0.device_by_index(0) } else { self.0.device_by_uuid(uuid) }.ok()?.memory_info().ok()?; Some((m.used, m.total)) }
    /// What this card says it draws right now. Never a guess: a card that doesn't say gives nothing.
    pub fn watts(&self, uuid: &str) -> Option<f64> { self.0.device_by_uuid(uuid).ok()?.power_usage().ok().map(|mw| f64::from(mw) / 1000.0) }
}
/// How much of the card's memory is used, and how much it has, in bytes. None: it can't say right now, or there is no card.
pub type Bytes = Option<(u64, u64)>;
pub type Look = Box<dyn Fn() -> Bytes + Send + Sync>;
/// Asks NVIDIA's own meter, else Windows' counters.
pub fn look(card: &Card, nvidia: Option<Arc<Nvidia>>) -> Option<Look> {
    let (uuid, name) = (card.uuid.clone(), card.name.clone());
    match card.vendor { Vendor::None => None, Vendor::Nvidia => Some(Box::new(move || nvidia.as_ref().and_then(|n| n.memory(&uuid)).or_else(|| platform::card_in_use(&name)))), Vendor::Amd => Some(Box::new(move || platform::card_in_use(&name))) }
}
/// The card's memory for everybody who asks. The card itself is asked at most every two seconds.
#[derive(Default)]
pub struct InUse { look: OnceLock<Look>, last: Mutex<Option<(Instant, Bytes)>> }
impl InUse {
    pub fn set(&self, l: Look) { let _ = self.look.set(l); }
    /// What the card says this very moment. It can take some milliseconds, so not in a task that others wait for.
    pub fn fresh(&self) -> Bytes {
        let r = self.look.get().and_then(|l| l()).filter(|(used, all)| *all > 0 && used <= all);
        if let Ok(mut l) = self.last.lock() { *l = Some((Instant::now(), r)); }
        r
    }
    pub fn now(&self) -> Bytes {
        if let Ok(l) = self.last.lock() && let Some((t, r)) = *l && t.elapsed() < Duration::from_secs(2) { return r; }
        self.fresh()
    }
    /// For the page: {"used": bytes, "total": bytes}, or null.
    pub fn write(&self) -> Value { self.now().map_or(Value::Null, |(used, total)| json!({ "used": used, "total": total })) }
}
/// Looks once at a start: a card doesn't change while the computer is on.
pub fn find(nvidia: Option<&Nvidia>, settings: &Value) -> Card {
    let text = |k: &str| settings.get(k).and_then(Value::as_str).unwrap_or_default();
    choose(&platform::adapters(), &nvidia.map(Nvidia::cards).unwrap_or_default(), text("gpu"), text("gpuCard"))
}

#[cfg(test)]
mod tests {
    use super::*;
    const GB: u64 = 1 << 30;
    fn a(vendor: &str, name: &str, gb: u64) -> Adapter { Adapter { vendor: vendor.into(), name: name.into(), memory: gb * GB } }
    fn n(name: &str, gb: u64) -> Nv { Nv { uuid: format!("GPU-{name}"), name: name.into(), memory: gb * GB } }
    #[test]
    fn every_kind_of_computer() {
        let (big, small, amd, inside, intel) = (a("10de", "Big", 16), a("10de", "Small", 8), a("1002", "Red", 12), a("1002", "Built in", 1), a("8086", "Other", 0));
        for (seen, nv, want, name, expect) in [
            (vec![big.clone()], vec![n("Big", 16)], "", "", (Vendor::Nvidia, "Big")),
            (vec![small.clone(), big.clone()], vec![n("Small", 8), n("Big", 16)], "auto", "", (Vendor::Nvidia, "Big")),
            (vec![small.clone(), big.clone()], vec![n("Small", 8), n("Big", 16)], "auto", "small", (Vendor::Nvidia, "Small")),
            (vec![big.clone()], vec![n("Big", 16)], "auto", "a card that was taken out", (Vendor::Nvidia, "Big")),
            (vec![inside.clone(), big.clone()], vec![n("Big", 16)], "auto", "", (Vendor::Nvidia, "Big")),
            (vec![inside.clone(), amd.clone()], vec![], "auto", "", (Vendor::Amd, "Red")), // NVIDIA's driver was left behind
            (vec![big.clone()], vec![], "auto", "", (Vendor::Nvidia, "Big")),              // its driver doesn't answer
            (vec![intel.clone()], vec![], "auto", "", (Vendor::None, "")),
            (vec![], vec![], "auto", "", (Vendor::None, "")),
            (vec![big.clone()], vec![n("Big", 16)], "amd", "", (Vendor::Amd, "Big")),
            (vec![big.clone(), amd.clone()], vec![n("Big", 16)], "AMD ", "", (Vendor::Amd, "Red")),
            (vec![big.clone()], vec![n("Big", 16)], "none", "", (Vendor::None, "")),
            (vec![big.clone()], vec![n("Big", 16)], "a slip", "", (Vendor::Nvidia, "Big")),
        ] { let c = choose(&seen, &nv, want, name); assert_eq!((c.vendor, c.name.as_str()), expect, "{seen:?} {nv:?} {want} {name}"); }
    }
    /// Review problem: the page showed nothing for a card without NVIDIA's meter. Now whoever can say it is asked, and not too often.
    #[test]
    fn memory_in_use() {
        use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
        let m = InUse::default();
        assert_eq!((m.now(), m.write()), (None, Value::Null));
        let n = Arc::new(AtomicU64::new(0));
        let (i, asked) = (InUse::default(), n.clone());
        i.set(Box::new(move || { let n = asked.fetch_add(1, SeqCst); Some((n * GB, 2 * GB)) }));
        assert_eq!((i.now(), i.now(), n.load(SeqCst)), (Some((0, 2 * GB)), Some((0, 2 * GB)), 1));
        assert_eq!((i.fresh(), i.write()), (Some((GB, 2 * GB)), json!({ "used": GB, "total": 2 * GB })));
        i.fresh();
        assert_eq!(i.fresh(), None, "more used than there is: a slip of the driver, not shown");
        assert!(look(&choose(&[], &[], "none", ""), None).is_none());
        assert!(look(&choose(&[a("1002", "Red", 12)], &[], "", ""), None).is_some_and(|l| cfg!(windows) || l().is_none()));
    }
    #[test]
    fn the_engine_sees_one_card_only() {
        let two = choose(&[], &[n("Small", 8), n("Big", 16)], "", "");
        assert_eq!((two.pin(None), two.more), (vec![("CUDA_VISIBLE_DEVICES".to_string(), "GPU-Big".to_string())], true));
        let list = "Available devices:\n  Vulkan0: AMD Radeon(TM) Graphics (512 MiB)\n  Vulkan1: Red (12288 MiB, 12000 MiB free)\n";
        assert_eq!((vulkan_number(list, "Red"), vulkan_number(list, "Gone"), vulkan_number(list, ""), vulkan_number("", "Red")), (Some(1), None, None, None));
        let red = choose(&[a("1002", "Red", 12), a("1002", "In", 1)], &[], "", "");
        assert_eq!(red.pin(Some(1)).iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>(), ["CUDA_VISIBLE_DEVICES=-1", "GGML_VK_VISIBLE_DEVICES=1"]);
        assert_eq!((red.vendor.runs("voice"), red.vendor.runs("music"), red.vendor.runs("image"), red.vendor.folder()), ("cpu", "no", "gpu", "-vulkan"));
    }
}
