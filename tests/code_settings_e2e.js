// Code > Settings on a page with a project open: the Code window stays put, and Private web search tells the truth.
// No desktop, no GPU: the page from this repo against a fake gateway, desktop and phone size.
//   node tests\code_settings_e2e.js [--shots]   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)
// Checks: a red switch far down the list, answered with either button, leaves the tabs and the workspace on screen (the
// focus going back to the hidden checkbox used to scroll the whole Code window out of its frame); turning Private web
// search on while Code runs says Code is not private yet, in Code's and in Chat's settings, until Restart Code; after
// it the switches say private; no script errors.
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const SHOTS = process.argv.includes('--shots') ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const ORIGIN = 'https://northstar.test';
const UI = { labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model']], steps: { fast: [4, 12, 8, ''] },
  engines: { voice: 'Test Voice', music: 'Test Music' }, defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast', preloadProfile: 'fast' };
const STATUS = { engine: 'code', ready: true, profile: null, image: 'off', llm: true, code: true, ws: true, chat_model: 'Test Chat', code_model: 'Test Chat',
  same_model: true, busy: 0, switching: null, pending: 0, tasks: 0, saved: 0, cost: { today_c: 1, idle_c: 1, w: 80 }, answering: 0, clip: null, parked: false, running: [],
  installed: { music: true, quality: true, edit: true, upscale: true, real: true, video: true, voice: true, fast: true, code: true, clip: true } };
const PROJ = { name: 'demo', path: 'C:\\Northstar\\Code\\demo', git: false, modified: 1765000000000 };

let AGENT, SEARCH, STARTED, applies;
const sig = () => SEARCH.enabled ? `private ${SEARCH.preview} ${SEARCH.fetch}` : 'usual';   // like Get-SearchCodeSig (llm-config.ps1)
const search = () => ({ ...SEARCH, installed: true, running: false, allEngines: ['duckduckgo', 'brave', 'bing'], setup: '', code: STARTED.split(' ')[0], codeWaits: STARTED !== sig() });
function reset() {
  AGENT = { websearch: true, webfetch: true, webfetch_ask: true, bash: 'ask', explain: true, fence: true, admin: false, habits: true, aboutpc: true, sandbox: false, folders: [], workspace: true, applying: false, mcp_share: 5, catalog: [],
    github: true, github_token: true, github_tools: { tools: 29, tokens: 10237, shown: false },
    mcp: [{ name: 'my-docs', title: 'my-docs', enabled: true, kind: 'remote', host: 'docs.example.com', asks: true, tools: { tools: 3, tokens: 276, shown: true } }, { name: 'new', title: 'new', enabled: true, kind: 'remote', host: 'new.example.com', asks: true }] };
  SEARCH = { enabled: false, route: 'tor', proxy: '', preview: true, fetch: true, chatPages: 2, engines: ['duckduckgo'], idleStopMin: 15, timeoutSec: 20, perMinute: 10 };
  STARTED = 'usual'; applies = 0;
}
const fake = async route => {
  const rq = route.request(), u = new URL(rq.url()), p = u.pathname, post = rq.method() === 'POST';
  const json = (o, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(o) });
  if (u.origin !== ORIGIN) {   // the workspace address: signed in, and a stand-in OpenCode page
    const cors = { 'access-control-allow-origin': ORIGIN, 'access-control-allow-credentials': 'true' };
    if (p === '/__northstar/check') return route.fulfill({ status: 204, headers: cors, body: '' });
    return route.fulfill({ status: 200, headers: cors, contentType: 'text/html', body: '<!doctype html><title>OpenCode</title><body style="background:#123;color:#fff">workspace' });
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
  if (p === '/gw/code/tree') return json({ project: 'demo', path: PROJ.path, files: [], count: 0, bytes: 0, last: 0, truncated: false });
  if (p === '/gw/code/all') return json({ projects: [PROJ], bytes: 0, free: 1e11 });
  if (p === '/gw/code/profile') return json({ text: '' });
  if (p === '/gw/code/settings/apply') { applies++; STARTED = sig(); return json({ ok: true, applying: true }, 202); }
  if (p === '/gw/code/settings') { if (post) for (const [k, v] of Object.entries(rq.postDataJSON() || {})) if (k in AGENT) AGENT[k] = v; return json(AGENT); }
  if (p === '/gw/search') { if (post) Object.assign(SEARCH, rq.postDataJSON()); return json(search()); }
  if (p.startsWith('/gw/') || p.startsWith('/llm/') || p.startsWith('/sdcpp/')) return post ? json({ ok: true }) : json({});
  return route.fulfill({ status: 404, body: '' });
};

(async () => {
  let fails = 0, runs = 0;
  const check = (ok, msg) => { runs++; if (!ok) fails++; console.log(`${ok ? 'ok  ' : 'FAIL'} ${msg}`); };
  let browser;
  try {
    try { browser = await chromium.launch({ channel: 'msedge' }); } catch { browser = await chromium.launch(); }
    for (const [sz, dev] of Object.entries({ desktop: { viewport: { width: 1366, height: 860 } }, phone: { ...devices['iPhone 13'] } })) {
      reset();
      const ctx = await browser.newContext({ ...dev, colorScheme: 'dark' });
      await ctx.route('**/*', fake);
      const page = await ctx.newPage(); const errs = [];
      page.on('pageerror', e => errs.push(String(e.stack || e).slice(0, 300)));
      const shot = async tag => { if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `code-settings-${sz}-${tag}.png`) }); };
      await page.goto(ORIGIN + '/#code', { waitUntil: 'domcontentloaded' });
      await page.waitForSelector('#projGrid a.proj', { timeout: 10000 });
      await page.locator('#projGrid a.proj', { hasText: 'demo' }).first().click();
      await page.waitForTimeout(1700);   // the workspace's first project check (every 1.5 s) starts the tabs fresh
      await page.locator('#wsTabs button[data-tab="set"]').click();
      await page.waitForFunction(() => { const s = document.querySelector('#agSearchBox'); return s && !s.hidden; }, null, { timeout: 5000 });
      await page.evaluate(() => document.querySelectorAll('#wsSet details').forEach(d => { d.open = true; }));

      // Add-ons say how much of the model's context their tools take, and when they are too big to be shown to it.
      await page.waitForFunction(() => document.querySelectorAll('#agMcp .ag-row').length > 1, null, { timeout: 10000 }).catch(() => {});   // the list comes in on its own, later than the rest on a busy machine
      const row = (await page.locator('#agMcp .ag-row').allTextContents()).map(t => t.replace(/\s+/g, ' ')), gh = await page.textContent('#agGithubNote');
      check(/3 tools, about 280 tokens in every message/.test(row[0]) && !/tools/.test(row[1].replace('Turn', '')), `${sz}: an add-on says what its tools take, a new one says nothing yet (${row.join(' / ')})`);
      check(/29 tools, about 10,200 tokens: over your limit, so the model searches for them/.test(gh), `${sz}: one that is too big says so (${gh})`);
      await page.fill('#agMcpShare', '10'); await page.dispatchEvent('#agMcpShare', 'change'); await page.waitForTimeout(300);
      check(AGENT.mcp_share === 10, `${sz}: and the limit can be changed`);
      await page.fill('#agMcpShare', '101'); await page.dispatchEvent('#agMcpShare', 'change'); await page.waitForTimeout(300);
      check(AGENT.mcp_share === 10 && await page.inputValue('#agMcpShare') === '10', `${sz}: a limit over 100 is not saved`);
      await shot('addons');

      // The Code window stays where it is.
      const where = () => page.evaluate(() => ({ tabs: Math.round(document.querySelector('#wsTabs').getBoundingClientRect().top), scrolled: document.querySelector('#codeWs').scrollTop }));
      const start = await where();
      for (const [btn, what] of [['#dangerNo', 'Keep asking me'], ['#dangerYes', 'Turn it on']]) {
        const sw = page.locator('#agFetchFreeRow .switch'); await sw.scrollIntoViewIfNeeded(); await sw.click();
        await page.waitForSelector('#dangerSheet[open]'); await page.click(btn); await page.waitForTimeout(500);
        const now = await where();
        await shot('after-' + btn.slice(1));
        check(now.tabs === start.tabs && now.scrolled === 0, `${sz}: "Open web pages without asking" > ${what}: the Code window stays on screen (tabs at ${now.tabs}, were ${start.tabs}; scrolled ${now.scrolled})`);
      }
      check(AGENT.webfetch_ask === false, `${sz}: and the switch was saved`);

      // Private web search, turned on while Code runs with its usual search.
      const note = id => page.evaluate(i => { const n = document.querySelector(i + ' .ps-wait'); return n ? n.textContent : ''; }, id);
      const small = id => page.evaluate(i => document.querySelector(i).closest('.toggle').querySelector('small').textContent, id);
      const main = page.locator('#agSearchBox .toggle .switch').first(); await main.scrollIntoViewIfNeeded(); await main.click();
      await page.waitForSelector('#privSheet[open]'); await page.click('#privYes');
      await page.waitForSelector('#agSearchBox .ps-wait', { timeout: 4000 }).catch(() => {});
      await shot('private-waits');
      check(SEARCH.enabled && /Not private in Code yet/.test(await note('#agSearchBox')) && /Not private in Code yet/.test(await note('#chatSearchBox')), `${sz}: on, but Code still runs the old search: Code's and Chat's settings say it is not private yet`);
      check(/not private/.test(await small('#agWebsearch')) && /not privately/.test(await small('#agWebfetch')), `${sz}: Code's own switches don't claim private either`);
      check(await page.isVisible('#agApplyRow'), `${sz}: Restart workspace is offered`);
      await page.locator('#agSearchBox .ps-wait button').click();
      await page.waitForFunction(() => !document.querySelector('.ps-wait'), null, { timeout: 8000 }).catch(() => {});
      check(applies === 1 && !(await note('#agSearchBox')) && !(await page.isVisible('#agApplyRow')), `${sz}: Restart Code restarts it once and the notes go`);
      check(/private search/.test(await small('#agWebsearch')) && /privately/.test(await small('#agWebfetch')) && !/not private/.test(await small('#agWebsearch')), `${sz}: now the switches say private`);
      await shot('private-on');
      // An option Code doesn't use needs no restart; turning private search off says Code stays private until its restart.
      await page.evaluate(() => PrivateSearch.load()); SEARCH.route = 'direct'; await page.evaluate(() => PrivateSearch.load());
      check(!(await note('#agSearchBox')), `${sz}: another route needs no restart (the gateway applies it)`);
      await page.locator('#agSearchBox .toggle .switch').first().click();
      await page.waitForSelector('#agSearchBox .ps-wait', { timeout: 4000 }).catch(() => {});
      check(!SEARCH.enabled && /still searches privately/.test(await note('#agSearchBox')), `${sz}: off: says Code stays private until it restarts`);
      check(errs.length === 0, `${sz}: no script errors${errs.length ? ' (' + errs[0] + ')' : ''}`);
      await ctx.close();
    }
  } catch (e) { fails++; console.error(e); }
  finally { if (browser) await browser.close(); }
  console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`); process.exit(fails ? 1 : 0);
})();
