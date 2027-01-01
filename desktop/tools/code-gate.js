// Northstar Code gate: sits in front of OpenCode (127.0.0.1:4096). Two ways in:
//   - at this PC: the page at http://127.0.0.1:1240 frames http://127.0.0.1:4097 directly (no Tailscale needed)
//   - from your tailnet (optional): tailscale serve https://<publicHost>:8443 -> 127.0.0.1:4097
// The Northstar page signs in with its own form (POST /__northstar/signin); the gate checks your login
// (secrets\opencode-username.txt, opencode-password.txt), sets an HttpOnly cookie, and adds OpenCode's Basic auth
// itself with OpenCode's server key (secrets\opencode-server-key.txt, new at each start). The two are kept apart:
// the agent's own process holds the server key, so it must never be your password.
// It never sends WWW-Authenticate, so the browser never shows its own password prompt.
// Runs on Bun (Northstar starts it with OpenCode's own binary and BUN_BE_BUN=1). Never logs passwords.
const fs = require('fs'), path = require('path'), crypto = require('crypto'), zlib = require('zlib');
const ROOT = process.env.NORTHSTAR_ROOT || path.join(__dirname, '..');   // the Northstar folder (mode.ps1 sets it)
const SECRETS = path.join(ROOT, 'secrets');
const PORT = +(process.env.NORTHSTAR_GATE_PORT || 4097);
const UP = process.env.NORTHSTAR_GATE_UPSTREAM || 'http://127.0.0.1:4096';
const SECURE = process.env.NORTHSTAR_GATE_INSECURE ? '' : '; Secure';
// The gateway's port (gateway.ps1 $Port): at this PC the page comes from http://127.0.0.1:<it>, and only that page may sign in.
const GW_PORT = /^\d{1,5}$/.test(process.env.NORTHSTAR_GATEWAY_PORT || '') ? +process.env.NORTHSTAR_GATEWAY_PORT : 1240;
const COOKIE = 'northstar_code', MAX_AGE = 30 * 24 * 3600;
const STORE = path.join(SECRETS, 'code-gate-sessions.txt');   // sha256 of each token + expiry, never the token itself
// Hide OpenCode's tab strip (it lists chats from every project); Northstar's own Projects page replaces it.
// frame.js tells the Northstar page (same host, port 443) which chat is open, so re-entering a project reopens it.
// Safe areas: OpenCode pads its layout with env(safe-area-inset-top/bottom) (an inline style, viewport-fit=cover).
// iOS Safari gives an iframe the whole screen's insets even though Northstar's frame sits between its own top bar and
// tab bar, so on an iPhone the workspace showed empty bands above and below OpenCode. frame.js marks the page
// html.northstar-framed only when it is inside Northstar's frame, and only then is that padding removed (Northstar's own page
// already handles the safe areas). If OpenCode stops using that inline style, the rule matches nothing.
// The chooser's circle and check mark (frameModels), and the note a separate tab shows.
const MODEL_CSS = 'html[data-ns-model="loading"] [data-action="composer-model"]::after,html[data-ns-model="ready"] [data-action="composer-model"]::after{content:"";flex:none;box-sizing:border-box;margin-left:7px;color:#8b8b93}' +
  'html[data-ns-model="loading"] [data-action="composer-model"]::after{width:12px;height:12px;border:2px solid rgba(139,139,147,.35);border-top-color:#8b8b93;border-radius:50%;animation:ns-spin .8s linear infinite}' +
  'html[data-ns-model="ready"] [data-action="composer-model"]::after{width:10px;height:6px;border-left:2px solid;border-bottom:2px solid;transform:translateY(-2px) rotate(-45deg)}@keyframes ns-spin{to{transform:rotate(1turn)}}' +
  '#northstar-note{position:fixed;left:50%;bottom:140px;transform:translateX(-50%);z-index:9999;max-width:90vw;padding:10px 14px;border-radius:10px;background:#1b1b22;color:#eee;font:13px/1.4 system-ui}';
const INJECT = sizes => '<style id="northstar-gate">header[data-slot="titlebar-v2"]{display:none!important}html.northstar-framed [style*="safe-area-inset"]{padding-top:0!important;padding-bottom:0!important}' + MODEL_CSS + '</style>' +
  `<script src="/__northstar/frame.js" data-sizes='${JSON.stringify(sizes).replace(/&/g, '&amp;').replace(/'/g, '&#39;')}'></script>`;
// Loading progress for Northstar's loading screen (oc-load messages): the gate puts the byte size of each file the page
// preloads on the script tag (data-sizes), and frame.js counts the ones the browser has finished (cached ones count too).
// Then 'start' when the page has loaded, files fetched after that (the chat view's own) as 'more', and 'ready' once the
// message box is on screen (or 8 s after load, so the screen never sticks). The message box is looked for from the start,
// not only after load: on a slow link OpenCode shows it seconds before its last files (and so 'load') arrive.
const FRAME_JS = `(function(){if(parent===window)return;document.documentElement.classList.add('northstar-framed');var o=home,last='';
function tell(){var p=location.pathname;if(p===last)return;last=p;try{parent.postMessage({northstar:'oc-loc',path:p},o)}catch(e){}}
['pushState','replaceState'].forEach(function(k){var f=history[k];history[k]=function(){var r=f.apply(this,arguments);tell();return r}});
addEventListener('popstate',tell);setInterval(tell,1000);tell();
var sz={},tot=0,got=0,more=0,seen={},ph='files',done=0,t0=0;try{sz=JSON.parse(document.currentScript.getAttribute('data-sizes')||'{}')}catch(e){}
for(var k in sz)tot+=sz[k];
function say(){try{parent.postMessage({northstar:'oc-load',phase:ph,got:got,total:tot,more:more},o)}catch(e){}}
function add(en){var p;try{p=new URL(en.name).pathname}catch(e){return}if(seen[p])return;seen[p]=1;if(p in sz)got+=sz[p];else if(ph!=='files')more++}
try{new PerformanceObserver(function(l){l.getEntries().forEach(add);if(!done)say()}).observe({type:'resource',buffered:true})}catch(e){}
function ready(){return document.querySelector('[contenteditable="true"],textarea')}
function end(){if(done)return;done=1;ph='ready';say()}
addEventListener('load',function(){if(done)return;ph='start';t0=Date.now();say()});
(function chk(){if(done)return;if(ready()||(t0&&Date.now()-t0>8000))return end();setTimeout(chk,150)})();
say()})();`;

// OpenCode's own model chooser. It lists every downloaded model (opencode.json, mode.ps1 Get-OcModels), but the desktop
// runs one at a time and llama-server answers under any name, so picking one here did nothing by itself and a message
// could be answered by another model than the one shown. This runs in OpenCode's page, inside Northstar's frame:
//   - a pick, or a message for a model that isn't loaded, is told to the Northstar page (oc-model), which loads it;
//   - the message waits here until that model runs. If the load is called off, OpenCode gets an error and says so;
//   - a small grey circle beside the chooser while the shown model loads, then a grey check mark (CSS on <html data-ns-model>);
//   - a chat whose model was renamed or deleted moves to Code's current one.
// Opened in a tab of its own there is no Northstar page to load anything: a message for another model is refused.
function frameModels(home) {
  home = home || location.protocol + '//' + location.hostname;   // the Northstar page around this frame (frameJs below)
  const framed = parent !== window, plain = window.fetch.bind(window);
  const picked = {};   // chat id -> the model its next message uses, as OpenCode last set it
  let st = null, waits = [], tapped = 0, fixed = '', refused = '';
  const tell = o => { try { parent.postMessage(Object.assign({ northstar: 'oc-model' }, o), home); } catch {} };
  const get = p => plain(p).then(r => r.json()).then(j => j.data);
  const runs = id => st && st.state === 'ready' && (!id || id === st.id);
  const busy = () => get('/api/session/active').then(a => Object.keys(a || {}).length > 0, () => false);
  const shown = () => { const b = document.querySelector('[data-action="composer-model"] bdi:last-of-type'); return b ? b.textContent.trim() : ''; };
  const mark = () => { const on = st && st.name && shown() === st.name ? st.state : ''; if (document.documentElement.dataset.nsModel !== on) document.documentElement.dataset.nsModel = on; };
  async function need(id) {
    if (!framed) {
      const d = await get('/api/model/default').catch(() => null);
      if (id && d && d.id && d.id !== id) { alertBar('This tab can only use ' + d.name + '. Open this chat in Northstar to switch models.'); throw 0; }
      return;
    }
    if (!st || runs(id)) return;   // no Northstar page listening: leave OpenCode alone
    const b = await busy();
    return new Promise((ok, no) => { waits.push({ id, ok, no }); tell({ id, held: true, busy: b }); });
  }
  function alertBar(text) {
    let b = document.getElementById('northstar-note');
    if (!b) { b = document.createElement('div'); b.id = 'northstar-note'; b.setAttribute('role', 'alert'); document.body.append(b); }
    b.textContent = text; clearTimeout(b.t); b.t = setTimeout(() => b.remove(), 8000);
  }
  window.fetch = async function (input, init) {
    const args = arguments;
    let m = null, text = '';
    try {
      const url = new URL(input instanceof Request ? input.url : input, location.href), how = (init && init.method) || (input instanceof Request ? input.method : 'GET');
      m = how === 'POST' && url.origin === location.origin && /^\/api\/session\/(ses_?[A-Za-z0-9]+)\/(model|prompt|command|compact)$/.exec(url.pathname);
      if (m) text = init && typeof init.body === 'string' ? init.body : input instanceof Request ? await input.clone().text() : '';
    } catch { m = null; }
    if (!m) return plain(...args);
    let j = {}; try { j = JSON.parse(text); } catch {}
    if (m[2] === 'model') { if (j.model) picked[m[1]] = j.model.id; return plain(...args); }
    // OpenCode sends a refused message a second time by itself: don't ask for the model again.
    try { if (j.id && j.id === refused) throw 0; await need((j.metadata && j.metadata.model && j.metadata.model.modelID) || picked[m[1]] || ''); }
    catch { refused = j.id; return new Response(JSON.stringify({ _tag: 'InvalidRequestError', message: 'Not sent: the model was not loaded.' }), { status: 400, headers: { 'content-type': 'application/json' } }); }
    return plain(...args);
  };
  // The chat's own model is gone (renamed or deleted file, or a chat from before models had ids).
  async function fixChat() {
    const c = /\/session\/(ses_?[A-Za-z0-9]+)/.exec(location.pathname), id = c && c[1];
    if (!id || !st || !st.id || fixed === id + st.id) return;
    fixed = id + st.id;
    try {
      const [s, list] = await Promise.all([get('/api/session/' + id), get('/api/model')]), has = x => list.some(y => y.id === x);
      if (s.model && s.model.providerID === 'northstar' && !has(s.model.id) && has(st.id))
        await plain('/api/session/' + id + '/model', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ model: { id: st.id, providerID: 'northstar' } }) });
    } catch { fixed = ''; }
  }
  if (!framed) return;
  // OpenCode saves a pick as the first "recent" model. It also writes that list on its own, so only right after a tap or key.
  for (const e of ['pointerdown', 'keydown']) addEventListener(e, () => { tapped = Date.now(); }, true);
  const save = Storage.prototype.setItem;
  Storage.prototype.setItem = function (k, v) {
    save.apply(this, arguments);
    if (k !== 'opencode.global.dat:model' || Date.now() - tapped > 1500) return;
    let r; try { r = JSON.parse(v).recent[0]; } catch { return; }
    if (r && r.providerID === 'northstar' && !runs(r.modelID)) busy().then(b => tell({ id: r.modelID, busy: b }));
  };
  addEventListener('message', e => {
    if (e.source !== parent || e.origin !== home || !e.data || e.data.northstar !== 'model') return;
    if (e.data.cancel) { for (const w of waits.splice(0)) w.no(0); return; }
    st = e.data; mark(); fixChat();
    waits = waits.filter(w => !runs(w.id) || w.ok());
  });
  setInterval(() => { mark(); fixChat(); }, 400);
  tell({ hello: true });
}

const read = f => { try { return fs.readFileSync(path.join(SECRETS, f), 'utf8').trim(); } catch { return ''; } };
const login = () => ({ user: read('opencode-username.txt') || 'opencode', pass: read('opencode-password.txt') });
const basic = () => 'Basic ' + Buffer.from(`opencode:${read('opencode-server-key.txt')}`).toString('base64');
const sha = s => crypto.createHash('sha256').update(s).digest('hex');
const same = (a, b) => { const x = Buffer.from(sha(a)), y = Buffer.from(sha(b)); return crypto.timingSafeEqual(x, y); };

let sessions = new Map();   // hash -> expiry (ms)
try { for (const line of fs.readFileSync(STORE, 'utf8').split(/\r?\n/)) { const [h, e] = line.split(' '); if (h && +e > Date.now()) sessions.set(h, +e); } } catch {}
const save = () => { try { fs.writeFileSync(STORE, [...sessions].map(([h, e]) => `${h} ${e}`).join('\n')); } catch {} };
function tokenOf(req) {
  const m = (req.headers.get('cookie') || '').match(new RegExp('(?:^|;\\s*)' + COOKIE + '=([a-f0-9]{64})'));
  return m ? m[1] : null;
}
function signedIn(req) { const t = tokenOf(req); if (!t) return false; const e = sessions.get(sha(t)); return !!e && e > Date.now(); }

// At this PC: the browser came straight to 127.0.0.1:4097 over plain http (Host is this PC's own name). Through
// tailscale serve the Host is the tailnet name and the request says it arrived over https. A browser can't set Host.
const LOOPBACK = /^(127\.0\.0\.1|localhost)$/i;
const hostOf = req => (req.headers.get('host') || '').trim().toLowerCase();
const hostName = h => h.replace(/:\d+$/, '');
function local(req) { return LOOPBACK.test(hostName(hostOf(req))) && (req.headers.get('x-forwarded-proto') || '').toLowerCase() !== 'https'; }
// The only page that may sign in at this PC: Northstar's own, http://<same name>:<gateway port>. Another app on this
// PC (localhost on some other port, like a dev server the agent started) is a different origin and is refused.
const pageOrigin = req => `http://${hostName(hostOf(req))}:${GW_PORT}`;
// The workspace's own origin at this PC. Every other page is same-site on 127.0.0.1 (cookies ignore ports), so its
// requests would carry the sign-in cookie: anything with another Origin (fetch, form, WebSocket) is refused.
const selfOrigin = req => `http://${hostOf(req)}`;
function foreign(req) { const o = req.headers.get('origin'); return local(req) && o !== null && o !== selfOrigin(req); }
// Only Northstar's page may show the workspace in a frame at this PC (no other local page can put it under a fake button).
const FRAMING = req => `frame-ancestors 'self' ${pageOrigin(req)}`;
// The cookie is Secure over https (the tailnet). At this PC the page is plain http, where a browser refuses a Secure cookie.
const secureFor = req => local(req) ? '' : SECURE;

// Only Northstar's own page may call the sign-in endpoints. The expected host is the configured one
// (publicHost in config\northstar.json), not the request's own Host header: a local process or a DNS-rebinding
// page can set Host to match its own Origin and would pass a Host comparison. Without publicHost in the
// config there is no configured host to compare against, so the old same-host check applies.
// config\northstar.json, read on each request (small), so a change needs no restart. {} if missing or unreadable.
function config() {
  try {
    // Strip a UTF-8 BOM if present: PowerShell's ReadAllText (how the gateway reads this file) drops it silently,
    // but JSON.parse does not, and a config saved with a BOM must still work.
    const c = JSON.parse(fs.readFileSync(path.join(ROOT, 'config', 'northstar.json'), 'utf8').replace(/^\uFEFF/, ''));
    return c && typeof c === 'object' ? c : {};
  } catch { return {}; }
}
function expectedHost() {
  return String(config().publicHost || '').trim().replace(/^https?:\/\//i, '').split('/')[0].split(':')[0].toLowerCase();
}
// Who may use Code through the tailnet: the same rule as the gateway's (gw\agentguard.ps1 Test-Access). tailscale serve
// adds Tailscale-User-Login and removes any copy a client sent; a tagged device has none. By default only this PC's own
// tailnet account gets in (the gateway writes it to config\tailnet-owner.txt from `tailscale status`); allowedTailnetUsers
// in config\northstar.json adds accounts, and ["*"] lets in every account your tailnet lets reach this PC (as before
// 2026-12-25). At this PC (local) nobody comes through tailscale serve, so none of this applies there, as in the gateway.
function tailnetOwner() {
  try { return fs.readFileSync(path.join(ROOT, 'config', 'tailnet-owner.txt'), 'utf8').replace(/^\uFEFF/, '').trim().toLowerCase(); } catch { return ''; }
}
function tailnetRefused(req) {
  if (local(req)) return '';
  const l = config().allowedTailnetUsers;
  const allow = (Array.isArray(l) ? l : l ? [l] : []).map(x => String(x).trim().toLowerCase()).filter(Boolean);
  if (allow.includes('*')) return '';
  const login = (req.headers.get('tailscale-user-login') || '').trim().toLowerCase();
  if (!login) return 'a tailnet device with no account (a tagged device)';
  const owner = tailnetOwner();
  if ((owner && login === owner) || allow.includes(login)) return '';
  return owner ? `tailnet account ${login} is not this PC's owner and not in allowedTailnetUsers` : `tailnet account ${login}: this PC's own Tailscale account is not known yet, and the account is not in allowedTailnetUsers`;
}
const REFUSED = 'Only this computer\'s own Tailscale account may use Northstar through the tailnet. To let another account in, add it to allowedTailnetUsers in config\\northstar.json (or ["*"] for everyone on your tailnet).';
function allowedOrigin(req) {
  const o = req.headers.get('origin'); if (!o) return null;
  if (local(req)) return o === pageOrigin(req) ? o : null;
  try {
    const want = expectedHost();
    if (want) return new URL(o).hostname === want ? o : null;
    const host = (req.headers.get('host') || '').replace(/:\d+$/, '');
    return new URL(o).hostname === host ? o : null;
  } catch { return null; }
}
const cors = o => o ? { 'Access-Control-Allow-Origin': o, 'Access-Control-Allow-Credentials': 'true', 'Access-Control-Allow-Headers': 'content-type', 'Access-Control-Allow-Methods': 'GET, POST, OPTIONS', 'Vary': 'Origin' } : {};

// Wrong tries: each device's own, so nobody who tries in vain on another one keeps you out. At this PC all programs look the same to the gate.
const tries = new Map(), whoTries = req => local(req) ? 'here' : `${req.headers.get('tailscale-user-login') || ''} ${(req.headers.get('x-forwarded-for') || '').split(',').pop().trim()}`.slice(0, 200);
async function api(req, url) {
  const o = allowedOrigin(req), h = { ...cors(o), 'Cache-Control': 'no-store' };
  if (req.method === 'OPTIONS') return new Response(null, { status: o ? 204 : 403, headers: h });
  if (url.pathname === '/__northstar/check') return new Response(null, { status: signedIn(req) ? 204 : 401, headers: h });
  if (req.method !== 'POST' || !o) return new Response(null, { status: 403, headers: h });
  if (url.pathname === '/__northstar/signout') {
    const t = tokenOf(req); if (t) { sessions.delete(sha(t)); save(); }
    return new Response(null, { status: 204, headers: { ...h, 'Set-Cookie': `${COOKIE}=; Path=/; Max-Age=0; HttpOnly; SameSite=Lax${secureFor(req)}` } });
  }
  if (url.pathname !== '/__northstar/signin') return new Response(null, { status: 404, headers: h });
  const w = whoTries(req), t0 = tries.get(w) || { n: 0, until: 0 };
  if (Date.now() < t0.until) return Response.json({ error: 'Too many tries. Wait a minute.' }, { status: 429, headers: h });
  let body = {}; try { body = await req.json(); } catch {}
  const l = login(), ok = !!l.pass && same(String(body.username || ''), l.user) & same(String(body.password || ''), l.pass);
  if (!ok) {
    tries.delete(w); tries.set(w, t0.n >= 4 ? { n: 0, until: Date.now() + 60000 } : { n: t0.n + 1, until: 0 });
    if (tries.size > 200) tries.delete(tries.keys().next().value);   // the oldest
    await Bun.sleep(400);
    return Response.json({ error: 'Wrong username or password.' }, { status: 401, headers: h });
  }
  tries.delete(w);
  const t = crypto.randomBytes(32).toString('hex');
  for (const [k, e] of sessions) if (e < Date.now()) sessions.delete(k);
  sessions.set(sha(t), Date.now() + MAX_AGE * 1000); save();
  return new Response(null, { status: 204, headers: { ...h, 'Set-Cookie': `${COOKIE}=${t}; Path=/; Max-Age=${MAX_AGE}; HttpOnly; SameSite=Lax${secureFor(req)}` } });
}

const LOCKED = '<!doctype html><meta charset="utf-8"><title>Sign in</title><body style="margin:0;display:grid;place-items:center;height:100vh;background:#07070a;color:#9a97a3;font:14px system-ui">Sign in from Northstar to open the workspace.</body>';

// Compression: OpenCode's page is about 4 MB of files, 1 MB compressed. The gate used to ask OpenCode for uncompressed
// files (so it could edit the page), which made the workspace's first load 4x slower over a slow link (a phone on the
// Tailscale relay). Now the browser's own encodings go through (only ones the gate can unpack again for the page itself),
// files stream back compressed as they are, and only the small HTML page is unpacked to add the gate's lines.
const UNPACK = { br: b => zlib.brotliDecompressSync(b), gzip: b => zlib.gunzipSync(b), deflate: b => zlib.inflateSync(b) };
const encodings = req => (req.headers.get('accept-encoding') || '').split(',').map(s => s.trim().split(';')[0].toLowerCase()).filter(e => e in UNPACK).join(', ') || 'identity';
function unpack(buf, enc) { enc = (enc || '').toLowerCase(); return enc && enc !== 'identity' ? UNPACK[enc](buf) : buf; }
// Byte size of each file the page preloads, as the browser will receive it (OpenCode's file names carry a hash of their
// content, so a size never changes): measured on the first page load after a start or an OpenCode update, then kept.
const sizeCache = new Map();
async function preloadSizes(html, enc) {
  const files = [...new Set([...html.matchAll(/(?:src|href)="(\/[^"?#]+\.(?:js|css))"/g)].map(m => m[1]))];
  const out = {};
  await Promise.all(files.map(async f => {
    const k = enc + ' ' + f;
    if (!sizeCache.has(k)) {
      try { const r = await fetch(UP + f, { headers: { authorization: basic(), 'accept-encoding': enc }, decompress: false }); if (r.ok) sizeCache.set(k, (await r.arrayBuffer()).byteLength); } catch {}
    }
    if (sizeCache.has(k)) out[f] = sizeCache.get(k);
  }));
  return out;
}

function upstreamHeaders(req) {
  const h = new Headers(req.headers);
  h.set('authorization', basic()); h.set('accept-encoding', encodings(req));
  // Keep Northstar's cookies away from OpenCode: this gate's own, and the one of Northstar's sign-in (a browser sends a cookie to every port).
  const c = (h.get('cookie') || '').split(/;\s*/).filter(x => x && !x.startsWith(COOKIE + '=') && !/^(__Host-)?northstar-login=/.test(x)).join('; ');
  c ? h.set('cookie', c) : h.delete('cookie');
  h.delete('host');
  return h;
}

// frame.js and the model chooser tell the Northstar page around them (home): over https (the tailnet) it is
// https://<same name> on 443; at this PC it is http://<same name>:<gateway port>.
const frameJs = () => `(function(){var home=location.protocol==='https:'?'https://'+location.hostname:'http://'+location.hostname+':${GW_PORT}';\n` +
  FRAME_JS + '\n(' + frameModels + ')(home);})();';

Bun.serve({
  hostname: '127.0.0.1', port: PORT, idleTimeout: 0,
  async fetch(req, server) {
    const url = new URL(req.url);
    if (url.pathname === '/__northstar/frame.js') return new Response(frameJs(), { headers: { 'Content-Type': 'text/javascript; charset=utf-8', 'Cache-Control': 'no-cache' } });
    const no = tailnetRefused(req);
    if (no) {
      console.log(`refused ${req.method} ${url.pathname}: ${no.replace(/[^\w@.:() -]/g, '?')}`);
      return Response.json({ error: REFUSED }, { status: 403, headers: { ...cors(allowedOrigin(req)), 'Cache-Control': 'no-store' } });
    }
    if (url.pathname.startsWith('/__northstar/')) return api(req, url);
    if (foreign(req)) return new Response('Only the Northstar page can use the workspace.', { status: 403, headers: { 'Cache-Control': 'no-store' } });
    const frameH = local(req) ? { 'Content-Security-Policy': FRAMING(req) } : {};
    if (!signedIn(req)) return new Response(LOCKED, { status: 401, headers: { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store', ...frameH } });
    const target = UP + url.pathname + url.search;
    if ((req.headers.get('upgrade') || '').toLowerCase() === 'websocket') {
      const proto = req.headers.get('sec-websocket-protocol');
      return server.upgrade(req, { data: { target: target.replace(/^http/, 'ws'), proto } }) ? undefined : new Response('upgrade failed', { status: 400 });
    }
    let res;
    try {
      res = await fetch(target, { method: req.method, headers: upstreamHeaders(req), body: ['GET', 'HEAD'].includes(req.method) ? undefined : req.body, redirect: 'manual', duplex: 'half', decompress: false });
    } catch { return new Response('The workspace is not running.', { status: 502 }); }
    const h = new Headers(res.headers); h.delete('www-authenticate');
    if (frameH['Content-Security-Policy']) h.append('Content-Security-Policy', frameH['Content-Security-Policy']);
    if ((h.get('content-type') || '').startsWith('text/html') && req.method === 'GET') {
      let html;
      try { html = new TextDecoder().decode(unpack(Buffer.from(await res.arrayBuffer()), h.get('content-encoding'))); }
      catch { return new Response('The workspace sent a page the gate could not read.', { status: 502 }); }
      html = html.replace('</head>', INJECT(await preloadSizes(html, encodings(req))) + '</head>');
      h.delete('content-encoding'); h.delete('content-length');
      return new Response(html, { status: res.status, headers: h });
    }
    return new Response(res.body, { status: res.status, headers: h });
  },
  websocket: {
    open(ws) {
      const q = ws.data.q = [];
      const up = ws.data.up = new WebSocket(ws.data.target, { headers: { authorization: basic() }, protocols: ws.data.proto ? ws.data.proto.split(/,\s*/) : undefined });
      up.binaryType = 'arraybuffer';
      up.onopen = () => { for (const m of q.splice(0)) up.send(m); };
      up.onmessage = e => ws.send(e.data);
      up.onclose = e => { try { ws.close(e.code === 1005 ? 1000 : e.code, e.reason); } catch {} };
      up.onerror = () => { try { ws.close(1011); } catch {} };
    },
    message(ws, m) { const up = ws.data.up; up.readyState === 1 ? up.send(m) : ws.data.q.push(m); },
    close(ws) { try { ws.data.up.close(); } catch {} },
  },
});
console.log(`Northstar Code gate on 127.0.0.1:${PORT} -> ${UP}`);
