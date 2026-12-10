// Live test of Studio > Clip with a pasted video link, on the real page at iPhone size.
// Starts with the GPU unloaded (the power button's /gw/unload), so it also checks that Make clips loads the Chat model.
// Run like e2e.js (from %TEMP%\northstar-e2e with playwright-core and the installed Edge):
//   set NORTHSTAR_URL=https://<desktop>/ & node clip_link_e2e.js <YouTube link> [count] [suggested length in s: 15..90, 0 = Auto]
// Then presses Save on the first clip and checks the button shows progress, ends on Saved, and the file arrives.
const { chromium, devices } = require('playwright-core');
const fs = require('fs'), path = require('path');
const URL = process.env.NORTHSTAR_URL || (() => { throw new Error('Set NORTHSTAR_URL to your Northstar address'); })();
const OUT = process.env.NORTHSTAR_SHOTS || path.join(__dirname, 'shots');
const LINK = process.argv[2] || (() => { throw new Error('Pass the video link'); })();
const COUNT = process.argv[3] || '1';
const LEN = +(process.argv[4] || 0);
fs.mkdirSync(OUT, { recursive: true });
const CLIP_STOPS = [0, 15, 20, 30, 45, 60, 75, 90];
const log = m => console.log(`${new Date().toTimeString().slice(0, 8)} ${m}`);

(async () => {
  const browser = await chromium.launch({ channel: 'msedge', headless: true });
  const errs = [];
  try {
    const ctx = await browser.newContext({ ...devices['iPhone 14'], colorScheme: 'dark' });
    const page = await ctx.newPage();
    page.on('pageerror', e => errs.push(`pageerror: ${e}`));
    page.on('console', m => { if (m.type() === 'error' && !/favicon/.test(m.text())) errs.push(`console: ${m.text()}`); });
    const shot = s => page.screenshot({ path: path.join(OUT, `cliplink-${s}.png`) });
    await page.goto(URL, { waitUntil: 'load', timeout: 60000 });
    // Free the GPU first, as the power button does, and wait until it is off.
    const un = await page.evaluate(() => fetch('/gw/unload', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: '{"force":false}' }).then(r => r.status));
    log(`  unload: ${un}`);
    await page.waitForFunction(() => fetch('/gw/status', { cache: 'no-store' }).then(r => r.json()).then(s => s.engine === 'off' && !s.llm && s.parked), null, { timeout: 120000, polling: 2000 });
    log('  GPU parked');
    await page.reload({ waitUntil: 'load' });
    await page.click('#views button[data-view="studio"]');
    await page.click('#modes button:has-text("Clip")'); await page.waitForTimeout(500);
    await page.click('#clipSources button:has-text("Paste a link")');
    await page.fill('#clipUrl', LINK);
    await page.click(`#clipCounts button:has-text("${COUNT}")`);
    if (LEN) await page.evaluate(v => { const r = document.getElementById('clipLen'); r.value = String(v); r.dispatchEvent(new Event('input')); }, CLIP_STOPS.indexOf(LEN));
    log(`  length: ${await page.innerText('#clipLenOut')} | ${await page.innerText('#clipLenHint')}`);
    log(`  link state: "${await page.innerText('#clipUrlState')}" | button "${await page.innerText('#goBtn')}"`);
    await shot('1-ready');
    const before = await page.evaluate(() => fetch('/gw/gallery', { cache: 'no-store' }).then(r => r.json()).then(g => (g.items || g).filter(x => x.mode === 'clip').length));
    const j0 = Date.now();
    await page.click('#goBtn');
    log('  Make clips pressed');
    await page.waitForTimeout(1500);
    if (errs.length) throw new Error('page error on press: ' + errs.join(' | '));
    let last = '', done = null, started = false;
    const deadline = Date.now() + 40 * 60000;
    while (Date.now() < deadline) {
      await page.waitForTimeout(5000);
      const bootTxt = await page.evaluate(() => { const b = document.getElementById('boot'), go = document.getElementById('bootGo');
        if (go && !go.hidden && b.classList.contains('on')) go.click();
        return b.classList.contains('on') ? b.innerText.replace(/\s+/g, ' ').slice(0, 120) : ''; });
      const st = await page.evaluate(() => { const j = document.getElementById('clipJob'); return j ? j.innerText.replace(/\s+/g, ' ') : ''; });
      const show = st || bootTxt;
      if (show && show !== last) { last = show; log(`  ${st ? 'job' : 'loading'}: ${show}`); }
      if (st) { if (!started) await shot('2-running'); started = true; }
      const clips = await page.evaluate(() => fetch('/gw/gallery', { cache: 'no-store' }).then(r => r.json()).then(g => (g.items || g).filter(x => x.mode === 'clip')));
      if (clips.length > before && !st) { done = clips; break; }
      const tasks = await page.evaluate(() => fetch('/gw/status', { cache: 'no-store' }).then(r => r.json()).then(s => JSON.stringify(s.tasks || '')));
      if (/"status":"failed"/.test(tasks) && !st) throw new Error('job failed: ' + tasks.slice(0, 400));
    }
    if (!done) throw new Error('job did not finish');
    log(`  job finished in ${((Date.now() - j0) / 60000).toFixed(1)} min`);
    await page.waitForTimeout(2500);
    const job = done[0].job;
    for (const c of done.filter(c => c.job === job)) log(`  clip ${c.rank}: "${c.prompt}" ${c.width}x${c.height} ${c.duration}s ${(c.bytes / 1048576).toFixed(1)} MB`);
    await page.locator('#clipLib').scrollIntoViewIfNeeded();
    await shot('3-your-clips');
    // Save: progress on the button, then Saved, and the browser gets the whole file.
    const btn = page.locator('.clip-group[open] .clip-dl:not(.clip-share)').first();
    const seen = new Set();
    const watch = setInterval(() => btn.evaluate(b => b.dataset.state + ' ' + b.innerText.trim()).then(s => seen.add(s)).catch(() => {}), 60);
    const [dlEv] = await Promise.all([page.waitForEvent('download', { timeout: 300000 }), btn.click()]);
    const saved = path.join(OUT, 'cliplink-saved.mp4'); await dlEv.saveAs(saved);
    await page.waitForFunction(() => document.querySelector('.clip-group[open] .clip-dl:not(.clip-share)').dataset.state === 'done', null, { timeout: 30000 });
    clearInterval(watch);
    log(`  save states: ${[...seen].join(' | ')}`);
    log(`  saved file: ${(fs.statSync(saved).size / 1048576).toFixed(1)} MB, button "${await btn.innerText()}", toast "${await page.locator('#toasts .toast').last().innerText().catch(() => '')}"`);
    await shot('4-saved');
    await ctx.close();
  } finally { await browser.close(); }
  log(errs.length ? 'page errors:\n  ' + errs.join('\n  ') : 'no page errors');
})().catch(e => { console.error('FAIL', e.message); process.exit(1); });
