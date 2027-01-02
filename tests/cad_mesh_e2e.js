// Studio > 3D Models with a mesh model (your own text-to-3D or picture-to-3D model), with a fake gateway. Phone and desktop.
//   node tests\cad_mesh_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules; needs python on PATH)   SHOTS=1 -> tests\shots\mesh-*.png
// The preview and thumbnail shown are real: tools\mesh_run.py converts the test adapter's box (no AI) first.
// Checks: Make it with > Mesh model shows the model picker, Picture and Longest side and hides the CAD-only settings;
// with no mesh model set up it says so and the button is off; a text prompt first makes a quick picture with the Image
// model and shows it with Use this, Try again and Edit prompt; Use this sends {mesh, prompt, size, limit, image} and
// loads no Chat or image model for the mesh (the desktop frees the GPU itself); Longest side takes mm, cm or in and the
// sizes shown follow the unit; Make warns when earlier runs took longer than Stop after allows; a picture-only model needs a picture, and a gallery image
// goes as its id; "GPU busy" asks before going on and then sends force; the finished mesh shows in 3D with its size,
// triangles and model; the viewer has the model's own file, STL and 3MF, Make again (no Change), and Make again fills
// the panel; an image's viewer has Make 3D, which opens the panel with that picture; the tile shows the shaded
// thumbnail; no script errors.
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), os = require('os'), path = require('path'), { execFileSync } = require('child_process');
const WEB = path.join(__dirname, '..', 'desktop', 'web'), TOOLS = path.join(__dirname, '..', 'desktop', 'tools');
const SHOTS = process.env.SHOTS ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const ORIGIN = 'http://northstar.test';

// Real preview files from the test adapter, through the real converter.
const work = fs.mkdtempSync(path.join(os.tmpdir(), 'ns-mesh-'));
let py = null;
for (const c of [process.env.NORTHSTAR_TEST_PY, 'python3', 'python'].filter(Boolean)) { try { execFileSync(c, ['-c', 'import sys; assert sys.version_info >= (3, 8)'], { stdio: 'ignore' }); py = c; break; } catch {} }
if (!py) { console.log('FAIL python 3.8+ is needed on PATH for this test'); process.exit(1); }
execFileSync(py, [path.join(TOOLS, 'mesh_adapter_example.py')], { env: { ...process.env, NORTHSTAR_MESH_OUT: work } });
execFileSync(py, ['-I', path.join(TOOLS, 'mesh_run.py'), '--status', path.join(work, 's.json'), '--job', path.join(work, 'job'), '--size', '120', '--convert', path.join(work, 'model.glb')]);
const RESULT = JSON.parse(fs.readFileSync(path.join(work, 's.json'), 'utf8')).result;
const MESH_JSON = fs.readFileSync(path.join(work, 'job', 'out', 'model.mesh.json'));
const MESH_SVG = fs.readFileSync(path.join(work, 'job', 'out', 'model.svg'));

const UI = { labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model']], steps: { fast: [4, 12, 8, ''] }, engines: {}, defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast', preloadProfile: 'fast' };
const STATUS = { engine: 'llm', ready: true, profile: null, image: 'off', llm: true, code: false, chat_model: 'Test Chat', code_model: 'Test Chat', same_model: true, busy: 0, switching: null,
  pending: 0, tasks: 0, saved: 0, cost: { today_c: 1, idle_c: 1, w: 80 }, answering: 0, clip: null, parked: false, installed: { cad: true, mesh: true, fast: true } };
const MODELS = [{ id: 'test-box', name: 'Test adapter (a box, no AI)', input: 'both', note: 'Checks the setup.', ready: true, problem: null },
  { id: 'pic3d', name: 'Picture model', input: 'image', note: 'About 4 minutes on my GPU.', ready: true, problem: null },
  { id: 'broken', name: 'Half set up', input: 'text', note: '', ready: false, problem: 'its Python was not found (C:\\x\\python.exe)' }];
const IMG = { id: 'job1-0', job: 'job1', kind: 'image', mode: 'generate', file: '2026-12/img1.png', thumb: 'thumbs/2026-12/img1.jpg', prompt: 'a red teapot', width: 512, height: 512, created: 1765000000000 };
const MESH = { id: 'cad_m1', job: 'cad_j1', kind: 'cad', mode: 'mesh', file: '2026-12/m-mesh.glb', thumb: '.thumbs/2026-12/m-mesh.glb.svg', mesh: '2026-12/m-mesh.mesh.json',
  files: { glb: '2026-12/m-mesh.glb', stl: '2026-12/m-mesh.stl', '3mf': '2026-12/m-mesh.3mf' }, prompt: 'a box to test with', params: {}, bbox: RESULT.bbox, size: 120,
  triangles: RESULT.triangles, model: 'Test adapter (a box, no AI)', model_id: 'test-box', from_image: false, format: 'glb', mime: 'model/gltf-binary', bytes: 2000, ms: 64000, created: 1766000000000 };
const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');

let G;
function gateway() {
  return async route => {
    const u = new URL(route.request().url()), p = u.pathname, m = route.request().method();
    const json = (o, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(o) });
    const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;
    if (file) { const f = path.join(WEB, file); if (!fs.existsSync(f)) return route.fulfill({ status: 404, body: '' }); return route.fulfill({ status: 200, body: fs.readFileSync(f), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : 'text/html' }); }
    if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify(UI) + ';' });
    if (p.endsWith('.mesh.json')) return route.fulfill({ status: 200, contentType: 'application/json', body: MESH_JSON });
    if (p.endsWith('.svg')) { G.svgLoads++; return route.fulfill({ status: 200, contentType: 'image/svg+xml', body: MESH_SVG }); }
    if (/\.(png|jpg)$/.test(p)) return route.fulfill({ status: 200, contentType: 'image/png', body: PNG });
    if (p === '/gw/status') return json({ ...STATUS, engine: G.engine || 'llm', profile: G.profile || null, running: G.running });
    if (m === 'POST' && p === '/sdcpp/v1/img_gen') { const b = JSON.parse(route.request().postData() || '{}'); G.imgPosts.push(b); return json({ id: 'pv' + G.imgPosts.length, status: 'queued' }); }
    if (p.startsWith('/sdcpp/v1/jobs/pv')) {
      const id = p.slice(15); if (!G.gallery.some(g => g.job === id)) G.gallery = [{ ...IMG, id: id + '-0', job: id, prompt: 'preview' }, ...G.gallery];
      return json({ id, status: 'completed', result: {} });
    }
    if (p === '/gw/cad/mesh') return json({ models: G.models, config: 'C:\\Northstar\\Engine\\config\\mesh-models.json', cad: false });
    if (m === 'POST' && p === '/gw/use') { const b = JSON.parse(route.request().postData() || '{}'); G.calls.push('load:' + b.engine); G.engine = b.engine; G.profile = b.profile || null; return json({ ok: true, ready: true }); }
    if (m === 'POST' && p === '/gw/cad') {
      const b = JSON.parse(route.request().postData() || '{}'); G.posts.push(b);
      if (G.busyOnce && !b.force) { G.busyOnce = false; return json({ error: 'gpu-busy', message: 'The mesh model needs the whole GPU, and a Chat answer is being written. Wait for it to finish, then try again.' }, 409); }
      const id = 'cad_t' + G.posts.length; G.running = [{ id, kind: 'cad', mode: '', title: b.prompt || '' }];
      G.tasks[id] = { status: 'running', stage: 'gpu', progress: 'Freeing the GPU', pct: 0.01 }; return json({ task: id }, 202);
    }
    if (p.startsWith('/gw/task/')) { const id = decodeURIComponent(p.slice(9)), d = G.tasks[id]; return d ? json({ id, kind: 'cad', ...d }) : json({ error: 'Unknown task.' }, 404); }
    if (p === '/gw/gallery') return json({ items: G.gallery, count: G.gallery.length });
    if (p === '/gw/code/models') return json({ chat: 'a.gguf', models: [] });
    if (p === '/gw/models') return json({ llm: { dir: 'models', files: [] }, image: { dir: 'image-models', folders: [], files: [] }, free: 1e12, storage: [], downloads: [] });
    if (p.startsWith('/gw/') || p.startsWith('/llm/') || p.startsWith('/sdcpp/')) return m === 'GET' ? json({}) : json({ ok: true });
    return route.fulfill({ status: 404, body: '' });
  };
}

(async () => {
  let browser;
  try { browser = await chromium.launch({ headless: true, channel: 'msedge' }); } catch { browser = await chromium.launch({ headless: true }); }
  const sizes = { desktop: { viewport: { width: 1440, height: 900 } }, phone: { ...devices['iPhone 13'] } };
  let fails = 0, runs = 0;
  const check = (ok, msg) => { runs++; if (!ok) fails++; console.log(`${ok ? 'ok  ' : 'FAIL'} ${msg}`); };
  for (const [sz, dev] of Object.entries(sizes)) {
    // ---- no mesh model set up
    G = { running: [], tasks: {}, posts: [], calls: [], gallery: [IMG], models: [], svgLoads: 0 };
    let ctx = await browser.newContext({ ...dev, colorScheme: 'dark' });
    await ctx.route('**/*', gateway());
    let page = await require('./arrive')(ctx.newPage());
    await page.goto(ORIGIN + '/', { waitUntil: 'domcontentloaded' }); await page.waitForTimeout(1000);
    await page.click('#modes [data-mode="cad"]'); await page.click('#cadKind [data-key="mesh"]'); await page.waitForTimeout(500);
    let s = await page.evaluate(() => ({ note: document.querySelector('#cadNote').textContent, dis: document.querySelector('#goBtn').disabled }));
    check(/No mesh model is set up/.test(s.note) && /step 6d/.test(s.note) && s.dis, `${sz}: with no mesh model it says how to add one, and the button is off`);
    await ctx.close();

    // ---- models set up
    G = { running: [], tasks: {}, posts: [], calls: [], imgPosts: [], gallery: [IMG, MESH], models: MODELS, svgLoads: 0, busyOnce: false };
    ctx = await browser.newContext({ ...dev, colorScheme: 'dark' });
    await ctx.addInitScript(() => { window.__confirms = []; window.confirm = m => { window.__confirms.push(m); return true; }; });
    await ctx.route('**/*', gateway());
    page = await require('./arrive')(ctx.newPage()); const errs = [];
    page.on('pageerror', e => errs.push(String(e.stack || e).slice(0, 300)));
    await page.goto(ORIGIN + '/', { waitUntil: 'domcontentloaded' }); await page.waitForTimeout(1000);
    await page.click('#modes [data-mode="cad"]'); await page.waitForTimeout(200);
    s = await page.evaluate(() => ({ code: !document.querySelector('#cadCodeSettings').hidden, mesh: document.querySelector('#cadMeshField').hidden }));
    check(s.code && s.mesh, `${sz}: CAD code is the default, with its own settings`);
    await page.click('#cadKind [data-key="mesh"]'); await page.waitForTimeout(500);
    await page.evaluate(() => { document.querySelector('.panel[data-panel="cad"] details.adv').open = true; });
    s = await page.evaluate(() => ({ field: !document.querySelector('#cadMeshField').hidden, pic: !document.querySelector('#cadPicField').hidden, size: document.querySelector('#cadSize').value,
      code: document.querySelector('#cadCodeSettings').hidden, meshSet: !document.querySelector('#cadMeshSettings').hidden, head: document.querySelector('#cadHeadModel').textContent,
      opts: [...document.querySelectorAll('#cadMeshModel option')].map(o => o.textContent), go: document.querySelector('#goLabel').textContent, sub: document.querySelector('#goSub').textContent, dis: document.querySelector('#goBtn').disabled }));
    check(s.field && s.pic && s.size === '100' && s.code && s.meshSet, `${sz}: Mesh model shows the picker, Picture and Longest side (${s.size} mm), and hides the CAD-only settings`);
    check(s.opts.length === 3 && s.opts[2].includes('not ready') && s.head === MODELS[0].name && s.go === 'Make 3D model' && !s.dis,
      `${sz}: the models from the desktop are listed, the first ready one picked (${s.opts.join(' / ')})`);
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `mesh-${sz}-panel.png`), fullPage: sz === 'phone' });

    await page.fill('#cadSize', '150'); await page.dispatchEvent('#cadSize', 'change');
    await page.click('#cadMeshLimits [data-key="600"]');
    s = await page.evaluate(() => document.querySelector('#cadFootHint').textContent);
    check(!/minute|\dm |\ds /.test(s), `${sz}: Make names no time that nobody measured on this job ("${s.slice(0, 80)}")`);
    s = await page.evaluate(() => { const was = cfg.cad.meshStop; cfg.cad.meshStop = 60; const t = cadMeshSlow(cadMeshPick()); cfg.cad.meshStop = was; return t; });
    check(/took longer than Stop after in Settings allows/.test(s), `${sz}: it warns when the last run took longer than Stop after allows`);
    await page.click('#cadUnits [data-key="in"]'); await page.waitForTimeout(100);
    s = await page.evaluate(() => ({ v: document.querySelector('#cadSize').value, mm: cfg.cad.size }));
    check(s.v === '5.91' && s.mm === 150, `${sz}: inches show the same size in the box, kept in mm (${s.v} in, ${s.mm} mm)`);
    await page.fill('#cadSize', '4'); await page.dispatchEvent('#cadSize', 'change');
    s = await page.evaluate(() => cfg.cad.size);
    check(s === 101.6, `${sz}: 4 in is kept as 101.6 mm (${s})`);
    await page.click('#cadUnits [data-key="mm"]'); await page.fill('#cadSize', '150'); await page.dispatchEvent('#cadSize', 'change');
    await page.fill('#cadPrompt', 'a box to test with');
    await page.click('#goBtn');
    await page.waitForFunction(() => !document.querySelector('#cadPreview').hidden && document.querySelector('#cadPreviewTitle').textContent.startsWith('Is this'), null, { timeout: 8000 }).catch(() => {});
    s = await page.evaluate(() => ({ title: document.querySelector('#cadPreviewTitle').textContent, img: !document.querySelector('#cadPreviewImg').hidden,
      btns: [...document.querySelectorAll('#cadPreview button')].map(b => b.textContent + (b.disabled ? ' (off)' : '')) }));
    const ip = G.imgPosts[0] || {};
    check(G.posts.length === 0 && /^a box to test with, a single object/.test(ip.prompt || '') && G.calls.includes('load:image'),
      `${sz}: a text prompt first makes a quick picture with the Image model, and no mesh job starts (${(ip.prompt || '').slice(0, 40)})`);
    check(s.title === 'Is this what you mean?' && s.img && s.btns.join() === 'Use this,Try again,Edit prompt', `${sz}: the picture shows with Use this, Try again and Edit prompt (${s.btns.join(', ')})`);
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `mesh-${sz}-preview.png`), fullPage: sz === 'phone' });
    const loadsBefore = G.calls.length;
    await page.click('#cadPreviewUse'); await page.waitForTimeout(900);
    const p1 = G.posts[0] || {};
    check(p1.mesh === 'test-box' && p1.prompt === 'a box to test with' && p1.size === 150 && p1.limit === 600 && p1.image === 'pv1-0' && !p1.image_data,
      `${sz}: Use this sends the mesh model, prompt, size, limit and the picture (${JSON.stringify(p1)})`);
    check(G.calls.length === loadsBefore, `${sz}: no Chat or image model is loaded for the mesh (the desktop frees the GPU)`);
    const hud = t => page.waitForFunction(t => document.querySelector('#hudText').textContent.includes(t), t, { timeout: 15000 }).catch(() => {});   // the page asks every second or two, later on a busy test machine
    await hud('Freeing the GPU'); s = await page.evaluate(() => ({ hud: document.querySelector('#hudText').textContent, go: document.querySelector('#goLabel').textContent }));
    check(/Freeing the GPU/.test(s.hud) && s.go === 'Modeling…', `${sz}: progress shows ("${s.hud}")`);
    G.tasks.cad_t1 = { status: 'running', stage: 'run', progress: 'Making the shape', pct: 0.5 };
    await hud('Making the shape');
    s = await page.evaluate(() => document.querySelector('#hudText').textContent);
    check(/Making the shape/.test(s), `${sz}: the model's own progress shows ("${s}")`);
    G.gallery = [MESH, IMG]; G.tasks.cad_t1 = { status: 'done', entry: MESH }; G.running = [];
    await page.waitForFunction(() => { const d = document.querySelector('#cadStage .cad-dims'); return d && d.textContent; }, null, { timeout: 8000 }).catch(() => {});
    s = await page.evaluate(() => ({ stage: document.querySelector('#cadStage').classList.contains('on'), dims: (document.querySelector('#cadStage .cad-dims') || {}).textContent,
      chips: [...document.querySelectorAll('#metaChips .chip')].map(c => c.textContent), kind: cfg.cad.kind, from: cfg.cad.from }));
    const want = RESULT.bbox.map(v => Math.round(v * 100) / 100).join(' × ') + ' mm';
    check(s.stage && s.dims === want && s.chips.includes('12 triangles') && s.chips.includes(MODELS[0].name) && s.kind === 'mesh' && !s.from,
      `${sz}: the finished mesh shows in 3D (${s.dims}; ${s.chips.join(', ')})`);
    await page.click('#cadUnits [data-key="cm"]'); await page.waitForTimeout(200);
    s = await page.evaluate(() => [...document.querySelectorAll('#metaChips .chip')].map(c => c.textContent));
    const wantCm = RESULT.bbox.map(v => Math.round(v / 10 * 100) / 100).join(' × ') + ' cm';
    check(s.includes(wantCm), `${sz}: the size follows the picked unit (${s[0]})`);
    await page.click('#cadUnits [data-key="mm"]');
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `mesh-${sz}-stage.png`) });

    // picture-only model
    await page.selectOption('#cadMeshModel', 'pic3d'); await page.evaluate(() => { T.cad.value = ''; T.cad.dispatchEvent(new Event('input')); }); await page.waitForTimeout(200);
    s = await page.evaluate(() => ({ sub: document.querySelector('#cadPicSub').textContent, hint: document.querySelector('#cadPromptHint').textContent }));
    check(/needed/.test(s.sub), `${sz}: a picture-only model says the picture is needed ("${s.sub}")`);
    const before = G.posts.length;
    await page.click('#goBtn'); await page.waitForTimeout(400);
    check(G.posts.length === before, `${sz}: without a picture nothing is sent`);
    await page.evaluate(() => document.querySelector('.src[data-src="cad"] .src-btns .tool').click()); await page.waitForTimeout(300);
    await page.click('#pickGrid button'); await page.waitForTimeout(300);
    G.busyOnce = true;
    await page.click('#goBtn'); await page.waitForTimeout(1200);
    const p2 = G.posts[before] || {}, p3 = G.posts[before + 1] || {};
    const conf = await page.evaluate(() => window.__confirms.slice(-1)[0] || '');
    check(p2.mesh === 'pic3d' && p2.image === 'job1-0' && p2.prompt === '' && !p2.force, `${sz}: a gallery picture goes as its id (${JSON.stringify(p2)})`);
    check(/whole GPU/.test(conf) && p3.force === true && p3.image === 'job1-0', `${sz}: GPU busy asks first, then sends force ("${conf.split('\n')[0].slice(0, 60)}…")`);
    G.tasks['cad_t' + G.posts.length] = { status: 'failed', error: 'test over' }; G.running = [];
    await page.waitForTimeout(2200);

    // the gallery viewer
    await page.evaluate(() => openLb(S.gallery.find(g => g.id === 'cad_m1'))); await page.waitForTimeout(800);
    const acts = await page.evaluate(() => [...document.querySelectorAll('#lbActions .btn')].map(b => b.textContent.trim()));
    const specs = await page.evaluate(() => document.querySelector('#lbSpecs') ? document.querySelector('#lbSpecs').textContent : '');
    check(acts.includes('STL') && acts.includes('3MF') && acts.includes('Make again') && !acts.includes('Change') && !acts.includes('GLB'),
      `${sz}: the viewer has the downloads and Make again, no Change (${acts.join(', ')})`);
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `mesh-${sz}-viewer.png`) });
    await page.evaluate(() => { cfg.cad.size = 80; T.cad.value = ''; });
    await page.evaluate(() => [...document.querySelectorAll('#lbActions .btn')].find(b => b.textContent.trim() === 'Make again').click()); await page.waitForTimeout(400);
    s = await page.evaluate(() => ({ kind: cfg.cad.kind, mesh: cfg.cad.mesh, size: document.querySelector('#cadSize').value, prompt: T.cad.value, mode: cfg.mode }));
    check(s.kind === 'mesh' && s.mesh === 'test-box' && s.size === '120' && s.prompt === 'a box to test with' && s.mode === 'cad', `${sz}: Make again fills the panel (${JSON.stringify(s)})`);
    await page.evaluate(() => { setSource('cad', null); cfg.cad.mesh = 'test-box'; save(); });
    await page.evaluate(() => openLb(S.gallery.find(g => g.id === 'job1-0'))); await page.waitForTimeout(600);
    await page.evaluate(() => [...document.querySelectorAll('#lbActions .btn')].find(b => b.textContent.trim() === 'Make 3D').click()); await page.waitForTimeout(400);
    s = await page.evaluate(() => ({ kind: cfg.cad.kind, mode: cfg.mode, src: S.src.cad && S.src.cad.item && S.src.cad.item.id, title: document.querySelector('.src[data-src="cad"] .src-title').textContent }));
    check(s.kind === 'mesh' && s.mode === 'cad' && s.src === 'job1-0', `${sz}: an image's Make 3D opens 3D Models with that picture ("${s.title}")`);

    // the gallery tile
    await page.evaluate(() => { const a = document.querySelector('#archive'); if (a) a.scrollIntoView(); });
    await page.waitForTimeout(800);
    const tile = await page.evaluate(() => { const im = [...document.querySelectorAll('.tile.cad img')][0]; return im ? { w: im.naturalWidth, src: im.getAttribute('src') } : null; });
    check(tile && tile.w > 0 && /m-mesh\.glb\.svg/.test(tile.src), `${sz}: the tile shows the shaded thumbnail (${tile ? tile.w + ' px wide' : 'none'})`);
    if (SHOTS) { const t = await page.$('.tile.cad'); if (t) await t.screenshot({ path: path.join(SHOTS, `mesh-${sz}-tile.png`) }); }
    check(!errs.length, `${sz}: no script errors${errs.length ? ': ' + errs.join(' | ') : ''}`);
    await ctx.close();
  }
  await browser.close();
  fs.rmSync(work, { recursive: true, force: true });
  console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`);
  process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
