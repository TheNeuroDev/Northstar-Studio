// Phone screenshots (iPhone 13) of every error screen, against a fake gateway: no desktop, no GPU.
//   node tests\error_shots.js [one scenario]   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)   SHOTS=1 -> tests\shots\err-*.png
// Each scenario also checks the page shows its message and throws no script errors.
const { chromium, devices } = require('playwright-core');
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const SHOTS = process.env.SHOTS ? path.join(__dirname, 'shots') : null; if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const ORIGIN = 'http://northstar.test';
const UI = { labels: { fast: 'Test Fast', slow: 'Test Slow' }, picker: [['fast', 'Fast', 'test model'], ['slow', 'Slow', 'test model']],
  steps: { fast: [4, 12, 8, ''], slow: [10, 40, 20, ''] }, engines: { voice: 'Test Voice', music: 'Test Music' },
  defaultModel: 'fast', editProfile: 'slow', fallbackProfile: 'fast', preloadProfile: 'fast' };
const BASE = { engine: 'llm', ready: true, profile: null, profile_label: null, image: 'off', llm: true, code: true,
  chat_model: 'Test Chat', code_model: 'Test Chat', same_model: true, busy: 0, switching: null, pending: 0, tasks: 0, saved: 0,
  cost: { today_c: 1.2, idle_c: 3.4, w: 80 }, answering: 0, clip: null, parked: false, running: [],
  installed: { music: true, quality: true, edit: true, upscale: true, real: true, video: true, voice: true, fast: true, slow: true, code: true, clip: true } };

// name, what the user should see (regex on page text), start hash, status overrides, route overrides, steps
const SCENARIOS = [
  { name: 'offline', expect: /can.t reach/i, hash: '#chat', offline: true, steps: async p => p.waitForTimeout(5000) },
  { name: 'offline-then-back', expect: /Message Northstar|Think it/i, hash: '#chat', offlineFor: 6000, steps: async p => p.waitForTimeout(12000), noBoot: true },
  { name: 'gateway-503', expect: /unreachable|reach/i, hash: '', down: true },
  { name: 'model-load-failed', expect: /couldn.t load|went wrong/i, hash: '#chat',
    st: { engine: 'off', llm: false, ready: false, switching: { engine: 'llm', stage: 'error', error: 'llama-server exited: out of memory (CUDA)', elapsed: 40 } },
    use: { status: 500, body: { error: 'llama-server exited: out of memory (CUDA)' } } },
  { name: 'chat-asleep', expect: /isn't loaded/i, hash: '#chat', st: { engine: 'image', profile: 'fast', llm: false, ready: true, image: 'ready' } },
  { name: 'switch-ask', expect: /still making something/i, hash: '', st: { engine: 'image', profile: 'fast', llm: false, ready: true, image: 'ready', busy: 1 },
    steps: async p => { await p.click('#views button[data-view="chat"]'); await p.waitForTimeout(600); await p.click('.loadbar:visible .lb-go'); } },
  { name: 'job-lost-restart', expect: /restarted/i, hash: '', st: { engine: 'music', ready: true, llm: false, running: [{ id: 'music-x', kind: 'music', mode: '', title: 'Lost song' }] }, taskGone: true },
  { name: 'task-failed', expect: /out of memory|failed|went wrong/i, hash: '', st: { engine: 'voice', ready: true, llm: false, running: [{ id: 'voice-x', kind: 'voice', mode: '', title: 'Hello there' }] },
    task: { status: 'failed', error: 'CUDA out of memory. Tried to allocate 2.00 GiB', stage: 'speak', progress: '' } },
  { name: 'disk-full', expect: /disk is full/i, hash: '', st: { engine: 'upscale', ready: true, llm: false, running: [{ id: 'up-x', kind: 'upscale', mode: '', title: 'A cat' }] },
    task: { status: 'failed', error: 'There is not enough space on the disk.', stage: 'save', progress: '' } },
  { name: 'chat-answer-error', expect: /error|went wrong|try again|stopp/i, hash: '#chat', stream500: true,
    steps: async p => { await p.fill('#chatInput', 'hello'); await p.click('#sendBtn'); await p.waitForTimeout(3500); } },
  { name: 'clip-bad-link', expect: /YouTube links only/, hash: '', clipErr: 'Paste a YouTube video link, or download the video and use Upload a video.',
    steps: async p => { await p.evaluate(() => window.NorthstarKit && 0); const b = await p.$('[data-mode="clip"]'); if (b) await b.click(); await p.waitForTimeout(600);
      const inp = await p.$('#clipUrl, input[type="url"]'); if (inp) { await inp.fill('https://example.com/not-a-video'); }
      await p.waitForTimeout(800); } },   // the page itself blocks a non-YouTube link (Make clips stays off)
];

let T0 = 0;
function gateway(sc) {
  const st = { ...BASE, ...(sc.st || {}) };
  return async route => {
    const u = new URL(route.request().url()), p = u.pathname, m = route.request().method();
    const json = (o, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(o) });
    const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;   // any page file, like the gateway
    if (file) return route.fulfill({ status: 200, body: fs.readFileSync(path.join(WEB, file)), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.html') ? 'text/html' : 'application/json' });
    if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify(UI) + ';' });
    if (sc.offlineFor && Date.now() - T0 < sc.offlineFor && (p.startsWith('/gw/') || p.startsWith('/llm/'))) return route.abort('internetdisconnected');
    if (sc.offline && (p.startsWith('/gw/') || p.startsWith('/llm/') || p.startsWith('/sdcpp/'))) return route.abort('internetdisconnected');
    if (sc.down && (p.startsWith('/gw/') || p.startsWith('/llm/'))) return json({ error: 'The gateway is not running.' }, 503);
    if (p === '/gw/status') return json(st);
    if (m === 'GET' && p.startsWith('/gw/task/')) {
      if (sc.taskGone) return json({ error: 'unknown task' }, 404);
      return json({ status: 'running', stage: 'x', progress: 'Working', pct: 0.2, ...(sc.task || {}) });
    }
    if (p === '/gw/use') return sc.use ? json(sc.use.body, sc.use.status) : json({ ok: true });
    if (p === '/gw/clip' && m === 'POST' && sc.clipErr) return json({ error: sc.clipErr }, 400);
    if (p === '/gw/gallery') return json({ items: [], count: 0 });
    if (p === '/gw/chats') return json({ chats: [] });
    if (p === '/gw/memory') return json({ enabled: true, items: [] });
    if (p === '/gw/code/projects') return json({ projects: [], publicHost: 'northstar.test' });
    if (p === '/gw/code/models') return json({ models: [], current: null });
    if (p === '/gw/code/chats') return json({ chats: [] });
    if (p === '/gw/energy') return json(require('./mock.js').energy());
    if (p.startsWith('/gw/energy/details')) return json(require('./mock.js').energyDetails());
    if (p === '/gw/voice/voices') return json({ voices: [] });
    if (p === '/gw/llm/start') return sc.stream500 ? json({ error: 'The chat model stopped while answering (llama-server exited).' }, 502) : json({ ok: true });
    if (p.startsWith('/gw/llm/stream/')) return json({ error: 'gone' }, 500);
    if (p.startsWith('/llm/')) return json({ choices: [{ message: { content: 'Mock title' } }] });
    if (p.startsWith('/gw/') || p.startsWith('/sdcpp/')) return m === 'GET' ? json({}) : json({ ok: true });
    return route.fulfill({ status: 404, body: '' });
  };
}

(async () => {
  const browser = await chromium.launch({ channel: 'msedge' });
  let fails = 0;
  for (const sc of SCENARIOS) {
    if (process.argv[2] && sc.name !== process.argv[2]) continue;
    const ctx = await browser.newContext({ ...devices['iPhone 13'], colorScheme: 'dark' });
    await ctx.route('**/*', gateway(sc));
    const page = await ctx.newPage(); const errs = [];
    page.on('pageerror', e => errs.push(String(e).slice(0, 160)));
    T0 = Date.now();
    await page.goto(ORIGIN + '/' + (sc.hash || ''), { waitUntil: 'domcontentloaded' });
    await page.waitForTimeout(2500);
    if (sc.steps) { try { await sc.steps(page); } catch (e) { errs.push('step: ' + String(e).slice(0, 120)); } }
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `err-${sc.name}.png`) });
    const text = await page.evaluate(() => document.body.innerText); if (process.env.SAY) console.log(text.split('\n').filter(l => sc.expect.test(l)).join(' | '));
    const seen = sc.expect.test(text) && !(sc.noBoot && await page.evaluate(() => document.querySelector('#boot').classList.contains('on')));
    const toast = await page.evaluate(() => [...document.querySelectorAll('.toast span')].map(s => s.textContent).join(' | '));
    const ok = seen && !errs.length;
    if (!ok) fails++;
    console.log(`${ok ? 'ok  ' : 'FAIL'} ${sc.name}${seen ? '' : ' (message not shown)'}${errs.length ? ' errors: ' + errs.join(' | ') : ''}${toast ? '  toast: ' + toast : ''}`);
    await ctx.close();
  }
  await browser.close();
  console.log(fails ? `${fails} failed` : 'all ok');
  process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
