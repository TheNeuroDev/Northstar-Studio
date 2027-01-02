// Gallery viewer (archive.js openLb): the page behind it never scrolls, and at every width the whole picture shows with
// its details right under it, scrolling up together as one column. Close stays on screen.
// Fake gateway with a tall (9:16) picture, no desktop.   node tests\viewer_scroll_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const ORIGIN = 'http://northstar.test';
const UI = { labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model']], steps: { fast: [4, 12, 8, ''] },
  engines: { voice: 'Test Voice', music: 'Test Music' }, defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast', preloadProfile: 'fast' };
const STATUS = { engine: 'llm', ready: true, profile: null, image: 'off', llm: true, code: true, chat_model: 'Test Chat', code_model: 'Test Chat', same_model: true,
  busy: 0, switching: null, pending: 0, tasks: 0, saved: 30, cost: { today_c: 1, idle_c: 1, w: 80 }, answering: 0, clip: null, parked: false, running: [],
  installed: { fast: true, code: true } };
const GALLERY = Array.from({ length: 30 }, (_, i) => ({ id: `job${30 - i}-0`, job: `job${30 - i}`, kind: 'image', mode: 'generate', file: `2026-12/img${i}.svg`, thumb: `thumbs/2026-12/img${i}.svg`,
  prompt: `a tall test picture ${i}`, width: 768, height: 1344, created: 1765000000000 - i * 1000 }));
const SVG = '<svg xmlns="http://www.w3.org/2000/svg" width="768" height="1344"><rect width="768" height="1344" fill="#345"/><rect y="1300" width="768" height="44" fill="#f80"/></svg>';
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
  if (p.startsWith('/gw/file/')) return route.fulfill({ status: 200, contentType: 'image/svg+xml', body: SVG });
  if (p === '/gw/status') return json(STATUS);
  if (p === '/gw/gallery') return json({ items: GALLERY, count: GALLERY.length });
  if (p.startsWith('/gw/') || p.startsWith('/llm/')) return json({});
  return route.fulfill({ status: 404, body: '' });
};

(async () => {
  let browser;
  // Real scrollbars: with Playwright's hidden ones, scrollbar-gutter still reserves 15 px, so locking the page would shift it (no real browser does).
  const opts = { headless: true, ignoreDefaultArgs: ['--hide-scrollbars'] };
  try { browser = await chromium.launch({ ...opts, channel: 'msedge' }); } catch { browser = await chromium.launch(opts); }
  let fails = 0, runs = 0;
  const report = (name, bad) => { runs++; if (bad.length) fails++; console.log(`${bad.length ? 'FAIL' : 'ok  '} ${name}${bad.length ? ': ' + bad.join('; ') : ''}`); };
  for (const [width, height] of [[390, 844], [860, 900], [1400, 900]]) {
    const ctx = await browser.newContext({ viewport: { width, height }, colorScheme: 'dark' });
    await ctx.route('**/*', gateway);
    const page = await require('./arrive')(ctx.newPage()), errs = [];
    page.on('pageerror', e => errs.push(String(e).slice(0, 160)));
    await page.goto(ORIGIN + '/', { waitUntil: 'domcontentloaded' }); await page.waitForTimeout(1500);
    // Bring the first tile into view first, so the click itself doesn't scroll the page (and 'instant': the page scrolls smoothly).
    await page.evaluate(() => document.querySelector('.tile').scrollIntoView({ block: 'center', behavior: 'instant' })); await page.waitForTimeout(200);
    const before = await page.evaluate(() => scrollY);
    await page.click('.tile'); await page.waitForSelector('#lb[open]'); await page.waitForTimeout(800);
    const bad = [];
    const at = () => page.evaluate(() => { const r = e => e.getBoundingClientRect(); const img = r(document.querySelector('#lbImg')), side = r(document.querySelector('.lb-side'));
      return { y: scrollY, lock: document.documentElement.classList.contains('lb-lock'), imgTop: Math.round(img.top), imgBottom: Math.round(img.bottom), imgH: Math.round(img.height),
        sideTop: Math.round(side.top), lbTop: document.querySelector('#lb').scrollTop, H: innerHeight, close: r(document.querySelector('#lbClose')).bottom }; });
    const a = await at();
    if (!a.lock) bad.push('page behind not locked');
    if (!(a.imgTop >= 0 && a.imgBottom <= a.H + 1 && a.imgH > 200)) bad.push(`picture not fully on screen (${a.imgTop}..${a.imgBottom} of ${a.H})`);
    if (!(a.sideTop >= a.imgBottom - 1 && a.sideTop - a.imgBottom < 40)) bad.push(`details not right under the picture (${a.imgBottom} -> ${a.sideTop})`);
    await page.mouse.move(width / 2, Math.min(a.imgBottom - 20, height / 2)); await page.mouse.wheel(0, 500); await page.waitForTimeout(500);
    const b = await at();
    if (b.y !== before) bad.push(`Studio behind scrolled (${before} -> ${b.y})`);
    if (!(b.close > 0 && b.close < 120)) bad.push('Close scrolled off the screen');
    if (!(b.lbTop > 100 && Math.abs((a.sideTop - b.sideTop) - (a.imgTop - b.imgTop)) <= 1 && b.imgTop < a.imgTop)) bad.push(`picture and details didn't scroll up together (viewer scrollTop ${b.lbTop})`);
    await page.keyboard.press('Escape'); await page.waitForTimeout(300);
    const c = await page.evaluate(() => ({ lock: document.documentElement.classList.contains('lb-lock'), y: scrollY }));
    if (c.lock) bad.push('page still locked after closing');
    if (c.y !== before) bad.push(`page moved after closing (${before} -> ${c.y})`);
    if (errs.length) bad.push('script errors: ' + errs.join(' | '));
    report(`${width}px viewer: one column, picture ${a.imgTop}..${a.imgBottom}, details at ${a.sideTop}, after a scroll ${b.lbTop}px`, bad);
    await ctx.close();
  }
  await browser.close();
  console.log(fails ? `${fails} of ${runs} FAILED` : `all ${runs} passed`);
  process.exit(fails ? 1 : 0);
})();
