// What the page may count on from the gateway, checked over HTTP: every gateway has to pass this, whatever it is written
// in. Today that is gateway.ps1 on Windows; a gateway for another system is ready for a feature when that feature's part
// passes here. It needs no GPU, no model and no engines, and it leaves nothing behind but one trashed test chat.
//   node tests/contract.js <address> [part...]   for example http://127.0.0.1:1240, on an EMPTY test copy, never your own. Parts: words from their titles
// tests/contract_test.ps1 starts the real gateway.ps1 from a scratch copy and runs this against it.
// Add a check here when the page starts to rely on something new. Only what the page sees: no file paths, no wording.
'use strict';
const BASE = (process.argv[2] || '').replace(/\/$/, '');
if (!/^http:\/\/127\.0\.0\.1:\d+$/.test(BASE)) { console.error('usage: node tests/contract.js http://127.0.0.1:<port>   (a test copy on this computer)'); process.exit(2); }
let fails = 0, runs = 0;
const ok = (c, name, more) => { runs++; if (!c) fails++; console.log(`${c ? '  ok  ' : '  FAIL'} ${name}${c || more === undefined ? '' : ': ' + (typeof more === 'string' ? more : JSON.stringify(more)).slice(0, 300)}`); };
async function call(method, path, body, headers = { Origin: BASE }) {
  const r = await fetch(BASE + path, { method, headers: body === undefined ? headers : { 'Content-Type': 'application/json', ...headers }, body: body === undefined ? undefined : typeof body === 'string' || body instanceof Uint8Array ? body : JSON.stringify(body), signal: AbortSignal.timeout(30000) });
  const buf = Buffer.from(await r.arrayBuffer()); let json = null; try { json = JSON.parse(buf.toString('utf8')); } catch {}
  return { code: r.status, h: r.headers, buf, text: buf.toString('utf8'), json };
}
const get = p => call('GET', p), post = (p, b, h) => call('POST', p, b, h);
const type = v => Array.isArray(v) ? 'array' : v === null ? 'null' : typeof v;
// Every key there, of the right type. 'number?' = a number or null.
const shape = (o, want) => Object.entries(want).filter(([k, t]) => !o || !(k in o) || !(type(o[k]) === t.replace('?', '') || (t.endsWith('?') && o[k] === null))).map(([k, t]) => `${k} should be ${t}, is ${o && k in o ? type(o[k]) : 'missing'}`);
const has = (o, want, name) => { const bad = shape(o, want); ok(!bad.length, name, bad.join('; ')); };
const part = (name, run) => [name, run];
// Every key a page test's fake answer has (mock.js) is in the real one, with the same type. Lists: the first entry.
const like = (real, fake, at = '') => type(fake) !== type(real) ? [`${at || 'it'} is ${type(real)}, the page tests say ${type(fake)}`] : Array.isArray(fake) ? (fake.length && real.length ? like(real[0], fake[0], at + '[0]') : []) : fake && typeof fake === 'object' ? Object.keys(fake).flatMap(k => k in real ? like(real[k], fake[k], at ? `${at}.${k}` : k) : [`${at ? at + '.' : ''}${k} is not there`]) : [];
const mock = require('./mock.js'), asTested = (real, fake, name) => { const bad = like(real, fake); ok(!bad.length, `${name} looks as the page tests think`, bad.join('; ')); };

const PARTS = [
  part('The page and its files', async () => {
    let r = await get('/'); ok(r.code === 200 && /text\/html/.test(r.h.get('content-type')) && /<html/i.test(r.text), '/ is the page');
    const js = [...r.text.matchAll(/(?:src|href)="\/?([a-z0-9-]+\.(?:js|css))(\?[^"]*)?"/g)].map(m => '/' + m[1] + (m[2] || ''));
    const got = await Promise.all(js.map(get)); ok(js.length > 20 && got.every(x => x.code === 200), `every script and style it names is there (${js.length})`, js.filter((_, i) => got[i].code !== 200));
    ok(got.every((x, i) => (js[i].includes('.js') ? /javascript/ : /text\/css/).test(x.h.get('content-type'))), 'each with its own content type');
    r = await get('/gw/ui.js'); const m = /^(?:window\.NORTHSTAR_UI = )?(\{.*\});?$/s.exec(r.text.trim());   // behind the front door plain data, from the gateway alone a script
    const ui = m && JSON.parse(m[1]);
    ok(/javascript|json/.test(r.h.get('content-type')) && ui && ui.brand && ui.brand.appName === 'Northstar' && ui.setup === true && ui.startView === 'studio', '/gw/ui.js: name, start page, and the welcome screen on an empty install', ui && { brand: ui.brand, setup: ui.setup, startView: ui.startView });
    r = await get('/manifest.webmanifest'); ok(r.code === 200 && r.json && r.json.name === 'Northstar Studio', 'the install manifest carries the name');
    ok((await get('/icon.svg')).code === 200, 'the icon is there');
    for (const p of ['/nope', '/gateway.ps1', '/..%2fconfig%2fnorthstar.json', '/web/core.js', '/config/northstar.json']) { r = await get(p); ok(r.code >= 400 && r.code < 500, `${p} is not served`, r.code); }
  }),
  part('Who may change things', async () => {
    const note = { text: 'x' }, before = fails;
    for (const [h, n] of [[{ Origin: 'http://evil.example' }, 'another site'], [{ Origin: 'null' }, 'a sandboxed page (Origin: null)'], [{ Origin: 'http://127.0.0.1:3000' }, 'another program\'s page on this computer']])
      for (const p of ['/gw/chats/save', '/gw/use', '/gw/unload', '/gw/setup', '/gw/memory/add', '/gw/delete', '/gw/models/download']) { const r = await post(p, note, h); if (r.code !== 403) ok(false, `${n} can't POST ${p}`, r.code); else runs++; }
    for (const p of ['/gw/chats/save', '/gw/use', '/gw/setup', '/gw/models/delete', '/gw/code/delete', '/gw/voice-control/key']) { const r = await post(p, note, {}); if (r.code !== 403) ok(false, `no Origin at all can't POST ${p}`, r.code); else runs++; }
    ok(fails === before, 'changes are refused from other sites, sandboxed pages, other programs and with no Origin');
    const w = (await get('/gw/whoami')).json; has(w, { who: 'string', login: 'string', limited: 'boolean' }, '/gw/whoami'); ok(w.who === 'owner', 'and this user on this computer is the owner', w);
  }),
  part('Status', async () => {
    const s = (await get('/gw/status')).json;
    has(s, { engine: 'string', ready: 'boolean', image: 'string', llm: 'boolean', code: 'boolean', talk: 'boolean', talk_ready: 'boolean', speech: 'string', ws: 'boolean', chat_model: 'string', code_model: 'string', same_model: 'boolean', note: 'string', busy: 'number', pending: 'number', tasks: 'number', saved: 'number', answering: 'number', installed: 'object', downloads: 'number', parked: 'boolean', code_wall: 'string' }, 'has everything the page reads');
    ok(s.engine === 'off' && s.ready === false && s.busy === 0 && s.switching === null, 'nothing runs on an empty install', s);
    const i = s.installed; ok(['edit', 'video', 'upscale', 'voice', 'speech', 'music', 'code', 'clip', 'cad', 'mesh'].every(k => typeof i[k] === 'boolean'), 'every part says if it is installed', i);
    ok(Array.isArray(s.running) || s.running === null || s.running === undefined || typeof s.running === 'object', 'what runs is listed');
    const h = await get('/gw/health'); ok(h.code === 200 && h.json, '/gw/health answers');
  }),
  part('Engines, with none installed', async () => {
    ok((await post('/gw/use', { engine: 'nonsense' })).code === 400, 'an unknown engine is refused');
    ok((await post('/gw/use', { engine: 'image', profile: 'no-such-profile' })).code === 400, 'so is an unknown image model');
    let r = await post('/gw/unload', {}); ok(r.code === 200 && r.json.off === true && (await get('/gw/status')).json.parked === true, 'freeing the GPU with nothing on it works, and is remembered');
    const lines = (await get('/gw/status')).json.queue === true;   // the engine room says it in a sentence
    for (const [p, b, e] of [['/gw/voice/tts', { text: 'hi' }, 'needs-voice-engine'], ['/gw/music', { prompt: 'x' }, 'needs-music-engine'], ['/gw/talk/stt', { wav: 'x' }, 'needs-speech']]) { r = await post(p, b); ok(r.code === 409 && (r.json.error === e || (lines && r.json.error.length > 20)), `${p} says which engine it needs`, r.text); }
    ok((await post('/gw/upscale', { id: 'nope' })).code === 404 && (await get('/gw/task/nope')).code === 404 && (await post('/gw/task/cancel', { task: 'nope' })).code === 404, 'an unknown picture or task is a 404');
    r = await post('/gw/clip', { url: 'https://example.com/watch?v=x', count: 1 }); ok(r.code === 400 && /no longer takes links/.test(r.json.error), 'an old page that sends Clip a link is told to upload the video', r.text);
  }),
  part('Chats', async () => {
    const id = 'c_contract0001', text = 'Grüße, 星 ✨ "quotes" \\ and\nlines';
    const chat = { id, title: 'Contract', created: 1, updated: 2, messages: [{ role: 'user', content: text }, { role: 'assistant', content: 'ok' }], extra: { kept: [1, null, true] } };
    ok((await post('/gw/chats/save', chat)).code === 200, 'a chat is saved');
    let r = await get('/gw/chats/' + id); ok(r.code === 200 && JSON.stringify(r.json) === JSON.stringify(chat), 'and comes back exactly, every character and unknown field');
    r = (await get('/gw/chats')).json; const row = r.chats.find(c => c.id === id); has(row, { id: 'string', title: 'string', updated: 'number', count: 'number', preview: 'string' }, 'it is in the list'); ok(row && row.title === 'Contract' && row.count === 2, 'with its title and length', row);
    const big = { id: 'c_contract0002', title: 'Big', updated: 3, messages: [{ role: 'user', content: 'A'.repeat(6e6) + 'é' }] };
    ok((await post('/gw/chats/save', big)).code === 200 && (await get('/gw/chats/c_contract0002')).json.messages[0].content.length === 6e6 + 1, 'a 6 MB chat (with pictures in it) arrives whole');
    ok((await get('/gw/chats')).json.chats[0].id === 'c_contract0002', 'the newest is first');
    for (const bad of [{ id: '../evil' }, { id: 'c_x' }, {}, 'not json', '[1]']) { r = await post('/gw/chats/save', bad); ok(r.code === 400, `refused: ${JSON.stringify(bad)}`, r.code); }
    ok([400, 404].includes((await get('/gw/chats/c_..%2f..%2fconfig')).code) && (await get('/gw/chats/c_doesnotexist')).code === 404, 'a made-up chat is a 404');
    await post('/gw/chats/delete', { ids: [id, 'c_contract0002', '../x'] }); ok(!(await get('/gw/chats')).json.chats.length && (await get('/gw/chats/' + id)).code === 404, 'deleted chats are gone');
  }),
  part('Memory shared by Chat and Code', async () => {
    let r = (await get('/gw/memory')).json; has(r, { enabled: 'boolean', auto: 'boolean', items: 'array' }, '/gw/memory'); ok(!r.items.length, 'starts empty');
    r = (await post('/gw/memory/add', { text: '  Likes   short answers ', topic: 'prefs' })).json; const it = r.item || {};
    has(it, { id: 'string', text: 'string', at: 'number', topic: 'string' }, 'a note is saved'); ok(it.text === 'Likes short answers' && it.topic === 'prefs' && /^m_[0-9a-f]{12}$/.test(it.id), 'tidied, under its topic', it);
    ok((await post('/gw/memory/add', { text: 'likes short answers' })).json.items.length === 1, 'the same note twice is one note');
    ok((await post('/gw/memory/add', { text: ' ' })).code === 400 && (await post('/gw/memory/add', { text: 'x'.repeat(1001) })).code === 400, 'an empty or overlong note is refused');
    ok((await post('/gw/memory/edit', { id: it.id, text: 'Likes long answers', topic: 'about' })).json.item.text === 'Likes long answers' && (await post('/gw/memory/edit', { id: it.id, topic: 'bad' })).code === 400 && (await post('/gw/memory/edit', { id: 'm_000000000000', text: 'x' })).code === 404, 'it can be changed; a wrong topic or note is refused');
    const kept = (await get('/gw/memory')).json.items; await post('/gw/memory/delete', { ids: [it.id] }); ok(!(await get('/gw/memory')).json.items.length, 'deleted');
    ok((await post('/gw/memory/restore', { items: kept })).json.items[0].id === it.id, 'and Undo brings it back as it was');
    ok((await post('/gw/memory/enabled', { on: false })).json.enabled === false && (await post('/gw/memory/enabled', { on: true })).json.enabled === true && (await post('/gw/memory/auto', { on: false })).json.auto === false, 'both switches work');
    await post('/gw/memory/delete', { ids: [it.id] });
  }),
  part('The archive', async () => {
    let r = (await get('/gw/gallery')).json; has(r, { items: 'array', count: 'number' }, '/gw/gallery'); ok(r.count === 0, 'starts empty');
    for (const p of ['nope.png', '..%2f..%2fconfig%2fnorthstar.json', '%2e%2e/%2e%2e/config/northstar.json', '.trash/x.png', 'C:%5cWindows%5cwin.ini', '%2fetc%2fpasswd']) ok((p.includes('%') ? [400, 404] : [404]).includes((await get('/gw/file/' + p)).code), `/gw/file/${p} is not there`)   /* 400: the front door reads no address that Windows would read in another way */;
    ok((await post('/gw/delete', { ids: ['nope'] })).json.removed === 0 && (await post('/gw/restore', { ids: ['nope'] })).json.restored === 0, 'deleting or restoring nothing is fine');
  }),
  part('Code projects and their files', async () => {
    let r = (await get('/gw/code/projects')).json; has(r, { root: 'string', port: 'number', localPort: 'number', projects: 'array' }, '/gw/code/projects');
    r = await post('/gw/code/new', { name: ' Contract <test>  1 ' }); const name = r.json && r.json.name; ok(r.code === 200 && name === 'Contract test 1', 'a project is made, its name cleaned', r.text);
    ok((await post('/gw/code/new', { name })).code === 409 && (await post('/gw/code/new', { name: '***' })).code === 400 && (await post('/gw/code/new', { name: 'x'.repeat(61) })).code === 400, 'a taken, empty or overlong name is refused');
    const P = encodeURIComponent(name), up = (path, data) => call('POST', `/gw/code/upload?project=${P}&path=${encodeURIComponent(path)}`, data, { Origin: BASE, 'Content-Type': 'application/octet-stream' });
    const bytes = new Uint8Array(300000).map((_, i) => i * 7 % 256);
    ok((await up('data/blob.bin', bytes)).code === 200 && (await up('a.txt', 'one\r\ntwo\r\n')).code === 200 && (await up('page.html', '<html><head></head><body>hi</body></html>')).code === 200, 'files are uploaded, into folders too');
    for (const bad of ['../x.txt', '/x.txt', 'C:/x.txt', 'a/../../x', 'a|b', '']) { r = await up(bad, 'x'); ok(r.code === 400, `an upload to ${JSON.stringify(bad)} is refused`, r.code); }
    ok((await call('POST', '/gw/code/upload?project=nope&path=x', 'x', { Origin: BASE })).code === 404, 'and one to a project that is not there');
    r = await get(`/gw/code/raw/${P}/data/blob.bin`); ok(r.code === 200 && Buffer.compare(r.buf, Buffer.from(bytes)) === 0, 'a file comes back byte for byte');
    ok(/sandbox/.test(r.h.get('content-security-policy')) && !/allow-same-origin/.test(r.h.get('content-security-policy')), 'in a sandbox, so a page the model wrote can\'t use Northstar');
    r = await get(`/gw/code/raw/${P}/page.html`); ok(/text\/html/.test(r.h.get('content-type')) && r.text.indexOf('<script>') > 0 && r.text.includes('<body>hi</body>'), 'a preview gets its storage stand-in');
    r = await fetch(`${BASE}/gw/code/raw/${P}/data/blob.bin`, { headers: { Range: 'bytes=10-19' } }); const cut = Buffer.from(await r.arrayBuffer()); ok(r.status === 206 && cut.length === 10 && cut[0] === bytes[10], 'part of a file can be asked for (video seeking)', r.status);
    for (const bad of ['..%2f..%2fconfig%2fnorthstar.json', '.git/config', 'nope.txt']) ok([400, 404].includes((await get(`/gw/code/raw/${P}/${bad}`)).code), `${bad} is not there`);
    const tree = (await get('/gw/code/tree?project=' + P)).json; has(tree, { project: 'string', files: 'array', count: 'number', bytes: 'number', truncated: 'boolean' }, '/gw/code/tree'); const names = tree.files.map(f => f.p || f.path); ok(names.includes('data/blob.bin') && names.includes('a.txt'), 'lists the files with / in their paths, on every system', tree.files.slice(0, 3));
    const m = tree.files.find(f => (f.p || f.path) === 'a.txt').m;
    r = await post('/gw/code/save', { project: name, path: 'a.txt', text: 'one\ntwo\nthree\n', m }); ok(r.code === 200 && r.json.m > 0, 'an edit is saved', r.text);
    ok((await get(`/gw/code/raw/${P}/a.txt`)).text === 'one\r\ntwo\r\nthree\r\n', 'and keeps the file\'s own line endings');
    ok((await post('/gw/code/save', { project: name, path: 'a.txt', text: 'x', m: 5 })).code === 409 && (await post('/gw/code/save', { project: name, path: 'a.txt', text: 'x' })).code === 400 && (await post('/gw/code/save', { project: name, path: 'new.txt', text: 'x', m })).code === 404, 'an outdated edit, one with no version, and a new file are refused');
    r = await get('/gw/code/zip?projects=' + P); ok(r.code === 200 && r.buf.slice(0, 2).toString() === 'PK', 'a project downloads as a zip');
    const all = (await get('/gw/code/all')).json; ok(all.projects.length === 1 && all.projects[0].files === 3, 'Settings counts its files', all.projects);
    r = (await post('/gw/code/delete', { names: [name, '..'] })).json; ok(r.ok && r.deleted.join() === name && !(await get('/gw/code/projects')).json.projects.length, 'it can be deleted, and nothing outside it', r);
    ok((await post('/gw/code/import', { url: 'https://example.com/x' })).code === 400 && (await post('/gw/code/import', { url: 'a/b/tree/../x' })).code === 400, 'only a GitHub address can be imported');
    r = (await get('/gw/code/settings')).json; ok(r && JSON.stringify(r).includes('"fence"') && JSON.stringify(r).includes('"bash"'), '/gw/code/settings');
    asTested(r, mock.codeSettings(), '/gw/code/settings');
    r = (await get('/gw/code/models')).json; has(r, { models: 'array', current: 'string', chat: 'string' }, '/gw/code/models');
  }),
  part('Setup and settings', async () => {
    let r = (await get('/gw/setup')).json; has(r, { first: 'boolean', gpu: 'string', vram_gb: 'number', ram_gb: 'number', free: 'number', checks: 'array', appName: 'string', startView: 'string', ctx: 'number', cpu_moe: 'number', shortcuts: 'object', sac: 'boolean' }, '/gw/setup');
    ok(r.first === true && r.ram_gb > 0 && r.free > 0, 'a first start, and it knows this computer\'s memory and free disk', { first: r.first, ram: r.ram_gb, free: r.free });
    ok(['llm', 'image', 'voice', 'music', 'clip', 'cad', 'code'].every(k => r.checks.some(c => c.key === k && typeof c.ok === 'boolean' && c.label && c.get > 0)), 'every feature is listed with what it downloads');
    ok((await post('/gw/setup', { startView: 'chat', accent: '#3b9dff', ctx: 16384 })).code === 200, 'settings are saved'); r = (await get('/gw/setup')).json; ok(r.startView === 'chat' && r.accent === '#3b9dff' && r.ctx === 16384, 'and read back at once', r);
    for (const bad of [{ accent: 'red;}' }, { startView: 'x' }, { ctx: 5 }, { appName: '<b>' }]) ok((await post('/gw/setup', bad)).code === 400, `refused: ${JSON.stringify(bad)}`);
    ok((await post('/gw/setup/remove', { key: 'llm' })).code === 400 && (await post('/gw/setup/remove', { key: '../x' })).code === 400, 'the needed engine can\'t be removed');
    await post('/gw/setup', { startView: 'studio', accent: '' });
    r = (await get('/gw/shortcuts')).json; asTested(r, mock.shortcuts(), '/gw/shortcuts'); ok(r.here && !r.asked && !r.desktop && !r.start, 'no icon was put anywhere unasked', r);
    r = (await post('/gw/shortcuts', { desktop: true, start: true })).json; ok(r.desktop && r.start && r.asked, 'asked for, both icons are there', r); r = (await post('/gw/shortcuts', { desktop: false, start: false })).json; ok(!r.desktop && !r.start && (await post('/gw/shortcuts', { desktop: 1 })).code === 400, 'and gone again', r);
    r = (await get('/gw/energy')).json; has(r, { rate: 'object', power: 'object', today: 'object', month: 'object', all: 'object' }, '/gw/energy');
    r = (await post('/gw/energy/rate', { price_c: 17.5, count: 'all' })).json; ok(r.rate.price_c === 17.5 && r.rate.count === 'all' && (await post('/gw/energy/rate', { price_c: 'x' })).code === 400 && (await post('/gw/energy/rate', {})).code === 400, 'the electricity price is saved, a wrong one refused');
    r = (await get('/gw/energy/details?range=week')).json; has(r, { range: 'string', studio: 'array', chats: 'array', other: 'array' }, '/gw/energy/details'); asTested(r, mock.energyDetails(), 'it'); asTested((await get('/gw/energy')).json, mock.energy(), '/gw/energy');
    r = (await get('/gw/notify')).json; ok(r && r.on === false, 'phone pings start off', r);
    r = (await get('/gw/voice-control')).json; ok(r && r.key === false && Array.isArray(r.computers), 'Voice Control starts with no key', r);
  }),
  part('Models', async () => {
    const r = (await get('/gw/models')).json; has(r, { llm: 'object', image: 'object', free: 'number', storage: 'array', engines: 'array', downloads: 'array' }, '/gw/models'); ok(Array.isArray(r.llm.files) && !r.llm.files.length, 'none on an empty install');
    for (const b of [{ kind: 'llm', url: 'http://127.0.0.1/x.gguf', name: 'x.gguf' }, { kind: 'llm', url: 'file:///etc/passwd', name: 'x.gguf' }]) { const x = await post('/gw/models/download', b); ok(x.code >= 400 && x.code < 500, `a download is refused: ${b.url} as ${b.name}`, x.code); }
    ok((await post('/gw/models/use', { role: 'chat', path: '../x.gguf' })).code >= 400 && (await post('/gw/models/delete', { kind: 'llm', path: '../../config/northstar.json' })).code >= 400, 'and nothing outside the models folder can be used or deleted');
  }),
  part('Many at once', async () => {
    const t = Date.now(), all = await Promise.all(Array.from({ length: 60 }, (_, i) => get(i % 2 ? '/gw/status' : '/core.js'))); ok(all.every(r => r.code === 200), `60 requests at once all answer (${Date.now() - t} ms)`);
  }),
];
(async () => {
  try { const s = (await get('/gw/chats')).json; if (!s) throw new Error('no answer from /gw/chats'); if (s.chats.length || (await get('/gw/gallery')).json.count || (await get('/gw/code/projects')).json.projects.length) { console.error('This Northstar has chats, pictures or projects in it. Run this on an empty test copy only.'); process.exit(2); } }
  catch (e) { console.error(`No gateway at ${BASE}: ${e.message}`); process.exit(2); }
  const only = process.argv.slice(3).map(w => w.toLowerCase());
  for (const [name, run] of PARTS.filter(([n]) => !only.length || only.some(w => n.toLowerCase().includes(w)))) { console.log(`== ${name}`); try { await run(); } catch (e) { ok(false, `${name} stopped`, String(e && e.stack || e)); } }
  console.log(fails ? `contract: ${fails} of ${runs} failed` : `contract: all ${runs} passed`); process.exit(fails ? 1 : 0);
})();
