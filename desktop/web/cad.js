// Northstar page: Studio > 3D Models (CAD): the composer panel, the 3D viewer, the stage and viewer views of a model.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
// Gateway: gw\cad.ps1 (POST /gw/cad). A model item (kind 'cad') has file (STEP), files {step, stl, 3mf, glb, py},
// mesh (the preview, from tools\cad_worker.py: {pos, idx, edges, min, max} in mm), thumb (a line drawing), params, bbox.
'use strict';

/* ---------------- 3D viewer: plain WebGL, no library (the page loads nothing from outside) ---------------- */
// Drag to turn, right-drag / Shift-drag / two fingers to move, wheel / pinch to zoom, double-tap to reset.
// Tools: drawing style, Section (a cutting plane along X, Y or Z), Measure (tap two points), standard views, Flat.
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
  ortho(h, a, n, f) { const w = h * a, d = 1 / (n - f); return [1 / w, 0, 0, 0, 0, 1 / h, 0, 0, 0, 0, 2 * d, 0, 0, 0, (f + n) * d, 1]; },
  look(e, c, up) {
    const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]], norm = v => { const l = Math.hypot(...v) || 1; return v.map(x => x / l); };
    const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]], dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    const z = norm(sub(e, c)), x = norm(cross(up, z)), y = cross(z, x);
    return [x[0], y[0], z[0], 0, x[1], y[1], z[1], 0, x[2], y[2], z[2], 0, -dot(x, e), -dot(y, e), -dot(z, e), 1];
  },
  mul(a, b) { const o = new Array(16); for (let i = 0; i < 4; i++) for (let j = 0; j < 4; j++) { let s = 0; for (let k = 0; k < 4; k++) s += a[k * 4 + j] * b[i * 4 + k]; o[i * 4 + j] = s; } return o; },
  inv(m) {   // general 4x4 inverse (column-major), for turning a tap into a ray
    const o = new Array(16), [a, b, c, d, e, f, g, h, i, j, k, l, mm, n, p, q] = m;
    o[0] = f * k * q - f * l * p - j * g * q + j * h * p + n * g * l - n * h * k; o[4] = -e * k * q + e * l * p + i * g * q - i * h * p - mm * g * l + mm * h * k;
    o[8] = e * j * q - e * l * n - i * f * q + i * h * n + mm * f * l - mm * h * j; o[12] = -e * j * p + e * k * n + i * f * p - i * g * n - mm * f * k + mm * g * j;
    o[1] = -b * k * q + b * l * p + j * c * q - j * d * p - n * c * l + n * d * k; o[5] = a * k * q - a * l * p - i * c * q + i * d * p + mm * c * l - mm * d * k;
    o[9] = -a * j * q + a * l * n + i * b * q - i * d * n - mm * b * l + mm * d * j; o[13] = a * j * p - a * k * n - i * b * p + i * c * n + mm * b * k - mm * c * j;
    o[2] = b * g * q - b * h * p - f * c * q + f * d * p + n * c * h - n * d * g; o[6] = -a * g * q + a * h * p + e * c * q - e * d * p - mm * c * h + mm * d * g;
    o[10] = a * f * q - a * h * n - e * b * q + e * d * n + mm * b * h - mm * d * f; o[14] = -a * f * p + a * g * n + e * b * p - e * c * n - mm * b * g + mm * c * f;
    o[3] = -b * g * l + b * h * k + f * c * l - f * d * k - j * c * h + j * d * g; o[7] = a * g * l - a * h * k - e * c * l + e * d * k + i * c * h - i * d * g;
    o[11] = -a * f * l + a * h * j + e * b * l - e * d * j - i * b * h + i * d * f; o[15] = a * f * k - a * g * j - e * b * k + e * c * j + i * b * g - i * c * f;
    const det = a * o[0] + b * o[4] + c * o[8] + d * o[12]; if (!det) return null;
    return o.map(x => x / det);
  },
  apply(m, v) { const w = m[3] * v[0] + m[7] * v[1] + m[11] * v[2] + m[15]; return [0, 1, 2].map(i => (m[i] * v[0] + m[4 + i] * v[1] + m[8 + i] * v[2] + m[12 + i]) / w); }
};
// wp: the point in the part's own mm coordinates, so the section plane and the cut faces are in mm too.
const CAD_VS = `attribute vec3 p; attribute vec3 n; uniform mat4 mvp; uniform mat4 mv; varying vec3 vn; varying vec3 wp;
void main() { vn = (mv * vec4(n, 0.0)).xyz; wp = p; gl_Position = mvp * vec4(p, 1.0); }`;
const CAD_FS = `precision mediump float; varying vec3 vn; varying vec3 wp; uniform vec3 col; uniform vec4 clip; uniform float clipOn;
void main() { if (clipOn > 0.5 && dot(wp, clip.xyz) > clip.w) discard;
  if (!gl_FrontFacing && clipOn > 0.5) { gl_FragColor = vec4(0.86, 0.47, 0.36, 1.0); return; }   // inside of the part, seen through the cut
  vec3 nn = normalize(vn); if (!gl_FrontFacing) nn = -nn;
  float d = max(dot(nn, normalize(vec3(0.4, 0.6, 1.0))), 0.0) * 0.75 + max(dot(nn, normalize(vec3(-0.6, -0.2, 0.4))), 0.0) * 0.25;
  gl_FragColor = vec4(col * (0.32 + 0.78 * d), 1.0); }`;
const CAD_LVS = `attribute vec3 p; uniform mat4 mvp; varying vec3 wp; void main() { wp = p; gl_Position = mvp * vec4(p, 1.0); }`;
const CAD_LFS = `precision mediump float; varying vec3 wp; uniform vec4 col; uniform vec4 clip; uniform float clipOn;
void main() { if (clipOn > 0.5 && dot(wp, clip.xyz) > clip.w) discard; gl_FragColor = col; }`;
const CAD_VIEWS = { iso: [-0.7, 0.5], front: [-Math.PI / 2, 0], top: [-Math.PI / 2, Math.PI / 2], right: [0, 0] };

class CadView {
  constructor(box) {
    this.box = box; this.mode = store.get('cad.view', 'edges');   // edges | solid | wire
    this.flat = !!store.get('cad.flat', false);   // orthographic (no perspective), like a drawing
    this.cut = null;   // section: { axis: 0|1|2, at: 0..1 } or null
    this.measuring = false; this.marks = [];   // measure: up to two picked points, in mm
    this.cv = el('canvas', 'cad-cv'); this.cv.setAttribute('aria-label', '3D view: drag to turn, pinch or scroll to zoom');
    this.gl = this.cv.getContext('webgl', { antialias: true, alpha: true, premultipliedAlpha: true });
    this.tools = el('div', 'cad-tools'); this.views = el('div', 'cad-views'); this.cutBar = el('div', 'cad-cutbar'); this.cutBar.hidden = true;
    this.dims = el('div', 'cad-dims'); this.readout = el('div', 'cad-readout'); this.readout.hidden = true;
    box.innerHTML = ''; box.classList.add('cad-view'); box.append(this.cv, this.dims, this.readout, this.tools, this.views, this.cutBar);
    box._cadView = this;   // tests reach the view through its box
    const b = (where, label, title, fn) => { const x = el('button', 'cad-tool', label); x.type = 'button'; x.title = title; x.onclick = fn; where.append(x); return x; };
    this.modeBtn = b(this.tools, '', 'Change how the part is drawn', () => { this.mode = { edges: 'solid', solid: 'wire', wire: 'edges' }[this.mode]; store.set('cad.view', this.mode); this.sync(); this.draw(); });
    this.cutBtn = b(this.tools, 'Section', 'Cut the part with a plane to see inside', () => { this.cut = this.cut ? null : { axis: 0, at: 0.5 }; this.sync(); this.draw(); });
    this.measBtn = b(this.tools, 'Measure', 'Tap two points on the part to measure between them', () => { this.measuring = !this.measuring; this.marks = []; this.sync(); this.draw(); });
    for (const [k, label] of [['iso', 'Iso'], ['front', 'Front'], ['top', 'Top'], ['right', 'Right']]) b(this.views, label, label + ' view', () => this.view(k));
    this.flatBtn = b(this.views, 'Flat', 'Orthographic view: no perspective, sizes stay true across the part', () => { this.flat = !this.flat; store.set('cad.flat', this.flat); this.sync(); this.draw(); });
    this.axisBox = el('div', 'cad-axes');
    for (const [i, a] of ['X', 'Y', 'Z'].entries()) b(this.axisBox, a, `Cut across ${a}`, () => { this.cut.axis = i; this.sync(); this.draw(); });
    this.cutRange = el('input'); this.cutRange.type = 'range'; this.cutRange.min = '0'; this.cutRange.max = '1000'; this.cutRange.setAttribute('aria-label', 'Where the section cuts');
    this.cutRange.oninput = () => { this.cut.at = +this.cutRange.value / 1000; this.sync(); this.draw(); };
    this.cutOut = el('span', 'cad-cutat');
    this.cutBar.append(this.axisBox, this.cutRange, this.cutOut);
    this.sync();
    if (!this.gl) { this.box.classList.add('no-gl'); this.dims.textContent = 'This browser cannot show 3D here. Download the files to open them.'; return; }
    this.prog = this.program(CAD_VS, CAD_FS); this.lprog = this.program(CAD_LVS, CAD_LFS);
    this.ptrs = new Map();
    this.cv.addEventListener('pointerdown', e => this.down(e));
    this.cv.addEventListener('pointermove', e => this.move(e));
    this.cv.addEventListener('pointerup', e => { const p = this.ptrs.get(e.pointerId); if (p && this.measuring && this.ptrs.size === 1 && p.travel < 6) this.pick(e); this.ptrs.delete(e.pointerId); this.pinch = null; });
    for (const t of ['pointercancel', 'pointerleave']) this.cv.addEventListener(t, e => { this.ptrs.delete(e.pointerId); this.pinch = null; });
    this.cv.addEventListener('wheel', e => { e.preventDefault(); this.zoom(Math.exp(e.deltaY * 0.0015)); }, { passive: false });
    this.cv.addEventListener('dblclick', () => { if (!this.measuring) { this.home(); this.draw(); } });
    this.cv.addEventListener('contextmenu', e => e.preventDefault());
    this.ro = new ResizeObserver(() => this.draw()); this.ro.observe(this.cv);
  }
  sync() {
    this.modeBtn.textContent = { edges: 'Solid + edges', solid: 'Solid', wire: 'Wireframe' }[this.mode];
    this.cutBtn.setAttribute('aria-pressed', !!this.cut); this.measBtn.setAttribute('aria-pressed', this.measuring); this.flatBtn.setAttribute('aria-pressed', this.flat);
    this.cutBar.hidden = !this.cut; this.box.classList.toggle('measuring', this.measuring);
    if (this.cut) {
      [...this.axisBox.children].forEach((x, i) => x.setAttribute('aria-pressed', i === this.cut.axis));
      this.cutRange.value = String(Math.round(this.cut.at * 1000));
      if (this.lo) this.cutOut.textContent = `${'XYZ'[this.cut.axis]} ${this.fmt(this.cutPos())} ${cadUnit()}`;
    }
    this.readout.hidden = !this.measuring;
    if (this.measuring) {
      const [a, c] = this.marks;
      this.readout.textContent = !a ? 'Tap a point on the part' : !c ? 'Tap a second point' :
        `${this.fmt(Math.hypot(c[0] - a[0], c[1] - a[1], c[2] - a[2]))} ${cadUnit()}  ·  X ${this.fmt(Math.abs(c[0] - a[0]))}  Y ${this.fmt(Math.abs(c[1] - a[1]))}  Z ${this.fmt(Math.abs(c[2] - a[2]))}`;
    }
  }
  fmt(v) { return String(inUnit(v)); }   // the model is in mm; shown in the unit picked beside Longest side
  cutPos() { const i = this.cut.axis; return this.lo[i] + (this.hi[i] - this.lo[i]) * this.cut.at; }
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
    this.tris = tp;   // kept for Measure
    this.bp = buf(tp); this.bn = buf(tn); this.bl = buf(new Float32Array(lines)); this.bm = gl.createBuffer();
    this.nt = I.length; this.nl = lines.length / 3;
    this.lo = (m.min || [0, 0, 0]).slice(); this.hi = (m.max || [1, 1, 1]).slice();
    this.c = [0, 1, 2].map(i => (this.lo[i] + this.hi[i]) / 2);
    this.r = Math.max(1e-3, Math.hypot(this.hi[0] - this.lo[0], this.hi[1] - this.lo[1], this.hi[2] - this.lo[2]) / 2);
    this.dims.textContent = `${this.fmt(this.hi[0] - this.lo[0])} × ${this.fmt(this.hi[1] - this.lo[1])} × ${this.fmt(this.hi[2] - this.lo[2])} ${cadUnit()}`;
    this.marks = []; this.home(); this.sync(); this.draw();
  }
  home() { this.view('iso', true); }
  view(k, quiet) { [this.yaw, this.pitch] = CAD_VIEWS[k]; this.dist = (this.r || 1) / Math.sin(0.4) * 1.08; this.pan = [0, 0, 0]; if (!quiet) this.draw(); }
  free() { const gl = this.gl; if (gl) for (const b of [this.bp, this.bn, this.bl, this.bm]) if (b) gl.deleteBuffer(b); this.bp = this.bn = this.bl = this.bm = null; }
  dispose() { this.free(); if (this.ro) this.ro.disconnect(); cancelAnimationFrame(this.raf); const ext = this.gl && this.gl.getExtension('WEBGL_lose_context'); if (ext) ext.loseContext(); this.box.innerHTML = ''; }
  eye() { const cp = Math.cos(this.pitch), c = this.center(); return [c[0] + this.dist * cp * Math.cos(this.yaw), c[1] + this.dist * cp * Math.sin(this.yaw), c[2] + this.dist * Math.sin(this.pitch)]; }
  center() { return [this.c[0] + this.pan[0], this.c[1] + this.pan[1], this.c[2] + this.pan[2]]; }
  down(e) { this.cv.setPointerCapture(e.pointerId); this.ptrs.set(e.pointerId, { x: e.clientX, y: e.clientY, b: e.button, shift: e.shiftKey, travel: 0 }); }
  move(e) {
    const p = this.ptrs.get(e.pointerId); if (!p || !this.bp) return;
    const dx = e.clientX - p.x, dy = e.clientY - p.y; p.x = e.clientX; p.y = e.clientY; p.travel += Math.abs(dx) + Math.abs(dy);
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
  clipPlane() { if (!this.cut) return null; const n = [0, 0, 0]; n[this.cut.axis] = 1; return [n[0], n[1], n[2], this.cutPos()]; }
  // The view for the canvas's current size: [mv, mvp].
  matrices() {
    const w = Math.max(1, this.cv.width), h = Math.max(1, this.cv.height);
    const near = Math.max(this.dist - this.r * 3, this.dist / 100), far = this.dist + this.r * 3;
    const up = Math.abs(this.pitch) > 1.5 ? [Math.cos(this.yaw) * -Math.sign(this.pitch), Math.sin(this.yaw) * -Math.sign(this.pitch), 0] : [0, 0, 1];
    const mv = M4.look(this.eye(), this.center(), up);
    const pr = this.flat ? M4.ortho(this.dist * Math.tan(0.4), w / h, near, far) : M4.persp(0.8, w / h, near, far);
    return [mv, M4.mul(pr, mv)];
  }
  // Measure: the nearest triangle under the tap (skipping what the section cut away), Möller–Trumbore.
  pick(e) {
    if (!this.tris) return;
    const r = this.cv.getBoundingClientRect(), x = ((e.clientX - r.left) / r.width) * 2 - 1, y = 1 - ((e.clientY - r.top) / r.height) * 2;
    const inv = M4.inv(this.matrices()[1]); if (!inv) return;
    const o = M4.apply(inv, [x, y, -1]), f = M4.apply(inv, [x, y, 1]), d = [f[0] - o[0], f[1] - o[1], f[2] - o[2]];
    const T = this.tris, cp = this.clipPlane(); let best = Infinity;
    for (let i = 0; i < T.length; i += 9) {
      const e1 = [T[i + 3] - T[i], T[i + 4] - T[i + 1], T[i + 5] - T[i + 2]], e2 = [T[i + 6] - T[i], T[i + 7] - T[i + 1], T[i + 8] - T[i + 2]];
      const p = [d[1] * e2[2] - d[2] * e2[1], d[2] * e2[0] - d[0] * e2[2], d[0] * e2[1] - d[1] * e2[0]];
      const det = e1[0] * p[0] + e1[1] * p[1] + e1[2] * p[2]; if (Math.abs(det) < 1e-12) continue;
      const s = [o[0] - T[i], o[1] - T[i + 1], o[2] - T[i + 2]], u = (s[0] * p[0] + s[1] * p[1] + s[2] * p[2]) / det; if (u < 0 || u > 1) continue;
      const q = [s[1] * e1[2] - s[2] * e1[1], s[2] * e1[0] - s[0] * e1[2], s[0] * e1[1] - s[1] * e1[0]], v = (d[0] * q[0] + d[1] * q[1] + d[2] * q[2]) / det; if (v < 0 || u + v > 1) continue;
      const t = (e2[0] * q[0] + e2[1] * q[1] + e2[2] * q[2]) / det; if (t < 0 || t >= best) continue;
      if (cp) { const hp = [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t]; if (hp[0] * cp[0] + hp[1] * cp[1] + hp[2] * cp[2] > cp[3]) continue; }
      best = t;
    }
    if (best === Infinity) return;
    const hit = [o[0] + d[0] * best, o[1] + d[1] * best, o[2] + d[2] * best];
    this.marks = this.marks.length >= 2 ? [hit] : [...this.marks, hit];
    this.sync(); this.draw();
  }
  draw() { cancelAnimationFrame(this.raf); this.raf = requestAnimationFrame(() => this.render()); }
  render() {
    const gl = this.gl; if (!gl || !this.bp) return;
    const dpr = Math.min(2, window.devicePixelRatio || 1), w = Math.max(1, Math.round(this.cv.clientWidth * dpr)), h = Math.max(1, Math.round(this.cv.clientHeight * dpr));
    if (this.cv.width !== w || this.cv.height !== h) { this.cv.width = w; this.cv.height = h; }
    gl.viewport(0, 0, w, h); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT); gl.enable(gl.DEPTH_TEST);
    const [mv, mvp] = this.matrices(), cp = this.clipPlane();
    const attr = (prog, name, b) => { const l = gl.getAttribLocation(prog, name); gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.enableVertexAttribArray(l); gl.vertexAttribPointer(l, 3, gl.FLOAT, false, 0, 0); return l; };
    const clipU = prog => { gl.uniform4f(gl.getUniformLocation(prog, 'clip'), ...(cp || [0, 0, 0, 0])); gl.uniform1f(gl.getUniformLocation(prog, 'clipOn'), cp ? 1 : 0); };
    if (this.mode !== 'wire') {
      gl.useProgram(this.prog);
      const lp = attr(this.prog, 'p', this.bp), ln = attr(this.prog, 'n', this.bn);
      gl.uniformMatrix4fv(gl.getUniformLocation(this.prog, 'mvp'), false, mvp);
      gl.uniformMatrix4fv(gl.getUniformLocation(this.prog, 'mv'), false, mv);
      gl.uniform3f(gl.getUniformLocation(this.prog, 'col'), 0.74, 0.77, 0.83); clipU(this.prog);
      gl.enable(gl.POLYGON_OFFSET_FILL); gl.polygonOffset(1, 1);
      gl.drawArrays(gl.TRIANGLES, 0, this.nt);
      gl.disable(gl.POLYGON_OFFSET_FILL); gl.disableVertexAttribArray(lp); gl.disableVertexAttribArray(ln);
    }
    gl.useProgram(this.lprog);
    gl.uniformMatrix4fv(gl.getUniformLocation(this.lprog, 'mvp'), false, mvp);
    const col = (r, g, b, a) => gl.uniform4f(gl.getUniformLocation(this.lprog, 'col'), r, g, b, a);
    if (this.mode !== 'solid' && this.nl) {
      const lp = attr(this.lprog, 'p', this.bl); clipU(this.lprog);
      if (this.mode === 'wire') col(0.85, 0.88, 0.95, 1); else col(0.08, 0.09, 0.12, 1);
      gl.drawArrays(gl.LINES, 0, this.nl);
      gl.disableVertexAttribArray(lp);
    }
    if (this.measuring && this.marks.length) {   // crosses at the picked points and the line between them, always on top
      const s = this.r * 0.03, v = [];
      for (const m of this.marks) for (let i = 0; i < 3; i++) { const a = m.slice(), b = m.slice(); a[i] -= s; b[i] += s; v.push(...a, ...b); }
      if (this.marks.length === 2) v.push(...this.marks[0], ...this.marks[1]);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.bm); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(v), gl.DYNAMIC_DRAW);
      const lp = attr(this.lprog, 'p', this.bm);
      gl.uniform1f(gl.getUniformLocation(this.lprog, 'clipOn'), 0);
      gl.disable(gl.DEPTH_TEST); col(1.0, 0.55, 0.3, 1); gl.drawArrays(gl.LINES, 0, v.length / 3); gl.enable(gl.DEPTH_TEST);
      gl.disableVertexAttribArray(lp);
    }
  }
}
// One viewer per place (stage, gallery viewer); show(it) loads that item's preview into it. A file opened from this
// device (cad-open.js) carries its mesh in it.meshData instead of a gallery file.
function cadViewer(box) {
  let v = null, cur = null;
  return {
    async show(it) {
      cur = it.id;
      if (!v || !box.contains(v.cv)) { if (v) v.dispose(); v = new CadView(box); }
      if (it.meshData) { v.load(it.meshData); return; }
      if (!it.mesh) { v.dims.textContent = 'No 3D preview for this item. The files still download.'; return; }
      try { const m = await cadMesh(it); if (cur === it.id) v.load(m); }
      catch (e) { if (cur === it.id) v.dims.textContent = 'Could not load the 3D preview (' + e.message + ').'; }
    },
    stop() { cur = null; if (v) { v.dispose(); v = null; } }
  };
}

/* ---------------- facts and downloads for one model ---------------- */
const CAD_FILES = [['step', 'STEP', 'any CAD app'], ['stl', 'STL', '3D printing'], ['3mf', '3MF', '3D printing'], ['glb', 'GLB', 'Blender, 3D apps'], ['obj', 'OBJ', 'Blender, 3D apps'], ['ply', 'PLY', '3D apps'], ['py', 'Script', 'the CadQuery source']];
// Sizes are kept in mm (the files, the gateway and the mesh runner all use mm); the page shows them in the unit picked
// beside Longest side. A part's Dimensions stay in mm: they are the script's own numbers.
const CAD_UNITS = [['mm', 'mm'], ['cm', 'cm'], ['in', 'in']];
const UNIT_MM = { mm: 1, cm: 10, in: 25.4 };
const cadUnit = () => UNIT_MM[cfg.cad.unit] ? cfg.cad.unit : 'mm';
const inUnit = mm => Math.round(mm / UNIT_MM[cadUnit()] * 100) / 100;
const cadSize = it => Array.isArray(it.bbox) && it.bbox.length === 3 ? it.bbox.map(inUnit).join(' × ') + ' ' + cadUnit() : '';
function cadSizeShow() {   // the Longest side box, in the picked unit
  const sz = $('#cadSize'), u = cadUnit(), f = UNIT_MM[u];
  sz.step = u === 'mm' ? '1' : '0.1'; sz.min = String(Math.round(5 / f * 100) / 100); sz.max = String(Math.round(2000 / f * 10) / 10);
  sz.value = inUnit(cfg.cad.size || 100); sz.setAttribute('aria-label', 'Longest side in ' + u);
}
function cadFileName(it, kind) { return `${BRAND.slug}-cad-${String(it.id).replace(/[^\w-]/g, '').slice(-12)}.${kind === 'py' ? 'py' : kind}`; }
function cadDownloads(it, box) {
  for (const [k, label, note] of CAD_FILES) {
    const rel = it.files && it.files[k]; if (!rel || rel === it.file) continue;   // the main file (STEP, or a mesh model's own file) is the Download button
    const a = el('a', 'btn'); a.href = fileUrl(rel); a.setAttribute('download', cadFileName(it, k)); a.title = 'For ' + note;
    a.innerHTML = IC.download; a.append(el('span', null, label)); box.append(a);
  }
}
function cadSpecs(it) {
  if (it.mode === 'mesh') return [['Size', cadSize(it) || '—'], ['Scale', it.size ? `Longest side set to ${inUnit(it.size)} ${cadUnit()}` : '—'], ['Triangles', it.triangles ? it.triangles.toLocaleString() : '—'],
    ['Made by', `${it.model || 'Your mesh model'}${it.from_image ? ' · from a picture' : ''}`], ['Time', fmtMs(it.ms)], ['Created', fmtDate(it.created)],
    ['Files', CAD_FILES.filter(f => it.files && it.files[f[0]]).map(f => f[1]).join(', ')]];
  const p = it.params && Object.keys(it.params).length ? Object.entries(it.params).map(([k, v]) => `${k} ${v}`).join(', ') : '—';
  return [['Size', cadSize(it) || '—'], ['Dimensions', p], ['Faces', it.faces || '—'], ['Made by', it.mode === 'import' ? 'Opened from a STEP file' : `${it.model || 'CadQuery'} · your Chat model${it.tries > 1 ? ` · fixed in ${it.tries} tries` : ''}`],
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
  for (const id of ['#dlBtn', '#remixBtn', '#expandBtn', '#rerollBtn']) $(id).style.display = it.local || id === '#rerollBtn' ? 'none' : '';   // a file opened from this device is not in the gallery
  setChips(it.mode === 'mesh' ? [cadSize(it), it.triangles ? it.triangles.toLocaleString() + ' triangles' : '', it.model || '', fmtMs(it.ms)]
    : [cadSize(it), it.faces ? it.faces + ' faces' : '', it.tries > 1 ? `fixed in ${it.tries} tries` : '', fmtMs(it.ms)]);
}
function cadStageOff() {
  if (!$('#cadStage').classList.contains('on')) return;
  $('#cadStage').classList.remove('on'); cadStageView.stop();
  for (const id of ['#dlBtn', '#remixBtn', '#expandBtn']) $(id).style.display = '';
}

/* ---------------- composer (the Model panel) ---------------- */
const CAD_TRIES = [['1', '1'], ['2', '2'], ['3', '3'], ['5', '5']];
const CAD_LIMITS = [['30', '30 s'], ['60', '1 min'], ['120', '2 min'], ['300', '5 min']];
const CAD_WRITE = [['120', '2 min'], ['300', '5 min'], ['600', '10 min'], ['1200', '20 min']];
const cadTask = () => [...S.tasks.values()].find(t => t.kind === 'cad') || null;
const cadFrom = () => (cfg.cad.from && S.gallery.find(g => g.id === cfg.cad.from && kindOf(g) === 'cad')) || null;
let cadParams = {};   // edited dimension values for the item in cfg.cad.from
function cadBuild() {
  segButtons('#cadTries', CAD_TRIES, () => cfg.cad.tries, k => { cfg.cad.tries = +k; });
  segButtons('#cadLimits', CAD_LIMITS, () => cfg.cad.limit, k => { cfg.cad.limit = +k; });
  segButtons('#cadWrite', CAD_WRITE, () => cfg.cad.write, k => { cfg.cad.write = +k; });
  const think = $('#cadThink'); think.checked = !!cfg.cad.think;
  think.onchange = () => { cfg.cad.think = think.checked; save(); };
  const chk = $('#cadCheck'); chk.checked = cfg.cad.check !== false;
  chk.onchange = () => {
    if (!chk.checked && !confirm('Run scripts from your Chat model without checking them first?\n\nThey still only get CadQuery and math, but a script could then try things the check would refuse, like reading files. Turn it back on any time.')) { chk.checked = true; return; }
    cfg.cad.check = chk.checked; save();
  };
  $('#cadFromClear').onclick = () => cadUse(null);
  $('#cadOpenBtn').onclick = () => cadOpenPick();
  $('#cadFileInput').onchange = e => { const f = e.target.files && e.target.files[0]; e.target.value = ''; if (f) cadOpenFile(f); };
  $('#cadWriter').onchange = e => { cfg.cad.writer = e.target.value; save(); cadWriterNote(); };
  $('#cadAddModel').onclick = () => $('#railManage').click();   // Manage > Models & files: add a model by link or upload
  segButtons('#cadKind', CAD_KINDS, () => cfg.cad.kind, k => { cfg.cad.kind = k; if (k === 'mesh') cadLoadMesh(); });
  segButtons('#cadMeshLimits', CAD_MESH_LIMITS, () => cfg.cad.meshStop, k => { cfg.cad.meshStop = +k; });
  segButtons('#cadUnits', CAD_UNITS, cadUnit, k => { cfg.cad.unit = k; cadSizeShow(); const it = S.shown; if (it && kindOf(it) === 'cad' && $('#cadStage').classList.contains('on')) showCadStage(it); });
  const pv = $('#cadPreviewOn'); pv.checked = cfg.cad.preview !== false; pv.onchange = () => { cfg.cad.preview = pv.checked; save(); syncComposer(); };
  $('#cadPreviewUse').onclick = cadPreviewUse; $('#cadPreviewRetry').onclick = cadPreviewRetry; $('#cadPreviewEdit').onclick = cadPreviewEdit;
  $('#cadMeshModel').onchange = e => { cfg.cad.mesh = e.target.value; save(); syncComposer(); };
  const sz = $('#cadSize'); cadSizeShow();
  sz.onchange = () => { const mm = (+sz.value || 0) * UNIT_MM[cadUnit()]; cfg.cad.size = Math.max(5, Math.min(2000, Math.round((mm || 100) * 10) / 10)); cadSizeShow(); save(); };
  renderSource('cad');
  $('.panel[data-panel="cad"] details.adv').addEventListener('toggle', e => { if (e.target.open) cadLoadModels(); });
}
function cadSync() {   // called by syncComposer
  const mesh = cfg.cad.kind === 'mesh', mm = mesh ? cadMeshPick() : null;
  if (mesh && cfg.cad.from) { cfg.cad.from = null; save(); }   // Change and Rebuild are for CAD code
  $('#cadMeshField').hidden = !mesh; $('#cadSizeField').hidden = !mesh; $('#cadMeshSettings').hidden = !mesh; $('#cadCodeSettings').hidden = mesh;
  $('#cadPicField').hidden = !mesh || (mm && mm.input === 'text');
  $('#cadPicSub').textContent = mm && mm.input === 'image' ? 'needed: this model works from a picture' : 'optional';
  $('#cadKindSub').textContent = mesh ? 'organic shapes, any size you set' : 'exact sizes, editable';
  $('#cadHeadWhat').textContent = mesh ? 'a mesh' : 'a part';
  $('#cadHeadModel').textContent = mesh ? (mm ? mm.name : 'your mesh model') : 'CadQuery · your Chat model';
  $('#cadPromptHint').textContent = mesh ? (mm && mm.input === 'image' ? (cfg.cad.preview !== false ? 'This model works from a picture: pick one above, or describe it and a quick picture is made first.' : 'Optional with this model: it works from the picture above.') : 'Say what it is and what it looks like. Mesh models make shapes, not exact dimensions.')
    : 'Give sizes in mm and say what fits where (screw sizes, what it mounts to). Your Chat model writes it, or the AI model picked in Settings.';
  $('#cadFootHint').textContent = mesh ? (mm ? cadMeshUsual(mm) + ' ' : '') + 'Runs on your computer\'s GPU: your Chat or image model unloads first and loads again when you next use it. You get the model\'s own file (colors kept), STL and 3MF for printing.'
    : 'Your Chat model writes the script first, and that can take several minutes: the progress line shows each step and its time. Building then runs on your computer\'s CPU, not the GPU. You get STEP for any CAD app, STL and 3MF for printing, a GLB and the script itself.';
  if (mesh) {
    if (!cadMeshAsked) { cadMeshAsked = true; cadLoadMesh(); }
    $('#cadFromField').hidden = true; $('#cadParamsField').hidden = true; $('#cadPromptLabel').textContent = 'Describe it';
    T.cad.placeholder = 'A small dragon figurine sitting on a rock, wings folded';
    setNote('#cadNote', cadMeshList && !cadMeshList.length ? 'No mesh model is set up on your computer yet. None comes with the app: set one up and list it in config\\mesh-models.json (docs/INSTALL.md, step 6d).'
      : mm && !mm.ready ? `${mm.name} can't run yet: ${mm.problem}.` : '');
    return;
  }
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
  setNote('#cadNote', ((S.st && S.st.installed) || {}).cad === false ? 'The 3D Models engine is not installed on your computer yet (run tools\\setup-cad.ps1 in the Northstar folder).' : '');
}
/* ----- the model that writes the parts: your Chat model, or any model you added (Manage > Models & files) ----- */
// Nothing is bundled: the list is the GGUF files in your models folder. A picked model loads as the Chat model when
// you press Make 3D model (the same switch as Chat's model picker), and stays the Chat model until you switch back.
let cadModels = null, cadModelsAsked = false, cadChatName = '';   // the last /gw/code/models answer, and the Chat model it named
async function cadLoadModels() {
  const sel = $('#cadWriter');
  try { cadModels = await req('/gw/code/models'); } catch { cadModels = null; }
  const items = ((cadModels && cadModels.models) || []).filter(m => m.complete);
  const cur = items.find(m => m.file === (cadModels && cadModels.chat));
  sel.innerHTML = '';
  cadChatName = cur ? cur.name : '';
  sel.append(new Option('Your Chat model', ''));   // the model it is now goes in the note under the box, so the box isn't cut off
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
    : `${cadChatName ? `Now ${cadChatName}. ` : ''}Uses whichever Chat model is loaded. To use an AI model made for CAD, add it with Add an AI model, then pick it here.`;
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

/* ----- mesh models: your own text-to-3D or picture-to-3D model (config\mesh-models.json on the desktop) ----- */
// None is bundled. A mesh job frees the GPU (your Chat or image model unloads), runs the model, and saves its file
// with STL and 3MF. No ensure(): the desktop does the unloading, and pages wait while the mesh model runs.
const CAD_KINDS = [['code', 'CAD code'], ['mesh', 'Mesh model']];
const CAD_MESH_LIMITS = [['600', '10 min'], ['1800', '30 min'], ['3600', '1 h']];   // a cap that stops a stuck job, not an estimate
// How long this mesh model usually takes here: the middle of its past runs in the gallery (it.ms), or '' with none.
function cadMeshUsual(mm) {
  const ms = S.gallery.filter(g => kindOf(g) === 'cad' && g.mode === 'mesh' && g.model_id === mm.id && g.ms > 0).map(g => g.ms).sort((a, b) => a - b);
  if (!ms.length) return `${mm.name} has no past runs here yet, so there is no time estimate.`;
  const mid = ms[Math.floor(ms.length / 2)];
  return `${mm.name} usually takes about ${fmtMs(mid)} here (${ms.length === 1 ? 'its one past run' : `the middle of ${ms.length} past runs`}).`
    + (mid > (cfg.cad.meshStop || 600) * 1000 ? ' That is longer than Stop after in Settings, so raise it.' : '');
}
let cadMeshList = null, cadMeshAsked = false;
const cadMeshPick = () => (cadMeshList || []).find(m => m.id === cfg.cad.mesh) || null;
async function cadLoadMesh() {
  const sel = $('#cadMeshModel');
  let d = null; try { d = await req('/gw/cad/mesh'); } catch {}
  cadMeshList = d ? (d.models || []) : cadMeshList;
  sel.innerHTML = '';
  if (!cadMeshList || !cadMeshList.length) sel.append(new Option(d ? 'None set up yet' : 'Could not read the list', ''));
  for (const m of cadMeshList || []) sel.append(new Option(m.name + (m.ready ? '' : ' (not ready)'), m.id));
  if (cadMeshList && cadMeshList.length && !cadMeshPick()) { cfg.cad.mesh = (cadMeshList.find(m => m.ready) || cadMeshList[0]).id; save(); }
  sel.value = cfg.cad.mesh || '';
  const mm = cadMeshPick();
  $('#cadMeshNote').textContent = mm ? (mm.note || (mm.input === 'image' ? 'Works from a picture.' : mm.input === 'both' ? 'Works from a description, a picture or both.' : 'Works from a description.')) : '';
  if (cfg.mode === 'cad') syncComposer();
}
function cadMeshGo(over) {
  const mm = cadMeshPick(), prompt = ((over && over.prompt) || T.cad.value).trim(), pic = S.src.cad;
  if (!mm) { toast(cadMeshList && cadMeshList.length ? 'Pick a mesh model first.' : 'No mesh model is set up yet. See docs/INSTALL.md, step 6d.', 'info', 6000); return; }
  if (!mm.ready) { toast(`${mm.name} can't run yet: ${mm.problem}.`, 'error', 7000); return; }
  if (!prompt && !(pic && mm.input !== 'text')) { shake(mm.input === 'image' ? $('.src[data-src="cad"]') : T.cad.closest('.prompt-wrap')); if (mm.input !== 'image') T.cad.focus(); return; }
  if (prompt && !pic && cfg.cad.preview !== false) {   // a quick picture first, so a vague prompt is caught before the long mesh build
    const key = cadPreviewModel();
    if (key) { cadPreviewStart(mm, prompt, key); return; }
    if (mm.input === 'image') { shake($('.src[data-src="cad"]')); toast(`${mm.name} works from a picture, and no Image model is set up to make one. Pick a picture under Picture.`, 'info', 6000); return; }
    toast('No Image model is set up, so this goes straight to the mesh model without a picture to check first.', 'info', 5000);
  } else if (mm.input === 'image' && !pic) { shake($('.src[data-src="cad"]')); toast(`${mm.name} works from a picture. Pick one under Picture.`, 'info', 5000); return; }
  runMesh({ mesh: mm.id, name: mm.name, prompt: mm.input === 'image' ? '' : prompt, title: prompt, pic: mm.input === 'text' ? null : pic, size: cfg.cad.size || 100, limit: cfg.cad.meshStop || 600 });
}
// The preview: a quick picture from the Image model (a Turbo one when there is a choice), shown with Use this, Try
// again and Edit prompt. The mesh build starts only on Use this, from that picture when the mesh model takes pictures.
// The picture is an ordinary image job, so it is saved in the gallery like any other.
let cadPre = null;   // { job, mm, prompt, key, item } while a picture is made or waits for an answer
function cadPreviewModel() {
  const i = (S.st && S.st.installed) || {};
  const ok = IMG_MODELS.filter(m => m[0] === UI.preloadProfile || i[engProfile(m[0])] !== false);
  const pick = ok.find(m => /turbo/i.test(m[0] + ' ' + m[1])) || ok.find(m => m[0] === cfg.image.model) || ok[0];
  return pick ? pick[0] : null;
}
function cadPreviewStart(mm, prompt, key) {
  cadPre = { job: null, mm, prompt, key, item: null }; cadPreviewShow();
  const d = dims('1:1', 'standard', key), steps = stepRange(key)[2];
  const body = { prompt: prompt + ', a single object, whole and centered, plain white background, soft even light', negative_prompt: '',
    width: d.w, height: d.h, seed: randSeed(), batch_count: 1, output_format: 'png', output_compression: 100,
    preview: 'proj', preview_interval: 1, sample_params: Object.assign({ sample_steps: steps }, samplerFor(key, d.w, d.h)) };
  const pre = cadPre;
  ensure({ engine: 'image', profile: engProfile(key) }, PROFILE_LABEL[key] || 'the image engine', async () => {
    if (cadPre !== pre) return;   // Edit prompt was pressed while the image model loaded
    const id = await submitSd('img_gen', body, { model: PROFILE_LABEL[key], profile: engProfile(key), mode: 'create' }, 'image');
    if (cadPre !== pre) return;
    if (id) pre.job = id; else { cadPre = null; cadPreviewShow(); }
  }, lineOn() ? 'image' : 'cad');
  syncGo();
}
function cadPreviewDone(job, item) {
  if (!cadPre || cadPre.job !== job) return;
  if (!item) { cadPre = null; cadPreviewShow(); return; }
  cadPre.item = item; cadPreviewShow(); syncGo();
  if (cfg.mode === 'cad') $('#cadPreview').scrollIntoView({ behavior: 'smooth', block: 'nearest' });
}
function cadPreviewGone(job) { if (cadPre && cadPre.job === job) { cadPre = null; cadPreviewShow(); syncGo(); } }
function cadPreviewShow() {
  const box = $('#cadPreview'), p = cadPre;
  box.hidden = !p;
  if (!p) return;
  const img = $('#cadPreviewImg');
  if (p.item) { img.src = fileUrl(p.item.thumb || p.item.file); img.hidden = false; } else { img.removeAttribute('src'); img.hidden = true; }
  $('#cadPreviewTitle').textContent = p.item ? 'Is this what you mean?' : 'Making a quick picture first…';
  $('#cadPreviewSub').textContent = p.item
    ? (p.mm.input === 'text' ? `Use this sends your words to ${p.mm.name}, which works from words only. The picture is a check of the idea.` : `Use this sends this picture${p.mm.input === 'both' ? ' and your words' : ''} to ${p.mm.name}.`)
    : `${PROFILE_LABEL[p.key] || 'Your Image model'} draws it so you can check the idea before the mesh build. It is saved in your gallery like any image.`;
  for (const id of ['#cadPreviewUse', '#cadPreviewRetry']) $(id).disabled = !p.item;
}
function cadPreviewUse() {
  const p = cadPre; if (!p || !p.item) return;
  if (cadTask()) { toast('A 3D model is already being made.', 'info'); return; }
  cadPre = null; cadPreviewShow();
  runMesh({ mesh: p.mm.id, name: p.mm.name, prompt: p.mm.input === 'image' ? '' : p.prompt, title: p.prompt,
    pic: p.mm.input === 'text' ? null : { item: p.item }, size: cfg.cad.size || 100, limit: cfg.cad.meshStop || 600 });
}
function cadPreviewRetry() { const p = cadPre; if (p && p.item) cadPreviewStart(p.mm, p.prompt, p.key); }
function cadPreviewEdit() {
  const p = cadPre; cadPre = null; cadPreviewShow(); syncGo();
  if (p && p.job && S.jobs.has(p.job)) api.cancel(p.job).catch(() => {});
  T.cad.focus(); T.cad.select();
}
function cadFromPicture(it) {   // an image's Make 3D button
  closeLb(); cfg.cad.kind = 'mesh';
  const mm = cadMeshPick(); if (!mm || mm.input === 'text') { const m = cadMeshList.find(x => x.ready && x.input !== 'text'); if (m) cfg.cad.mesh = m.id; }
  save(); setMode('cad', true); setSourceItem('cad', it);
  $('.composer').scrollIntoView({ behavior: 'smooth', block: 'nearest' });
}
async function runMesh(s, force = false) {
  const body = { mesh: s.mesh, prompt: s.prompt, size: s.size, limit: s.limit };
  if (force) body.force = true;
  try {
    if (s.pic && s.pic.item) body.image = s.pic.item.id;
    else if (s.pic) body.image_data = await sourceDataUrl(s.pic, Math.min(1024, s.pic.w), Math.min(1024, s.pic.h));
    const r = await api.cad(body);
    addTask(r.task, 'cad', 'Modeling', s.title || (s.pic ? 'From a picture' : '3D model'));
    toast(`${s.name} is starting. Your Chat or image model unloads while it runs.`, 'info', 4000);
  } catch (e) {
    if (e.status === 409 && e.data && e.data.error === 'gpu-busy') {
      if (confirm((e.data.message || 'The GPU is busy.') + '\n\nStart the mesh model anyway? What is running now will stop.')) return runMesh(s, true);
      return;
    }
    toast('Could not start: ' + e.message, 'error', 7000);
  }
  pollStatusSoon();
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
  if (cfg.cad.kind === 'mesh') {
    if (cadPre) return [cadPre.item ? 'Make another picture' : 'Making a picture…', cadPre.item ? 'or use the one above' : '', !cadPre.item];
    const mm = cadMeshPick(); return ['Make 3D model', mm ? '' : 'pick a mesh model', !mm || !mm.ready];
  }   // the model's name is in the panel's head
  const it = cadFrom();
  if (!it) return null;
  if (!T.cad.value.trim()) return Object.keys(cadParams).length ? ['Rebuild', 'no AI needed', false] : ['Change a dimension or describe a change', '', true];
  return ['Change 3D model', '', false];
}
async function runCad(s) {
  const it = cadFrom();
  const body = { prompt: (s.prompt || '').trim(), tries: s.tries, limit: s.limit, write: s.write, think: !!s.think, check: s.check !== false };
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
  if (!it || !it.files || !it.files.py) return;   // an opened STEP file has no script to change
  T.cad.value = ''; cfg.cad.prompt = ''; save(); autosize(T.cad);
  cadUse(it, false);
}
