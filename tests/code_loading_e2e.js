// Code workspace loading screen + the sign-in gate's compression. No desktop, no GPU: a fake OpenCode (this file) sits
// behind the REAL gate (desktop\tools\code-gate.js, run on Bun with throwaway test credentials), and the Northstar page
// comes from this repo with a fake gateway. Desktop and phone.
//   node tests\code_loading_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules; Bun: npm i bun there, or set BUN)
//   SHOTS=1 -> tests\shots\code-loading-*.png
// Checks: the gate passes OpenCode's compressed files through (br stays br, and smaller), unpacks only the page to add
// its lines, and tells frame.js each preloaded file's size; the page shows the loading screen with a bar that only moves
// forward, counts real megabytes, says when OpenCode starts, reaches 100 % and leaves once the message box is there;
// the starfield draws, and Code > Settings > Look > Loading animation off keeps only the bar; a page that never shows a
// message box still lets go of the screen; no script errors.
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), os = require('os'), path = require('path'), http = require('http'), zlib = require('zlib'), crypto = require('crypto');
const { spawn } = require('child_process');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const GATE = path.join(__dirname, '..', 'desktop', 'tools', 'code-gate.js');
const SHOTS = process.env.SHOTS ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const ORIGIN = 'https://northstar.test', WS = ORIGIN + ':8443';
const BUN = process.env.BUN || [process.env.NODE_PATH && path.join(process.env.NODE_PATH, 'bun', 'bin', 'bun.exe'), process.env.NODE_PATH && path.join(process.env.NODE_PATH, 'bun', 'bin', 'bun'), process.versions.bun && process.execPath, process.env.NORTHSTAR_GATE_EXE].find(f => f && fs.existsSync(f));   // the last two: on a computer that runs Northstar (tests\find_node.ps1)
if (!BUN) { console.log('skipped: Bun not found (cd %TEMP%\\northstar-e2e && npm i bun, or set BUN)'); process.exit(3); }

// ---- fake OpenCode: a page that preloads two big files, then fetches its chat view and shows a message box ----
const KEY = crypto.randomBytes(16).toString('hex'), USER = 'tester', PASS = crypto.randomBytes(12).toString('hex');
const filler = n => { let s = ''; for (let i = 0; s.length < n; i++) s += `export const v${i} = ${JSON.stringify('value ' + (i * 7919 % 100003))}; // filler line ${i}\n`; return s; };
let STUCK = false;   // true: the fake app never shows a message box
const FILES = {
  '/_assets/vendor-a1.js': { type: 'text/javascript', body: filler(900000), delay: 900 },
  '/_assets/app-b2.js': { type: 'text/javascript', body: `import './vendor-a1.js';
addEventListener('load', () => setTimeout(async () => {
  await import('/_assets/chat-c3.js');
  if (!window.__stuck) { const m = document.createElement('main'); m.innerHTML = '<div contenteditable="true" style="min-height:40px;border:1px solid #444">message box</div>'; document.body.append(m); }
}, 700));\n` + filler(250000), delay: 500 },
  '/_assets/chat-c3.js': { type: 'text/javascript', body: filler(60000), delay: 300 },
  '/_assets/app-d4.css': { type: 'text/css', body: 'body{background:#0b0b0f;color:#ddd;font:14px system-ui}\n' + '.x{color:red}\n'.repeat(20000), delay: 200 },
};
for (const f of Object.values(FILES)) { f.raw = Buffer.from(f.body); f.br = zlib.brotliCompressSync(f.raw); f.gzip = zlib.gzipSync(f.raw); }
const html = () => `<!doctype html><html><head><meta charset="utf-8"><title>OpenCode</title>
<link rel="modulepreload" href="/_assets/vendor-a1.js"><link rel="stylesheet" href="/_assets/app-d4.css">
<script type="module" src="/_assets/app-b2.js"></script>${STUCK ? '<script>window.__stuck=1</script>' : ''}</head><body><div id="root"></div></body></html>`;
const upstream = http.createServer((req, res) => {
  if (req.headers.authorization !== 'Basic ' + Buffer.from('opencode:' + KEY).toString('base64')) { res.writeHead(401); return res.end(); }
  const p = new URL(req.url, 'http://x').pathname, f = FILES[p], acc = req.headers['accept-encoding'] || '';
  const enc = /\bbr\b/.test(acc) ? 'br' : /\bgzip\b/.test(acc) ? 'gzip' : null;
  if (!f) { const b = Buffer.from(html()), z = enc === 'br' ? zlib.brotliCompressSync(b) : enc === 'gzip' ? zlib.gzipSync(b) : b;
    res.writeHead(200, { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-cache', ...(enc ? { 'content-encoding': enc } : {}) }); return res.end(z); }
  const body = enc ? f[enc] : f.raw;
  setTimeout(() => { res.writeHead(200, { 'content-type': f.type, 'cache-control': 'no-store', 'content-length': body.length, ...(enc ? { 'content-encoding': enc } : {}) }); res.end(body); }, f.delay);
});
const listen = s => new Promise(r => s.listen(0, '127.0.0.1', () => r(s.address().port)));
const freePort = () => new Promise(r => { const s = http.createServer(); s.listen(0, '127.0.0.1', () => { const p = s.address().port; s.close(() => r(p)); }); });

// Plain HTTP request to the gate (Node does not unpack anything, so sizes are what went over the wire).
const hreq = (port, p, { method = 'GET', headers = {}, body } = {}) => new Promise((ok, bad) => {
  const r = http.request({ host: '127.0.0.1', port, path: p, method, headers }, res => { const c = []; res.on('data', d => c.push(d)); res.on('end', () => ok({ status: res.statusCode, headers: res.headers, body: Buffer.concat(c) })); });
  r.on('error', bad); if (body) r.write(body); r.end();
});

// ---- fake Northstar gateway; the workspace address (:8443) goes to the real gate ----
const UI = { labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model']], steps: { fast: [4, 12, 8, ''] },
  engines: { voice: 'Test Voice', music: 'Test Music' }, defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast', preloadProfile: 'fast' };
const STATUS = { engine: 'code', ready: true, profile: null, image: 'off', llm: true, code: true, ws: true, chat_model: 'Test Chat', code_model: 'Test Chat',
  same_model: true, busy: 0, switching: null, pending: 0, tasks: 0, saved: 0, cost: { today_c: 1, idle_c: 1, w: 80 }, answering: 0, clip: null, parked: false, running: [],
  installed: { music: true, quality: true, edit: true, upscale: true, real: true, video: true, voice: true, fast: true, code: true, clip: true } };
const PROJ = { name: 'demo', path: 'C:\\Northstar\\Code\\demo', git: false, modified: 1765000000000 };
function routes(gatePort) {
  return async route => {
    const rq = route.request(), u = new URL(rq.url()), p = u.pathname;
    if (u.origin === WS) {
      const h = { ...(await rq.allHeaders()), host: u.host }; h['accept-encoding'] = 'identity';   // the browser side of a route can't take packed bytes; part 1 checks packing
      try {
        const r = await hreq(gatePort, u.pathname + u.search, { method: rq.method(), headers: h, body: rq.postDataBuffer() || undefined });
        const out = {}; for (const [k, v] of Object.entries(r.headers)) if (!['content-length', 'transfer-encoding', 'connection', 'keep-alive'].includes(k)) out[k] = Array.isArray(v) ? v.join('\n') : v;
        return route.fulfill({ status: r.status, headers: out, body: r.body });
      } catch { return route.abort(); }
    }
    const json = (o, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(o) });
    const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;   // any page file, like the gateway
    if (file) { const f = path.join(WEB, file); return fs.existsSync(f) ? route.fulfill({ status: 200, body: fs.readFileSync(f), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.html') ? 'text/html' : 'application/json' }) : route.fulfill({ status: 404, body: '' }); }
    if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify(UI) + ';' });
    if (p === '/gw/status') return json(STATUS);
    if (p === '/gw/gallery') return json({ items: [], count: 0 });
    if (p === '/gw/chats') return json({ chats: [] });
    if (p === '/gw/memory') return json({ enabled: true, items: [] });
    if (p === '/gw/code/projects') return json({ root: 'C:\\Northstar\\Code', port: 8443, projects: [PROJ], publicHost: 'northstar.test' });
    if (p === '/gw/code/chats') return json({ chats: [{ id: 'ses_demo1', title: 'Demo chat', updated: 1765000000000 }] });
    if (p === '/gw/code/models') return json({ models: [], current: null });
    if (p === '/gw/code/tree') return json({ files: [] });
    if (p === '/gw/code/all') return json({ projects: [PROJ], bytes: 0, free: 1e11 });
    if (p === '/gw/code/profile') return json({ text: '' });
    if (p === '/gw/code/settings') return json({ websearch: false, webfetch: false, bash: 'ask', explain: true, fence: true, admin: false, habits: true, aboutpc: true, sandbox: false, folders: [], github: false, github_token: false, workspace: true, mcp: [], catalog: [] });
    if (p.startsWith('/gw/') || p.startsWith('/llm/') || p.startsWith('/sdcpp/')) return rq.method() === 'GET' ? json({}) : json({ ok: true });
    return route.fulfill({ status: 404, body: '' });
  };
}

// In the page: watch the loading screen until it leaves (or 30 s), noting every bar value, text and whether stars draw.
const watch = () => new Promise(done => {
  const box = document.querySelector('#wsLoad'), bar = document.querySelector('#wsLoadBar'), cv = document.querySelector('#wsLoadSky');
  const seen = { shown: false, vals: [], texts: new Set(), title: '', stars: false, still: false, t0: performance.now(), shownAt: 0, goneAt: 0 };
  const tick = () => {
    const on = !box.hidden && !box.classList.contains('out');
    if (on) {
      if (!seen.shown) { seen.shown = true; seen.shownAt = performance.now(); seen.title = document.querySelector('#wsLoadTitle').textContent; }
      seen.vals.push(+bar.getAttribute('aria-valuenow')); seen.texts.add(document.querySelector('#wsLoadText').textContent);
      seen.still = seen.still || box.classList.contains('still');
      if (!cv.hidden && cv.width && !seen.stars) { const d = cv.getContext('2d').getImageData(0, 0, cv.width, cv.height).data; for (let i = 3; i < d.length; i += 16) if (d[i]) { seen.stars = true; break; } }
    } else if (seen.shown) { seen.goneAt = performance.now(); seen.last = +bar.getAttribute('aria-valuenow'); seen.texts = [...seen.texts]; return done(seen); }
    if (performance.now() - seen.t0 > 30000) { seen.texts = [...seen.texts]; return done(seen); }
    setTimeout(tick, 40);
  };
  tick();
});

(async () => {
  let fails = 0, runs = 0;
  const check = (ok, msg) => { runs++; if (!ok) fails++; console.log(`${ok ? 'ok  ' : 'FAIL'} ${msg}`); };
  const upPort = await listen(upstream), gatePort = await freePort();
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'ns-gate-test-')); fs.mkdirSync(path.join(root, 'secrets'));
  for (const [f, v] of [['opencode-username.txt', USER], ['opencode-password.txt', PASS], ['opencode-server-key.txt', KEY]]) fs.writeFileSync(path.join(root, 'secrets', f), v);
  fs.mkdirSync(path.join(root, 'config')); fs.writeFileSync(path.join(root, 'config', 'northstar.json'), JSON.stringify({ publicHost: 'northstar.test', allowedTailnetUsers: ['*'] }));   // who may come in has a test of its own
  const gate = spawn(BUN, [GATE], { env: { ...process.env, BUN_BE_BUN: '1', NORTHSTAR_ROOT: root, NORTHSTAR_GATE_PORT: String(gatePort), NORTHSTAR_GATE_UPSTREAM: `http://127.0.0.1:${upPort}` }, stdio: ['ignore', 'pipe', 'pipe'] });
  let gateErr = ''; gate.stderr.on('data', d => { gateErr += d; });
  let browser;
  try {
    for (let i = 0; i < 50; i++) { try { await hreq(gatePort, '/__northstar/check'); break; } catch { await new Promise(r => setTimeout(r, 100)); } }
    // ---- part 1: the gate itself ----
    const si = await hreq(gatePort, '/__northstar/signin', { method: 'POST', headers: { origin: ORIGIN, host: 'northstar.test:8443', 'content-type': 'application/json' }, body: JSON.stringify({ username: USER, password: PASS }) });
    const cookie = String(si.headers['set-cookie'] || '').split(';')[0];
    check(si.status === 204 && /^northstar_code=/.test(cookie), `gate: test sign-in works (${si.status})`);
    const V = FILES['/_assets/vendor-a1.js'];
    const br = await hreq(gatePort, '/_assets/vendor-a1.js', { headers: { cookie, 'accept-encoding': 'gzip, deflate, br' } });
    check(br.headers['content-encoding'] === 'br' && br.body.length === V.br.length, `gate: a file asked for packed arrives packed (br, ${br.body.length} bytes; raw ${V.raw.length})`);
    check(zlib.brotliDecompressSync(br.body).equals(V.raw), 'gate: the packed file unpacks to the original');
    const gz = await hreq(gatePort, '/_assets/vendor-a1.js', { headers: { cookie, 'accept-encoding': 'gzip' } });
    check(gz.headers['content-encoding'] === 'gzip' && gz.body.length === V.gzip.length, `gate: gzip-only browsers get gzip (${gz.headers['content-encoding']})`);
    const zs = await hreq(gatePort, '/_assets/vendor-a1.js', { headers: { cookie, 'accept-encoding': 'zstd' } });
    check(!zs.headers['content-encoding'] && zs.body.length === V.raw.length, 'gate: an encoding the gate cannot unpack is not passed on (plain file)');
    const pg = await hreq(gatePort, '/server/x/session/ses_demo1', { headers: { cookie, 'accept-encoding': 'gzip, deflate, br' } });
    const txt = pg.body.toString(), m = /data-sizes='([^']*)'/.exec(txt);
    let sizes = {}; try { sizes = JSON.parse((m && m[1] || '{}').replace(/&#39;/g, "'").replace(/&amp;/g, '&')); } catch {}
    check(!pg.headers['content-encoding'] && txt.includes('/__northstar/frame.js') && txt.includes('northstar-gate'), 'gate: the page is unpacked and carries its lines');
    check(sizes['/_assets/vendor-a1.js'] === V.br.length && sizes['/_assets/app-d4.css'] === FILES['/_assets/app-d4.css'].br.length && sizes['/_assets/app-b2.js'] === FILES['/_assets/app-b2.js'].br.length && !sizes['/_assets/chat-c3.js'],
      `gate: frame.js gets each preloaded file's packed size (${Object.keys(sizes).length} files)`);
    const locked = await hreq(gatePort, '/_assets/vendor-a1.js', { headers: { 'accept-encoding': 'br' } });
    check(locked.status === 401 && !locked.body.includes(V.raw.subarray(0, 40)), 'gate: signed out still gets nothing');

    // ---- part 2: the page ----
    try { browser = await chromium.launch({ channel: 'msedge' }); } catch { browser = await chromium.launch(); }
    for (const [sz, dev] of Object.entries({ desktop: { viewport: { width: 1366, height: 860 } }, phone: { ...devices['iPhone 13'] } })) {
      const ctx = await browser.newContext({ ...dev, colorScheme: 'dark', ignoreHTTPSErrors: true });
      await ctx.route('**/*', routes(gatePort));
      const page = await require('./arrive')(ctx.newPage()); const errs = [];
      if (process.env.DBG) { page.on('console', m => console.log('console[' + m.type() + ']', m.text().slice(0, 300))); await ctx.addInitScript(() => addEventListener('error', e => console.log('ERR ' + location.href + ' ' + (e.error && e.error.stack || e.message)))); }
      page.on('pageerror', e => errs.push(String(e.stack || e).slice(0, 300)));
      await page.goto(ORIGIN + '/#code', { waitUntil: 'domcontentloaded' });
      await page.waitForSelector('#projGrid a.proj', { timeout: 10000 });
      await page.locator('#projGrid a.proj', { hasText: 'demo' }).first().click();
      await page.waitForSelector('#wsAuth', { state: 'visible', timeout: 10000 });
      await page.fill('#wsUser', USER); await page.fill('#wsPass', PASS);
      const watching = page.evaluate(watch);
      await page.click('#wsSignIn');
      if (SHOTS) { await page.waitForTimeout(900); await page.screenshot({ path: path.join(SHOTS, `code-loading-${sz}.png`) }); }
      const s = await watching;
      const fwd = s.vals.every((v, i) => !i || v >= s.vals[i - 1]);
      check(s.shown && s.title === 'Opening demo', `${sz}: the loading screen shows ("${s.title}")`);
      check(fwd && s.vals.length > 5, `${sz}: the bar only moves forward (${s.vals[0]} -> ${s.vals[s.vals.length - 1]}, ${new Set(s.vals).size} steps)`);
      check(s.texts.some(t => /Downloading the workspace \S [\d.]+ of [\d.]+ MB/.test(t)) && s.texts.some(t => /Starting OpenCode/.test(t)), `${sz}: it says what it is doing (${s.texts.join(' | ')})`);
      check(s.vals.some(v => v > 6 && v < 88), `${sz}: the bar moves while files download`);
      check(s.goneAt && s.last === 100, `${sz}: it reaches 100 % and leaves (${Math.round(s.goneAt - s.shownAt)} ms)`);
      check(s.stars && !s.still, `${sz}: the starfield draws`);
      const box = await page.frameLocator('.ws-stage iframe').locator('[contenteditable="true"]').count();
      check(box === 1, `${sz}: OpenCode's message box is there behind it`);
      // Animation off: only the bar (and still complete).
      await page.click('#wsTabs [data-tab="set"]'); await page.click('#setLook summary');
      await page.click('label:has(#setLoadAnim)');
      const off = await page.evaluate(() => JSON.parse(localStorage.getItem('northstar.code.loadAnim')) === false);
      await page.click('#wsTabs [data-tab="ws"]');
      const w2 = page.evaluate(watch); await page.click('#wsReload'); const s2 = await w2;
      check(off && s2.shown && s2.still && !s2.stars && s2.last === 100, `${sz}: Loading animation off keeps only the bar (still=${s2.still}, stars=${s2.stars}, end ${s2.last})`);
      // A page that never shows a message box still lets go.
      STUCK = true; const w3 = page.evaluate(watch); await page.click('#wsReload'); const s3 = await w3; STUCK = false;
      check(s3.goneAt && s3.goneAt - s3.shownAt < 16000, `${sz}: no message box: the screen still leaves (${Math.round((s3.goneAt || 0) - s3.shownAt)} ms)`);
      check(!errs.length, `${sz}: no script errors${errs.length ? ': ' + errs.join(' | ') : ''}`);
      await ctx.close();
    }
  } catch (e) { check(false, 'test crashed: ' + (e && e.stack || e)); }
  if (browser) await browser.close();
  gate.kill(); upstream.close();
  if (gateErr.trim()) console.log('gate stderr: ' + gateErr.trim().slice(0, 400));
  try { fs.rmSync(root, { recursive: true, force: true }); } catch {}
  console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`);
  process.exit(fails ? 1 : 0);
})();
