// Model suggestions and the list of downloads in a real browser with a real live stream: a made-up Northstar (model_picks_fake.js) on a
// free port of this computer. No desktop, no GPU.   node tests\model_picks_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)
// At 390, 800 and 1440 px: nothing sticks out or is cut off, everything to press is at least 40 px high on a phone, the switch works with
// the keyboard, two devices see the same downloads, and a server that goes away and comes back is found again.
// SHOTS=<folder> saves the pictures (picks-*.png, downloads-*.png). What each press sends and says: model_picks_test.js.
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const http = require('http'), fs = require('fs'), path = require('path'), { make, DOWNLOADS } = require('./model_picks_fake.js');
const WEB = path.join(__dirname, '..', 'desktop', 'web'), SHOTS = process.env.SHOTS, TYPES = { html: 'text/html', js: 'text/javascript', css: 'text/css', png: 'image/png', svg: 'image/svg+xml', webmanifest: 'application/manifest+json' };
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });

function serve(S, port = 0) {
  const open = new Set(); let n = 0;
  const say = (r, k, v) => r.write(`id: t-${++n}\nevent: ${k}\ndata: ${JSON.stringify(v)}\n\n`);
  S.tell = (k, v) => { for (const r of open) say(r, k, v); };
  const srv = http.createServer(async (q, r) => {
    const u = new URL(q.url, 'http://x'), p = u.pathname, file = p === '/' ? 'index.html' : /^\/[\w-]+\.\w+$/.test(p) ? p.slice(1) : null;
    if (p === '/api/v1/live' && !S.old) { r.writeHead(200, { 'Content-Type': 'text/event-stream', 'Cache-Control': 'no-store' }); r.write('retry: 300\nevent: here\ndata: {}\n\n'); say(r, 'downloads', S.live()); open.add(r); q.on('close', () => open.delete(r)); return; }
    if (p === '/gw/ui.js') { r.writeHead(200, { 'Content-Type': TYPES.js }); r.end('window.NORTHSTAR_UI = {};'); return; }
    if (file) { const f = path.join(WEB, file); if (!fs.existsSync(f)) { r.writeHead(404); r.end(); return; } r.writeHead(200, { 'Content-Type': TYPES[file.split('.').pop()] || 'application/octet-stream' }); r.end(fs.readFileSync(f)); return; }
    let body = ''; for await (const c of q) body += c;
    const a = S.answer(q.method, p, u.searchParams, body ? JSON.parse(body) : null) || [404, null];
    r.writeHead(a[0], { 'Content-Type': 'application/json' }); r.end(JSON.stringify(a[1]));
  });
  return new Promise(res => srv.listen(port, '127.0.0.1', () => res({ port: srv.address().port, streams: () => open.size, stop: () => new Promise(d => { srv.close(d); srv.closeAllConnections(); }) })));
}
// What sticks out of its box sideways, text that is cut off, and controls that are too small to touch.
const look = ([sel, touch]) => {
  const box = document.querySelector(sel), out = [], B = box.getBoundingClientRect(), name = e => (e.className || e.tagName) + ' "' + e.textContent.trim().slice(0, 30) + '"';
  for (const e of box.querySelectorAll('*')) {
    if (!e.checkVisibility() || e.closest('.sr-only, svg')) continue; const r = e.getBoundingClientRect(); if (!r.width) continue;
    if (r.right > B.right + 1 || r.left < B.left - 1) out.push('sticks out: ' + name(e));
    if (e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).display !== 'inline' && !/^(INPUT|SELECT)$/.test(e.tagName)) out.push('cut off: ' + name(e));
    if (touch && e.matches('button, .fit-choice label') && r.height < 40) out.push(`only ${Math.round(r.height)} px high: ` + name(e));
  }
  return [...new Set(out)];
};

(async () => {
  let browser; try { browser = await pw.chromium.launch({ headless: true, channel: 'msedge' }); } catch { browser = await pw.chromium.launch({ headless: true }); }
  let fails = 0, runs = 0; const ok = (yes, what) => { runs++; if (!yes) fails++; console.log(`${yes ? 'ok  ' : 'FAIL'} ${what}`); };
  for (const [w, h, touch] of [[390, 844, true], [800, 1000, true], [1440, 900, false]]) {
    const S = make(); let srv = await serve(S); const at = srv.port, errs = [];
    const ctx = await browser.newContext({ viewport: { width: w, height: h }, hasTouch: touch, isMobile: w < 641, deviceScaleFactor: w < 641 ? 2 : 1 }), page = await require('./arrive')(ctx.newPage()); page.on('pageerror', e => errs.push(e.message));
    const shot = async (name, sel) => { if (SHOTS) await (sel ? page.locator(sel).first() : page).screenshot({ path: path.join(SHOTS, `${name}-${w}.png`) }); };
    await page.goto(`http://127.0.0.1:${at}/`); await page.waitForTimeout(900);
    // Setup: Chat's picks, then Studio's.
    await page.evaluate(() => Setup.open({ again: true, step: 'model' })); await page.waitForSelector('.wc-body .fit-row'); await page.waitForTimeout(500);
    const box = '#welcome .wc-body';
    let bad = await page.evaluate(look, [box, touch]); ok(!bad.length, `${w}: Chat's picks are whole (${bad.join('; ') || 'nothing cut off'})`); await shot('picks-chat', box);
    const half = await page.$$eval(box + ' .fit-open label', ls => ls.map(l => Math.round(l.getBoundingClientRect().width))); ok(half.length === 2 && Math.abs(half[0] - half[1]) <= 1, `${w}: the switch has two equal halves (${half})`);
    await page.focus(box + ' .fit-open input'); await page.keyboard.press('ArrowRight'); await page.waitForTimeout(200);
    ok(/Uncensored/.test(await page.textContent(box + ' .fit-row .md-t > b')) && S.open === true && await page.evaluate(() => document.activeElement.checked && document.activeElement.closest('.fit-open') !== null), `${w}: the arrow key changes it, and the focus stays on it`); await shot('picks-uncensored', box);
    await page.evaluate(() => Setup.open({ again: true, step: 'studio', feature: 'image' })); await page.waitForSelector(box + ' .pk-row'); await page.click(box + ' .fit-open label:first-child'); await page.click(box + ' .pk-more summary'); await page.waitForTimeout(200);
    bad = await page.evaluate(look, [box, touch]); ok(!bad.length, `${w}: Studio's picks are whole (${bad.join('; ') || 'nothing cut off'})`); await shot('picks-image', box);
    await page.click('.pk-feature[data-feature="edit"] > summary'); await page.waitForSelector('.pk-feature[data-feature="edit"] .pk-row'); await page.click('.pk-feature[data-feature="edit"] .fit-open label:nth-child(2)'); await page.waitForTimeout(150);
    ok(/No uncensored picture editing model was found/.test(await page.textContent('.pk-feature[data-feature="edit"]')), `${w}: an empty half says so`); await shot('picks-empty', '.pk-feature[data-feature="edit"]');
    await page.evaluate(() => { document.querySelector('#welcome').hidden = true; document.querySelector('.shell').inert = false; });
    // Manage: the whole list, and the downloads in every state.
    S.downloads = DOWNLOADS(); await page.evaluate(() => Models.open({ add: 'llm' })); await page.waitForSelector('#mdDownloads .md-dl'); await page.waitForSelector('#mdFit .fit-row'); await page.waitForTimeout(400);
    bad = await page.evaluate(look, ['.md-add', touch]); ok(!bad.length, `${w}: Add a model and the downloads are whole (${bad.join('; ') || 'nothing cut off'})`); await shot('downloads', '#mdDownloads'); await shot('picks-manage', '#mdFit');
    const stop = page.locator('#mdDownloads .md-dl', { hasText: 'Example Chat 9B' }).locator('[data-act=stop]'); await stop.scrollIntoViewIfNeeded(); await stop.click();
    ok(await stop.textContent() === 'Press again to stop' && !(await page.evaluate(look, ['#mdDownloads', touch])).length, `${w}: Press again to stop fits`); await shot('downloads-stop', '#mdDownloads');
    // Another device looks at the same time.
    const other = await ctx.newPage(); await other.goto(`http://127.0.0.1:${at}/`); await other.waitForTimeout(700); await other.evaluate(() => Models.open()); await other.waitForSelector('#mdDownloads .md-dl');
    await stop.click().catch(() => {}); if (/Stop|again/.test(await stop.textContent().catch(() => ''))) await stop.click().catch(() => {}); await page.waitForTimeout(300);
    ok(/Stopped/.test(await other.locator('#mdDownloads .md-dl', { hasText: 'Example Chat 9B' }).textContent()), `${w}: what one device stops, the other one sees`); await other.close(); await page.bringToFront(); await page.waitForTimeout(200);
    ok(srv.streams() === 1, `${w}: one stream for this page (${srv.streams()})`);
    await srv.stop(); await page.waitForTimeout(3600); ok(/connection to your computer dropped/.test(await page.textContent('#mdDownloads')), `${w}: the server is gone: one line says so`); await shot('downloads-gone', '#mdDownloads');
    S.downloads = S.downloads.slice(0, 2); srv = await serve(S, at); await page.waitForFunction(() => document.querySelectorAll('#mdDownloads .md-dl').length === 2 && !/dropped\. Trying/.test(document.querySelector('#mdDownloads').lastElementChild.textContent), null, { timeout: 12000 }).then(() => ok(true, `${w}: it is back: found again, with the list as it is now`), () => ok(false, `${w}: it is back: found again, with the list as it is now`));
    ok(!errs.length, `${w}: no script errors${errs.length ? ': ' + errs.join(' | ') : ''}`); await ctx.close(); await srv.stop();
  }
  await browser.close(); console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`); process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
