// How fast and smooth Northstar is on this computer, in a real browser: one JSON object with the limits of version 1.0.
// tests\measure.ps1 runs this and adds memory, processor and graphics card at rest; run that one, not this.
//   node tests/measure.js http://127.0.0.1:1240 [--job image|video] [--only open|press|scroll|crawl] [--quick] [--headless]
// Nothing is saved: the 1,000-message chat is made up inside the browser, and no request that would load a model or
// change a setting leaves it. Only --job uses the graphics card: it makes one picture or video and puts it in the trash.
// Rows: {id, what, unit, middle, worst, n, limit, ok, note}. ok = the worst value is inside the limit, null = no limit.
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const net = require('net');
const args = process.argv.slice(2), BASE = (args.find(a => /^http/.test(a)) || '').replace(/\/$/, ''), has = f => args.includes(f);
const val = f => has(f) ? args[args.indexOf(f) + 1] : '', JOB = val('--job'), ONLY = val('--only'), QUICK = has('--quick');
if (!/^http:\/\/127\.0\.0\.1:\d+$/.test(BASE)) { console.error('usage: node tests/measure.js http://127.0.0.1:<port> [--job image|video] [--quick] [--headless]'); process.exit(2); }
const sleep = ms => new Promise(r => setTimeout(r, ms)), say = m => console.error(m);
const mid = a => [...a].sort((x, y) => x - y)[Math.floor(a.length / 2)], r1 = v => Math.round(v * 10) / 10;
const rows = [], row = (id, what, unit, values, limit, note = '') => { const worst = Math.max(...values), x = { id, what, unit, middle: r1(mid(values)), worst: r1(worst), n: values.length, limit, ok: limit == null ? null : worst <= limit, note }; rows.push(x); say(`${x.ok === null ? '    ' : x.ok ? 'ok  ' : 'OVER'} ${what}: middle ${x.middle}, worst ${x.worst} ${unit}${limit == null ? '' : ` (limit ${limit})`}${note ? `. ${note}` : ''}`); };
const not = (id, what, note) => { rows.push({ id, what, unit: '', middle: null, worst: null, n: 0, limit: null, ok: null, note: 'not measured: ' + note }); say(`skip ${what}: ${note}`); };
const get = p => fetch(BASE + p, { signal: AbortSignal.timeout(30000) }), json = async p => (await get(p)).json();
const post = async (p, body) => { const r = await fetch(BASE + p, { method: 'POST', headers: { 'Content-Type': 'application/json', Origin: BASE }, body: JSON.stringify(body), signal: AbortSignal.timeout(60000) }); return { code: r.status, json: await r.json().catch(() => null) }; };
let SETUP = '';   // said beside the numbers when the first-time setup isn't finished here
const idle = s => !(s.busy > 0 || s.answering > 0 || s.clip || s.switching && !['done', 'error'].includes(s.switching.stage));

const BIG = 'c_measure1000', LINES = ['A short answer.', 'Some text with **bold**, *italic* and `code`, long enough to wrap onto a second line on most screens and a third on a phone.', '- first point\n- second point with more words\n- third point', '```js\nconst x = 1;\nfor (let i = 0; i < 10; i++) console.log(i);\n```', '| a | b | c |\n|---|---|---|\n| 1 | 2 | 3 |'];
const bigChat = () => ({ id: BIG, title: 'Measure', created: 1, updated: 2, preset: 'default', system: '', temp: 0.7, usage: 20000, messages: Array.from({ length: 1000 }, (_, i) => i % 2 ? { id: 'a' + i, role: 'assistant', text: `## Part ${i}\n\n` + LINES.map((_, k) => LINES[(k + i) % LINES.length]).slice(0, 2 + i % 4).join('\n\n'), at: 1 } : { id: 'u' + i, role: 'user', text: `Question ${i}: ` + 'lorem ipsum dolor '.repeat(1 + i % 6), at: 1 }) });

// Opening: from asking for the page until its own content is in it (the page's own mark, main.js). The space then brings the page in, about 1.6 seconds by design (space.js), which isn't counted.
async function openings(browser) {
  const open = async (page, hash) => { await page.goto('about:blank'); await page.goto(BASE + '/' + hash, { waitUntil: 'commit' });
    const t = await page.waitForFunction(() => { const m = performance.getEntriesByName('northstar-ready')[0]; return m && m.startTime; }, null, { timeout: 30000, polling: 50 }); return t.jsonValue(); };
  const first = [], again = [], chat = [];
  for (let i = 0; i < (QUICK ? 2 : 5); i++) { const c = await browser.newContext(DESKTOP); first.push(await open(await c.newPage(), '')); await c.close(); }
  const c = await browser.newContext(DESKTOP), page = await c.newPage(); await open(page, '');
  for (let i = 0; i < (QUICK ? 5 : 20); i++) again.push(await open(page, ''));
  await open(page, '#chat'); for (let i = 0; i < 5; i++) chat.push(await open(page, '#chat'));
  await c.close();
  row('open', 'Northstar opens', 'ms', again, 1000); row('open-first', 'opens in a browser that has never seen it', 'ms', first, 1000); row('open-chat', 'opens on Chat', 'ms', chat, 1000);
}
// A page of our own on the live address, that can't load a model or save anything.
const DESKTOP = { viewport: { width: 1366, height: 860 }, colorScheme: 'dark' };
async function quiet(browser, hash, setup) {
  const c = await browser.newContext(DESKTOP); if (setup) await c.addInitScript(setup);
  const chat = bigChat(), send = (r, o) => r.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(o) });
  await c.route(u => u.origin === BASE && (/^\/(gw|llm|sdcpp|v1)\//.test(u.pathname)), r => { const u = new URL(r.request().url()), m = r.request().method();
    if (u.pathname === '/gw/chats') return send(r, { chats: [{ id: BIG, title: 'Measure', created: 1, updated: 2, count: 1000, preview: '' }] });
    if (u.pathname === '/gw/chats/' + BIG) return send(r, chat);
    return m === 'GET' ? r.continue() : send(r, { ok: true, ready: true }); });
  const page = await c.newPage(); await page.goto(BASE + '/' + hash); await page.waitForFunction(() => performance.getEntriesByName('northstar-open').length, null, { timeout: 30000 });
  // On an install whose first-time setup isn't finished, its window covers the page. "Skip setup" closes it here only: what
  // the page sends stays in this browser (above), so Northstar still shows its setup the next time you open it.
  if (await page.evaluate(() => !document.querySelector('#welcome').hidden)) {
    try { await page.click('.wc-skip, #welcome > button:has-text("Close")', { timeout: 60000 }); await page.click('#wcOpen', { timeout: 1000 }).catch(() => {}); await page.waitForSelector('#welcome', { state: 'hidden', timeout: 5000 }); }
    catch { await c.close(); throw new Error('the first-time setup window covers the page and could not be closed. Finish or skip setup in Northstar, then measure again'); }
    if (!SETUP) say('     Setup is not finished on this Northstar. Its window is closed in the test browser only.'); SETUP = ', with the unfinished setup window closed';
  }
  return { c, page };
}
// Pressing: the browser's own time from a press to the next picture it shows (Event Timing). It rounds to 8 ms and
// doesn't report anything under 16, so those count as 16.
const PRESSES = [['#views [data-view=chat]', 'Chat'], ['#views [data-view=code]', 'Code'], ['#railArch', 'Gallery'], ['#views [data-view=studio]', 'Studio'], ['#modes button:nth-of-type(2)', 'second Studio tab'], ['#modes button:nth-of-type(4)', 'fourth Studio tab'], ['#modes button:nth-of-type(1)', 'first Studio tab'], ['#railManage', 'Settings']];
async function presses(page, until) {
  const out = []; let round = 0;
  do for (const [sel, name] of PRESSES) {
    const b = page.locator(sel).first(); if (!await b.isVisible().catch(() => false)) continue;
    await page.evaluate(() => { window.__ev = []; }); await b.click({ timeout: 5000 }); await sleep(QUICK ? 200 : 350);
    out.push({ name, ms: await page.evaluate(() => Math.max(16, ...window.__ev)) });
    if (name === 'Settings') { await page.keyboard.press('Escape'); await sleep(250); }
  } while (await until(++round));
  return out;
}
const WATCH_PRESS = () => { window.__ev = []; new PerformanceObserver(l => { for (const e of l.getEntries()) if (/^(pointerdown|pointerup|mousedown|mouseup|click)$/.test(e.name)) window.__ev.push(e.duration); }).observe({ type: 'event', durationThreshold: 16, buffered: false }); };
const pressRow = (id, what, list, more = SETUP) => { const slow = [...list].sort((a, b) => b.ms - a.ms)[0]; row(id, what, 'ms', list.map(x => x.ms), 100, `slowest: ${slow.name}${more}`); };
async function pressing(browser) { const { c, page } = await quiet(browser, '', WATCH_PRESS); const list = await presses(page, n => n < (QUICK ? 1 : 3)); await c.close(); pressRow('press', 'a press reacts', list); }

// Scrolling a chat of 1,000 messages: the share of frames that come late (more than half a frame after they were due).
async function scrolling(browser) {
  const { c, page } = await quiet(browser, '#chat');
  await page.waitForSelector('.chat-item', { state: 'attached' }); const t0 = Date.now(); await page.evaluate(() => document.querySelector('.chat-item').click());
  await page.waitForFunction(() => document.querySelectorAll('#msgs .msg').length === 1000, null, { timeout: 60000 }); await page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))); row('chat-open', 'a chat of 1,000 messages opens', 'ms', [Date.now() - t0], null, 'no limit was set for this one');
  await sleep(1500); const box = await page.locator('#thread').boundingBox(); await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  const frames = ms => page.evaluate(ms => new Promise(done => { const f = []; let last = 0; const t0 = performance.now(), go = t => { if (last) f.push(t - last); last = t; performance.now() - t0 < ms ? requestAnimationFrame(go) : done(f); }; requestAnimationFrame(go); }), ms);
  const due = mid(await frames(1000)), from = await page.evaluate(() => document.getElementById('thread').scrollTop), run = frames(QUICK ? 3000 : 8000); let on = true; run.then(() => { on = false; });
  while (on) { await page.mouse.wheel(0, -300); await sleep(40); }
  const f = await run, moved = from - await page.evaluate(() => document.getElementById('thread').scrollTop), late = f.filter(x => x > due * 1.5).length; await c.close();
  if (moved < 1000) return not('scroll', 'scrolling a chat of 1,000 messages', 'the chat did not move');
  row('scroll', 'late frames while scrolling a chat of 1,000 messages', '%', [100 * late / f.length], 5, `longest wait ${Math.round(Math.max(...f))} ms, a frame is due every ${r1(due)} ms`);
}
// One device held at a crawl (it asks for the biggest answer there is and hardly reads it) while another is timed.
async function crawl() {
  let big = ['/gw/gallery', (await (await get('/gw/gallery')).arrayBuffer()).byteLength];
  for (const x of ((await json('/gw/chats')).chats || []).slice(0, 200)) { const n = (await (await get('/gw/chats/' + x.id)).arrayBuffer()).byteLength; if (n > big[1]) big = ['/gw/chats/' + x.id, n]; }
  if (big[1] < 3e6) return not('crawl', 'one slow device while another is timed', `the biggest answer here is ${Math.round(big[1] / 1024)} KB, too small to hold anything up`);
  const timed = async n => { const t = []; for (let i = 0; i < n; i++) { const a = performance.now(); await get('/gw/status').then(r => r.arrayBuffer()).catch(() => {}); t.push(performance.now() - a); await sleep(50); } return t; };
  const before = await timed(20), port = +new URL(BASE).port, slow = net.connect(port, '127.0.0.1'); slow.on('error', () => {}); slow.pause();
  slow.write(`GET ${big[0]} HTTP/1.1\r\nHost: 127.0.0.1:${port}\r\n\r\n`); const sip = setInterval(() => slow.read(256), 250); await sleep(500);
  const during = await Promise.race([timed(20), sleep(20000).then(() => [20000])]); clearInterval(sip); slow.destroy(); await sleep(500);
  row('crawl', 'another device waits while one is held at a crawl', 'ms', during, Math.max(100, Math.round(3 * Math.max(...before))), `without the slow one: middle ${r1(mid(before))}, worst ${r1(Math.max(...before))} ms; it asked for ${r1(big[1] / 1048576)} MB`);
}
// Pressing while a real picture or video is being made.
async function job(browser, kind) {
  const id = 'press-' + kind, what = `a press reacts while a ${kind === 'video' ? 'video' : 'picture'} is being made`, before = await json('/gw/status');
  const ui = JSON.parse((await (await get('/gw/ui.js')).text()).replace(/^\s*window\.NORTHSTAR_UI = /, '').replace(/;\s*$/, '')), profile = kind === 'video' ? 'video' : ui.defaultModel;
  if (!profile || (before.installed || {})[profile] !== true) return not(id, what, 'no model for it is installed');
  await post('/gw/use', { engine: 'image', profile, force: true });
  for (let end = Date.now() + 300000, s; ; await sleep(1500)) { s = await json('/gw/status'); if (s.engine === 'image' && s.ready && s.profile === profile && idle({ ...s, busy: 0 })) break; if (s.switching && s.switching.stage === 'error' || Date.now() > end) return not(id, what, 'its model did not load: ' + (s.switching && s.switching.error || 'took over 5 minutes')); }
  const steps = ((ui.steps || {})[profile] || [])[2] || 20, v = ui.video || {}, body = { prompt: 'a red apple on a wooden table, test', negative_prompt: '', seed: 42, output_compression: 100, preview: 'proj', preview_interval: 1, sample_params: { sample_steps: steps } };
  Object.assign(body, kind === 'video' ? { width: 832, height: 480, video_frames: 33, fps: v.fps || 16, output_format: 'webm' } : { width: 1024, height: 1024, batch_count: 4, output_format: 'png' });
  const { c, page } = await quiet(browser, '', WATCH_PRESS), r = await post(`/sdcpp/v1/${kind === 'video' ? 'vid' : 'img'}_gen`, body), t0 = Date.now(); if (!r.json || !r.json.id) { await c.close(); return not(id, what, `the job did not start (${r.code})`); }
  const state = async () => (await json('/sdcpp/v1/jobs/' + r.json.id)).status, running = async () => !['completed', 'failed', 'cancelled'].includes(await state());
  await sleep(1500); const list = await presses(page, async () => await running() && Date.now() - t0 < 60000), secs = Math.round((Date.now() - t0) / 1000); let s; for (const end = Date.now() + 1200000; Date.now() < end; await sleep(2000)) { s = await state(); if (['completed', 'failed', 'cancelled'].includes(s)) break; }
  await c.close(); await sleep(3000); const made = ((await json('/gw/gallery')).items || []).filter(x => x.job === r.json.id).map(x => x.id); if (made.length) await post('/gw/delete', { ids: made });
  if (before.engine === 'off') await post('/gw/unload', {}); else if (before.engine !== 'image' || before.profile !== profile) await post('/gw/use', { engine: before.engine, profile: before.profile || '', force: true });
  if (s !== 'completed') return not(id, what, 'the job ended as: ' + s);
  pressRow(id, what, list, `, ${list.length} presses in the job's first ${secs} s${SETUP}`);
}

(async () => {
  let browser, code = 0; const out = { page: 1, browser: '', headed: false, version: '', rows };
  try {
    const s = await json('/gw/status'); if (!idle(s)) throw new Error('Northstar is working right now (a job, an answer or a model loading). Try again when it is idle.');
    const h = await json('/gw/health').catch(() => ({})); out.version = String(h.version || h.deployed || '').split(' / ')[0];   // deployed: before the gateway knew its version
    // A window you can see is measured with the graphics card, like yours. Without a screen it runs hidden, and says so.
    for (const o of [...(has('--headless') ? [] : [{ channel: 'msedge', headless: false }]), { channel: 'msedge' }, {}]) { try { browser = await pw.chromium.launch(o); out.headed = o.headless === false; break; } catch {} }
    if (!browser) throw new Error('Microsoft Edge could not be started.'); out.browser = browser.version();
    const test = await (await browser.newContext()).newPage(); await test.goto(BASE + '/main.js'); if (!(await test.content()).includes('northstar-open')) throw new Error('This Northstar is older than the measuring kit: its page does not say when it is ready. Update it first.'); await test.context().close();
    if (JOB) await job(browser, JOB);
    else for (const [n, f] of [['open', openings], ['press', pressing], ['scroll', scrolling], ['crawl', crawl]]) if (!ONLY || ONLY === n) try { await f(browser); } catch (e) { not(n, n, String(e.message || e).split('\n')[0]); code = 1; }
  } catch (e) { out.error = String(e.message || e).split('\n')[0]; say(out.error); code = 1; }
  if (browser) await browser.close(); console.log(JSON.stringify(out)); process.exit(code);
})();
