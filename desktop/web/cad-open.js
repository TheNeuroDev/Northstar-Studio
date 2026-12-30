// Northstar page: Studio > 3D Models: open a 3D file from this device in the viewer.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
// STL, OBJ, 3MF and GLB are read right here in the browser and only viewed (nothing is sent or saved). A STEP file
// needs the CAD kernel, so it goes to the desktop (POST /gw/cad {import}), which converts it and saves it to the
// gallery like a made part. Sizes are shown in mm: STL and OBJ carry no unit (mm is the usual), 3MF names its own,
// and GLB is metres by its standard, though some apps write mm (a GLB under 5 units across is taken as metres).
'use strict';
const CAD_OPEN_BROWSER = ['stl', 'obj', '3mf', 'glb'], CAD_OPEN_DESKTOP = ['step', 'stp'];
const CAD_OPEN_MAX = 400 * 1024 * 1024;   // a file read in the browser (a phone may run out of memory well before this)
const CAD_STEP_MAX = 45 * 1024 * 1024;    // a STEP file sent to the desktop: base64 in one request, under bodyMaxMb (64 MB)

function cadOpenPick() { $('#cadFileInput').click(); }
async function cadOpenFile(f) {
  const ext = ((f.name.match(/\.([^.]+)$/) || [])[1] || '').toLowerCase();
  if (CAD_OPEN_DESKTOP.includes(ext)) return cadImportStep(f);
  if (!CAD_OPEN_BROWSER.includes(ext)) { toast('Open an STL, OBJ, 3MF, GLB or STEP file.', 'error', 5000); return; }
  if (f.size > CAD_OPEN_MAX) { toast('That file is too big to open in the browser (over 400 MB).', 'error', 6000); return; }
  let m;
  try {
    const buf = await f.arrayBuffer();
    m = ext === 'stl' ? cadParseStl(buf) : ext === 'obj' ? cadParseObj(new TextDecoder().decode(buf)) : ext === '3mf' ? await cadParse3mf(buf) : cadParseGlb(buf);
    if (!m.pos.length) throw new Error('it has no triangles to show');
  } catch (e) { toast(`Could not read ${f.name}: ${e.message}`, 'error', 7000); return; }
  const mesh = cadMeshFrom(m);
  const it = { id: 'local-' + Date.now(), kind: 'cad', local: true, prompt: f.name, meshData: mesh, faces: 0,
    bbox: [0, 1, 2].map(i => mesh.max[i] - mesh.min[i]), note: m.note || '', tris: m.pos.length / 9 };
  S.shown = null;
  showCadStage(it);
  $('#metaPrompt').innerHTML = ''; $('#metaPrompt').append(el('b', null, f.name));
  setChips([cadSize(it), Math.round(it.tris).toLocaleString() + ' triangles', m.note || '', 'view only, not saved']);
}
// STEP: the desktop converts it with CadQuery and saves it to the gallery (STEP kept as it was, plus STL, 3MF, GLB).
function cadImportStep(f) {
  if (f.size > CAD_STEP_MAX) { toast('STEP files up to 45 MB open here. Export a smaller one, or raise bodyMaxMb in the Northstar config on your computer.', 'error', 8000); return; }
  if (cadTask()) { toast('A 3D model is already being made. Open the file when it finishes.', 'info', 5000); return; }
  const rd = new FileReader();
  rd.onerror = () => toast('Could not read the file on this device.', 'error', 5000);
  rd.onload = async () => {
    const data = String(rd.result).replace(/^data:[^,]*,/, '');
    try { const r = await api.cad({ import: { name: f.name, data } }); addTask(r.task, 'cad', 'Opening', f.name); }
    catch (e) { toast('Could not open it: ' + e.message, 'error', 7000); pollStatusSoon(); }
  };
  rd.readAsDataURL(f);
}

/* ---------------- readers: each returns { pos: flat [x,y,z per corner, 3 corners per triangle], scale?, note? } ---------------- */
function cadParseStl(buf) {
  const dv = new DataView(buf), n = buf.byteLength >= 84 ? dv.getUint32(80, true) : 0;
  if (buf.byteLength === 84 + n * 50 && n) {   // binary
    const pos = new Float32Array(n * 9);
    for (let i = 0; i < n; i++) for (let k = 0; k < 9; k++) pos[i * 9 + k] = dv.getFloat32(84 + i * 50 + 12 + k * 4, true);
    return { pos };
  }
  const txt = new TextDecoder().decode(buf), pos = [], re = /vertex\s+([-+\d.eE]+)\s+([-+\d.eE]+)\s+([-+\d.eE]+)/g;
  let mt; while ((mt = re.exec(txt))) pos.push(+mt[1], +mt[2], +mt[3]);
  if (!pos.length || pos.length % 9) throw new Error('not an STL file');
  return { pos };
}
function cadParseObj(txt) {
  const v = [], pos = [];
  for (const line of txt.split(/\r?\n/)) {
    const p = line.trim().split(/\s+/);
    if (p[0] === 'v') v.push([+p[1], +p[2], +p[3]]);
    else if (p[0] === 'f') {
      const ids = p.slice(1).map(s => { const k = parseInt(s, 10); return k < 0 ? v.length + k : k - 1; });
      for (let i = 1; i + 1 < ids.length; i++) for (const k of [ids[0], ids[i], ids[i + 1]]) { const q = v[k]; if (!q) throw new Error('a face points at a missing corner'); pos.push(q[0], q[1], q[2]); }
    }
  }
  return { pos };
}
// GLB (binary glTF): every triangle mesh in the default scene, with its node transforms; glTF is Y-up, so turned to Z-up.
function cadParseGlb(buf) {
  const dv = new DataView(buf);
  if (dv.getUint32(0, true) !== 0x46546C67) throw new Error('not a GLB file (a .gltf with separate files does not open here)');
  let off = 12, json = null, bin = null;
  while (off + 8 <= buf.byteLength) {
    const len = dv.getUint32(off, true), type = dv.getUint32(off + 4, true);
    if (type === 0x4E4F534A) json = JSON.parse(new TextDecoder().decode(new Uint8Array(buf, off + 8, len)));
    else if (type === 0x004E4942) bin = new DataView(buf, off + 8, len);
    off += 8 + len;
  }
  if (!json || !bin) throw new Error('the GLB has no geometry');
  const acc = i => {
    const a = json.accessors[i], bv = json.bufferViews[a.bufferView], comp = { 5121: 1, 5123: 2, 5125: 4, 5126: 4 }[a.componentType], n = { SCALAR: 1, VEC3: 3 }[a.type];
    const stride = bv.byteStride || comp * n, base = (bv.byteOffset || 0) + (a.byteOffset || 0), out = new Array(a.count * n);
    const get = { 5121: o => bin.getUint8(o), 5123: o => bin.getUint16(o, true), 5125: o => bin.getUint32(o, true), 5126: o => bin.getFloat32(o, true) }[a.componentType];
    for (let i2 = 0; i2 < a.count; i2++) for (let k = 0; k < n; k++) out[i2 * n + k] = get(base + i2 * stride + k * comp);
    return out;
  };
  const local = nd => {
    if (nd.matrix) return nd.matrix.slice();
    const [x, y, z, w] = nd.rotation || [0, 0, 0, 1], [sx, sy, sz] = nd.scale || [1, 1, 1], [tx, ty, tz] = nd.translation || [0, 0, 0];
    return [(1 - 2 * (y * y + z * z)) * sx, 2 * (x * y + z * w) * sx, 2 * (x * z - y * w) * sx, 0, 2 * (x * y - z * w) * sy, (1 - 2 * (x * x + z * z)) * sy, 2 * (y * z + x * w) * sy, 0,
      2 * (x * z + y * w) * sz, 2 * (y * z - x * w) * sz, (1 - 2 * (x * x + y * y)) * sz, 0, tx, ty, tz, 1];
  };
  const pos = [], zUp = [1, 0, 0, 0, 0, 0, 1, 0, 0, -1, 0, 0, 0, 0, 0, 1];   // (x, y, z) -> (x, -z, y)
  const walk = (ni, parent) => {
    const nd = json.nodes[ni], m = M4.mul(parent, local(nd));
    if (nd.mesh != null) for (const pr of json.meshes[nd.mesh].primitives) {
      if ((pr.mode ?? 4) !== 4 || pr.attributes.POSITION == null) continue;
      const P = acc(pr.attributes.POSITION), I = pr.indices != null ? acc(pr.indices) : P.map((_, i) => i).slice(0, P.length / 3);
      for (const k of I) { const q = M4.apply(m, [P[k * 3], P[k * 3 + 1], P[k * 3 + 2]]); pos.push(q[0], q[1], q[2]); }
    }
    for (const c of nd.children || []) walk(c, m);
  };
  const scene = json.scenes ? json.scenes[json.scene || 0] : { nodes: json.nodes.map((_, i) => i) };
  for (const ni of scene.nodes) walk(ni, zUp);
  let lo = Infinity, hi = -Infinity; for (const x of pos) { if (x < lo) lo = x; if (x > hi) hi = x; }
  const metres = hi - lo < 5;
  return { pos, scale: metres ? 1000 : 1, note: metres ? 'GLB read as metres' : 'GLB read as mm' };
}
// 3MF: a zip with the model in 3D/*.model (XML); vertices and triangles per object, placed by the build items.
async function cadParse3mf(buf) {
  const files = await cadUnzip(buf, n => /^3D\/.*\.model$/i.test(n));
  const name = Object.keys(files)[0]; if (!name) throw new Error('no 3D model inside the 3MF');
  const doc = new DOMParser().parseFromString(files[name], 'application/xml');
  if (doc.querySelector('parsererror')) throw new Error('the 3MF model is not valid XML');
  const unit = (doc.documentElement.getAttribute('unit') || 'millimeter').toLowerCase();
  const scale = { micron: 0.001, millimeter: 1, centimeter: 10, inch: 25.4, foot: 304.8, meter: 1000 }[unit] || 1;
  const objs = {};
  for (const o of doc.getElementsByTagName('object')) {
    const v = [...o.getElementsByTagName('vertex')].map(x => [+x.getAttribute('x'), +x.getAttribute('y'), +x.getAttribute('z')]);
    const t = [...o.getElementsByTagName('triangle')].map(x => [+x.getAttribute('v1'), +x.getAttribute('v2'), +x.getAttribute('v3')]);
    objs[o.getAttribute('id')] = { v, t };
  }
  const mat = s => { if (!s) return null; const a = s.trim().split(/\s+/).map(Number); return a.length === 12 ? a : null; };   // 3MF: row vectors, 4 rows of 3
  const pos = [], put = (id, m) => {
    const o = objs[id]; if (!o) return;
    for (const tri of o.t) for (const k of tri) {
      const p = o.v[k]; if (!p) continue;
      pos.push(...(m ? [p[0] * m[0] + p[1] * m[3] + p[2] * m[6] + m[9], p[0] * m[1] + p[1] * m[4] + p[2] * m[7] + m[10], p[0] * m[2] + p[1] * m[5] + p[2] * m[8] + m[11]] : p));
    }
  };
  const items = [...doc.getElementsByTagName('item')];
  if (items.length) for (const it of items) put(it.getAttribute('objectid'), mat(it.getAttribute('transform')));
  else for (const id of Object.keys(objs)) put(id, null);
  return { pos, scale, note: unit === 'millimeter' ? '' : `3MF in ${unit === 'inch' ? 'inches' : unit === 'foot' ? 'feet' : unit + 's'}` };
}
// The files in a zip whose names pass want(name), as text. Stored or deflated entries (what 3MF uses).
async function cadUnzip(buf, want) {
  const dv = new DataView(buf), u8 = new Uint8Array(buf), out = {};
  let e = buf.byteLength - 22; while (e >= 0 && dv.getUint32(e, true) !== 0x06054b50) e--;
  if (e < 0) throw new Error('not a zip file');
  let p = dv.getUint32(e + 16, true);
  for (let n = dv.getUint16(e + 10, true); n > 0; n--) {
    if (dv.getUint32(p, true) !== 0x02014b50) break;
    const method = dv.getUint16(p + 10, true), size = dv.getUint32(p + 20, true), nl = dv.getUint16(p + 28, true), xl = dv.getUint16(p + 30, true), cl = dv.getUint16(p + 32, true);
    const loc = dv.getUint32(p + 42, true), name = new TextDecoder().decode(u8.subarray(p + 46, p + 46 + nl));
    p += 46 + nl + xl + cl;
    if (!want(name)) continue;
    const start = loc + 30 + dv.getUint16(loc + 26, true) + dv.getUint16(loc + 28, true), raw = u8.subarray(start, start + size);
    let data = raw;
    if (method === 8) data = new Uint8Array(await new Response(new Blob([raw]).stream().pipeThrough(new DecompressionStream('deflate-raw'))).arrayBuffer());
    else if (method !== 0) throw new Error('unsupported zip compression');
    out[name] = new TextDecoder().decode(data);
  }
  return out;
}
// A triangle list -> the viewer's mesh: each triangle on its own (flat shading, as these files have no CAD faces),
// with lines on outer and sharp edges (over 30 degrees) so the shape reads like a CAD view.
function cadMeshFrom(m) {
  const s = m.scale || 1, P = s === 1 ? Array.from(m.pos) : Array.from(m.pos, x => x * s), nt = P.length / 9;
  const lo = [Infinity, Infinity, Infinity], hi = [-Infinity, -Infinity, -Infinity];
  for (let i = 0; i < P.length; i++) { const a = i % 3; if (P[i] < lo[a]) lo[a] = P[i]; if (P[i] > hi[a]) hi[a] = P[i]; }
  const edges = [];
  if (nt <= 400000) {
    const q = Math.max(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]) * 1e-5 || 1e-5, key = i => `${Math.round(P[i] / q)},${Math.round(P[i + 1] / q)},${Math.round(P[i + 2] / q)}`;
    const nrm = new Array(nt), map = new Map();
    for (let t = 0; t < nt; t++) {
      const a = t * 9, ux = P[a + 3] - P[a], uy = P[a + 4] - P[a + 1], uz = P[a + 5] - P[a + 2], vx = P[a + 6] - P[a], vy = P[a + 7] - P[a + 1], vz = P[a + 8] - P[a + 2];
      const n = [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx], l = Math.hypot(...n) || 1; nrm[t] = n.map(x => x / l);
      const k = [key(a), key(a + 3), key(a + 6)];
      for (let j = 0; j < 3; j++) {
        const k1 = k[j], k2 = k[(j + 1) % 3], ek = k1 < k2 ? k1 + '|' + k2 : k2 + '|' + k1, e = map.get(ek);
        if (e) e.t.push(t); else map.set(ek, { t: [t], a: a + j * 3, b: a + ((j + 1) % 3) * 3 });
      }
    }
    const cos30 = Math.cos(Math.PI / 6);
    for (const e of map.values()) {
      const sharp = e.t.length !== 2 || (nrm[e.t[0]][0] * nrm[e.t[1]][0] + nrm[e.t[0]][1] * nrm[e.t[1]][1] + nrm[e.t[0]][2] * nrm[e.t[1]][2]) < cos30;
      if (sharp) edges.push([P[e.a], P[e.a + 1], P[e.a + 2], P[e.b], P[e.b + 1], P[e.b + 2]]);
    }
  }
  return { v: 1, pos: P, idx: Array.from({ length: nt * 3 }, (_, i) => i), edges, min: lo, max: hi };
}
