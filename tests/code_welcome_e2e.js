// The Code start page shows its welcome (title + one line on what Code does) on phones too, like Studio's start page,
// and New project still sits on the first screen, once: the project list doesn't repeat it, also in a half-width window and
// with no project yet. The welcome is centered, like Chat's. After scrolling to the end of the
// project list the tab bar (phones) / side rail (desktop) still ends at the bottom of the screen. Fake gateway, no desktop, no GPU. Phone and desktop.
//   node tests\code_welcome_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)   SHOTS=1 -> tests\shots\code-welcome-*.png
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const SHOTS = process.env.SHOTS ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const ORIGIN = 'http://northstar.test';
const UI = { labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model']], steps: { fast: [4, 12, 8, ''] },
  engines: { voice: 'Test Voice', music: 'Test Music' }, defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast', preloadProfile: 'fast' };
const STATUS = { engine: 'code', ready: true, profile: 'fast', profile_label: 'Test Fast', image: 'ready', llm: true, code: true, ws: true,
  chat_model: 'Test Chat', code_model: 'Test Chat', same_model: true, busy: 0, switching: null, pending: 0, tasks: 0, saved: 0,
  cost: { today_c: 1.2, idle_c: 3.4, w: 80 }, answering: 0, clip: null, parked: false, running: [],
  installed: { music: true, quality: true, edit: true, upscale: true, real: true, video: true, voice: true, fast: true, code: true, clip: true } };
const PROJECTS = [1, 2, 3, 4, 5, 6, 7, 8, 9].map(i => ({ name: 'project-' + i, git: i === 1, modified: 1765000000000 - i * 864e5 }));

function gateway(projects = PROJECTS, status = STATUS, asked = []) {
  return async route => {
    const u = new URL(route.request().url()), p = u.pathname, m = route.request().method();
    const json = (o, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(o) });
    const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;   // any page file, like the gateway
    if (file) {
      const f = path.join(WEB, file);
      if (!fs.existsSync(f)) return route.fulfill({ status: 404, body: '' });
      return route.fulfill({ status: 200, body: fs.readFileSync(f), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.html') ? 'text/html' : 'application/json' });
    }
    if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify(UI) + ';' });
    if (p === '/gw/status') return json(status);
    if (p.startsWith('/gw/code/settings/')) asked.push(p);
    if (p === '/gw/gallery') return json({ items: [], count: 0 });
    if (p === '/gw/chats') return json({ chats: [] });
    if (p === '/gw/memory') return json({ enabled: true, items: [] });
    if (p === '/gw/code/projects') return json({ root: 'C:\\Northstar\\Code', port: 8443, projects, publicHost: 'northstar.test' });
    if (p === '/gw/code/models') return json({ models: [{ file: 'test.gguf', name: 'Test Chat', bytes: 2e10 }], current: 'test.gguf', chat: 'test.gguf', chat_name: 'Test Chat' });
    if (p === '/gw/code/chats') return json({ chats: [] });
    if (p === '/gw/voice/voices') return json({ voices: [] });
    if (p.startsWith('/gw/') || p.startsWith('/llm/') || p.startsWith('/sdcpp/')) return m === 'GET' ? json({}) : json({ ok: true });
    return route.fulfill({ status: 404, body: '' });
  };
}

// What the Code start page shows: welcome title + text visible, and where New project ends up.
const state = () => {
  const vis = e => { if (!e || e.offsetParent === null) return false; const s = getComputedStyle(e), r = e.getBoundingClientRect();
    return s.visibility !== 'hidden' && +s.opacity > 0 && r.width > 0 && r.height > 0; };
  const h1 = document.querySelector('.code-hero h1'), p = document.querySelector('.code-hero > p'), go = document.querySelector('#codeNew');
  const r = go.getBoundingClientRect(), hr = h1.getBoundingClientRect(), hb = document.querySelector('.code-hero').getBoundingClientRect(), pr = p.getBoundingClientRect();
  const mid = b => (b.left + b.right) / 2;
  return { view: document.body.dataset.view, title: vis(h1), text: vis(p), titleText: h1.textContent.replace(/\s+/g, ' ').trim(),
    titleFits: hr.right <= innerWidth + 1 && h1.scrollWidth <= h1.clientWidth + 1,
    goOnScreen: vis(go) && r.bottom <= innerHeight, goBottom: Math.round(r.bottom), vh: innerHeight,
    centered: getComputedStyle(h1).textAlign === 'center' && getComputedStyle(p).textAlign === 'center' && Math.abs(mid(pr) - mid(hb)) <= 2 };
};

(async () => {
  const opts = { headless: true };
  let browser;
  try { browser = await chromium.launch({ ...opts, channel: 'msedge' }); } catch { browser = await chromium.launch(opts); }
  const sizes = { phone: { ...devices['iPhone 13'] }, 'small-phone': { ...devices['iPhone SE'] }, desktop: { viewport: { width: 1440, height: 900 } } };
  let fails = 0, runs = 0;
  const check = (ok, msg) => { runs++; if (!ok) fails++; console.log(`${ok ? 'ok  ' : 'FAIL'} ${msg}`); };
  for (const [sz, dev] of Object.entries(sizes)) {
    const ctx = await browser.newContext({ ...dev, colorScheme: 'dark' });
    await ctx.route('**/*', gateway());
    const page = await require('./arrive')(ctx.newPage()); const errs = [];
    page.on('pageerror', e => errs.push(String(e).slice(0, 160)));
    await page.goto(ORIGIN + '/#code', { waitUntil: 'domcontentloaded' });
    await page.waitForFunction(() => document.querySelector('#projGrid a, #projGrid .proj'), null, { timeout: 8000 }).catch(() => {});
    await page.waitForTimeout(1200);
    const s = await page.evaluate(state);
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `code-welcome-${sz}.png`) });
    check(s.view === 'code', `${sz}: Code view is open (${s.view})`);
    check(s.title && s.text, `${sz}: welcome shows ("${s.titleText}" + intro line)`);
    check(s.titleFits, `${sz}: the welcome title fits the screen width`);
    check(s.goOnScreen, `${sz}: New project is on the first screen (bottom ${s.goBottom} of ${s.vh})`);
    check(s.centered, `${sz}: the welcome title and text are centered, like Chat's`);
    await page.evaluate(() => scrollTo({ top: document.documentElement.scrollHeight, behavior: 'instant' })); await page.waitForTimeout(400);
    const bar = await page.evaluate(() => { const b = document.querySelector('#siderail').getBoundingClientRect(); return { bottom: Math.round(b.bottom), vh: innerHeight, y: Math.round(scrollY) }; });
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `code-welcome-${sz}-scrolled.png`) });
    check(Math.abs(bar.bottom - bar.vh) <= 1, `${sz}: scrolled to the end (${bar.y} px), the tab bar still ends at the bottom of the screen (${bar.bottom} of ${bar.vh})`);
    check(!errs.length, `${sz}: no script errors${errs.length ? ': ' + errs.join(' | ') : ''}`);
    await ctx.close();
  }
  for (const [sz, dev] of Object.entries({ phone: sizes.phone, 'half-width window': { viewport: { width: 760, height: 900 } }, desktop: sizes.desktop })) for (const projects of [PROJECTS, []]) {
    const ctx = await browser.newContext({ ...dev, colorScheme: 'dark' }); await ctx.route('**/*', gateway(projects));
    const page = await require('./arrive')(ctx.newPage()); await page.goto(ORIGIN + '/#code', { waitUntil: 'domcontentloaded' }); await page.waitForTimeout(1500);
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `code-welcome-${sz.split(' ')[0]}-${projects.length}-projects.png`) });
    const s = await page.evaluate(state), buttons = await page.evaluate(() => [...document.querySelectorAll('#codeView button, #codeView a')].filter(b => b.offsetParent && /^New project/.test(b.textContent.trim())).map(b => b.id)), list = await page.innerText('#projGrid');
    check(s.goOnScreen && buttons.join() === 'codeNew', `${sz}, ${projects.length} projects: one New project button, on the first screen (${buttons.join() || 'none'}; bottom ${s.goBottom} of ${s.vh})`);
    check(projects.length ? (await page.locator('#projGrid > *').count()) === projects.length : /No projects yet/.test(list), `${sz}, ${projects.length} projects: the list ${projects.length ? 'holds only projects' : 'says so'}`);
    await ctx.close();
  }
  // Code's program is there, but its wall isn't complete: the page says why Code is off and opens nothing.
  const WHY = "Code is off because the agent's wall failed its test (2 of its checks). Paste the install line from the Northstar GitHub page again on your computer.";
  for (const sz of ['phone', 'desktop']) {
    const asked = [], ctx = await browser.newContext({ ...sizes[sz], colorScheme: 'dark' });
    await ctx.route('**/*', gateway(PROJECTS, { ...STATUS, engine: 'off', ready: false, llm: false, code: false, ws: false, code_wall: WHY, installed: { ...STATUS.installed, code: false } }, asked));
    const page = await require('./arrive')(ctx.newPage()); await page.goto(ORIGIN + '/#code', { waitUntil: 'domcontentloaded' });
    await page.waitForFunction(() => /wall/.test(document.querySelector('#codeNote').textContent), null, { timeout: 8000 }).catch(() => {});
    check(await page.isVisible('#codeNote') && (await page.innerText('#codeNote')).trim() === WHY, `${sz}: a wall that isn't complete: the page says why Code is off`);
    await page.click('#projGrid .proj'); await page.waitForTimeout(800);
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `code-welcome-${sz}-wall.png`) });
    check(await page.getAttribute('#codeView', 'data-state') === 'launcher' && !asked.length && !(await page.$('#wsStage iframe')), `${sz}: and a project doesn't open or start the workspace`);
    await ctx.close();
  }
  await browser.close();
  console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`);
  process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
