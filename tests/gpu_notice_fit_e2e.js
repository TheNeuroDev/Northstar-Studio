// The Studio GPU notice ("The GPU is busy with Chat" / "Loading ...") must never be cut off by the media window.
// Fake gateway, no desktop, no GPU. Every Studio tab x empty / wide picture / tall picture x phone and desktop.
//   node tests\gpu_notice_fit_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)   SHOTS=1 -> tests\shots\notice-*.png
// Checks: the whole notice card sits inside the canvas, and both buttons can be tapped (nothing on top of them).
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const SHOTS = process.env.SHOTS ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const ORIGIN = 'http://northstar.test';
const UI = { labels: { fast: 'Test Fast', slow: 'Test Slow', video: 'Test Video' }, picker: [['fast', 'Fast', 'test model'], ['slow', 'Slow', 'test model']],
  steps: { fast: [4, 12, 8, ''], slow: [10, 40, 20, ''] }, engines: { voice: 'Test Voice', music: 'Test Music' },
  defaultModel: 'fast', editProfile: 'slow', fallbackProfile: 'fast', preloadProfile: 'fast' };
const STATUS = { engine: 'llm', ready: true, profile: null, profile_label: null, image: 'off', llm: true, code: true,
  chat_model: 'Test Chat', code_model: 'Test Chat', same_model: true, busy: 0, switching: null, pending: 0, tasks: 0, saved: 0,
  cost: { today_c: 1.2, idle_c: 3.4, w: 80 }, answering: 0, clip: null, parked: false, running: [],
  installed: { music: true, quality: true, edit: true, upscale: true, real: true, video: true, voice: true, fast: true, slow: true, code: true, clip: true } };
const PIX = { empty: null, wide: [1664, 960], tall: [768, 1344] };
const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');
const MODES = ['image', 'edit', 'video', 'voice', 'music', 'clip'];
const TEXT = { image: 'a lighthouse at dusk', edit: 'make it night', video: 'waves rolling in', voice: 'Hello there.', music: 'calm piano' };

function gateway(pix, G) {
  const gallery = pix ? [{ id: 'job1-0', job: 'job1', kind: 'image', mode: 'generate', file: '2026-12/img1.png', thumb: 'thumbs/2026-12/img1.jpg',
    prompt: 'test picture', width: pix[0], height: pix[1], created: 1765000000000 }] : [];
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
    if (p.startsWith('/gw/task/')) { G.running = []; return json({ status: 'done', entry: gallery[0] }); }
    if (p === '/gw/clip/upload') return json({ ok: true, upload: 'up0123456789abcdef', bytes: 4096 });
    if (p === '/gw/clip') { G.clip = route.request().postDataJSON(); return json({ task: 'clip1' }, 202); }
    if (p === '/gw/use') return json({ error: 'llm-busy' }, 409);          // Chat holds the GPU -> "The GPU is busy with Chat"
    if (p === '/gw/gallery') return json({ items: gallery, count: gallery.length });
    if (p === '/gw/chats') return json({ chats: [] });
    if (p === '/gw/memory') return json({ enabled: true, items: [] });
    if (p === '/gw/code/projects') return json({ projects: [], publicHost: 'northstar.test' });
    if (p === '/gw/voice/voices') return json({ voices: [] });
    if (p.startsWith('/gw/') || p.startsWith('/llm/') || p.startsWith('/sdcpp/')) return m === 'GET' ? json({}) : json({ ok: true });
    return route.fulfill({ status: 404, body: '' });
  };
}

// Is the whole card inside the canvas, and does a tap on each button's centre land on that button?
const measure = async () => {
  const r = e => e.getBoundingClientRect();
  const cv = r(document.querySelector('#canvas')), card = r(document.querySelector('.sleep-card'));
  const t0 = r(document.querySelector('#sleepTitle')), seen = t0.top >= 0 && t0.bottom <= innerHeight;
  const inside = card.top >= cv.top - 1 && card.bottom <= cv.bottom + 1 && card.left >= cv.left - 1 && card.right <= cv.right + 1;
  const taps = [];
  for (const b of document.querySelectorAll('#sleepRow button')) {
    if (b.offsetParent === null) continue;
    b.scrollIntoView({ block: 'center', behavior: 'instant' }); await new Promise(r => setTimeout(r, 120));
    const br = r(b), hit = document.elementFromPoint(br.left + br.width / 2, br.top + br.height / 2);
    taps.push({ id: b.id, ok: !!hit && (hit === b || b.contains(hit)), hit: hit ? (hit.id || hit.className || hit.tagName) : 'none' });
  }
  return { seen, inside, taps, card: [Math.round(card.top - cv.top), Math.round(card.bottom - cv.top)], canvasH: Math.round(cv.height),
    title: document.querySelector('#sleepTitle').textContent };
};

(async () => {
  const opts = { headless: true };
  let browser;
  try { browser = await chromium.launch({ ...opts, channel: 'msedge' }); } catch { browser = await chromium.launch(opts); }
  const sizes = { phone: { ...devices['iPhone 13'] }, desktop: { viewport: { width: 1440, height: 900 } } };
  let fails = 0, runs = 0;
  for (const [sz, dev] of Object.entries(sizes)) for (const [pk, pix] of Object.entries(PIX)) {
    const ctx = await browser.newContext({ ...dev, colorScheme: 'dark' });
    await ctx.addInitScript(() => { window.confirm = () => true; });
    // Studio opens on its start page: with a picture, an upscale finishes on load and puts it on the canvas.
    const G = { running: pix ? [{ id: 'up1', kind: 'upscale', mode: '', title: 'test picture' }] : [] };
    await ctx.route('**/*', gateway(pix, G));
    const page = await require('./arrive')(ctx.newPage()); const errs = [];
    page.on('pageerror', e => errs.push(String(e).slice(0, 160)));
    await page.goto(ORIGIN + '/', { waitUntil: 'domcontentloaded' });
    await page.waitForTimeout(pix ? 4500 : 1800);   // with a picture, let its 'saved' toast go
    for (const mode of MODES) {
      runs++;
      await page.evaluate(() => { const c = document.querySelector('#sleepCancel'); if (document.querySelector('#sleep.on') && c) c.click(); });
      await page.evaluate(() => scrollTo(0, 0)); await page.click(`#modes button[data-mode="${mode}"]`); await page.waitForTimeout(250);
      const ta = await page.$({ image: '#imgPrompt', edit: '#editPrompt', video: '#vidPrompt', voice: '#voiceText', music: '#musicPrompt' }[mode] || '#none');
      if (ta && await ta.isVisible()) await ta.fill(TEXT[mode]);
      if (mode === 'clip') {   // Make clips needs an uploaded video; there is no link to paste
        if (await page.$('#clipUrl, #clipSources')) { fails++; console.log(`FAIL ${sz} ${pk} clip: still offers a link`); }
        await page.setInputFiles('#clipFileInput', { name: 'holiday talk.mp4', mimeType: 'video/mp4', buffer: Buffer.alloc(4096) });
        await page.waitForFunction(() => document.querySelector('#clipFileState').textContent === 'uploaded' && !document.querySelector('#goBtn').disabled, null, { timeout: 8000 }).catch(() => {});
      }
      if (mode === 'edit') {   // Generate needs a source picture: the one on the canvas, or an upload
        const cur = await page.$('.src[data-src="edit"] button[title="Use the image on the canvas"]');
        if (cur) await cur.click();
        else {
          const up = await page.$('.src[data-src="edit"] button[title="Upload an image"]');
          if (up) { const [fc] = await Promise.all([page.waitForEvent('filechooser'), up.click()]); await fc.setFiles({ name: 'src.png', mimeType: 'image/png', buffer: PNG }); }
        }
        await page.waitForTimeout(400);
      }
      await page.click('#goBtn').catch(() => {});
      await page.waitForTimeout(1200);
      const on = await page.evaluate(() => !!document.querySelector('#sleep.on'));
      if (mode === 'clip') { if (on) { fails++; console.log(`FAIL ${sz} ${pk} clip: asks for the GPU, but it runs on the chat model that is loaded`); }
        const c = G.clip || {}; if (c.upload !== 'up0123456789abcdef' || 'url' in c) { fails++; console.log(`FAIL ${sz} ${pk} clip: the job should start from the upload (${JSON.stringify(G.clip)})`); } continue; }
      if (!on) { fails++; console.log(`FAIL ${sz} ${pk} ${mode}: no notice, though Chat holds the GPU`); continue; }
      if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `notice-${sz}-${pk}-${mode}.png`) });
      const res = await page.evaluate(measure);
      const ok = res.seen && res.inside && res.taps.length && res.taps.every(t => t.ok);
      if (!ok) fails++;
      console.log(`${ok ? 'ok  ' : 'FAIL'} ${sz} ${pk} ${mode}: ${res.seen ? '' : 'NOT IN VIEW, '}card ${res.card.join('-')} in canvas ${res.canvasH}px, taps ${res.taps.map(t => t.id + (t.ok ? '' : ' BLOCKED by ' + t.hit)).join(', ')}`);
    }
    if (errs.length) { fails++; console.log(`FAIL ${sz} ${pk} script errors: ${errs.join(' | ')}`); }
    await ctx.close();
  }
  await browser.close();
  console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`);
  process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
