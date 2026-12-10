// Live test of renaming a Code project from the page (Settings pencil + workspace-bar pencil), desktop + phone.
// Uses throwaway projects (zz-ui-rename-*), deleted at the end. Run from %TEMP%\northstar-e2e (playwright-core + Edge):
//   node code_rename_e2e.js
const { chromium, devices } = require('playwright-core');
const path = require('path');
const URL = process.env.NORTHSTAR_URL || (() => { throw new Error('Set NORTHSTAR_URL to your Northstar address, e.g. https://your-desktop.your-tailnet.ts.net/'); })();
const WS = new globalThis.URL(URL).origin + ':8443';
const OUT = process.env.NORTHSTAR_SHOTS || path.join(__dirname, 'shots');
const log = m => console.log(`${new Date().toTimeString().slice(0, 8)} ${m}`);
const b64 = s => Buffer.from(s, 'utf8').toString('base64').replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
async function run(browser, name, opts) {
  const ctx = await browser.newContext({ ...opts, colorScheme: 'dark' });
  const page = await ctx.newPage(); const errs = [];
  page.on('pageerror', e => errs.push(`pageerror: ${e}`));
  const shot = s => page.screenshot({ path: path.join(OUT, `rename-${name}-${s}.png`) });
  await page.goto(URL, { waitUntil: 'load', timeout: 60000 });
  await page.waitForTimeout(1500);
  const post = (u, b) => page.evaluate(([u, b]) => fetch(u, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(b) }).then(r => r.json()), [u, b]);
  const from = `zz-ui-rename-${name}`, to = `zz ui renamed ${name}`, taken = `zz-ui-taken-${name}`;
  await post('/gw/code/delete', { names: [from, to, taken] });   // leftovers from an earlier failed run
  const made = await post('/gw/code/new', { name: from });
  if (!made.ok) throw new Error('could not make test project: ' + JSON.stringify(made));
  const other = await post('/gw/code/new', { name: taken });   // a name that is already in use
  if (!other.ok) throw new Error('could not make test project: ' + JSON.stringify(other));
  await page.evaluate(([u]) => { localStorage.setItem('northstar.code.ws', JSON.stringify(u)); localStorage.setItem('northstar.code.state', JSON.stringify('workspace')); }, [WS + '/' + b64(made.path) + '/session']);
  await page.click('#views button[data-view="code"]');
  // Code opens on the Projects page: open the test project from its card.
  await page.locator('#projGrid a.proj', { hasText: from }).click();
  await page.waitForTimeout(2000);
  // Sign in with the page's own form (OCUSER / OCPW), so the workspace frame loads like it does for a person.
  if (await page.isVisible('#wsAuth')) {
    await page.fill('#wsUser', process.env.OCUSER || 'opencode'); await page.fill('#wsPass', process.env.OCPW || '');
    await page.click('#wsSignIn');
    try { await page.waitForSelector('#wsAuth', { state: 'hidden', timeout: 15000 }); }
    catch (e) { await shot('signin-failed'); throw new Error('sign-in card stayed up: "' + (await page.textContent('#wsAuthErr').catch(() => '?')) + '" button=' + (await page.textContent('#wsSignIn').catch(() => '?'))); }
  }
  // Workspace-bar pencil -> Settings with that row in edit mode
  await page.waitForSelector('#wsRename:not([hidden])', { timeout: 15000 });
  await page.click('#wsRename');
  await page.waitForSelector('.set-row.renaming .ren-in', { timeout: 15000 });
  const fieldVal = await page.inputValue('.set-row.renaming .ren-in');
  if (fieldVal !== from) throw new Error('edit row is for ' + fieldVal);
  await shot('1-editing');
  const tryName = async v => { await page.fill('.set-row.renaming .ren-in', v); return page.evaluate(() => ({ err: document.querySelector('.set-row.renaming .ren-err').textContent, off: document.querySelector('.set-row.renaming [type=submit]').disabled })); };
  for (const [v, want] of [['a/b', 'Only letters'], [taken, 'already'], ['con', 'Windows'], ['', 'Type a name']]) {
    const r = await tryName(v);
    if (!r.off || !r.err.includes(want)) throw new Error(`"${v}": expected "${want}", got "${r.err}" disabled=${r.off}`);
    log(`  ${name}: "${v}" refused: ${r.err}`);
  }
  // Escape cancels; the row's own pencil opens it again.
  await page.press('.set-row.renaming .ren-in', 'Escape');
  if (await page.locator('.set-row.renaming').count()) throw new Error('Escape did not cancel');
  await page.locator('#setList .set-row', { hasText: from }).locator('.ren').click();
  await page.waitForSelector('.set-row.renaming .ren-in');
  await tryName(to); await shot('2-valid');
  await page.press('.set-row.renaming .ren-in', 'Enter');
  await page.waitForFunction(t => [...document.querySelectorAll('#setList .set-row .nm a')].some(a => a.textContent === t), to, { timeout: 20000 });
  const ws = await page.evaluate(() => JSON.parse(localStorage.getItem('northstar.code.ws')));
  const wsName = await page.textContent('#wsName');
  if (!ws.includes(b64(made.path.replace(/[^\\/]+$/, '') + to))) throw new Error('workspace not re-pointed: ' + ws);
  if (wsName !== to) throw new Error('bar shows ' + wsName);
  log(`  ${name}: renamed ${from} -> ${to}; workspace follows (${wsName})`);
  await page.waitForTimeout(600); await shot('3-renamed');
  const del = await post('/gw/code/delete', { names: [to, taken] });
  log(`  ${name}: cleanup ${JSON.stringify(del.deleted)}`);
  if (errs.length) throw new Error(errs.join('\n'));
  await ctx.close();
}
(async () => {
  const browser = await chromium.launch({ channel: 'msedge', headless: true });
  try {
    await run(browser, 'desk', { viewport: { width: 1360, height: 860 } });
    await run(browser, 'phone', { ...devices['iPhone 13'] });
    log('PASSED');
  } catch (e) { log('FAILED: ' + e.message); process.exitCode = 1; }
  finally { await browser.close(); }
})();
