// Code at this PC without Tailscale: the REAL sign-in gate (desktop\tools\code-gate.js, on Bun) in front of a fake
// OpenCode, reached the two ways it can be: straight from the page at http://127.0.0.1:<gateway port>, and through
// tailscale serve (Host = the tailnet name, X-Forwarded-Proto: https). No desktop, no GPU, no browser:
//   node tests\code_gate_local_test.js   (needs Bun: on PATH, set BUN, npm i bun in NODE_PATH, or run this on Bun)
// Checks: at this PC only Northstar's own page may sign in, the cookie works over plain http (not Secure), no other
// page on this PC can use the workspace with that cookie (fetch, form or WebSocket), only Northstar's page may frame
// it, and frame.js talks to the right page; on the tailnet everything stays as it was (Secure cookie, publicHost check),
// and allowedTailnetUsers (the gateway's list) is checked by the gate too.
const fs = require('fs'), os = require('os'), path = require('path'), http = require('http'), crypto = require('crypto'), vm = require('vm');
const { spawn, execFileSync } = require('child_process');
const GATE = path.join(__dirname, '..', 'desktop', 'tools', 'code-gate.js');
const which = c => { try { return execFileSync(process.platform === 'win32' ? 'where' : 'which', [c], { encoding: 'utf8' }).split(/\r?\n/)[0].trim(); } catch { return ''; } };
const BUN = process.env.BUN || (process.versions.bun && process.execPath) ||
  [process.env.NODE_PATH && path.join(process.env.NODE_PATH, 'bun', 'bin', 'bun.exe'), process.env.NODE_PATH && path.join(process.env.NODE_PATH, 'bun', 'bin', 'bun')].find(f => f && fs.existsSync(f)) || which('bun') ||
  (process.env.NORTHSTAR_GATE_EXE && fs.existsSync(process.env.NORTHSTAR_GATE_EXE) ? process.env.NORTHSTAR_GATE_EXE : '');   // the desktop's gate binary (Bun when BUN_BE_BUN=1; tests\run.ps1 sets it)
if (!BUN) { console.log('skipped: Bun not found (cd %TEMP%\\northstar-e2e && npm i bun, or set BUN)'); process.exit(3); }

const KEY = crypto.randomBytes(16).toString('hex'), USER = 'tester', PASS = crypto.randomBytes(12).toString('hex');
const TAILNET = 'northstar.test';
let cookies = [], hits = [];   // what reached the fake OpenCode
const upstream = http.createServer((req, res) => {
  if (req.headers.authorization !== 'Basic ' + Buffer.from('opencode:' + KEY).toString('base64')) { res.writeHead(401); return res.end(); }
  hits.push(req.method + ' ' + req.url); cookies.push(req.headers.cookie || '');
  if (req.url.startsWith('/api/')) { res.writeHead(200, { 'content-type': 'application/json' }); return res.end('{"ok":true}'); }
  res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' }); res.end('<!doctype html><html><head><title>OpenCode</title></head><body>app</body></html>');
});
const listen = s => new Promise(r => s.listen(0, '127.0.0.1', () => r(s.address().port)));
const freePort = () => new Promise(r => { const s = http.createServer(); s.listen(0, '127.0.0.1', () => { const p = s.address().port; s.close(() => r(p)); }); });
const hreq = (port, p, { method = 'GET', headers = {}, body } = {}) => new Promise((ok, bad) => {
  const r = http.request({ host: '127.0.0.1', port, path: p, method, headers }, res => { const c = []; res.on('data', d => c.push(d)); res.on('end', () => ok({ status: res.statusCode, headers: res.headers, body: Buffer.concat(c).toString() })); });
  r.on('upgrade', (res, sock) => { sock.destroy(); ok({ status: res.statusCode, headers: res.headers, body: '' }); });   // a live connection let through
  r.setTimeout(10000, () => r.destroy(new Error('no answer in 10 s: ' + method + ' ' + p)));   // a request let through by mistake must fail, not hang
  r.on('error', bad); if (body) r.write(body); r.end();
});

(async () => {
  let fails = 0, runs = 0;
  const check = (ok, msg) => { runs++; if (!ok) fails++; console.log(`  ${ok ? 'ok  ' : 'FAIL'} ${msg}`); };
  const upPort = await listen(upstream), gatePort = await freePort(), gwPort = await freePort();
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'ns-gate-local-')); fs.mkdirSync(path.join(root, 'secrets')); fs.mkdirSync(path.join(root, 'config'));
  for (const [f, v] of [['opencode-username.txt', USER], ['opencode-password.txt', PASS], ['opencode-server-key.txt', KEY]]) fs.writeFileSync(path.join(root, 'secrets', f), v);
  fs.writeFileSync(path.join(root, 'config', 'northstar.json'), JSON.stringify({ publicHost: TAILNET }));
  fs.writeFileSync(path.join(root, 'config', 'tailnet-owner.txt'), 'you@example.test');   // this PC's own tailnet account (the gateway writes it)
  const gate = spawn(BUN, [GATE], { env: { ...process.env, BUN_BE_BUN: '1', NORTHSTAR_ROOT: root, NORTHSTAR_GATE_PORT: String(gatePort), NORTHSTAR_GATEWAY_PORT: String(gwPort), NORTHSTAR_GATE_UPSTREAM: `http://127.0.0.1:${upPort}` }, stdio: ['ignore', 'pipe', 'pipe'] });
  let gateErr = ''; gate.stderr.on('data', d => { gateErr += d; });
  const HOST = `127.0.0.1:${gatePort}`, PAGE = `http://127.0.0.1:${gwPort}`, SELF = `http://${HOST}`, OTHER = `http://127.0.0.1:${gwPort + 1 > 65535 ? gwPort - 1 : gwPort + 1}`;
  const json = { 'content-type': 'application/json' };
  const signin = (headers, pass = PASS) => hreq(gatePort, '/__northstar/signin', { method: 'POST', headers: { ...json, ...headers }, body: JSON.stringify({ username: USER, password: pass }) });
  try {
    let up = false;
    for (let i = 0; i < 80 && !up; i++) { try { await hreq(gatePort, '/__northstar/check'); up = true; } catch { await new Promise(r => setTimeout(r, 100)); } }
    check(up, 'the gate starts');

    // ---- at this PC: the page at http://127.0.0.1:<gateway port> ----
    const si = await signin({ host: HOST, origin: PAGE });
    const set = String(si.headers['set-cookie'] || ''), cookie = set.split(';')[0];
    check(si.status === 204 && /^northstar_code=[a-f0-9]{64}$/.test(cookie), `at this PC: Northstar's page signs in (${si.status})`);
    check(/HttpOnly/i.test(set) && /SameSite=Lax/i.test(set) && !/;\s*Secure/i.test(set), `at this PC: the cookie works over plain http (HttpOnly, Lax, not Secure: ${set.replace(/northstar_code=\w+/, 'northstar_code=…')})`);
    check(si.headers['access-control-allow-origin'] === PAGE, 'at this PC: the sign-in answer is readable by Northstar\'s page only');
    for (const [o, what] of [[OTHER, 'another app on this PC (another port)'], [`http://localhost:${gwPort}`, 'the page under another name than the gate\'s'], ['http://evil.test', 'a web site'], [`https://${TAILNET}`, 'the tailnet page sent straight to this PC\'s port']]) {
      const r = await signin({ host: HOST, origin: o });
      check(r.status === 403 && !r.headers['set-cookie'], `at this PC: ${what} can't sign in (${r.status})`);
    }
    const noOrigin = await signin({ host: HOST });
    check(noOrigin.status === 403 && !noOrigin.headers['set-cookie'], `at this PC: a sign-in with no Origin is refused (${noOrigin.status})`);
    const wrong = await signin({ host: HOST, origin: PAGE }, 'wrong-password');
    check(wrong.status === 401 && !wrong.headers['set-cookie'], `at this PC: a wrong password still fails (${wrong.status})`);
    const chk = await hreq(gatePort, '/__northstar/check', { headers: { host: HOST, origin: PAGE, cookie } });
    check(chk.status === 204 && chk.headers['access-control-allow-origin'] === PAGE, `at this PC: the page sees it is signed in (${chk.status})`);
    const chkOther = await hreq(gatePort, '/__northstar/check', { headers: { host: HOST, origin: OTHER, cookie } });
    check(!chkOther.headers['access-control-allow-origin'], 'at this PC: another app can\'t read whether you are signed in');

    // The workspace itself, with the cookie the browser sends to every page on 127.0.0.1 (cookies ignore ports).
    hits = [];
    const frame = await hreq(gatePort, '/server/x/session/ses_1', { headers: { host: HOST, cookie } });
    check(frame.status === 200 && frame.body.includes('/__northstar/frame.js'), `at this PC: the workspace loads in Northstar's frame (${frame.status})`);
    const csp = String(frame.headers['content-security-policy'] || '');
    check(csp.includes('frame-ancestors') && csp.includes(PAGE) && !csp.includes(OTHER), `at this PC: only Northstar's page may frame it (${csp})`);
    const own = await hreq(gatePort, '/api/session/ses_1/prompt', { method: 'POST', headers: { ...json, host: HOST, origin: SELF, cookie }, body: '{}' });
    check(own.status === 200 && hits.includes('POST /api/session/ses_1/prompt'), `at this PC: the workspace's own calls go through (${own.status})`);
    hits = [];
    for (const [o, what] of [[OTHER, 'another app on this PC'], [PAGE, 'Northstar\'s page itself (it only uses the sign-in endpoints)'], ['http://evil.test', 'a web site'], ['null', 'a sandboxed page']]) {
      const r = await hreq(gatePort, '/api/session/ses_1/prompt', { method: 'POST', headers: { ...json, host: HOST, origin: o, cookie }, body: '{}' });
      check(r.status === 403, `at this PC: ${what} can't send the agent a message with your cookie (${r.status})`);
    }
    const ws = await hreq(gatePort, '/api/event', { headers: { host: HOST, origin: OTHER, cookie, connection: 'Upgrade', upgrade: 'websocket', 'sec-websocket-version': '13', 'sec-websocket-key': crypto.randomBytes(16).toString('base64') } });
    check(ws.status === 403, `at this PC: another app can't open the workspace's live connection (${ws.status})`);
    const pre = await hreq(gatePort, '/api/session/ses_1/prompt', { method: 'OPTIONS', headers: { host: HOST, origin: OTHER, 'access-control-request-method': 'POST', 'access-control-request-headers': 'x-forwarded-proto' } });
    check(pre.status === 403, `at this PC: a page can't ask to send its own forwarding headers (${pre.status})`);
    check(hits.length === 0, `at this PC: none of those reached OpenCode (${hits.join(', ') || 'none'})`);
    const locked = await hreq(gatePort, '/server/x/session/ses_1', { headers: { host: HOST } });
    check(locked.status === 401 && !locked.body.includes('frame.js'), `at this PC: signed out still gets nothing (${locked.status})`);

    // ---- on the tailnet: tailscale serve keeps the Host (the tailnet name) and says it came over https ----
    const TS = { host: `${TAILNET}:8443`, 'x-forwarded-proto': 'https', 'tailscale-user-login': 'you@example.test' };
    const ts = await signin({ ...TS, origin: `https://${TAILNET}` });
    const tset = String(ts.headers['set-cookie'] || ''), tcookie = tset.split(';')[0];
    check(ts.status === 204 && /;\s*Secure/i.test(tset), `tailnet: sign-in works and the cookie stays Secure (${ts.status})`);
    const tsBad = await signin({ ...TS, origin: PAGE });
    check(tsBad.status === 403, `tailnet: the PC's own page address can't sign in through the tailnet (${tsBad.status})`);
    const tsOther = await signin({ ...TS, origin: 'https://other.test' });
    check(tsOther.status === 403, `tailnet: only publicHost's page may sign in (${tsOther.status})`);
    const tpage = await hreq(gatePort, '/server/x/session/ses_1', { headers: { ...TS, cookie: tcookie } });
    check(tpage.status === 200 && !tpage.headers['content-security-policy'], `tailnet: the workspace loads as before (${tpage.status})`);
    const tapi = await hreq(gatePort, '/api/session/ses_1/prompt', { method: 'POST', headers: { ...json, ...TS, origin: `https://${TAILNET}:8443`, cookie: tcookie }, body: '{}' });
    check(tapi.status === 200, `tailnet: the workspace's own calls go through (${tapi.status})`);
    // A request on this PC's address that says it came through tailscale serve is not treated as "at this PC".
    const via = await signin({ host: HOST, 'x-forwarded-proto': 'https', origin: PAGE });
    check(via.status === 403, `tailnet: a request marked https is never taken for the PC's own page (${via.status})`);

    // ---- who may come through the tailnet: this PC's own account by default, plus allowedTailnetUsers; ["*"] = everyone ----
    const cfgFile = path.join(root, 'config', 'northstar.json'), ownerFile = path.join(root, 'config', 'tailnet-owner.txt');
    fs.writeFileSync(cfgFile, '\uFEFF' + JSON.stringify({ publicHost: TAILNET, allowedTailnetUsers: ['friend@example.test'] }));   // with a BOM, as PowerShell may save it
    const as = login => ({ host: `${TAILNET}:8443`, 'x-forwarded-proto': 'https', ...(login ? { 'tailscale-user-login': login } : {}) });
    const okUser = await signin({ ...as('You@Example.test'), origin: `https://${TAILNET}` });
    const ucookie = String(okUser.headers['set-cookie'] || '').split(';')[0];
    check(okUser.status === 204 && ucookie, `owner: this PC's own tailnet account signs in (any letter case) (${okUser.status})`);
    const friend = await signin({ ...as('Friend@example.test'), origin: `https://${TAILNET}` });
    check(friend.status === 204, `allow-list: a listed account signs in too (${friend.status})`);
    const other = await signin({ ...as('someone@example.test'), origin: `https://${TAILNET}` });
    let oerr = ''; try { oerr = JSON.parse(other.body).error; } catch {}
    check(other.status === 403 && !other.headers['set-cookie'] && /allowedTailnetUsers/.test(oerr) && other.headers['access-control-allow-origin'] === `https://${TAILNET}`,
      `allow-list: another account can't sign in, and the page can show why (${other.status}: ${oerr})`);
    const tagged = await signin({ ...as(''), origin: `https://${TAILNET}` });
    check(tagged.status === 403 && !tagged.headers['set-cookie'], `allow-list: a tagged device (no account) can't sign in (${tagged.status})`);
    // OpenCode runs as the agent: it gets neither this gate's cookie nor the one of Northstar's sign-in, which a browser sends to every port.
    cookies = []; await hreq(gatePort, '/api/session', { headers: { ...as('you@example.test'), cookie: `a=1; __Host-northstar-login=${'b'.repeat(64)}; ${ucookie}; northstar-login=${'c'.repeat(64)}; z=2` } });
    check(cookies.join() === 'a=1; z=2', `OpenCode sees no sign-in of Northstar's (${cookies.join()})`);
    // Wrong tries on one device keep only that one waiting.
    const phone = (ip, pass) => signin({ ...as('you@example.test'), 'x-forwarded-for': ip, origin: `https://${TAILNET}` }, pass), tried = []; for (let i = 0; i < 6; i++) tried.push((await phone('198.51.100.7', 'wrong')).status);
    check(tried.join() === '401,401,401,401,401,429', `five wrong tries, then that device waits (${tried})`);
    check((await phone('198.51.100.8')).status === 204 && (await signin({ host: HOST, origin: PAGE })).status === 204 && (await phone('198.51.100.7')).status === 429, 'and nobody else does');
    hits = [];
    const stolen = await hreq(gatePort, '/api/session/ses_1/prompt', { method: 'POST', headers: { ...json, ...as('someone@example.test'), origin: `https://${TAILNET}:8443`, cookie: ucookie }, body: '{}' });
    const stolenPage = await hreq(gatePort, '/server/x/session/ses_1', { headers: { ...as('someone@example.test'), cookie: ucookie } });
    const stolenWs = await hreq(gatePort, '/api/event', { headers: { ...as('someone@example.test'), origin: `https://${TAILNET}:8443`, cookie: ucookie, connection: 'Upgrade', upgrade: 'websocket', 'sec-websocket-version': '13', 'sec-websocket-key': crypto.randomBytes(16).toString('base64') } });
    const stolenChk = await hreq(gatePort, '/__northstar/check', { headers: { ...as('someone@example.test'), origin: `https://${TAILNET}`, cookie: ucookie } });
    check(stolen.status === 403 && stolenPage.status === 403 && stolenWs.status === 403 && stolenChk.status === 403 && !hits.length,
      `allow-list: another account gets nothing even with a valid cookie: page, API, live connection, check (${stolenPage.status}/${stolen.status}/${stolenWs.status}/${stolenChk.status}; reached: ${hits.join(', ') || 'none'})`);
    const listed = await hreq(gatePort, '/api/session/ses_1/prompt', { method: 'POST', headers: { ...json, ...as('you@example.test'), origin: `https://${TAILNET}:8443`, cookie: ucookie }, body: '{}' });
    check(listed.status === 200, `owner: your workspace works (${listed.status})`);
    const atPc = await signin({ host: HOST, origin: PAGE });
    check(atPc.status === 204, `at this PC (no tailnet account) Code still signs in (${atPc.status})`);
    fs.writeFileSync(cfgFile, JSON.stringify({ publicHost: TAILNET, allowedTailnetUsers: [] }));
    const shut = await signin({ ...as('someone@example.test'), origin: `https://${TAILNET}` });
    const mine = await signin({ ...as('you@example.test'), origin: `https://${TAILNET}` });
    check(shut.status === 403 && mine.status === 204, `default (empty list): only this PC's own account gets in (${shut.status}/${mine.status})`);
    fs.writeFileSync(cfgFile, JSON.stringify({ publicHost: TAILNET, allowedTailnetUsers: ['*'] }));
    const open = await signin({ ...as('someone@example.test'), origin: `https://${TAILNET}` });
    check(open.status === 204, `["*"] lets every tailnet account in, as before (${open.status})`);
    fs.writeFileSync(cfgFile, JSON.stringify({ publicHost: TAILNET }));
    fs.rmSync(ownerFile);
    const unknown = await signin({ ...as('you@example.test'), origin: `https://${TAILNET}` });
    check(unknown.status === 403, `with this PC's account unknown (signed out, tagged) and no list, the tailnet is refused (${unknown.status})`);
    fs.writeFileSync(ownerFile, 'you@example.test');

    // ---- frame.js: it talks to the page around it ----
    const fj = await hreq(gatePort, '/__northstar/frame.js', { headers: { host: HOST } });
    const run = (protocol, hostname) => {
      const to = [];
      const win = { location: { protocol, hostname, pathname: '/server/x/session/ses_1', href: `${protocol}//${hostname}/server/x/session/ses_1` },
        document: { documentElement: { classList: { add() {} }, dataset: {} }, currentScript: { getAttribute: () => '{}' }, querySelector: () => null, body: { append() {} } },
        history: { pushState() {}, replaceState() {} }, addEventListener() {}, setInterval() {}, setTimeout() {}, fetch: () => Promise.reject(new Error('no')),
        Storage: function () {}, URL, JSON, Object, Date, Promise, Response: function () {}, Request: function () {} };
      win.window = win; win.parent = { postMessage: (m, o) => to.push(o) };
      vm.runInNewContext(fj.body, win);
      return [...new Set(to)];
    };
    let local = [], tail = [];
    try { local = run('http:', '127.0.0.1'); tail = run('https:', TAILNET); } catch (e) { check(false, 'frame.js runs: ' + e.message); }
    check(local.length === 1 && local[0] === PAGE, `frame.js at this PC talks to ${PAGE} (${local.join(', ')})`);
    check(tail.length === 1 && tail[0] === `https://${TAILNET}`, `frame.js on the tailnet talks to https://${TAILNET} (${tail.join(', ')})`);
  } catch (e) { check(false, 'test crashed: ' + (e && e.stack || e)); }
  gate.kill(); upstream.close();
  if (gateErr.trim()) console.log('gate stderr: ' + gateErr.trim().slice(0, 400));
  try { fs.rmSync(root, { recursive: true, force: true }); } catch {}
  console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`);
  process.exit(fails ? 1 : 0);
})();
