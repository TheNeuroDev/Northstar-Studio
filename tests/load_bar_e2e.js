// Chat and Code open before their model is loaded, and Code's own model chooser really switches models. No desktop, no
// GPU: this repo's page with a fake gateway; the workspace is a small stand-in for OpenCode's page that runs the REAL
// chooser script (frameModels in desktop\tools\code-gate.js). Desktop and phone.
//   node tests\load_bar_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)   SHOTS=1 -> tests\shots\load-bar-*.png
// Checks: opening either tab stops nothing and loads nothing while Studio has the GPU; an idle GPU loads by itself, not
// after it was freed on purpose; Send loads the model and the message goes out once; "Don't send" keeps the text; running
// Studio work is asked about first; a failed load says so; a pick in Code's chooser loads that file, waits for the
// agent's OK while it works, and holds a message until the model it needs runs; the workspace starts without a model;
// an unreachable desktop still covers Chat; no script errors.
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web'), SHOTS = process.env.SHOTS ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const gate = fs.readFileSync(path.join(__dirname, '..', 'desktop', 'tools', 'code-gate.js'), 'utf8').replace(/\r\n/g, '\n');
const FRAME = /\nfunction frameModels\([^)]*\) \{\n[\s\S]*?\n\}\n/.exec(gate)[0];
const ORIGIN = 'https://northstar.test', WS = ORIGIN + ':8443', LOAD = 1300;
const UI = { parts: { llm: 795e6 }, labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model']], steps: { fast: [4, 12, 8, ''] },
  engines: { voice: 'Test Voice', music: 'Test Music' }, defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast', preloadProfile: 'fast' };
const MODELS = [['model-a', 'Model A'], ['model-b', 'Model B']], nameOf = id => MODELS.find(m => m[0] === id)[1];
// The parts of OpenCode's page the chooser script uses, checked against OpenCode 2.5.1.
const OC = `<!doctype html><meta charset="utf-8"><title>OpenCode</title><body style="background:#fff"><script>(${FRAME.trim()})();</script>
<button data-action="composer-model"><bdi>Northstar</bdi><bdi id="m">Model A</bdi></button><div id="l"></div><div contenteditable="true" id="t">x</div><pre id="out"></pre><script>
let cur = 'model-a'; const names = ${JSON.stringify(Object.fromEntries(MODELS))};
for (const id in names) { const b = document.createElement('button'); b.dataset.optionKey = 'northstar:' + id; b.textContent = names[id]; document.querySelector('#l').append(b);
  b.onclick = () => { cur = id; document.querySelector('#m').textContent = names[id]; localStorage.setItem('opencode.global.dat:model', JSON.stringify({ recent: [{ providerID: 'northstar', modelID: id }] })); }; }
let n = 0; window.sendMsg = async () => { const body = JSON.stringify({ id: 'msg_' + ++n, text: 'hi', metadata: { model: { modelID: cur, providerID: 'northstar' } } }), go = () => fetch('/api/session/ses_demo1/prompt', { method: 'POST', body });
  let r = await go(); if (!r.ok) r = await go();   /* OpenCode tries a refused message twice */ document.querySelector('#out').textContent += r.status + ';'; };
</script>`;
let S;
const reset = o => { S = Object.assign({ engine: 'image', cfg: 'model-a', loaded: '', sw: null, busy: 0, parked: false, ws: true, down: false, fail: false, agent: false, sent: [], prompts: 0, starts: 0, chats: 0 }, o); };
function status() {
  if (S.sw && S.sw.stage === 'engine' && Date.now() - S.sw.t > LOAD) {
    if (S.fail) { S.sw.stage = 'error'; S.sw.error = 'the test model is broken'; S.fail = false; }
    else { S.sw.stage = 'done'; S.engine = S.sw.engine; S.loaded = S.sw.model; }
  }
  const on = ['llm', 'code'].includes(S.engine);
  return { engine: S.engine, ready: S.engine !== 'off', profile: S.engine === 'image' ? 'fast' : null, image: 'off', llm: on, code: S.engine === 'code' && S.ws, ws: S.ws,
    code_id: S.cfg, code_loaded: on && S.loaded === S.cfg, chat_model: 'Chat Model', code_model: nameOf(S.cfg), same_model: false, busy: S.busy,
    switching: S.sw && { engine: S.sw.engine, profile: null, stage: S.sw.stage, elapsed: Math.round((Date.now() - S.sw.t) / 1000), error: S.sw.error || null },
    pending: 0, tasks: 0, saved: 0, cost: { today_c: 1, idle_c: 1, w: 80 }, answering: 0, clip: null, parked: S.parked, running: [], install: S.adding ? { ready: 0, parts: [{ key: 'llm', label: 'Chat', state: 'waiting', text: '', done: 0, total: 0, error: '', again: 'page' }] } : null, installed: { llm: !S.noChat, fast: true, code: true, video: true, voice: true, music: true, edit: true, upscale: true, clip: true } };
}
async function route(r) {
  const q = r.request(), u = new URL(q.url()), p = u.pathname, post = q.method() === 'POST';
  const json = (o, s = 200) => r.fulfill({ status: s, contentType: 'application/json', headers: { 'access-control-allow-origin': ORIGIN, 'access-control-allow-credentials': 'true' }, body: JSON.stringify(o) });
  if (u.origin === WS) {
    if (p === '/__northstar/check') return r.fulfill({ status: 204, headers: { 'access-control-allow-origin': ORIGIN, 'access-control-allow-credentials': 'true' } });
    if (p === '/api/session/active') return json({ data: S.agent ? { ses_other: { type: 'running' } } : {} });
    if (p === '/api/model') return json({ data: MODELS.map(([id, name]) => ({ id, name })) });
    if (p === '/api/session/ses_demo1/prompt') { S.prompts++; S.promptOn = S.loaded; return json({ data: {} }); }
    if (p === '/api/session/ses_demo1/model') { S.fixed = q.postData(); return json({}); }
    if (p === '/api/session/ses_demo1') return json({ data: { id: 'ses_demo1', model: { id: S.gone ? 'northstar-code' : 'model-a', providerID: 'northstar' } } });
    return r.fulfill({ status: 200, contentType: 'text/html', body: OC });
  }
  if (S.down && p.startsWith('/gw/')) return r.abort();
  const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;
  if (file) { const f = path.join(WEB, file); return fs.existsSync(f) ? r.fulfill({ status: 200, body: fs.readFileSync(f), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : 'text/html' }) : r.fulfill({ status: 404, body: '' }); }
  if (p === '/gw/ui.js') return r.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify(UI) + ';' });
  const body = post ? JSON.parse(q.postData() || '{}') : {};
  if (post) S.sent.push({ p, body });
  if (p === '/gw/status') return json(status());
  if (p === '/gw/use') { S.parked = false; if (S.sw && S.sw.stage === 'engine') return json({ ok: true, switching: true }, 202); S.engine = 'off'; S.loaded = ''; S.sw = { engine: body.engine, stage: 'engine', t: Date.now(), model: S.cfg }; return json({ ok: true, switching: true }, 202); }
  if (p === '/gw/install') { S.adding = true; return json({ ok: true, install: status().install }); }
  if (p === '/gw/gallery') return json({ items: [], count: 0 });
  if (p === '/gw/chats') return json({ chats: [] });
  if (p === '/gw/memory') return json({ enabled: true, items: [] });
  if (p === '/gw/code/projects') return json({ root: 'C:\\Northstar\\Code', port: 8443, publicHost: 'northstar.test', projects: [{ name: 'demo', path: 'C:\\Northstar\\Code\\demo', git: false, modified: 1765000000000 }] });
  if (p === '/gw/code/chats') return json({ chats: [{ id: 'ses_demo1', title: 'Demo chat', updated: 1765000000000 }] });
  if (p === '/gw/code/models') return json({ models: MODELS.map(([id, name]) => ({ file: id + '.gguf', id, name, bytes: 2e10, complete: true })), current: S.cfg + '.gguf', chat: 'chat.gguf', chat_name: 'Chat Model' });
  if (p === '/gw/code/tree') return json({ files: [] });
  if (p === '/gw/code/model') { S.cfg = body.gguf.replace('.gguf', ''); return json({ ok: true, current: body.gguf, current_name: nameOf(S.cfg) }); }
  if (p === '/gw/code/settings/start') { S.starts++; setTimeout(() => { S.ws = true; }, 500); return json({ ok: true }, 202); }
  if (p === '/gw/llm/start') { S.chats++; return json({ ok: true }); }
  if (p.startsWith('/gw/llm/stream/')) return r.fulfill({ status: 200, contentType: 'text/event-stream', body: 'data: {"choices":[{"delta":{"content":"Hello back"}}]}\n\ndata: [DONE]\n\n' });
  return json({});
}
(async () => {
  let browser; try { browser = await chromium.launch({ channel: 'msedge' }); } catch { browser = await chromium.launch(); } let fails = 0;
  const ok = (c, t) => { console.log((c ? '  ok   ' : '  FAIL ') + t); if (!c) fails++; };
  async function run(sz, opts) {
    // Each part gets its own page: what one left on the GPU doesn't leak into the next.
    const part = async (o, hash, fn) => {
      reset(o);
      const ctx = await browser.newContext({ ...opts, ignoreHTTPSErrors: true }), page = await require('./arrive')(ctx.newPage()), errs = [];
      page.on('pageerror', e => errs.push(String(e))); await ctx.route('**/*', route);
      await page.goto(ORIGIN + '/'); await page.waitForTimeout(500);
      if (hash) { await page.click(`#views [data-view="${hash}"]`); await page.waitForTimeout(700); }
      const bar = () => page.evaluate(() => [...document.querySelectorAll('.loadbar')].filter(e => e.offsetParent).map(e => e.innerText.replace(/\s+/g, ' ')).join('|'));
      const until = async (f, ms = 6000) => { const t = Date.now(); while (Date.now() - t < ms) { if (await f()) return true; await page.waitForTimeout(100); } return false; };
      const shot = n => SHOTS && page.screenshot({ path: path.join(SHOTS, `load-bar-${sz}-${n}.png`) });
      await fn({ page, bar, until, shot, uses: () => S.sent.filter(x => x.p === '/gw/use').length });
      ok(!errs.length, `${sz}: no script errors ${errs.join(' ').slice(0, 200)}`); await ctx.close();
    };
    await part({}, 'chat', async ({ page, bar, until, shot, uses }) => {
      ok(!uses() && S.engine === 'image' && /Chat Model isn't loaded.*stops Studio/.test(await bar()), `${sz}: Chat opens, Studio keeps the GPU`);
      ok(!(await page.isVisible('#boot')) && await page.isVisible('#chatInput'), `${sz}: nothing covers the page`); await shot('chat');
      await page.fill('#chatInput', 'hello'); await page.click('#sendBtn'); await page.waitForTimeout(300);
      ok(uses() === 1 && !S.chats && /Loading Chat Model.*goes out/.test(await bar()), `${sz}: Send loads the model first`);
      await page.click('.chat-compose .lb-no'); ok(await page.inputValue('#chatInput') === 'hello' && !/goes out/.test(await bar()), `${sz}: Don't send keeps the text`);
      await page.click('#sendBtn');
      ok(await until(() => S.chats === 1) && await until(async () => /Hello back/.test(await page.textContent('#msgs'))), `${sz}: the message goes out when the model is ready`);
      await page.waitForTimeout(1300); ok(S.chats === 1 && !(await bar()) && !(await page.inputValue('#chatInput')), `${sz}: once, and the bar is gone`);
    });
    // Chat was left out in setup: Chat and Code say so and offer it with its size. Nothing is loaded or downloaded before that press.
    await part({ engine: 'off', noChat: true }, 'chat', async ({ page, bar, until, shot }) => {
      const uses = () => S.sent.filter(x => x.p === '/gw/use' && x.body.engine !== 'image').length;   // Studio loads its own model on an idle card
      ok(/Chat isn't added yet.*Add it · 795 MB/.test(await bar()) && !uses(), `${sz}: Chat left out: the bar offers it with its size, and loads nothing (${await bar()})`); await shot('no-chat');
      await page.fill('#chatInput', 'hello'); await page.click('#sendBtn'); await page.waitForTimeout(300);
      ok(!uses() && await page.inputValue('#chatInput') === 'hello' && !S.sent.some(x => x.p === '/gw/install'), `${sz}: a message stays in its box, and nothing is downloaded for it`);
      await page.click('#views [data-view="code"]'); ok(await until(async () => /Code needs Chat's engine/.test(await bar())) && !uses(), `${sz}: Code says that it needs Chat`);
      await page.click('#views [data-view="chat"]'); await page.click('.chat-compose .lb-go');
      ok(await until(() => S.sent.some(x => x.p === '/gw/install' && x.body.key === 'llm')) && await until(async () => /Chat is installed soon/.test(await bar())), `${sz}: Add it starts it, and the bar says so`);
    });
    await part({ busy: 1 }, 'chat', async ({ page, bar, uses, shot }) => {
      await page.click('.chat-compose .lb-go'); ok(!uses() && /still making something/.test(await bar()), `${sz}: running Studio work is asked about first`); await shot('ask');
      await page.click('.chat-compose .lb-no'); ok(!uses() && /isn't loaded/.test(await bar()), `${sz}: Not now stops nothing`);
      S.fail = true; await page.click('.chat-compose .lb-go'); await page.click('.chat-compose .lb-go'); await page.waitForTimeout(LOAD + 1700);
      ok(uses() === 1 && /Couldn't load Chat Model.*Try again/.test(await bar()), `${sz}: a failed load says so`);
      S.down = true; await page.evaluate(async () => { await refreshStatus(); await refreshStatus(); }); ok(await page.isVisible('#boot'), `${sz}: an unreachable desktop covers Chat`);
      S.down = false; await page.evaluate(() => refreshStatus()); ok(!(await page.isVisible('#boot')), `${sz}: and uncovers it when it is back`);
    });
    await part({ busy: 1 }, 'chat', async ({ page, bar, uses }) => {
      await page.fill('#chatInput', 'and then?'); await page.click('#sendBtn'); const asks = /still making something/.test(await bar()), none = !uses();
      S.busy = 0; for (let n = 0; n < 90 && S.chats !== 1; n++) await page.waitForTimeout(100);
      ok(asks && none && uses() === 1 && S.chats === 1 && !S.sent.some(x => x.body.force), `${sz}: once that work has ended, the message goes out without another press`);
    });
    await part({ engine: 'off', parked: true }, 'chat', async ({ uses }) => ok(!uses(), `${sz}: a GPU freed on purpose stays free`));
    await part({ engine: 'llm' }, 'code', async ({ uses }) => ok(!uses(), `${sz}: opening Code leaves Chat's other model running`));
    await part({ engine: 'voice' }, null, async ({ page, uses }) => { S.engine = 'off'; await page.evaluate(() => refreshStatus()); await page.click('#views [data-view="chat"]'); await page.waitForTimeout(900); ok(uses() === 1, `${sz}: an idle GPU loads by itself`); });
    await part({ ws: false, gone: true }, 'code', async ({ page, bar, until, shot, uses }) => {
      ok(!uses() && /Model A isn't loaded/.test(await bar()), `${sz}: Code opens without its model`);
      await page.click('.proj:not(.new)');
      const fr = page.frameLocator('#wsStage iframe'), mark = () => fr.locator('html').getAttribute('data-ns-model');
      await fr.locator('#t').waitFor(); await page.waitForTimeout(900);
      ok(S.starts === 1 && !uses(), `${sz}: the workspace starts without a model`);
      ok(/"model-a"/.test(S.fixed || ''), `${sz}: a chat whose model is gone moves to the current one`); await shot('code');
      await fr.locator('[data-option-key="northstar:model-b"]').click();
      ok(await until(() => uses() === 1) && S.cfg === 'model-b' && await until(async () => await mark() === 'loading'), `${sz}: a pick loads that model, with a loading circle`); await shot('pick');
      const send = () => fr.locator('body').evaluate(() => { window.sendMsg(); });
      await send(); await page.waitForTimeout(200); ok(!S.prompts, `${sz}: a message waits for it`);
      ok(await until(() => S.prompts === 1) && S.promptOn === 'model-b' && await until(async () => await mark() === 'ready'), `${sz}: it goes out on the picked model, with a check mark`);
      const before = uses(); S.agent = true; await fr.locator('[data-option-key="northstar:model-a"]').click(); await page.waitForTimeout(500);
      ok(uses() === before && /agent is still working/.test(await bar()), `${sz}: a pick while the agent works asks first`);
      await page.click('.code-ws .lb-no'); ok(S.cfg === 'model-b' && !(await bar()), `${sz}: Not now changes nothing`);
      await send(); ok(await until(async () => /agent is still working/.test(await bar())), `${sz}: a message for the other model asks too`);
      await page.click('.code-ws .lb-no'); ok(await until(async () => /400;/.test(await fr.locator('#out').textContent())) && S.prompts === 1 && !(await bar()), `${sz}: Not now gives the message back, asked once`);
    });
  }
  await run('desktop', { viewport: { width: 1360, height: 860 } });
  await run('phone', { ...devices['iPhone 13'] });
  await browser.close(); console.log(fails ? `load_bar_e2e: ${fails} failed` : 'load_bar_e2e: all passed'); process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
