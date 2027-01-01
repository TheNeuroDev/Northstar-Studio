// Code > Preview > Edit: change a Markdown or text file in place. No desktop, no GPU: the page from this repo against a
// fake gateway, desktop and phone size.
//   node tests\code_edit_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)
// Checks: Edit shows only for Markdown/text files; the editor opens with the file's text; Save sends project, path, the
// new text and the file's time; a save refused because the file changed (409) says so and keeps the typing; leaving a
// file with unsaved typing is refused; Cancel goes back to the preview; no script errors.
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const ORIGIN = 'https://northstar.test';
const UI = { labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model']], steps: { fast: [4, 12, 8, ''] },
  engines: { voice: 'Test Voice', music: 'Test Music' }, defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast', preloadProfile: 'fast' };
const STATUS = { engine: 'code', ready: true, profile: null, image: 'off', llm: true, code: true, ws: true, chat_model: 'Test Chat', code_model: 'Test Chat',
  same_model: true, busy: 0, switching: null, pending: 0, tasks: 0, saved: 0, cost: { today_c: 1, idle_c: 1, w: 80 }, answering: 0, clip: null, parked: false, running: [],
  installed: { music: true, quality: true, edit: true, upscale: true, real: true, video: true, voice: true, fast: true, code: true, clip: true } };
const PROJ = { name: 'demo', path: 'C:\\Northstar\\Code\\demo', git: false, modified: 1765000000000 };

let FILES, saves, refuse;
function reset() {
  FILES = { 'AGENTS.md': { text: '# Rules\n\n- be small\n', m: 1765000001000 }, 'notes.txt': { text: 'plain notes\n', m: 1765000002000 }, 'logo.png': { text: '', m: 1765000003000 } };
  saves = []; refuse = false;
}
function routes() {
  return async route => {
    const rq = route.request(), u = new URL(rq.url()), p = u.pathname;
    const json = (o, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(o) });
    if (u.origin !== ORIGIN) {   // the workspace address: signed in, and a blank OpenCode page
      const cors = { 'access-control-allow-origin': ORIGIN, 'access-control-allow-credentials': 'true' };
      if (p === '/__northstar/check') return route.fulfill({ status: 204, headers: cors, body: '' });
      return route.fulfill({ status: 200, headers: cors, contentType: 'text/html', body: '<!doctype html><title>OpenCode</title>' });
    }
    const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;
    if (file) { const f = path.join(WEB, file); return fs.existsSync(f) ? route.fulfill({ status: 200, body: fs.readFileSync(f), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.html') ? 'text/html' : 'application/json' }) : route.fulfill({ status: 404, body: '' }); }
    if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify(UI) + ';' });
    if (p === '/gw/status') return json(STATUS);
    if (p === '/gw/gallery') return json({ items: [], count: 0 });
    if (p === '/gw/chats') return json({ chats: [] });
    if (p === '/gw/memory') return json({ enabled: true, items: [] });
    if (p === '/gw/code/projects') return json({ root: 'C:\\Northstar\\Code', port: 8443, projects: [PROJ], publicHost: 'northstar.test' });
    if (p === '/gw/code/chats') return json({ chats: [{ id: 'ses_demo1', title: 'Demo chat', updated: 1765000000000 }] });
    if (p === '/gw/code/models') return json({ models: [], current: null });
    if (p === '/gw/code/tree') { const files = Object.entries(FILES).map(([k, f]) => ({ p: k, s: f.text.length, m: f.m }));
      return json({ project: 'demo', path: PROJ.path, files, count: files.length, bytes: 1, last: Math.max(...files.map(f => f.m)), truncated: false }); }
    if (p.startsWith('/gw/code/raw/demo/')) { const f = FILES[decodeURIComponent(p.slice(18))];
      return f ? route.fulfill({ status: 200, contentType: 'text/plain; charset=utf-8', body: f.text }) : route.fulfill({ status: 404, body: '' }); }
    if (p === '/gw/code/save') {
      const b = JSON.parse(rq.postData() || '{}'); saves.push(b);
      if (refuse) return json({ error: 'The file changed since you opened it (the agent may be working on it). Reload it, then edit again.', m: 9 }, 409);
      const f = FILES[b.path]; f.text = b.text; f.m += 1000; return json({ ok: true, m: f.m });
    }
    if (p === '/gw/code/all') return json({ projects: [PROJ], bytes: 0, free: 1e11 });
    if (p === '/gw/code/profile') return json({ text: '' });
    if (p === '/gw/code/settings') return json({ websearch: false, webfetch: false, bash: 'ask', explain: true, fence: true, admin: false, habits: true, aboutpc: true, sandbox: false, folders: [], github: false, github_token: false, workspace: true, mcp: [], catalog: [] });
    if (p.startsWith('/gw/') || p.startsWith('/llm/') || p.startsWith('/sdcpp/')) return rq.method() === 'GET' ? json({}) : json({ ok: true });
    return route.fulfill({ status: 404, body: '' });
  };
}

(async () => {
  let fails = 0, runs = 0;
  const check = (ok, msg) => { runs++; if (!ok) fails++; console.log(`${ok ? 'ok  ' : 'FAIL'} ${msg}`); };
  let browser;
  try {
    try { browser = await chromium.launch({ channel: 'msedge' }); } catch { browser = await chromium.launch(); }
    for (const [sz, dev] of Object.entries({ desktop: { viewport: { width: 1366, height: 860 } }, phone: { ...devices['iPhone 13'] } })) {
      reset();
      const ctx = await browser.newContext({ ...dev, colorScheme: 'dark' });
      await ctx.route('**/*', routes());
      const page = await require('./arrive')(ctx.newPage()); const errs = [];
      page.on('pageerror', e => errs.push(String(e.stack || e).slice(0, 300)));
      await page.goto(ORIGIN + '/#code', { waitUntil: 'domcontentloaded' });
      await page.waitForSelector('#projGrid a.proj', { timeout: 10000 });
      await page.locator('#projGrid a.proj', { hasText: 'demo' }).first().click();
      await page.waitForTimeout(1700);   // the workspace's first project check (every 1.5 s) starts the tabs fresh
      await page.click('#wsTabs [data-tab="art"]');
      await page.locator('#artList .art-row', { hasText: 'logo.png' }).click();
      await page.waitForTimeout(300);
      check(await page.locator('#prevEdit').isHidden(), `${sz}: no Edit button for an image`);
      await page.selectOption('#prevFile', 'AGENTS.md');
      await page.waitForSelector('#prevBody .prev-md');
      check(await page.locator('#prevEdit').isVisible(), `${sz}: Edit shows for a Markdown file`);
      await page.click('#prevEdit');
      const box = page.locator('#prevBody textarea.prev-edit');
      await box.waitFor();
      check(await box.inputValue() === FILES['AGENTS.md'].text, `${sz}: the editor opens with the file's text`);
      const saveBtn = page.locator('.prev-edit-bar .btn.primary');
      check(await saveBtn.isDisabled(), `${sz}: Save waits for a change`);
      await box.fill('# Rules\n\n- be small\n- test it\n');
      // Leaving with unsaved typing is refused (the select snaps back, the editor stays).
      await page.selectOption('#prevFile', 'notes.txt');
      await page.waitForTimeout(200);
      check(await box.isVisible() && await page.inputValue('#prevFile') === 'AGENTS.md', `${sz}: switching files with unsaved typing is refused`);
      // A refused save keeps the typing.
      refuse = true; await saveBtn.click(); await page.waitForTimeout(300);
      const toastText = await page.evaluate(() => document.body.innerText);
      check(/changed since you opened it/.test(toastText) && (await box.inputValue()).includes('test it'), `${sz}: a file changed meanwhile: save refused, typing kept`);
      refuse = false; await saveBtn.click(); await page.waitForTimeout(300);
      const last = saves[saves.length - 1] || {};
      check(last.project === 'demo' && last.path === 'AGENTS.md' && last.text.includes('- test it') && last.m === 1765000001000, `${sz}: Save sends project, path, text and the file's time (${JSON.stringify(last).slice(0, 120)})`);
      check(FILES['AGENTS.md'].text.includes('- test it') && await saveBtn.isDisabled(), `${sz}: saved, nothing left to save`);
      // Saving again uses the new time the gateway answered.
      await box.fill(FILES['AGENTS.md'].text + '- again\n'); await saveBtn.click(); await page.waitForTimeout(300);
      check(saves[saves.length - 1].m === 1765000002000, `${sz}: a second save sends the file's new time`);
      if (process.env.SHOTS) await page.screenshot({ path: path.join(__dirname, `code-edit-${sz}.png`) });
      await page.click('.prev-edit-bar .btn:not(.primary)');
      await page.waitForSelector('#prevBody .prev-md');
      check(await page.locator('#prevBody textarea').count() === 0 && /again/.test(await page.locator('#prevBody .prev-md').innerText()), `${sz}: Cancel goes back to the preview, with the saved text`);
      await page.selectOption('#prevFile', 'notes.txt');
      await page.waitForSelector('#prevBody .prev-text');
      check(await page.locator('#prevEdit').isVisible(), `${sz}: Edit shows for a text file`);
      check(!errs.length, `${sz}: no script errors${errs.length ? ': ' + errs.join(' | ') : ''}`);
      await ctx.close();
    }
  } catch (e) { check(false, 'test crashed: ' + (e && e.stack || e)); }
  if (browser) await browser.close();
  console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`);
  process.exit(fails ? 1 : 0);
})();
