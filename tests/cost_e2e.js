// Power & cost sheet (web/cost.js): one price per kWh, "what to count" (work only or all the time) and the off switch.
// Fake gateway that keeps state, no desktop.   node tests\cost_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)
// Runs at desktop and phone size. SHOTS=<folder> saves a picture of the sheet in each mode.
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web'), ORIGIN = 'http://northstar.test';

function gateway(S) {
  // Watt-hours for every range: 100 Wh of work and 300 Wh idle, so at 20 c/kWh work is 2c and all of it 8c.
  const total = () => { const c = wh => wh / 1000 * S.rate.price_c; return { wh: 400, cents: c(400), jobs_wh: 100, jobs_c: c(100), idle_wh: 300, idle_c: c(300), by_kind: { chat: c(100) } }; };
  const summary = () => ({ rate: { ...S.rate, total_c: S.rate.price_c, customer_charge: 0, rest_w: 30, psu_eff: 0.88, sources: [] },
    power: { w: 80, gpu_w: 30, cpu_w: 25, gpu_measured: true }, today: total(), week: total(), month: total(), all: total(), since: '2026-12-01' });
  return async route => {
    const r = route.request(), p = new URL(r.url()).pathname, m = r.method();
    const json = (o, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(o) });
    const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(js|css|webmanifest)$/.test(p) ? p.slice(1) : null;
    if (file) return route.fulfill({ status: 200, body: fs.readFileSync(path.join(WEB, file)), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : 'text/html' });
    if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify({ brand: { appName: 'Northstar' } }) + ';' });
    if (p === '/gw/status') {
      const t = total();
      return json({ engine: 'off', ready: false, llm: false, code: false, busy: 0, tasks: 0, saved: 0, running: [], parked: true, installed: {},
        cost: S.rate.enabled ? { today_c: t.jobs_c, idle_c: t.idle_c, all_c: t.cents, count: S.rate.count, w: 80 } : null, ...(S.live || {}) });
    }
    if (p === '/gw/energy') return json(summary());
    if (p === '/gw/energy/rate' && m === 'POST') {
      const b = JSON.parse(r.postData() || '{}'); S.sent.push(b);
      if ('price_c' in b) S.rate.price_c = b.price_c; if ('count' in b) S.rate.count = b.count; if ('on' in b) S.rate.enabled = b.on;
      return json(summary());
    }
    if (p.startsWith('/gw/energy/details')) return json({ studio: [], chats: [], other: [], total: total() });
    if (p === '/gw/gallery') return json({ items: [], count: 0 });
    if (p === '/gw/chats') return json({ chats: [] });
    return p.startsWith('/gw/') ? json({}) : route.fulfill({ status: 404, body: '' });
  };
}

(async () => {
  let browser; try { browser = await chromium.launch({ channel: 'msedge' }); } catch { browser = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {}); }
  let fails = 0, runs = 0;
  const ok = (c, name) => { runs++; if (!c) fails++; console.log(`${c ? 'ok  ' : 'FAIL'} ${name}`); };
  for (const [sz, opts] of [['desktop', { viewport: { width: 1400, height: 900 } }], ['phone', devices['iPhone 13']]]) {
    const S = { sent: [], rate: { price_c: 20, enabled: true, count: 'work', utility: 'Your electric utility', town: '' } };
    const ctx = await browser.newContext(opts); await ctx.route('**/*', gateway(S));
    const page = await require('./arrive')(ctx.newPage()), errs = []; page.setDefaultTimeout(6000); page.on('pageerror', e => errs.push(e.message));
    const shot = async n => {
      const o = await page.evaluate(() => { const s = document.querySelector('#costSheet .sheet-body'); return s.scrollWidth - s.clientWidth; });
      ok(o <= 1, `${sz}: ${n}: nothing sticks out sideways (${o}px)`);
      await page.locator('#costRate .toggle').scrollIntoViewIfNeeded();
      if (process.env.SHOTS) await page.locator('#costSheet').screenshot({ path: path.join(process.env.SHOTS, `cost-${sz}-${n}.png`) });
    };
    await page.goto(ORIGIN + '/'); await page.waitForSelector('#costPill:not([hidden])');
    ok(await page.textContent('#costPillVal') === '2.00¢', `${sz}: the button counts Northstar's work by default`);
    await page.click('#costPill'); await page.waitForSelector('#costSheet[open]'); await page.waitForTimeout(300);
    ok(/2\.00¢/.test(await page.textContent('#costBig')) && /work/.test(await page.textContent('#costBig')), `${sz}: the sheet leads with the work cost`);
    // Right now: idle, a model loaded and waiting, loading, working.
    const liveIs = async (state, re, what) => { await page.evaluate(() => refreshStatus()); await page.waitForTimeout(150);
      ok(await page.getAttribute('#costLive', 'data-state') === state && re.test(await page.textContent('#costLive')), `${sz}: right now: ${what}`); };
    await liveIs('idle', /^Idle: nothing loaded.*(Nothing loaded|GPU was freed)/, 'idle with nothing loaded says so');
    S.live = { engine: 'llm', ready: true, llm: true, chat_model: 'Test Chat 9B', parked: false };
    await liveIs('loaded', /^Idle: Chat - Test Chat 9B.*not working on anything/, 'a loaded model waiting: "Idle: Chat - <model>"');
    S.live = { engine: 'llm', ready: true, llm: true, chat_model: 'Test Chat 9B', talk: true, parked: false };
    await liveIs('loaded', /^Idle: Chat and Voice - Test Chat 9B/, 'Chat with the voice loaded: "Idle: Chat and Voice - <model>"');
    if (process.env.SHOTS) await page.screenshot({ path: path.join(process.env.SHOTS, `${sz}-cost-loaded.png`) });
    S.live = { engine: 'off', parked: false, switching: { engine: 'image', stage: 'engine', elapsed: 3 } };
    await liveIs('loading', /^Loading Model: Studio image model/, 'loading a model: "Loading Model: <model>"');
    S.live = { engine: 'music', ready: true, busy: 1, parked: false, running: [{ id: 't1', kind: 'music', title: 'x' }] };
    await liveIs('working', /^Running: Making a song - /, 'a job running: "Running: <job> - <model>"');
    S.live = { engine: 'llm', ready: true, llm: true, chat_model: 'Test Chat 9B', answering: 1, parked: false };
    await liveIs('working', /^Running: Answering in Chat - Test Chat 9B/, 'a chat answer being written counts as working');
    if (process.env.SHOTS) await page.screenshot({ path: path.join(process.env.SHOTS, `${sz}-cost-working.png`) });
    S.live = null; await page.evaluate(() => refreshStatus());
    await page.click('#costRate summary'); await page.waitForTimeout(200);
    ok(await page.inputValue('#ratePrice') === '20' && !(await page.$('#rateSupply')) && !(await page.$('#rateDelivery')), `${sz}: one price box, no supply or delivery`);
    await shot('work');
    await page.fill('#ratePrice', '30'); await page.click('#rateSave'); await page.waitForTimeout(300);
    ok(JSON.stringify(S.sent.at(-1)) === '{"price_c":30}' && /3\.00¢/.test(await page.textContent('#costBig')), `${sz}: a new price is saved and re-prices the total`);
    await page.click('#costCount button[data-c="all"]'); await page.waitForTimeout(600);
    ok(JSON.stringify(S.sent.at(-1)) === '{"count":"all"}' && /12\.0¢/.test(await page.textContent('#costBig')) && /while/.test(await page.textContent('#costBig')), `${sz}: "All the time it runs" leads with work and idle together`);
    ok(await page.getAttribute('#costCount button[data-c="all"]', 'aria-pressed') === 'true', `${sz}: and shows as picked`);
    ok(await page.textContent('#costPillVal') === '12.0¢', `${sz}: the button counts all the time too`);
    await shot('all');
    await page.locator('#costRate .toggle').click(); await page.waitForTimeout(600);
    ok(JSON.stringify(S.sent.at(-1)) === '{"on":false}' && !(await page.$eval('#costSheet', d => d.open)), `${sz}: switching cost off closes the sheet`);
    ok(await page.isHidden('#costPill'), `${sz}: and hides the cost button`);
    ok(!errs.length, `${sz}: no script errors${errs.length ? ': ' + errs.join(' | ') : ''}`);
    await ctx.close();
  }
  // The engine room measures the graphics card alone: the sheet says so, tells older money apart, and hides what is not counted.
  {
    const c = wh => wh / 1000 * 20, t = { wh: 100, cents: c(100), jobs_wh: 100, jobs_c: c(100), idle_wh: 0, idle_c: 0, old_wh: 40, old_c: c(40), by_kind: { chat: c(60), cad: c(40) } };
    const S = { sent: [], power: { available: true, card: 'GeForce Test', w: 210, gpu_w: 210, gpu_measured: true, doing: 'image' }, rate: { price_c: 20, enabled: true, count: 'work', utility: 'Your electric utility', town: '' } };
    const ctx = await browser.newContext({ viewport: { width: 1400, height: 900 } }); await ctx.route('**/*', gateway(S));
    await ctx.route('**/gw/energy', r => r.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify({ rate: { ...S.rate, total_c: 20, customer_charge: 0, sources: [] }, power: S.power, today: t, week: t, month: t, all: t, since: '2026-12-01' }) }));
    await ctx.route('**/gw/energy/details*', r => r.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify({ studio: [], chats: [], total: t, other: [{ kind: 'cad', label: '', days: 1, wh: 40, cents: c(40), at: 1 }] }) }));
    const page = await ctx.newPage(), errs = []; page.setDefaultTimeout(6000); page.on('pageerror', e => errs.push(e.message));
    await page.goto(ORIGIN + '/'); await page.waitForSelector('#costPill:not([hidden])'); await page.click('#costPill'); await page.waitForTimeout(300);
    const text = await page.textContent('#costBody');
    ok(/the graphics card now/.test(text) && /GeForce Test/.test(text) && /0\.80¢ of it is older and partly estimated/.test(text) && !/wall|smart plug|idle\. Together/.test(text), 'card only: the sheet says what is counted, and what is older');
    ok(/3D models/.test(await page.textContent('#costLegend')), 'card only: 3D models have a name of their own');
    if (process.env.SHOTS) await page.locator('#costSheet').screenshot({ path: path.join(process.env.SHOTS, 'cost-card.png') });
    await page.click('#costDetailsBtn'); await page.click('#costTab button[data-t="other"]'); await page.waitForTimeout(200);
    const rows = await page.textContent('#costRows');
    ok(/3D models/.test(rows) && !/Computer on/.test(rows), 'card only: no line for a computer that sits idle, which is not measured');
    ok(!errs.length, `card only: no script errors${errs.length ? ': ' + errs.join(' | ') : ''}`);
    await ctx.close();
  }
  await browser.close(); console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`); process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
