// Northstar's new gateway, for Mac first: the program that serves the page and keeps chats, memory and the archive.
// It answers the same addresses as gateway.ps1 (the Windows gateway) and reads and writes the same files, and it has to
// pass the same test (tests/contract.js). Engines (Chat's model, pictures, voice, Code) come in later steps: until then
// those addresses answer 501 with a plain sentence. Windows keeps gateway.ps1.
//   bun desktop/server/main.js        then open http://127.0.0.1:1240
// NORTHSTAR_ROOT = the Northstar folder (default: the folder above this one), NORTHSTAR_PORT = another port.
// It answers this computer only. Phone access is a later step, so a request through Tailscale is refused.
'use strict';
const fs = require('fs'), path = require('path'), crypto = require('crypto');
const base = require('./base.js'), { WEB, ROOT, PORT, LOG, json, bad, notYet, log, sendFile, sameTag, readObj, Refuse, getCfg } = base;
const chats = require('./chats.js'), memory = require('./memory.js'), gallery = require('./gallery.js'), settings = require('./settings.js');
const started = new Date();
let parked = false;   // the GPU was freed on purpose: pages then load no model by themselves

// ---- who may ask ----
// Only this computer's own names. A web page whose name was made to point here (DNS rebinding) carries its own name.
const HOST = /^(127\.0\.0\.1|localhost)(:\d+)?$/i;
function refused(req, m) {
  const host = req.headers.get('host') || '';
  if (!HOST.test(host)) return `Northstar only answers at this computer's own address. Open it at http://127.0.0.1:${PORT}.`;
  if ([...req.headers.keys()].some(k => k.startsWith('tailscale-'))) return "Opening Northstar from another device isn't in this version yet.";
  // Changes only from Northstar's own page: the page's Origin, at the very address this came in on. No Origin (a script, another program) is refused too.
  if (m !== 'GET' && m !== 'HEAD' && (req.headers.get('origin') || '').replace(/^http:\/\//i, '').toLowerCase() !== host.toLowerCase()) return 'cross-origin request refused';
  return '';
}

// ---- the page ----
// Every script and style link gets ?v=<hash of that file>; with the right hash it is cached for good, so an update shows at once.
const hash = (data, n) => crypto.createHash('sha256').update(data).digest('hex').slice(0, n), hashes = new Map();
function fileHash(f) { const s = fs.statSync(f), k = s.mtimeMs + '-' + s.size, h = hashes.get(f); if (h && h.k === k) return h.v; const v = hash(fs.readFileSync(f), 12); hashes.set(f, { k, v }); return v; }
function page(req) {
  const html = fs.readFileSync(path.join(WEB, 'index.html'), 'utf8').replace(/((?:href|src)=")\/([a-z0-9-]+\.(?:js|css))(?=")/g, (all, a, f) => fs.existsSync(path.join(WEB, f)) ? `${all}?v=${fileHash(path.join(WEB, f))}` : all);
  const tag = `"${hash(html, 16)}"`, h = { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-cache', ETag: tag };
  return sameTag(req, tag) ? new Response(null, { status: 304, headers: h }) : new Response(html, { headers: h });
}
function webFile(req, p, url) {
  if (p === '/' || p === '/index.html') return page(req);
  const f = path.join(WEB, p.slice(1));
  if (/^\/[a-z0-9-]+\.(js|css)$/.test(p) && fs.existsSync(f)) return sendFile(req, f, url.searchParams.get('v') === fileHash(f) ? 'public, max-age=31536000, immutable' : 'no-cache');
  if (/^\/(apple-touch-icon\.png|icon-\d+\.png|favicon\.ico|icon\.svg)$/.test(p)) return sendFile(req, f, 'public, max-age=86400');
  if (p === '/manifest.webmanifest') { const b = settings.brand(), r = json(200, { ...JSON.parse(fs.readFileSync(f, 'utf8')), name: b.appName + ' Studio', short_name: b.shortName }); r.headers.set('Content-Type', 'application/manifest+json'); r.headers.set('Cache-Control', 'no-cache'); return r; }
  return bad(404, 'not found');
}

// ---- what runs (nothing yet) ----
const INSTALLED = { edit: false, video: false, upscale: false, voice: false, speech: false, music: false, voice_model: false, music_model: false, code: false, clip: false, clip_model: false, cad: false, mesh: false };
function status() {
  const chat = settings.model('chat'), code = settings.model('code');
  return { engine: 'off', ready: false, profile: null, profile_label: null, image: 'off', llm: false, code: false, talk: false, talk_ready: false, speech: 'off', speech_error: '', ws: false, code_id: '', code_loaded: false,
    chat_model: chat.name, code_model: code.name, same_model: chat.gguf === code.gguf, llm_engine: 'llama', busy: 0, switching: null, pending: 0, tasks: 0, saved: gallery.items.length, cost: settings.energyBrief(), answering: 0,
    installed: INSTALLED, clip: null, downloads: 0, running: [], parked, agent_job: null };
}
function health() {
  let errs = []; try { const since = base.stamp(new Date(Date.now() - 864e5)); errs = fs.readFileSync(LOG, 'utf8').split('\n').filter(l => l.slice(0, 19) >= since && /error|failed/i.test(l)); } catch {}
  const free = Math.round((base.freeBytes(ROOT) ?? 0) / 2 ** 30 * 10) / 10, problems = [];
  if (errs.length > 20) problems.push(`${errs.length} errors in the gateway log in the last 24 hours`);
  if (free < 30) problems.push(`only ${free} GB free on the Northstar drive`);
  return { status: problems.length ? 'warn' : 'ok', problems, deployed: '', started: base.stamp(started), uptime_h: Math.round((Date.now() - started) / 36e4) / 10, disk_free_gb: free, errors_24h: errs.length, last_errors: errs.slice(-8), folders: {}, strays: [], logs: {}, checked: base.stamp() };
}
// The engine addresses, answered as the Windows gateway does when nothing is installed.
async function engines(req, m, p) {
  if (m === 'POST' && p === '/gw/use') {
    const d = await readObj(req); if (!['image', 'voice', 'music', 'llm', 'code', 'talk', 'freefall'].includes(d.engine)) return bad(400, 'unknown engine');
    return d.engine === 'image' ? bad(400, 'unknown profile') : notYet('Running a model');
  }
  if (m === 'POST' && p === '/gw/unload') { parked = true; return json(200, { ok: true, off: true }); }
  const needs = { '/gw/voice/tts': 'needs-voice-engine', '/gw/music': 'needs-music-engine', '/gw/talk/stt': 'needs-speech', '/gw/talk/say': 'needs-speech' }[p]; if (m === 'POST' && needs) return bad(409, needs);
  if (m === 'POST' && p === '/gw/upscale') { const d = await readObj(req); return gallery.items.some(e => e.id === d.id) ? notYet('Upscaling') : bad(404, 'image not found'); }
  if (p.startsWith('/gw/task/')) return bad(404, 'unknown task');
}
const off = {   // small things the page asks for at start: switched off, nothing set up
  '/gw/notify': () => ({ on: false, server: 'https://ntfy.sh', topic: '', details: false, detailsSet: false, quiet: { on: false, from: '22:00', to: '07:00' }, types: {}, labels: {}, coming: [], error: '', click: false }),
  '/gw/voice-control': () => ({ key: false, phoneCheck: true, thinking: false, model: '', loaded: false, computers: [] }),
  '/gw/code/projects': () => ({ root: base.DIRS.code, port: 4096, localPort: 4097, projects: [] }),
};

async function route(req, m, p, url) {
  const at = (...a) => a.some(x => p === x || p.startsWith(x + '/'));
  if (!p.startsWith('/gw/')) return m === 'GET' || m === 'HEAD' ? webFile(req, p, url) : bad(404, 'not found');
  if (m === 'GET' && p === '/gw/ui.js') return new Response(`window.NORTHSTAR_UI = ${JSON.stringify(settings.pageConfig())};`, { headers: { 'Content-Type': 'text/javascript; charset=utf-8', 'Cache-Control': 'no-store' } });
  if (m === 'GET' && p === '/gw/whoami') return json(200, { who: 'owner', login: '', limited: false });
  if (m === 'GET' && p === '/gw/status') return json(200, status());
  if (m === 'GET' && p === '/gw/health') return json(200, health());
  if (m === 'GET' && off[p]) return json(200, off[p]());
  const by = at('/gw/chats') ? chats : at('/gw/memory') ? memory : at('/gw/gallery', '/gw/file', '/gw/delete', '/gw/restore') ? gallery : at('/gw/setup') ? settings.setup : at('/gw/energy') ? settings.energy : at('/gw/models') ? settings.models : engines;
  return await by(req, m, p, url) || (by === engines ? notYet('This part') : bad(404, 'not found'));
}
const server = Bun.serve({
  hostname: '127.0.0.1', port: PORT, idleTimeout: 120, maxRequestBodySize: base.BODY_MAX + 1048576,   // base.js answers first, with a sentence
  async fetch(req) {
    const m = req.method, url = new URL(req.url), p = url.pathname; let r;
    try { const no = refused(req, m); if (no) { log(`refused ${m} ${p}`); r = bad(403, no); } else r = await route(req, m, p, url); }
    catch (e) { if (e instanceof Refuse) r = bad(e.code, e.message); else { log(`error on ${m} ${p}: ${e && e.stack || e}`); r = bad(500, 'Something went wrong in Northstar. The details are in logs/gateway.log.'); } }
    // No other site may show these pages in a frame, links out send no address of this computer, and no type guessing.
    r.headers.set('X-Frame-Options', 'SAMEORIGIN'); r.headers.set('Referrer-Policy', 'same-origin'); r.headers.set('X-Content-Type-Options', 'nosniff'); return r;
  },
});
const tidy = () => { try { gallery.prune(); base.rotateLog(); } catch (e) { log(`trash error: ${e}`); } };
tidy(); setInterval(tidy, 864e5);
log(`gateway listening on ${server.port} (${gallery.items.length} saved items)`);
console.log(`Northstar is at http://127.0.0.1:${server.port}`);
for (const s of ['SIGINT', 'SIGTERM']) process.on(s, () => { server.stop(true); process.exit(0); });
