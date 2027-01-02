// Code at this PC without Tailscale, in a real browser: the Northstar page served over plain http://127.0.0.1 (a fake
// gateway), the REAL sign-in gate (desktop\tools\code-gate.js, on Bun) on another 127.0.0.1 port, a fake OpenCode
// behind it. No routing tricks: real ports, real cookies, a real frame. No desktop, no GPU.
//   node tests\code_local_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules; Bun: on PATH, set BUN, or npm i bun there)
//   SHOTS=1 -> tests\shots\code-local.png
// Checks: Code opens its workspace from http://127.0.0.1 (no "tailnet only" note), signs in, the frame loads and talks
// to the page (the loading screen reaches 100 %), Settings opens, a reload stays signed in; another page on this PC
// can't use the workspace with the same cookie or show it in a frame of its own; no script errors.
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium } = pw;
const fs = require('fs'), os = require('os'), path = require('path'), http = require('http'), crypto = require('crypto');
const { spawn, execFileSync } = require('child_process');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const GATE = path.join(__dirname, '..', 'desktop', 'tools', 'code-gate.js');
const SHOTS = process.env.SHOTS ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const which = c => { try { return execFileSync(process.platform === 'win32' ? 'where' : 'which', [c], { encoding: 'utf8' }).split(/\r?\n/)[0].trim(); } catch { return ''; } };
const BUN = process.env.BUN || (process.versions.bun && process.execPath) ||
  [process.env.NODE_PATH && path.join(process.env.NODE_PATH, 'bun', 'bin', 'bun.exe'), process.env.NODE_PATH && path.join(process.env.NODE_PATH, 'bun', 'bin', 'bun')].find(f => f && fs.existsSync(f)) || which('bun') ||
  (process.env.NORTHSTAR_GATE_EXE && fs.existsSync(process.env.NORTHSTAR_GATE_EXE) ? process.env.NORTHSTAR_GATE_EXE : '');   // the desktop's gate binary (Bun when BUN_BE_BUN=1; tests\run.ps1 sets it)
if (!BUN) { console.log('skipped: Bun not found (cd %TEMP%\\northstar-e2e && npm i bun, or set BUN)'); process.exit(3); }

const KEY = crypto.randomBytes(16).toString('hex'), USER = 'tester', PASS = crypto.randomBytes(12).toString('hex');
let hits = [];   // API calls that reached the fake OpenCode
const upstream = http.createServer((req, res) => {
  if (req.headers.authorization !== 'Basic ' + Buffer.from('opencode:' + KEY).toString('base64')) { res.writeHead(401); return res.end(); }
  if (req.url.startsWith('/api/')) { hits.push(req.method + ' ' + req.url); res.writeHead(200, { 'content-type': 'application/json' }); return res.end('{}'); }
  res.writeHead(200, { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-cache' });
  res.end(`<!doctype html><html><head><meta charset="utf-8"><title>OpenCode</title></head><body style="background:#0b0b0f;color:#ddd">
<main><div contenteditable="true" style="min-height:40px;border:1px solid #444">message box</div></main></body></html>`);
});
const listen = (s, port = 0) => new Promise(r => s.listen(port, '127.0.0.1', () => r(s.address().port)));
const freePort = () => new Promise(r => { const s = http.createServer(); s.listen(0, '127.0.0.1', () => { const p = s.address().port; s.close(() => r(p)); }); });

const UI = { labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model']], steps: { fast: [4, 12, 8, ''] },
  engines: { voice: 'Test Voice', music: 'Test Music' }, defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast', preloadProfile: 'fast' };
const STATUS = { engine: 'code', ready: true, profile: null, image: 'off', llm: true, code: true, ws: true, chat_model: 'Test Chat', code_model: 'Test Chat',
  same_model: true, busy: 0, switching: null, pending: 0, tasks: 0, saved: 0, cost: { today_c: 1, idle_c: 1, w: 80 }, answering: 0, clip: null, parked: false, running: [],
  installed: { music: true, quality: true, edit: true, upscale: true, real: true, video: true, voice: true, fast: true, code: true, clip: true } };
const PROJ = { name: 'demo', path: 'C:\\Northstar\\Code\\demo', git: false, modified: 1765000000000 };
// The fake gateway: the page's files from this repo, and the few /gw answers Code needs.
const gateway = gatePort => http.createServer((req, res) => {
  const p = new URL(req.url, 'http://x').pathname;
  const json = o => { res.writeHead(200, { 'content-type': 'application/json' }); res.end(JSON.stringify(o)); };
  const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;
  if (file) {
    const f = path.join(WEB, file);
    if (!fs.existsSync(f)) { res.writeHead(404); return res.end(); }
    res.writeHead(200, { 'content-type': file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.html') ? 'text/html' : 'application/json', 'X-Frame-Options': 'SAMEORIGIN' });
    return res.end(fs.readFileSync(f));
  }
  if (p === '/gw/ui.js') { res.writeHead(200, { 'content-type': 'text/javascript' }); return res.end('window.NORTHSTAR_UI = ' + JSON.stringify(UI) + ';'); }
  if (p === '/gw/status') return json(STATUS);
  if (p === '/gw/gallery') return json({ items: [], count: 0 });
  if (p === '/gw/chats') return json({ chats: [] });
  if (p === '/gw/memory') return json({ enabled: true, items: [] });
  // What the real gateway answers (gw\routes.ps1): the tailnet port, and the gate's own port for this PC. No publicHost: no Tailscale.
  if (p === '/gw/code/projects') return json({ root: 'C:\\Northstar\\Code', port: 8443, localPort: gatePort, publicHost: '', projects: [PROJ] });
  if (p === '/gw/code/chats') return json({ chats: [{ id: 'ses_demo1', title: 'Demo chat', updated: 1765000000000 }] });
  if (p === '/gw/code/models') return json({ models: [], current: null });
  if (p === '/gw/code/tree') return json({ files: [] });
  if (p === '/gw/code/all') return json({ projects: [PROJ], bytes: 0, free: 1e11 });
  if (p === '/gw/code/profile') return json({ text: '' });
  if (p === '/gw/code/settings') return json({ websearch: false, webfetch: false, bash: 'ask', explain: true, fence: true, admin: false, habits: true, aboutpc: true, sandbox: false, folders: [], github: false, github_token: false, workspace: true, mcp: [], catalog: [] });
  if (p.startsWith('/gw/') || p.startsWith('/llm/') || p.startsWith('/sdcpp/')) return req.method === 'GET' ? json({}) : json({ ok: true });
  res.writeHead(404); res.end();
});
// Another app on this PC (a dev server, say): it tries to use the workspace with the cookie the browser holds for 127.0.0.1.
const other = gatePort => http.createServer((req, res) => {
  res.writeHead(200, { 'content-type': 'text/html' });
  res.end(`<!doctype html><title>other app</title><iframe id="f" src="http://127.0.0.1:${gatePort}/server/x/session/ses_demo1"></iframe>
<form id="fm" method="POST" action="http://127.0.0.1:${gatePort}/api/session/ses_demo1/prompt" target="sink" enctype="text/plain"><input name='{"a":"' value='b"}'></form><iframe name="sink"></iframe>
<script>window.tries = (async () => { const out = {};
  try { out.fetch = (await fetch('http://127.0.0.1:${gatePort}/api/session/ses_demo1/prompt', { method: 'POST', credentials: 'include', mode: 'no-cors', body: '{}' })).type; } catch (e) { out.fetch = 'error'; }
  try { out.ws = await new Promise(r => { const w = new WebSocket('ws://127.0.0.1:${gatePort}/api/event'); w.onopen = () => r('open'); w.onerror = () => r('refused'); setTimeout(() => r('timeout'), 4000); }); } catch (e) { out.ws = 'error'; }
  document.getElementById('fm').submit(); await new Promise(r => setTimeout(r, 1200));
  return out; })();</script>`);
});

(async () => {
  let fails = 0, runs = 0;
  const check = (ok, msg) => { runs++; if (!ok) fails++; console.log(`${ok ? 'ok  ' : 'FAIL'} ${msg}`); };
  const upPort = await listen(upstream), gatePort = await freePort();
  const gw = gateway(gatePort), gwPort = await listen(gw), oth = other(gatePort), othPort = await listen(oth);
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'ns-code-local-')); fs.mkdirSync(path.join(root, 'secrets'));
  for (const [f, v] of [['opencode-username.txt', USER], ['opencode-password.txt', PASS], ['opencode-server-key.txt', KEY]]) fs.writeFileSync(path.join(root, 'secrets', f), v);
  const gate = spawn(BUN, [GATE], { env: { ...process.env, BUN_BE_BUN: '1', NORTHSTAR_ROOT: root, NORTHSTAR_GATE_PORT: String(gatePort), NORTHSTAR_GATEWAY_PORT: String(gwPort), NORTHSTAR_GATE_UPSTREAM: `http://127.0.0.1:${upPort}` }, stdio: ['ignore', 'pipe', 'pipe'] });
  let gateErr = ''; gate.stderr.on('data', d => { gateErr += d; });
  const PAGE = `http://127.0.0.1:${gwPort}`, WS = `http://127.0.0.1:${gatePort}/`;
  let browser;
  try {
    for (let i = 0; i < 80; i++) { try { await new Promise((ok, bad) => http.get({ host: '127.0.0.1', port: gatePort, path: '/__northstar/check' }, r => { r.resume(); ok(); }).on('error', bad)); break; } catch { await new Promise(r => setTimeout(r, 100)); } }
    try { browser = await chromium.launch({ channel: 'msedge' }); } catch { browser = await chromium.launch(); }
    const ctx = await browser.newContext({ viewport: { width: 1366, height: 860 }, colorScheme: 'dark' });
    const page = await require('./arrive')(ctx.newPage()); const errs = [];
    page.on('pageerror', e => errs.push(String(e.stack || e).slice(0, 300)));
    await page.goto(PAGE + '/#code', { waitUntil: 'domcontentloaded' });
    await page.waitForSelector('#projGrid a.proj', { timeout: 10000 });
    const note = await page.evaluate(() => { const n = document.querySelector('#codeNote'); return n && !n.hidden ? n.textContent : ''; });
    check(!/tailnet/i.test(note), `the Projects page has no "tailnet only" note at http://127.0.0.1 (${note || 'no note'})`);
    await page.locator('#projGrid a.proj', { hasText: 'demo' }).first().click();
    await page.waitForSelector('#wsAuth', { state: 'visible', timeout: 10000 });
    check(true, 'a project click opens the workspace and asks for the Code sign-in');
    await page.fill('#wsUser', USER); await page.fill('#wsPass', PASS);
    await page.click('#wsSignIn');
    const loaded = await page.waitForFunction(() => { const b = document.querySelector('#wsLoadBar'); return document.querySelector('#wsLoad').hidden && b && +b.getAttribute('aria-valuenow') === 100; }, null, { timeout: 20000 }).then(() => true, () => false);
    const err = await page.evaluate(() => { const e = document.querySelector('#wsAuthErr'); return e && !e.hidden ? e.textContent : ''; });
    check(loaded && !err, `sign-in works and the loading screen reaches 100 % (frame.js talks to the page)${err ? ': ' + err : ''}`);
    const src = await page.evaluate(() => (document.querySelector('.ws-stage iframe') || {}).src || '');
    check(src.startsWith(WS + 'server/') && /\/session\/ses_demo1$/.test(src), `the frame is the gate at this PC (${src})`);
    const box = await page.frameLocator('.ws-stage iframe').locator('[contenteditable="true"]').count().catch(() => 0);
    check(box === 1, 'OpenCode\'s message box is in the frame');
    await page.click('#wsTabs [data-tab="set"]');
    check(await page.isVisible('#setLook'), 'Code > Settings opens at this PC');
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, 'code-local.png') });
    await page.click('#wsTabs [data-tab="ws"]');
    await page.reload({ waitUntil: 'domcontentloaded' });
    await page.waitForTimeout(400);
    await page.locator('#projGrid a.proj', { hasText: 'demo' }).first().click().catch(() => {});
    const again = await page.waitForFunction(() => { const f = document.querySelector('.ws-stage iframe'); return f && /\/session\//.test(f.src) && document.querySelector('#wsAuth').hidden; }, null, { timeout: 10000 }).then(() => true, () => false);
    check(again, 'after a reload it is still signed in (the cookie was kept over plain http)');
    check(!errs.length, `no script errors${errs.length ? ': ' + errs.join(' | ') : ''}`);

    // Another app on this PC, same browser (so it holds the same 127.0.0.1 cookie).
    hits = [];
    const op = await require('./arrive')(ctx.newPage());
    await op.goto(`http://127.0.0.1:${othPort}/`, { waitUntil: 'load' });
    const tries = await op.evaluate(() => window.tries);
    await op.waitForTimeout(500);
    check(!hits.length, `another app's fetch, form and WebSocket reach nothing (${JSON.stringify(tries)}; reached: ${hits.join(', ') || 'none'})`);
    check(tries.ws !== 'open', `another app can't open the workspace's live connection (${tries.ws})`);
    const shown = await op.frames().find(f => f.url().startsWith(WS + 'server/'))?.evaluate(() => !!document.querySelector('[contenteditable]')).catch(() => false);
    check(!shown, 'another app can\'t show the workspace in a frame of its own');
    await ctx.close();
  } catch (e) { check(false, 'test crashed: ' + (e && e.stack || e)); }
  if (browser) await browser.close();
  gate.kill(); upstream.close(); gw.close(); oth.close();
  if (gateErr.trim()) console.log('gate stderr: ' + gateErr.trim().slice(0, 400));
  try { fs.rmSync(root, { recursive: true, force: true }); } catch {}
  console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`);
  process.exit(fails ? 1 : 0);
})();
