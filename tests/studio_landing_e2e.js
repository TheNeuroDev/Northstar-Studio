// Studio opens on its start page (like New chat), not on the most recent creation.
// Fake gateway with one picture in the archive, no desktop, no GPU. Phone and desktop.
//   node tests\studio_landing_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)   SHOTS=1 -> tests\shots\landing-*.png
// Checks: on load the canvas is empty and the start page shows; a finished picture shows on the canvas;
// the Close button goes back to the start page; a reload lands on the start page again. The start page keeps the mode's
// description line under its title on phones too (the same element shows every mode's text, studio.js setMode).
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const SHOTS = process.env.SHOTS ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const ORIGIN = 'http://northstar.test';
const UI = { labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model']], steps: { fast: [4, 12, 8, ''] },
  engines: { voice: 'Test Voice', music: 'Test Music' }, defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast', preloadProfile: 'fast' };
const STATUS = { engine: 'image', ready: true, profile: 'fast', profile_label: 'Test Fast', image: 'ready', llm: false, code: false,
  chat_model: 'Test Chat', code_model: 'Test Chat', same_model: true, busy: 0, switching: null, pending: 0, tasks: 0, saved: 0,
  cost: { today_c: 1.2, idle_c: 3.4, w: 80 }, answering: 0, clip: null, parked: false, running: [],
  installed: { music: true, quality: true, edit: true, upscale: true, real: true, video: true, voice: true, fast: true, code: true, clip: true } };
const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');
const GALLERY = [{ id: 'job1-0', job: 'job1', kind: 'image', mode: 'generate', file: '2026-12/img1.png', thumb: 'thumbs/2026-12/img1.jpg',
  prompt: 'test picture', width: 1024, height: 1024, created: 1765000000000 }];

const G = { running: [], tasks: {} };   // work the fake desktop reports, and its /gw/task answers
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
    if (p === '/gw/voice/voices') return json({ voices: [] });
    if (p.startsWith('/gw/') || p.startsWith('/llm/') || p.startsWith('/sdcpp/')) return m === 'GET' ? json({}) : json({ ok: true });
    return route.fulfill({ status: 404, body: '' });
  };
}

const state = () => {
  const cv = document.querySelector('#canvas'), hero = document.querySelector('#hero'), meta = document.querySelector('#meta');
  const vis = e => !!e && e.offsetParent !== null && getComputedStyle(e).visibility !== 'hidden' && +getComputedStyle(e).opacity > 0;
  return { empty: cv.classList.contains('is-empty'), frame: cv.classList.contains('has-frame'), hero: vis(hero), meta: meta.classList.contains('on'),
    title: (document.querySelector('#heroTitle') || {}).textContent || '', text: vis(document.querySelector('#heroText')) && !!document.querySelector('#heroText').textContent.trim() };
};

(async () => {
  const opts = { headless: true };
  let browser;
  try { browser = await chromium.launch({ ...opts, channel: 'msedge' }); } catch { browser = await chromium.launch(opts); }
  const sizes = { phone: { ...devices['iPhone 13'] }, desktop: { viewport: { width: 1440, height: 900 } } };
  let fails = 0, runs = 0;
  const check = (ok, msg) => { runs++; if (!ok) fails++; console.log(`${ok ? 'ok  ' : 'FAIL'} ${msg}`); };
  for (const [sz, dev] of Object.entries(sizes)) {
    const ctx = await browser.newContext({ ...dev, colorScheme: 'dark' });
    await ctx.addInitScript(() => { window.confirm = () => true; });
    await ctx.route('**/*', gateway());
    const page = await require('./arrive')(ctx.newPage()); const errs = [];
    page.on('pageerror', e => errs.push(String(e).slice(0, 160)));
    await page.goto(ORIGIN + '/', { waitUntil: 'domcontentloaded' });
    await page.waitForFunction(() => document.querySelector('.grid .tile, .grid [data-id]'), null, { timeout: 8000 }).catch(() => {});
    await page.waitForTimeout(800);
    let s = await page.evaluate(state);
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `landing-${sz}-open.png`) });
    check(s.empty && !s.frame && s.hero && !s.meta, `${sz}: Studio opens on the start page ("${s.title}"), not the newest picture`);
    check(s.text, `${sz}: the start page shows the mode's description under the title`);

    // Finished work puts its result on the canvas (archive tiles open the viewer instead): an upscale finishes on the fake desktop.
    G.running = [{ id: 'up-' + sz, kind: 'upscale', mode: '', title: 'test picture' }]; G.tasks['up-' + sz] = { status: 'done', entry: GALLERY[0] };
    await page.waitForFunction(() => document.querySelector('#canvas').classList.contains('has-frame'), null, { timeout: 15000 }).catch(() => {});
    await page.waitForTimeout(3200);   // let the 'saved' toast go
    s = await page.evaluate(state);
    check(s.frame && s.meta, `${sz}: a finished picture shows on the canvas`);

    const close = await page.$('#homeBtn');
    const tap = close && await page.evaluate(() => { const b = document.querySelector('#homeBtn'); b.scrollIntoView({ block: 'center' });
      const r = b.getBoundingClientRect(), hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2); return !!hit && (hit === b || b.contains(hit)); });
    check(!!tap, `${sz}: the Close button is on screen and can be tapped`);
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `landing-${sz}-shown.png`) });
    if (close) await close.click().catch(() => {});
    await page.waitForTimeout(300);
    s = await page.evaluate(state);
    check(s.empty && !s.frame && s.hero && !s.meta, `${sz}: Close goes back to the start page`);

    await page.reload({ waitUntil: 'domcontentloaded' }); await page.waitForTimeout(1500);
    s = await page.evaluate(state);
    check(s.empty && s.hero, `${sz}: a reload lands on the start page again`);
    check(!errs.length, `${sz}: no script errors${errs.length ? ': ' + errs.join(' | ') : ''}`);
    await ctx.close();
  }
  await browser.close();
  console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`);
  process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
