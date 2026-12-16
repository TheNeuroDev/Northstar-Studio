// The Studio progress pill (#hud: "Composing · loading the model…  12.3s  x") must stay inside the canvas and,
// on phones, must not cover the start-page welcome ("A song in a minute.") above it.
// Engines report raw log lines as progress (ACE-Step sends "06:29:35 | INFO | loading 5Hz LM tokenizer..."):
// the pill shows the message without the log prefix and cuts long text with "…" instead of running off screen.
// Fake gateway, no desktop, no GPU.
//   node tests\hud_fit_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)   SHOTS=1 -> tests\shots\hud-*.png
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const SHOTS = process.env.SHOTS ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const ORIGIN = 'http://northstar.test';
const UI = { labels: { fast: 'Test Fast', slow: 'Test Slow' }, picker: [['fast', 'Fast', 'test model'], ['slow', 'Slow', 'test model']],
  steps: { fast: [4, 12, 8, ''], slow: [10, 40, 20, ''] }, engines: { voice: 'Test Voice', music: 'Test Music' },
  defaultModel: 'fast', editProfile: 'slow', fallbackProfile: 'fast', preloadProfile: 'fast' };
const STATUS = { engine: 'music', ready: true, profile: null, profile_label: null, image: 'off', llm: false, code: true,
  chat_model: 'Test Chat', code_model: 'Test Chat', same_model: true, busy: 0, switching: null, pending: 0, tasks: 1, saved: 0,
  cost: { today_c: 1.2, idle_c: 3.4, w: 80 }, answering: 0, clip: null, parked: false,
  installed: { music: true, quality: true, edit: true, upscale: true, real: true, video: true, voice: true, fast: true, slow: true, code: true, clip: true } };
// Real progress lines seen from the engines (the first is from the bug report).
const LINES = [
  '06:29:35 | INFO | loading 5Hz LM tokenizer... it may take 80 seconds',
  '2026-12-12 06:29:35.123 | INFO     | acestep.handler:initialize_service:412 - Loading DiT model weights from checkpoints/acestep-v15-turbo',
  'Composing',
];
const KINDS = [['music', 'Test song'], ['voice', 'Hello there, this is a fairly long line of text to speak'], ['clip', 'https://www.youtube.com/watch?v=x']];

function gateway(G) {
  return async route => {
    const u = new URL(route.request().url()), p = u.pathname, m = route.request().method();
    const json = (o, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(o) });
    const file = { '/': 'index.html', '/index.html': 'index.html', '/app.js': 'app.js', '/fonts.css': 'fonts.css', '/app.css': 'app.css', '/clip-ai.js': 'clip-ai.js', '/clip-ai.css': 'clip-ai.css', '/manifest.webmanifest': 'manifest.webmanifest' }[p];
    if (file) {
      const f = path.join(WEB, file);
      if (!fs.existsSync(f)) return route.fulfill({ status: 404, body: '' });
      return route.fulfill({ status: 200, body: fs.readFileSync(f), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.html') ? 'text/html' : 'application/json' });
    }
    if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify(UI) + ';' });
    if (p === '/gw/status') return json({ ...STATUS, running: G.running });
    if (p.startsWith('/gw/task/')) return json({ status: 'running', stage: 'composing', progress: G.line, pct: 0.3, elapsed: 5 });
    if (p === '/gw/gallery') return json({ items: [], count: 0 });
    if (p === '/gw/chats') return json({ chats: [] });
    if (p === '/gw/memory') return json({ enabled: true, items: [] });
    if (p === '/gw/code/projects') return json({ projects: [], publicHost: 'northstar.test' });
    if (p === '/gw/voice/voices') return json({ voices: [] });
    if (p.startsWith('/gw/') || p.startsWith('/llm/') || p.startsWith('/sdcpp/')) return m === 'GET' ? json({}) : json({ ok: true });
    return route.fulfill({ status: 404, body: '' });
  };
}

const measure = () => {
  const r = s => { const e = document.querySelector(s); return e ? e.getBoundingClientRect() : null; };
  const cv = r('#canvas'), hud = r('#hud'), txt = document.querySelector('#hudText');
  const vis = s => { const e = document.querySelector(s); return e && e.offsetParent !== null && getComputedStyle(e).visibility !== 'hidden' && +getComputedStyle(e).opacity > 0.05; };
  const over = (a, b) => a && b && a.left < b.right - 1 && b.left < a.right - 1 && a.top < b.bottom - 1 && b.top < a.bottom - 1;
  const covered = ['#heroTitle', '#heroText', '#heroEyebrow', '#ideas', '#audioStage .acard'].filter(s => vis(s) && over(hud, r(s)));
  const cancel = r('#cancelBtn');
  const hit = cancel && document.elementFromPoint(cancel.left + cancel.width / 2, cancel.top + cancel.height / 2);
  return { on: document.querySelector('#hud').classList.contains('on'),
    inside: hud.left >= cv.left - 1 && hud.right <= cv.right + 1 && hud.top >= cv.top - 1 && hud.bottom <= cv.bottom + 1,
    inView: hud.left >= -1 && hud.right <= innerWidth + 1, covered, text: txt.textContent,
    cut: txt.scrollWidth > txt.clientWidth + 1 ? getComputedStyle(txt).textOverflow : 'fits',
    cancelOk: !!hit && (hit.id === 'cancelBtn' || document.querySelector('#cancelBtn').contains(hit)),
    hud: [Math.round(hud.left), Math.round(hud.right)], vw: innerWidth };
};

(async () => {
  let browser;
  try { browser = await chromium.launch({ headless: true, channel: 'msedge' }); } catch { browser = await chromium.launch({ headless: true }); }
  const sizes = { 'phone-13': devices['iPhone 13'], 'phone-375': { ...devices['iPhone 13'], viewport: { width: 375, height: 667 } }, 'phone-320': devices['iPhone SE'],
    desktop: { viewport: { width: 1440, height: 900 } } };
  let fails = 0, runs = 0;
  for (const [sz, dev] of Object.entries(sizes)) for (const [kind, title] of KINDS) {
    // One page per size and tab; the fake task's progress line changes between checks.
    const ctx = await browser.newContext({ ...dev, colorScheme: 'dark' });
    const G = { running: [{ id: kind + '-t1', kind, mode: '', title }], line: LINES[0] };
    await ctx.route('**/*', gateway(G));
    const page = await ctx.newPage(); const errs = [];
    page.on('pageerror', e => errs.push(String(e).slice(0, 160)));
    await page.goto(ORIGIN + '/', { waitUntil: 'domcontentloaded' });
    await page.waitForTimeout(400);
    await page.click(`#modes button[data-mode="${kind}"]`).catch(() => {});
    for (const [li, line] of LINES.entries()) {
    runs++;
    G.line = line;
    // wait for the page's next task poll to show this line (the last word of its start, any case)
    await page.waitForFunction(want => document.querySelector('#hud.on') && document.querySelector('#hudText').textContent.toLowerCase().includes(want),
      line === 'Composing' ? (kind === 'clip' ? 'clipping · composing' : kind === 'voice' ? 'speaking · composing' : 'composing') : line.split(/[-|]\s+/).pop().slice(0, 14).toLowerCase(), { timeout: 8000 }).catch(() => {});
    await page.evaluate(() => document.querySelector('#canvas').scrollIntoView({ block: 'start', behavior: 'instant' }));
    await page.waitForTimeout(250);
    const res = await page.evaluate(measure);
    if (SHOTS && li < 2) await page.screenshot({ path: path.join(SHOTS, `hud-${sz}-${kind}-${li}.png`) });
    const raw = /\|\s*(INFO|DEBUG|WARNING)\s*\||\d{2}:\d{2}:\d{2}|acestep\./.test(res.text);
    const ok = res.on && res.inside && res.inView && !res.covered.length && res.cancelOk && !raw && (res.cut === 'fits' || res.cut === 'ellipsis') && !errs.length;
    if (!ok) fails++;
    console.log(`${ok ? 'ok  ' : 'FAIL'} ${sz} ${kind} line${li}: ${res.on ? '' : 'NOT SHOWN, '}${res.inside ? '' : 'OUTSIDE CANVAS, '}${res.inView ? '' : 'OFF SCREEN ' + res.hud.join('..') + '/' + res.vw + ', '}` +
      `${res.covered.length ? 'COVERS ' + res.covered.join(' ') + ', ' : ''}${res.cancelOk ? '' : 'CANCEL BLOCKED, '}${raw ? 'RAW LOG TEXT, ' : ''}text "${res.text}" (${res.cut})${errs.length ? ' errors: ' + errs.join(' | ') : ''}`);
    }
    if (kind === 'music') { G.line = LINES[1]; await page.waitForTimeout(2600);   // a picture on the canvas: the pill floats on its bottom edge, still inside
      runs++;
      const ok2 = await page.evaluate(() => {   // what the page's frameOn() does (app.js keeps it private)
        const c = document.querySelector('#canvas'); c.classList.add('has-frame'); c.classList.remove('is-empty', 'audio-mode');
        document.querySelector('#audioStage').classList.remove('on'); dispatchEvent(new Event('resize')); return true; });
      await page.waitForTimeout(400);
      const r2 = await page.evaluate(measure);
      if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `hud-${sz}-picture.png`) });
      const good = ok2 && r2.on && r2.inside && r2.inView && r2.cancelOk && r2.cut !== 'clip';
      if (!good) fails++;
      console.log(`${good ? 'ok  ' : 'FAIL'} ${sz} picture: ${r2.inside ? '' : 'OUTSIDE CANVAS, '}${r2.inView ? '' : 'OFF SCREEN, '}${r2.cancelOk ? '' : 'CANCEL BLOCKED, '}text "${r2.text}" (${r2.cut})`);
    }
    await ctx.close();
  }
  await browser.close();
  console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`);
  process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
