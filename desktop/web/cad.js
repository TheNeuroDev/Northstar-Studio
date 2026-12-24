// Northstar page: Studio > 3D Models (CAD): the composer panel, the 3D viewer, the stage and viewer views of a model.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
// Gateway: gw\cad.ps1 (POST /gw/cad). A model item (kind 'cad') has file (STEP), files {step, stl, 3mf, glb, py},
// mesh (the preview, from tools\cad_worker.py: {pos, idx, edges, min, max} in mm), thumb (a line drawing), params, bbox.
'use strict';

/* ---------------- 3D viewer: plain WebGL, no library (the page loads nothing from outside) ---------------- */
// Drag to turn, right-drag / Shift-drag / two fingers to move, wheel / pinch to zoom, double-tap to reset.
const CAD_MESH = new Map();   // item id -> the parsed preview (the last few, so flipping through the viewer is quick)
async function cadMesh(it) {
  if (CAD_MESH.has(it.id)) return CAD_MESH.get(it.id);
  const r = await fetch(fileUrl(it.mesh)); if (!r.ok) throw new Error('HTTP ' + r.status);
  const m = await r.json();
  if (!m || !Array.isArray(m.pos) || !Array.isArray(m.idx)) throw new Error('not a preview file');
  CAD_MESH.set(it.id, m); if (CAD_MESH.size > 6) CAD_MESH.delete(CAD_MESH.keys().next().value);
  return m;
}
const M4 = {
  persp(fov, a, n, f) { const t = 1 / Math.tan(fov / 2), d = 1 / (n - f); return [t / a, 0, 0, 0, 0, t, 0, 0, 0, 0, (f + n) * d, -1, 0, 0, 2 * f * n * d, 0]; },
  look(e, c, up) {
    const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]], norm = v => { const l = Math.hypot(...v) || 1; return v.map(x => x / l); };
    const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]], dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    const z = norm(sub(e, c)), x = norm(cross(up, z)), y = cross(z, x);
    return [x[0], y[0], z[0], 0, x[1], y[1], z[1], 0, x[2], y[2], z[2], 0, -dot(x, e), -dot(y, e), -dot(z, e), 1];
  },
  mul(a, b) { const o = new Array(16); for (let i = 0; i < 4; i++) for (let j = 0; j < 4; j++) { let s = 0; for (let k = 0; k < 4; k++) s += a[k * 4 + j] * b[i * 4 + k]; o[i * 4 + j] = s; } return o; }
};
const CAD_VS = `attribute vec3 p; attribute vec3 n; uniform mat4 mvp; uniform mat4 mv; varying vec3 vn;
void main() { vn = (mv * vec4(n, 0.0)).xyz; gl_Position = mvp * vec4(p, 1.0); }`;
const CAD_FS = `precision mediump float; varying vec3 vn; uniform vec3 col;
void main() { vec3 nn = normalize(vn); if (!gl_FrontFacing) nn = -nn;
  float d = max(dot(nn, normalize(vec3(0.4, 0.6, 1.0))), 0.0) * 0.75 + max(dot(nn, normalize(vec3(-0.6, -0.2, 0.4))), 0.0) * 0.25;
  gl_FragColor = vec4(col * (0.32 + 0.78 * d), 1.0); }`;
const CAD_LVS = `attribute vec3 p; uniform mat4 mvp; void main() { gl_Position = mvp * vec4(p, 1.0); }`;
const CAD_LFS = `precision mediump float; uniform vec4 col; void main() { gl_FragColor = col; }`;

class CadView {
  constructor(box) {
    this.box = box; this.mode = store.get('cad.view', 'edges');   // edges | solid | wire
    this.cv = el('canvas', 'cad-cv'); this.cv.setAttribute('aria-label', '3D view: drag to turn, pinch or scroll to zoom');
    this.gl = this.cv.getContext('webgl', { antialias: true, alpha: true, premultipliedAlpha: true });
    this.tools = el('div', 'cad-tools');
    this.dims = el('div', 'cad-dims');
    box.innerHTML = ''; box.classList.add('cad-view'); box.append(this.cv, this.dims, this.tools);
    const b = (label, title, fn) => { const x = el('button', 'cad-tool', label); x.type = 'button'; x.title = title; x.onclick = fn; this.tools.append(x); return x; };
    this.modeBtn = b('', 'Change how the part is drawn', () => { this.mode = { edges: 'solid', solid: 'wire', wire: 'edges' }[this.mode]; store.set('cad.view', this.mode); this.syncMode(); this.draw(); });
    b('Reset', 'Back to the starting view', () => { this.home(); this.draw(); });
    this.syncMode();
    if (!this.gl) { this.box.classList.add('no-gl'); this.dims.textContent = 'This browser cannot show 3D here. Download the files to open them.'; return; }
    this.prog = this.program(CAD_VS, CAD_FS); this.lprog = this.program(CAD_LVS, CAD_LFS);
    this.ptrs = new Map();
    this.cv.addEventListener('pointerdown', e => this.down(e));
    this.cv.addEventListener('pointermove', e => this.move(e));
    for (const t of ['pointerup', 'pointercancel', 'pointerleave']) this.cv.addEventListener(t, e => { this.ptrs.delete(e.pointerId); this.pinch = null; });
    this.cv.addEventListener('wheel', e => { e.preventDefault(); this.zoom(Math.exp(e.deltaY * 0.0015)); }, { passive: false });
    this.cv.addEventListener('dblclick', () => { this.home(); this.draw(); });
    this.cv.addEventListener('contextmenu', e => e.preventDefault());
    this.ro = new ResizeObserver(() => this.draw()); this.ro.observe(this.cv);
  }
  syncMode() { this.modeBtn.textContent = { edges: 'Solid + edges', solid: 'Solid', wire: 'Wireframe' }[this.mode]; }
  program(vs, fs) {
    const gl = this.gl, p = gl.createProgram();
    for (const [t, src] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]]) { const s = gl.createShader(t); gl.shaderSource(s, src); gl.compileShader(s); gl.attachShader(p, s); }
    gl.linkProgram(p); return p;
  }
  // Each CAD face was tessellated on its own, so averaging normals over shared points shades curved faces smooth
  // and keeps the edges between faces sharp. Drawn without an index buffer (any size works on any phone).
  load(m) {
    if (!this.gl) return;
    const gl = this.gl, P = m.pos, I = m.idx, nv = P.length / 3, N = new Float32Array(P.length);
    for (let t = 0; t < I.length; t += 3) {
      const a = I[t] * 3, b = I[t + 1] * 3, c = I[t + 2] * 3;
      const ux = P[b] - P[a], uy = P[b + 1] - P[a + 1], uz = P[b + 2] - P[a + 2], vx = P[c] - P[a], vy = P[c + 1] - P[a + 1], vz = P[c + 2] - P[a + 2];
      const nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx;
      for (const k of [a, b, c]) { N[k] += nx; N[k + 1] += ny; N[k + 2] += nz; }
    }
    const tp = new Float32Array(I.length * 3), tn = new Float32Array(I.length * 3);
    for (let i = 0; i < I.length; i++) {
      const k = I[i] * 3; if (I[i] >= nv) continue;
      const l = Math.hypot(N[k], N[k + 1], N[k + 2]) || 1;
      tp[i * 3] = P[k]; tp[i * 3 + 1] = P[k + 1]; tp[i * 3 + 2] = P[k + 2];
      tn[i * 3] = N[k] / l; tn[i * 3 + 1] = N[k + 1] / l; tn[i * 3 + 2] = N[k + 2] / l;
    }
    const lines = [];
    for (const e of m.edges || []) for (let i = 0; i + 5 < e.length; i += 3) lines.push(e[i], e[i + 1], e[i + 2], e[i + 3], e[i + 4], e[i + 5]);
    const buf = a => { const b = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferData(gl.ARRAY_BUFFER, a, gl.STATIC_DRAW); return b; };
    this.free();
    this.bp = buf(tp); this.bn = buf(tn); this.bl = buf(new Float32Array(lines));
    this.nt = I.length; this.nl = lines.length / 3;
    const lo = m.min || [0, 0, 0], hi = m.max || [1, 1, 1];
    this.c = [0, 1, 2].map(i => (lo[i] + hi[i]) / 2);
    this.r = Math.max(1e-3, Math.hypot(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]) / 2);
    const fmt = v => (Math.round(v * 100) / 100).toString();
    this.dims.textContent = `${fmt(hi[0] - lo[0])} × ${fmt(hi[1] - lo[1])} × ${fmt(hi[2] - lo[2])} mm`;
    this.home(); this.draw();
  }
  home() { this.yaw = -0.7; this.pitch = 0.5; this.dist = this.r / Math.sin(0.4) * 1.08; this.pan = [0, 0, 0]; }
  free() { const gl = this.gl; if (gl) for (const b of [this.bp, this.bn, this.bl]) if (b) gl.deleteBuffer(b); this.bp = this.bn = this.bl = null; }
  dispose() { this.free(); if (this.ro) this.ro.disconnect(); cancelAnimationFrame(this.raf); const ext = this.gl && this.gl.getExtension('WEBGL_lose_context'); if (ext) ext.loseContext(); this.box.innerHTML = ''; }
  eye() { const cp = Math.cos(this.pitch), c = this.center(); return [c[0] + this.dist * cp * Math.cos(this.yaw), c[1] + this.dist * cp * Math.sin(this.yaw), c[2] + this.dist * Math.sin(this.pitch)]; }
  center() { return [this.c[0] + this.pan[0], this.c[1] + this.pan[1], this.c[2] + this.pan[2]]; }
  down(e) { this.cv.setPointerCapture(e.pointerId); this.ptrs.set(e.pointerId, { x: e.clientX, y: e.clientY, b: e.button, shift: e.shiftKey }); }
  move(e) {
    const p = this.ptrs.get(e.pointerId); if (!p || !this.bp) return;
    const dx = e.clientX - p.x, dy = e.clientY - p.y; p.x = e.clientX; p.y = e.clientY;
    if (this.ptrs.size === 2) {
      const [a, b] = [...this.ptrs.values()], d = Math.hypot(a.x - b.x, a.y - b.y);
      if (this.pinch) this.zoom(this.pinch / Math.max(1, d));
      this.pinch = d; this.panBy(dx / 2, dy / 2); return;
    }
    if (p.b === 2 || p.shift) this.panBy(dx, dy);
    else { this.yaw -= dx * 0.008; this.pitch = Math.max(-1.55, Math.min(1.55, this.pitch + dy * 0.008)); this.draw(); }
  }
  panBy(dx, dy) {   // move the target in the screen plane, one screen pixel = one pixel of the part at the target
    const h = this.cv.clientHeight || 1, k = 2 * this.dist * Math.tan(0.4) / h;
    const sy = Math.sin(this.yaw), cy = Math.cos(this.yaw), sp = Math.sin(this.pitch), cpp = Math.cos(this.pitch);
    const right = [-sy, cy, 0], up = [-sp * cy, -sp * sy, cpp];
    for (let i = 0; i < 3; i++) this.pan[i] += (-dx * right[i] + dy * up[i]) * k;
    this.draw();
  }
  zoom(f) { this.dist = Math.max(this.r * 0.15, Math.min(this.r * 40, this.dist * f)); this.draw(); }
  draw() { cancelAnimationFrame(this.raf); this.raf = requestAnimationFrame(() => this.render()); }
  render() {
    const gl = this.gl; if (!gl || !this.bp) return;
    const dpr = Math.min(2, window.devicePixelRatio || 1), w = Math.max(1, Math.round(this.cv.clientWidth * dpr)), h = Math.max(1, Math.round(this.cv.clientHeight * dpr));
    if (this.cv.width !== w || this.cv.height !== h) { this.cv.width = w; this.cv.height = h; }
    gl.viewport(0, 0, w, h); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT); gl.enable(gl.DEPTH_TEST);
    const near = Math.max(this.dist - this.r * 3, this.dist / 100), far = this.dist + this.r * 3;
    const up = Math.abs(this.pitch) > 1.5 ? [Math.cos(this.yaw) * -Math.sign(this.pitch), Math.sin(this.yaw) * -Math.sign(this.pitch), 0] : [0, 0, 1];
    const mv = M4.look(this.eye(), this.center(), up), mvp = M4.mul(M4.persp(0.8, w / h, near, far), mv);
    const attr = (prog, name, b) => { const l = gl.getAttribLocation(prog, name); gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.enableVertexAttribArray(l); gl.vertexAttribPointer(l, 3, gl.FLOAT, false, 0, 0); return l; };
    if (this.mode !== 'wire') {
      gl.useProgram(this.prog);
      const lp = attr(this.prog, 'p', this.bp), ln = attr(this.prog, 'n', this.bn);
      gl.uniformMatrix4fv(gl.getUniformLocation(this.prog, 'mvp'), false, mvp);
      gl.uniformMatrix4fv(gl.getUniformLocation(this.prog, 'mv'), false, mv);
      gl.uniform3f(gl.getUniformLocation(this.prog, 'col'), 0.74, 0.77, 0.83);
      gl.enable(gl.POLYGON_OFFSET_FILL); gl.polygonOffset(1, 1);
      gl.drawArrays(gl.TRIANGLES, 0, this.nt);
      gl.disable(gl.POLYGON_OFFSET_FILL); gl.disableVertexAttribArray(lp); gl.disableVertexAttribArray(ln);
    }
    if (this.mode !== 'solid' && this.nl) {
      gl.useProgram(this.lprog);
      const lp = attr(this.lprog, 'p', this.bl);
      gl.uniformMatrix4fv(gl.getUniformLocation(this.lprog, 'mvp'), false, mvp);
      const c = this.mode === 'wire' ? [0.85, 0.88, 0.95, 1] : [0.08, 0.09, 0.12, 1];
      gl.uniform4f(gl.getUniformLocation(this.lprog, 'col'), c[0], c[1], c[2], c[3]);
      gl.drawArrays(gl.LINES, 0, this.nl);
      gl.disableVertexAttribArray(lp);
    }
  }
}
// One viewer per place (stage, gallery viewer); show(it) loads that item's preview into it.
function cadViewer(box) {
  let v = null, cur = null;
  return {
    async show(it) {
      cur = it.id;
      if (!v || !box.contains(v.cv)) { if (v) v.dispose(); v = new CadView(box); }
      if (!it.mesh) { v.dims.textContent = 'No 3D preview for this item. The files still download.'; return; }
      try { const m = await cadMesh(it); if (cur === it.id) v.load(m); }
      catch (e) { if (cur === it.id) v.dims.textContent = 'Could not load the 3D preview (' + e.message + ').'; }
    },
    stop() { cur = null; if (v) { v.dispose(); v = null; } }
  };
}

/* ---------------- facts and downloads for one model ---------------- */
const CAD_FILES = [['step', 'STEP', 'any CAD app'], ['stl', 'STL', '3D printing'], ['3mf', '3MF', '3D printing'], ['glb', 'GLB', 'Blender, 3D apps'], ['py', 'Script', 'the CadQuery source']];
const cadSize = it => Array.isArray(it.bbox) && it.bbox.length === 3 ? it.bbox.map(v => Math.round(v * 100) / 100).join(' × ') + ' mm' : '';
function cadFileName(it, kind) { return `${BRAND.slug}-cad-${String(it.id).replace(/[^\w-]/g, '').slice(-12)}.${kind === 'py' ? 'py' : kind}`; }
function cadDownloads(it, box) {
  for (const [k, label, note] of CAD_FILES) {
    const rel = it.files && it.files[k]; if (!rel || k === 'step') continue;   // STEP is the main Download button
    const a = el('a', 'btn'); a.href = fileUrl(rel); a.setAttribute('download', cadFileName(it, k)); a.title = 'For ' + note;
    a.innerHTML = IC.download; a.append(el('span', null, label)); box.append(a);
  }
}
function cadSpecs(it) {
  const p = it.params && Object.keys(it.params).length ? Object.entries(it.params).map(([k, v]) => `${k} ${v}`).join(', ') : '—';
  return [['Size', cadSize(it) || '—'], ['Dimensions', p], ['Faces', it.faces || '—'], ['Made by', `${it.model || 'CadQuery'} · your Chat model${it.tries > 1 ? ` · fixed in ${it.tries} tries` : ''}`],
    ['Build time', fmtMs(it.ms)], ['Created', fmtDate(it.created)], ['Files', CAD_FILES.filter(f => it.files && it.files[f[0]]).map(f => f[1]).join(', ')]];
}

/* ---------------- stage (Studio's canvas) ---------------- */
const cadStageView = cadViewer($('#cadStage')), cadLbView = cadViewer($('#lbCad'));
function showCadStage(it) {
  stopStageMedia();
  canvas.classList.add('has-frame', 'audio-mode'); canvas.classList.remove('is-empty');   // audio-mode: a stage of its own, not the picture frame
  $('#audioStage').classList.remove('on');
  $('#cadStage').classList.add('on');
  layoutStage();
  cadStageView.show(it);
  setChips([cadSize(it), it.faces ? it.faces + ' faces' : '', it.tries > 1 ? `fixed in ${it.tries} tries` : '', fmtMs(it.ms)]);
}
function cadStageOff() { if ($('#cadStage').classList.contains('on')) { $('#cadStage').classList.remove('on'); cadStageView.stop(); } }

/* ---------------- composer (the Model panel) ---------------- */
const CAD_TRIES = [['1', '1'], ['2', '2'], ['3', '3'], ['5', '5']];
const CAD_LIMITS = [['30', '30 s'], ['60', '1 min'], ['120', '2 min'], ['300', '5 min']];
const cadTask = () => [...S.tasks.values()].find(t => t.kind === 'cad') || null;
const cadFrom = () => (cfg.cad.from && S.gallery.find(g => g.id === cfg.cad.from && kindOf(g) === 'cad')) || null;
let cadParams = {};   // edited dimension values for the item in cfg.cad.from
function cadBuild() {
  segButtons('#cadTries', CAD_TRIES, () => cfg.cad.tries, k => { cfg.cad.tries = +k; });
  segButtons('#cadLimits', CAD_LIMITS, () => cfg.cad.limit, k => { cfg.cad.limit = +k; });
  const chk = $('#cadCheck'); chk.checked = cfg.cad.check !== false;
  chk.onchange = () => {
    if (!chk.checked && !confirm('Run scripts from your Chat model without checking them first?\n\nThey still only get CadQuery and math, but a script could then try things the check would refuse, like reading files. Turn it back on any time.')) { chk.checked = true; return; }
    cfg.cad.check = chk.checked; save();
  };
  $('#cadFromClear').onclick = () => cadUse(null);
  $('#cadWriter').onchange = e => { cfg.cad.writer = e.target.value; save(); cadWriterNote(); };
  $('#cadAddModel').onclick = () => $('#railManage').click();   // Manage > Models & files: add a model by link or upload
  $('.panel[data-panel="cad"] details.adv').addEventListener('toggle', e => { if (e.target.open) cadLoadModels(); });
}
function cadSync() {   // called by syncComposer
  const it = cadFrom();
  if (!it && cfg.cad.from) { cfg.cad.from = null; save(); }
  $('#cadFromField').hidden = !it; $('#cadParamsField').hidden = !it || !it.params || !Object.keys(it.params).length;
  $('#cadPromptLabel').textContent = it ? 'What should change' : 'Describe the part';
  T.cad.placeholder = it ? 'e.g. add a 2 mm fillet to the outside edges. Leave empty to rebuild with the dimensions below.' : 'An L-bracket, 3 mm thick, 50 × 40 mm legs, two M5 holes 30 mm apart in each leg';
  if (it) {
    $('#cadFromName').textContent = itemTitle(it); $('#cadFromSize').textContent = cadSize(it);
    const box = $('#cadParams');
    if (box.dataset.for !== it.id) {
      box.dataset.for = it.id; box.innerHTML = ''; cadParams = {};
      for (const [k, v] of Object.entries(it.params || {})) {
        const row = el('label', 'cad-param'); row.append(el('span', null, k.replace(/_/g, ' ')));
        let inp;
        if (typeof v === 'boolean') { inp = el('input'); inp.type = 'checkbox'; inp.checked = v; inp.onchange = () => { cadParams[k] = inp.checked; syncGo(); }; }
        else { inp = el('input'); inp.type = typeof v === 'number' ? 'number' : 'text'; if (typeof v === 'number') { inp.step = 'any'; inp.inputMode = 'decimal'; } inp.value = String(v); inp.oninput = () => { if (String(v) === inp.value) delete cadParams[k]; else cadParams[k] = typeof v === 'number' ? +inp.value : inp.value; syncGo(); }; }
        inp.setAttribute('aria-label', k); row.append(inp); box.append(row);
      }
    }
  }
  if (cfg.mode === 'cad' && !cadModelsAsked) { cadModelsAsked = true; cadLoadModels(); }
  setNote('#cadNote', ((S.st && S.st.installed) || {}).cad === false ? 'The 3D Models engine is not installed on your desktop yet (run tools\\setup-cad.ps1 in the Northstar folder).' : '');
}
/* ----- the model that writes the parts: your Chat model, or any model you added (Manage > Models & files) ----- */
// Nothing is bundled: the list is the GGUF files in your models folder. A picked model loads as the Chat model when
// you press Make 3D model (the same switch as Chat's model picker), and stays the Chat model until you switch back.
let cadModels = null, cadModelsAsked = false;   // the last /gw/code/models answer
async function cadLoadModels() {
  const sel = $('#cadWriter');
  try { cadModels = await req('/gw/code/models'); } catch { cadModels = null; }
  const items = ((cadModels && cadModels.models) || []).filter(m => m.complete);
  const cur = items.find(m => m.file === (cadModels && cadModels.chat));
  sel.innerHTML = '';
  sel.append(new Option(`Your Chat model${cur ? ' (now ' + cur.name + ')' : ''}`, ''));
  for (const m of items) sel.append(new Option(m.name, m.file));
  if (cfg.cad.writer && !items.some(m => m.file === cfg.cad.writer)) {
    if (cadModels) { cfg.cad.writer = ''; save(); }   // deleted or renamed: back to the Chat model
    else sel.append(new Option('Your saved pick', cfg.cad.writer));   // the list could not be read: keep the pick
  }
  sel.value = cfg.cad.writer || '';
  cadWriterNote();
}
function cadWriterNote() {
  const w = cfg.cad.writer, m = w && cadModels && (cadModels.models || []).find(x => x.file === w);
  $('#cadWriterNote').textContent = w ? `${m ? m.name : 'This model'} loads as your Chat model when you press Make 3D model, and stays your Chat model until you switch back.`
    : 'Uses whichever Chat model is loaded. To use an AI model made for CAD, add it with Add an AI model, then pick it here.';
}
// Before a prompt runs: load the picked model if it isn't the one running. true = go on (ensure() waits for the load).
async function cadWriterReady() {
  const w = cfg.cad.writer; if (!w) return true;
  let d; try { d = await req('/gw/code/models'); } catch (e) { toast('Could not read your models: ' + e.message, 'error', 6000); return false; }
  const m = (d.models || []).find(x => x.file === w && x.complete);
  if (!m) { cfg.cad.writer = ''; save(); cadLoadModels(); toast('The AI model picked in 3D Models settings is gone, so it is back to your Chat model. Press Make 3D model again.', 'error', 7000); return false; }
  await refreshStatus();
  const st = S.st || {}, running = st.engine === 'llm' || st.engine === 'code';
  if (d.chat === w && (!running || st.chat_model === m.name)) return true;   // set already: ensure() loads it if needed
  if (st.answering) { toast('A Chat answer is still being written. Let it finish, then press Make 3D model.', 'error', 6000); return false; }
  try {
    if (d.chat !== w) await post('/gw/models/use', { role: 'chat', path: w });
    await api.use('llm', '', false);
  } catch (e) { toast(`Could not load ${m.name}: ${e.message}`, 'error', 7000); return false; }
  toast(`Loading ${m.name} to write the part…`, 'info', 3000);
  await refreshStatus();
  return true;
}
function cadGo(over) {   // go() for a prompt when a model is picked in Settings
  cadWriterReady().then(ok => {
    if (!ok) return;
    const need = needFor('cad'), snap = snapshot('cad', over);
    ensure(need, needLabel(need), () => runCad(snap));
    if (S.pending) S.pending.mode = 'cad';
    renderEngine();
  });
}

// Start from a model (Change / Remix / a finished job), or null for a new part.
function cadUse(it, focus = true) {
  cfg.cad.from = it ? it.id : null; save();
  $('#cadParams').dataset.for = ''; cadParams = {};
  if (cfg.mode !== 'cad') setMode('cad', false); else syncComposer();
  if (focus) T.cad.focus({ preventScroll: true });
}
const cadRebuild = () => !!cadFrom() && !T.cad.value.trim();
function cadGoLabel() {   // [label, sub, disabled] for syncGo, or null to use the usual
  if (cadTask()) return ['Modeling…', '', true];
  const it = cadFrom();
  if (!it) return null;
  if (!T.cad.value.trim()) return Object.keys(cadParams).length ? ['Rebuild', 'no AI needed', false] : ['Change a dimension or describe a change', '', true];
  return ['Change 3D model', '', false];
}
async function runCad(s) {
  const it = cadFrom();
  const body = { prompt: (s.prompt || '').trim(), tries: s.tries, limit: s.limit, check: s.check !== false };
  if (it) { body.from = it.id; if (Object.keys(cadParams).length) body.params = Object.assign({}, cadParams); }
  try {
    const r = await api.cad(body);
    addTask(r.task, 'cad', 'Modeling', body.prompt || (it ? 'Rebuild: ' + itemTitle(it) : '3D model'));
  } catch (e) {
    if (e.status === 409 && e.message === 'needs-llm') { toast('The Chat model stopped before the job started. Press Make 3D model again.', 'error', 6000); pollStatusSoon(); return; }
    toast('Could not start: ' + e.message, 'error', 6000); pollStatusSoon();
  }
}
// A finished model: the next prompt changes it (clear "Starting from" for a new part).
function cadAfterDone(it) {
  T.cad.value = ''; cfg.cad.prompt = ''; save(); autosize(T.cad);
  if (it) cadUse(it, false);
}
