// Opening the page over a slow connection (a phone on the tailnet): never the plain colors, never an empty page.
// No desktop, no GPU: a local server with delays sends the page the way the gateway does (Send-Page in gw\http.ps1 puts
// the settings and the color inside it; tests\audit_guards_test.ps1 checks that part), desktop and phone size.
//   node tests\page_start_e2e.js [--shots]   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)
// Checks, on every frame from the first one: your color is on, and the star loading screen stands in for the page until the
// status, the gallery (Studio), the chats (Chat) or the projects (Code) are in; a gateway that answers 503, or never answers
// a list, doesn't keep the loading screen up; no script errors.
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path'), http = require('http');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const SHOTS = process.argv.includes('--shots') ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const ACCENT = '#22c55e', RGB = 'rgb(34, 197, 94)';
const UI = { labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model']], steps: { fast: [4, 12, 8, ''] }, engines: {}, startView: 'studio',
  defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast', preloadProfile: 'fast', brand: { appName: 'Northstar', shortName: 'Northstar', slug: 'northstar', accent: ACCENT } };
const STATUS = { engine: 'image', ready: true, profile: null, image: 'fast', llm: false, code: false, ws: true, chat_model: 'Test Chat', code_model: 'Test Chat', same_model: true, busy: 0, switching: null, pending: 0, tasks: 0,
  saved: 3, cost: { today_c: 1, idle_c: 1, w: 80 }, answering: 0, clip: null, parked: true, running: [], installed: { edit: true, upscale: true, video: true, voice: true, music: true, fast: true, code: true, clip: true } };
const ITEMS = [3, 2, 1].map(i => ({ id: `job${i}-0`, job: `job${i}`, kind: 'image', mode: 'generate', file: `x${i}.png`, thumb: `t${i}.jpg`, prompt: `picture ${i}`, width: 512, height: 512, created: 1765000000000 + i }));
let mode = 'slow';   // slow | down (503) | stuck (the gallery never answers)
const server = http.createServer((q, r) => {
  const p = q.url.split('?')[0];
  const send = (ms, code, type, body) => setTimeout(() => { r.writeHead(code, { 'Content-Type': type, 'Cache-Control': 'no-store' }); r.end(body); }, ms);
  const json = (o, ms = 300, code = 200) => send(ms, code, 'application/json', JSON.stringify(o));
  if (p === '/') { let h = fs.readFileSync(path.join(WEB, 'index.html'), 'utf8');   // as Send-Page does
    h = h.replace('<script src="/gw/ui.js"></script>', () => `<script>window.NORTHSTAR_UI = ${JSON.stringify(UI)};</script>`).replace('<html lang="en">', `<html lang="en" data-accent style="--accent:${ACCENT}">`);
    return send(100, 200, 'text/html', h); }
  const f = path.join(WEB, p.slice(1));
  if (/^\/[\w-]+\.(js|css|webmanifest)$/.test(p) && fs.existsSync(f)) return send(p.endsWith('.css') ? 60 : 120, 200, p.endsWith('.js') ? 'text/javascript' : p.endsWith('.css') ? 'text/css' : 'application/json', fs.readFileSync(f));
  if (p === '/gw/ui.js') return send(400, 200, 'text/javascript', 'window.NORTHSTAR_UI = ' + JSON.stringify(UI) + ';');
  if (!p.startsWith('/gw/') && !p.startsWith('/llm/')) return send(50, 404, 'text/plain', '');
  if (mode === 'down') return json({ error: 'The gateway is not running.' }, 50, 503);
  if (p === '/gw/status') return json(STATUS);
  if (p === '/gw/gallery') return mode === 'stuck' ? null : json({ items: ITEMS, count: 3 });
  if (p === '/gw/chats') return json({ chats: [{ id: 'c_1', title: 'My own chat', updated: Date.now(), created: Date.now(), count: 2 }] });
  if (p === '/gw/code/projects') return json({ root: 'C:\\Northstar\\Code', port: 8443, projects: [{ name: 'my-project', path: 'C:\\Northstar\\Code\\my-project', modified: 1765000000000 }], publicHost: '' });
  return json({});
});
// In the page, from before its first paint: what each frame shows.
const WATCH = () => { window.__f = []; const t0 = performance.now();
  const look = () => { const b = document.body; if (b && document.querySelector('.shell')) { const s = document.getElementById('splash'), up = !!s && getComputedStyle(s).display !== 'none' && getComputedStyle(s).visibility === 'visible' && getComputedStyle(document.querySelector('.shell')).visibility === 'hidden';
      window.__f.push({ t: Math.round(performance.now() - t0), up, color: getComputedStyle(document.documentElement).getPropertyValue('--rose').trim(), mark: getComputedStyle(document.querySelector('.splash svg') || b).fill,
        data: { studio: +(document.querySelector('#navCount') || {}).textContent > 0, chat: /My own chat/.test(b.textContent), code: /my-project/.test((document.querySelector('#projGrid') || {}).textContent || '') } }); }
    requestAnimationFrame(look); }; requestAnimationFrame(look); };

(async () => {
  let fails = 0, runs = 0, browser;
  const check = (ok, msg) => { runs++; if (!ok) fails++; console.log(`${ok ? 'ok  ' : 'FAIL'} ${msg}`); };
  await new Promise(r => server.listen(0, '127.0.0.1', r));
  const URL_ = `http://127.0.0.1:${server.address().port}/`;
  try {
    try { browser = await chromium.launch({ channel: 'msedge' }); } catch { browser = await chromium.launch(); }
    for (const [sz, dev] of Object.entries({ desktop: { viewport: { width: 1366, height: 860 } }, phone: { ...devices['iPhone 13'] } })) {
      const visit = async (m, view, tag, shotAt = []) => {
        mode = m;
        const ctx = await browser.newContext({ ...dev, colorScheme: 'dark' }); await ctx.addInitScript(WATCH);
        const page = await ctx.newPage(); const errs = []; page.on('pageerror', e => errs.push(String(e.stack || e).slice(0, 300)));
        const t0 = Date.now(); await page.goto(URL_ + (view === 'studio' ? '' : '#' + view), { waitUntil: 'commit' });
        if (SHOTS) for (const ms of shotAt) { await page.waitForTimeout(Math.max(0, t0 + ms - Date.now())); await page.screenshot({ path: path.join(SHOTS, `start-${sz}-${tag}-${ms}.png`) }); }
        await page.waitForFunction(() => { const s = document.getElementById('splash'); return window.__f && window.__f.length > 3 && (!s || s.classList.contains('done')) && performance.now() > 1000; }, null, { timeout: 14000 }).catch(() => {});
        await page.waitForTimeout(300);
        const f = await page.evaluate(() => window.__f), told = await page.evaluate(() => { const e = performance.getEntriesByType('resource').find(x => x.name.endsWith('/gw/status')); return e ? Math.round(e.responseEnd) : 0; }); await ctx.close();
        return { f, errs, told, gone: (f.find(x => !x.up) || {}).t };
      };
      for (const view of ['studio', 'chat', 'code']) {
        const { f, errs, gone, told } = await visit('slow', view, view, view === 'studio' ? [400, 1100, 3000] : []);
        const plain = f.filter(x => x.color.toLowerCase() !== ACCENT), empty = f.filter(x => !x.up && !x.data[view]);
        check(f.length > 10 && !plain.length, `${sz} ${view}: your color from the first frame (${plain.length} of ${f.length} frames in other colors)`);
        check(f[0].up && f[0].mark === RGB && !empty.length && gone, `${sz} ${view}: the star stands in for the page until your own things are in, at ${gone} ms (status ${told} ms, list ${(f.find(x => x.data[view]) || {}).t} ms; ${empty.length} empty frames)`);
        check(!errs.length, `${sz} ${view}: no script errors${errs.length ? ' (' + errs[0] + ')' : ''}`);
      }
      const down = await visit('down', 'studio', 'down');
      check(down.told && down.gone - down.told < 1500, `${sz}: gateway answers 503: the page shows at once instead of loading on (${down.gone - down.told} ms after the answer)`);
      const stuck = await visit('stuck', 'studio', 'stuck');
      check(stuck.gone > stuck.told && stuck.gone < 10500, `${sz}: a gallery that never answers: the page shows after 8 s at most (${stuck.gone} ms)`);
    }
  } catch (e) { fails++; console.error(e); }
  finally { if (browser) await browser.close(); server.close(); server.closeAllConnections && server.closeAllConnections(); }
  console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`); process.exit(fails ? 1 : 0);
})();
