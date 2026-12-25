// The new gateway's shared parts: folders, settings files, the log, answers, file sending, request bodies.
// Every other file here uses these. Runs on Bun (desktop/server/main.js says how to start it).
'use strict';
const fs = require('fs'), os = require('os'), path = require('path'), crypto = require('crypto');

// The Northstar folder: config/, logs/ and models/ live in it, and web/ (the page) sits beside this folder.
const ROOT = path.resolve(process.env.NORTHSTAR_ROOT || path.join(__dirname, '..'));
const WEB = path.join(__dirname, '..', 'web'), CONFIG = path.join(ROOT, 'config'), LOGS = path.join(ROOT, 'logs');
const PORT = /^\d{1,5}$/.test(process.env.NORTHSTAR_PORT || '') ? +process.env.NORTHSTAR_PORT : 1240;

const isObj = v => !!v && typeof v === 'object' && !Array.isArray(v);
const readJson = f => { try { return JSON.parse(fs.readFileSync(f, 'utf8').replace(/^\uFEFF/, '')); } catch { return null; } };
// Written beside the file, then swapped in: a crash halfway can't leave half a file.
function writeFile(f, data) { const t = `${f}.${crypto.randomBytes(4).toString('hex')}.tmp`; fs.mkdirSync(path.dirname(f), { recursive: true }); fs.writeFileSync(t, data, { mode: 0o600 }); fs.renameSync(t, f); }
const writeJson = (f, o) => writeFile(f, JSON.stringify(o, null, 2));
const cfgFile = name => path.join(CONFIG, name + '.json');

// Where the user's own things live: config/paths.json, the same file the Windows gateway reads.
const DIRS = (() => {
  const home = path.join(os.homedir(), 'Northstar'), own = readJson(cfgFile('paths')) || {};
  const at = (k, d) => path.resolve(typeof own[k] === 'string' && own[k] ? own[k] : path.join(home, d));
  return { code: at('code', 'Code'), studio: at('studio', 'Studio'), chats: at('chats', 'Chats'), models: path.join(ROOT, 'models'), imageModels: path.join(ROOT, 'image-models') };
})();
for (const d of [LOGS, CONFIG, DIRS.code, path.join(DIRS.studio, '.trash'), path.join(DIRS.studio, '.thumbs'), path.join(DIRS.chats, '.trash')]) fs.mkdirSync(d, { recursive: true, mode: 0o700 });

// config/northstar.json: read once, changed only through setCfg, which keeps every key it doesn't know.
let cfg = readJson(cfgFile('northstar')); if (!isObj(cfg)) cfg = {};
const getCfg = () => cfg;
function setCfg(changes) {
  const f = cfgFile('northstar'), now = fs.existsSync(f) ? readJson(f) : {};
  if (!isObj(now)) return "config/northstar.json can't be read, so nothing was saved. Fix or rename that file first.";
  cfg = { ...now, ...changes }; writeJson(f, cfg); return '';
}
const BODY_MAX = (Number(cfg.bodyMaxMb) > 0 ? Number(cfg.bodyMaxMb) : 64) * 1048576;

// Log: logs/gateway.log, kept in five files of 10 MB at most. Never write what someone typed.
const LOG = path.join(LOGS, 'gateway.log'); let logged = 0;
const two = n => String(n).padStart(2, '0');
const stamp = (d = new Date()) => `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}:${two(d.getMinutes())}:${two(d.getSeconds())}`;
function rotateLog() { try { if (fs.statSync(LOG).size < 10485760) return; for (let i = 4; i >= 1; i--) if (fs.existsSync(`${LOG}.${i}`)) fs.renameSync(`${LOG}.${i}`, `${LOG}.${i + 1}`); fs.renameSync(LOG, LOG + '.1'); } catch {} }
function log(msg) { try { fs.appendFileSync(LOG, `${stamp()} ${String(msg).replace(/[\r\n]+/g, ' ')}\n`); } catch {} if (++logged % 500 === 0) rotateLog(); }

// ---- answers ----
const json = (code, o) => new Response(JSON.stringify(o), { status: code, headers: { 'Content-Type': 'application/json; charset=utf-8', 'Cache-Control': 'no-store' } });
const bad = (code, error) => json(code, { error });
const notYet = what => bad(501, `${what} isn't in this version of Northstar yet.`);
const MIME = { html: 'text/html; charset=utf-8', png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', webp: 'image/webp', webmanifest: 'application/manifest+json', json: 'application/json', svg: 'image/svg+xml', ico: 'image/x-icon',
  js: 'text/javascript; charset=utf-8', css: 'text/css; charset=utf-8', webm: 'video/webm', mp4: 'video/mp4', avi: 'video/x-msvideo', mp3: 'audio/mpeg', wav: 'audio/wav', flac: 'audio/flac', ogg: 'audio/ogg', opus: 'audio/ogg' };
const sameTag = (req, tag) => (req.headers.get('if-none-match') || '').split(',').some(t => t.trim().replace(/^W\//, '') === tag);
// A file, with byte ranges (Safari plays no video or audio without them) and an ETag.
function sendFile(req, file, cache) {
  let st; try { st = fs.statSync(file); } catch { return bad(404, 'not found'); }
  if (!st.isFile()) return bad(404, 'not found');
  const len = st.size, tag = `"${Math.round(st.mtimeMs).toString(16)}-${len.toString(16)}"`, range = req.headers.get('range');
  const h = { 'Content-Type': MIME[path.extname(file).slice(1).toLowerCase()] || 'application/octet-stream', 'Cache-Control': cache, 'Accept-Ranges': 'bytes', ETag: tag };
  if (!range && sameTag(req, tag)) return new Response(null, { status: 304, headers: h });
  let from = 0, to = len - 1, code = 200; const m = /^bytes=(\d*)-(\d*)$/.exec(range || '');
  if (m && (m[1] || m[2])) {
    if (m[1]) { from = +m[1]; if (m[2]) to = Math.min(+m[2], len - 1); } else from = Math.max(0, len - m[2]);
    if (from > to) return new Response(null, { status: 416, headers: { 'Content-Range': `bytes */${len}` } });
    code = 206; h['Content-Range'] = `bytes ${from}-${to}/${len}`;
  }
  h['Content-Length'] = String(len ? to - from + 1 : 0);
  return new Response(req.method === 'HEAD' || !len ? null : Bun.file(file).slice(from, to + 1), { status: code, headers: h });
}

// ---- requests ----
class Refuse extends Error { constructor(code, msg) { super(msg); this.code = code; } }   // thrown in a route: becomes that answer
// The body, never more than the limit (config/northstar.json bodyMaxMb), whatever Content-Length says.
async function readBody(req) {
  const no = () => new Refuse(413, `That request is too big (${Math.round(BODY_MAX / 1048576)} MB at most).`);
  if (+(req.headers.get('content-length') || 0) > BODY_MAX) throw no();
  if (!req.body) return Buffer.alloc(0);
  const parts = []; let n = 0;
  for await (const p of req.body) { n += p.length; if (n > BODY_MAX) throw no(); parts.push(p); }
  return Buffer.concat(parts);
}
async function readObj(req) {
  const b = await readBody(req); if (!b.length) return {};
  let o; try { o = JSON.parse(b.toString('utf8')); } catch {}
  if (!isObj(o)) throw new Refuse(400, 'JSON object expected.');
  return o;
}
// A path inside a folder, or null: nothing with .. or a drive, no link anywhere on the way (it could point anywhere).
function inside(base, rel) {
  rel = String(rel); if (!rel || rel.includes('\0')) return null;
  const root = path.resolve(base), full = path.resolve(root, rel.replace(/^\/+/, m => '.' + m));
  if (!full.startsWith(root + path.sep)) return null;
  let cur = root;
  for (const part of full.slice(root.length + 1).split(path.sep)) {
    cur = path.join(cur, part);
    try { if (fs.lstatSync(cur).isSymbolicLink()) return null; } catch (e) { if (e.code !== 'ENOENT') return null; }
  }
  return full;
}
const unescape = s => { try { return decodeURIComponent(s); } catch { return null; } };
const freeBytes = dir => { for (let d = dir; ; d = path.dirname(d)) { try { const s = fs.statfsSync(d); return s.bavail * s.bsize; } catch { if (d === path.dirname(d)) return null; } } };
const newId = p => `${p}_${crypto.randomBytes(6).toString('hex')}`;
// To the trash, with the time of the delete on it: the 30 days count from there.
function toTrash(from, to) { fs.renameSync(from, to); const now = new Date(); try { fs.utimesSync(to, now, now); } catch {} }

module.exports = { ROOT, WEB, CONFIG, LOGS, LOG, PORT, DIRS, BODY_MAX, isObj, readJson, writeJson, writeFile, cfgFile, getCfg, setCfg, log, rotateLog, stamp, two, json, bad, notYet, sendFile, sameTag, Refuse, readBody, readObj, inside, unescape, freeBytes, newId, toTrash };
