// Live test of chats per Code project (2026-11-19), desktop + phone: re-entering a project reopens its chat;
// New chat / switch / rename / delete from the workspace bar's Chats menu; OpenCode moving to another chat
// (via the gate's frame.js) is remembered. Throwaway projects zz-chats-*, deleted with their chats at the end.
// Run from %TEMP%\northstar-e2e (playwright-core + Edge):  set OCPW=... & node code_chats_e2e.js
const { chromium, devices } = require('playwright-core');
const path = require('path');
const URL = process.env.NORTHSTAR_URL || (() => { throw new Error('Set NORTHSTAR_URL to your Northstar address, e.g. https://your-desktop.your-tailnet.ts.net/'); })();
const WS = new globalThis.URL(URL).origin + ':8443';
const OUT = process.env.NORTHSTAR_SHOTS || path.join(__dirname, 'shots');
const log = m => console.log(`${new Date().toTimeString().slice(0, 8)} ${m}`);
const b64 = s => Buffer.from(s, 'utf8').toString('base64').replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
const assert = (ok, m) => { if (!ok) throw new Error(m); };
async function run(browser, name, opts) {
  const ctx = await browser.newContext({ ...opts, colorScheme: 'dark' });
  const page = await require('./arrive')(ctx.newPage()); const errs = [];
  page.on('pageerror', e => errs.push(`pageerror: ${e}`));
  const shot = s => page.screenshot({ path: path.join(OUT, `chats-${name}-${s}.png`) });
  await page.goto(URL, { waitUntil: 'load', timeout: 60000 });
  await page.waitForTimeout(1500);
  const api = (u, b) => page.evaluate(([u, b]) => fetch(u, b ? { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(b) } : {}).then(r => r.json()), [u, b]);
  const proj = `zz-chats-${name}`;
  const wipe = async () => { const l = await api('/gw/code/chats?project=' + proj); for (const c of l.chats || []) await api('/gw/code/chats/delete', { project: proj, id: c.id }); await api('/gw/code/delete', { names: [proj] }); };
  await wipe();
  const made = await api('/gw/code/new', { name: proj });
  assert(made.ok, 'could not make test project: ' + JSON.stringify(made));
  const seg = b64(made.path);
  const remembered = () => page.evaluate(k => JSON.parse(localStorage.getItem('northstar.code.chat.' + k)), seg);
  const frameSrc = () => page.evaluate(() => (document.querySelector('#wsStage iframe') || {}).src || '');
  const openFromProjects = async () => {
    await page.locator('#projGrid a.proj', { hasText: proj }).click();
    await page.waitForFunction(s => ((document.querySelector('#wsStage iframe') || {}).src || '').includes('/session/ses') && localStorage.getItem('northstar.code.ws.dir') === JSON.stringify(s), made.path, { timeout: 20000 });
  };
  const menu = async () => { if (await page.isHidden('#wsChatMenu')) await page.click('#wsChats'); await page.waitForSelector('#wsChatMenu .occ-row .occ-open', { timeout: 15000 }); };
  const rows = () => page.$$eval('#wsChatMenu .occ-row', rs => rs.map(r => ({ cur: r.classList.contains('cur'), t: (r.querySelector('b') || {}).textContent })));
  try {
    await page.click('#views button[data-view="code"]');
    await page.waitForSelector('#projGrid a.proj', { timeout: 60000 });
    await page.locator('#projGrid a.proj', { hasText: proj }).click();
    await page.waitForTimeout(1500);
    if (await page.isVisible('#wsAuth')) {
      await page.fill('#wsUser', process.env.OCUSER || 'opencode'); await page.fill('#wsPass', process.env.OCPW || '');
      await page.click('#wsSignIn');
      try { await page.waitForSelector('#wsAuth', { state: 'hidden', timeout: 15000 }); }
      catch (e) { throw new Error('sign-in card stayed up: "' + (await page.textContent('#wsAuthErr').catch(() => '?')) + '" button=' + (await page.textContent('#wsSignIn').catch(() => '?'))); }
    }
    // 1. A project with no chats gets one, and the frame opens it by id (not a blank /session).
    await page.waitForFunction(s => ((document.querySelector('#wsStage iframe') || {}).src || '').includes('/session/ses') && localStorage.getItem('northstar.code.ws.dir') === JSON.stringify(s), made.path, { timeout: 20000 });
    const id1 = await remembered(); assert(id1 && (await frameSrc()).endsWith('/session/' + id1), 'first chat not opened: ' + (await frameSrc()));
    await page.waitForSelector('#wsChats:not([hidden])');
    log(`  ${name}: opened with chat ${id1}`);
    // 2. New chat from the menu.
    await menu(); await shot('1-menu');
    await page.click('#wsChatMenu .occ-new');
    await page.waitForFunction(([k, a]) => { const v = JSON.parse(localStorage.getItem('northstar.code.chat.' + k)); return v && v !== a; }, [seg, id1], { timeout: 15000 });
    const id2 = await remembered();
    assert((await frameSrc()).endsWith('/session/' + id2), 'new chat not in frame: ' + JSON.stringify({ id2, src: await frameSrc(), ws: await page.evaluate(() => localStorage.getItem('northstar.code.ws')) }));
    await menu(); await page.waitForFunction(() => document.querySelectorAll('#wsChatMenu .occ-row').length === 2, null, { timeout: 15000 });
    log(`  ${name}: new chat ${id2}; menu lists 2`);
    // 3. Rename the open chat; the bar shows the name.
    await page.locator('#wsChatMenu .occ-row.cur .ren').click();
    await page.fill('#wsChatMenu .occ-row form input', 'Idea two'); await page.press('#wsChatMenu .occ-row form input', 'Enter');
    await page.waitForFunction(() => document.querySelector('#wsChatName').textContent === 'Idea two', null, { timeout: 15000 });
    await shot('2-renamed');
    // 4. Switch to the first chat from the menu.
    await page.locator('#wsChatMenu .occ-row:not(.cur) .occ-open').click();
    await page.waitForFunction(i => ((document.querySelector('#wsStage iframe') || {}).src || '').endsWith('/session/' + i), id1, { timeout: 15000 });
    assert(await remembered() === id1, 'switch not remembered');
    log(`  ${name}: renamed + switched back to ${id1}`);
    // 5. OpenCode itself moving to another chat (frame.js -> postMessage) is remembered.
    // Wait until OpenCode has really moved to that chat and finished loading (the switch reloads the frame).
    let fr = null;
    for (let t = 0; t < 40 && !fr; t++) { fr = page.frames().find(f => f.url().startsWith(WS) && f.url().endsWith('/session/' + id1)) || null; if (!fr) await page.waitForTimeout(250); }
    assert(fr, 'OpenCode frame never reached ' + id1 + ': ' + page.frames().map(f => f.url()).join(' | '));
    await fr.waitForLoadState('load'); await page.waitForTimeout(1500);
    await fr.evaluate(([s, i]) => history.pushState({}, '', location.pathname.replace(/\/session\/.*$/, '') + '/session/' + i), [0, id2]);
    await page.waitForFunction(([k, i]) => JSON.parse(localStorage.getItem('northstar.code.chat.' + k)) === i, [seg, id2], { timeout: 8000 });
    log(`  ${name}: chat picked inside OpenCode remembered`);
    // 6. The bug: leave the workspace and come back -> same chat, not a new one.
    const shown = () => { const f = page.frames().find(f => f.url().startsWith(WS)); return f ? f.url() : ''; };   // where OpenCode really is
    await page.click('#wsProjects'); await page.waitForTimeout(800);
    await openFromProjects(); await page.waitForTimeout(800);
    assert(shown().endsWith('/session/' + id2), 're-entry shows ' + shown());
    // ...and after closing Northstar (a full reload), the same chat opens again.
    await page.reload({ waitUntil: 'load' }); await page.waitForTimeout(1500);
    if (await page.isHidden('#projGrid')) await page.click('#views button[data-view="code"]');
    await page.waitForSelector('#projGrid a.proj', { timeout: 60000 });
    await openFromProjects();
    assert((await frameSrc()).endsWith('/session/' + id2), 'after reload opened ' + (await frameSrc()));
    await page.waitForSelector('#wsAuth', { state: 'hidden', timeout: 15000 });
    await page.waitForFunction(() => document.querySelector('#wsChatName').textContent !== 'Chats', null, { timeout: 15000 });
    const n = (await api('/gw/code/chats?project=' + proj)).chats.length; assert(n === 2, `re-entry made a chat (${n})`);
    log(`  ${name}: left + re-entered, then reloaded + re-entered: still on ${id2}, still 2 chats`);
    // 7. Delete the open chat: Northstar moves to the other one; files stay.
    await menu(); await page.locator('#wsChatMenu .occ-row.cur .del').click();
    await page.waitForSelector('#wsChatMenu .occ-confirm'); await shot('3-confirm');
    await page.click('#wsChatMenu .occ-confirm [data-y]');
    await page.waitForFunction(i => ((document.querySelector('#wsStage iframe') || {}).src || '').endsWith('/session/' + i), id1, { timeout: 15000 });
    const left = (await api('/gw/code/chats?project=' + proj)).chats.map(c => c.id);
    assert(left.length === 1 && left[0] === id1, 'after delete: ' + left);
    log(`  ${name}: deleted the open chat, moved to ${id1}`);
    assert(!errs.length, errs.join('\n'));
  } catch (e) { await shot('failed').catch(() => {}); throw e; }
  finally { await wipe(); await ctx.close(); }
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
