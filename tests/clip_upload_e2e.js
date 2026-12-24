// Live test of Studio > Clip with an uploaded video, on the real page at iPhone size.
// Run like e2e.js (from %TEMP%\northstar-e2e with playwright-core and the installed Edge):
//   set NORTHSTAR_URL=https://<desktop>/ & node clip_upload_e2e.js <video.mp4> [count]
// The upload is throttled to ~2 MB/s so the mid-upload screenshot has something to show.
const { chromium, devices } = require('playwright-core');
const fs = require('fs'), path = require('path');
const URL = process.env.NORTHSTAR_URL || (() => { throw new Error('Set NORTHSTAR_URL to your Northstar address'); })();
const OUT = process.env.NORTHSTAR_SHOTS || path.join(__dirname, 'shots');
const FILE = process.argv[2] || (() => { throw new Error('Pass the video file to upload'); })();
const COUNT = process.argv[3] || '2';
fs.mkdirSync(OUT, { recursive: true });
const log = m => console.log(`${new Date().toTimeString().slice(0, 8)} ${m}`);
async function waitBoot(page, label, timeout = 300000) {
  const start = Date.now(); await page.waitForTimeout(400);
  while (Date.now() - start < timeout) {
    const st = await page.evaluate(() => { const b = [...document.querySelectorAll('.loadbar')].find(e => e.offsetParent);
      return b ? { on: true, err: b.dataset.state === 'error', go: ['idle', 'ask'].includes(b.dataset.state), text: b.innerText.replace(/\s+/g, ' ').slice(0, 200) } : { on: false }; });
    if (!st.on) { log(`  ${label}: ready after ${((Date.now() - start) / 1000).toFixed(1)}s`); return; }
    if (st.err) throw new Error(`${label}: ${st.text}`);
    if (st.go) await page.click('.loadbar:visible .lb-go');
    await page.waitForTimeout(1000);
  }
  throw new Error(`${label}: still loading`);
}

(async () => {
  const browser = await chromium.launch({ channel: 'msedge', headless: true });
  const errs = [];
  try {
    const ctx = await browser.newContext({ ...devices['iPhone 14'], colorScheme: 'dark' });
    const page = await ctx.newPage();
    page.on('pageerror', e => errs.push(`pageerror: ${e}`));
    page.on('console', m => { if (m.type() === 'error' && !/favicon/.test(m.text())) errs.push(`console: ${m.text()}`); });
    const shot = s => page.screenshot({ path: path.join(OUT, `clipupload-${s}.png`) });
    await page.goto(URL, { waitUntil: 'load', timeout: 60000 });
    await waitBoot(page, 'initial');
    await page.click('#views button[data-view="studio"]');
    await page.click('#modes button:has-text("Clip")'); await page.waitForTimeout(500);
    await page.click('#clipSources button:has-text("Upload a video")');
    const cdp = await ctx.newCDPSession(page);
    await cdp.send('Network.enable');
    await cdp.send('Network.emulateNetworkConditions', { offline: false, latency: 20, downloadThroughput: -1, uploadThroughput: 2 * 1024 * 1024 });
    const [chooser] = await Promise.all([page.waitForEvent('filechooser'), page.click('#clipFile .clip-file-pick')]);
    const t0 = Date.now();
    await chooser.setFiles(FILE);
    await page.waitForFunction(() => { const s = document.getElementById('clipFileState').textContent; return /^\d+%$/.test(s) && parseInt(s) >= 25; }, null, { timeout: 120000 });
    await page.locator('#clipFile').scrollIntoViewIfNeeded();
    await shot('1-uploading');
    log(`  mid-upload: ${await page.innerText('#clipFileState')} | ${(await page.innerText('#clipFile')).replace(/\s+/g, ' ')} | button "${await page.innerText('#goBtn')}"`);
    await page.waitForFunction(() => document.getElementById('clipFileState').textContent === 'uploaded', null, { timeout: 600000 });
    log(`  uploaded in ${((Date.now() - t0) / 1000).toFixed(1)}s: ${(await page.innerText('#clipFile')).replace(/\s+/g, ' ')}`);
    await cdp.send('Network.emulateNetworkConditions', { offline: false, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
    await shot('2-uploaded');
    await page.click(`#clipCounts button:has-text("${COUNT}")`);
    const before = await page.evaluate(() => fetch('/gw/gallery', { cache: 'no-store' }).then(r => r.json()).then(g => (g.items || g).filter(x => x.mode === 'clip').length));
    const j0 = Date.now();
    await page.click('#goBtn');
    log('  Make clips pressed');
    await waitBoot(page, 'chat model', 600000);
    let last = '';
    const deadline = Date.now() + 40 * 60000;
    let done = null;
    while (Date.now() < deadline) {
      await page.waitForTimeout(5000);
      const st = await page.evaluate(() => { const j = document.getElementById('clipJob'); return j ? j.innerText.replace(/\s+/g, ' ') : ''; });
      if (st && st !== last) { last = st; log(`  job: ${st}`); }
      const clips = await page.evaluate(() => fetch('/gw/gallery', { cache: 'no-store' }).then(r => r.json()).then(g => (g.items || g).filter(x => x.mode === 'clip')));
      if (clips.length > before && !st) { done = clips; break; }
      const tasks = await page.evaluate(() => fetch('/gw/status', { cache: 'no-store' }).then(r => r.json()).then(s => JSON.stringify(s.tasks || '')));
      if (/"status":"failed"/.test(tasks) && !st) throw new Error('job failed: ' + tasks.slice(0, 400));
    }
    if (!done) throw new Error('job did not finish');
    log(`  job finished in ${((Date.now() - j0) / 60000).toFixed(1)} min`);
    await page.waitForTimeout(2500);
    const job = done[0].job;
    const mine = done.filter(c => c.job === job);
    for (const c of mine) log(`  clip ${c.rank}: "${c.prompt}" ${c.width}x${c.height} ${c.duration}s ${(c.bytes / 1048576).toFixed(1)} MB source="${c.source}"`);
    await page.locator('#clipLib').scrollIntoViewIfNeeded();
    await shot('3-your-clips');
    const links = await page.$$eval('.clip-group[open] .clip-dl', a => a.map(x => ({ href: x.getAttribute('href'), dl: x.getAttribute('download') })));
    for (const l of links) {
      const r = await page.evaluate(async h => { const res = await fetch(h, { headers: { Range: 'bytes=0-99' } }); return `${res.status} ${res.headers.get('content-type')} ${res.headers.get('content-range')}`; }, l.href);
      log(`  Save ${l.dl}: ${r}`);
    }
    await ctx.close();
  } finally { await browser.close(); }
  log(errs.length ? 'page errors:\n  ' + errs.join('\n  ') : 'no page errors');
})().catch(e => { console.error('FAIL', e.message); process.exit(1); });
