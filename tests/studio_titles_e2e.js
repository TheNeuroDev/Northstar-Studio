// Studio's card titles ("Make an image", "Edit an image", "Make a part"…) and field labels in a narrow composer.
// Fake gateway, no desktop, no GPU.   node tests\studio_titles_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)
// Checks, at phone, narrow desktop (the 360 px composer) and wide desktop, for every Studio card: there is a bold title,
// it stays on one line (no "Edit / an / image" one word per line), the model name beside or under it stays inside the
// card, every field label's parts stay inside the card, a label's description sits on its own line under it, and no text
// is smaller than 11 px. No script errors.
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const ORIGIN = 'http://northstar.test';
const UI = { labels: { fast: 'Qwen-Image 2.1 Turbo', slow: 'Qwen-Image 2.1 Lightning Edit' },
  picker: [['fast', 'Turbo', 'Qwen-Image 2.1 Turbo, about 10 s'], ['slow', 'Standard', 'Qwen-Image 2.1, about 40 s'], ['real', 'Realistic', 'A realistic model, about 30 s']],
  steps: { fast: [4, 12, 8, ''], slow: [10, 40, 20, ''], real: [10, 40, 20, ''] }, engines: { voice: 'A long voice engine name', music: 'A long music engine name' },
  defaultModel: 'fast', editProfile: 'slow', fallbackProfile: 'fast', preloadProfile: 'fast' };
const STATUS = { engine: 'llm', ready: true, profile: null, image: 'off', llm: true, code: true, chat_model: 'Test Chat', code_model: 'Test Chat', same_model: true,
  busy: 0, switching: null, pending: 0, tasks: 0, saved: 0, cost: { today_c: 4.8, idle_c: 3.4, w: 80 }, answering: 0, clip: null, parked: false, running: [],
  installed: { music: true, edit: true, upscale: true, video: true, voice: true, fast: true, slow: true, real: true, code: true, clip: true, cad: true } };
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
  for (const width of [390, 860, 1000, 1400]) {
    const ctx = await browser.newContext({ viewport: { width, height: 900 }, colorScheme: 'dark' });
    await ctx.route('**/*', gateway);
    const page = await require('./arrive')(ctx.newPage()), errs = [];
    page.on('pageerror', e => errs.push(String(e).slice(0, 160)));
    await page.goto(ORIGIN + '/', { waitUntil: 'domcontentloaded' }); await page.waitForTimeout(1500);
    const r = await page.evaluate(() => {
      const out = [], lines = e => { const cs = getComputedStyle(e), lh = parseFloat(cs.lineHeight) || parseFloat(cs.fontSize) * 1.25; return Math.round(e.getBoundingClientRect().height / lh); };
      for (const p of document.querySelectorAll('.composer .panel')) {
        const was = p.classList.contains('on'); p.classList.add('on');
        const name = p.dataset.panel, box = p.getBoundingClientRect(), h2 = p.querySelector('.panel-head h2'), model = p.querySelector('.panel-head .model'), bad = [];
        if (!h2) bad.push('no bold title');
        else {
          if (h2.getBoundingClientRect().height > parseFloat(getComputedStyle(h2).fontSize) * 1.6) bad.push(`title "${h2.textContent}" wraps`);
          if (model && model.textContent.trim() && model.getBoundingClientRect().right > box.right + 1) bad.push('model name sticks out');
        }
        for (const l of p.querySelectorAll('.label')) {
          if (!l.offsetParent) continue;
          for (const s of l.children) {
            const b = s.getBoundingClientRect();
            if (b.right > box.right + 1) bad.push(`label "${l.textContent.trim().slice(0, 30)}" sticks out`);
            if (s === l.firstElementChild && lines(s) > 1) bad.push(`label "${s.textContent.trim()}" wraps`);
            // A description (<small>) sits on its own line under the label, never squeezed beside it.
            if (s.tagName === 'SMALL' && s.textContent.trim() && b.top < l.firstElementChild.getBoundingClientRect().bottom - 1) bad.push(`"${s.textContent.trim().slice(0, 30)}" not under its label`);
          }
        }
        // Readable sizes: no text in a card smaller than 11 px.
        for (const e of p.querySelectorAll('*')) {
          if (!e.offsetParent || ![...e.childNodes].some(n => n.nodeType === 3 && n.textContent.trim())) continue;
          const fs = parseFloat(getComputedStyle(e).fontSize); if (fs < 11) { bad.push(`"${e.textContent.trim().slice(0, 24)}" is ${fs}px`); break; }
        }
        if (!was) p.classList.remove('on');
        out.push({ name, bad });
      }
      return out;
    });
    for (const { name, bad } of r) {
      runs++; if (bad.length) fails++;
      console.log(`${bad.length ? 'FAIL' : 'ok  '} ${width}px ${name}${bad.length ? ': ' + bad.join('; ') : ''}`);
    }
    if (errs.length) { runs++; fails++; console.log(`FAIL ${width}px script errors: ${errs.join(' | ')}`); }
    await ctx.close();
  }
  await browser.close();
  console.log(fails ? `${fails} of ${runs} FAILED` : `all ${runs} passed`);
  process.exit(fails ? 1 : 0);
})();
