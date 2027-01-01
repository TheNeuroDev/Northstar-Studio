// Studio > 3D Models viewer tools and opening files, with a fake gateway: no desktop, no GPU. Phone and desktop.
//   node tests\cad_viewer_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)   SHOTS=1 -> tests\shots\cadview-*.png
// Checks: Top, Front, Right and Iso views and Flat turn the camera; Measure between two tapped points on a 60 x 40 x 5
// plate reads 40 mm; Section cuts the part (the inside shows in its own color) and moves with its slider; STL
// (binary), OBJ, 3MF (zip, in inches) and GLB (Y-up, with a node rotation) open in the browser at their true size,
// view only, with no download button; a STEP file goes to the desktop as {import: {name, data}}; an opened STEP item
// has no Change button; no script errors.
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path'), zlib = require('zlib');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const SHOTS = process.env.SHOTS ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const ORIGIN = 'http://northstar.test';
const UI = { labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model']], steps: { fast: [4, 12, 8, ''] }, engines: {}, defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast', preloadProfile: 'fast' };
const STATUS = { engine: 'llm', ready: true, profile: null, image: 'off', llm: true, code: false, chat_model: 'Test Chat', code_model: 'Test Chat', same_model: true, busy: 0, switching: null,
  pending: 0, tasks: 0, saved: 0, cost: { today_c: 1, idle_c: 1, w: 80 }, answering: 0, clip: null, parked: false, installed: { cad: true, clip: true, voice: true, music: true, fast: true } };

// A 60 x 40 x 5 mm box as triangles (12), centered on the origin.
function boxTris(x, y, z) {
  const c = (i, j, k) => [i ? x / 2 : -x / 2, j ? y / 2 : -y / 2, k ? z / 2 : -z / 2], out = [];
  const faces = [[[0, 0, 0], [0, 1, 0], [1, 1, 0], [1, 0, 0]], [[0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]], [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]],
    [[0, 1, 0], [0, 1, 1], [1, 1, 1], [1, 1, 0]], [[0, 0, 0], [0, 0, 1], [0, 1, 1], [0, 1, 0]], [[1, 0, 0], [1, 1, 0], [1, 1, 1], [1, 0, 1]]];
  for (const f of faces) { const q = f.map(v => c(...v)); out.push([q[0], q[1], q[2]], [q[0], q[2], q[3]]); }
  return out;
}
function meshJson() {
  const pos = [], idx = []; for (const t of boxTris(60, 40, 5)) for (const p of t) { idx.push(pos.length / 3); pos.push(...p); }
  return { v: 1, pos, idx, edges: [], min: [-30, -20, -2.5], max: [30, 20, 2.5] };
}
const stlBin = () => { const T = boxTris(60, 40, 5), b = Buffer.alloc(84 + T.length * 50); b.writeUInt32LE(T.length, 80); T.forEach((t, i) => t.flat().forEach((v, k) => b.writeFloatLE(v, 84 + i * 50 + 12 + k * 4))); return b; };
const objTxt = () => { const T = boxTris(60, 40, 5), v = [], f = []; T.forEach(t => { const b = v.length; t.forEach(p => v.push('v ' + p.join(' '))); f.push(`f ${b + 1} ${b + 2} ${b + 3}`); }); return Buffer.from(v.join('\n') + '\n' + f.join('\n') + '\n'); };
function zip(files) {   // deflated entries, central directory, end record
  const loc = [], cen = []; let off = 0;
  for (const [name, txt] of Object.entries(files)) {
    const raw = Buffer.from(txt), d = zlib.deflateRawSync(raw), n = Buffer.from(name), h = Buffer.alloc(30);
    h.writeUInt32LE(0x04034b50, 0); h.writeUInt16LE(20, 4); h.writeUInt16LE(8, 8); h.writeUInt32LE(d.length, 18); h.writeUInt32LE(raw.length, 22); h.writeUInt16LE(n.length, 26);
    const c = Buffer.alloc(46); c.writeUInt32LE(0x02014b50, 0); c.writeUInt16LE(20, 4); c.writeUInt16LE(20, 6); c.writeUInt16LE(8, 10); c.writeUInt32LE(d.length, 20); c.writeUInt32LE(raw.length, 24); c.writeUInt16LE(n.length, 28); c.writeUInt32LE(off, 42);
    loc.push(h, n, d); cen.push(c, n); off += 30 + n.length + d.length;
  }
  const cd = Buffer.concat(cen), e = Buffer.alloc(22); e.writeUInt32LE(0x06054b50, 0); e.writeUInt16LE(cen.length / 2, 8); e.writeUInt16LE(cen.length / 2, 10); e.writeUInt32LE(cd.length, 12); e.writeUInt32LE(off, 16);
  return Buffer.concat([...loc, cd, e]);
}
function threeMf() {   // the plate in inches: 60 x 40 x 5 mm = 2.3622 x 1.5748 x 0.19685 in
  const T = boxTris(60 / 25.4, 40 / 25.4, 5 / 25.4), v = [], tr = [];
  T.forEach(t => { const b = v.length; t.forEach(p => v.push(`<vertex x="${p[0]}" y="${p[1]}" z="${p[2]}"/>`)); tr.push(`<triangle v1="${b}" v2="${b + 1}" v3="${b + 2}"/>`); });
  return zip({ '[Content_Types].xml': '<Types/>', '3D/3dmodel.model': `<?xml version="1.0"?><model unit="inch" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources><object id="1" type="model"><mesh><vertices>${v.join('')}</vertices><triangles>${tr.join('')}</triangles></mesh></object></resources><build><item objectid="1" transform="1 0 0 0 1 0 0 0 1 10 0 0"/></build></model>` });
}
function glb() {   // positions in mm, Y-up as CadQuery writes them: (x, z, -y); a root node turning -90 deg about X back
  const T = boxTris(60, 40, 5), pos = T.flat().map(p => [p[0], p[2], -p[1]]).flat(), bin = Buffer.alloc(pos.length * 4); pos.forEach((v, i) => bin.writeFloatLE(v, i * 4));
  const json = { asset: { version: '2.0' }, scene: 0, scenes: [{ nodes: [0] }], nodes: [{ mesh: 0 }], meshes: [{ primitives: [{ attributes: { POSITION: 0 } }] }],
    accessors: [{ bufferView: 0, componentType: 5126, count: pos.length / 3, type: 'VEC3' }], bufferViews: [{ buffer: 0, byteLength: bin.length }], buffers: [{ byteLength: bin.length }] };
  let js = Buffer.from(JSON.stringify(json)); js = Buffer.concat([js, Buffer.alloc((4 - js.length % 4) % 4, 0x20)]);
  const hd = Buffer.alloc(12); hd.writeUInt32LE(0x46546C67, 0); hd.writeUInt32LE(2, 4); hd.writeUInt32LE(12 + 8 + js.length + 8 + bin.length, 8);
  const ch = (len, type) => { const b = Buffer.alloc(8); b.writeUInt32LE(len, 0); b.writeUInt32LE(type, 4); return b; };
  return Buffer.concat([hd, ch(js.length, 0x4E4F534A), js, ch(bin.length, 0x004E4942), bin]);
}
const PART = { id: 'cad_v1', job: 'j', kind: 'cad', mode: 'cad', file: '2026-12/v-cad.step', mesh: '2026-12/v-cad.mesh.json', files: { step: '2026-12/v-cad.step', stl: '2026-12/v-cad.stl', py: '2026-12/v-cad.py' },
  prompt: 'plate', params: { length: 60 }, bbox: [60, 40, 5], faces: 6, ms: 1000, created: 1766000000000 };
const OPENED = { ...PART, id: 'cad_v2', mode: 'import', mesh: '2026-12/w-cad.mesh.json', files: { step: '2026-12/w-cad.step', stl: '2026-12/w-cad.stl' }, prompt: 'bracket', params: {} };
let G;
function gateway() {
  return async route => {
    const u = new URL(route.request().url()), p = u.pathname, m = route.request().method();
    const json = (o, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(o) });
    const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;
    if (file) { const f = path.join(WEB, file); if (!fs.existsSync(f)) return route.fulfill({ status: 404, body: '' }); return route.fulfill({ status: 200, body: fs.readFileSync(f), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : 'text/html' }); }
    if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify(UI) + ';' });
    if (p.endsWith('.mesh.json')) return json(meshJson());
    if (p === '/gw/status') return json({ ...STATUS, running: [] });
    if (m === 'POST' && p === '/gw/cad') { G.posts.push(JSON.parse(route.request().postData() || '{}')); return json({ task: 'cad_t' + G.posts.length }, 202); }
    if (p.startsWith('/gw/task/')) return json({ status: 'running', stage: 'build', progress: 'Reading the STEP file', pct: 0.5 });
    if (p === '/gw/gallery') return json({ items: [PART, OPENED], count: 2 });
    if (p === '/gw/code/models') return json({ chat: 'a.gguf', models: [] });
    if (p.startsWith('/gw/') || p.startsWith('/llm/') || p.startsWith('/sdcpp/')) return m === 'GET' ? json({}) : json({ ok: true });
    return route.fulfill({ status: 404, body: '' });
  };
}
// Screen point (CSS px, page coordinates) of a point in mm, through the stage view's own camera.
const toScreen = (page, pt) => page.evaluate(pt => {
  const box = document.querySelector('#cadStage'), v = box._cadView, r = v.cv.getBoundingClientRect(), q = M4.apply(v.matrices()[1], pt);
  return [r.left + (q[0] + 1) / 2 * r.width, r.top + (1 - q[1]) / 2 * r.height];
}, pt);
const cam = page => page.evaluate(() => { const v = document.querySelector('#cadStage')._cadView; return { yaw: +v.yaw.toFixed(3), pitch: +v.pitch.toFixed(3), flat: v.flat }; });
function countPx(png, test) {
  const w = png.readUInt32BE(16), h = png.readUInt32BE(20), bpp = png[25] === 6 ? 4 : 3, chunks = [];
  for (let o = 8; o < png.length;) { const n = png.readUInt32BE(o), t = png.toString('ascii', o + 4, o + 8); if (t === 'IDAT') chunks.push(png.subarray(o + 8, o + 8 + n)); o += 12 + n; }
  const raw = zlib.inflateSync(Buffer.concat(chunks)), stride = w * bpp, out = Buffer.alloc(h * stride);
  for (let y = 0; y < h; y++) {
    const f = raw[y * (stride + 1)], src = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1)), row = out.subarray(y * stride, (y + 1) * stride), up = y ? out.subarray((y - 1) * stride, y * stride) : null;
    for (let i = 0; i < stride; i++) { const a = i >= bpp ? row[i - bpp] : 0, b = up ? up[i] : 0, c = up && i >= bpp ? up[i - bpp] : 0; const pr = () => { const p = a + b - c, pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c); return pa <= pb && pa <= pc ? a : pb <= pc ? b : c; }; row[i] = (src[i] + [0, a, b, (a + b) >> 1, f === 4 ? pr() : 0][f]) & 255; }
  }
  let n = 0; for (let i = 0; i < out.length; i += bpp) if (test(out[i], out[i + 1], out[i + 2])) n++; return n;
}
const isCut = (r, g, b) => r > 150 && r - b > 60 && g > 60 && g < r;   // the section's inside color

(async () => {
  let browser;
  try { browser = await chromium.launch({ headless: true, channel: 'msedge' }); } catch { browser = await chromium.launch({ headless: true }); }
  const sizes = { desktop: { viewport: { width: 1440, height: 900 } }, phone: { ...devices['iPhone 13'] } };
  let fails = 0, runs = 0;
  const check = (ok, msg) => { runs++; if (!ok) fails++; console.log(`${ok ? 'ok  ' : 'FAIL'} ${msg}`); };
  for (const [sz, dev] of Object.entries(sizes)) {
    G = { posts: [] };
    const ctx = await browser.newContext({ ...dev, colorScheme: 'dark' });
    await ctx.route('**/*', gateway());
    const page = await require('./arrive')(ctx.newPage()); const errs = [];
    page.on('pageerror', e => errs.push(String(e.stack || e).slice(0, 300)));
    await page.goto(ORIGIN + '/', { waitUntil: 'domcontentloaded' }); await page.waitForTimeout(1200);
    await page.evaluate(() => { setMode('cad', false); showEntry(S.gallery.find(g => g.id === 'cad_v1')); });
    await page.waitForTimeout(1000);
    const stageBox = await page.$('#cadStage');
    await stageBox.scrollIntoViewIfNeeded();
    const tool = label => page.evaluate(l => [...document.querySelectorAll('#cadStage .cad-tool')].find(b => b.textContent === l).click(), label);

    // Views and Flat
    await tool('Top'); let c = await cam(page);
    check(Math.abs(c.pitch - Math.PI / 2) < 0.01, `${sz}: Top looks straight down (pitch ${c.pitch})`);
    await tool('Front'); c = await cam(page); check(Math.abs(c.pitch) < 0.01 && Math.abs(c.yaw + Math.PI / 2) < 0.01, `${sz}: Front looks along Y`);
    await tool('Right'); c = await cam(page); check(Math.abs(c.pitch) < 0.01 && Math.abs(c.yaw) < 0.01, `${sz}: Right looks along X`);
    await tool('Flat'); c = await cam(page);
    const flatSaved = await page.evaluate(() => JSON.parse(localStorage.getItem('northstar.cad.flat')));
    check(c.flat && flatSaved === true, `${sz}: Flat turns perspective off and is remembered`);

    // Measure: top view, two points on the top face 40 mm apart along X
    await tool('Top'); await tool('Measure'); await page.waitForTimeout(200);
    for (const pt of [[-20, 0, 2.5], [20, 0, 2.5]]) { const [x, y] = await toScreen(page, pt); await page.mouse.click(x, y); await page.waitForTimeout(150); }
    let read = await page.evaluate(() => document.querySelector('#cadStage .cad-readout').textContent);
    check(/^40 mm/.test(read) && /X 40/.test(read), `${sz}: Measure reads the distance between two taps ("${read}")`);
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `cadview-${sz}-measure.png`) });
    for (const pt of [[-25, -15, 2.5], [25, 15, 2.5]]) { const [x, y] = await toScreen(page, pt); await page.mouse.click(x, y); await page.waitForTimeout(150); }
    read = await page.evaluate(() => document.querySelector('#cadStage .cad-readout').textContent);
    const diag = Math.hypot(50, 30);
    check(Math.abs(parseFloat(read) - diag) < 0.5, `${sz}: a third tap starts over; a diagonal reads ${diag.toFixed(1)} mm ("${read}")`);
    await tool('Measure');

    // Section
    await tool('Flat'); await tool('Iso'); await tool('Section'); await page.waitForTimeout(400);
    const cv = await page.$('#cadStage .cad-cv');
    const cut1 = countPx(await cv.screenshot(), isCut);
    const bar = await page.evaluate(() => ({ shown: !document.querySelector('#cadStage .cad-cutbar').hidden, at: document.querySelector('#cadStage .cad-cutat').textContent }));
    check(bar.shown && bar.at === 'X 0 mm' && cut1 > 500, `${sz}: Section cuts the part at X 0 mm and shows its inside (${cut1} px)`);
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `cadview-${sz}-section.png`) });
    await page.evaluate(() => { const r = document.querySelector('#cadStage .cad-cutbar input'); r.value = '900'; r.dispatchEvent(new Event('input')); });
    await page.waitForTimeout(300);
    const at2 = await page.evaluate(() => document.querySelector('#cadStage .cad-cutat').textContent);
    check(at2 === 'X 24 mm', `${sz}: the slider moves the cut (${at2})`);
    await page.evaluate(() => [...document.querySelectorAll('#cadStage .cad-axes .cad-tool')][2].click());
    const at3 = await page.evaluate(() => document.querySelector('#cadStage .cad-cutat').textContent);
    check(at3 === 'Z 2 mm', `${sz}: Z cuts across the thickness (${at3})`);
    await tool('Section');
    const cut0 = countPx(await cv.screenshot(), isCut);
    check(cut0 < 50, `${sz}: Section off shows the whole part again (${cut0} px of inside color)`);

    // Open files from this device
    const open = async (name, buffer) => { await page.setInputFiles('#cadFileInput', { name, mimeType: 'application/octet-stream', buffer }); await page.waitForTimeout(900);
      return page.evaluate(() => ({ dims: document.querySelector('#cadStage .cad-dims').textContent, chips: [...document.querySelectorAll('#metaChips .chip')].map(x => x.textContent), title: document.querySelector('#metaPrompt').textContent,
        dl: getComputedStyle(document.querySelector('#dlBtn')).display })); };
    for (const [name, buf, want] of [['plate.stl', stlBin(), '60 × 40 × 5 mm'], ['plate.obj', objTxt(), '60 × 40 × 5 mm'], ['plate.3mf', threeMf(), '60 × 40 × 5 mm'], ['plate.glb', glb(), '60 × 40 × 5 mm']]) {
      const r = await open(name, buf);
      check(r.dims === want && r.title === name && r.chips.includes('view only, not saved') && r.dl === 'none', `${sz}: ${name} opens in the browser at ${r.dims} (${r.chips.join(', ')})`);
    }
    if (SHOTS) await page.screenshot({ path: path.join(SHOTS, `cadview-${sz}-opened.png`) });
    const step = Buffer.from('ISO-10303-21;\nHEADER;\nFILE_NAME(\'part\');\nENDSEC;\nDATA;\n#1=CARTESIAN_POINT(\'\',(0.,0.,0.));\nENDSEC;\nEND-ISO-10303-21;\n');
    await page.setInputFiles('#cadFileInput', { name: 'bracket.step', mimeType: 'application/octet-stream', buffer: step }); await page.waitForTimeout(800);
    const p1 = G.posts[0] || {};
    check(p1.import && p1.import.name === 'bracket.step' && Buffer.from(p1.import.data || '', 'base64').equals(step), `${sz}: a STEP file goes to the desktop whole (${p1.import ? p1.import.name : 'nothing sent'})`);
    const hud = await page.evaluate(() => document.querySelector('#hudText').textContent);
    check(/Reading the STEP file/.test(hud), `${sz}: progress shows while the desktop converts it ("${hud}")`);
    await page.evaluate(() => { closeLb(); openLb(S.gallery.find(g => g.id === 'cad_v2')); }); await page.waitForTimeout(800);
    const acts = await page.evaluate(() => [...document.querySelectorAll('#lbActions .btn')].map(b => b.textContent.trim()));
    check(!acts.includes('Change') && acts.includes('STL'), `${sz}: an opened STEP item has no Change button (${acts.join(', ')})`);
    check(!errs.length, `${sz}: no script errors${errs.length ? ': ' + errs.join(' | ') : ''}`);
    await ctx.close();
  }
  await browser.close();
  console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`);
  process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
