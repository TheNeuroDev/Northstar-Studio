// Layout by window width and the Size setting. Fake gateway, no desktop, no GPU.
//   node tests\tablet_layout_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)   SHOTS=1 -> tests\shots\layout-*.png
// Phone (640 px and under): tab bar at the bottom, composer under the canvas. Tablet (641 to 900 px, e.g. a half-screen
// window on a 200-250% display): the side rail stays and the composer sits beside the canvas, so the aspect ratio boxes
// stay small. Desktop: as before. Size (brand.density): Spacious, Moderate and Tight make Studio's controls shorter.
// Every size: nothing sticks out sideways, no script errors.
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const SHOTS = process.env.SHOTS ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const ORIGIN = 'http://northstar.test';
const UI = density => ({ labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model'], ['slow', 'Slow', 'test model']], steps: { fast: [4, 12, 8, ''], slow: [10, 40, 20, ''] },
  engines: { voice: 'Test Voice', music: 'Test Music' }, defaultModel: 'fast', editProfile: 'slow', fallbackProfile: 'fast', preloadProfile: 'fast', brand: { density } });
const STATUS = { engine: 'llm', ready: true, profile: null, image: 'off', llm: true, code: true, chat_model: 'Test Chat', code_model: 'Test Chat', same_model: true,
  busy: 0, switching: null, pending: 0, tasks: 0, saved: 0, cost: { today_c: 4.8, idle_c: 3.4, w: 80 }, answering: 0, clip: null, parked: false, running: [],
  installed: { music: true, edit: true, upscale: true, video: true, voice: true, fast: true, slow: true, code: true, clip: true } };

const gateway = density => async route => {
  const p = new URL(route.request().url()).pathname;
  const json = o => route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(o) });
  const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;
  if (file) {
    const f = path.join(WEB, file);
    if (!fs.existsSync(f)) return route.fulfill({ status: 404, body: '' });
    return route.fulfill({ status: 200, body: fs.readFileSync(f), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : 'text/html' });
  }
  if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify(UI(density)) + ';' });
  if (p === '/gw/status') return json(STATUS);
  if (p === '/gw/gallery') return json({ items: [], count: 0 });
  if (p.startsWith('/gw/') || p.startsWith('/llm/')) return json({});
  return route.fulfill({ status: 404, body: '' });
};

(async () => {
  let browser;
  try { browser = await chromium.launch({ headless: true, channel: 'msedge' }); } catch { browser = await chromium.launch({ headless: true }); }
  let fails = 0, runs = 0;
  const measure = page => page.evaluate(() => {
    const box = s => { const e = document.querySelector(s); if (!e) return null; const r = e.getBoundingClientRect(); return { l: Math.round(r.left), r: Math.round(r.right), t: Math.round(r.top), b: Math.round(r.bottom), w: Math.round(r.width), h: Math.round(r.height) }; };
    return { rail: box('.siderail'), stage: box('.stage'), comp: box('.composer'), ratio: box('.ratio'), H: innerHeight,
      wide: document.scrollingElement.scrollWidth - innerWidth, density: document.documentElement.dataset.density || '' };
  });
  const open = async (width, density) => {
    const ctx = await browser.newContext({ viewport: { width, height: 900 }, colorScheme: 'dark' });
    await ctx.route('**/*', gateway(density));
    const page = await require('./arrive')(ctx.newPage()), errs = [];
    page.on('pageerror', e => errs.push(String(e).slice(0, 160)));
    await page.goto(ORIGIN + '/', { waitUntil: 'domcontentloaded' }); await page.waitForTimeout(1500);
    return { ctx, page, errs };
  };
  const report = (name, bad) => { runs++; if (bad.length) fails++; console.log(`${bad.length ? 'FAIL' : 'ok  '} ${name}${bad.length ? ': ' + bad.join('; ') : ''}`); };

  // Layout by width.
  for (const width of [390, 640, 641, 700, 860, 900, 901, 1000, 1400]) {
    const { ctx, page, errs } = await open(width, '');
    const m = await measure(page), bad = [];
    const phone = width <= 640, tablet = !phone && width <= 900;
    if (phone) {
      if (!(m.rail.t > m.H - 100)) bad.push(`tab bar not at the bottom (top ${m.rail.t})`);
      if (!(m.comp.t >= m.stage.b - 1)) bad.push('composer not under the canvas');
    } else {
      if (!(m.rail.l === 0 && m.rail.h > m.H * .9)) bad.push('side rail missing');
      if (!(m.comp.l >= m.stage.r)) bad.push('composer not beside the canvas');
      const want = tablet ? 300 : width <= 1100 ? 360 : 404;
      if (Math.abs(m.comp.w - want) > 2) bad.push(`composer ${m.comp.w} px, want ${want}`);
      if (tablet && !(m.rail.w >= 60 && m.rail.w <= 80)) bad.push(`rail ${m.rail.w} px wide`);
      if (!(m.ratio.w < 130)) bad.push(`aspect ratio box ${m.ratio.w} px wide`);
    }
    if (m.wide > 1) bad.push(`page sticks out ${m.wide}px sideways`);
    if (errs.length) bad.push('script errors: ' + errs.join(' | '));
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `layout-${width}.png`) });
    report(`${width}px: ${phone ? 'phone' : tablet ? 'tablet' : 'desktop'} layout, ratio box ${m.ratio.w}x${m.ratio.h}`, bad);
    await ctx.close();
  }
  // Size setting: each step makes the aspect ratio boxes and Generate shorter, on desktop, tablet and phone.
  for (const width of [390, 860, 1400]) {
    const h = {};
    for (const d of ['', 'moderate', 'tight']) {
      const { ctx, page, errs } = await open(width, d);
      const m = await measure(page);
      h[d || 'spacious'] = { ratio: m.ratio.h, go: await page.$eval('#goBtn', b => Math.round(b.getBoundingClientRect().height)), wide: m.wide, density: m.density, errs };
      if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `layout-${width}-${d || 'spacious'}.png`) });
      await ctx.close();
    }
    const bad = [], { spacious: s, moderate: md, tight: t } = h;
    if (!(s.ratio === 62 && md.ratio === 50 && t.ratio === 38)) bad.push(`ratio heights ${s.ratio}/${md.ratio}/${t.ratio}, want 62/50/38`);
    if (!(s.go > md.go && md.go > t.go)) bad.push(`Generate heights ${s.go}/${md.go}/${t.go}`);
    if (md.density !== 'moderate' || t.density !== 'tight' || s.density !== '') bad.push('density not applied from the brand block');
    for (const [k, v] of Object.entries(h)) { if (v.wide > 1) bad.push(`${k} sticks out sideways`); if (v.errs.length) bad.push(`${k} script errors: ${v.errs.join(' | ')}`); }
    report(`${width}px: Size spacious/moderate/tight -> ratio ${s.ratio}/${md.ratio}/${t.ratio}, Generate ${s.go}/${md.go}/${t.go}`, bad);
  }
  await browser.close();
  console.log(fails ? `${fails} of ${runs} FAILED` : `all ${runs} passed`);
  process.exit(fails ? 1 : 0);
})();
