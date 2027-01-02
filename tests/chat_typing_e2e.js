// Chat typing on phones: typing in the message box must not get slower as the chat gets longer (it once did: every
// keystroke re-laid out the whole chat, so long chats froze the page on a phone), the box stops growing at about
// 5 lines on phones and scrolls inside, the answer above stays in view while typing, and "Latest" sits above the box.
// Fake gateway with a generated chat, no desktop, no GPU. CPU slowed 4x to be closer to a phone.
//   node tests\chat_typing_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)   SHOTS=1 -> tests\shots\chat-typing-*.png
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const SHOTS = process.env.SHOTS ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const ORIGIN = 'http://northstar.test';
const STATUS = { engine: 'llm', ready: true, profile: null, image: 'off', llm: true, code: true, chat_model: 'Test Chat', code_model: 'Test Chat',
  same_model: true, busy: 0, switching: null, pending: 0, tasks: 0, saved: 0, cost: { today_c: 1, idle_c: 1, w: 80 }, answering: 0, clip: null,
  parked: false, running: [], installed: { fast: true, code: true } };
// A generic answer with the parts that cost the most to lay out: headings, lists, a table, code blocks.
const part = k => `## Part ${k}\n\nSome text with **bold**, *italic*, \`code\` and a [link](https://example.com).\n\n- first point\n- second point with more words\n- third point\n\n| a | b | c |\n|---|---|---|\n| 1 | 2 | 3 |\n\n\`\`\`js\nconst x = ${k};\nfor (let i = 0; i < 10; i++) console.log(i);\n\`\`\`\n`;
const mkChat = n => {
  const messages = [];
  for (let i = 0; i < n; i++) {
    messages.push({ id: 'u' + i, role: 'user', text: `Question ${i}: ` + 'lorem ipsum dolor '.repeat(6), at: 1 });
    messages.push({ id: 'a' + i, role: 'assistant', text: [0, 1, 2, 3, 4, 5].map(part).join('\n') + `\nEND-OF-ANSWER-${i}`, reasoning: 'step '.repeat(150), thinkMs: 3000, at: 1 });
  }
  return { id: 'c_test', title: 'Test chat', created: 1, updated: 2, preset: 'default', system: '', temp: 0.7, messages, usage: 20000 };
};

function gateway(chat) {
  return async route => {
    const p = new URL(route.request().url()).pathname;
    const json = o => route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(o) });
    const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;   // any page file, like the gateway
    if (file) return route.fulfill({ status: 200, body: fs.readFileSync(path.join(WEB, file)), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.html') ? 'text/html' : 'application/json' });
    if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = {};' });
    if (p === '/gw/status') return json(STATUS);
    if (p === '/gw/chats') return json({ chats: [{ id: chat.id, title: chat.title, created: 1, updated: 2, count: chat.messages.length }] });
    if (p === '/gw/chats/' + chat.id) return json(chat);
    if (p === '/llm/props') return json({ n_ctx: 131072 });
    if (p === '/gw/memory') return json({ enabled: true, items: [] });
    if (p.startsWith('/gw/') || p.startsWith('/llm/') || p.startsWith('/sdcpp/')) return json({});
    return route.fulfill({ status: 404, body: '' });
  };
}

(async () => {
  const opts = {};
  let browser; try { browser = await chromium.launch({ ...opts, channel: 'msedge' }); } catch { browser = await chromium.launch(opts); }
  let fails = 0;
  const check = (ok, what) => { console.log((ok ? 'ok   ' : 'FAIL ') + what); if (!ok) fails++; };
  const open = async (n, device = devices['iPhone 13']) => {
    const chat = mkChat(n);
    const ctx = await browser.newContext({ ...device, colorScheme: 'dark' });
    await ctx.addInitScript(() => { localStorage.setItem('northstar.chatOpen', '"c_test"'); localStorage.removeItem('northstar.chatDraft'); });
    await ctx.route('**/*', gateway(chat));
    const page = await require('./arrive')(ctx.newPage()); const errs = [];
    page.on('pageerror', e => errs.push(String(e).slice(0, 200)));
    await page.goto(ORIGIN + '/#chat', { waitUntil: 'domcontentloaded' });
    // Chat opens on a new chat, so pick the test chat from the list (a drawer on phones, so no real tap).
    await page.waitForSelector('.chat-item', { state: 'attached', timeout: 20000 }); await page.evaluate(() => document.querySelector('.chat-item').click());
    await page.waitForFunction(k => document.querySelectorAll('#msgs .msg').length === k, n * 2, { timeout: 20000 });
    await page.waitForTimeout(800);
    return { ctx, page, errs };
  };
  const perKey = async page => {
    const cdp = await page.context().newCDPSession(page); await cdp.send('Emulation.setCPUThrottlingRate', { rate: 4 });
    await page.tap('#chatInput');
    const t = [];
    for (let k = 0; k < 24; k++) { const s = Date.now(); await page.keyboard.type('a'); await page.evaluate(() => new Promise(r => requestAnimationFrame(() => r()))); t.push(Date.now() - s); }
    await cdp.send('Emulation.setCPUThrottlingRate', { rate: 1 });
    t.sort((a, b) => a - b); return t[12];
  };

  // 1. Typing cost doesn't grow with the length of the chat.
  const short = await open(10); const tShort = await perKey(short.page); await short.ctx.close();
  const long = await open(300); const tLong = await perKey(long.page);
  // (Ten runs on GitHub, main's among them: 79 to 125 ms in the long one, and 32 to 62 in the short one, which a fast machine pushes under 3 times. Laid out as a whole it took 4 times as long and more.)
  check(tLong < Math.max(3 * tShort, tShort + 100), `phone: a key takes about as long in a 600-message chat (${tLong} ms) as in a 20-message one (${tShort} ms)`);
  check(long.errs.length === 0, `phone: no script errors${long.errs.length ? ' (' + long.errs[0] + ')' : ''}`);

  // 2. Opening the chat lands at its end, even though off-screen messages are skipped.
  const { page } = long;
  const atEnd = () => page.evaluate(() => { const t = document.getElementById('thread'); return t.scrollHeight - t.scrollTop - t.clientHeight < 4; });
  await page.evaluate(() => document.getElementById('chatInput').blur());
  // Every message keeps its real height while skipped, so the chat's length doesn't change while scrolling through it.
  const steady = await page.evaluate(async () => {
    const t = document.getElementById('thread'), h0 = t.scrollHeight, f = () => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
    let worst = 0; for (let y = t.scrollHeight; y > 0; y -= t.clientHeight * 3) { t.scrollTop = y; await f(); worst = Math.max(worst, Math.abs(t.scrollHeight - h0)); }
    const sized = [...document.querySelectorAll('#msgs .msg')].every(n => /\d+px/.test(n.style.containIntrinsicSize));
    return { worst, sized, skim: document.getElementById('msgs').classList.contains('skim') };
  });
  check(steady.skim, 'phone: off-screen messages are skipped once the chat is laid out');
  check(steady.sized, 'phone: every message keeps its measured height as its stand-in size (not left to the browser to remember)');
  check(steady.worst < 5, `phone: the chat's length stays the same while scrolling through it (moved ${steady.worst} px)`);
  await page.evaluate(() => { const t = document.getElementById('thread'); t.scrollTop = t.scrollHeight; }); await page.waitForTimeout(300);
  check(await page.isVisible('text=END-OF-ANSWER-299'), 'phone: the last answer is in view at the end of the chat');

  // 3. The box stops growing at about 5 lines and the text scrolls inside it; the answer above stays in view.
  await page.tap('#chatInput');
  await page.keyboard.type('line one of a long message\n'.repeat(12));
  await page.waitForTimeout(200);
  const box = await page.evaluate(() => { const i = document.getElementById('chatInput'), r = i.getBoundingClientRect(); return { h: r.height, top: r.top, sh: i.scrollHeight, ch: i.clientHeight }; });
  check(box.h <= 141 && box.h >= 120, `phone: the message box stops at about 5 lines (${Math.round(box.h)} px)`);
  check(box.sh > box.ch + 50, 'phone: longer text scrolls inside the box');
  const reply = await page.evaluate(top => { const b = [...document.querySelectorAll('#msgs .msg.assistant .body')].pop(), r = b.getBoundingClientRect(); return { bottom: r.bottom, visible: r.bottom > 0 && r.top < top }; }, box.top);
  check(reply.visible, 'phone: the end of the last answer stays in view above the box while typing');
  check(await atEnd(), 'phone: the chat stays at its end while the box grows');
  if (SHOTS) await page.screenshot({ path: path.join(SHOTS, 'chat-typing-phone-long-text.png') });

  // 4. "Latest" shows when scrolled up, sits just above the box (not over the typed text), and goes back to the end.
  await page.evaluate(() => { const t = document.getElementById('thread'); t.scrollTop = t.scrollHeight / 2; t.dispatchEvent(new Event('scroll')); });
  await page.waitForTimeout(200);
  const j = await page.evaluate(() => { const b = document.getElementById('jumpBtn').getBoundingClientRect(), w = document.querySelector('.chat-box').getBoundingClientRect(); return { shown: b.height > 0, gap: w.top - b.bottom }; });
  check(j.shown, 'phone: "Latest" shows when scrolled up');
  check(j.gap >= 0 && j.gap <= 24, `phone: "Latest" sits just above the message box (gap ${Math.round(j.gap)} px)`);
  if (SHOTS) await page.screenshot({ path: path.join(SHOTS, 'chat-typing-phone-latest.png') });
  await page.tap('#jumpBtn'); await page.waitForTimeout(2000);
  check(await atEnd(), 'phone: "Latest" scrolls all the way to the end');
  await long.ctx.close();

  // 5. Desktop: the box keeps its larger limit and "Latest" sits above it too.
  const d = await open(40, { viewport: { width: 1366, height: 900 } });
  await d.page.click('#chatInput'); for (let k = 0; k < 20; k++) { await d.page.keyboard.type('line'); await d.page.keyboard.press('Shift+Enter'); } await d.page.waitForTimeout(200);
  const dh = await d.page.evaluate(() => document.getElementById('chatInput').getBoundingClientRect().height);
  check(dh > 200 && dh <= 261, `desktop: the message box grows up to its desktop limit (${Math.round(dh)} px)`);
  await d.page.evaluate(() => { const t = document.getElementById('thread'); t.scrollTop = 0; t.dispatchEvent(new Event('scroll')); }); await d.page.waitForTimeout(200);
  const dj = await d.page.evaluate(() => { const b = document.getElementById('jumpBtn').getBoundingClientRect(), w = document.querySelector('.chat-box').getBoundingClientRect(); return w.top - b.bottom; });
  check(dj >= 0 && dj <= 24, `desktop: "Latest" sits just above the message box (gap ${Math.round(dj)} px)`);
  if (SHOTS) await d.page.screenshot({ path: path.join(SHOTS, 'chat-typing-desktop.png') });
  await browser.close();
  console.log(fails ? `${fails} check(s) failed` : 'all chat typing checks passed');
  process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
