// Studio > 3D Models (CAD) in the page, with a fake gateway: no desktop, no GPU, no CadQuery. Phone and desktop.
//   node tests\cad_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)   SHOTS=1 -> tests\shots\cad-*.png
// Checks: the 3D Models tab opens with its panel; Make 3D model sends the prompt and settings (tries, building and
// writing time limits, thinking, check);
// a finished model shows in 3D on the canvas (the part is drawn, with its size in mm) and becomes "Starting from";
// its dimensions show as boxes, and changing one turns the button into Rebuild, which sends only the new values
// (no Chat model needed); New part clears it; the gallery has a 3D models filter, the tile opens the viewer in 3D with
// STEP, STL, 3MF and Script downloads; dragging and pinching the view throws nothing; a model you added can be picked
// in Settings to write the parts, and Make 3D model loads it as the Chat model first; Add a model opens Manage; no script errors.
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path'), zlib = require('zlib');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const SHOTS = process.env.SHOTS ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const ORIGIN = 'http://northstar.test';
const UI = { labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model']], steps: { fast: [4, 12, 8, ''] },
  engines: { voice: 'Test Voice', music: 'Test Music' }, defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast', preloadProfile: 'fast' };
const STATUS = { engine: 'llm', ready: true, profile: null, profile_label: null, image: 'off', llm: true, code: false,
  chat_model: 'Test Chat', code_model: 'Test Chat', same_model: true, busy: 0, switching: null, pending: 0, tasks: 0, saved: 0,
  cost: { today_c: 1.2, idle_c: 3.4, w: 80 }, answering: 0, clip: null, parked: false, running: [],
  installed: { music: true, quality: true, edit: true, upscale: true, real: true, video: true, voice: true, fast: true, code: true, clip: true, cad: true } };

// A 60 x 40 x 5 mm plate as cad_worker.py writes it: each face tessellated on its own, plus its 12 edges.
function boxMesh(x, y, z) {
  const pos = [], idx = [], c = (i, j, k) => [i ? x / 2 : -x / 2, j ? y / 2 : -y / 2, k ? z / 2 : -z / 2];
  const faces = [[[0, 0, 0], [0, 1, 0], [1, 1, 0], [1, 0, 0]], [[0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]], [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]],
    [[0, 1, 0], [0, 1, 1], [1, 1, 1], [1, 1, 0]], [[0, 0, 0], [0, 0, 1], [0, 1, 1], [0, 1, 0]], [[1, 0, 0], [1, 1, 0], [1, 1, 1], [1, 0, 1]]];
  for (const f of faces) { const b = pos.length / 3; for (const v of f) pos.push(...c(...v)); idx.push(b, b + 1, b + 2, b, b + 2, b + 3); }
  const edges = [];
  for (const [a, b] of [[[0, 0, 0], [1, 0, 0]], [[1, 0, 0], [1, 1, 0]], [[1, 1, 0], [0, 1, 0]], [[0, 1, 0], [0, 0, 0]], [[0, 0, 1], [1, 0, 1]], [[1, 0, 1], [1, 1, 1]],
    [[1, 1, 1], [0, 1, 1]], [[0, 1, 1], [0, 0, 1]], [[0, 0, 0], [0, 0, 1]], [[1, 0, 0], [1, 0, 1]], [[1, 1, 0], [1, 1, 1]], [[0, 1, 0], [0, 1, 1]]]) edges.push([...c(...a), ...c(...b)]);
  return { v: 1, pos, idx, edges, min: [-x / 2, -y / 2, -z / 2], max: [x / 2, y / 2, z / 2] };
}
const SVG = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect x="1" y="3" width="8" height="4" fill="none" stroke="#333"/></svg>';
const PART = { id: 'cad_test1', job: 'cad_job1', kind: 'cad', mode: 'cad', file: '2026-12/p-cad.step', thumb: '.thumbs/2026-12/p-cad.step.svg', mesh: '2026-12/p-cad.mesh.json',
  files: { step: '2026-12/p-cad.step', stl: '2026-12/p-cad.stl', '3mf': '2026-12/p-cad.3mf', py: '2026-12/p-cad.py' }, prompt: 'a mounting plate with two holes',
  params: { length: 60, width: 40, thickness: 5, hole_diameter: 5.5 }, bbox: [60, 40, 5], volume: 11700, faces: 6, tries: 2, model: 'CadQuery', format: 'step', mime: 'model/step', bytes: 120000, ms: 21000, created: 1766000000000 };
const IMG = { id: 'job1-0', job: 'job1', kind: 'image', mode: 'generate', file: '2026-12/img1.png', thumb: 'thumbs/2026-12/img1.jpg', prompt: 'test picture', width: 512, height: 512, created: 1765000000000 };

let G;
function gateway() {
  return async route => {
    const u = new URL(route.request().url()), p = u.pathname, m = route.request().method();
    const json = (o, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(o) });
    const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;
    if (file) {
      const f = path.join(WEB, file);
      if (!fs.existsSync(f)) return route.fulfill({ status: 404, body: '' });
      return route.fulfill({ status: 200, body: fs.readFileSync(f), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.html') ? 'text/html' : 'application/json' });
    }
    if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify(UI) + ';' });
    if (p.endsWith('.mesh.json')) { G.meshLoads++; return json(boxMesh(60, 40, 5)); }
    if (p.endsWith('.svg')) return route.fulfill({ status: 200, contentType: 'image/svg+xml', body: SVG });
    if (/\.(png|jpg)$/.test(p)) return route.fulfill({ status: 200, contentType: 'image/png', body: Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64') });
    if (p === '/gw/status') return json({ ...STATUS, chat_model: G.chat === 'cad-coder.gguf' ? 'CAD Coder' : 'Test Chat', running: G.running });
    if (p === '/gw/models') return json({ llm: { dir: 'models', files: [] }, image: { dir: 'image-models', folders: [], files: [] }, free: 1e12, storage: [], downloads: [] });   // the Manage sheet
    if (p === '/gw/code/models') return json({ chat: G.chat, current: G.chat, models: [{ file: 'test-chat.gguf', name: 'Test Chat', bytes: 9e9, complete: true }, { file: 'cad-coder.gguf', name: 'CAD Coder', bytes: 5e9, complete: true }, { file: 'half.gguf', name: 'Half', bytes: 1e9, complete: false }] });
    if (m === 'POST' && p === '/gw/models/use') { const b = JSON.parse(route.request().postData() || '{}'); G.calls.push('use-model:' + b.path); G.chat = b.path; return json({ ok: true, role: 'chat', name: 'CAD Coder' }); }
    if (m === 'POST' && p === '/gw/use') { G.calls.push('load:' + JSON.parse(route.request().postData() || '{}').engine); return json({ ok: true, ready: true }); }
    if (m === 'POST' && p === '/gw/cad') { const b = JSON.parse(route.request().postData() || '{}'); G.posts.push(b); G.calls.push('cad'); const id = 'cad_t' + G.posts.length; G.running = [{ id, kind: 'cad', mode: '', title: b.prompt || '' }]; G.tasks[id] = { status: 'running', stage: 'write', progress: 'Writing the script', pct: 0.3 }; return json({ task: id }, 202); }
    if (p.startsWith('/gw/task/')) { const id = decodeURIComponent(p.slice(9)), d = G.tasks[id]; return d ? json({ id, kind: 'cad', ...d }) : json({ error: 'Unknown task.' }, 404); }
    if (p === '/gw/gallery') return json({ items: G.gallery, count: G.gallery.length });
    if (p === '/gw/chats') return json({ chats: [] });
    if (p === '/gw/memory') return json({ enabled: true, items: [] });
    if (p === '/gw/code/projects') return json({ projects: [], publicHost: 'northstar.test' });
    if (p === '/gw/voice/voices') return json({ voices: [] });
    if (p.startsWith('/gw/') || p.startsWith('/llm/') || p.startsWith('/sdcpp/')) return m === 'GET' ? json({}) : json({ ok: true });
    return route.fulfill({ status: 404, body: '' });
  };
}

// Count pixels of the part's light grey in a screenshot (PNG, 8-bit RGB or RGBA, as Chromium writes it).
function partPixels(png) {
  const w = png.readUInt32BE(16), h = png.readUInt32BE(20), ct = png[25], bpp = ct === 6 ? 4 : 3;
  const chunks = []; for (let o = 8; o < png.length;) { const n = png.readUInt32BE(o), t = png.toString('ascii', o + 4, o + 8); if (t === 'IDAT') chunks.push(png.subarray(o + 8, o + 8 + n)); o += 12 + n; }
  const raw = zlib.inflateSync(Buffer.concat(chunks)), stride = w * bpp, out = Buffer.alloc(h * stride);
  for (let y = 0; y < h; y++) {
    const f = raw[y * (stride + 1)], src = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1)), row = out.subarray(y * stride, (y + 1) * stride), up = y ? out.subarray((y - 1) * stride, y * stride) : null;
    for (let i = 0; i < stride; i++) {
      const a = i >= bpp ? row[i - bpp] : 0, b = up ? up[i] : 0, c = up && i >= bpp ? up[i - bpp] : 0;
      const pr = () => { const p = a + b - c, pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c); return pa <= pb && pa <= pc ? a : pb <= pc ? b : c; };
      row[i] = (src[i] + [0, a, b, (a + b) >> 1, f === 4 ? pr() : 0][f]) & 255;
    }
  }
  let n = 0; for (let i = 0; i < out.length; i += bpp) { const r = out[i], g = out[i + 1], b = out[i + 2]; if (r > 70 && b > r && b - r < 40 && Math.abs(g - r) < 30) n++; }
  return n;
}

(async () => {
  let browser;
  try { browser = await chromium.launch({ headless: true, channel: 'msedge' }); } catch { browser = await chromium.launch({ headless: true }); }
  const sizes = { desktop: { viewport: { width: 1440, height: 900 } }, phone: { ...devices['iPhone 13'] } };
  let fails = 0, runs = 0;
  const check = (ok, msg) => { runs++; if (!ok) fails++; console.log(`${ok ? 'ok  ' : 'FAIL'} ${msg}`); };
  for (const [sz, dev] of Object.entries(sizes)) {
    G = { running: [], tasks: {}, posts: [], gallery: [IMG], meshLoads: 0, chat: 'test-chat.gguf', calls: [] };
    const ctx = await browser.newContext({ ...dev, colorScheme: 'dark' });
    await ctx.addInitScript(() => { window.confirm = () => true; });
    await ctx.route('**/*', gateway());
    const page = await require('./arrive')(ctx.newPage()); const errs = [];
    page.on('pageerror', e => errs.push(String(e.stack || e).slice(0, 400)));
    await page.goto(ORIGIN + '/', { waitUntil: 'domcontentloaded' });
    await page.waitForTimeout(1200);

    // The Model tab
    await page.click('#modes [data-mode="cad"]');
    await page.waitForTimeout(300);
    let s = await page.evaluate(() => ({ panel: document.querySelector('.panel[data-panel="cad"]').classList.contains('on'), go: document.querySelector('#goLabel').textContent,
      from: document.querySelector('#cadFromField').hidden, hero: document.querySelector('#heroTitle').textContent }));
    check(s.panel && s.go === 'Make 3D model' && s.from, `${sz}: the 3D Models tab opens its panel ("${s.hero}", button "${s.go}")`);

    // Settings go with the request
    await page.evaluate(() => { document.querySelector('.panel[data-panel="cad"] details.adv').open = true; });
    s = await page.evaluate(() => ({ think: document.querySelector('#cadThink').checked, write: [...document.querySelectorAll('#cadWrite button')].map(b => b.textContent + (b.getAttribute('aria-pressed') === 'true' ? '*' : '')).join(','),
      foot: document.querySelector('#cadFootHint').textContent }));
    check(!s.think && s.write === '2 min,5 min,10 min*,20 min' && /shows each step and its time/.test(s.foot),
      `${sz}: writing has its own limit (10 min), thinking starts off, and Make says writing can take minutes (${s.write})`);
    await page.click('#cadTries [data-key="5"]'); await page.click('#cadLimits [data-key="120"]'); await page.click('#cadWrite [data-key="300"]');
    await page.evaluate(() => document.querySelector('#cadThink').click());
    await page.fill('#cadPrompt', 'a mounting plate with two holes');
    await page.click('#goBtn');
    await page.waitForTimeout(800);
    const p1 = G.posts[0] || {};
    check(p1.prompt === 'a mounting plate with two holes' && p1.tries === 5 && p1.limit === 120 && p1.write === 300 && p1.think === true && p1.check === true && !p1.from,
      `${sz}: Make 3D model sends the prompt and settings (${JSON.stringify(p1)})`);
    s = await page.evaluate(() => ({ hud: document.querySelector('#hudText').textContent, go: document.querySelector('#goLabel').textContent }));
    check(/Modeling/.test(s.hud) && s.go === 'Modeling…', `${sz}: progress shows while it is made ("${s.hud}")`);

    // It finishes
    G.gallery = [PART, IMG]; G.tasks.cad_t1 = { status: 'done', entry: PART }; G.running = [];
    await page.waitForFunction(() => document.querySelector('#cadStage').classList.contains('on'), null, { timeout: 10000 }).catch(() => {});
    await page.waitForTimeout(1500);
    s = await page.evaluate(() => ({ stage: document.querySelector('#cadStage').classList.contains('on'), dims: (document.querySelector('#cadStage .cad-dims') || {}).textContent,
      from: !document.querySelector('#cadFromField').hidden, name: document.querySelector('#cadFromName').textContent,
      params: [...document.querySelectorAll('#cadParams input')].map(i => i.getAttribute('aria-label') + '=' + i.value), go: document.querySelector('#goLabel').textContent }));
    check(s.stage && s.dims === '60 × 40 × 5 mm', `${sz}: the finished part shows in 3D on the canvas (${s.dims})`);
    const box = await page.$('#cadStage .cad-cv');
    const shot = box && await box.screenshot();
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `cad-${sz}-stage.png`) });
    const px = shot ? partPixels(shot) : 0;
    check(px > 2000, `${sz}: the part is drawn (${px} part-colored pixels)`);
    check(s.from && s.name === PART.prompt && s.params.join() === 'length=60,width=40,thickness=5,hole_diameter=5.5',
      `${sz}: the new part becomes "Starting from" with its dimensions (${s.params.join(', ')})`);
    check(/Change a dimension/.test(s.go), `${sz}: with nothing changed the button asks for a change ("${s.go}")`);

    // Turn and zoom the view
    const bb = await box.boundingBox();
    await page.mouse.move(bb.x + bb.width / 2, bb.y + bb.height / 2); await page.mouse.down(); await page.mouse.move(bb.x + bb.width / 2 + 80, bb.y + bb.height / 2 + 30, { steps: 5 }); await page.mouse.up();
    await page.mouse.wheel(0, -300);
    await page.waitForTimeout(300);
    const px2 = partPixels(await box.screenshot());
    check(px2 > 2000 && !errs.length, `${sz}: turning and zooming keeps the part on screen (${px2} pixels)`);

    // Rebuild with a new dimension: no prompt, only the changed value
    await page.fill('#cadParams input[aria-label="length"]', '75');
    s = await page.evaluate(() => ({ go: document.querySelector('#goLabel').textContent, sub: document.querySelector('#goSub').textContent }));
    check(s.go === 'Rebuild' && s.sub === 'no AI needed', `${sz}: a changed dimension turns the button into Rebuild (${s.go}, ${s.sub})`);
    const usesBefore = await page.evaluate(() => 0);
    await page.click('#goBtn'); await page.waitForTimeout(600);
    const p2 = G.posts[1] || {};
    check(p2.from === PART.id && !p2.prompt && JSON.stringify(p2.params) === '{"length":75}', `${sz}: Rebuild sends only the new value (${JSON.stringify(p2)})`);
    G.tasks.cad_t2 = { status: 'done', entry: PART }; G.running = [];
    await page.waitForTimeout(2500);

    // A typed change goes with the earlier part
    await page.fill('#cadPrompt', 'make it 8 mm thick');
    s = await page.evaluate(() => document.querySelector('#goLabel').textContent);
    check(s === 'Change 3D model', `${sz}: a typed change says Change 3D model ("${s}")`);
    await page.click('#cadFromClear');
    s = await page.evaluate(() => ({ from: document.querySelector('#cadFromField').hidden, go: document.querySelector('#goLabel').textContent }));
    check(s.from && s.go === 'Make 3D model', `${sz}: New part clears "Starting from"`);

    // Gallery: 3D models filter, tile, viewer
    await page.evaluate(() => document.querySelector('#filters [data-key="cad"]').click());
    await page.waitForTimeout(300);
    s = await page.evaluate(() => ({ tiles: [...document.querySelectorAll('#grid .tile')].map(t => t.dataset.id), n: document.querySelector('#filters [data-key="cad"] .n').textContent,
      badge: (document.querySelector('#grid .tile.cad .badge') || {}).textContent }));
    check(s.tiles.join() === PART.id && s.n === '1' && s.badge === '3D model', `${sz}: the 3D models filter shows only models (${s.tiles.join()}, badge ${s.badge})`);
    await page.evaluate(() => document.querySelector('#grid .tile.cad').click());
    await page.waitForTimeout(1500);
    s = await page.evaluate(() => ({ cad: !document.querySelector('#lbCad').hidden, img: !document.querySelector('#lbImg').hidden, dims: (document.querySelector('#lbCad .cad-dims') || {}).textContent,
      acts: [...document.querySelectorAll('#lbActions .btn')].map(b => b.textContent.trim()), dl: [...document.querySelectorAll('#lbActions a[download]')].map(a => a.getAttribute('download')),
      specs: [...document.querySelectorAll('#lbSpecs dt')].map(d => d.textContent) }));
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `cad-${sz}-viewer.png`) });
    check(s.cad && !s.img && s.dims === '60 × 40 × 5 mm', `${sz}: the gallery viewer shows the part in 3D`);
    check(['Download', 'STL', '3MF', 'Script', 'Change'].every(x => s.acts.includes(x)) && !s.acts.includes('Re-roll'), `${sz}: viewer buttons: ${s.acts.join(', ')}`);
    check(s.dl.some(d => /\.step$/.test(d)) && s.dl.some(d => /\.stl$/.test(d)) && s.dl.some(d => /\.3mf$/.test(d)) && s.dl.some(d => /\.py$/.test(d)), `${sz}: downloads are named by type (${s.dl.join(', ')})`);
    check(s.specs.includes('Size') && s.specs.includes('Dimensions'), `${sz}: the viewer lists size and dimensions`);
    const lbBox = await page.$('#lbCad .cad-cv');
    const lpx = lbBox ? partPixels(await lbBox.screenshot()) : 0;
    check(lpx > 2000, `${sz}: the viewer draws the part (${lpx} pixels)`);
    // Change from the viewer sets Model up to change this part
    await page.evaluate(() => [...document.querySelectorAll('#lbActions .btn')].find(b => b.textContent.trim() === 'Change').click());
    await page.waitForTimeout(500);
    s = await page.evaluate(() => ({ mode: document.querySelector('#modes [data-mode="cad"]').getAttribute('aria-selected'), from: !document.querySelector('#cadFromField').hidden, lb: document.querySelector('#lb').open }));
    check(s.mode === 'true' && s.from && !s.lb, `${sz}: Change in the viewer opens 3D Models starting from the part`);
    // Another item takes the canvas: the 3D view goes away
    await page.evaluate(() => { showEntry(S.gallery.find(g => g.kind === 'image')); });
    s = await page.evaluate(() => ({ on: document.querySelector('#cadStage').classList.contains('on'), cv: !!document.querySelector('#cadStage canvas') }));
    check(!s.on && !s.cv, `${sz}: showing a picture removes the 3D view`);

    // A model you added writes the parts: pick it in Settings; Make 3D model loads it as the Chat model, then runs
    await page.evaluate(() => { cadUse(null); document.querySelector('.panel[data-panel="cad"] details.adv').open = true; });
    await page.waitForTimeout(600);
    s = await page.evaluate(() => [...document.querySelectorAll('#cadWriter option')].map(o => o.textContent));
    check(s.join('|') === 'Your Chat model|Test Chat|CAD Coder' && /^Now Test Chat\. /.test(await page.textContent('#cadWriterNote')), `${sz}: Settings lists your downloaded models to write the parts, and the note under the box names the Chat model (${s.join(', ')})`);
    await page.selectOption('#cadWriter', 'cad-coder.gguf');
    if (SHOTS) { await page.evaluate(() => document.querySelector('#cadWriter').scrollIntoView({ block: 'center' })); await page.screenshot({ path: path.join(SHOTS, `cad-${sz}-writer.png`) }); }
    s = await page.evaluate(() => ({ note: document.querySelector('#cadWriterNote').textContent, saved: JSON.parse(localStorage.getItem('northstar.settings2')).cad.writer }));
    check(s.saved === 'cad-coder.gguf' && /CAD Coder loads as your Chat model/.test(s.note), `${sz}: the pick is kept and says what it does ("${s.note}")`);
    G.calls = [];
    await page.fill('#cadPrompt', 'a spacer, 12 mm outside, 5.3 mm hole, 15 mm long');
    await page.click('#goBtn'); await page.waitForTimeout(2500);
    check(G.calls.join() === 'use-model:cad-coder.gguf,load:llm,cad' && (G.posts[G.posts.length - 1] || {}).prompt === 'a spacer, 12 mm outside, 5.3 mm hole, 15 mm long',
      `${sz}: Make 3D model loads the picked model first, then starts (${G.calls.join(', ')})`);
    G.tasks['cad_t' + G.posts.length] = { status: 'failed', error: 'test stop' }; G.running = [];
    await page.waitForTimeout(2200);
    // Picked model already running: no switch
    G.calls = [];
    await page.evaluate(() => cadUse(null)); await page.fill('#cadPrompt', 'a washer'); await page.click('#goBtn'); await page.waitForTimeout(1500);
    check(G.calls.join() === 'cad', `${sz}: with the picked model already loaded it starts at once (${G.calls.join(', ')})`);
    G.tasks['cad_t' + G.posts.length] = { status: 'failed', error: 'test stop' }; G.running = [];
    await page.waitForTimeout(2200);
    await page.evaluate(() => document.querySelector('#cadAddModel').click()); await page.waitForTimeout(500);
    s = await page.evaluate(() => document.querySelector('#modelsSheet').open);
    check(s, `${sz}: Add a model opens Settings, where models are added by link or upload`);
    await page.evaluate(() => document.querySelector('#modelsSheet').close());
    check(!errs.length, `${sz}: no script errors${errs.length ? ': ' + errs.join(' | ') : ''}`);
    await ctx.close();
  }
  await browser.close();
  console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`);
  process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
