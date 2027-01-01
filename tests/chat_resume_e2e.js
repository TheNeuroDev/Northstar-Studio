// Chat answers survive a dropped connection (2026-12-01), at phone size. Needs a running chat model.
// Run where playwright-core is installed:  NORTHSTAR_URL=... node chat_resume_e2e.js
//  1. connection lost for 6 s mid-answer: the answer finishes, no "Load failed";  2. page reloaded mid-answer: same;
//  3. Stop works;  4. U+2028 in a list line does not freeze md().
const { chromium, devices } = require('playwright-core');
const URL = process.env.NORTHSTAR_URL || 'http://127.0.0.1:1240/';
const log = m => console.log(`${new Date().toTimeString().slice(0, 8)} ${m}`);
(async () => {
  const browser = await chromium.launch({ channel: 'msedge' });
  const ctx = await browser.newContext({ ...devices['iPhone 13'], colorScheme: 'dark' });
  const page = await require('./arrive')(ctx.newPage()); const errs = [];
  page.on('pageerror', e => errs.push(String(e)));
  // iOS-style outage: every open stream fails with "Load failed", and so does each new request for a while.
  await page.addInitScript(() => {
    const real = window.fetch.bind(window); let until = 0; const live = new Set(); window.__cuts = 0;
    window.__cut = ms => { until = Date.now() + ms; for (const f of live) f(); };
    window.fetch = async (u, o) => {
      if (!String(u).includes('/gw/llm/')) return real(u, o);
      if (Date.now() < until) throw new TypeError('Load failed');
      const r = await real(u, o); if (!String(u).includes('/stream/') || !r.ok) return r;
      const rd = r.body.getReader();
      return new Response(new ReadableStream({ start(c) {
        const die = () => { window.__cuts++; live.delete(die); try { c.error(new TypeError('Load failed')); } catch {} rd.cancel().catch(() => {}); };
        live.add(die);
        (async () => { try { for (;;) { const { value, done } = await rd.read(); if (done) break; c.enqueue(value); } c.close(); } catch (e) { try { c.error(e); } catch {} } live.delete(die); })();
      } }), { status: r.status, headers: r.headers });
    };
  });
  const openChat = async reload => {
    if (reload) await page.reload({ waitUntil: 'domcontentloaded' }); else await page.goto(URL + '#chat', { waitUntil: 'domcontentloaded' }); await page.waitForTimeout(2500);
    for (let k = 0; k < 10 && await page.isVisible('.loadbar:visible .lb-go').catch(() => false); k++) { await page.click('.loadbar:visible .lb-go'); await page.waitForTimeout(800); }
    if (!(await page.isVisible('#chatInput'))) { await page.click('[data-view="chat"]:visible').catch(() => {}); await page.waitForTimeout(1500); }
  };
  let ok = true; const check = (c, m) => { log((c ? 'PASS ' : 'FAIL ') + m); if (!c) ok = false; };
  const lastText = () => page.evaluate(() => { const b = [...document.querySelectorAll('.msg.assistant')].pop(); return b ? b.innerText : ''; });
  const idle = t => page.waitForFunction(() => document.getElementById('sendBtn').getAttribute('aria-label') === 'Send', null, { timeout: t }).then(() => true, () => false);
  const ask = async t => { await page.fill('#chatInput', t); await page.click('#sendBtn'); };
  const thought = () => page.waitForFunction(() => /\S{20}|(\S+\s+){15}/.test((([...document.querySelectorAll('.msg.assistant details.think')].pop() || {}).innerText) || ''), null, { timeout: 60000 });
  await openChat();
  if ((await page.getAttribute('#thinkBtn', 'aria-pressed')) !== 'true') await page.click('#thinkBtn');

  await ask('What is 17 times 23? Explain briefly.'); await thought();
  await page.evaluate(() => window.__cut(6000)); await page.waitForTimeout(800);
  check(await page.evaluate(() => window.__cuts) === 1 && /Reconnecting/.test(await lastText()), 'outage hit the open stream; page shows Reconnecting');
  check(await idle(120000), 'answer finishes after a 6 s outage');
  let t = await lastText(); check(/391/.test(t) && !/Load failed|Lost the connection/.test(t), 'answer is complete: ' + t.slice(-60).replace(/\s+/g, ' '));

  // Long enough that the answer is still being written after the reload (a brief one sometimes finished first).
  await ask('What is 19 times 21? Show three different ways to work it out, step by step.'); await thought(); await page.waitForTimeout(1000);
  await openChat(true);
  check(await page.waitForFunction(() => document.getElementById('sendBtn').getAttribute('aria-label') === 'Stop', null, { timeout: 8000 }).then(() => true, () => false), 'reload re-attaches to the running answer');
  check(await idle(120000), 'reload mid-answer: the answer finishes');
  await page.waitForTimeout(1500); t = await lastText(); check(/399/.test(t), 'reloaded answer is complete: ' + t.slice(-60).replace(/\s+/g, ' '));

  await ask('Plan a detailed 7 day trip through Japan, comparing three routes.'); await thought();
  // scrolling the live reasoning box must stick (it used to jump to the top on every token), and follow when at the end
  await page.waitForFunction(() => { const t = [...document.querySelectorAll('.tt')].pop(); return t && t.scrollHeight > t.clientHeight + 200; }, null, { timeout: 60000 });
  const tt = f => page.evaluate(f);
  await tt(() => { const t = [...document.querySelectorAll('.tt')].pop(); t.scrollTop = 60; window.__tt = t; });
  const h0 = await tt(() => window.__tt.scrollHeight); await page.waitForTimeout(2000);
  check(await tt(() => [...document.querySelectorAll('.tt')].pop() === window.__tt && window.__tt.scrollTop === 60) && await tt(() => window.__tt.scrollHeight) > h0, 'reasoning box keeps its scroll while it grows');
  await tt(() => { window.__tt.scrollTop = window.__tt.scrollHeight; }); await page.waitForTimeout(1500);
  check(await tt(() => window.__tt.scrollHeight - window.__tt.scrollTop - window.__tt.clientHeight < 40), 'reasoning box follows the end when scrolled there');
  // Looking at Studio doesn't touch the GPU (Generate asks before stopping Chat), so the answer keeps going.
  await page.locator('#views button[data-view="studio"]').click(); await page.waitForTimeout(1200);
  check(await page.isHidden('#boot') && (await page.evaluate(() => fetch('/gw/status').then(r => r.json()))).answering > 0, 'tapping Studio mid-answer leaves the answer running');
  await page.locator('#views button[data-view="chat"]').click(); await page.waitForTimeout(800);
  check(await page.getAttribute('#sendBtn', 'aria-label') === 'Stop', 'back in Chat, the answer is still running');
  await page.click('#sendBtn');
  check(await idle(3000), 'Stop ends the answer');
  // md() lives in chat.js: pull it (and its helpers) out of the source.
  const src = require('fs').readFileSync(require('path').join(__dirname, '..', 'desktop', 'web', 'chat.js'), 'utf8').replace(/\r\n/g, '\n');
  const fn = n => { const a = src.indexOf('\nfunction ' + n + '('); return src.slice(a, src.indexOf('\n}\n', a) + 3); };
  const r = new Function('esc', 'IC', fn('mdInline') + fn('md') + 'return md;')(x => x, { copy: '' })('Here:\n\n- one\u2028still one\n- two');
  check(/<li>/.test(r), 'U+2028 in a list line renders: ' + r.slice(0, 120));
  check(!errs.length, 'no page errors ' + errs.join(' | '));
  if (process.env.NORTHSTAR_DELETE) await page.evaluate(async () => { const r = await (await fetch('/gw/chats')).json(); await fetch('/gw/chats/delete', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ ids: r.chats.filter(c => c.preview === 'What is 17 times 23? Explain briefly.').map(c => c.id) }) }); });
  await browser.close(); log(ok ? 'ALL PASSED' : 'FAILED'); process.exit(ok ? 0 : 1);
})().catch(e => { console.error(e); process.exit(1); });
