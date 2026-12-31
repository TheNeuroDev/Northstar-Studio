// OpenCode as code_delete_test.ps1 needs it: the few addresses the gateway asks when it deletes or renames a project, and
// real watches on the project's folders, held the way OpenCode 2.5.1 holds them (read in its source):
//   a loaded project: a watch in its .git until it is let go (DELETE /api/debug/location) or an hour has passed
//   a file opened in a tab: a watch on that file's folder for a day, until DELETE /api/experimental/fs/watch names the file
//   node code_delete_opencode.js <port>     POST /test {load, tab, active, stuck, broken, run} sets the scene
const http = require('http'), fs = require('fs'), path = require('path'), { spawn } = require('child_process');
const S = { active: {}, stuck: false, broken: false }, sessions = new Map(), loaded = new Map(), tabs = new Map(); let n = 0;
const watch = d => fs.watch(d, () => {});
const load = d => { if (!loaded.has(d)) { const git = path.join(d, '.git'); loaded.set(d, fs.existsSync(git) ? watch(git) : null); } };
http.createServer(async (q, r) => {
  const u = new URL(q.url, 'http://x'), p = u.pathname, m = q.method, at = u.searchParams.get('location[directory]');
  let body = ''; for await (const c of q) body += c; body = body ? JSON.parse(body) : {};
  const send = (code, o) => { r.writeHead(code, { 'Content-Type': 'application/json' }); r.end(o === undefined ? '' : JSON.stringify(o)); };
  if (p === '/test') {
    if (body.load) load(body.load);
    if (body.tab) tabs.set(body.tab, watch(path.dirname(body.tab)));
    if (body.run) spawn('cmd.exe', ['/d', '/c', 'pause'], { cwd: body.run, stdio: ['pipe', 'ignore', 'ignore'] });
    for (const k of ['active', 'stuck', 'broken']) if (k in body) S[k] = body[k];
    return send(200, { loaded: [...loaded.keys()], sessions: [...sessions.values()].map(s => s.location.directory), tabs: tabs.size });
  }
  if (S.broken && p.startsWith('/api/')) return send(500, {});
  if (p === '/api/session/active') return send(200, { data: S.active });
  if (p === '/api/debug/location' && m === 'GET') return send(200, [...loaded.keys()].map(directory => ({ directory })));
  if (p === '/api/debug/location' && m === 'DELETE') { if (!S.stuck && loaded.has(at)) { const w = loaded.get(at); if (w) w.close(); loaded.delete(at); } return send(204); }
  if (p === '/api/experimental/fs/watch' && m === 'DELETE') { load(at); const f = path.resolve(at, body.path), w = tabs.get(f); if (w) { w.close(); tabs.delete(f); } return send(204); }
  if (p === '/api/session' && m === 'POST') { const id = 'ses_' + String(++n).padStart(6, '0'), s = { id, title: 'Chat ' + n, location: body.location, time: { created: Date.now(), updated: Date.now() } }; sessions.set(id, s); load(body.location.directory); return send(200, { data: s }); }
  if (p === '/api/session') return send(200, { data: [...sessions.values()].filter(s => s.location.directory === u.searchParams.get('directory')), cursor: {} });
  const id = (/^\/api\/session\/(ses_\d+)/.exec(p) || [])[1], s = sessions.get(id);
  if (s && m === 'DELETE') { sessions.delete(id); return send(204); }
  if (s && m === 'POST' && p.endsWith('/move')) { s.location = { directory: body.directory }; return send(200, { data: s }); }
  if (s) return send(200, { data: s });
  send(401, {});
}).listen(+process.argv[2], '127.0.0.1');
