// Fast page test with NO desktop and NO GPU: the page files come from this repo and every /gw/* and /llm/* call is
// answered by a fake gateway inside the test. Runs in about 30 s, at desktop size and at iPhone 13 size.
//   cd %TEMP%\northstar-e2e && npm i playwright-core   (once; uses the installed Microsoft Edge)
//   node "<repo>\tests\page_mock_e2e.js" [--shots]      (NODE_PATH=%TEMP%\northstar-e2e\node_modules if run from elsewhere)
// Checks: the page loads with no script errors; Studio, Chat, Code and Archive open; a chat answer streams in and
// renders (including a U+2028 line separator inside a list, which once froze phones: tests\md_fuzz.js covers md()
// itself) with Regenerate, To Studio and its speed under it; the page stays responsive afterwards; quick Chat/Code taps don't send a switch each;
// a reload picks a running job back up, and a job lost to a desktop restart says so; a gateway that answers 503 shows no script errors either;
// Chat memory: "Remember that…" saves a note that the next request carries, the memory sheet lists it by topic, moves, edits,
// searches, forgets with Undo and clears all; Code has no workspace button;
// Code Settings: web search and add-ons ask "Leave private mode?" before turning on, add-ons add and remove;
// Archive select mode: tick 3 tiles, delete (two taps), Undo brings them back; Select all covers every match, not only the tiles on screen.
const { chromium, devices } = require('playwright-core');
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const SHOTS = process.argv.includes('--shots') ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const ORIGIN = 'http://northstar.test';
const log = m => console.log(m);
let USES = 0;   // POST /gw/use calls (model switches) the page sent
let NT = null, NTSENT = 0;   // fake phone-ping settings, test pings sent
let MEM = [], MEMAUTO = true, MEMON = true, LAST_START = null;   // fake Chat memory notes, and the last /gw/llm/start body
let RUNNING = [], TASKS = {};   // work the fake desktop says is running, and its /gw/task answers
// A fake archive of 60 images (more than one page of 40 tiles), newest first; DELETED keeps what Undo can bring back.
const mkGallery = () => Array.from({ length: 60 }, (_, i) => ({ id: `job${60 - i}-0`, job: `job${60 - i}`, kind: 'image', mode: 'generate',
  file: `2026-12/img${60 - i}.png`, thumb: `thumbs/2026-12/img${60 - i}.jpg`, prompt: `test picture ${60 - i}`, width: 512, height: 512, created: 1765000000000 + (60 - i) * 1000 }));
let GALLERY = mkGallery(), DELETED = [];
// Fake Code settings with the built-in add-on list (the real one: gw\code.ps1 Code-SettingsOut).
const mock = require('./mock.js'), mkAgent = () => ({ ...mock.codeSettings(), workspace: true });
let OWNER = false;   // is the page open at the computer itself? A phone may not loosen Code's wall (mock.js ownerOnly)
let AGENT = mkAgent(), PROFILE = '', KEYS = {};   // KEYS: add-on keys the page sent (name -> value)

// A small, generic image setup (the real one comes from C:\Northstar\Engine\config\models.json).
const UI = { labels: { fast: 'Test Fast', slow: 'Test Slow' }, picker: [['fast', 'Fast', 'test model'], ['slow', 'Slow', 'test model']],
  steps: { fast: [4, 12, 8, ''], slow: [10, 40, 20, ''] }, engines: { voice: 'Test Voice', music: 'Test Music' },
  defaultModel: 'fast', editProfile: 'slow', fallbackProfile: 'fast', preloadProfile: 'fast' };
const STATUS = { engine: 'llm', ready: true, profile: null, profile_label: null, image: 'off', llm: true, code: true,
  chat_model: 'Test Chat', code_model: 'Test Chat', same_model: true, busy: 0, switching: null, pending: 0, tasks: 0, saved: 0,
  cost: { today_c: 1.2, idle_c: 3.4, w: 80 }, answering: 0, clip: null, parked: false,
  installed: { music: true, quality: true, edit: true, upscale: true, real: true, video: true, voice: true, fast: true, slow: true, code: true, clip: true } };
let ANSWER = 'Here you go:\n\n- first item\u2028still the first item\n- second item\n\n**Done.**';
const sse = () => {
  const ev = d => 'data: ' + JSON.stringify({ choices: [{ delta: d }] }) + '\n\n';
  let s = '';
  for (let k = 0; k < 5; k++) s += ev({ reasoning_content: 'thinking step ' + k + '. ' });
  for (const part of ANSWER.match(/[\s\S]{1,12}/g)) s += ev({ content: part });
  return s + 'data: ' + JSON.stringify({ timings: { predicted_per_second: 42 } }) + '\n\ndata: [DONE]\n\n';
};

async function fakeGateway(route, mode) {
  const u = new URL(route.request().url()), p = u.pathname, m = route.request().method();
  const json = (o, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(o) });
  const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;   // any page file, like the gateway
  if (file) return route.fulfill({ status: 200, body: fs.readFileSync(path.join(WEB, file)), headers: p === '/' ? { 'content-security-policy': require('./csp').rule(fs.readFileSync(path.join(WEB, file), 'utf8'), new URL(ORIGIN).host) } : {}, contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.html') ? 'text/html' : 'application/json' });
  if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify(UI) + ';' });
  if (mode === 'down' && (p.startsWith('/gw/') || p.startsWith('/llm/'))) return json({ error: 'The gateway is not running.' }, 503);
  if (p === '/gw/status') return json({ ...STATUS, saved: GALLERY.length, running: RUNNING });
  if (m === 'GET' && p.startsWith('/gw/task/')) { const t = TASKS[decodeURIComponent(p.slice(9))]; return t ? json(t) : json({ error: 'Unknown task.' }, 404); }
  if (p === '/gw/use') { USES++; return json({ ok: true, ready: true }); }
  if (p === '/gw/gallery') return json({ items: GALLERY, count: GALLERY.length });
  if (m === 'POST' && (p === '/gw/delete' || p === '/gw/restore')) {
    const want = new Set((route.request().postDataJSON() || {}).ids || []);
    const [from, keep] = p === '/gw/delete' ? [GALLERY, 'GALLERY'] : [DELETED, 'DELETED'];
    const moved = from.filter(g => want.has(g.id));
    if (keep === 'GALLERY') { GALLERY = GALLERY.filter(g => !want.has(g.id)); DELETED.push(...moved); }
    else { DELETED = DELETED.filter(g => !want.has(g.id)); GALLERY = [...GALLERY, ...moved].sort((a, b) => b.created - a.created); }
    const ids = moved.map(g => g.id);
    return json(p === '/gw/delete' ? { removed: ids.length, ids } : { restored: ids.length, ids });
  }
  if (p === '/gw/notify' || p.startsWith('/gw/notify/')) {
    NT = NT || { on: false, server: 'https://ntfy.sh', topic: 'northstar-0123456789abcdef0123', details: true, quiet: { on: false, from: '22:00', to: '07:00' }, types: { studio: true, codeDone: true, codeAsk: true, agent: true } };
    const out = () => json(Object.assign({}, NT, { labels: { studio: 'Studio jobs finish or fail', codeDone: 'Code finishes a reply', codeAsk: 'Code needs your OK', agent: 'The Code agent sends you a ping' }, coming: [{ what: 'Studio: music', ping: NT.on && NT.types.studio }], error: '', click: true }));
    if (m === 'GET') return out();
    const b = route.request().postDataJSON() || {};
    if (p === '/gw/notify/test') NTSENT++;
    if (p === '/gw/notify') { for (const k of ['on', 'details', 'server']) if (k in b) NT[k] = b[k]; if (b.types) Object.assign(NT.types, b.types); if (b.quiet) Object.assign(NT.quiet, b.quiet); }
    return out();
  }
  const memOut = x => json(Object.assign({ enabled: MEMON, auto: MEMAUTO, items: MEM }, x));
  if (p === '/gw/memory') return memOut();
  if (m === 'POST' && p === '/gw/memory/add') { const b = route.request().postDataJSON(); const it = { id: 'm_' + String(MEM.length).padStart(12, '0'), text: b.text.trim(), at: Date.now(), from: b.from, topic: b.topic || 'other' }; MEM.push(it); return memOut({ item: it }); }
  if (m === 'POST' && p === '/gw/memory/edit') { const b = route.request().postDataJSON(), it = MEM.find(x => x.id === b.id); if ('text' in b) it.text = b.text; if ('topic' in b) it.topic = b.topic; return memOut({ item: it }); }
  if (m === 'POST' && p === '/gw/memory/restore') { for (const it of route.request().postDataJSON().items) if (!MEM.some(x => x.id === it.id)) MEM.push(it); return memOut(); }
  if (m === 'POST' && p === '/gw/memory/delete') { const ids = route.request().postDataJSON().ids; MEM = MEM.filter(x => !ids.includes(x.id)); return memOut(); }
  if (m === 'POST' && p === '/gw/memory/auto') { MEMAUTO = !!route.request().postDataJSON().on; return memOut(); }
  if (m === 'POST' && p === '/gw/memory/enabled') { MEMON = !!route.request().postDataJSON().on; return memOut(); }
  if (p === '/gw/chats') return json({ chats: [] });
  if (p.startsWith('/gw/chats/')) return json({ ok: true });
  if (m === 'GET' && p === '/gw/code/settings') return json(AGENT);
  if (m === 'POST' && p === '/gw/code/settings') {
    const b = route.request().postDataJSON() || {};
    if (!OWNER && mock.ownerOnly(b, AGENT)) return json({ error: mock.OWNER_ONLY }, 403);
    for (const k of ['websearch', 'webfetch', 'webfetch_ask', 'github', 'explain', 'bash', 'fence', 'admin', 'habits', 'bigjobs', 'loopguard', 'loop_reads', 'loop_compactions', 'freshsummary', 'aboutpc', 'pastchats']) if (k in b) AGENT[k] = b[k];
    if (b.folders) AGENT.folders = b.folders.map(f => ({ path: f.path, write: !!f.write, exists: true }));
    if (b.mcp_add && b.mcp_add.catalog === 'context7') { AGENT.mcp.push({ name: 'context7', title: 'Library docs (Context7)', enabled: true, kind: 'remote', host: 'mcp.context7.com', builtin: true, asks: false, token: false }); AGENT.catalog[0].added = true; }
    if (b.mcp_add && b.mcp_add.name && b.mcp_add.command) { if (b.mcp_add.key) KEYS[b.mcp_add.name] = b.mcp_add.key; AGENT.mcp.push({ name: b.mcp_add.name, title: b.mcp_add.name, enabled: true, kind: 'local', host: '', builtin: false, asks: true, token: !!b.mcp_add.key, command: b.mcp_add.command, key_env: b.mcp_add.key_env || '' }); }
    else if (b.mcp_add && b.mcp_add.name) { if (!/^https:/.test(b.mcp_add.url)) return json({ error: 'Address: paste the full server address, starting with https://' }, 400); if (b.mcp_add.key) KEYS[b.mcp_add.name] = b.mcp_add.key; AGENT.mcp.push({ name: b.mcp_add.name, title: b.mcp_add.name, enabled: true, kind: 'remote', host: new URL(b.mcp_add.url).host, builtin: false, asks: true, token: !!b.mcp_add.key }); }
    if (b.key) { const k = b.key; if (k.value) KEYS[k.name] = k.value; else delete KEYS[k.name];
      if (k.name === 'github') { AGENT.github_token = !!k.value; if (k.value) AGENT.github = true; } else AGENT.mcp.forEach(x => { if (x.name === k.name) x.token = !!k.value; }); }
    if (b.mcp_remove) AGENT.mcp = AGENT.mcp.filter(x => x.name !== b.mcp_remove);
    return json(AGENT);
  }
  if (p === '/gw/code/profile') { if (m === 'POST') PROFILE = String((route.request().postDataJSON() || {}).text || '').trim(); return json({ text: PROFILE }); }
  if (p === '/gw/code/all') return json({ projects: [], bytes: 0, free: 1e11 });
  if (p === '/gw/code/projects') return json({ projects: [], publicHost: 'northstar.test' });
  if (p === '/gw/code/models') return json({ models: [], current: null });
  if (p === '/gw/code/chats') return json({ chats: [] });
  if (p === '/gw/energy') return json(mock.energy());
  if (p.startsWith('/gw/energy/details')) return json(mock.energyDetails());
  if (p === '/gw/voice/voices') return json({ voices: [] });
  if (p === '/gw/llm/start') { LAST_START = route.request().postDataJSON(); return json({ ok: true }); }
  if (p.startsWith('/gw/llm/stream/')) return route.fulfill({ status: 200, contentType: 'text/event-stream', body: sse() });
  if (p.startsWith('/llm/')) return json({ choices: [{ message: { content: 'Mock title' } }] });
  if (p.startsWith('/gw/') || p.startsWith('/sdcpp/')) return m === 'GET' ? json({}) : json({ ok: true });
  return route.fulfill({ status: 404, body: '' });
}

(async () => {
  const browser = await chromium.launch({ channel: 'msedge' });
  let fails = 0;
  const check = (ok, what) => { log((ok ? 'ok   ' : 'FAIL ') + what); if (!ok) fails++; };
  for (const [name, opts] of [['desktop', { viewport: { width: 1366, height: 900 } }], ['phone', devices['iPhone 13']]]) {
    for (const mode of ['up', 'down']) {
      const ctx = await browser.newContext({ ...opts, colorScheme: 'dark' });
      await ctx.route('**/*', r => fakeGateway(r, mode));
      const page = await require('./arrive')(ctx.newPage()); const errs = [];
      page.on('pageerror', e => errs.push(String(e).slice(0, 200))); require('./csp').watch(page, errs);
      const shot = async tag => { if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `mock-${name}-${mode}-${tag}.png`) }); };
      await page.goto(ORIGIN + '/', { waitUntil: 'domcontentloaded' });
      await page.waitForTimeout(1500); await shot('studio');
      if (mode === 'down') {
        check(await page.waitForFunction(() => /can.t reach|unreachable/i.test(document.body.innerText), null, { timeout: 8000 }).then(() => true, () => false), `${name}: page loads while the gateway answers 503, and says it can't be reached`);
        check(errs.length === 0, `${name}, gateway down: no script errors${errs.length ? ' (' + errs[0] + ')' : ''}`);
        await ctx.close(); continue;
      }
      for (const v of ['chat', 'code', 'archive', 'studio']) {
        if (v === 'archive') await page.evaluate(() => document.querySelector('#railArch').click()); else await page.goto(ORIGIN + '/#' + v, { waitUntil: 'domcontentloaded' });
        await page.waitForTimeout(900); await shot(v);
        const at = await page.evaluate(() => document.body.dataset.view), own = { chat: '#chatInput', code: '#codeNew', archive: '#grid .tile', studio: '#canvas' }[v];
        check(at === (v === 'archive' ? 'studio' : v) && await page.locator(own).first().isVisible(), `${name}: ${v} opens (${at})`);
        if (v === 'chat') { const hero = await page.textContent('#chatHero p'); check(!/with no filters/i.test(hero) && /depends on the model/.test(hero), `${name}: Chat's welcome says filtering depends on the model, not "no filters"`); }
      }
      // Phone pings: off by default; turning them on asks "Leave private mode?" first, then shows the setup.
      NT = null; NTSENT = 0;
      await page.click('#notifyBtn'); await page.waitForTimeout(300);
      check(await page.isVisible('#notifySheet') && !(await page.isChecked('#ntOn')) && !(await page.isVisible('#ntSetup')), `${name}: phone pings open from the bell, off by default`);
      await page.evaluate(() => document.querySelector('#ntOn').click());
      check(await page.isVisible('#privSheet'), `${name}: turning pings on asks before leaving private mode`);
      // The open sheet asks the gateway again every 5 seconds, also behind this question: a yes after that still counts.
      await page.evaluate(() => Notify.load());
      await page.click('#privYes');
      await page.waitForFunction(() => !document.querySelector('#ntSetup').hidden, null, { timeout: 3000 }).catch(() => {});
      check(NT.on && (await page.textContent('#ntTopic')) === NT.topic && await page.isHidden('#ntSrvNote'), `${name}: pings on, the topic shows`);
      await page.click('#ntTest'); await page.waitForFunction(() => /Sent/.test(document.querySelector('#ntTestNote').textContent), null, { timeout: 3000 }).catch(() => {});
      check(NTSENT === 1, `${name}: Send a test ping reaches the gateway`);
      check(await page.locator('#ntTypes .toggle').count() === 4 && /pings when done/.test(await page.textContent('#ntComing')), `${name}: a switch per ping type, and Coming up lists what's running`);
      await page.evaluate(() => document.querySelector('#ntTypes input').click());
      for (let i = 0; i < 30 && NT.types.studio; i++) await page.waitForTimeout(100);
      check(NT.types.studio === false, `${name}: a ping type can be turned off`);
      const fits = await page.evaluate(() => { const r = document.querySelector('#notifyBtn').getBoundingClientRect(); return r.right <= innerWidth && r.width > 0; });
      check(fits, `${name}: the bell fits in the top bar`);
      await shot('notify');
      await page.keyboard.press('Escape');
      // Code > Settings: anything that reaches the internet asks "Leave private mode?" first; add-ons add and remove.
      AGENT = mkAgent(); OWNER = name === 'desktop';
      await page.goto(ORIGIN + '/#code', { waitUntil: 'domcontentloaded' }); await page.waitForTimeout(700);
      // The fake desktop has no Code model loaded: show the workspace so the Settings tab is on screen.
      await page.evaluate(() => { document.querySelector('.codev').dataset.state = 'workspace'; document.querySelector('[data-tab="set"]').click(); });
      await page.waitForFunction(() => document.querySelector('#agAdd') && document.querySelector('#agMcp .ag-empty'), null, { timeout: 5000 }).catch(() => {});
      await page.evaluate(() => document.querySelector('#agWebsearch').click());
      check(await page.isVisible('#privSheet'), `${name}: turning on web search asks "Leave private mode?" first`);
      await shot('private-ask');
      await page.click('#privNo');
      // The dialog's close event (which unticks the box) fires on the next task, not inside the click: wait for it.
      await page.waitForFunction(() => !document.querySelector('#privSheet').open && !document.querySelector('#agWebsearch').checked, null, { timeout: 2000 }).catch(() => {});
      check(!AGENT.websearch && !(await page.isChecked('#agWebsearch')), `${name}: Keep it private leaves web search off`);
      // What the agent knows: both switches on by default; the profile saves only when it changed.
      check(await page.isChecked('#agHabits') && await page.isChecked('#agAboutPc'), `${name}: work habits and about-this-PC are on by default`);
      check(await page.isDisabled('#agProfileSave'), `${name}: Save profile waits for a change`);
      await page.fill('#agProfile', '  I like short answers.  ');
      await page.click('#agProfileSave');
      await page.waitForFunction(() => /Saved/.test(document.querySelector('#agProfileNote').textContent), null, { timeout: 3000 }).catch(() => {});
      check(PROFILE === 'I like short answers.' && await page.isDisabled('#agProfileSave'), `${name}: Save profile saves the text and waits for the next change`);
      PROFILE = '';
      await page.evaluate(() => document.querySelector('#agHabits').click());
      for (let i = 0; i < 30 && AGENT.habits !== false; i++) await page.waitForTimeout(100);
      check(AGENT.habits === false, `${name}: work habits can be turned off`);
      await page.fill('#agLoopReads', '5'); await page.dispatchEvent('#agLoopReads', 'change');
      for (let i = 0; i < 30 && AGENT.loop_reads !== 5; i++) await page.waitForTimeout(100);
      check(AGENT.loop_reads === 5, `${name}: the loop breaker's limit can be changed`);
      await page.evaluate(() => document.querySelector('#agLoop').click());
      for (let i = 0; i < 30 && AGENT.loopguard !== false; i++) await page.waitForTimeout(100);
      await page.waitForSelector('#agLoopLimits', { state: 'hidden', timeout: 3000 }).catch(() => {});   // the page hides them once the answer is there
      check(AGENT.loopguard === false && await page.isHidden('#agLoopLimits'), `${name}: the loop breaker can be turned off, its limits hide`);
      check(await page.isChecked('#agFresh'), `${name}: up-to-date summaries are on by default`);
      await page.evaluate(() => document.querySelector('#agFresh').click());
      for (let i = 0; i < 30 && AGENT.freshsummary !== false; i++) await page.waitForTimeout(100);
      check(AGENT.freshsummary === false, `${name}: up-to-date summaries can be turned off`);
      check(await page.isChecked('#agPastChats'), `${name}: searching earlier chats is on by default`);
      await page.evaluate(() => document.querySelector('#agPastChats').click());
      for (let i = 0; i < 30 && AGENT.pastchats !== false; i++) await page.waitForTimeout(100);
      check(AGENT.pastchats === false, `${name}: searching earlier chats can be turned off`);
      // Memory shared with Chat: both switches on by default; turning auto-save off reaches the gateway.
      MEMAUTO = true; MEMON = true;
      check(await page.isChecked('#agMem') && await page.isChecked('#agMemAuto') && /Shared with Chat/.test(await page.textContent('#agMemNote')), `${name}: Code shows the shared memory switches, on`);
      await page.evaluate(() => document.querySelector('#agMemAuto').click());
      for (let i = 0; i < 30 && MEMAUTO; i++) await page.waitForTimeout(100);
      check(MEMAUTO === false && !(await page.isChecked('#agMemAuto')), `${name}: auto-save can be turned off from Code`);
      MEMAUTO = true;
      if (!OWNER) {   // From a phone the gateway refuses what would loosen Code's wall. The page says so, and the switch goes back.
        AGENT.sandbox = true; AGENT.webfetch = true; await page.evaluate(() => document.querySelector('#agExplain').click()); await page.waitForTimeout(700); AGENT.explain = true;
        for (const [id, what, same] of [['agBash', 'run commands without asking', () => AGENT.bash === 'ask'], ['agFetchFree', 'open web pages without asking', () => AGENT.webfetch_ask === true], ['agNoFence', 'take the wall down', () => AGENT.fence === true]]) {
          await page.evaluate(() => document.querySelectorAll('.toast').forEach(t => t.remove())); await page.evaluate(i => document.getElementById(i).click(), id); await page.click('#dangerYes');
          const told = await page.waitForFunction(i => !document.getElementById(i).checked && /only allowed at the computer/.test(document.body.innerText), id, { timeout: 4000 }).then(() => true, () => false);
          check(told && same(), `${name}: a phone can't ${what}: it is refused, the page says so and the switch goes back`);
        }
        await page.fill('#agFolderNew', 'D:\\Photos'); await page.click('#agFolderAdd'); await page.waitForTimeout(600);
        check(!AGENT.folders.length && !await page.locator('#agFolders .ag-row').count(), `${name}: nor give the agent another folder`);
        // The rest of this run is a phone whose owner allowed it ("ownerOnlySwitches": false).
        AGENT = mkAgent(); OWNER = true; await page.reload({ waitUntil: 'domcontentloaded' }); await page.waitForTimeout(700);
        await page.evaluate(() => { document.querySelector('.codev').dataset.state = 'workspace'; document.querySelector('[data-tab="set"]').click(); }); await page.waitForFunction(() => document.querySelector('#agMcp .ag-empty'), null, { timeout: 5000 }).catch(() => {});
      }
      // Advanced: explanations on by default; auto-approving shell commands is a red switch that asks first.
      check(await page.isChecked('#agExplain'), `${name}: Explain every shell command is on by default`);
      check(await page.evaluate(() => getComputedStyle(document.querySelector('.toggle.danger b')).color === 'rgb(248, 113, 113)'), `${name}: auto-approve switch is red`);
      await page.evaluate(() => document.querySelector('#agBash').click());
      check(await page.isVisible('#dangerSheet'), `${name}: auto-approve asks first`);
      await shot('danger-ask');
      await page.click('#dangerNo');
      await page.waitForFunction(() => !document.querySelector('#dangerSheet').open && !document.querySelector('#agBash').checked, null, { timeout: 2000 }).catch(() => {});
      check(AGENT.bash === 'ask' && !(await page.isChecked('#agBash')), `${name}: Keep asking me leaves commands asking`);
      // The save goes out after the dialog's close event: wait for the fake desktop to get it.
      const until = async f => { for (let i = 0; i < 30 && !f(); i++) await page.waitForTimeout(100); };
      await page.evaluate(() => document.querySelector('#agBash').click()); await page.click('#dangerYes');
      await until(() => AGENT.bash === 'allow');
      check(AGENT.bash === 'allow', `${name}: Turn it on saves auto-approve`);
      await page.evaluate(() => document.querySelector('#agBash').click());
      await until(() => AGENT.bash === 'ask');
      check(AGENT.bash === 'ask' && !(await page.isVisible('#dangerSheet')), `${name}: turning it off never asks`);
      // Web pages: the "without asking" red switch shows only while reading pages is on, asks first, and is off by default.
      check(await page.isHidden('#agFetchFreeRow'), `${name}: with web pages off, there is no "without asking" switch`);
      await page.evaluate(() => document.querySelector('#agWebfetch').click()); await page.click('#privYes');
      await until(() => AGENT.webfetch === true);
      await page.waitForFunction(() => !document.querySelector('#agFetchFreeRow').hidden, null, { timeout: 3000 }).catch(() => {});
      await page.waitForTimeout(400);   // let the save's own redraw land before the next switch
      check(AGENT.webfetch === true && AGENT.webfetch_ask === true && await page.isVisible('#agFetchFreeRow') && !(await page.isChecked('#agFetchFree')), `${name}: web pages on: it still asks before each page by default`);
      await page.evaluate(() => document.querySelector('#agFetchFree').click());
      check(await page.isVisible('#dangerSheet') && /web pages without asking/.test(await page.textContent('#dangerTitle')), `${name}: opening pages without asking asks first`);
      await page.click('#dangerNo');
      await page.waitForFunction(() => !document.querySelector('#dangerSheet').open && !document.querySelector('#agFetchFree').checked, null, { timeout: 2000 }).catch(() => {});
      check(AGENT.webfetch_ask === true && !(await page.isChecked('#agFetchFree')), `${name}: Keep asking me leaves pages asking`);
      await page.evaluate(() => document.querySelector('#agFetchFree').click()); await page.click('#dangerYes');
      await until(() => AGENT.webfetch_ask === false);
      check(AGENT.webfetch_ask === false, `${name}: Turn it on saves opening pages without asking`);
      await page.evaluate(() => document.querySelector('#agFetchFree').click());
      await until(() => AGENT.webfetch_ask === true);
      check(AGENT.webfetch_ask === true && !(await page.isVisible('#dangerSheet')), `${name}: asking again never asks`);
      await page.evaluate(() => document.querySelector('#agExplain').click());
      await until(() => AGENT.explain === false);
      check(AGENT.explain === false, `${name}: explanations can be turned off`);
      await page.evaluate(() => document.querySelector('#agNoFence').click());
      check(await page.isVisible('#dangerSheet') && /project/.test(await page.textContent('#dangerTitle')), `${name}: leaving the project folder asks first`);
      await page.click('#dangerYes');
      await until(() => AGENT.fence === false);
      check(AGENT.fence === false, `${name}: the fence can be turned off`);
      check(/Not walled off/.test(await page.textContent('#agWall')) && !(await page.isVisible('#agAdminRow')) && !(await page.isVisible('#agFoldersBox')), `${name}: without the agent user the page says it is not walled off`);
      // With the agent user set up: wall on, admin switch, extra folders.
      AGENT.sandbox = true; AGENT.fence = true;
      await page.evaluate(() => document.querySelector('#agExplain').click()); await until(() => AGENT.explain === true);
      await page.waitForFunction(() => /Walled off/.test(document.querySelector('#agWall').textContent), null, { timeout: 3000 }).catch(() => {});
      check(/Walled off/.test(await page.textContent('#agWall')) && /Code folder/.test(await page.textContent('#agNoFenceTitle')), `${name}: with the agent user the wall shows on`);
      AGENT.wall_open = ['E:\\ (exFAT)'];
      await page.evaluate(() => document.querySelector('#agExplain').click()); await until(() => AGENT.explain === false);
      await page.waitForFunction(() => /exFAT/.test(document.querySelector('#agWall').textContent), null, { timeout: 3000 }).catch(() => {});
      check(/Walled off.*can't cover E:\\ \(exFAT\)/.test(await page.textContent('#agWall')), `${name}: and a memory card it can't cover is named`);
      AGENT.wall_open = [];
      await page.evaluate(() => document.querySelector('#agExplain').click()); await until(() => AGENT.explain === true);
      check(await page.isVisible('#agAdminRow') && await page.isDisabled('#agAdmin'), `${name}: admin switch waits for the wall switch`);
      check(/runs without administrator rights/.test(await page.textContent('#agAdminNote')), `${name}: without admin rights itself, Northstar says the admin switch gives the agent none`);
      await page.fill('#agFolderNew', 'D:\\Photos'); await page.click('#agFolderAdd');
      await until(() => AGENT.folders.length === 1);
      await page.waitForFunction(() => document.querySelectorAll('#agFolders .ag-row').length === 1, null, { timeout: 3000 }).catch(() => {});
      check(AGENT.folders.length === 1 && !AGENT.folders[0].write && /Read only/.test(await page.textContent('#agFolders')), `${name}: an added folder starts read only`);
      await page.evaluate(() => document.querySelector('#agFolders input').click()); await until(() => AGENT.folders[0].write);
      check(AGENT.folders[0].write === true, `${name}: a folder can get full access`);
      await shot('folders');
      await page.click('#agFolders .ag-rm'); await page.click('#agFolders .ag-rm'); await until(() => !AGENT.folders.length);
      check(AGENT.folders.length === 0, `${name}: two taps remove a folder`);
      await page.evaluate(() => document.querySelector('#agNoFence').click());
      check(/wall/i.test(await page.textContent('#dangerTitle')), `${name}: taking the wall down asks first`);
      await page.click('#dangerYes'); await until(() => AGENT.fence === false);
      await page.waitForFunction(() => !document.querySelector('#agAdmin').disabled, null, { timeout: 3000 }).catch(() => {});
      AGENT.gwadmin = true;   // Northstar with admin rights (Install.cmd -GatewayAsAdmin): the switch can hand them on
      await page.evaluate(() => document.querySelector('#agAdmin').click());
      check(await page.isVisible('#dangerSheet') && /administrator/.test(await page.textContent('#dangerTitle')), `${name}: admin asks first`);
      await page.click('#dangerYes'); await until(() => AGENT.admin === true);
      await page.waitForFunction(() => /administrator/.test(document.querySelector('#agWall').textContent), null, { timeout: 3000 }).catch(() => {});
      check(AGENT.admin === true && /administrator/.test(await page.textContent('#agWall')), `${name}: admin can be turned on`);
      await page.evaluate(() => document.querySelector('#agAdd').click());
      check(await page.isVisible('#mcpSheet') && /Context7/.test(await page.textContent('#mcpCat')), `${name}: Add lists the built-in add-ons`);
      await shot('addons');
      await page.click('#mcpCat .btn');
      check(await page.isVisible('#privSheet') && /Context7/.test(await page.textContent('#privWhat')), `${name}: adding one asks first, naming where data goes`);
      await page.click('#privYes');
      await page.waitForFunction(() => document.querySelectorAll('#agMcp .ag-row').length === 1, null, { timeout: 4000 }).catch(() => {});
      check(AGENT.mcp.length === 1 && await page.isVisible('#agApplyRow'), `${name}: Turn it on adds it and offers Restart workspace`);
      await shot('addon-added');
      await page.click('#agMcp .ag-rm:not(.ag-key)'); await page.click('#agMcp .ag-rm:not(.ag-key)');
      await page.waitForFunction(() => !document.querySelector('#agMcp .ag-row'), null, { timeout: 4000 }).catch(() => {});
      check(AGENT.mcp.length === 0, `${name}: two taps on the remove button remove it`);
      // Your own add-on, a program on this PC, with its key: asks in red first; the key goes to the desktop, not back.
      await page.evaluate(() => document.querySelector('#agAdd').click());
      await page.click('#mcpKind button[data-kind="local"]');
      check(await page.isVisible('#mcpCmd') && !await page.isVisible('#mcpUrl'), `${name}: Program on this PC shows the command field`);
      await page.fill('#mcpName', 'my-tool'); await page.fill('#mcpCmd', 'npx -y my-mcp-server'); await page.fill('#mcpKeyEnv', 'MY_API_KEY'); await page.fill('#mcpKey', 'secret-1'); await shot('addon-local');
      await page.click('#mcpAddOwn');
      check(await page.isVisible('#dangerSheet') && /program/i.test(await page.textContent('#dangerTitle')), `${name}: a program on this PC asks first, in red`);
      await page.click('#dangerYes');
      await page.waitForFunction(() => document.querySelectorAll('#agMcp .ag-row').length === 1, null, { timeout: 4000 }).catch(() => {});
      check(AGENT.mcp[0] && AGENT.mcp[0].kind === 'local' && KEYS['my-tool'] === 'secret-1' && /key set/.test(await page.textContent('#agMcp')), `${name}: the program add-on is added with its key`);
      await page.click('#agMcp .ag-key');
      check(await page.isVisible('#keySheet') && await page.isVisible('#keyRemove'), `${name}: the key button opens the key form, with Remove`);
      await page.fill('#keyVal', 'secret-2'); await page.click('#keySave');
      await page.waitForSelector('#keySheet', { state: 'hidden', timeout: 4000 }).catch(() => {});
      await until(() => KEYS['my-tool'] === 'secret-2');
      check(KEYS['my-tool'] === 'secret-2' && !await page.isVisible('#keySheet'), `${name}: a new key replaces the old one`);
      await page.click('#agMcp .ag-rm:not(.ag-key)'); await page.click('#agMcp .ag-rm:not(.ag-key)');
      await until(() => AGENT.mcp.length === 0);
      // GitHub without a token: switching it on asks where data goes, then for the token; saving turns it on.
      await page.waitForFunction(() => !document.querySelector('#agMcp .ag-row'), null, { timeout: 4000 }).catch(() => {});
      await page.evaluate(() => document.querySelector('#agGithub').click());
      await page.click('#privYes');
      await page.waitForSelector('#keySheet', { state: 'visible', timeout: 4000 }).catch(() => {});
      check(await page.isVisible('#keySheet') && /GitHub token/.test(await page.textContent('#keyTitle')), `${name}: GitHub asks for its token in the page`);
      await shot('github-token'); await page.fill('#keyVal', 'ghtoken'); await page.click('#keySave');
      await page.waitForSelector('#keySheet', { state: 'hidden', timeout: 4000 }).catch(() => {});
      check(AGENT.github && AGENT.github_token && KEYS.github === 'ghtoken' && await page.isChecked('#agGithub'), `${name}: saving the token turns GitHub on`);
      AGENT.github = false; AGENT.github_token = false; KEYS = {};
      // Undo the forced workspace view: start the next checks from a fresh Studio page, as before.
      await page.goto(ORIGIN + '/#studio', { waitUntil: 'domcontentloaded' }); await page.reload({ waitUntil: 'domcontentloaded' }); await page.waitForTimeout(900);
      // Archive select mode: tick three, delete with two taps, Undo puts them back.
      GALLERY = mkGallery(); DELETED = [];
      await page.goto(ORIGIN + '/#archive', { waitUntil: 'domcontentloaded' });
      await page.waitForFunction(() => document.querySelectorAll('#grid .tile').length >= 40, null, { timeout: 8000 }).catch(() => {});
      await page.click('#selBtn');
      check(await page.isVisible('#selBar'), `${name}: Select shows the selection bar`);
      for (let k = 0; k < 3; k++) await page.click(`#grid .tile >> nth=${k}`);
      check(await page.locator('#grid .tile.sel').count() === 3 && /3 selected/.test(await page.textContent('#selCount')), `${name}: 3 tiles ticked`);
      check(!(await page.isVisible('#lb').catch(() => false)), `${name}: tapping a tile in select mode does not open the viewer`);
      await shot('select');
      await page.click('#selDel');
      check(GALLERY.length === 60 && /confirm/i.test(await page.textContent('#selDel')), `${name}: first Delete tap only asks to confirm`);
      await page.click('#selDel');
      await page.waitForFunction(() => !document.querySelector('#archive.selecting') && /Deleted 3/.test(document.body.innerText), null, { timeout: 8000 }).catch(() => {});
      check(GALLERY.length === 57 && !(await page.isVisible('#selBar')), `${name}: second tap deleted 3 and left select mode (left ${GALLERY.length})`);
      check(!(await page.locator('#grid .tile[data-id="job60-0"]').count()), `${name}: deleted tiles are gone from the grid`);
      await shot('deleted');
      await page.click('.toast .t-act');
      await page.waitForFunction(() => document.querySelector('#grid .tile[data-id="job60-0"]'), null, { timeout: 8000 }).catch(() => {});
      check(GALLERY.length === 60 && await page.locator('#grid .tile[data-id="job60-0"]').count() === 1, `${name}: Undo restored them (${GALLERY.length})`);
      await page.click('#selBtn'); await page.click('#selAll');
      check(/60 selected/.test(await page.textContent('#selCount')) && /Delete 60/.test(await page.textContent('#selDel')), `${name}: Select all picks all 60, not only the 40 on screen (${(await page.locator('#selBar').innerText()).replace(/\s+/g, ' ')}; ${await page.locator('#grid .tile.sel').count()} of ${await page.locator('#grid .tile').count()} ticked)`);
      await page.click('#selCancel');
      check(!(await page.isVisible('#selBar')) && !(await page.locator('#grid .tile.sel').count()), `${name}: Cancel clears the selection`);
      await page.goto(ORIGIN + '/#chat', { waitUntil: 'domcontentloaded' }); await page.waitForTimeout(1200);
      const hasInput = await page.isVisible('#chatInput').catch(() => false);
      check(hasInput, `${name}: chat box visible`);
      if (hasInput) {
        await page.fill('#chatInput', 'test question'); await page.click('#sendBtn');
        const got = await page.waitForFunction(() => /second item/.test((([...document.querySelectorAll('.msg.assistant')].pop() || {}).innerText) || ''), null, { timeout: 15000 }).then(() => true, () => false);
        check(got, `${name}: streamed answer rendered (list with U+2028)`);
        const t0 = Date.now(); const ok = await Promise.race([page.evaluate(() => 1).then(() => true), new Promise(r => setTimeout(() => r(false), 3000))]);
        check(ok, `${name}: page still responsive after the answer (${Date.now() - t0} ms)`);
        // A good reply gets its own actions (once only errored or empty replies did: the else sat on Remember's if).
        const acts = await page.waitForFunction(() => { const a = ([...document.querySelectorAll('.msg.assistant')].pop() || document).querySelector('.acts'); return a && /tok\/s/.test(a.innerText) ? a.innerText : ''; }, null, { timeout: 5000 }).then(h => h.jsonValue(), () => page.evaluate(() => { const a = ([...document.querySelectorAll('.msg.assistant')].pop() || document).querySelector('.acts'); return a ? a.innerText : '(no actions)'; }));
        check(/Remember/.test(acts) && /Regenerate/.test(acts) && /To Studio/.test(acts) && /tok\/s/.test(acts), `${name}: a good reply shows Remember, Regenerate, To Studio and its speed (${acts.replace(/\s+/g, ' ').trim()})`);
        await shot('chat-answer');
        // Memory: "Remember that ..." saves a note, and that answer's system prompt already carries it.
        MEM = []; LAST_START = null;
        await page.fill('#chatInput', 'Remember that my test cat is called Tom'); await page.click('#sendBtn');
        await page.waitForFunction(() => /second item/.test((([...document.querySelectorAll('.msg.assistant')].pop() || {}).innerText) || '') && document.querySelectorAll('.msg.assistant').length >= 2, null, { timeout: 15000 }).catch(() => {});
        const sys = JSON.stringify(LAST_START || {});
        check(MEM.length === 1 && MEM[0].text === 'my test cat is called Tom', `${name}: "Remember that…" saved a memory note (${JSON.stringify(MEM.map(x => x.text))})`);
        check(/my test cat is called Tom/.test(sys), `${name}: the answer's request carries the memory note`);
        check(await page.locator('.mem-chip').count() === 1, `${name}: the message shows "Saved to memory"`);
        await page.click('#chatSetBtn'); await page.waitForTimeout(400);
        check(/1 note/.test(await page.textContent('#memSummary')), `${name}: Chat settings shows how many notes are saved`);
        await page.click('#memOpen'); await page.waitForSelector('#memSheet[open]'); await page.waitForTimeout(300);
        check(/my test cat is called Tom/.test(await page.textContent('#memList')) && /^Other/.test(await page.textContent('#memList .mem-group h4')), `${name}: the memory sheet lists the note under Other`);
        await shot('memory');
        // Move it to another topic in one pick, and edit its text in place.
        await page.selectOption('#memList .mem-topic', 'projects'); await page.waitForTimeout(400);
        check(MEM[0].topic === 'projects' && /^Projects/.test(await page.textContent('#memList .mem-group h4')), `${name}: picking a topic moves the note there`);
        await page.click('#memList .mem-b .t'); await page.fill('#memList .mem-edit', 'my test cat is called Tom, he is grey'); await page.keyboard.press('Enter'); await page.waitForTimeout(400);
        check(MEM[0].text === 'my test cat is called Tom, he is grey' && /he is grey/.test(await page.textContent('#memList')), `${name}: tapping a note edits it in place`);
        await page.fill('#memSearch', 'nothing like this'); await page.waitForTimeout(200);
        check(/No note matches/.test(await page.textContent('#memList')) && /0 of 1 note/.test(await page.textContent('#memCount')), `${name}: search filters the notes`);
        await page.fill('#memSearch', ''); await page.waitForTimeout(200);
        await page.click('#memList .mem-item .icon-btn'); await page.waitForTimeout(400);
        check(MEM.length === 0 && /Nothing saved yet/.test(await page.textContent('#memList')), `${name}: Forget removes the note`);
        await page.click('#memSheet .toast .t-act'); await page.waitForTimeout(400);
        check(MEM.length === 1 && MEM[0].topic === 'projects' && /he is grey/.test(await page.textContent('#memList')), `${name}: Undo brings it back, in its topic`);
        await page.click('#memClear'); await page.waitForTimeout(200);
        check(MEM.length === 1 && /Forget your 1 note\?/.test(await page.textContent('#memClear')), `${name}: the first tap on Clear all only asks`);
        await page.click('#memClear'); await page.waitForTimeout(400);
        check(MEM.length === 0 && await page.isHidden('#memClear'), `${name}: the second tap forgets every note`);
        check(await page.isChecked('#memAuto'), `${name}: Save automatically is on by default`);
        // Memory off: only the switch shows; Save automatically, the notes and the add box hide, and come back with it on.
        await page.locator('label.toggle', { has: page.locator('#memOn') }).click(); await page.waitForTimeout(400);
        check(!MEMON && !(await page.isVisible('#memList')) && !(await page.locator('label.toggle', { has: page.locator('#memAuto') }).isVisible()) && !(await page.isVisible('#memNew')),
          `${name}: with memory off, Save automatically and the saved notes are hidden`);
        await page.locator('label.toggle', { has: page.locator('#memOn') }).click(); await page.waitForTimeout(400);
        check(MEMON && await page.isVisible('#memList') && await page.locator('label.toggle', { has: page.locator('#memAuto') }).isVisible(), `${name}: and they come back with memory on`);
        await page.keyboard.press('Escape'); await page.waitForTimeout(200); await page.keyboard.press('Escape');
        // Saving by itself: the model ends its reply with [remember: …]; the page saves it and hides the tag.
        const plainAnswer = ANSWER; ANSWER += '\n\n[remember prefs: likes green tea]';
        LAST_START = null;
        await page.fill('#chatInput', 'I always drink green tea while coding'); await page.click('#sendBtn');
        for (let i = 0; i < 60 && !MEM.length; i++) await page.waitForTimeout(100);
        await page.waitForTimeout(300);
        const lastA = await page.evaluate(() => ([...document.querySelectorAll('.msg.assistant')].pop() || {}).innerText || '');
        check(MEM.length === 1 && MEM[0].text === 'likes green tea' && MEM[0].from === 'auto' && MEM[0].topic === 'prefs', `${name}: auto-save stored the tagged note under its topic (${JSON.stringify(MEM)})`);
        check(!/\[remember/i.test(lastA) && /Saved to memory/.test(lastA), `${name}: the tag is hidden and the answer shows "Saved to memory"`);
        check(/\[remember TOPIC: one short sentence\]/.test(JSON.stringify(LAST_START || {})), `${name}: the request tells the model how to save, with a topic`);
        ANSWER = plainAnswer; MEM = [];
        // Chat always opens on a new chat; the one just used is in the list.
        await page.evaluate(() => document.querySelector('#views button[data-view="code"]').click()); await page.waitForTimeout(300);
        await page.evaluate(() => document.querySelector('#views button[data-view="chat"]').click()); await page.waitForTimeout(400);
        check(await page.locator('#thread .msg').count() === 0 && await page.locator('.chat-item').count() >= 1, `${name}: back to Chat opens a new chat, the last one is in the list`);
      }
      await page.goto(ORIGIN + '/#code', { waitUntil: 'domcontentloaded' }); await page.waitForTimeout(800);
      check(!(await page.locator('#codeOpen').count()) && await page.isVisible('#codeNew'), `${name}: Code shows New project and no workspace button`);
      // Quick taps Chat <-> Code (same model) must not send a model switch per tap.
      USES = 0;
      await page.evaluate(async () => { for (let k = 0; k < 9; k++) { document.querySelector(`#views button[data-view="${k % 2 ? 'chat' : 'code'}"]`).click(); await new Promise(r => setTimeout(r, 120)); } });
      await page.waitForTimeout(1200);
      check(USES === 1, `${name}: 9 quick Chat/Code taps (ending on Code) sent ${USES} switch(es) (want 1)`);
      // Reload while a song is being made: the page shows it again. Then the desktop restarts (the task is unknown): it says so.
      RUNNING = [{ id: 'music-t1', kind: 'music', mode: '', title: 'Test song' }]; TASKS = { 'music-t1': { status: 'running', stage: 'compose', progress: 'Composing', pct: 0.3 } };
      await page.goto(ORIGIN + '/', { waitUntil: 'domcontentloaded' });
      const back = await page.waitForFunction(() => document.querySelector('#hud.on'), null, { timeout: 8000 }).then(() => true, () => false);
      check(back, `${name}: after a reload, a running song shows again`); await shot('resumed');
      RUNNING = []; TASKS = {};
      const told = await page.waitForFunction(() => /restarted/.test(document.querySelector('#toasts').innerText), null, { timeout: 8000 }).then(() => true, () => false);
      check(told, `${name}: a job lost to a desktop restart says so`); await shot('restarted');
      check(errs.length === 0, `${name}: no script errors${errs.length ? ' (' + errs.join(' | ') + ')' : ''}`);
      await ctx.close();
    }
  }
  await browser.close();
  log(fails ? `${fails} check(s) failed` : 'all ok');
  process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
