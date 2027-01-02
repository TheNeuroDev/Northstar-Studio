// Code > Voice Control: the switch, the address, the three chips in every state, setup and the key, settings, and the
// pop-up on phones and tablets (a laptop with a touch screen or a narrow window still gets the tab). Fake gateway, no desktop, no GPU.
//   node tests\voice_control_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)   SHOTS=1 -> tests\shots\voice-*.png
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const SHOTS = process.env.SHOTS ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const ORIGIN = 'http://northstar.test', KEY = 'vc_' + 'ab'.repeat(32);
const UI = { labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model']], steps: { fast: [4, 12, 8, ''] },
  engines: { voice: 'Test Voice', music: 'Test Music' }, defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast', preloadProfile: 'fast' };
const STATUS = { engine: 'code', ready: true, profile: 'fast', profile_label: 'Test Fast', image: 'ready', llm: true, code: true, ws: true,
  chat_model: 'Test Chat', code_model: 'Test Chat', same_model: true, busy: 0, switching: null, pending: 0, tasks: 0, saved: 0,
  cost: { today_c: 1.2, idle_c: 3.4, w: 80 }, answering: 0, clip: null, parked: false, running: [],
  installed: { music: true, quality: true, edit: true, upscale: true, real: true, video: true, voice: true, fast: true, code: true, clip: true } };
const PC = { name: 'Test laptop', online: true, age: 2, freefall: true, version: '0.2.0', locked: false };
const fresh = () => ({ st: { ...STATUS }, vision: true, vc: { key: true, phoneCheck: true, thinking: false, model: '', loaded: false, computers: [{ ...PC }] }, down: false, posts: [] });

const gateway = w => async route => {
  const r = route.request(), p = new URL(r.url()).pathname, m = r.method();
  const json = (o, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(o) });
  const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;
  if (file) {
    const f = path.join(WEB, file); if (!fs.existsSync(f)) return route.fulfill({ status: 404, body: '' });
    return route.fulfill({ status: 200, body: fs.readFileSync(f), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.html') ? 'text/html' : 'application/json' });
  }
  if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify(UI) + ';' });
  if (p.startsWith('/gw/voice-control')) {
    if (w.down) return json({ error: 'test: down' }, 500);
    if (m === 'POST') {
      const b = JSON.parse(r.postData() || '{}'); w.posts.push([p, b]);
      if (p.endsWith('/settings')) { Object.assign(w.vc, b); if (b.model) w.vc.model = 'Small'; }
      if (p.endsWith('/key')) { w.vc.key = !b.remove; w.vc.computers = []; if (!b.remove) return json({ ...w.vc, new: KEY }); }
    }
    if (p.endsWith('/models')) return json({ models: [{ path: 'Small.gguf', name: 'Small.gguf', bytes: 5.7e9, now: !!w.vc.model }] });
    return json(w.vc);
  }
  if (p === '/gw/use') { const b = JSON.parse(r.postData()); w.posts.push([p, b]); return w.busy && !b.force ? json({ error: 'media-busy' }, 409) : json({ ok: true, switching: true }, 202); }
  if (p === '/gw/status') return json(w.st);
  if (p === '/llm/props') return json({ modalities: w.vision === null ? undefined : { vision: w.vision, audio: false } });
  if (p === '/gw/gallery') return json({ items: [], count: 0 });
  if (p === '/gw/chats' || p === '/gw/code/chats') return json({ chats: [] });
  if (p === '/gw/memory') return json({ enabled: true, items: [] });
  if (p === '/gw/code/projects') return json({ root: 'C:\\Northstar\\Code', port: 8443, projects: [{ name: 'demo', git: false, modified: 1765000000000 }], publicHost: 'northstar.test' });
  if (p === '/gw/code/models') return json({ models: [{ file: 'test.gguf', name: 'Test Chat', bytes: 2e10 }], current: 'test.gguf', chat: 'test.gguf', chat_name: 'Test Chat' });
  if (p === '/gw/voice/voices') return json({ voices: [] });
  if (/^\/(gw|llm|sdcpp)\//.test(p)) return m === 'GET' ? json({}) : json({ ok: true });
  return route.fulfill({ status: 404, body: '' });
};

(async () => {
  let browser; try { browser = await chromium.launch({ headless: true, channel: 'msedge' }); } catch { browser = await chromium.launch({ headless: true }); }
  let fails = 0, runs = 0;
  const check = (ok, msg) => { runs++; if (!ok) fails++; console.log(`${ok ? 'ok  ' : 'FAIL'} ${msg}`); };
  const shot = (page, n) => SHOTS && page.screenshot({ path: path.join(SHOTS, `voice-${n}.png`) });
  // `pointers`: what the browser says about touch and mouse (headless Edge always reports the test machine's own).
  async function open(w, dev, hash, { pointers, storage } = {}) {
    const ctx = await browser.newContext({ ...dev, colorScheme: 'dark' }); await ctx.route('**/*', gateway(w));
    await ctx.addInitScript(([pt, st]) => {
      for (const [k, v] of Object.entries(st || {})) if (localStorage.getItem(k) === null) localStorage.setItem(k, v);
      if (!pt) return; const real = window.matchMedia.bind(window);
      window.matchMedia = q => { const x = /any-pointer: (coarse|fine)/.exec(q); return x ? { matches: pt.includes(x[1]), media: q, addEventListener() {}, removeEventListener() {} } : real(q); };
    }, [pointers, storage]);
    const page = await require('./arrive')(ctx.newPage()); require('./settle')(page); page.errs = []; page.on('pageerror', e => page.errs.push(String(e).slice(0, 160)));
    await page.goto(ORIGIN + '/' + hash, { waitUntil: 'domcontentloaded' }); await page.waitForTimeout(900);
    return page;
  }
  const look = page => page.evaluate(() => {
    const vis = s => { const e = document.querySelector(s); return !!e && e.getClientRects().length > 0; };
    return { view: document.body.dataset.view, hash: location.hash, voice: vis('#voiceControl'), projects: vis('#projGrid'), sw: vis('#codePane'), popup: document.querySelector('#vcPhone').open,
      pressed: document.querySelector('#codePane [aria-pressed="true"]').textContent, wide: document.documentElement.scrollWidth - innerWidth,
      chips: Object.fromEntries([...document.querySelectorAll('.vc-chip')].map(c => [c.dataset.chip, [c.dataset.state, c.querySelector('span > span').textContent]])) };
  });
  const DESK = { viewport: { width: 1366, height: 900 } }, MOUSE = ['fine'], TOUCH = ['coarse'];

  { // the switch, the address, the last pick
    const page = await open(fresh(), DESK, '#code', { pointers: MOUSE });
    let s = await look(page); check(s.sw && s.projects && !s.voice && s.pressed === 'Projects', 'desktop: Code opens on Projects, with the switch');
    await page.click('#codePane [data-pane=voice]'); await page.waitForTimeout(700);
    s = await look(page); check(s.voice && !s.projects && s.hash === '#code/voice' && s.pressed === 'Voice Control', 'Voice Control opens and has its own address');
    check(s.chips.laptop[0] === 'ok' && s.chips.laptop[1] === 'Freefall ready on Test laptop' && s.chips.brain[0] === 'ok' && s.chips.brain[1] === 'Model loaded and can see images' && s.chips.mode[1] === 'Dry-run', 'all ready: ' + JSON.stringify(s.chips));
    check(!(await page.evaluate(() => document.querySelector('#vcSetup').open)), 'all set up: the steps are folded away');
    await shot(page, 'desktop-ready');
    await page.reload(); await page.waitForTimeout(900); check((await look(page)).voice, 'a reload stays there');
    await page.evaluate(() => goView('chat')); await page.evaluate(() => goView('code')); await page.waitForTimeout(200);
    s = await look(page); check(s.voice && s.hash === '#code/voice', 'back from Chat: the last pick is kept');
    await page.goto(ORIGIN + '/#launch'); await page.reload(); await page.waitForTimeout(700); await page.evaluate(() => goView('code')); await page.waitForTimeout(300);
    s = await look(page); check(s.voice && s.chips.laptop && s.chips.laptop[0] === 'ok', 'also after starting somewhere else, with the chips filled in at once');
    await page.evaluate(() => { location.hash = '#code'; }); await page.waitForTimeout(300); s = await look(page); check(s.projects && !s.voice, 'the plain #code address opens Projects');
    await page.click('#codePane [data-pane=voice]'); await page.evaluate(() => { document.querySelector('#projGrid a, #projGrid .proj, #projGrid button').click(); }); await page.waitForTimeout(500);
    const blank = await page.evaluate(() => { const c = document.querySelector('#codeView'); return c.dataset.pane === 'voice' && c.dataset.state === 'workspace'; });
    check(!blank, 'opening a project never leaves an empty page'); check(!page.errs.length, 'no script errors ' + page.errs.join(' | ')); await page.context().close();
  }
  { // the chips, one state at a time
    const w = fresh(), page = await open(w, DESK, '#code/voice', { pointers: MOUSE });
    const set = async (name, chip, want, change) => {
      const f = fresh(); w.st = f.st; w.vision = f.vision; w.vc = f.vc; w.down = false; change(w);
      await page.evaluate(async () => { S.st = await req('/gw/status'); await VoiceControl.tick(); }); await page.waitForTimeout(80);
      const s = await look(page), c = s.chips[chip]; check(c[0] === want[0] && c[1].includes(want[1]), `${name}: ${c.join(', ')}`);
    };
    await set('laptop off', 'laptop', ['bad', 'Test laptop is offline'], w => { w.vc.computers[0].online = false; });
    await set('laptop locked', 'laptop', ['warn', 'is locked'], w => { w.vc.computers[0].locked = true; });
    await set('no Freefall there', 'laptop', ['bad', 'Freefall is not set up'], w => { w.vc.computers[0].freefall = false; });
    await set('no key yet', 'laptop', ['bad', 'Not connected'], w => { w.vc.key = false; w.vc.computers = []; });
    await set('nothing since the gateway started', 'laptop', ['bad', 'Laptop offline'], w => { w.vc.computers = []; });
    await set('gateway trouble', 'laptop', ['bad', 'Not known'], w => { w.down = true; });
    await set('two computers, one on', 'laptop', ['ok', 'ready on Second'], w => { w.vc.computers = [{ ...PC, online: false }, { ...PC, name: 'Second' }]; });
    await set('making music', 'brain', ['warn', 'busy: Test Music'], w => { Object.assign(w.st, { engine: 'music', busy: 1, llm: false }); });
    await set('no model', 'brain', ['warn', 'No model loaded'], w => { Object.assign(w.st, { engine: 'off', ready: false, llm: false, parked: true }); });
    await set('loading', 'brain', ['warn', 'Loading a model'], w => { w.st.ready = false; w.st.switching = { target: 'code', stage: 'loading', elapsed: 3 }; });
    await set('its own model, not loaded (Code is)', 'brain', ['warn', "Small isn't loaded"], w => { w.vc.model = 'Small'; });
    await set('its own model, loaded', 'brain', ['ok', 'can see images'], w => { w.vc.model = 'Small'; w.vc.loaded = true; w.st.engine = 'freefall'; });
    check((await page.textContent('#pill, #enginePill, .engine-pill').catch(() => page.evaluate(() => document.body.innerText))).includes('Voice Control'), 'the GPU pill names it');
    await set('another own model picked since', 'brain', ['warn', "isn't loaded"], w => { w.vc.model = 'Small'; w.vc.loaded = false; w.st.engine = 'freefall'; });
    await set("can't see images", 'brain', ['bad', "can't see images"], w => { w.vision = false; w.st.chat_model = w.st.code_model = 'Blind'; });
    await page.click('[data-chip=brain]'); const fix = await page.textContent('#vcFix'); check(/Models & files/.test(fix) && /vision/.test(fix), 'a tap says how to fix it');
    await page.evaluate(() => VoiceControl.tick()); check(await page.evaluate(() => document.activeElement.dataset.chip === 'brain'), 'and keeps the focus');
    await shot(page, 'desktop-blind'); await page.click('[data-chip=brain]'); check(await page.evaluate(() => document.querySelector('#vcFix').hidden), 'a second tap closes it');
    check(!page.errs.length, 'no script errors ' + page.errs.join(' | ')); await page.context().close();
  }
  { // first setup, the key, the settings
    const w = fresh(); w.vc = { key: false, phoneCheck: true, computers: [] };
    const page = await open(w, DESK, '#code/voice', { pointers: MOUSE });
    check(await page.evaluate(() => document.querySelector('#vcSetup').open && document.querySelectorAll('#vcSteps li').length === 3 && !document.querySelector('#vcSteps .done')), 'nothing set up: the three steps are open');
    await shot(page, 'desktop-setup');
    await page.click('#vcMakeKey'); await page.waitForTimeout(200);
    check((await page.textContent('#vcSteps')).includes(KEY) && w.posts.length === 1, 'a new key is shown to copy');
    await page.evaluate(() => VoiceControl.tick()); check((await page.textContent('#vcSteps')).includes(KEY), 'and stays until the page is left');
    await shot(page, 'desktop-key');
    await page.reload(); await page.waitForTimeout(900); check(!(await page.content()).includes(KEY), 'after a reload it is gone');
    await page.click('#vcSetup summary'); await page.click('#vcMakeKey'); check(w.posts.length === 1 && /Replace/.test(await page.textContent('#vcMakeKey')), 'replacing a key asks first');
    await page.click('#vcGear'); await page.click('#vcSettings .toggle'); await page.waitForTimeout(150);
    check(w.vc.phoneCheck === false && JSON.stringify(w.posts[1]) === '["/gw/voice-control/settings",{"phoneCheck":false}]', 'the phone check can be switched off');
    await page.selectOption('#vcModel', 'Small.gguf'); await page.waitForTimeout(150); check(w.posts[2][1].model === 'Small.gguf' && (await look(page)).chips.brain[1] === "Small isn't loaded", 'a model of its own can be picked');
    w.busy = true; await page.click('#vcLoad'); await page.waitForTimeout(150); check(w.posts[3][1].engine === 'freefall' && !w.posts[3][1].force && /Stop it and load/.test(await page.textContent('#vcLoad')), 'Load now asks before it stops something');
    await page.click('#vcLoad'); await page.waitForTimeout(150); check(w.posts[4][1].force === true, 'and then does');
    await shot(page, 'desktop-settings');
    await page.click('#vcKeyOff'); await page.waitForTimeout(150); check(w.vc.key === false && w.posts[5][1].remove === true, 'the key can be removed');
    check(!page.errs.length, 'no script errors ' + page.errs.join(' | ')); await page.context().close();
  }
  for (const [name, dev] of [['iphone', devices['iPhone 13']], ['tablet', devices['iPad Pro 11']]]) {
    const w = fresh(), page = await open(w, dev, '#code', { pointers: TOUCH });
    check((await look(page)).sw, `${name}: the switch is there`);
    await page.tap('#codePane [data-pane=voice]'); await page.waitForTimeout(400); let s = await look(page);
    check(s.popup && !s.voice && s.wide <= 0 && /isn't supported on mobile\. Open Northstar on a computer to use it/.test(await page.textContent('#vcPhone')), `${name}: Voice Control shows the pop-up instead`);
    await page.waitForTimeout(500); await shot(page, name); await page.tap('#vcPhoneOk'); await page.waitForTimeout(200); s = await look(page);
    check(!s.popup && s.projects && s.pressed === 'Projects' && s.hash === '#code', `${name}: OK goes back to Projects`); await page.context().close();
    const direct = await open(w, dev, '#code/voice', { pointers: TOUCH }); s = await look(direct); check(s.popup && !s.voice && s.projects, `${name}: the direct address too`); await direct.context().close();
    const quiet = await open(w, dev, '', { pointers: TOUCH, storage: { 'northstar.code.pane': '"voice"' } }); s = await look(quiet); check(!s.popup, `${name}: no pop-up out of nowhere on another page`); await quiet.context().close();
    w.vc.phoneCheck = false; const off = await open(w, dev, '#code/voice', { pointers: TOUCH }); s = await look(off);
    check(s.voice && !s.popup && s.wide <= 0, `${name}: with the check off the tab opens and fits (${s.wide} px over)`); await shot(off, name + '-allowed'); check(!off.errs.length, `${name}: no script errors ${off.errs.join(' | ')}`); await off.context().close();
  }
  { const page = await open(fresh(), DESK, '#code/voice', { pointers: ['coarse', 'fine'] }); check((await look(page)).voice, 'a laptop with a touch screen gets the tab'); await page.context().close();
    const thin = await open(fresh(), { viewport: { width: 420, height: 800 } }, '#code/voice', { pointers: MOUSE }); const s = await look(thin); check(s.voice && s.wide <= 0, 'so does a narrow window on a computer'); await thin.context().close(); }
  await browser.close();
  console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`); process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
