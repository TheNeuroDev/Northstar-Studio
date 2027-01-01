// A streaming answer must not redraw on every token: each redraw parses the whole message, so a phone stutters.
// Real little server that streams 100 tokens in 2.5 s; counts how often the answer is redrawn. Desktop + phone size.
//   node tests\chat_stream_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), http = require('http'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const STATUS = { engine: 'llm', ready: true, image: 'off', llm: true, code: true, chat_model: 'Test', code_model: 'Test', same_model: true, busy: 0,
  switching: null, pending: 0, tasks: 0, saved: 0, cost: { today_c: 1, idle_c: 1, w: 80 }, answering: 0, clip: null, parked: false, running: [], installed: { code: true } };
const TYPES = { html: 'text/html', js: 'text/javascript', css: 'text/css', webmanifest: 'application/json' };
const server = http.createServer((req, res) => {
  const p = new URL(req.url, 'http://x').pathname, json = o => { res.writeHead(200, { 'content-type': 'application/json' }); res.end(JSON.stringify(o)); };
  const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;
  if (file) { res.writeHead(200, { 'content-type': TYPES[file.split('.').pop()] }); return res.end(fs.readFileSync(path.join(WEB, file))); }
  if (p === '/gw/ui.js') { res.writeHead(200, { 'content-type': 'text/javascript' }); return res.end('window.NORTHSTAR_UI = {};'); }
  if (p === '/gw/status') return json(STATUS);
  if (p === '/gw/chats') return json({ chats: [] });
  if (p === '/gw/memory') return json({ enabled: true, items: [] });
  if (p.startsWith('/gw/llm/stream/')) {
    res.writeHead(200, { 'content-type': 'text/event-stream' });
    let i = 0;
    const t = setInterval(() => {
      if (i < 100) return res.write(`data: ${JSON.stringify({ choices: [{ delta: { content: `word${i++} ` } }] })}\n\n`);
      clearInterval(t); res.end('data: [DONE]\n\n');
    }, 25);
    return;
  }
  json({ ok: true });
});
(async () => {
  let fails = 0; const check = (ok, what) => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); if (!ok) fails++; };
  await new Promise(r => server.listen(0, '127.0.0.1', r));
  const url = `http://127.0.0.1:${server.address().port}/#chat`;
  let browser; try { browser = await chromium.launch({ channel: 'msedge' }); } catch { browser = await chromium.launch(); }
  for (const [name, opts] of [['desktop', { viewport: { width: 1400, height: 900 } }], ['phone', devices['iPhone 13']]]) {
    const { defaultBrowserType, ...o } = opts;
    const page = await require('./arrive')((await browser.newContext(o)).newPage());
    await page.goto(url);
    await page.addStyleTag({ content: '.ambient { display: none !important }' });   // no blurred background: without a GPU it alone holds the page under 25 frames a second
    await page.fill('#chatInput', 'hello');
    await page.waitForFunction(() => !document.querySelector('#sendBtn').disabled);
    await page.evaluate(() => {
      window.draws = 0;
      new MutationObserver(ms => { if (ms.some(m => [...m.addedNodes].some(n => n.querySelector && (n.matches('.body.md') || n.querySelector('.body.md'))))) window.draws++; }).observe(document.querySelector('#chatView'), { childList: true, subtree: true });
    });
    await page.click('#sendBtn');
    await page.waitForFunction(() => /word50 /.test(document.querySelector('#chatView').innerText), null, { timeout: 15000 });
    check(true, `${name}: the answer shows while it streams`);
    await page.waitForFunction(() => /word99/.test(document.querySelector('#chatView').innerText) && !document.querySelector('.caret'), null, { timeout: 15000 });
    const n = await page.evaluate(() => window.draws);
    check(n >= 5 && n <= 25, `${name}: ${n} redraws for 100 tokens (25 at most)`);
    await page.waitForTimeout(400);
    check(await page.evaluate(() => !document.querySelector('.caret') && /word99/.test(document.querySelector('#chatView').innerText)), `${name}: the finished answer stays complete`);
  }
  await browser.close(); server.close();
  if (fails) { console.log(fails + ' failed'); process.exit(1); }
  console.log('all ok');
})().catch(e => { console.error(e); process.exit(1); });
