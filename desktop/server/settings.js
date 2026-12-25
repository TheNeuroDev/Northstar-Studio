// What the page gets at load (/gw/ui.js), the welcome screen (/gw/setup) and the small settings no engine owns yet.
// The settings files are the ones the Windows gateway uses (config/*.json), with the same names and the same checks.
'use strict';
const fs = require('fs'), os = require('os'), path = require('path'), { execFileSync } = require('child_process');
const { DIRS, json, bad, notYet, isObj, readJson, writeJson, cfgFile, getCfg, setCfg, readObj, freeBytes, two } = require('./base.js');

// ---- name, color, start page ----
const BRAND = { appName: 'Northstar', shortName: 'Northstar', slug: 'northstar', accent: '', density: '' };   // accent '' = the built-in colors; density '' = spacious
function brand() { const b = getCfg().brand, r = { ...BRAND }; if (isObj(b)) for (const k of Object.keys(r)) if (b[k]) r[k] = String(b[k]); return r; }
const startView = () => 'startView' in getCfg() ? String(getCfg().startView ?? '') : 'studio';   // '' = where this device left off
// The Chat or Code model's settings: config/<role>-model.json over the defaults.
const MODEL = { name: 'Local model', gguf: '', mmproj: '', ctx: 32768, cpu_moe: 0, kv_type: 'q8_0', extra_args: '' };
const ownModel = role => { const d = readJson(cfgFile(role + '-model')); return isObj(d) ? d : {}; };
function model(role) { const d = ownModel(role), r = { ...MODEL }; for (const k of Object.keys(r)) if (d[k] !== undefined && d[k] !== null) r[k] = d[k]; if (r.gguf && !d.name) r.name = path.basename(String(r.gguf)).replace(/\.gguf$/i, ''); return r; }
// The welcome screen opens by itself until setup was finished or skipped, or a model was picked.
const firstStart = () => !getCfg().setupDone && !model('chat').gguf && !model('code').gguf;
// No image models yet in this gateway: the page then offers none. gateway.ps1 Get-UiConfig has the full version.
const pageConfig = () => ({ labels: {}, picker: [], steps: {}, alias: {}, sampler: {}, sizeMp: {}, engines: {}, defaultModel: '', editProfile: '', fallbackProfile: '', preloadProfile: '', editModels: [], upscaler: '',
  brand: brand(), video: null, startView: startView(), setup: firstStart(), skipped: [].concat(getCfg().skipped ?? []).filter(Boolean).map(String) });

// ---- the welcome screen ----
// A Mac's chip and graphics share one memory. macOS lets the graphics side use two thirds of it (seen on a 7 GB Mac);
// from 64 GB on it is reported as three quarters. Apple's Metal gives the exact number once an engine runs.
const hardware = (() => {
  const ram = os.totalmem() / 2 ** 30; if (process.platform !== 'darwin') return { gpu: '', vram_gb: 0, ram_gb: Math.round(ram) };
  let chip = 'Apple graphics'; try { chip = execFileSync('/usr/sbin/sysctl', ['-n', 'machdep.cpu.brand_string'], { encoding: 'utf8', timeout: 3000 }).trim() || chip; } catch {}
  return { gpu: chip, vram_gb: Math.floor(ram * (ram >= 60 ? 3 / 4 : 2 / 3)), ram_gb: Math.round(ram) };
})();
const PARTS = [['llm', 'Chat', 'llama.cpp', 'Runs your model. Chat and Code both need it.', 'chat'], ['image', 'Image and video', 'stable-diffusion.cpp', 'Makes, edits and upscales pictures, and makes short videos, in Studio.', 'studio'],
  ['voice', 'Voice', 'Chatterbox', 'Reads text aloud in your voice.', 'studio'], ['music', 'Music', 'ACE-Step', 'Makes songs from a description.', 'studio'], ['clip', 'Clip', 'autoclip', 'Cuts short captioned clips from a video.', 'clip'],
  ['cad', '3D CAD', 'CadQuery', 'Designs 3D parts you can print.', 'uses-chat'], ['code', 'Code', 'OpenCode', 'Lets your model write and run code in projects.', 'uses-code']];
const checks = () => PARTS.map(([key, label, engine, about, from]) => ({ key, label, engine, about, ok: false, need: key === 'llm', how: "This part isn't in this version of Northstar yet.", removable: false, bytes: 0, model: from, model_ok: from.startsWith('uses-') ? null : false }));
const whole = (v, min) => Number.isInteger(v) && v >= min && v <= 2147483647;
async function saveSetup(req) {
  const d = await readObj(req), set = {}, look = isObj(getCfg().brand) ? { ...getCfg().brand } : {}, llm = {};
  const no = t => bad(400, t);
  if ('done' in d) set.setupDone = !!d.done;
  if ('appName' in d) {
    const n = String(d.appName ?? '').trim(); if (!n || n.length > 30 || /[<>&"`\\\x00-\x1f]/.test(n)) return no('Name: 1 to 30 characters, without < > & " ` or \\.');
    look.appName = look.shortName = n; set.brand = look;
  }
  if ('accent' in d) { if (d.accent && !/^#[0-9a-f]{6}$/i.test(d.accent)) return no('The color must look like #ff5d8f.'); look.accent = d.accent || ''; set.brand = look; }
  if ('density' in d) { if (!['', 'moderate', 'tight'].includes(d.density)) return no('Size must be spacious, moderate or tight.'); look.density = d.density; set.brand = look; }
  if ('startView' in d) { if (!['', 'studio', 'chat', 'code'].includes(d.startView)) return no('startView must be studio, chat, code or empty.'); set.startView = d.startView; }
  if ('ctx' in d) { if (!whole(d.ctx, 1024)) return no('Context: a whole number of tokens, 1024 or more.'); llm.ctx = d.ctx; }
  if ('cpu_moe' in d) { if (!whole(d.cpu_moe, -1)) return no('Layers in RAM: a whole number, 0 or more (-1 = automatic).'); llm.cpu_moe = d.cpu_moe; }
  // Everything is checked before anything is saved.
  if (Object.keys(set).length) { const e = setCfg(set); if (e) return bad(409, e); }
  if (Object.keys(llm).length) for (const role of ['chat', 'code']) writeJson(cfgFile(role + '-model'), { ...ownModel(role), ...llm });
  return json(200, { ok: true });
}
async function setup(req, m, p) {
  if (p === '/gw/setup/remove') { if (m !== 'POST') return bad(405, 'method'); await readObj(req); return bad(400, "That part can't be removed here."); }   // nothing is installed yet
  if (m === 'POST') return saveSetup(req);
  if (m !== 'GET') return bad(405, 'method');
  const c = model('chat'), b = brand();
  return json(200, { first: firstStart(), ...hardware, free: freeBytes(DIRS.models) ?? 0, checks: checks(), appName: b.appName, accent: b.accent, density: b.density, startView: startView(), ctx: +c.ctx, cpu_moe: c.gguf || 'cpu_moe' in ownModel('chat') ? +c.cpu_moe : -1 });
}

// ---- electricity: the price is kept, nothing is measured until engines run ----
const RATE = { enabled: true, count: 'work', utility: 'Your electric utility', town: '', price_c: 25, price_note: 'Everything your bill charges per kWh, supply and delivery together', customer_charge: 0,
  customer_note: 'Fixed monthly charge; not counted (you pay it whether Northstar runs or not)', sources: [], updated: '' };
const rate = () => { const f = readJson(cfgFile('electricity')), r = { ...RATE, ...(isObj(f) ? f : {}) }; r.enabled = r.enabled !== false; if (!['work', 'all'].includes(r.count)) r.count = 'work'; return r; };
const none = () => ({ wh: 0, cents: 0, jobs_wh: 0, jobs_c: 0, idle_wh: 0, idle_c: 0, by_kind: {} });
const energyBrief = () => { const r = rate(); return r.enabled ? { today_c: 0, idle_c: 0, all_c: 0, count: r.count, w: null } : null; };
function energySummary() {
  const r = rate(), d = new Date();
  return { rate: { ...r, total_c: +r.price_c }, power: { w: null, gpu_w: null, cpu_w: null, gpu_util: null, cpu_load: null, gpu_measured: false, cpu_counter: false, doing: '', error: "Power isn't measured in this version yet." },
    today: none(), week: none(), month: none(), all: none(), since: `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}` };
}
async function energy(req, m, p, url) {
  if (m === 'GET' && p === '/gw/energy') return json(200, energySummary());
  if (m === 'GET' && p === '/gw/energy/details') {
    const q = url.searchParams.get('range'), range = ['today', 'week', 'month', 'all'].includes(q) ? q : 'month';
    return json(200, { range, rate_c: +rate().price_c, total: none(), studio: [], chats: [], other: [] });
  }
  if (m === 'POST' && p === '/gw/energy/rate') {
    const d = await readObj(req), r = rate(); let any = false;
    if ('price_c' in d) { const c = typeof d.price_c === 'string' && d.price_c.trim() ? Number(d.price_c) : d.price_c; if (typeof c !== 'number' || !(c >= 0 && c <= 200)) return bad(400, 'The price must be a number of cents per kWh between 0 and 200.'); r.price_c = c; r.updated = energySummary().since; r.edited = true; any = true; }
    if ('on' in d) { if (typeof d.on !== 'boolean') return bad(400, 'on must be true or false.'); r.enabled = d.on; any = true; }
    if ('count' in d) { if (!['work', 'all'].includes(d.count)) return bad(400, 'count must be work or all.'); r.count = d.count; any = true; }
    if (!any) return bad(400, 'Send price_c, on or count.');
    writeJson(cfgFile('electricity'), r); return json(200, energySummary());
  }
}

// ---- storage: what Northstar's folders hold (Manage) ----
async function size(dir) {   // links are not followed: one could point anywhere
  let bytes = 0, files = 0; const todo = [dir];
  while (todo.length) {
    let list; try { list = await fs.promises.readdir(todo.pop(), { withFileTypes: true }); } catch { continue; }
    for (const e of list) { const f = path.join(e.parentPath, e.name); if (e.isDirectory()) todo.push(f); else if (e.isFile()) try { bytes += (await fs.promises.stat(f)).size; files++; } catch {} }
  }
  return { bytes, files };
}
async function models(req, m, p) {
  if (m !== 'GET' || p !== '/gw/models') return notYet('Adding and changing models');
  const places = [['studio', 'Studio creations', DIRS.studio], ['chats', 'Chats', DIRS.chats], ['code', 'Code projects', DIRS.code], ['models', 'Chat and Code models', DIRS.models], ['image-models', 'Image models', DIRS.imageModels]];
  const storage = []; for (const [key, label, dir] of places) storage.push({ key, label, path: dir, ...await size(dir) });
  return json(200, { llm: { dir: DIRS.models, files: [] }, image: { dir: DIRS.imageModels, folders: [], files: [] }, free: freeBytes(DIRS.models) ?? 0, downloads: [], hf_token: false, storage, engines: [] });
}
module.exports = { brand, pageConfig, model, setup, energy, energyBrief, models };
