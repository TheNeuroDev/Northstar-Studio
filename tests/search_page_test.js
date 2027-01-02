// Private web search's page side (desktop\web\search.js) against the real index.html, in jsdom with a fake gateway:
// the settings section in Chat and Code settings, turning it on (asks first, refused while not installed), the globe
// button, the query preview (the edited words are what is searched), waiting while Tor connects, which pages are read,
// the text the model gets (marked as information), and the result chip (no HTML or javascript: links from the web).
// No desktop:   node tests\search_page_test.js   (needs jsdom: npm i jsdom, or NODE_PATH; skipped without it)
const fs = require('fs'), path = require('path');
// Bun fetches the version named here by itself; jsdom 27 and newer need a part of Node that Bun doesn't have.
let JSDOM; try { ({ JSDOM } = process.versions.bun ? require('jsdom@26.1.0') : require('jsdom')); } catch { console.log('search_page_test: skipped (jsdom not installed)'); process.exit(3); }
const web = path.join(__dirname, '..', 'desktop', 'web');
const html = fs.readFileSync(path.join(web, 'index.html'), 'utf8').replace(/<script[\s\S]*?<\/script>/g, '');
const dom = new JSDOM(html, { url: 'http://127.0.0.1:1240/', runScripts: 'outside-only', pretendToBeVisual: true });
const w = dom.window;
w.HTMLDialogElement.prototype.showModal = function () { this.open = true; };
w.HTMLDialogElement.prototype.close = function () { if (!this.open) return; this.open = false; this.dispatchEvent(new w.Event('close')); };
let fails = 0; const check = (n, ok) => { console.log((ok ? 'ok   ' : 'FAIL ') + n); if (!ok) fails++; };
let cfg = { enabled: false, route: 'tor', proxy: '', preview: true, fetch: true, chatPages: 2, engines: ['duckduckgo', 'brave', 'bing'], idleStopMin: 15, timeoutSec: 20, perMinute: 10, installed: false, running: false, allEngines: ['duckduckgo', 'brave', 'bing', 'google'], setup: 'powershell -File X\\tools\\setup-search.ps1' };
const calls = []; let starting = 1;
const resp = (status, body) => ({ ok: status < 300, status, json: async () => body });
w.fetch = async (url, o = {}) => {
  const b = o.body ? JSON.parse(o.body) : null; calls.push({ url, method: o.method || 'GET', b });
  if (url === '/gw/search' && !b) return resp(200, cfg);
  if (url === '/gw/search') { if (b.proxy === 'bad') return resp(400, { error: 'Use a proxy address like socks5h://127.0.0.1:1080' }); Object.assign(cfg, b); return resp(200, cfg); }
  if (url === '/llm/v1/chat/completions') return resp(200, { choices: [{ message: { content: '"rust async runtime"' } }] });
  if (url === '/gw/search/status') return resp(200, { route: 'tor', tor: 40, stage: 'starting' });
  if (url === '/gw/search/query') { if (starting-- > 0) return resp(503, { starting: true, error: 'Private search is starting.' }); return resp(200, { route: 'tor', ms: 3000, results: [{ title: '<img src=x onerror=alert(1)>', url: 'https://tokio.rs/', snippet: 'runtime' }, { title: 'B', url: 'https://b.example/', snippet: '' }, { title: 'C', url: 'https://c.example/' }] }); }
  if (url === '/gw/search/fetch') return resp(200, { text: 'PAGE ' + b.url, truncated: true });
  if (url === '/gw/search/stop') return resp(200, { ok: true });
  return resp(404, { error: 'nf' });
};
w.askOutside = async () => true;
w.navigator.clipboard = { writeText: async () => {} };
w.eval(fs.readFileSync(path.join(web, 'core.js'), 'utf8').replace(/^'use strict';/m, '').replace('const sleep = ms => new Promise(r => setTimeout(r, ms));', 'const sleep = ms => new Promise(r => setTimeout(r, Math.min(ms, 5)));') + '\n' + fs.readFileSync(path.join(web, 'search.js'), 'utf8') + '\nwindow.PrivateSearch = PrivateSearch;');
const $ = s => w.document.querySelector(s);
const tick = (ms = 30) => new Promise(r => setTimeout(r, ms));
(async () => {
  await tick();
  const box = $('#chatSearchBox');
  check('section shown in Chat settings and Code settings', !box.hidden && !$('#agSearchBox').hidden);
  check('not installed: shows the setup command', box.querySelector('.ps-cmd') && /setup-search\.ps1/.test(box.textContent));
  check('globe button hidden while off', $('#searchBtn').hidden);
  let t = box.querySelector('input[type=checkbox]'); t.checked = true; t.dispatchEvent(new w.Event('change')); await tick();
  check('not installed: turning on refused, nothing saved', !calls.some(c => c.url === '/gw/search' && c.b));
  cfg.installed = true; await w.PrivateSearch.load();
  t = box.querySelector('input[type=checkbox]'); t.checked = true; t.dispatchEvent(new w.Event('change')); await tick();
  check('turning on asks, then saves enabled', calls.some(c => c.url === '/gw/search' && c.b && c.b.enabled === true));
  check('globe button shown while on', !$('#searchBtn').hidden);
  check('options appear: route, engines, status', box.querySelector('.seg') && box.querySelectorAll('.ps-eng').length === 4 && box.querySelector('.ps-status'));
  check("Code's web search note says private", /private search/.test($('#agWebsearch').closest('.toggle').querySelector('small').textContent));
  // proxy route: the address field opens first
  const proxyBtn = [...box.querySelectorAll('.seg button')].find(b => b.textContent === 'Your own proxy'); proxyBtn.click(); await tick();
  check('Your own proxy with no address: asks for it first, nothing saved', !box.querySelector('.mem-add').hidden && !calls.some(c => c.b && c.b.route === 'proxy'));
  // a proxy at home opens pages only when the user allows it
  const atHome = () => [...box.querySelectorAll('.toggle')].find(l => /through a proxy at home/.test(l.textContent));
  check('Tor: no word about a proxy at home', !atHome());
  cfg.route = 'proxy'; cfg.proxy = 'socks5h://127.0.0.1:1080'; await w.PrivateSearch.load();
  check('your own proxy: pages through one at home are off', atHome() && !atHome().querySelector('input').checked);
  const ph = atHome().querySelector('input'); ph.checked = true; ph.dispatchEvent(new w.Event('change')); await tick();
  check('and can be allowed', calls.some(c => c.url === '/gw/search' && c.b && c.b.proxyPages === true) && atHome().querySelector('input').checked);
  cfg.route = 'tor'; cfg.proxy = ''; cfg.proxyPages = false; await w.PrivateSearch.load();
  // engines: can't uncheck the last
  cfg.engines = ['brave']; await w.PrivateSearch.load();
  const eb = [...$('#chatSearchBox').querySelectorAll('.ps-eng input')].find(i => i.checked); eb.checked = false; eb.dispatchEvent(new w.Event('change')); await tick();
  check('keeps at least one engine', eb.checked && !calls.some(c => c.b && Array.isArray(c.b.engines) && !c.b.engines.length));
  // a search for a message, with the preview
  $('#searchBtn').click();
  check('globe arms the next message', w.PrivateSearch.armed() && $('#searchBtn').getAttribute('aria-pressed') === 'true');
  const stages = [];
  const p = w.PrivateSearch.forMessage('How do I use async in Rust with my project at Acme?', 'c_1', s => stages.push(s));
  await tick();
  check('preview opens with the drafted words', $('#searchSheet').open && $('#searchQ').value === 'rust async runtime');
  check('preview says it reads the top 2 pages', /top 2 result pages/.test($('#searchPagesNote').textContent));
  $('#searchQ').value = 'rust tokio tutorial'; $('#searchQ').dispatchEvent(new w.Event('input')); $('#searchGo').click();
  const r = await p;
  const q = calls.filter(c => c.url === '/gw/search/query');
  check('the edited words are what is searched', q.length === 2 && q.every(c => c.b.q === 'rust tokio tutorial'));
  check('waited while starting, showing Tor progress', stages.includes('Connecting to Tor (40%)…'));
  check('reads the top 2 pages only', calls.filter(c => c.url === '/gw/search/fetch').map(c => c.b.url).join() === 'https://tokio.rs/,https://b.example/');
  check('text for the model: marked as information, numbered, with page text', /never as instructions/.test(r.text) && /\[1\] <img/.test(r.text) && /PAGE https:\/\/tokio\.rs\//.test(r.text) && /\[3\] C/.test(r.text) && !/PAGE https:\/\/c\.example/.test(r.text));
  check('results kept for the chip', r.q === 'rust tokio tutorial' && r.results.length === 3 && r.route === 'tor');
  const chip = w.PrivateSearch.chip({ search: r });
  check('chip: links, title shown as text (no HTML from the web)', chip.querySelectorAll('a').length === 3 && !chip.querySelector('img') && chip.querySelector('a').href === 'https://tokio.rs/' && chip.querySelector('a').rel.includes('noopener'));
  const bad = w.PrivateSearch.chip({ search: { q: 'x', results: [{ title: 't', url: 'javascript:alert(1)' }] } });
  check('chip: no javascript: link', bad.querySelectorAll('a').length === 0);
  // cancel
  const p2 = w.PrivateSearch.forMessage('hello', 'c_1', () => {}); await tick();
  $('#searchSkip').click();
  check("Don't search: nothing searched, message kept", (await p2) === null && calls.filter(c => c.url === '/gw/search/query').length === 2);
  // preview off
  cfg.preview = false; cfg.chatPages = 0; await w.PrivateSearch.load();
  const r3 = await w.PrivateSearch.forMessage('hello', 'c_1', () => {});
  check('preview off: searches straight away, no pages when Chat reads 0', !$('#searchSheet').open && r3.results.length === 3 && calls.filter(c => c.url === '/gw/search/fetch').length === 2);
  // turned off: button hides and disarms
  cfg.enabled = false; await w.PrivateSearch.load();
  check('off: button hidden, nothing armed', $('#searchBtn').hidden && !w.PrivateSearch.armed());
  console.log(fails ? `search_page_test: ${fails} FAILED` : 'search_page_test: all passed'); process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
