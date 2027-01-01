// Studio's top bar: the mode tabs (Image..Clip) never run into the pills on the right (cost, phone pings, engine,
// GPU button), at any window width and with long engine names. Fake gateway, no desktop, no GPU.
//   node tests\topbar_fit_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)   SHOTS=1 -> tests\shots\topbar-*.png
// Checks, for widths from phone to wide desktop and two engine labels: no tab overlaps the pills, every tab is fully
// on screen (or the tab row scrolls on phones, 640 px and under), the page below starts under the bar (--top-h), no script errors.
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const SHOTS = process.env.SHOTS ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const ORIGIN = 'http://northstar.test';
const UI = { labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model']], steps: { fast: [4, 12, 8, ''] },
  engines: { voice: 'Test Voice', music: 'Test Music' }, defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast', preloadProfile: 'fast' };
const status = engine => ({ engine, ready: true, profile: null, image: 'off', llm: true, code: true, chat_model: 'A rather long local chat model name',
  code_model: 'A rather long local code model name', same_model: false, busy: 0, switching: null, pending: 0, tasks: 0, saved: 0,
  cost: { today_c: 175.4, idle_c: 3.4, w: 420 }, answering: 0, clip: null, parked: false, running: [],
  installed: { music: true, edit: true, upscale: true, video: true, voice: true, fast: true, code: true, clip: true } });

const gateway = engine => async route => {
  const p = new URL(route.request().url()).pathname;
  const json = o => route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(o) });
  const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;
  if (file) {
    const f = path.join(WEB, file);
    if (!fs.existsSync(f)) return route.fulfill({ status: 404, body: '' });
    return route.fulfill({ status: 200, body: fs.readFileSync(f), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : 'text/html' });
  }
  if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify(UI) + ';' });
  if (p === '/gw/status') return json(status(engine));
  if (p === '/gw/gallery') return json({ items: [], count: 0 });
  if (p === '/gw/energy') return json(require('./mock.js').energy());
  if (p === '/gw/notify') return json({ on: true, topic: 'x', server: 'https://ntfy.test' });
  if (p.startsWith('/gw/') || p.startsWith('/llm/')) return json({});
  return route.fulfill({ status: 404, body: '' });
};

(async () => {
  let browser;
  try { browser = await chromium.launch({ headless: true, channel: 'msedge' }); } catch { browser = await chromium.launch({ headless: true }); }
  let fails = 0, runs = 0;
  for (const engine of ['llm', 'code']) for (const width of [390, 640, 641, 700, 760, 860, 900, 901, 950, 1000, 1100, 1240, 1300, 1600, 1900]) {
    runs++;
    const ctx = await browser.newContext({ viewport: { width, height: 800 }, colorScheme: 'dark' });
    await ctx.route('**/*', gateway(engine));
    const page = await require('./arrive')(ctx.newPage()); const errs = [];
    page.on('pageerror', e => errs.push(String(e).slice(0, 160)));
    await page.goto(ORIGIN + '/', { waitUntil: 'domcontentloaded' });
    await page.waitForTimeout(1500);
    const r = await page.evaluate(() => {
      const box = e => e.getBoundingClientRect();
      const pills = [...document.querySelectorAll('#top .top-right > *')].filter(e => e.offsetParent).map(box);
      const tabs = [...document.querySelectorAll('#modes button')].map(box);
      const hit = (a, b) => a.left < b.right - 1 && b.left < a.right - 1 && a.top < b.bottom - 1 && b.top < a.bottom - 1;
      const modes = document.querySelector('#modes'), mb = box(modes);
      const overlap = tabs.some(t => pills.some(p => hit(t, p))) || pills.some(p => hit(mb, p));
      // On phones the tab row may scroll sideways; elsewhere every tab must be fully visible.
      const scrolls = getComputedStyle(modes).overflowX === 'auto' && modes.scrollWidth > modes.clientWidth + 1;
      const cut = tabs.some(t => t.left < mb.left - 1 || t.right > mb.right + 1);
      const topH = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--top-h')) || 0;
      return { overlap, scrolls, cut, topH, barH: box(document.querySelector('#top')).height, stacked: document.querySelector('#top').classList.contains('stacked') };
    });
    const bad = [];
    if (r.overlap) bad.push('a tab overlaps the pills');
    if (width > 640 && (r.scrolls || r.cut)) bad.push('tabs cut off');
    if (Math.abs(r.topH - r.barH) > 1) bad.push(`--top-h ${r.topH} != bar ${r.barH}`);
    if (errs.length) bad.push('script errors: ' + errs.join(' | '));
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `topbar-${engine}-${width}.png`), clip: { x: 0, y: 0, width, height: 150 } });
    console.log(`${bad.length ? 'FAIL' : 'ok  '} ${engine} ${width}px${r.stacked ? ' (tabs on their own row)' : ''}${bad.length ? ': ' + bad.join('; ') : ''}`);
    if (bad.length) fails++;
    await ctx.close();
  }
  await browser.close();
  console.log(fails ? `${fails} of ${runs} FAILED` : `all ${runs} passed`);
  process.exit(fails ? 1 : 0);
})();
