// Studio > Voice > Add voice: the read-aloud script shows while recording, can be swapped, edited, undone and turned off,
// recording runs until Stop (no time limit), and all of that survives a reload. Fake gateway, no desktop, no GPU. Phone and desktop.
//   node tests\\voice_script_e2e.js   (NODE_PATH=%TEMP%\\northstar-e2e\\node_modules)   SHOTS=1 -> tests\\shots\\vscript-*.png
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const SHOTS = process.env.SHOTS ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const ORIGIN = 'http://localhost:5999';   // localhost counts as secure, so the browser allows the (fake) microphone; every request is answered by the fake gateway below
const UI = { labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model']], steps: { fast: [4, 12, 8, ''] },
  engines: { voice: 'Test Voice', music: 'Test Music' }, defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast', preloadProfile: 'fast' };
const STATUS = { engine: 'voice', ready: true, profile: 'fast', profile_label: 'Test Fast', image: 'ready', llm: false, code: false,
  chat_model: 'Test Chat', code_model: 'Test Chat', same_model: true, busy: 0, switching: null, pending: 0, tasks: 0, saved: 0,
  cost: { today_c: 1.2, idle_c: 3.4, w: 80 }, answering: 0, clip: null, parked: false, running: [],
  installed: { music: true, quality: true, edit: true, upscale: true, real: true, video: true, voice: true, fast: true, code: true, clip: true } };
const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');
const GALLERY = [{ id: 'job1-0', job: 'job1', kind: 'image', mode: 'generate', file: '2026-12/img1.png', thumb: 'thumbs/2026-12/img1.jpg',
  prompt: 'test picture', width: 1024, height: 1024, created: 1765000000000 }];

const G = { running: [], tasks: {} };
function gateway() {
  return async route => {
    const u = new URL(route.request().url()), p = u.pathname, m = route.request().method();
    const json = (o, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(o) });
    const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;   // any page file, like the gateway
    if (file) {
      const f = path.join(WEB, file);
      if (!fs.existsSync(f)) return route.fulfill({ status: 404, body: '' });
      return route.fulfill({ status: 200, body: fs.readFileSync(f), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.html') ? 'text/html' : 'application/json' });
    }
    if (/\.(png|jpg)$/.test(p)) return route.fulfill({ status: 200, contentType: 'image/png', body: PNG });
    if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify(UI) + ';' });
    if (p === '/gw/status') return json({ ...STATUS, running: G.running });
    if (p.startsWith('/gw/task/')) { const id = decodeURIComponent(p.slice(9)), d = G.tasks[id]; if (d && d.status === 'done') G.running = G.running.filter(w => w.id !== id); return d ? json(d) : json({ error: 'Unknown task.' }, 404); }
    if (p === '/gw/gallery') return json({ items: GALLERY, count: GALLERY.length });
    if (p === '/gw/chats') return json({ chats: [] });
    if (p === '/gw/memory') return json({ enabled: true, items: [] });
    if (p === '/gw/code/projects') return json({ projects: [], publicHost: 'northstar.test' });
    if (p === '/gw/voice/voices') return json({ voices: [], ref: { min: 5, max: 15 } });   // what Chatterbox-Turbo reports
    if (p.startsWith('/gw/') || p.startsWith('/llm/') || p.startsWith('/sdcpp/')) return m === 'GET' ? json({}) : json({ ok: true });
    return route.fulfill({ status: 404, body: '' });
  };
}


const read = () => {
  const vis = e => !!e && e.offsetParent !== null;
  const ta = document.querySelector('#vScript'), r = ta.getBoundingClientRect(), rec = document.querySelector('#vRecBtn').getBoundingClientRect();
  return { open: document.querySelector('#voiceSheet').open, on: document.querySelector('#vScriptOn').checked, shown: vis(ta), text: ta.value,
    name: document.querySelector('#vScriptName').textContent, undo: vis(document.querySelector('#vScriptReset')),
    fits: r.width > 200 && r.left >= 0 && r.right <= innerWidth + 1, recOnScreen: rec.bottom <= innerHeight && rec.top >= 0, font: parseFloat(getComputedStyle(ta).fontSize),
    words: ta.value.trim().split(/\s+/).length, whole: ta.scrollHeight <= ta.clientHeight + 2,
    taOnScreen: r.top >= 0 && r.bottom <= innerHeight, live: document.querySelector('#vRec').classList.contains('live') };
};
// The microphone can take seconds to open on a busy test machine: the clock of a check starts once it records.
const record = async page => { await page.click('#vRecBtn'); await page.waitForSelector('#vRec.live', { timeout: 30000 }).catch(() => {}); };
const openSheet = async page => {
  await page.waitForSelector('.vchip.add', { state: 'attached', timeout: 30000 });
  await page.evaluate(() => document.querySelector('.vchip.add').click());
  await page.waitForTimeout(400);
};

const MIC = ['--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream'];
(async () => {
  let browser;
  try { browser = await chromium.launch({ headless: true, channel: 'msedge', args: MIC }); } catch { browser = await chromium.launch({ headless: true, args: MIC }); }
  const sizes = { phone: { ...devices['iPhone 13'] }, desktop: { viewport: { width: 1440, height: 900 } } };
  let fails = 0, runs = 0;
  const check = (ok, msg) => { runs++; if (!ok) fails++; console.log(`${ok ? 'ok  ' : 'FAIL'} ${msg}`); };
  for (const [sz, dev] of Object.entries(sizes)) {
    const ctx = await browser.newContext({ ...dev, colorScheme: 'dark', permissions: ['microphone'] });
    await ctx.addInitScript(() => { window.confirm = () => true;
      if (!sessionStorage.getItem('t')) { sessionStorage.setItem('t', '1'); localStorage.setItem('northstar.settings2', JSON.stringify({ mode: 'voice' })); } });
    await ctx.route('**/*', gateway());
    const page = await require('./arrive')(ctx.newPage()); const errs = [];
    page.on('pageerror', e => errs.push(String(e).slice(0, 160)));
    await page.goto(ORIGIN + '/', { waitUntil: 'domcontentloaded' });
    await page.waitForTimeout(800);
    await openSheet(page);
    let s = await page.evaluate(read);
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `vscript-${sz}-open.png`) });
    check(s.open && s.on && s.shown && s.text.length > 100, `${sz}: Add voice shows a passage to read ("${s.name}")`);
    check(s.words >= 35 && s.words <= 50, `${sz}: passage fits the 20 s sample at a normal pace (${s.words} words)`);
    check(s.fits && s.font >= 16, `${sz}: passage fits the sheet and is easy to read (font ${s.font}px, 16+ stops iPhone zoom)`);
    check(!s.undo, `${sz}: no Undo button before any edit`);
    check(s.whole, `${sz}: the whole passage shows, no scrolling inside the box`);

    // Recording (fake microphone): the passage and the Stop button must both be on screen.
    await record(page); await page.waitForTimeout(1200); s = await page.evaluate(read);
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `vscript-${sz}-recording.png`) });
    check(s.live && s.taOnScreen && s.recOnScreen, `${sz}: while recording, the passage and Stop are both on screen (${JSON.stringify({ live: s.live, ta: s.taOnScreen, stop: s.recOnScreen })})`);
    await page.click('#vRecBtn'); await page.waitForTimeout(500);
    check(await page.evaluate(() => !document.querySelector('#vPreview').hidden), `${sz}: Stop keeps the recording (preview shows)`);

    const first = s.text;
    await page.click('#vScriptNext'); s = await page.evaluate(read);
    check(s.text !== first && /2 of/.test(s.name), `${sz}: Another passage swaps it (${s.name})`);
    await page.click('#vScriptNext'); await page.click('#vScriptNext'); s = await page.evaluate(read);
    check(s.text === first, `${sz}: passages cycle back to the first`);

    await page.fill('#vScript', 'My own words to read.'); s = await page.evaluate(read);
    check(s.name === 'Your text' && s.undo, `${sz}: editing marks it as your text and shows Undo`);
    await page.reload({ waitUntil: 'domcontentloaded' }); await page.waitForTimeout(800); await openSheet(page);
    s = await page.evaluate(read);
    check(s.text === 'My own words to read.', `${sz}: your text is kept after a reload`);
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `vscript-${sz}-custom.png`) });
    await page.click('#vScriptReset'); s = await page.evaluate(read);
    check(s.text === first && !s.undo, `${sz}: Undo my edits brings the passage back`);

    await page.click('#vScriptOn + .switch'); s = await page.evaluate(read);
    check(!s.on && !s.shown, `${sz}: the switch hides the script`);
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `vscript-${sz}-off.png`) });
    await page.reload({ waitUntil: 'domcontentloaded' }); await page.waitForTimeout(800); await openSheet(page);
    s = await page.evaluate(read);
    check(!s.on && !s.shown, `${sz}: off stays off after a reload`);
    await page.click('#vScriptOn + .switch'); s = await page.evaluate(read);
    check(s.on && s.shown, `${sz}: the switch brings it back`);

    // No time limit: recording runs until Stop, past the engine's 15 s (and the old 20 s auto-stop), and says when it's enough.
    const note = await page.evaluate(() => document.querySelector('#vSampleNote').textContent);
    check(/6.15 s is plenty/.test(note), `${sz}: the sample note uses what the engine reports ("${note}")`);
    const t0 = Date.now(); await record(page); await page.waitForTimeout(21500);
    const run = await page.evaluate(() => ({ live: document.querySelector('#vRec').classList.contains('live'), time: document.querySelector('#vRecTime').textContent }));
    check(run.live && /enough, tap Stop/.test(run.time), `${sz}: still recording after 21 s, with a nudge (${run.time})`);
    await page.click('#vRecBtn'); const took = (Date.now() - t0) / 1000; await page.waitForTimeout(500);   // a busy test machine presses Stop late
    const done = await page.evaluate(() => document.querySelector('#vRecTime').textContent);
    const kept = parseFloat((/Recorded ([\d.]+)s/.exec(done) || [])[1]);
    check(kept >= Math.max(21, parseFloat(/[\d.]+/.exec(run.time)[0])) && kept <= took + .5, `${sz}: Stop ends it and keeps all of it (${done}, ${took.toFixed(1)} s from Record to Stop)`);
    check(await page.evaluate(() => !document.querySelector('#vMax')), `${sz}: no recording-length slider`);
    check(!errs.length, `${sz}: no script errors${errs.length ? ': ' + errs.join(' | ') : ''}`);
    await ctx.close();
  }
  await browser.close();
  console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`);
  process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
