//! The work on one download, from "waiting" to its end. What it knows is in the store; it writes there only as long as the download is
//! still under way, so a Pause or a Stop always counts.
use super::{*, net::About};
use std::{fs::File, io::{Read, Seek, SeekFrom, Write}};

const WHY: &str = "Downloading a model";
const HUGGING: &str = "https://huggingface.co/";
/// So much is collected before it is written: few and big pieces go easy on the disk.
const PIECE: usize = 4 << 20;

pub enum Out {
    /// It was paused or stopped, or this program ends. Whoever did that wrote it down.
    End,
    No(Fail),
}
impl From<Fail> for Out { fn from(f: Fail) -> Out { Out::No(f) } }
type Step<T> = Result<T, Out>;

pub fn disk(what: &Path, e: &std::io::Error) -> Fail {
    if crate::data::disk_is_full(&Fault(e.to_string())) || e.kind() == std::io::ErrorKind::StorageFull { return full(); }
    log::line(&format!("{}: {e}", what.display()));
    Fail::new("disk", format!("{} can't be written or read: {e}.", what.file_name().unwrap_or_default().to_string_lossy()))
}
fn full() -> Fail { Fail::new("space", "The disk is full. What has arrived is kept: make room, then press Go on.") }
fn size(b: u64) -> String { if b < GB { format!("{} MB", (b >> 20).max(1)) } else { format!("{:.1} GB", b as f64 / GB as f64) } }
/// What the first bytes say. A site that wants a sign-in or is broken sends a page, and calls it a file all the same.
pub fn looks_right(name: &str, head: &[u8]) -> Result<(), &'static str> {
    let start = String::from_utf8_lossy(head.get(..head.len().min(200)).unwrap_or_default()).trim_start_matches('\u{feff}').trim_start().to_ascii_lowercase();
    if start.starts_with("<!doctype") || start.starts_with("<html") { return Err("The site sent a web page instead of the file."); }
    if start.starts_with("version https://git-lfs") { return Err("The site sent only a note about the file, not the file itself."); }
    let is = |m: &[u8]| head.starts_with(m);
    let end = name.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
    let right = match end.as_str() {
        "gguf" => is(b"GGUF"),
        // Eight bytes with the length of its list of contents, which is JSON.
        "safetensors" => head.first_chunk::<8>().is_some_and(|n| (2..1 << 30).contains(&u64::from_le_bytes(*n))) && head.get(8) == Some(&b'{'),
        "pt" | "pth" | "ckpt" => is(b"PK") || is(&[0x80]) || head.windows(9).any(|w| w == b"././@Path") || is(b"\x8a\x0a"),
        "zip" => is(b"PK\x03\x04"),
        _ => true,
    };
    if right { Ok(()) } else { Err("What the site sent is not a model file.") }
}

impl Fetch {
    pub(super) async fn work(self: &Arc<Self>, id: &str, run: &Arc<Run>) {
        let f = match self.all_of_it(id, run).await { Ok(()) | Err(Out::End) => return, Err(Out::No(f)) => f };
        log::line(&format!("download {id} failed ({}): {}", f.code, f.say));
        if let Ok(d) = self.save(id, run, move |d| { d.state = State::Failed; d.code = f.code.into(); d.why = f.say; }).await { let _ = self.news.send(News::Failed(d)); }
    }
    /// Changes what is written about it, unless it is not under way any more. While the store can't be written it waits: what isn't written
    /// down must not go on.
    async fn save(&self, id: &str, run: &Run, f: impl FnOnce(&mut Download) + Send + Clone + 'static) -> Step<Download> {
        let mut said = false;
        loop {
            let (i, f) = (id.to_string(), f.clone());
            match self.ask(move |s| s.change_download(&i, |d| { let r = d.state.open(); if r { f(d); } r })).await {
                Ok(Some(d)) if d.state.open() || matches!(d.state, State::Done | State::Failed) => { self.changed.notify_one(); return Ok(d); }
                Ok(_) => return Err(Out::End),
                Err(e) => { if !said { log::line(&format!("download {id}: {e}")); said = true; } }
            }
            tokio::select! { () = run.end.cancelled() => return Err(Out::End), () = tokio::time::sleep(self.pace.safe) => {} }
        }
    }
    async fn to(&self, id: &str, run: &Run, state: State) -> Step<Download> { if run.end.is_cancelled() { return Err(Out::End); } self.save(id, run, move |d| d.state = state).await }
    /// Changes one of its files, and only that: more of them can be added at any moment.
    async fn part(&self, id: &str, run: &Run, i: usize, f: impl FnOnce(&mut Part) + Send + Clone + 'static) -> Step<Part> {
        let d = self.save(id, run, move |d| if let Some(p) = d.parts.get_mut(i) { f(p); }).await?;
        d.parts.into_iter().nth(i).ok_or(Out::End)
    }
    fn file_of(&self, p: &Part) -> Step<PathBuf> { models::place(&self.root, &p.kind, &p.rel).ok_or_else(|| Fail::new("disk", "That file name can't be used.").into()) }
    async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Step<T> { tokio::task::spawn_blocking(f).await.map_err(|e| Fail::new("disk", e.to_string()).into()) }

    async fn all_of_it(&self, id: &str, run: &Arc<Run>) -> Step<()> {
        let mut known = 0;
        let mut waited = false;
        loop {
            let d = self.save(id, run, |_| {}).await?;
            if d.parts.len() != known {
                known = d.parts.len();
                self.to(id, run, State::Looking).await?;
                run.now().files = d.parts.iter().map(whose).collect();
                for (i, p) in d.parts.iter().enumerate() { self.look_at(id, run, i, p).await?; }
                self.room(id, run).await?;
                continue;
            }
            if let Some(i) = d.parts.iter().position(|p| !p.whole) { self.file(id, run, i).await?; continue; }
            // The last files of a set may not have been asked for yet.
            if d.then.get("count").and_then(Value::as_u64).is_some_and(|n| n > known as u64) && !waited {
                let until = Instant::now() + self.pace.rest;
                while Instant::now() < until && self.save(id, run, |_| {}).await?.parts.len() == known { run_or(run, tokio::time::sleep(Duration::from_millis(200))).await?; }
                waited = true;
                continue;
            }
            let d = self.to(id, run, State::Finishing).await?;
            // Two that end together set up one after the other: both can change the same settings.
            let me = (self.root.clone(), d.clone());
            let then = self.then.clone();
            Self::blocking(move || then(&me.0, &me.1)).await?.map_err(|e| Fail::new("settings", e))?;
            let d = self.save(id, run, |d| d.state = State::Done).await?;
            log::line(&format!("download {id}: {} is here", d.name));
            let _ = self.news.send(News::Done(d));
            return Ok(());
        }
    }
    /// What is there of a file already, and what the site says about it.
    async fn look_at(&self, id: &str, run: &Arc<Run>, i: usize, p: &Part) -> Step<()> {
        let to = self.file_of(p)?;
        let q = p.clone();
        let (end, t) = (run.end.clone(), to.clone());
        let seen = Self::blocking(move || seen(&t, &q, &end)).await??;
        if p.whole && seen == Seen::Here { return Ok(()); }
        if let Seen::Here = seen { let n = at(&to).unwrap_or(0); self.part(id, run, i, move |p| { p.whole = true; p.not_mine = true; p.have = n; p.bytes = Some(n); }).await?; return Ok(()); }
        if p.whole { self.part(id, run, i, |p| { p.whole = false; p.have = 0; }).await?; } // somebody deleted it meanwhile
        if p.bytes.is_some() && !(p.sha.is_empty() && p.url.starts_with(HUGGING)) { return Ok(()); }
        let o = self.patient(run, || self.net.open(&p.url, Some((0, Some(0))), WHY)).await?;
        let (bytes, sha) = (o.about.bytes.or(o.whole()), o.about.sha.clone().unwrap_or_default());
        self.part(id, run, i, move |p| { p.bytes = p.bytes.or(bytes); if p.sha.is_empty() { p.sha = sha; } }).await?;
        Ok(())
    }
    /// Is there space for all that is still to come, here and in the others that are under way, with something left over for the computer?
    async fn room(&self, id: &str, run: &Run) -> Step<()> {
        let all = loop { match self.ask(Data::downloads).await { Ok(l) => break l, Err(_) => run_or(run, tokio::time::sleep(self.pace.safe)).await? } };
        let mut disks: HashMap<String, (u64, u64, u64)> = HashMap::new(); // free, for this one, for the others
        for d in all.iter().filter(|d| d.id == id || d.state.open() && d.state != State::Waiting) {
            for p in &d.parts {
                let Some((name, free)) = models::folder(&self.root, &p.kind).and_then(|f| (self.space)(&f)) else { continue };
                let e = disks.entry(name).or_insert((free, 0, 0));
                if d.id == id { e.1 += p.missing(); } else { e.2 += p.missing(); }
            }
        }
        for (free, mine, others) in disks.into_values() {
            if mine > 0 && free < mine + others + self.pace.spare {
                let others = if others > 0 { format!(", and the other downloads still need {}", size(others)) } else { String::new() };
                return Err(Fail::new("space", format!("Not enough space on the disk: this needs {} and {} are free{others}. {} always stay free for your computer.", size(mine), size(free), size(self.pace.spare))).into());
            }
        }
        Ok(())
    }
    /// Asks until there is an answer, or for so long that it makes no sense any more.
    async fn patient<T, F: Future<Output = net::Got<T>>>(&self, run: &Run, ask: impl Fn() -> F) -> Step<T> {
        let mut tries = 0;
        loop { match run_or(run, ask()).await? { Ok(v) => return Ok(v), Err(f) => self.wait(run, f, &mut tries).await? } }
    }
    /// Waits before the next try. An error when there is none.
    async fn wait(&self, run: &Run, f: Fail, tries: &mut usize) -> Step<()> {
        let Some(wait) = self.pace.again.get(*tries).filter(|_| f.again) else { return Err(Fail { again: false, ..f }.into()) };
        *tries += 1;
        let wait = f.wait.unwrap_or_default().max(*wait);
        run.now().trying = Some((f.say, now() + i64::try_from(wait.as_millis()).unwrap_or(0)));
        self.changed.notify_one();
        let r = run_or(run, tokio::time::sleep(wait)).await;
        run.now().trying = None;
        self.changed.notify_one();
        r
    }

    /// One file: fetches it, checks it, gives it its name.
    async fn file(&self, id: &str, run: &Arc<Run>, i: usize) -> Step<()> {
        { let mut n = run.now(); n.file = i; n.have = 0; n.best = 0; }
        let mut tries = 0;
        loop {
            self.to(id, run, State::Getting).await?;
            loop {
                let best = run.now().best;
                let r = self.pull(id, run, i).await;
                { let mut n = run.now(); n.best = n.best.max(n.have); if n.best > best { tries = 0; } }
                match r { Ok(()) => break, Err(Out::No(f)) => self.wait(run, f, &mut tries).await?, Err(e) => return Err(e) }
            }
            let d = self.to(id, run, State::Checking).await?;
            let p = d.parts.into_iter().nth(i).ok_or(Out::End)?;
            let part = models::beside(&self.file_of(&p)?, "part");
            let (q, end) = (p.clone(), run.end.clone());
            match Self::blocking(move || check(&part, &q, &end)).await? {
                Err(Out::No(f)) if f.code == "checksum" => { self.start_over(id, run, i, f, About::default()).await?; tries = 0; }
                r => { r?; return self.finish(id, run, i, &p).await; }
            }
        }
    }
    /// The file is fetched from its beginning again, but only once: a second time it wouldn't get better.
    async fn start_over(&self, id: &str, run: &Run, i: usize, why: Fail, about: About) -> Step<()> {
        let d = self.save(id, run, |_| {}).await?;
        let p = d.parts.get(i).ok_or(Out::End)?;
        // Where the file has no checksum of its own any more, the one that is known can't be right for the new one.
        if p.again || (why.code == "changed" && !p.sha.is_empty() && about.sha.is_none()) { let _ = std::fs::remove_file(models::beside(&self.file_of(p)?, "part")); self.part(id, run, i, |p| p.have = 0).await?; return Err(why.into()); }
        log::line(&format!("download {id}: {} starts over: {}", p.rel, why.say));
        self.part(id, run, i, move |p| { p.again = true; p.have = 0; p.tag.clear(); p.bytes = about.bytes.or(p.bytes); if let Some(s) = about.sha { p.sha = s; } }).await?;
        let mut n = run.now();
        n.have = 0;
        n.best = 0;
        Ok(())
    }
    /// One connection's worth. Ok: all of it is here and safe on the disk.
    async fn pull(&self, id: &str, run: &Arc<Run>, i: usize) -> Step<()> {
        let d = self.save(id, run, |_| {}).await?;
        let p = d.parts.into_iter().nth(i).ok_or(Out::End)?;
        let part = models::beside(&self.file_of(&p)?, "part");
        let (path, have) = (part.clone(), p.have);
        let (file, have) = Self::blocking(move || open(&path, have).map_err(|e| disk(&path, &e))).await??;
        run.now().have = have;
        if have > 0 && p.bytes == Some(have) { return Ok(()); }
        let o = run_or(run, self.net.open(&p.url, (have > 0).then_some((have, None)), WHY)).await??;
        let whole = o.whole();
        let tag = o.text(axum::http::header::ETAG).to_string();
        let other = p.bytes.zip(whole).is_some_and(|(a, b)| a != b) || (!p.sha.is_empty() && o.about.sha.as_ref().is_some_and(|s| *s != p.sha)) || (have > 0 && p.sha.is_empty() && !p.tag.is_empty() && !tag.is_empty() && tag != p.tag);
        if other { let about = About { bytes: whole.or(o.about.bytes), ..o.about }; drop(file); self.start_over(id, run, i, Fail::new("changed", "The file on the site is another one than before. Search again, or try again later."), about).await?; return Err(Fail::passing("The file on the site has changed, so it starts over.").into()); }
        let from = o.text(axum::http::header::CONTENT_RANGE).strip_prefix("bytes ").and_then(|r| r.split('-').next()).and_then(|n| n.parse::<u64>().ok());
        let mut to = Writer { file: Some(file), part, buf: Vec::with_capacity(PIECE), have };
        if o.code == 416 && whole == Some(have) && have > 0 { return self.safe(id, run, i, &mut to, true).await; }
        if o.code == 416 || (have > 0 && !(o.code == 206 && from == Some(have))) {
            // This site can't go on in the middle: what it sends is the file from its beginning.
            to.cut().await?;
            run.now().have = 0;
            self.part(id, run, i, |p| p.have = 0).await?;
            if o.code == 416 || from.is_some_and(|f| f != 0) { return Err(Fail::passing("The site lost its place, so this file starts over.").into()); }
        }
        if p.bytes.is_none() || p.tag != tag { self.part(id, run, i, move |p| { p.bytes = p.bytes.or(whole); p.tag = tag; }).await?; }
        let r = self.take(id, run, i, &p, p.bytes.or(whole), o, &mut to).await;
        // Paused, at whatever moment: what has arrived counts.
        if matches!(r, Err(Out::End)) { let _ = self.keep(id, i, &mut to).await; }
        r
    }
    /// Takes what the site sends, to its end or until something is in the way.
    #[allow(clippy::too_many_arguments)]
    async fn take(&self, id: &str, run: &Run, i: usize, p: &Part, bytes: Option<u64>, mut o: net::Opened, to: &mut Writer) -> Step<()> {
        let mut looked = to.have > 0;
        let mut safe = Instant::now();
        loop {
            let next = tokio::select! {
                biased;
                () = run.end.cancelled() => return Err(Out::End),
                c = tokio::time::timeout(self.pace.stall, o.body.chunk()) => c,
            };
            let trouble = match next {
                Ok(Ok(Some(b))) => {
                    if bytes.is_some_and(|n| to.all() + b.len() as u64 > n) { return Err(Fail::new("wrong", "The site sends more than the file should have.").into()); }
                    to.buf.extend_from_slice(&b);
                    run.now().more(b.len() as u64);
                    if !looked && to.buf.len() >= 64 { looked = true; looks_right(&p.rel, &to.buf).map_err(|e| Fail::new("wrong", e))?; }
                    if to.buf.len() >= PIECE { to.write(false).await?; }
                    if safe.elapsed() >= self.pace.safe {
                        self.safe(id, run, i, to, false).await?;
                        if models::folder(&self.root, &p.kind).and_then(|f| (self.space)(&f)).is_some_and(|(_, free)| free < self.pace.least) { return Err(full().into()); }
                        safe = Instant::now();
                    }
                    continue;
                }
                Ok(Ok(None)) if bytes.is_none_or(|n| to.all() == n) => return self.safe(id, run, i, to, true).await,
                Ok(Ok(None)) => Fail::passing("The connection ended before the file did."),
                Ok(Err(e)) => { log::line(&format!("download {id}: {}", net::chain(&e))); Fail::passing("The connection dropped.") }
                Err(_) => Fail::passing("Nothing arrived for a while."),
            };
            self.safe(id, run, i, to, false).await?;
            return Err(trouble.into());
        }
    }
    /// On the disk first, written down after that.
    async fn safe(&self, id: &str, run: &Run, i: usize, to: &mut Writer, end: bool) -> Step<()> {
        to.write(true).await?;
        let have = to.have;
        self.part(id, run, i, move |p| { p.have = have; if end { p.bytes = Some(have); } }).await?;
        Ok(())
    }
    /// The same when it was paused: its state is another one by now, but what has arrived still counts.
    async fn keep(&self, id: &str, i: usize, to: &mut Writer) -> Step<()> {
        to.write(true).await?;
        let (have, id) = (to.have, id.to_string());
        self.ask(move |s| s.change_download(&id, |d| { let r = d.state != State::Stopped; if let (true, Some(p)) = (r, d.parts.get_mut(i)) { p.have = have; } r })).await.map_err(|e| Fail::new("disk", e.0))?;
        Ok(())
    }
    /// It is all there: first that is written down, then it gets its name and its mark. Cut off in between, `seen` puts it right.
    async fn finish(&self, id: &str, run: &Run, i: usize, p: &Part) -> Step<()> {
        let to = self.file_of(p)?;
        if at(&to).is_some() { return Err(Fail::new("disk", format!("There is already another file called {}. Rename or delete it, then press Go on.", to.file_name().unwrap_or_default().to_string_lossy())).into()); }
        self.part(id, run, i, |p| p.whole = true).await?;
        Self::blocking(move || named(&to)).await??;
        Ok(())
    }
}
async fn run_or<T>(run: &Run, f: impl Future<Output = T>) -> Step<T> { tokio::select! { biased; () = run.end.cancelled() => Err(Out::End), r = f => Ok(r) } }

/// Collects what arrives and writes it in big pieces, beside the work of the network.
struct Writer { file: Option<File>, part: PathBuf, buf: Vec<u8>, /// So much was handed to the disk.
    have: u64 }
impl Writer {
    fn all(&self) -> u64 { self.have + self.buf.len() as u64 }
    async fn write(&mut self, safe: bool) -> Step<()> {
        let Some(mut f) = self.file.take() else { return Err(Out::End) };
        let mut b = std::mem::take(&mut self.buf);
        let (r, f, b) = Fetch::blocking(move || { let r = f.write_all(&b).and_then(|()| if safe { f.sync_data() } else { Ok(()) }); let n = b.len() as u64; b.clear(); (r.map(|()| n), f, b) }).await?;
        self.buf = b;
        match r {
            Ok(n) => { self.have += n; self.file = Some(f); Ok(()) }
            // How much of it went in isn't known: the next start cuts the file to what was safe before.
            Err(e) => Err(disk(&self.part, &e).into()),
        }
    }
    async fn cut(&mut self) -> Step<()> {
        let Some(mut f) = self.file.take() else { return Err(Out::End) };
        let (r, f) = Fetch::blocking(move || (f.set_len(0).and_then(|()| f.rewind()), f)).await?;
        r.map_err(|e| disk(&self.part, &e))?;
        self.file = Some(f);
        self.have = 0;
        Ok(())
    }
}
/// Opens the part and cuts off whatever is behind the last safe byte: it may be anything after a power cut.
fn open(part: &Path, have: u64) -> std::io::Result<(File, u64)> {
    if let Some(d) = part.parent() { std::fs::create_dir_all(d)?; }
    let mut f = File::options().read(true).write(true).create(true).truncate(false).open(part)?;
    let have = have.min(f.metadata()?.len());
    f.set_len(have)?;
    f.seek(SeekFrom::Start(have))?;
    Ok((f, have))
}
/// Reads the file as it lies on the disk: a resumed download, a bad cable and a bad disk are all found this way.
fn check(part: &Path, p: &Part, end: &CancellationToken) -> Step<()> {
    let e = |e: std::io::Error| Out::No(disk(part, &e));
    let mut f = File::open(part).map_err(e)?;
    let mut head = [0u8; 256];
    let mut n = 0;
    while let Some(b) = head.get_mut(n..).filter(|b| !b.is_empty()) { match f.read(b).map_err(e)? { 0 => break, k => n += k } }
    looks_right(&p.rel, head.get(..n).unwrap_or_default()).map_err(|t| Out::No(Fail::new("wrong", t)))?;
    if p.sha.is_empty() { return Ok(()); }
    f.rewind().map_err(e)?;
    if sha256(&mut f, end).map_err(e)?.ok_or(Out::End)? == p.sha.to_ascii_lowercase() { Ok(()) } else { Err(Out::No(Fail::new("checksum", "The file arrived damaged twice (its checksum doesn't match), so it was deleted. Try again later."))) }
}
/// None: it was told to end.
pub fn sha256(f: &mut impl Read, end: &CancellationToken) -> std::io::Result<Option<String>> {
    use sha2::Digest;
    let (mut h, mut b) = (sha2::Sha256::new(), vec![0u8; PIECE]);
    loop {
        if end.is_cancelled() { return Ok(None); }
        match f.read(&mut b)? { 0 => return Ok(Some(h.finalize().iter().map(|b| format!("{b:02x}")).collect())), n => h.update(b.get(..n).unwrap_or_default()) }
    }
}
/// Gives a checked file its name, then the mark that it is whole.
fn named(to: &Path) -> Step<()> {
    let part = models::beside(to, "part");
    let mut r = Ok(());
    // A virus scanner looks at a new file first, and holds it for a moment.
    for wait in [0, 50, 200, 500, 1000, 3000] { std::thread::sleep(Duration::from_millis(wait)); r = std::fs::rename(&part, to); if r.is_ok() { break; } }
    r.and_then(|()| File::create(models::done(to)).map(drop)).map_err(|e| disk(to, &e).into())
}
#[derive(Debug, PartialEq, Eq)]
enum Seen { Here, Not }
/// Is this file here already? Also puts right what was cut off between "it is whole" and its name.
fn seen(to: &Path, p: &Part, end: &CancellationToken) -> Step<Seen> {
    let e = |e: std::io::Error| Out::No(disk(to, &e));
    let done = models::done(to);
    let Some(n) = at(to) else {
        if p.whole && p.bytes.is_some() && at(&models::beside(to, "part")) == p.bytes { named(to)?; return Ok(Seen::Here); }
        return Ok(Seen::Not);
    };
    if done.exists() { return Ok(Seen::Here); }
    let same = p.bytes == Some(n) && (p.whole || p.sha.is_empty() || sha256(&mut File::open(to).map_err(e)?, end).map_err(e)?.ok_or(Out::End)? == p.sha.to_ascii_lowercase());
    if !same { return Err(Fail::new("disk", format!("There is already another file called {}. Rename or delete it, then press Go on.", to.file_name().unwrap_or_default().to_string_lossy())).into()); }
    File::create(done).map_err(e)?;
    Ok(Seen::Here)
}
