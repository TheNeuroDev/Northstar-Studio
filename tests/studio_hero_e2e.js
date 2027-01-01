// Studio's welcome (hero): for every mode, the pill names a real model (never "undefined" or "null") and the big
// welcome line fits inside the canvas, from phone to wide desktop. Fake gateway, no desktop, no GPU.
//   node tests\studio_hero_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const ORIGIN = 'http://northstar.test';
const UI = { labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model']], steps: { fast: [4, 12, 8, ''] },
  engines: { voice: 'Test Voice', music: 'Test Music' }, defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast', preloadProfile: 'fast' };
const STATUS = { engine: 'llm', ready: true, profile: null, image: 'off', llm: true, code: true, chat_model: 'Test Chat Model', code_model: 'Test Chat Model', same_model: true,
  busy: 0, switching: null, pending: 0, tasks: 0, saved: 0, cost: { today_c: 1, idle_c: 1, w: 80 }, answering: 0, clip: null, parked: false, running: [],
  installed: { music: true, edit: true, upscale: true, video: true, voice: true, fast: true, code: true, clip: true, cad: true } };
const gateway = async route => {
  const p = new URL(route.request().url()).pathname;
  const json = o => route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(o) });
  const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;
  if (file) {
    const f = path.join(WEB, file);
    if (!fs.existsSync(f)) return route.fulfill({ status: 404, body: '' });
    return route.fulfill({ status: 200, body: fs.readFileSync(f), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : 'text/html' });
  }
  if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify(UI) + ';' });
  if (p === '/gw/status') return json(STATUS);
  if (p === '/gw/gallery') return json({ items: [], count: 0 });
  if (p.startsWith('/gw/') || p.startsWith('/llm/')) return json({});
  return route.fulfill({ status: 404, body: '' });
};

(async () => {
  let browser;
  try { browser = await chromium.launch({ headless: true, channel: 'msedge' }); } catch { browser = await chromium.launch({ headless: true }); }
  let fails = 0, runs = 0;
  for (const width of [390, 700, 860, 1000, 1400]) {
    const ctx = await browser.newContext({ viewport: { width, height: 900 }, colorScheme: 'dark' });
    await ctx.route('**/*', gateway);
    const page = await require('./arrive')(ctx.newPage()), errs = [];
    page.on('pageerror', e => errs.push(String(e).slice(0, 160)));
    await page.goto(ORIGIN + '/', { waitUntil: 'domcontentloaded' }); await page.waitForTimeout(1500);
    for (const mode of await page.$$eval('#modes button', bs => bs.map(b => b.dataset.mode))) {
      await page.click(`#modes button[data-mode="${mode}"]`); await page.waitForTimeout(250);
      const r = await page.evaluate(() => {
        const c = document.querySelector('#canvas').getBoundingClientRect(), h = document.querySelector('#heroTitle'), b = h.getBoundingClientRect();
        let wide = 0; const rng = document.createRange(); rng.selectNodeContents(h);
        for (const q of rng.getClientRects()) wide = Math.max(wide, Math.round(Math.max(c.left - q.left, q.right - c.right)));
        return { pill: document.querySelector('#heroEyebrow').textContent, wide, inside: b.left >= c.left - 1 && b.right <= c.right + 1 };
      });
      const bad = [];
      if (/undefined|null/.test(r.pill)) bad.push(`pill says "${r.pill}"`);
      if (mode === 'cad' && !/Test Chat Model/.test(r.pill)) bad.push(`3D Models pill "${r.pill}" doesn't name the Chat model`);
      if (!r.inside || r.wide > 1) bad.push(`welcome line runs ${r.wide}px past the canvas`);
      runs++; if (bad.length) fails++;
      console.log(`${bad.length ? 'FAIL' : 'ok  '} ${width}px ${mode}: "${r.pill}"${bad.length ? ': ' + bad.join('; ') : ''}`);
    }
    if (errs.length) { runs++; fails++; console.log(`FAIL ${width}px script errors: ${errs.join(' | ')}`); }
    await ctx.close();
  }
  await browser.close();
  console.log(fails ? `${fails} of ${runs} FAILED` : `all ${runs} passed`);
  process.exit(fails ? 1 : 0);
})();
