// A running job is never stopped unless the person says so: Voice or Music while a picture is made waits ("Waiting for the
// GPU."), starts by itself when the picture is done, and only "Run now instead" takes the GPU. Chat asks before it loads.
// It also starts with the page in the background (another tab or window), and a phone that was locked starts it when it is
// opened again; the notice says so there. A message that waits for its model goes out in the background too.
// Fake gateway with one GPU, no desktop:   node tests\gpu_wait_e2e.js   SHOTS=1 -> tests\shots\wait-*.png
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const SHOTS = process.env.SHOTS ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const UI = { labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model']], steps: { fast: [4, 12, 8, ''] }, engines: { voice: 'Test Voice', music: 'Test Music' },
  defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast', preloadProfile: 'fast' };
const WAV = Buffer.concat([Buffer.from('RIFF$\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\0\0\0\0', 'latin1')]);

// One GPU with a picture on it. G.picture: 'making' | 'done' | 'lost'. It answers /gw/use the way gw\routes.ps1 does
// (tests\gpu_busy_test.ps1 checks that side); G.asks keeps what the page asked for.
function gateway(G) {
  return async route => {
    const u = new URL(route.request().url()), p = u.pathname, m = route.request().method();
    const json = (o, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(o) });
    const seen = () => G.picture === 'making' && !G.late;   // late: the page's status is from before the picture started
    const status = () => ({ engine: G.engine, ready: !G.slow, profile: G.engine === 'image' ? (Date.now() < G.oldUntil ? 'before' : 'fast') : null, image: 'off', llm: G.engine === 'llm', code: false, code_ready: true,
      chat_model: 'Test Chat', code_model: 'Test Chat', same_model: true, busy: seen() ? 1 : 0, switching: G.slow && G.engine !== 'llm' ? { engine: G.engine, profile: 'fast', stage: 'loading', elapsed: 3 } : G.slow && G.engine === 'llm' ? { engine: 'llm', profile: null, stage: 'loading', elapsed: 3 } : null, pending: 0, tasks: 0, saved: 0, answering: 0, clip: null, parked: false,
      cost: { today_c: 1, idle_c: 1, w: 80 }, running: seen() ? [{ id: 'other1', kind: 'img_gen', mode: 'image', title: 'a picture from another device' }] : [],
      installed: { music: true, quality: true, edit: true, image: true, video: true, voice: true, fast: true, code: true, chat: true } });
    const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;
    if (file && fs.existsSync(path.join(WEB, file))) return route.fulfill({ status: 200, body: fs.readFileSync(path.join(WEB, file)), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.html') ? 'text/html' : 'application/json' });
    if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify(UI) + ';' });
    if (p === '/gw/status') return json(status());
    if (p === '/gw/use' && m === 'POST') {
      const b = JSON.parse(route.request().postData() || '{}'); G.asks.push(b);
      if (b.engine === G.engine) return json({ ok: true, ready: true });
      if (G.picture === 'making') { if (!b.force) return json({ error: 'media-busy', status: status() }, 409); G.picture = 'lost'; }
      G.engine = b.engine; return json({ ok: true, switching: true }, 202);
    }
    if (p === '/sdcpp/v1/img_gen') { G.made.push(p); return json({ id: 'mine1', status: 'queued' }, 202); }
    if (p === '/gw/voice/tts' || p === '/gw/music') { G.made.push(p); return json({ id: 'mine1', task: 'mine1', status: 'running' }, 202); }
    if (p.startsWith('/gw/task/')) return json({ status: 'running', kind: 'voice' });
    if (p.startsWith('/sdcpp/v1/jobs/')) return json({ id: 'other1', status: G.picture === 'making' ? 'generating' : 'completed' });
    if (p === '/gw/llm/start') { G.sent = (G.sent || 0) + 1; return json({ error: 'test ends here' }, 400); }
    if (p === '/gw/gallery') return json({ items: [], count: 0 });
    if (p === '/gw/chats') return json({ chats: [] });
    if (p === '/gw/memory') return json({ enabled: true, items: [] });
    if (p === '/gw/code/projects') return json({ projects: [], publicHost: 'northstar.test' });
    if (p === '/gw/voice/voices') return json({ voices: [] });
    if (/\.wav$/.test(p)) return route.fulfill({ status: 200, contentType: 'audio/wav', body: WAV });
    if (p.startsWith('/gw/') || p.startsWith('/llm/') || p.startsWith('/sdcpp/')) return m === 'GET' ? json({}) : json({ ok: true });
    return route.fulfill({ status: 404, body: '' });
  };
}

(async () => {
  const opts = { headless: true };
  let browser; try { browser = await chromium.launch({ ...opts, channel: 'msedge' }); } catch { browser = await chromium.launch(opts); }
  const sizes = { phone: { ...devices['iPhone 13'] }, desktop: { viewport: { width: 1440, height: 900 } } };
  let fails = 0, runs = 0;
  const until = async f => { for (let k = 0; k < 60 && !f(); k++) await new Promise(r => setTimeout(r, 250)); };
  const check = (name, ok, got) => { runs++; if (!ok) fails++; console.log(`${ok ? 'ok  ' : 'FAIL'} ${name}${ok || got === undefined ? '' : ' -> ' + JSON.stringify(got)}`); };
  await Promise.all(Object.entries(sizes).filter(([k]) => !process.env.ONLY || k === process.env.ONLY).map(async ([sz, dev]) => {
    const open = async (view = '') => {
      const G = { engine: 'image', picture: 'making', asks: [], made: [] };
      const ctx = await browser.newContext({ ...dev, colorScheme: 'dark', reducedMotion: 'reduce' }); await ctx.route('**/*', gateway(G));
      const page = await require('./arrive')(ctx.newPage()); const errs = []; page.on('pageerror', e => errs.push(String(e).slice(0, 200)));
      await page.goto('http://northstar.test/' + view, { waitUntil: 'domcontentloaded' });
      await page.waitForFunction(() => !document.querySelector('#splash')?.offsetParent, null, { timeout: 12000 }).catch(() => {}); await page.waitForTimeout(800);
      return { G, ctx, page, errs };
    };
    const go = async (page, mode) => {
      await page.click(`#modes button[data-mode="${mode}"]`); await page.waitForTimeout(250);
      await page.fill({ voice: '#voiceText', music: '#musicPrompt' }[mode], 'Hello there.'); await page.click('#goBtn');
      await page.waitForFunction(() => document.querySelector('#sleep.on') && document.querySelector('#sleepTitle').textContent.startsWith('Waiting'), null, { timeout: 10000 }).catch(() => {});   // a slow computer draws it later
    };
    const card = page => page.evaluate(() => { const s = document.querySelector('#sleep.on'); return s ? { title: document.querySelector('#sleepTitle').textContent, text: document.querySelector('.sleep-card').innerText.replace(/\s+/g, ' '), go: document.querySelector('#wakeLabel').textContent } : null; });
    for (const mode of ['voice', 'music']) {
      const { G, ctx, page, errs } = await open(); await go(page, mode); const c = await card(page), n = `${sz} ${mode}`;
      if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `wait-${sz}-${mode}.png`) });
      check(`${n}: waits while a picture is made, and says so`, !!c && c.title === 'Waiting for the GPU.' && /A picture is still being made/.test(c.text) && c.go === 'Run now instead', c);
      await page.evaluate(() => { window.blinks = 0; new MutationObserver(() => { if (!document.querySelector('#sleep.on')) window.blinks++; }).observe(document.querySelector('#sleep'), { attributes: true }); });
      await until(() => G.asks.length > 1); await page.waitForTimeout(1500);   // the running picture reports its progress about once a second
      check(`${n}: the notice stays while the picture reports its progress`, await page.evaluate(() => window.blinks === 0 && !!document.querySelector('#sleep.on')), await page.evaluate(() => window.blinks));
      check(`${n}: asks again by itself, never with force; the picture goes on`, G.asks.length > 1 && G.asks.every(a => !a.force) && G.picture === 'making' && !G.made.length, G);
      G.picture = 'done'; await until(() => G.made.length); await page.waitForTimeout(500);
      check(`${n}: starts by itself when the picture is done, once`, G.engine === mode && G.made.length === 1, G);
      check(`${n}: no script errors`, !errs.length, errs); await ctx.close();
    }
    const hide = (page, on) => page.evaluate(h => { Object.defineProperty(document, 'hidden', { value: h, configurable: true }); Object.defineProperty(document, 'visibilityState', { value: h ? 'hidden' : 'visible', configurable: true }); document.dispatchEvent(new Event('visibilitychange')); }, on);
    for (const mode of ['voice', 'music']) {
      const { G, ctx, page } = await open(); await go(page, mode); const c = await card(page);
      await hide(page, true); await page.waitForTimeout(1200); G.picture = 'done'; const t0 = Date.now(); await until(() => G.made.length || Date.now() - t0 > 8000);
      check(`${sz} ${mode}: starts on time with the page in the background`, G.engine === mode && G.made.length === 1, G);
      check(`${sz} ${mode}: ${sz === 'phone' ? 'the notice says that a locked phone holds it up' : 'nothing about phones on a computer'}`, sz === 'phone' ? /phone[^.]*locked[^.]*when you come back/.test(c.text) : !/phone/.test(c.text), c.text); await ctx.close();
    }
    if (sz === 'phone') {   // locked: iOS and Android stop the page itself, so nothing in it can start a job
      const { G, ctx, page } = await open(); await go(page, 'voice'); const cdp = await ctx.newCDPSession(page);
      await hide(page, true); await cdp.send('Debugger.enable'); await cdp.send('Debugger.pause'); G.picture = 'done'; await new Promise(r => setTimeout(r, 4000)); const locked = G.made.length;
      await cdp.send('Debugger.disable'); await hide(page, false); const t0 = Date.now(); await until(() => G.made.length || Date.now() - t0 > 6000);
      check(`${sz}: locked while it waits: starts as soon as the phone is opened (${Date.now() - t0} ms)`, !locked && G.made.length === 1, G); await ctx.close();
    }
    {
      const { G, ctx, page } = await open('#chat'); G.picture = 'done'; G.engine = 'off'; G.slow = true; await page.waitForTimeout(4500);
      await page.fill('#chatInput', 'Hello there.'); await page.click('#sendBtn'); await page.waitForTimeout(600); const before = G.sent; await hide(page, true); await page.waitForTimeout(1200); G.slow = false; const t0 = Date.now(); await until(() => G.sent || Date.now() - t0 > 8000);
      check(`${sz}: a message that waits for its model goes out in the background`, !before && G.sent > 0, G); await ctx.close();
    }
    {
      const { G, ctx, page } = await open(); await go(page, 'voice'); await page.click('#wakeBtn').catch(() => {}); await until(() => G.made.length); await page.waitForTimeout(500);
      check(`${sz}: "Run now instead" takes the GPU and runs`, G.asks.some(a => a.force) && G.picture === 'lost' && G.made.length === 1, G); await ctx.close();
    }
    {
      const { G, ctx, page } = await open(); await go(page, 'voice'); await page.click('#sleepCancel').catch(() => {}); await page.waitForTimeout(300);
      const said = await page.evaluate(() => document.body.innerText.includes('The other job goes on.')), before = G.asks.length; await page.waitForTimeout(3500);
      check(`${sz}: Cancel drops the new job, the picture goes on`, said && G.asks.length === before && G.picture === 'making' && !G.made.length, { said, before, G }); await ctx.close();
    }
    {   // Today's gateway names the picture model of before for up to 3 seconds after another one was loaded: that is no lost turn.
      const { G, ctx, page } = await open(); G.picture = 'done'; G.engine = 'llm'; await page.waitForTimeout(4500);
      await page.evaluate(() => { window.said = []; setInterval(() => { const t = document.querySelector('#sleep.on') && document.querySelector('.sleep-card').innerText; if (/Couldn.t|needed the graphics/.test(t || '')) window.said.push(t); }, 100); });
      G.slow = true; await page.fill('#imgPrompt', 'a lighthouse'); await page.click('#goBtn'); await until(() => G.asks.length); await page.waitForTimeout(4500);
      G.oldUntil = Date.now() + 2800; G.slow = false; await until(() => G.made.length); const said = await page.evaluate(() => window.said);
      check(`${sz}: from Chat to another picture model: no false "couldn't load", and it is made`, !said.length && G.made.length === 1, { said, G }); await ctx.close();
    }
    {
      const { G, ctx, page } = await open(); G.late = true; await page.waitForTimeout(3000);
      await page.evaluate(() => document.querySelector('[data-view="chat"]').click()); await page.waitForTimeout(500);
      await page.evaluate(() => [...document.querySelectorAll('button')].find(b => b.offsetParent && b.textContent.trim() === 'Load now')?.click()); await page.waitForTimeout(1200);
      const t = await page.evaluate(() => document.body.innerText.replace(/\s+/g, ' '));
      if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `wait-${sz}-chat.png`) });
      check(`${sz}: Chat asks before it stops the picture`, G.picture === 'making' && G.asks.every(a => !a.force) && /Studio is still making something/.test(t) && /Stop it and load/.test(t), { G, t: t.slice(0, 300) });
      await ctx.close();
    }
  }));
  await browser.close();
  console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`);
  process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
