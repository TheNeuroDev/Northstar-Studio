// Live test: on a phone, OpenCode fills the whole Code workspace (no empty bands above or below it).
// Emulates iPhone safe-area insets (Chromium CDP), which iOS also hands to iframes: that is what used to pad
// OpenCode's layout inside Lumen's frame. Also checks desktop width. Run from %TEMP%\lumen-e2e (playwright-core + Edge):
//   set LUMEN_URL=https://<publicHost>/ & set OCPW=<your OpenCode password> & node code_ws_fill_e2e.js [project]
const { chromium, devices } = require('playwright-core');
const path = require('path');
const URL = process.env.LUMEN_URL || (() => { throw new Error('Set LUMEN_URL to your Lumen address, e.g. https://your-desktop.your-tailnet.ts.net/'); })();
const WS = new globalThis.URL(URL).origin + ':8443';
const OUT = process.env.LUMEN_SHOTS || path.join(__dirname, 'shots');
const PROJECT = process.argv[2] || '';
const MAX_GAP = 12;   // OpenCode's own card margin is 9 px
const b64 = s => Buffer.from(s, 'utf8').toString('base64').replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
const log = m => console.log(`${new Date().toTimeString().slice(0, 8)} ${m}`);
async function run(browser, name, opts, insets) {
  const ctx = await browser.newContext({ ...opts, colorScheme: 'dark' });
  const page = await ctx.newPage();
  if (insets) await (await ctx.newCDPSession(page)).send('Emulation.setSafeAreaInsetsOverride', { insets });
  await page.goto(URL, { waitUntil: 'load', timeout: 60000 }); await page.waitForTimeout(1500);
  const { projects } = await page.evaluate(() => fetch('/gw/code/projects').then(r => r.json()));
  const p = projects.find(x => x.name === PROJECT) || projects[0];
  if (!p) throw new Error('no Code project to open');
  await page.evaluate(([u]) => { localStorage.setItem('lumen.code.ws', JSON.stringify(u)); localStorage.setItem('lumen.code.state', JSON.stringify('workspace')); }, [WS + '/' + b64(p.path) + '/session']);
  await page.click('#views button[data-view="code"]'); await page.waitForTimeout(2500);
  if (await page.isVisible('#projGrid')) { await page.locator('#projGrid a.proj', { hasText: p.name }).first().click(); await page.waitForTimeout(2000); }
  if (await page.isVisible('#wsAuth')) {
    await page.fill('#wsUser', process.env.OCUSER || 'opencode'); await page.fill('#wsPass', process.env.OCPW || '');
    await page.click('#wsSignIn'); await page.waitForSelector('#wsAuth', { state: 'hidden', timeout: 15000 });
  }
  const frame = await (await page.waitForSelector('.ws-stage iframe', { timeout: 30000 })).contentFrame();
  await frame.waitForSelector('main', { timeout: 60000 }); await page.waitForTimeout(3000);
  const outer = await page.evaluate(() => { const r = e => e && e.getBoundingClientRect(); const s = r(document.querySelector('.ws-stage')), t = r(document.querySelector('.siderail'));
    return { stage: [Math.round(s.top), Math.round(s.bottom)], rail: t ? [Math.round(t.top), Math.round(t.bottom)] : null, mobile: innerWidth <= 900 }; });
  const inner = await frame.evaluate(() => { const m = document.querySelector('main').getBoundingClientRect();
    return { framed: document.documentElement.classList.contains('lumen-framed'), top: Math.round(m.top), bottom: Math.round(innerHeight - m.bottom) }; });
  await page.screenshot({ path: path.join(OUT, `wsfill-${name}.png`) });
  log(`  ${name}: stage ${outer.stage} rail ${outer.rail} | frame marked=${inner.framed} gap above OpenCode ${inner.top}px, below ${inner.bottom}px`);
  const bad = [];
  if (!inner.framed) bad.push('frame.js did not mark the page');
  if (inner.top > MAX_GAP || inner.bottom > MAX_GAP) bad.push(`OpenCode leaves a gap (${inner.top}/${inner.bottom}px)`);
  if (outer.mobile && outer.rail && Math.abs(outer.rail[0] - outer.stage[1]) > 2) bad.push(`stage ends at ${outer.stage[1]}, tab bar starts at ${outer.rail[0]}`);
  await ctx.close(); return bad.map(b => `${name}: ${b}`);
}
(async () => {
  const browser = await chromium.launch({ channel: 'msedge', headless: true });
  const phone = { isMobile: true, hasTouch: true, deviceScaleFactor: 3, userAgent: devices['iPhone 13'].userAgent };
  let bad = [];
  try {
    bad = bad.concat(await run(browser, 'p390', { ...phone, viewport: { width: 390, height: 844 } }, { top: 59, bottom: 34 }));
    bad = bad.concat(await run(browser, 'p430', { ...phone, viewport: { width: 430, height: 932 } }, { top: 59, bottom: 34 }));
    bad = bad.concat(await run(browser, 'desk', { viewport: { width: 1440, height: 900 } }));
  } catch (e) { bad.push(e.message); }
  await browser.close();
  log(bad.length ? 'FAILED: ' + bad.join(' | ') : 'PASSED'); process.exit(bad.length ? 1 : 0);
})();
