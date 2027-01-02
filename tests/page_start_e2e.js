// Opening the page over a slow connection (a phone on the tailnet): never the plain colors, never an empty page.
// No desktop, no GPU: a local server with delays sends the page the way the gateway does (Send-Page in gw\http.ps1 puts
// the settings and the color inside it; tests\audit_guards_test.ps1 checks that part), desktop and phone size.
//   node tests\page_start_e2e.js [--shots]   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)
// Checks, on every frame from the first one: your color is on, and only the space shows (space.js: the stars, the star ahead,
// one line) until the status, the gallery (Studio), the chats (Chat) or the projects (Code) are in: nothing of the page, not
// one element. It is there before any stylesheet is, and the page never shows without its styles, also when one stylesheet
// doesn't arrive at first. Then the star comes near, flashes once at 125% and goes, and nothing on the page is suddenly there:
// every part starts out of sight. With reduced motion nothing flies or flashes. A busy computer and a
// browser that says the same time twice change none of that. After a
// press, or with a gateway that answers 503: no flash, at once. A list that never answers doesn't keep the loading screen up. A page that isn't complete never
// shows: it says so and Try again gets it. The line names what is waited for and how much is in, never more than has really
// arrived; when nothing comes for 3 seconds it says so and the stars stand still, until something does. Without space.js the page still opens. No script errors.
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path'), http = require('http');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const SHOTS = process.argv.includes('--shots') ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const ACCENT = '#22c55e', RGB = 'rgb(34, 197, 94)';
const UI = { labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model']], steps: { fast: [4, 12, 8, ''] }, engines: {}, startView: 'studio',
  defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast', preloadProfile: 'fast', brand: { appName: 'Northstar', shortName: 'Northstar', slug: 'northstar', accent: ACCENT } };
const STATUS = { engine: 'image', ready: true, profile: null, image: 'ready', llm: false, code: false, ws: true, chat_model: 'Test Chat', code_model: 'Test Chat', same_model: true, busy: 0, switching: null, pending: 0, tasks: 0,
  saved: 3, cost: { today_c: 1, idle_c: 1, w: 80 }, answering: 0, clip: null, parked: true, running: [], installed: { edit: true, upscale: true, video: true, voice: true, music: true, fast: true, code: true, clip: true } };
const ITEMS = [3, 2, 1].map(i => ({ id: `job${i}-0`, job: `job${i}`, kind: 'image', mode: 'generate', file: `x${i}.png`, thumb: `t${i}.jpg`, prompt: `picture ${i}`, width: 512, height: 512, created: 1765000000000 + i }));
let mode = 'slow';   // slow | down (503) | stuck (the gallery never answers) | css (stylesheets take 1.5 s) | drop (code.css fails twice) | gone (code.css never comes) | hold (chat.js takes 6 s) | nojs (no main.js) | bare (no space.js) | none (neither)
let drops = 0; const HELD = 1500;
const server = http.createServer((q, r) => {
  const p = q.url.split('?')[0];
  const send = (ms, code, type, body) => setTimeout(() => { r.writeHead(code, { 'Content-Type': type, 'Cache-Control': 'no-store' }); r.end(body); }, ms);
  const json = (o, ms = 300, code = 200) => send(ms, code, 'application/json', JSON.stringify(o));
  if (p === '/') { let h = fs.readFileSync(path.join(WEB, 'index.html'), 'utf8');   // as Send-Page does
    h = h.replace('<script src="/gw/ui.js"></script>', () => `<script>window.NORTHSTAR_UI = ${JSON.stringify(UI)};</script>`).replace('<html lang="en">', `<html lang="en" data-accent style="--accent:${ACCENT}">`);
    return send(100, 200, 'text/html', h); }
  const f = path.join(WEB, p.slice(1));
  if (p === '/code.css' && (mode === 'gone' || mode === 'drop' && drops++ < 2)) return setTimeout(() => q.socket.destroy(), 60);
  if (p === '/main.js' && /^(nojs|none)$/.test(mode) || p === '/space.js' && /^(bare|none)$/.test(mode)) return send(50, 404, 'text/plain', '');
  if (/^\/[\w-]+\.(js|css|webmanifest)$/.test(p) && fs.existsSync(f)) return send(p === '/chat.js' && mode === 'hold' ? 6000 : p.endsWith('.css') ? (mode === 'css' ? HELD : 60) : 120, 200, p.endsWith('.js') ? 'text/javascript' : p.endsWith('.css') ? 'text/css' : 'application/json', fs.readFileSync(f));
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
const WATCH = () => { window.__f = []; window.__pop = null; const t0 = performance.now(); let came = 0;
  document.addEventListener('load', e => { if (e.target.tagName === 'SCRIPT' && e.target.src || e.target.tagName === 'LINK' && e.target.rel === 'stylesheet') came++; }, true);   // counted here too, apart from the page's own count
  const words = id => { const e = document.getElementById(id); if (!e) return {}; const n = e.firstElementChild || e; return { text: n.textContent, all: e.textContent, seen: +getComputedStyle(n).opacity, high: e.textContent ? e.getBoundingClientRect().height : 0 }; };
  // What can be seen at once in the first picture of the page: only what is on the screen and not see-through, counted up through its parents.
  const popped = () => [...document.querySelectorAll('.shell *, .welcome *')].filter(e => { if (e.closest('svg') && e.tagName !== 'svg') return false; const k = getComputedStyle(e), own = k.backgroundImage !== 'none' || !/^(rgba\(0, 0, 0, 0\)|transparent)$/.test(k.backgroundColor) || parseFloat(k.borderTopWidth) > 0 && !/, 0\)$/.test(k.borderTopColor); if (e.childElementCount && !own) return false; const r = e.getBoundingClientRect(); if (!r.width || !r.height || r.bottom <= 0 || r.top >= innerHeight || r.right <= 0 || r.left >= innerWidth || getComputedStyle(e).visibility !== 'visible') return false;
    let a = 1; for (let q = e; q; q = q.parentElement) a *= +getComputedStyle(q).opacity; return a > .3; }).map(e => e.id || e.className || e.tagName + ' ' + e.textContent.slice(0, 20));
  const look = () => { const b = document.body, s = document.getElementById('splash'); if (b && s) { const c = getComputedStyle(s), rest = [...document.querySelectorAll('#splash ~ *')].filter(e => !/^(SCRIPT|LINK)$/.test(e.tagName)), hid = rest.every(e => { const k = getComputedStyle(e); return k.visibility === 'hidden' && k.opacity === '0'; }), on = c.display !== 'none' && c.visibility === 'visible' && c.position === 'fixed';
      const want = [...document.querySelectorAll('link[rel=stylesheet]')], html = getComputedStyle(document.documentElement), sky = typeof Entrance === 'undefined' ? null : Entrance.sky;
      if (!(on && hid) && !window.__pop) window.__pop = popped();
      const rail = !(on && hid) && innerWidth < 700 && document.querySelector('.chat-rail:not(.open)'); if (rail && rail.getBoundingClientRect().right > 20 && !window.__pop.includes('the closed list of chats')) window.__pop.push('the closed list of chats');   // what lies beside the screen stays there
      window.__f.push({ t: Math.round(performance.now() - t0), up: on && hid, bg: html.backgroundColor, color: html.getPropertyValue('--rose').trim(), mark: getComputedStyle(s.querySelector('svg')).filter, r: sky ? sky.star.r : 0, ray: sky ? sky.star.ray : 0, phase: sky ? sky.phase : '', side: sky ? sky.side.join() : '0,0', came, line: words('splashText'), more: words('splashMore'),
        css: want.length >= 15 && want.every(l => { try { return l.sheet && l.sheet.cssRules.length; } catch { return false; } }),
        data: { studio: +(document.querySelector('#navCount') || {}).textContent > 0, chat: /My own chat/.test(b.textContent), code: /my-project/.test((document.querySelector('#projGrid') || {}).textContent || '') } }); }
    requestAnimationFrame(look); }; requestAnimationFrame(look); };
// A computer with other things to do: a few pictures a second.
const BUSY = () => { const work = () => { const t = performance.now() + 150 + Math.random() * 100; while (performance.now() < t); requestAnimationFrame(work); }; requestAnimationFrame(work); };
// A browser that says the same time for two pictures in a row, every tenth time.
const TWICE = () => { const raf = window.requestAnimationFrame.bind(window); let real = 0, said = 0, n = 0; window.requestAnimationFrame = f => raf(t => { if (t !== real) { real = t; if (++n % 10) said = t; } f(said); }); };

(async () => {
  let fails = 0, runs = 0, browser;
  const check = (ok, msg) => { runs++; if (!ok) fails++; console.log(`${ok ? 'ok  ' : 'FAIL'} ${msg}`); };
  await new Promise(r => server.listen(0, '127.0.0.1', r));
  const URL_ = `http://127.0.0.1:${server.address().port}/`;
  try {
    // The still star an iPhone or iPad shows while the page itself is on its way (home screen icon): one picture per screen size, exactly that size.
    const html = fs.readFileSync(path.join(WEB, 'index.html'), 'utf8'), served = new RegExp(fs.readFileSync(path.join(WEB, '..', 'gw', 'routes.ps1'), 'utf8').match(/-match '(\^\/\(apple-touch-icon[^']+)'/)[1]);
    const starts = [...html.matchAll(/<link rel="apple-touch-startup-image" href="(\/[^"]+)" media="([^"]+)">/g)].map(m => { const n = k => +(m[2].match(new RegExp(k + ': (\\d+)')) || [])[1], f = path.join(WEB, m[1].slice(1)), b = fs.existsSync(f) ? fs.readFileSync(f) : Buffer.alloc(24);
      const w = n('device-width') * n('pixel-ratio'), h = n('device-height') * n('pixel-ratio'), land = /landscape/.test(m[2]); return { url: m[1], ok: served.test(m[1]) && b.readUInt32BE(16) === (land ? h : w) && b.readUInt32BE(20) === (land ? w : h), size: b.length }; });
    check(starts.length >= 30 && starts.every(x => x.ok), `opening pictures: one per iPhone and iPad screen, each exactly its size and served (${starts.length}; wrong: ${starts.filter(x => !x.ok).map(x => x.url).join(', ') || 'none'})`);
    const files = (html.match(/<link rel="stylesheet" href="\/|<script src="\/(?!gw\/)/g) || []).length, said = +(html.match(/data-files="(\d+)"/) || [])[1];
    { const fr = fs.readFileSync(path.join(WEB, 'frame.html'), 'utf8'), n = files + (fr.match(/<link rel="stylesheet" href="\/|<script (?:type="module" )?src="\/(?!gw\/)/g) || []).length, s = +(fr.match(/data-files="(\d+)"/) || [])[1]; check(n === s, `and the frame counts its own and those of the page inside (${s} of ${n}; frame.html)`); }
    check(files === said, `the loading screen counts every file of the page (${said} of ${files}; data-files in index.html)`);
    check(starts.length && starts.every(x => x.size < 20000), `opening pictures: small (${Math.round(starts.reduce((a, x) => a + x.size, 0) / 1024)} KB together)`);
    try { browser = await chromium.launch({ channel: 'msedge' }); } catch { browser = await chromium.launch(); }
    for (const [sz, dev] of Object.entries({ desktop: { viewport: { width: 1366, height: 860 } }, phone: { ...devices['iPhone 13'] } })) {
      const visit = async (m, view, tag, shotAt = [], more = {}) => {
        mode = m; drops = 0;
        const ctx = await browser.newContext({ ...dev, colorScheme: 'dark', reducedMotion: more.motion || 'no-preference' }); await ctx.addInitScript(WATCH); if (more.odd) await ctx.addInitScript(more.odd);
        const page = await ctx.newPage(); const errs = []; page.on('pageerror', e => errs.push(String(e.stack || e).slice(0, 300)));
        const t0 = Date.now(); await page.goto(URL_ + (view === 'studio' ? '' : '#' + view), { waitUntil: 'commit' });
        if (more.press) { await page.waitForFunction(() => typeof Entrance !== 'undefined' && window.__f && window.__f.length > 5); await page.keyboard.press('a'); }
        if (SHOTS) for (const ms of shotAt) { await page.waitForTimeout(Math.max(0, t0 + ms - Date.now())); await page.screenshot({ path: path.join(SHOTS, `start-${sz}-${tag}-${ms}.png`) }); }
        await page.waitForFunction(() => { const s = document.getElementById('splash'); return window.__f && window.__f.length > 3 && (!s || s.classList.contains('done')) && performance.now() > 1000; }, null, { timeout: 14000 }).catch(() => {});
        await page.waitForTimeout(300); if (more.reload) { await page.reload({ waitUntil: 'commit' }); await page.waitForFunction(() => window.__f && window.__f.length > 3 && document.querySelector('#splash.done'), null, { timeout: 14000 }).catch(() => {}); await page.waitForTimeout(300); }
        const f = await page.evaluate(() => window.__f), pop = await page.evaluate(() => window.__pop), ready = await page.evaluate(() => Math.round((performance.getEntriesByName('northstar-ready')[0] || {}).startTime || 0)), paint = await page.evaluate(() => Math.round((performance.getEntriesByName('first-contentful-paint')[0] || {}).startTime || 0)), told = await page.evaluate(() => { const e = performance.getEntriesByType('resource').find(x => x.name.endsWith('/gw/status')); return e ? Math.round(e.responseEnd) : 0; }); await ctx.close();
        const top = Math.max(...f.map(x => x.r)), bright = f.filter(x => x.r > 34.9), held = bright.length ? bright[bright.length - 1].t - bright[0].t : 0, flash = f.filter(x => x.ray > .5).length;
        return { f, errs, told, paint, pop, ready, top, flash, held, gone: (f.find(x => !x.up) || {}).t };
      };
      for (const view of ['studio', 'chat', 'code']) {
        const last = await visit('slow', view, view, view === 'studio' ? [400, 1100, 1500, 1900, 2300, 2700, 3100, 3600, 5500] : [1900, 2700, 3300, 5500]), { f, errs, gone, told, pop, ready, top, held } = last;
        const plain = f.filter(x => !x.mark.includes(RGB) || (x.css || !x.up) && x.color.toLowerCase() !== ACCENT), empty = f.filter(x => !x.up && !x.data[view]);
        check(f.length > 10 && !plain.length, `${sz} ${view}: your color from the first frame (${plain.length} of ${f.length} frames in other colors)`);
        check(f[0].up && f[0].mark.includes(RGB) && !empty.length && gone, `${sz} ${view}: only the space shows, nothing of the page, until your own things are in, at ${gone} ms (status ${told} ms, list ${(f.find(x => x.data[view]) || {}).t} ms; ${empty.length} empty frames)`);
        check(top > 34 && top < 35.1 && held > 400 && held < 900, `${sz} ${view}: the star comes near and flashes once at 125% (28 px arms to ${top.toFixed(1)}, held for ${held} ms), page usable ${gone - ready} ms after everything was in`);
        check(pop && !pop.length, `${sz} ${view}: nothing on the page is suddenly there (${pop ? pop.slice(0, 8).join(', ') || 'every part starts out of sight' : 'not looked'})`);
        const sides = [...new Set(f.map(x => x.side))]; check(sides.length === 1 && sides[0] === '0,0', `${sz} ${view}: at a start the stars only come towards you, never to a side (${sides.slice(0, 4).join(' ; ')})`);
        check(!errs.length, `${sz} ${view}: no script errors${errs.length ? ' (' + errs[0] + ')' : ''}`);
      }
      {   // The line under the stars: what is waited for, and how much is in.
        const FILES = +html.match(/data-files="(\d+)"/)[1], pct = x => +(x.line.all.match(/(\d+)%$/) || [0, -1])[1], names = f => f.map(x => x.line.text).filter((t, i, a) => t && t !== a[i - 1]);
        const pops = f => f.filter((x, i) => i && x.up && f[i - 1].up && ['line', 'more'].some(k => f[i - 1][k].text && x[k].text.replace(/\d+/, '') !== f[i - 1][k].text.replace(/\d+/, '') && Math.min(x[k].seen, f[i - 1][k].seen) > .35)).length;
        for (const view of ['studio', 'chat', 'code']) {   // what it waits for after the files depends on which answer comes last
          const { f } = await visit('slow', view, 'line-' + view), up = f.filter(x => x.up && x.line.all), seen = names(up), ahead = up.filter(x => pct(x) < 70 && pct(x) > 70 * x.came / FILES + .01), behind = up.filter(x => pct(x) < Math.floor(70 * Math.min(1, x.came / FILES) + 1e-6)), back = up.filter((x, i) => i && pct(x) < pct(up[i - 1]));
          check(seen.length >= 4 && /^Loading (the interface|styles)$/.test(seen[0]) && seen.every(t => /^(Loading|Checking|Opening) /.test(t)) && /^(Checking engine status|Opening (chats|projects|gallery))$/.test(seen[seen.length - 1]), `${sz} ${view}: the line names each step (${seen.join(' > ')})`);
          check(!ahead.length && !behind.length && !back.length && pct(up[up.length - 1]) === 100, `${sz} ${view}: its percentage is what has arrived, in every frame: never ahead of the files (${ahead.length}) or behind them (${behind.length}), never back (${back.length}), 100% at the end`);
          check(!pops(f) && up.every(x => x.line.high < 25) && !f.some(x => x.more.text), `${sz} ${view}: it fades from one to the next (${pops(f)} sudden), stays on one line (${Math.max(...up.map(x => x.line.high)).toFixed(0)} px), and says nothing about waiting`);
        }
        const busy = await visit('slow', 'chat', 'busy', [], { odd: BUSY }), gaps = busy.f.slice(1).map((x, i) => x.t - busy.f[i].t).sort((a, b) => a - b); check(names(busy.f).length > 2 && !pops(busy.f), `${sz}: on a busy computer (a picture every ${gaps[gaps.length >> 1]} ms) it fades too (${pops(busy.f)} sudden; ${names(busy.f).join(' > ')})`);
        const hold = await visit('hold', 'chat', 'hold', [2500, 6000]), h = hold.f, w = h.filter(x => /^No data received for \d+ s$/.test(x.more.text)), secs = [...new Set(w.map(x => +x.more.text.match(/\d+/)[0]))], after = w.length ? h.slice(h.indexOf(w[w.length - 1]) + 1) : [];
        check(w.length && secs[0] === 3 && secs.length >= 3 && w.every(x => x.line.text === 'Loading Chat') && new Set(w.filter(x => x.t < w[w.length - 1].t - 250).map(pct)).size === 1 && !pops(h), `${sz}: one file that takes 6 s: the line says what it is and that nothing comes ("${w.length ? w[w.length - 1].line.all + ' / ' + w[w.length - 1].more.text : 'nothing'}"; seconds ${secs.join(', ')})`);
        check(after.length && after.some(x => x.up && !x.more.text) && hold.gone && !hold.errs.length, `${sz}: and when it comes, that goes away and the page opens (${hold.gone} ms)`);
        check(w.every(x => x.line.high + x.more.high < 50), `${sz}: both stay on one line each`);
        {   // The words of a page that isn't complete come the same way.
          mode = 'nojs'; const ctx = await browser.newContext({ ...dev, colorScheme: 'dark' }); await ctx.addInitScript(WATCH); await ctx.addInitScript(BUSY); const page = await ctx.newPage(); await page.goto(URL_); await page.waitForFunction(() => /complete/.test((window.__f[window.__f.length - 1] || {}).line.text), null, { timeout: 15000 }).catch(() => {}); await page.waitForTimeout(600);
          const f = await page.evaluate(() => window.__f), end = f[f.length - 1]; await ctx.close(); check(/complete/.test(end.line.text) && /^Stopped at/.test(end.more.text) && end.line.seen > .9 && !pops(f), `${sz}: and there "${end.line.text}" fades in as well (${pops(f)} sudden)`);
        }
      }
      const calm = await visit('slow', 'studio', 'calm', [1500], { motion: 'reduce' }), again = await visit('slow', 'studio', 'again', [], { reload: true }), press = await visit('slow', 'studio', 'press', [], { press: true });
      check(calm.gone && calm.top <= 28 && !calm.flash && !calm.errs.length && calm.f.every(x => !/reach|flash|away/.test(x.phase)), `${sz}: with reduced motion nothing flies and nothing flashes (star at most ${calm.top.toFixed(1)}, usable ${calm.gone - calm.ready} ms after loading)`);
      check(again.gone && again.top > 34 && again.flash > 0 && again.gone - again.ready < 3500, `${sz}: loaded again in the same tab: the same entrance (${again.gone - again.ready} ms after loading)`);
      check(press.gone && !press.flash && press.gone - press.ready < 500, `${sz}: a key while it loads: no flash, the page at once (${press.gone - press.ready} ms after loading)`);
      {   // Two pictures of the same moment: no speed can be worked out of no time.
        mode = 'slow'; const ctx = await browser.newContext({ ...dev, colorScheme: 'dark' }); await ctx.addInitScript(WATCH); await ctx.addInitScript(TWICE); const page = await ctx.newPage(); await page.goto(URL_);
        const rests = await page.waitForFunction(() => document.querySelector('#splash.done') && Entrance.resting, null, { timeout: 15000 }).then(() => true, () => false), f = (await page.evaluate(() => window.__f)).filter(x => x.phase), no = f.filter(x => !(x.r > 0)), top = Math.max(...f.map(x => x.r || 0)); await ctx.close();
        check(f.length > 10 && !no.length && top > 34 && rests, `${sz}: a browser that says the same time twice: the star is there in every picture (missing in ${no.length} of ${f.length}), flashes (${top.toFixed(1)}), and the sky comes to rest (${rests})`);
      }
      {   // The first picture's star stands where space.js draws it, so the one can take over from the other.
        mode = 'stuck'; const ctx = await browser.newContext({ ...dev, colorScheme: 'dark' }), page = await ctx.newPage(); await page.goto(URL_, { waitUntil: 'commit' }); await page.waitForFunction(() => typeof Entrance !== 'undefined' && Entrance.sky);
        const at = await page.evaluate(() => { const r = document.querySelector('.splash svg').getBoundingClientRect(), [x, y] = Entrance.sky.center; return { dx: r.x + r.width / 2 - x, dy: r.y + r.height * 11 / 24 - y }; }); await ctx.close();
        check(Math.abs(at.dx) < 1 && Math.abs(at.dy) < 1, `${sz}: the first picture's star is where the space draws it (${at.dx.toFixed(2)}, ${at.dy.toFixed(2)} px off)`);
      }
      {   // A change of section: up and down beside a column, sideways under a row, and only once you press.
        mode = 'slow'; const ctx = await browser.newContext({ ...dev, colorScheme: 'dark' }), page = await ctx.newPage(); await page.goto(URL_ + '#chat'); await page.waitForFunction(() => document.querySelector('#splash.done') && Entrance.resting, null, { timeout: 20000 });
        const side = () => page.evaluate(() => Entrance.sky.side.map(v => +v.toFixed(3))), before = await side(), go = async v => { await page.click(`#views [data-view="${v}"]`); await page.waitForFunction(() => Entrance.resting, null, { timeout: 9000 }); return side(); };
        const code = await go('code'), studio = await go('studio'), chat = await go('chat'), way = sz === 'phone' ? 0 : 1;
        const light = async v => { await page.evaluate(v => Entrance.bright(v), v); await page.waitForFunction(() => Entrance.resting, null, { timeout: 9000 }); return page.evaluate(() => { const c = document.getElementById('sky'), d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 3; i < d.length; i += 4) n += d[i]; return Math.round(n / 1000); }); }, dim = await light(.5), full = await light(1), back = await light(.62); await ctx.close();
        check(dim < back && back < full, `${sz}: the sky behind the page can be made brighter or darker (${dim}, ${back}, ${full})`);
        check(`${before}` === '0,0' && code[way] === .2 && studio[way] === -.2 && chat[way] === 0 && ![code, studio, chat].some(s => s[1 - way]), `${sz}: a change of section moves the stars ${way ? 'up and down' : 'sideways'} (start ${before}, Code ${code}, Studio ${studio}, Chat ${chat})`);
      }
      if (sz === 'phone') {
        const ctx = await browser.newContext({ ...dev, screen: { width: 393, height: 852 }, viewport: { width: 393, height: 852 }, deviceScaleFactor: 3 }), page = await ctx.newPage(); mode = 'slow'; await page.goto(URL_);
        const hit = await page.evaluate(() => [...document.querySelectorAll('link[rel=apple-touch-startup-image]')].filter(l => matchMedia(l.media).matches).map(l => l.getAttribute('href'))); await ctx.close();
        check(hit.length === 1 && hit[0] === '/startup-1179x2556.png', `phone: a 393 by 852 screen gets one opening picture, its own (${hit.join(', ') || 'none'})`);
      }
      const css = await visit('css', 'studio', 'css'), plain = css.f.filter(x => !x.up && !x.css);
      check(css.paint > 0 && css.paint < HELD && css.f[0].up && css.f[0].mark.includes(RGB) && css.f[0].bg === 'rgb(7, 7, 10)', `${sz}: the first star is there before any stylesheet is (first picture at ${css.paint} ms, the styles come after ${HELD} ms)`);
      check(css.gone > HELD && !plain.length, `${sz}: and the page waits for its styles (shown at ${css.gone} ms, ${plain.length} frames without them)`);
      const drop = await visit('drop', 'studio', 'drop');
      check(drops > 2 && drop.gone && drop.f.filter(x => !x.up).every(x => x.css), `${sz}: a stylesheet that fails twice is asked for again before the page shows (asked ${drops} times, shown at ${drop.gone} ms)`);
      const lost = await visit('gone', 'studio', 'gone');
      check(lost.gone && lost.ready < 10500, `${sz}: one that never comes doesn't keep the loading screen up (${lost.ready} ms, usable at ${lost.gone})`);
      {   // A page that isn't complete.
        mode = 'nojs'; const ctx = await browser.newContext({ ...dev, colorScheme: 'dark' }); await ctx.addInitScript(WATCH); const page = await ctx.newPage(); await page.goto(URL_); await page.waitForSelector('#splashAgain', { state: 'visible', timeout: 5000 }).catch(() => {}); await page.waitForTimeout(1200);
        if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `start-${sz}-failed.png`) });
        const said = await page.evaluate(() => ({ text: document.querySelector('#splash').innerText.replace(/\s+/g, ' ').trim(), shown: window.__f.some(x => !x.up) })); mode = 'slow'; await page.click('#splashAgain').catch(() => {}); await page.waitForFunction(() => document.querySelector('#splash.done'), null, { timeout: 12000 }).catch(() => {});
        const back = await page.evaluate(() => getComputedStyle(document.querySelector('.shell')).visibility); await ctx.close();
        check(/didn't load completely.*Stopped at \d+% while loading models and settings\..*Try again/.test(said.text) && !said.shown && back === 'visible', `${sz}: with a script missing the page doesn't show half: "${said.text}", and Try again opens it (${back})`);
      }
      const bare = await visit('bare', 'studio', 'bare');
      check(bare.gone && bare.f.filter(x => !x.up).every(x => x.data.studio), `${sz}: without space.js the page still opens, with your things in it (${bare.gone} ms)`);
      const none = await (async () => { mode = 'none'; const ctx = await browser.newContext({ ...dev, colorScheme: 'dark' }), page = await ctx.newPage(); await page.goto(URL_);
        const r = await page.evaluate(() => { const vis = () => { const c = getComputedStyle(document.querySelector('.shell')); return c.visibility + c.opacity; }, before = vis(); document.getAnimations().filter(a => /splash-(out|show)/.test(a.animationName)).forEach(a => a.finish()); return { before, after: vis(), star: getComputedStyle(document.getElementById('splash')).visibility }; }); await ctx.close(); return r; })();
      check(none.before === 'hidden0' && none.after === 'visible1' && none.star === 'hidden', `${sz}: with both missing it still goes by itself (${JSON.stringify(none)})`);
      const down = await visit('down', 'studio', 'down');
      check(down.told && down.gone - down.told < 1500, `${sz}: gateway answers 503: the page shows at once instead of loading on (${down.gone - down.told} ms after the answer)`);
      const stuck = await visit('stuck', 'studio', 'stuck');
      check(stuck.gone > stuck.told && stuck.ready < 10500, `${sz}: a gallery that never answers: waited for 8 s at most (${stuck.ready} ms, usable at ${stuck.gone})`);
    }
  } catch (e) { fails++; console.error(e); }
  finally { if (browser) await browser.close(); server.close(); server.closeAllConnections && server.closeAllConnections(); }
  console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`); process.exit(fails ? 1 : 0);
})();
