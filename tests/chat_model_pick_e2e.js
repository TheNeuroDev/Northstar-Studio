// Chat model switcher: the pill next to Think shows the model Chat runs on; opening it lists every downloaded model
// with the running one marked; picking another switches mid-chat (the model reloads while you wait),
// then says "Now using …". Fake gateway, no desktop, no GPU. Desktop + iPhone 13.
//   node tests\chat_model_pick_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)   SHOTS=1 -> tests\shots\chat-model-*.png
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const SHOTS = process.env.SHOTS ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const ORIGIN = 'http://northstar.test';
const GB = 1073741824;

const chat = { id: 'c_test', title: 'Test chat', created: 1, updated: 2, preset: 'default', system: '', temp: 0.7,
  messages: [{ id: 'u0', role: 'user', text: 'Hello', at: 1 }, { id: 'a0', role: 'assistant', text: 'Hi there.', at: 1 }], usage: 100 };

function gateway() {
  let chatModel = 'Model A', chatFile = 'model-a.gguf';   // what /gw/models/use last set
  const codeFile = 'model-a.gguf';                          // Code's model, unchanged
  let useCalls = 0, switchAt = 0, useDelay = 0, useFails = false;
  const STATUS = { engine: 'llm', ready: true, profile: null, image: 'off', llm: true, code: true,
    busy: 0, switching: null, pending: 0, tasks: 0, saved: 0, cost: { today_c: 1, idle_c: 1, w: 80 }, answering: 0, clip: null,
    parked: false, running: [], installed: { fast: true, code: true } };
  return {
    state: () => ({ useCalls, chatModel }), STATUS,
    slowUse: ms => { useDelay = ms; }, failUse: on => { useFails = on; },
    route: async r => {
      const p = new URL(r.request().url()).pathname;
      const json = o => r.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(o) });
      const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;
      if (file) return r.fulfill({ status: 200, body: fs.readFileSync(path.join(WEB, file)), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.html') ? 'text/html' : 'application/json' });
      if (p === '/gw/ui.js') return r.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = {};' });
      if (p === '/gw/status') {
        if (switchAt) STATUS.switching = { engine: 'llm', profile: null, stage: Date.now() - switchAt > 1500 ? 'done' : 'engine', elapsed: Math.round((Date.now() - switchAt) / 1000), error: null };
        return json(Object.assign({}, STATUS, { chat_model: chatModel, code_model: 'Model A', same_model: chatFile === codeFile }));
      }
      if (p === '/gw/code/models') return json({
        models: [{ file: 'model-a.gguf', name: 'Model A', bytes: 8 * GB, complete: true }, { file: 'model-b.gguf', name: 'Model B', bytes: 20 * GB, complete: true }, { file: 'model-c.gguf', name: 'Model C', bytes: 9 * GB, complete: false }],
        current: codeFile, current_name: 'Model A', chat: chatFile, chat_name: chatModel });
      if (p === '/gw/models/use') {
        const b = JSON.parse(r.request().postData() || '{}');
        if (b.path === 'model-b.gguf') { chatModel = 'Model B'; chatFile = 'model-b.gguf'; } else { chatModel = 'Model A'; chatFile = 'model-a.gguf'; }
        return json({ ok: true, role: 'chat', name: chatModel });
      }
      if (p === '/gw/use') { useCalls++; if (useDelay) await new Promise(f => setTimeout(f, useDelay));
        if (useFails) return r.fulfill({ status: 409, contentType: 'application/json', body: '{"error":"The GPU is busy."}' });
        switchAt = Date.now(); return json({ ok: true, switching: true }); }
      if (p === '/gw/chats') return json({ chats: [{ id: chat.id, title: chat.title, created: 1, updated: 2, count: chat.messages.length }] });
      if (p === '/gw/chats/' + chat.id) return json(chat);
      if (p === '/llm/props') return json({ n_ctx: 131072 });
      if (p === '/gw/memory') return json({ enabled: true, items: [] });
      if (p.startsWith('/gw/') || p.startsWith('/llm/') || p.startsWith('/sdcpp/')) return json({});
      return r.fulfill({ status: 404, body: '' });
    }
  };
}

(async () => {
  const browser = await chromium.launch({ channel: 'msedge' }).catch(() => chromium.launch({}));
  let fails = 0;
  const check = (ok, what) => { console.log((ok ? 'ok   ' : 'FAIL ') + what); if (!ok) fails++; };
  const open = async device => {
    const gw = gateway();
    const ctx = await browser.newContext({ ...device, colorScheme: 'dark' });
    await ctx.addInitScript(() => { localStorage.setItem('northstar.chatOpen', '"c_test"'); localStorage.removeItem('northstar.chatDraft'); });
    await ctx.route('**/*', gw.route);
    const page = await require('./arrive')(ctx.newPage()); const errs = [];
    page.on('pageerror', e => errs.push(String(e).slice(0, 200)));
    await page.goto(ORIGIN + '/#chat', { waitUntil: 'domcontentloaded' });
    // Chat opens on a new chat, so pick the test chat from the list (a drawer on phones, so no real tap).
    await page.waitForSelector('.chat-item', { state: 'attached', timeout: 20000 }); await page.evaluate(() => document.querySelector('.chat-item').click());
    await page.waitForFunction(() => document.querySelectorAll('#msgs .msg').length === 2, { timeout: 20000 });
    await page.waitForTimeout(600);
    return { ctx, page, errs, gw };
  };

  // ---- Desktop ----
  const d = await open({ viewport: { width: 1366, height: 900 } });
  const { page } = d;
  check((await page.textContent('#modelBtnName')).trim() === 'Model A', 'desktop: the pill shows the model Chat runs on');
  await page.click('#modelBtn');
  await page.waitForSelector('#modelPop .model-item');
  const items = await page.$$eval('#modelList .model-item', ns => ns.map(n => ({ name: n.querySelector('.m-name').textContent, cur: n.classList.contains('cur') })));
  check(items.length === 3 && items[0].name === 'Model A' && items[0].cur && !items[1].cur, 'desktop: the popup lists every downloaded model and marks the running one');
  await page.fill('#chatInput', 'a message to send');
  await page.click('#modelList .model-item:nth-child(2)');   // pick Model B
  await page.waitForSelector('#modelPop', { state: 'hidden' });
  check(true, 'desktop: picking a model closes the popup');
  await page.waitForTimeout(1200);   // first status poll lands while the model reloads
  check(/Loading Model B/.test(await page.textContent('.chat-compose .lb-text')), 'desktop: the load bar shows the new model loading');
  await page.waitForFunction(() => document.getElementById('modelBtnName').textContent.trim() === 'Model B', { timeout: 10000 });
  check(true, 'desktop: the pill shows the new model once it is up');
  const toastTxt = await page.textContent('#toasts .toast').catch(() => '');
  check(/Now using Model B/.test(toastTxt || ''), `desktop: it says when the switch lands ("${(toastTxt || '').trim()}")`);
  check((await page.textContent('#chatModel')).includes('Model B'), 'desktop: the top bar chip follows the new model');
  check(!(await page.isDisabled('#sendBtn')), 'desktop: Send is back once the model is up');
  if (SHOTS) await page.screenshot({ path: path.join(SHOTS, 'chat-model-desktop.png') });
  // Re-open: the new model is marked; picking it again changes nothing.
  const before = d.gw.state().useCalls;
  await page.click('#modelBtn');
  await page.waitForSelector('#modelPop .model-item');
  const cur2 = await page.$$eval('#modelList .model-item', ns => ns.map(n => n.classList.contains('cur')));
  check(cur2[1] && !cur2[0], 'desktop: re-opening marks the model that is now running');
  await page.click('#modelList .model-item:nth-child(2)');
  await page.waitForSelector('#modelPop', { state: 'hidden' });
  check(d.gw.state().useCalls === before, 'desktop: picking the running model again does not reload anything');
  const toasts = () => page.$$eval('#toasts .toast', ns => ns.map(n => n.textContent).join(' | '));
  const pick = async n => { await page.click('#modelBtn'); await page.waitForSelector('#modelPop .model-item'); await page.click(`#modelList .model-item:nth-child(${n})`); };
  await page.click('#modelBtn'); await page.waitForSelector('#modelPop .model-item');
  check(await page.isDisabled('#modelList .model-item:nth-child(3)'), 'desktop: a model still downloading cannot be picked');
  await page.click('#modelBtn');
  // An answer being written (here or on another device) is not cut off.
  d.gw.STATUS.answering = 1; await page.evaluate(() => refreshStatus());
  await pick(1); await page.waitForTimeout(300);
  check(d.gw.state().useCalls === before && d.gw.state().chatModel === 'Model B' && /answer/i.test(await toasts()), 'desktop: no switch while an answer is being written, and it says why');
  d.gw.STATUS.answering = 0; await page.evaluate(() => refreshStatus());
  // The desktop refuses the switch: the choice goes back, so the pill never names a model that isn't running.
  d.gw.failUse(true); await pick(1); await page.waitForFunction(() => /GPU is busy/.test(document.body.textContent), null, { timeout: 10000 }).catch(() => {}); await page.waitForTimeout(300);
  check(d.gw.state().chatModel === 'Model B' && /GPU is busy/.test(await toasts()), 'desktop: a refused switch puts the old model back and shows the reason');
  d.gw.failUse(false);
  // A status refresh between the two requests still says "ready" for the old model: too early to say "Now using".
  d.gw.slowUse(1000); await pick(1); await page.waitForTimeout(400); await page.evaluate(() => refreshStatus()); await page.waitForTimeout(200);
  check(!/Now using Model A/.test(await toasts()), 'desktop: "Now using" is not said before the new model is loading');
  await page.waitForFunction(() => /Now using Model A/.test(document.getElementById('toasts').textContent), { timeout: 10000 }).catch(() => {});
  check(/Now using Model A/.test(await toasts()), 'desktop: "Now using" is said once it is up');
  check(d.errs.length === 0, `desktop: no script errors${d.errs.length ? ' (' + d.errs[0] + ')' : ''}`);
  await d.ctx.close();

  // ---- Phone ----
  const ph = await open(devices['iPhone 13']);
  const pp = ph.page;
  const fits = await pp.evaluate(() => { const r = document.getElementById('modelBtn').getBoundingClientRect(); return r.right <= innerWidth && r.width > 0; });
  check(fits, 'phone: the model pill fits in the tools row');
  await pp.tap('#modelBtn');
  await pp.waitForSelector('#modelPop .model-item');
  const popFits = await pp.evaluate(() => { const r = document.getElementById('modelPop').getBoundingClientRect(); return r.left >= 0 && r.right <= innerWidth; });
  check(popFits, 'phone: the model popup stays on screen');
  await pp.tap('#modelList .model-item:nth-child(2)');
  await pp.waitForSelector('#modelPop', { state: 'hidden' });
  await pp.waitForFunction(() => document.getElementById('modelBtnName').textContent.trim() === 'Model B', { timeout: 10000 });
  check(true, 'phone: picking a model switches it and the pill follows');
  if (SHOTS) await pp.screenshot({ path: path.join(SHOTS, 'chat-model-phone.png') });
  check(ph.errs.length === 0, `phone: no script errors${ph.errs.length ? ' (' + ph.errs[0] + ')' : ''}`);
  await ph.ctx.close();

  await browser.close();
  console.log(fails ? `${fails} check(s) failed` : 'all chat model picker checks passed');
  process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });