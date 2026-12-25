// The new gateway (desktop/server): starts it on a spare port with empty folders of its own, runs the contract test
// against it, then checks what only it can get wrong: who may ask, links, a Mac's disk, files the Windows gateway made.
//   node tests/server_test.js        needs Bun (BUN=<path>, bun on the PATH, or the Code gate's Bun in NORTHSTAR_GATE_EXE)
'use strict';
const fs = require('fs'), os = require('os'), path = require('path'), http = require('http'), { spawn, spawnSync } = require('child_process');
const LATER = 'Code projects and their files,Models';   // parts of the contract this gateway doesn't have yet: shorten it as they arrive
const bun = [process.env.BUN, 'bun', process.env.NORTHSTAR_GATE_EXE].filter(Boolean).find(b => spawnSync(b, ['--version'], { env: { ...process.env, BUN_BE_BUN: '1' } }).status === 0);
if (!bun) { console.log('skipped: Bun not found'); process.exit(0); }
const T = fs.mkdtempSync(path.join(fs.realpathSync(os.tmpdir()), 'ns-server-')), root = path.join(T, 'Engine'), studio = path.join(T, 'Studio'), chats = path.join(T, 'Chats'), port = 20000 + process.pid % 20000, BASE = `http://127.0.0.1:${port}`;
let fails = 0, gw; const ok = (c, name, more) => { if (!c) fails++; console.log(`${c ? '  ok  ' : '  FAIL'} ${name}${c || more === undefined ? '' : ': ' + JSON.stringify(more).slice(0, 300)}`); };
const put = (f, s) => { fs.mkdirSync(path.dirname(f), { recursive: true }); fs.writeFileSync(f, s); };
async function start() {
  gw = spawn(bun, [path.join(__dirname, '..', 'desktop', 'server', 'main.js')], { env: { ...process.env, BUN_BE_BUN: '1', NORTHSTAR_ROOT: root, NORTHSTAR_PORT: String(port) }, stdio: ['ignore', 'ignore', 'inherit'] });
  for (let i = 0; i < 100; i++) { try { await fetch(BASE + '/gw/status'); return; } catch { await new Promise(r => setTimeout(r, 100)); } } throw new Error('the gateway did not start');
}
const stop = () => new Promise(r => { gw.once('exit', r); gw.kill(); });
// By hand, because fetch won't send a Host of its own.
const ask = (method, p, headers = {}, body) => new Promise((res, rej) => { const r = http.request({ agent: false, host: '127.0.0.1', port, method, path: p, headers }, a => { const b = []; a.on('data', d => b.push(d)); a.on('end', () => { const text = Buffer.concat(b).toString(); let json = null; try { json = JSON.parse(text); } catch {} res({ code: a.statusCode, h: a.headers, text, json }); }); }); r.on('error', rej); r.end(body); });
const post = (p, o) => ask('POST', p, { Origin: BASE, 'Content-Type': 'application/json' }, typeof o === 'string' ? o : JSON.stringify(o));
(async () => {
  put(path.join(root, 'config', 'paths.json'), JSON.stringify({ code: path.join(T, 'Code'), studio, chats }));
  await start();
  const c = spawnSync(process.execPath, [path.join(__dirname, 'contract.js'), BASE, '--skip', LATER], { encoding: 'utf8' });
  console.log(c.stdout.split('\n').filter(l => /FAIL|LEFT OUT|^contract/.test(l)).join('\n') + c.stderr); ok(c.status === 0, 'the contract test passes');
  console.log('== Who may ask');
  ok((await ask('GET', '/gw/chats', { Host: 'evil.example:' + port })).code === 403, 'another name for this computer is refused (DNS rebinding)');
  ok((await ask('GET', '/gw/chats', { Host: 'localhost:' + port })).code === 200, 'localhost is fine');
  ok((await ask('GET', '/gw/chats', { 'Tailscale-User-Login': 'someone@example.com' })).code === 403, 'a request through Tailscale is refused');
  ok((await ask('POST', '/gw/unload', { Origin: `http://localhost:${port}` }, '{}')).code === 403 && (await ask('DELETE', '/gw/chats', {})).code === 403, 'a change needs the very address it came in on, whatever the method');
  let r = await ask('GET', '/'); ok(r.h['x-frame-options'] === 'SAMEORIGIN' && r.h['x-content-type-options'] === 'nosniff', 'the page can\'t be framed by another site');
  r = await ask('POST', '/gw/memory/add', { Origin: BASE, 'Content-Length': String(65 * 1048576) }).catch(e => ({ code: 413, e })); ok(r.code === 413, 'a body over the limit is refused', r.code);
  ok((await post('/gw/memory/add', '[1]')).code === 400 && (await post('/gw/setup', 'nope')).code === 400, 'a body that is no JSON object is refused');
  r = await ask('GET', '/gw/models/fit'); ok(r.code === 501 && /isn't in this version/.test(r.json.error), 'what isn\'t built yet says so', r.text);
  await stop();

  console.log('== Files a Windows gateway made');
  const item = (n, more) => ({ id: 'job_' + n, kind: 'image', file: `2026-01/${n}.png`, thumb: `.thumbs/2026-01/${n}.png.jpg`, prompt: 'Ein Stern ✨', created: n, ...more });
  put(path.join(studio, 'gallery.jsonl'), [1, 2, 3].map(n => JSON.stringify(item(n))).join('\r\n') + '\r\nbroken line\r\n');
  for (const n of [1, 2, 3]) { put(path.join(studio, '2026-01', n + '.png'), 'png' + n); put(path.join(studio, '.thumbs', '2026-01', n + '.png.jpg'), 'jpg' + n); }
  put(path.join(chats, 'c_windows01.json'), JSON.stringify({ id: 'c_windows01', title: 'Old', updated: 5, messages: [{ role: 'user', text: 'hello there' }] })); put(path.join(chats, 'c_broken001.json'), '{');
  put(path.join(root, 'config', 'northstar.json'), '\uFEFF' + JSON.stringify({ publicHost: 'keep.me', brand: { appName: 'Mine', slug: 'mine' } }));
  put(path.join(T, 'secret.txt'), 'secret'); let links = true; try { fs.symlinkSync(path.join(T, 'secret.txt'), path.join(studio, 'link.txt')); fs.symlinkSync(T, path.join(studio, 'out')); } catch { links = false; }
  const old = path.join(studio, '.trash', 'old.png'); put(old, 'x'); fs.utimesSync(old, 1, 1);
  await start();
  r = await ask('GET', '/gw/gallery'); ok(r.json.count === 3 && r.json.items[0].id === 'job_3' && r.json.items[0].prompt === 'Ein Stern ✨', 'the archive opens, newest first, a broken line skipped', r.json);
  r = await ask('GET', '/gw/chats'); ok(r.json.chats.length === 1 && r.json.chats[0].preview === 'hello there', 'so do the chats', r.json);
  r = await ask('GET', '/gw/file/2026-01/2.png', { Range: 'bytes=-2' }); ok(r.code === 206 && r.text === 'g2' && r.h['content-range'] === 'bytes 2-3/4', 'the end of a file (Safari asks for it)', r.h);
  r = await ask('GET', '/gw/file/2026-01/2.png'); ok((await ask('GET', '/gw/file/2026-01/2.png', { 'If-None-Match': r.h.etag })).code === 304 && (await ask('GET', '/gw/file/2026-01/2.png', { Range: 'bytes=99-' })).code === 416, 'an unchanged file is not sent again; a range past the end is refused');
  if (links) ok((await ask('GET', '/gw/file/link.txt')).code === 404 && (await ask('GET', '/gw/file/out/secret.txt')).code === 404, 'a link in the archive leads nowhere');
  ok(!fs.existsSync(old), 'trash older than 30 days is emptied at start');
  r = await post('/gw/delete', { ids: ['job_2', 'nope'] }); ok(r.json.removed === 1 && !fs.existsSync(path.join(studio, '2026-01', '2.png')) && (await ask('GET', '/gw/gallery')).json.count === 2, 'a delete moves the files away', r.json);
  ok((await ask('GET', '/gw/file/.trash/2026-01_2.png')).code === 404 && (await ask('GET', '/gw/file/.TRASH/2026-01_2.png')).code === 404, 'the trash can\'t be opened, in capitals either');
  await stop(); await start();
  r = await post('/gw/restore', { ids: ['job_2'] }); const g = (await ask('GET', '/gw/gallery')).json; ok(r.json.restored === 1 && g.items.map(e => e.id).join() === 'job_3,job_2,job_1' && fs.readFileSync(path.join(studio, '.thumbs', '2026-01', '2.png.jpg'), 'utf8') === 'jpg2', 'Undo after a restart puts it back in its place, with its files', g.items);
  ok((await post('/gw/setup', { accent: '#112233', done: true })).code === 200, 'a setting is saved'); const cfg = JSON.parse(fs.readFileSync(path.join(root, 'config', 'northstar.json'), 'utf8')); ok(cfg.publicHost === 'keep.me' && cfg.brand.slug === 'mine' && cfg.brand.accent === '#112233', 'and keeps every other key in the file', cfg);
  fs.writeFileSync(path.join(root, 'config', 'northstar.json'), '{ broken'); ok((await post('/gw/setup', { startView: 'chat' })).code === 409 && fs.readFileSync(path.join(root, 'config', 'northstar.json'), 'utf8') === '{ broken', 'a settings file it can\'t read is left alone');
  await Promise.all(Array.from({ length: 30 }, (_, i) => post('/gw/memory/add', { text: 'note ' + i }))); ok((await ask('GET', '/gw/memory')).json.items.length === 30, '30 notes saved at once are all kept');
  ok(!fs.readFileSync(path.join(root, 'logs', 'gateway.log'), 'utf8').includes('hello there'), 'the log holds nothing anyone wrote');
})().catch(e => ok(false, 'stopped', String(e && e.stack || e))).finally(async () => { if (gw && gw.exitCode === null && gw.signalCode === null) await stop(); fs.rmSync(T, { recursive: true, force: true }); console.log(fails ? `server_test: ${fails} failed` : 'server_test: all passed'); process.exit(fails ? 1 : 0); });
