// Studio's status line: in every tab it says whether that tab's own model is loaded, from the status the computer sends,
// and it changes with the status, not only when the tab changes. Also: the example prompts and the Seed box show their
// whole text in a narrow window. Fake gateway, no desktop, no GPU.
//   node tests\studio_status_e2e.js [folder for pictures]   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const ORIGIN = 'http://northstar.test';
const shots = process.argv[2] || '';
const UI = { labels: { fast: 'Test Fast', fine: 'Test Fine', edit: 'Test Edit', redo: 'Test Edit', video: 'Test Video' },
  picker: [['fast', 'Test Fast', ''], ['fine', 'Test Fine', '']], steps: { fast: [4, 12, 8, ''], fine: [4, 60, 20, ''], redo: [4, 60, 20, ''] },
  editModels: [['redo', 'Test Edit']], engines: { voice: 'Test Voice', music: 'Test Music' },
  defaultModel: 'fast', editProfile: 'redo', fallbackProfile: 'fast', preloadProfile: 'fast' };
const ALL = { image: true, music: true, music_model: true, edit: true, redo: true, upscale: true, video: true, voice: true, voice_model: true, fast: true, fine: true, code: true, clip: true, cad: true, mesh: true };
const BASE = { engine: 'off', ready: false, profile: null, image: 'off', llm: false, code: false, chat_model: 'Test Chat', code_model: 'Test Chat', same_model: true, code_loaded: false,
  busy: 0, switching: null, pending: 0, tasks: 0, saved: 0, cost: { today_c: 1, idle_c: 1, w: 80 }, answering: 0, clip: null, parked: true, running: [], installed: ALL };
const on = (engine, more) => Object.assign({}, BASE, { engine, ready: true }, more);
let status = BASE, down = false;
const gateway = async route => {
  const p = new URL(route.request().url()).pathname;
  const json = o => route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(o) });
  const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;
  if (file) {
    const f = path.join(WEB, file);
    if (!fs.existsSync(f)) return route.fulfill({ status: 404, body: '' });
    return route.fulfill({ status: 200, body: fs.readFileSync(f), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : 'text/html' });
  }
  if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify(UI) + ';' });
  if (p === '/gw/status') return down ? route.abort() : json(status);
  if (p === '/gw/gallery') return json({ items: [], count: 0 });
  if (p === '/gw/cad/mesh') return json({ models: [{ id: 'm1', name: 'Test Mesh', input: 'image', ready: true }] });
  if (p.startsWith('/gw/') || p.startsWith('/llm/')) return json({});
  return route.fulfill({ status: 404, body: '' });
};

let fails = 0, runs = 0;
const check = (ok, msg) => { runs++; if (!ok) fails++; console.log((ok ? 'ok   ' : 'FAIL ') + msg); };

(async () => {
  // Scroll bars drawn as on Windows: they take their width from the page.
  const opt = { headless: true, ignoreDefaultArgs: ['--hide-scrollbars'] };
  let browser;
  try { browser = await chromium.launch({ ...opt, channel: 'msedge' }); } catch { browser = await chromium.launch(opt); }
  const open = async (width, height) => {
    const ctx = await browser.newContext({ viewport: { width, height }, colorScheme: 'dark' });
    await ctx.route('**/*', gateway);
    const page = await require('./arrive')(ctx.newPage()); page.errs = [];
    page.on('pageerror', e => page.errs.push(String(e).slice(0, 160)));
    await page.goto(ORIGIN + '/', { waitUntil: 'domcontentloaded' }); await page.waitForFunction(() => typeof S !== 'undefined' && !!S.st);
    return page;
  };
  const line = page => page.$eval('#heroEyebrow', e => e.textContent);
  const tab = (page, m) => page.click(`#modes button[data-mode="${m}"]`);
  // The next status check, with nothing pressed.
  const now = async (page, st) => { status = st; await page.evaluate(() => refreshStatus()); };
  const says = async (page, want, why) => { const got = await line(page); check(got === want, `${why}: "${got}"${got === want ? '' : ` (expected "${want}")`}`); };

  const RUN = ' · running on your computer', TABS = {
    image: ['Test Fast', 'Generate'], edit: ['Test Edit', 'Edit image'], video: ['Test Video', 'Make video'], voice: ['Test Voice', 'Speak'],
    music: ['Test Music', 'Compose'], clip: ['Test Chat', 'Make clips'], cad: ['Test Chat', 'Make 3D model'] };
  const wait = m => `${TABS[m][0]} · not loaded, starts when you press ${TABS[m][1]}`;
  const LOADED = { image: on('image', { image: 'ready', profile: 'fast' }), edit: on('image', { image: 'ready', profile: 'redo' }), video: on('image', { image: 'ready', profile: 'video' }),
    voice: on('voice'), music: on('music'), clip: on('llm', { llm: true }), cad: on('llm', { llm: true }) };

  const page = await open(1000, 900);
  // What he saw: the voice model is loaded while the Image tab is open.
  await now(page, LOADED.voice);
  for (const m of Object.keys(TABS)) {
    await tab(page, m);
    await says(page, m === 'voice' ? TABS[m][0] + RUN : wait(m), `the voice model is loaded, ${m} tab`);
  }
  // The tab stays open and its own model gets loaded, then another one takes its place.
  for (const m of Object.keys(TABS)) {
    await now(page, BASE); await tab(page, m); await says(page, wait(m), `nothing loaded, ${m} tab`);
    await now(page, LOADED[m]); await says(page, TABS[m][0] + RUN, `${m}: its model was loaded, tab still open`);
    await now(page, m === 'music' ? LOADED.voice : LOADED.music); await says(page, wait(m), `${m}: another model took its place`);
  }
  // Same engine, another model of it.
  await tab(page, 'image');
  await now(page, on('image', { image: 'ready', profile: 'fine' })); await says(page, wait('image'), 'image: another image model is loaded');
  await now(page, on('image', { image: 'ready', profile: 'video' })); await says(page, wait('image'), 'image: the video model is loaded');
  // Loading: only for the model this tab needs.
  const sw = (engine, profile, stage) => Object.assign({}, BASE, { switching: { engine, profile, stage: stage || 'engine', elapsed: 2, error: null } });
  await now(page, sw('image', 'fast')); await says(page, 'Test Fast · loading', 'image: its model is loading');
  await now(page, sw('image', 'fine')); await says(page, wait('image'), 'image: another image model is loading');
  await now(page, sw('voice', null)); await says(page, wait('image'), 'image: the voice model is loading');
  await now(page, sw('image', 'fast', 'error')); await says(page, wait('image'), 'image: loading failed');
  // Clip and 3D Models use the Chat model: loaded for Code it is the same model, unless Code has its own.
  await tab(page, 'clip');
  await now(page, on('code', { llm: true, code: true, code_loaded: true })); await says(page, 'Test Chat' + RUN, 'clip: Code has the same model loaded');
  await now(page, on('code', { llm: true, code: true, code_loaded: true, same_model: false, code_model: 'Test Coder' })); await says(page, wait('clip'), 'clip: Code has its own model loaded');
  // Voice: a model picked while the engine runs is used from its next start. The line names the one that really runs.
  await tab(page, 'voice');
  await now(page, on('voice', { audio: { voice: 'Test Voice Two', music: '' } })); await says(page, 'Test Voice Two' + RUN, 'voice: names the model the computer says is loaded');
  check(/Test Voice Two/.test(await page.$eval('#engineText', e => e.textContent)), 'the pill at the top names the same voice model');
  await now(page, Object.assign({}, BASE, { audio: { voice: 'Test Voice Two', music: '' } })); await says(page, 'Test Voice Two · not loaded, starts when you press Speak', 'voice: names the picked model');
  await now(page, on('llm', { llm: true, talk: true, talk_ready: true })); await says(page, 'Test Voice' + RUN, 'voice: loaded beside the Chat model (Chat with voice)');
  // A mesh model runs only while it makes something.
  await tab(page, 'cad'); await now(page, BASE);
  await page.evaluate(() => { cfg.cad.kind = 'mesh'; cadLoadMesh(); }); await page.waitForFunction(() => /Test Mesh/.test(document.querySelector('#heroEyebrow').textContent), null, { timeout: 4000 }).catch(() => {});
  await says(page, 'Test Mesh · not loaded, starts when you press Make 3D model', '3D Models with a mesh model');
  // No model for this tab: it says so and names no button, because there is none.
  await tab(page, 'image');
  await now(page, Object.assign({}, BASE, { installed: Object.assign({}, ALL, { fine: false }) }));
  await page.evaluate(() => { cfg.image.model = 'fine'; syncComposer(); });
  await says(page, "Test Fine · isn't on your computer yet", 'image: the picked model is still missing');
  await page.evaluate(() => { cfg.image.model = 'fast'; syncComposer(); });
  await tab(page, 'video'); await now(page, Object.assign({}, BASE, { installed: Object.assign({}, ALL, { video: false }) }));
  await says(page, 'No video model yet', 'video: no model');
  // The computer can't be reached: nothing is known, so nothing is called running.
  await tab(page, 'image'); await now(page, LOADED.image); down = true; await page.evaluate(() => refreshStatus());
  check(!/running|starts/.test(await line(page)), `computer unreachable: "${await line(page)}"`);
  down = false;
  check(!page.errs.length, 'no script errors' + (page.errs.length ? ': ' + page.errs.join(' | ') : ''));
  await page.context().close();

  // Whole words in a narrow window: half of a high-scale screen is about 920 wide. Phones keep the prompts in one row to
  // swipe and hide the status line, so only "Random" is looked at there.
  for (const [w, h] of [[1400, 900], [1000, 900], [920, 990], [760, 900], [650, 900], [390, 844]]) {
    status = LOADED.voice;
    const p = await open(w, h);
    for (const m of Object.keys(TABS)) {
      await tab(p, m); await p.waitForTimeout(60);
      const r = await p.evaluate(m => {
        const cut = innerWidth <= 640 ? [] : [...document.querySelectorAll('#ideas .idea')].filter(b => b.scrollWidth > b.clientWidth + 1 || b.scrollHeight > b.clientHeight + 1).map(b => b.textContent);
        const c = document.querySelector('#canvas').getBoundingClientRect(), q = document.querySelector('.hero .eyebrow'), e = q.getBoundingClientRect(), i = document.querySelector('.hero-inner').getBoundingClientRect();
        const box = document.querySelector(`.panel[data-panel="${m}"] .seed input`); let seed = null;
        if (box) { const s = getComputedStyle(box), k = document.createElement('canvas').getContext('2d'); k.font = `${s.fontWeight} ${s.fontSize} ${s.fontFamily}`;
          seed = Math.floor(box.clientWidth - parseFloat(s.paddingLeft) - parseFloat(s.paddingRight) - k.measureText(box.placeholder).width); }
        return { cut, seed, pill: innerWidth <= 640 || q.scrollWidth <= q.clientWidth + 1 && e.left >= c.left - 1 && e.right <= c.right + 1, high: Math.round(i.height - c.height), top: Math.round(i.top - c.top) };
      }, m);
      check(!r.cut.length && (r.seed === null || r.seed >= 4) && r.pill && r.top >= -1, `${w}px ${m}: example prompts whole${r.seed === null ? '' : ', "Random" whole'}, status line and welcome inside the canvas`
        + (r.cut.length ? ` [cut: ${r.cut.join(' / ')}]` : '') + (r.seed !== null && r.seed < 4 ? ` [room for Random: ${r.seed}px to spare]` : '') + (r.pill ? '' : ' [status line too wide]') + (r.top < -1 ? ` [${-r.top}px above the canvas]` : ''));
      if (shots && (w === 920 || w === 390 || w === 1400)) await p.screenshot({ path: path.join(shots, `${w}-${m}.png`) });
    }
    check(!p.errs.length, `${w}px: no script errors` + (p.errs.length ? ': ' + p.errs.join(' | ') : ''));
    await p.context().close();
  }
  await browser.close();
  console.log(fails ? `${fails} of ${runs} FAILED` : `all ${runs} passed`);
  process.exit(fails ? 1 : 0);
})().catch(e => { console.error('FAIL ' + e.message); process.exit(1); });
