// Phones: how much of the screen the page's own bars and gaps take. No desktop, no GPU: this repo's page, a fake gateway.
//   node tests\phone_space_e2e.js [--shots]   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)
// A small, a usual and a large iPhone size, with the clock's and the swipe-up line's space given to the page as iOS does.
// Checks: the swipe line's space is counted once (Chat's message box, Studio's Generate, the Code workspace, the gallery's
// selection bar); the section bar is slim; Chat keeps its share of the screen, also with the keyboard up; everything to
// press in Chat's bars and the section bar stays easy to hit; the start screen says the same about the model as the load
// line, opens at its top with a recent chat in view, and the model's name can be read; nothing sticks out sideways; no script errors.
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const SHOTS = process.argv.includes('--shots') ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const ORIGIN = 'https://northstar.test';
const MODEL = 'Test Model 35B Instruct';
const UI = { labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model'], ['slow', 'Slow', 'test model']], steps: { fast: [4, 12, 8, ''], slow: [10, 40, 20, ''] },
  engines: { voice: 'Test Voice', music: 'Test Music' }, defaultModel: 'fast', editProfile: 'slow', fallbackProfile: 'fast', preloadProfile: 'fast' };
const GB = 1024 ** 3, NOW = Date.now();
const PIC = i => `<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512"><rect width="512" height="512" fill="hsl(${i * 47 % 360} 45% 32%)"/><circle cx="${120 + i * 53 % 280}" cy="220" r="110" fill="hsl(${i * 47 % 360 + 40} 60% 55%)"/></svg>`;
const GALLERY = Array.from({ length: 12 }, (_, i) => ({ id: `job${i}-0`, job: `job${i}`, kind: 'image', mode: 'generate', file: `x${i}.png`, thumb: `t${i}.jpg`, prompt: `test picture ${i}`, width: 512, height: 512, seed: 1, created: NOW - i * 36e5 }));
const TITLES = ['Plan a weekend trip', 'Why is the sky blue at noon?', 'Fix a loop in a Python script', 'Dinner ideas'];
const CHAT = { id: 'c_1', title: TITLES[0], created: NOW - 9e6, updated: NOW - 6e6, messages: [
  { role: 'user', text: 'Where should I go for a quiet weekend by the water?' },
  { role: 'assistant', text: 'A lake is usually calmer than the coast.\n\n1. **Pick a small town** with a public beach.\n2. **Go midweek** if you can.\n3. **Book a room with a kitchen**, so you eat when you like.\n\nWant a packing list too?' },
  { role: 'user', text: 'Yes, for two days.' },
  { role: 'assistant', text: 'Two shirts, one warm layer, swimwear, a towel, sandals, sunscreen, a book and a charger.' }] };
const PROJ = ['demo', 'notes-app', 'site'].map((name, i) => ({ name, path: 'C:\\Northstar\\Code\\' + name, git: !i, modified: NOW - i * 864e5 }));
const FILES = n => Array.from({ length: n }, (_, i) => ({ path: `model-${i}.gguf`, file: `model-${i}.gguf`, name: i ? `Test Model ${i}` : MODEL, dir: '', bytes: (4 + i * 3) * GB, used: i ? [] : ['Chat', 'Code'], complete: true, parts: 1 }));
let engine;   // 'off': no model loaded | 'llm': Chat's model is
const status = () => ({ engine, ready: engine !== 'off', profile: null, image: 'off', llm: engine === 'llm', code: false, ws: true, chat_model: MODEL, code_model: MODEL, same_model: true, busy: 0, switching: null, pending: 0, tasks: 0, saved: 12,
  cost: { today_c: 19.8, idle_c: 3.4, w: 80 }, answering: 0, clip: null, parked: true, running: [], installed: { music: true, edit: true, upscale: true, video: true, voice: true, fast: true, slow: true, code: true, clip: true, cad: true } });
const fake = async route => {
  const rq = route.request(), u = new URL(rq.url()), p = u.pathname;
  const json = o => route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(o) });
  if (u.origin !== ORIGIN) {   // the workspace address: signed in, and a stand-in OpenCode page
    const cors = { 'access-control-allow-origin': ORIGIN, 'access-control-allow-credentials': 'true' };
    if (p === '/__northstar/check') return route.fulfill({ status: 204, headers: cors, body: '' });
    return route.fulfill({ status: 200, headers: cors, contentType: 'text/html', body: '<!doctype html><title>OpenCode</title><body style="margin:0;background:#123;color:#fff;height:100vh"><main><div contenteditable="true">workspace</div></main>' });
  }
  const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(js|css|webmanifest)$/.test(p) ? p.slice(1) : null;
  if (file) { const f = path.join(WEB, file); return fs.existsSync(f) ? route.fulfill({ status: 200, body: fs.readFileSync(f), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.html') ? 'text/html' : 'application/json' }) : route.fulfill({ status: 404, body: '' }); }
  if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify(UI) + ';' });
  if (p === '/gw/status') return json(status());
  if (p === '/gw/gallery') return json({ items: GALLERY, count: GALLERY.length });
  if (/\/(t|x)\d+\.(jpg|png)$/.test(p)) return route.fulfill({ status: 200, contentType: 'image/svg+xml', body: PIC(+p.match(/(\d+)\.\w+$/)[1]) });
  if (p === '/gw/chats') return json({ chats: TITLES.map((title, i) => ({ id: 'c_' + (i + 1), title, created: NOW - (i + 1) * 9e6, updated: NOW - (i + 1) * 6e6, count: 4 })) });
  if (p === '/gw/chats/c_1') return json(CHAT);
  if (p === '/gw/notify') return json({ on: false, topic: 'test', server: 'https://ntfy.sh', details: false, types: {}, quiet: { on: false, from: '22:00', to: '07:00' } });
  if (p === '/gw/memory') return json({ enabled: true, items: [] });
  if (p === '/gw/search') return json({ enabled: true, installed: true, running: true, preview: true, fetch: true, engines: ['duckduckgo'], allEngines: ['duckduckgo'], route: 'tor', code: 'private', codeWaits: false });
  if (p === '/gw/code/projects') return json({ root: 'C:\\Northstar\\Code', port: 8443, projects: PROJ, publicHost: 'northstar.test' });
  if (p === '/gw/code/chats') return json({ chats: [{ id: 'ses_demo1', title: 'Demo chat', updated: NOW }] });
  if (p === '/gw/code/models') return json({ models: FILES(3), current: 'model-0.gguf' });
  if (p === '/gw/code/tree') return json({ project: 'demo', path: PROJ[0].path, files: [], count: 0, bytes: 0, last: 0, truncated: false });
  if (p === '/gw/models/engine') return json({ engine: 'llamacpp', magnitude: { chat: null, code: null, exe: '', installed: false } });
  if (p === '/gw/models') return json({ llm: { dir: 'C:\\E\\models', files: FILES(4) }, image: { dir: 'C:\\E\\image-models', folders: ['vae'], files: [] }, free: 300 * GB, hf_token: false, downloads: [], engines: [], storage: [{ key: 'studio', label: 'Studio creations', path: 'C:\\N\\Studio', bytes: 5 * GB, files: 120 }] });
  if (p.startsWith('/gw/') || p.startsWith('/llm/') || p.startsWith('/sdcpp/')) return json({});
  return route.fulfill({ status: 404, body: '' });
};
const SIZES = {
  small: { viewport: { width: 375, height: 667 }, insets: { top: 20, bottom: 0 }, room: 61 },
  usual: { viewport: { width: 393, height: 852 }, insets: { top: 59, bottom: 34 }, room: 62 },
  large: { viewport: { width: 430, height: 932 }, insets: { top: 62, bottom: 34 }, room: 64 },
};
// In the page: boxes and what a thumb hits.
const LOOK = () => {
  const el = s => [...document.querySelectorAll(s)].find(e => e.offsetParent !== null || getComputedStyle(e).position === 'fixed');
  const box = s => { const e = el(s); if (!e) return null; const r = e.getBoundingClientRect(); return { t: r.top, b: r.bottom, l: r.left, r: r.right, h: r.height, w: r.width }; };
  const bar = box('.siderail'), top = (box('.chat-bar') || box('#top')).b, load = box('.chat-compose .loadbar'), msg = box('.chat-box');
  // How tall the area is that presses each button: points up and down from its middle.
  const reach = [...document.querySelectorAll('.chat-bar button, .chat-tools button, .loadbar button, .siderail button, .siderail a.rail-arch')].filter(e => e.offsetParent && e.getBoundingClientRect().width).map(e => {
    const r = e.getBoundingClientRect(), x = r.left + r.width / 2, y = r.top + r.height / 2; let n = 0;
    for (const d of [-1, 1]) for (let i = 1; i < 40; i++) { const h = document.elementFromPoint(x, y + d * i); if (!h || !e.contains(h)) break; n++; }
    return [e.id || e.dataset.view || e.className, n]; });
  return { H: innerHeight, W: innerWidth, bar, top, load, msg, reach, wide: document.scrollingElement.scrollWidth - innerWidth, go: box('#goBtn'), label: Math.max(...[...document.querySelectorAll('.siderail button, .siderail a.rail-arch')].filter(e => e.offsetParent).map(e => { const g = document.createRange(); g.selectNodeContents(e); return g.getBoundingClientRect().bottom; })), ws: box('.code-ws'), sel: box('.sel-bar'),
    scrolled: Math.round((el('#thread') || {}).scrollTop || 0), hero: box('.chat-hero h1'), recent: box('.chat-recent-i'), name: (() => { const e = el('#modelBtnName'); return e ? { shown: e.clientWidth, full: e.scrollWidth } : null; })(), eyebrow: (el('#chatEyebrow') || {}).textContent || '', says: (el('.chat-compose .loadbar .lb-text') || {}).textContent || '' };
};
(async () => {
  let fails = 0, runs = 0, browser;
  const check = (ok, msg) => { runs++; if (!ok) fails++; console.log(`${ok ? 'ok  ' : 'FAIL'} ${msg}`); };
  try {
    try { browser = await chromium.launch({ channel: 'msedge' }); } catch { browser = await chromium.launch(); }
    await Promise.all(Object.entries(SIZES).map(async ([sz, S]) => {
      const { viewport: VP, insets, room } = S, share = m => Math.round(((m.load || m.msg).t - m.top) / m.H * 100);
      const open = async (hash, eng) => {
        engine = 'off';
        const ctx = await browser.newContext({ ...devices['iPhone 13'], viewport: VP, screen: VP, colorScheme: 'dark' });
        await ctx.route('**/*', async r => { if (new URL(r.request().url()).pathname === '/gw/status') { engine = eng; } return fake(r); });
        const page = await require('./arrive')(ctx.newPage()), errs = []; page.on('pageerror', e => errs.push(String(e.stack || e).slice(0, 300)));
        const cdp = await ctx.newCDPSession(page); await cdp.send('Emulation.setSafeAreaInsetsOverride', { insets });
        await page.goto(ORIGIN + '/' + hash, { waitUntil: 'domcontentloaded' });
        await page.waitForFunction(() => { const s = document.getElementById('splash'); return !s || s.classList.contains('done'); }, null, { timeout: 15000 });
        await page.waitForTimeout(900);
        return { ctx, page, errs, look: () => page.evaluate(LOOK), shot: async tag => { if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `phone-${sz}-${tag}.png`) }); } };
      };
      const near = (gap, what) => check(gap >= 4 && gap <= 12, `${sz}: ${what} sits right above the section bar (${Math.round(gap)} points)`);
      // Chat, no model loaded: the start screen from the screenshot.
      { const { ctx, page, errs, look, shot } = await open('#chat', 'off'); await page.waitForSelector('.chat-compose .loadbar', { state: 'visible' });
        const m = await look(); await shot('chat-start');
        check(m.bar.b === m.H && m.bar.h <= 50 + Math.max(0, insets.bottom - 14) && m.H - m.label >= (insets.bottom ? 18 : 2), `${sz}: the section bar takes ${m.bar.h} points, its words end ${Math.round(m.H - m.label)} above the screen's edge (the swipe line needs 13 of its ${insets.bottom})`);
        near(m.bar.t - m.msg.b, "Chat's message box");
        check(!/running/i.test(m.eyebrow) && /isn't loaded/.test(m.says), `${sz}: not loaded, and the start screen doesn't call it running ("${m.eyebrow}" / "${m.says}")`);
        check(m.recent && m.recent.b <= m.load.t, `${sz}: a recent chat is in view above the load line (${m.recent && Math.round(m.recent.b)} / ${Math.round(m.load.t)})`);
        check(m.name && (m.name.shown >= 70 || m.name.shown >= m.name.full), `${sz}: the model's name can be read (${m.name && m.name.shown} of ${m.name && m.name.full} points)`);
        const low = m.reach.filter(([, n]) => n < 40); check(m.reach.length > 12 && !low.length, `${sz}: every button in Chat's bars is about 44 points to press${low.length ? ' (too small: ' + low.map(x => x.join(' ')).join(', ') + ')' : ''}`);
        check(share(m) >= room - 7, `${sz}: ${share(m)}% of the screen is free for the chat with the load line up (at least ${room - 7}%)`);
        check(m.scrolled === 0 && m.hero.t >= m.top, `${sz}: the start screen opens at its top (scrolled ${m.scrolled})`);
        check(m.wide <= 0 && !errs.length, `${sz} chat start: nothing sticks out sideways, no script errors ${errs[0] || ''}`); await ctx.close(); }
      // Chat with its model loaded: a conversation, then the keyboard up (the page's height without it, as a browser that resizes gives it).
      { const { ctx, page, errs, look, shot } = await open('#chat', 'llm'); let m = await look(); await shot('chat-start-loaded');
        check(/running on your computer/.test(m.eyebrow) && !m.load, `${sz}: loaded, and the start screen says it runs ("${m.eyebrow}")`);
        await page.locator('.chat-recent-i').first().click(); await page.waitForSelector('.msg.assistant'); await page.waitForTimeout(500);
        m = await look(); await shot('chat-talk');
        check(share(m) >= room, `${sz}: ${share(m)}% of the screen is free for the chat (at least ${room}%)`);
        await page.setViewportSize({ width: VP.width, height: VP.height - (sz === 'small' ? 260 : 336) }); await page.locator('#chatInput').click(); await page.waitForTimeout(400);
        const k = await look(); await shot('chat-keyboard');
        check(k.msg.b <= k.H && k.msg.t - k.top >= 60, `${sz}: keyboard up: the message box and ${Math.round(k.msg.t - k.top)} points of the chat are on screen`);
        check(!errs.length, `${sz} chat: no script errors ${errs[0] || ''}`); await ctx.close(); }
      // Studio, Gallery (with the selection bar), Manage.
      { const { ctx, page, errs, look, shot } = await open('', 'off'); await shot('studio'); await page.waitForTimeout(100);
        let m = await look(); near(m.bar.t - m.go.b, "Studio's Generate"); check(m.wide <= 0, `${sz} studio: nothing sticks out sideways`);
        await page.click('#railArch'); await page.waitForTimeout(900); await shot('gallery');
        await page.click('#railManage'); await page.waitForTimeout(600); await shot('manage'); await page.keyboard.press('Escape');
        await page.evaluate(() => document.querySelector('#selBtn').click()); await page.waitForTimeout(700);
        m = await look(); near(m.bar.t - m.sel.b, "the gallery's selection bar"); await shot('gallery-select');
        check(!errs.length, `${sz} studio: no script errors ${errs[0] || ''}`); await ctx.close(); }
      // Code: the projects, then a workspace.
      { const { ctx, page, errs, look, shot } = await open('#code', 'off'); await page.waitForSelector('#projGrid a.proj'); await shot('code');
        await page.locator('#projGrid a.proj').first().click(); await page.waitForTimeout(1500);
        const m = await look(); await shot('code-ws');
        check(m.ws && Math.abs(m.bar.t - m.ws.b) <= 1, `${sz}: the Code workspace reaches the section bar (${m.ws && Math.round(m.bar.t - m.ws.b)} points between)`);
        check(m.wide <= 0 && !errs.length, `${sz} code: nothing sticks out sideways, no script errors ${errs[0] || ''}`); await ctx.close(); }
    }));
  } catch (e) { fails++; console.error(e); }
  finally { if (browser) await browser.close(); }
  console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`); process.exit(fails ? 1 : 0);
})();
