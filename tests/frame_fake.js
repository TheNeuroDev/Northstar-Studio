// A made-up Northstar for the tests of the new frame: the real page files over a real connection, with answers from here. It puts
// frame.html together as engine-room\src\page.rs does, and has the stream of news (/api/v1/live), which a test can cut off.
//   const f = await require('./frame_fake').start();   f.G = what it answers, f.say('status') = tell it, f.drop() = cut the stream, f.url, f.stop()
//   node tests\frame_fake.js 1260     keeps it running, to look at by hand
const http = require('http'), crypto = require('crypto'), fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const RS = fs.readFileSync(path.join(__dirname, '..', 'engine-room', 'src', 'page.rs'), 'utf8');
const GB = 1024 ** 3, MODEL = 'Test Model 35B Instruct';
const UI = { labels: { fast: 'Test Fast', edit: 'Test Edit', video: 'Test Video' }, picker: [['fast', 'Fast', 'test model'], ['slow', 'Slow', 'test model']], steps: { fast: [4, 12, 8, ''], slow: [10, 40, 20, ''] },
  engines: { voice: 'Test Voice', music: 'Test Music' }, defaultModel: 'fast', editProfile: 'slow', fallbackProfile: 'fast', preloadProfile: 'fast', brand: {} };
const PIC = i => `<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512"><rect width="512" height="512" fill="hsl(${i * 47 % 360} 45% 32%)"/><circle cx="${120 + i * 53 % 280}" cy="220" r="110" fill="hsl(${i * 47 % 360 + 40} 60% 55%)"/></svg>`;
const TITLES = ['Plan a weekend trip', 'Why is the sky blue at noon?', 'Fix a loop in a Python script', 'Dinner ideas'];
const TALK = [
  ['user', 'Where should I go for a quiet weekend by the water?'],
  ['assistant', 'A lake is usually calmer than the coast.\n\n1. **Pick a small town** with a public beach.\n2. **Go midweek** if you can.\n3. **Book a room with a kitchen**, so you eat when you like.\n\nWant a packing list too?'],
  ['user', 'Yes, for two days.'], ['assistant', 'Two shirts, one warm layer, swimwear, a towel, sandals, sunscreen, a book and a charger.']].map(([role, text]) => ({ role, text }));
const world = () => ({
  frame: 'new', manage: '', live: true,   // manage: 'new' = Manage is the frame's own (manage_fake.js answers for it)
  away: false, hang: false,
  st: { engine: 'off', ready: false }, line: [], ended: [], stopped: false, down: [], free: 81 * GB, did: [], uses: [], debug: [], asks: 0, unload: [],
});
const TYPES = { js: 'text/javascript', css: 'text/css', html: 'text/html; charset=utf-8', webmanifest: 'application/manifest+json', svg: 'image/svg+xml', png: 'image/png' };

exports.start = async (port = 0) => {
  const G = world(), streams = new Set(); let n = 0;
  const now = Date.now(), gallery = Array.from({ length: 12 }, (_, i) => ({ id: `job${i}-0`, job: `job${i}`, kind: 'image', mode: 'generate', file: `x${i}.png`, thumb: `t${i}.jpg`, prompt: `test picture ${i}`, width: 512, height: 512, seed: 1, created: now - i * 36e5 }));
  const status = () => { G.asks++; return { profile: null, image: 'off', llm: ['llm', 'code'].includes(G.st.engine), code: false, ws: true, chat_model: MODEL, code_model: MODEL, same_model: true, busy: G.line.length, switching: null, pending: 0, tasks: 0, saved: gallery.length,
    cost: { today_c: 19.8, idle_c: 3.4, w: 80 }, answering: 0, clip: null, parked: true, queue: true, wish: null, holds: [], running: G.line.map(j => ({ id: j.id, kind: j.kind, state: j.state, title: j.title, mode: j.mode, body: j.body })),
    installed: { music: true, edit: true, upscale: true, video: true, voice: true, fast: true, slow: true, code: true, clip: true, cad: true, image: true }, ...G.st }; };
  const manage = require('./manage_fake').start(G, (...k) => say(...(k.length ? k : ['manage'])));
  const said = { status, jobs: () => ({ jobs: G.line, ended: G.ended, stopped: G.stopped }), downloads: () => ({ list: G.down, free: G.free }), manage: () => manage.works, network: () => ({ mode: G.net && G.net.mode || 'connected' }) };
  const write = (r, k) => r.write(`id: t-${++n}\nevent: ${k}\ndata: ${JSON.stringify(said[k]())}\n\n`);
  const say = (...k) => { for (const r of streams) for (const x of k.length ? k : Object.keys(said).filter(x => x !== 'network' || G.net && G.net.mode)) write(r, x); };
  // G.v: another version of every script. G.late: so long the next frame.js takes. G.swFirst: runs before sw.js, to play a device whose store is full or broken.
  const web = f => (f === 'sw.js' && G.swFirst || '') + fs.readFileSync(path.join(WEB, f), 'utf8') + (G.v && /^(?!sw).*\.js$/.test(f) ? `\n/* version ${G.v} */` : ''), hash = f => crypto.createHash('sha256').update(web(f)).digest('hex').slice(0, 12);
  const page = (name, choice, how) => {   // page.rs
    let t = web(name);
    if (name === 'frame.html') { const i = web('index.html'); t = t.replace(/<!-- The head of index\.html[^]*?-->/, () => i.slice(i.indexOf('<head>') + 6, i.indexOf('<!-- end of what frame.html takes over -->'))); }
    if (choice !== 'old') t = t.replace('<html lang="en"', `<html lang="en" data-frame="${choice}"${G.manage ? ` data-manage="${G.manage}"` : ''}${G.login && G.login.on ? ' data-login=""' : ''}`);
    if (G.setup && name === 'frame.html') t = t.replace('<html lang="en"', `<html lang="en" data-setup="${G.setup}"`);   // setup's screens are the frame's own (setup-new.js)
    t = t.replace(/(href="|src="|": ")(\/[\w-]+\.(?:js|css))"/g, (all, a, n) => fs.existsSync(path.join(WEB, n)) ? `${a}${n}?v=${hash(n)}"` : all);
    const word = k => new RegExp(`const ${k}: &str = "(.+)";`).exec(RS)[1].replace(/\\"/g, '"');   // as page.rs writes it
    { const set = (G.ui && G.ui.brand || UI.brand).accent, c = /^#[0-9a-f]{6}$/i.test(set || '') ? set : how === 'ASKS' || how === 'HANDED' || how === 'FULL' ? word('COLOR') : ''; if (c) t = t.replace('<html lang="en"', `<html lang="en" data-accent style="--accent:${c}"`); }
    return (t + (G.mark || '') + (G.each ? `<!-- ${Math.random()} -->` : '')).replace(word('TAG'), () => how && how !== 'FULL' ? word(how) : `<script>window.NORTHSTAR_UI = ${JSON.stringify({ ...UI, ...G.ui })};</script>`);
  };
  const server = http.createServer((q, r) => {
    const u = new URL(q.url, 'http://x'), p = u.pathname, post = q.method === 'POST';
    const send = (code, type, body, more = {}) => { r.writeHead(code, { 'content-type': type, 'cache-control': 'no-store', ...more }); r.end(body); };
    const json = (o, code = 200) => send(code, 'application/json', JSON.stringify(o));
    if (G.hang) return;                                      // no answer at all, and the open line goes quiet too
    if (G.code) return send(G.code, 'text/plain', '');       // something in between answers, because Northstar itself is off
    if (G.away && p !== "/" && !/^\/[\w-]+\.(js|css)$/.test(p)) return q.socket.destroy();
    const file = /^\/[\w-]+\.(js|css|webmanifest|svg|png)$/.test(p) && path.join(WEB, p);
    if (p === G.no) return send(404, 'text/plain', '');
    if (p === '/frame.js' && G.broken) return send(200, TYPES.js, 'import "nowhere";');   // never kept: a repaired one has another name
    if (p === '/frame.js' && G.late) { const ms = G.late; G.late = 0; return setTimeout(() => server.emit('request', q, r), ms); }
    if (file && fs.existsSync(file)) return /\.(js|css)$/.test(p) ? send(200, TYPES[p.split('.').pop()], web(p.slice(1)), u.searchParams.get('v') === hash(p.slice(1)) ? { 'cache-control': 'public, max-age=31536000, immutable' } : {}) : send(200, TYPES[p.split('.').pop()], fs.readFileSync(file));
    // The sign-in is on, and this browser isn't in (G.login.out; engine-room\src\login\page.rs): the sign-in page in the place of every page, and nothing else.
    const L = G.login, closed = L && L.on && L.out, state = () => ({ on: !!(L && L.on), in: !closed, files: false, broken: false, password: true, passkey: false, elsewhere: false, recover: false, wait: 0 });
    if (p === '/api/v1/login' || p === '/api/v1/login/state') return json(state()); if (p === '/api/v1/login/here') return closed ? send(401, 'application/json', '{}', { 'x-northstar-login': '1' }) : json({ on: state().on, after: 0 });
    if (p === '/login' || closed && p === '/') { const b = f => fs.readFileSync(path.join(WEB, f), 'utf8'); return send(p === '/' ? 401 : 200, TYPES.html, b('login.html').replace('<link rel="stylesheet" href="/login.css">', () => `<style>${b('look.css')}\n${b('login.css')}</style>`).replace('<script src="/login.js"></script>', () => `<script>${b('login.js')}</script>`), { 'x-northstar-login': '1' }); }
    if (closed && p !== '/api/v1/login/in') return send(401, 'application/json', '{}', { 'x-northstar-login': '1' });
    if (p === '/') {
      if (G.insideLate && q.url === '/?inside=1') { const ms = G.insideLate; G.insideLate = 0; return setTimeout(() => server.emit('request', q, r), ms); }   // the page inside is asked for, and this is how long its answer takes
      if (G.gone) return q.socket.destroy(); if (G.slow) return setTimeout(() => { const s = G.slow; G.slow = 0; server.emit('request', q, r); G.slow = s; }, G.slow);
      const mine = /northstar-frame=(new|old)/.exec(q.headers.cookie || ''), on = G.frame !== 'old' && (mine ? mine[1] : G.frame) === 'new';
      if (G.noInside && u.searchParams.has('inside')) return send(200, TYPES.html, '<!doctype html><html lang="en" data-frame="new"><title>nothing</title></html>');
      const framed = on && !u.searchParams.has('inside') && !u.searchParams.has('full'), html = page(framed ? 'frame.html' : 'index.html', G.frame, framed ? 'ASKS' : G.frame !== 'old' && u.search === '?inside=1' ? 'HANDED' : G.frame !== 'old' && u.search === '?full=1' ? 'FULL' : G.waits ? 'WAITS' : '');
      return send(200, TYPES.html, html, { 'cache-control': G.login && G.login.on ? 'no-store' : 'no-cache', 'content-security-policy': require('./csp').rule(html, q.headers.host) });
    }
    if (p === '/api/v1/live') {
      if (!G.live) return json({ error: 'not found' }, 404);
      r.writeHead(200, { 'content-type': 'text/event-stream', 'cache-control': 'no-store' }); streams.add(r); q.on('close', () => streams.delete(r));
      for (const k in said) write(r, k); return;
    }
    let body = ''; q.on('data', d => { body += d; }); q.on('end', () => {
      let b = {}; try { b = JSON.parse(body); } catch {}
      if (p === '/api/v1/login/in') { const is = L && b.password === L.word; if (is) L.out = false; return is ? json({ ok: true }) : json({ error: 'That password isn\'t right.' }, 403); }
      if (p === '/gw/ui.js') return G.noUi ? json({ error: 'starting' }, 503) : json({ ...UI, ...G.ui });
      if (p.startsWith('/api/v1/manage') && G.manage) { if (post) G.did.push([p, b]); return void Promise.resolve(manage.answer(p.slice(15), b, post, u)).then(([code, o]) => json(o, code)); }
      if (G.manage && manage.has(p)) { if (post) G.did.push([p, b]); return void manage.other(p, b, post, u).then(([code, o]) => json(o, code)); }
      if (p === '/gw/debug') { G.debug.push(...(b.lines || [])); return json({ ok: true }); }
      if (p === '/gw/status') return json(status());
      if (p === '/api/v1/jobs') return json(said.jobs());
      if (p === '/api/v1/version') return json({ version: '1.0.0-test', commit: 'abc1234' });
      if (p === '/api/v1/frame' && post) return G.frame === 'old' ? json({ error: 'switched off' }, 409) : send(200, 'application/json', '{"ok":true}', { 'set-cookie': `northstar-frame=${b.use}; Path=/; Max-Age=31536000; SameSite=Lax; HttpOnly` });
      if (post) {
        G.did.push([p, b]); if (G.fail) return json({ error: G.fail }, 500);
        const kind = { '/sdcpp/v1/img_gen': 'img_gen', '/sdcpp/v1/vid_gen': 'vid_gen', '/gw/voice/tts': 'voice', '/gw/music': 'music' }[p];
        if (kind) { const id = q.headers['x-northstar-ask'] || 'j_' + n; G.line.push({ id, kind, state: G.line.length ? 'waiting' : 'loading', asked: Date.now(), changed: Date.now(), title: b.prompt || b.text, mode: '', body: { prompt: b.prompt } }); say(); return json(kind.endsWith('_gen') ? { id, status: 'queued' } : { task: id }, 202); }
        const [, id, what] = p.match(/^\/api\/v1\/jobs\/(\w+)\/(now|stop|again)$/) || [];
        if (what === 'again') { const j = G.ended.find(j => j.id === id); if (!j) return json({ error: 'gone' }, 404); G.ended = G.ended.filter(x => x !== j); G.line.push({ ...j, id: j.id + 'x', state: 'waiting', why: undefined }); }
        if (what === 'stop') G.line = G.line.filter(j => j.id !== id);
        if (what === 'now') { const i = G.line.findIndex(j => j.id === id); if (i >= 0) G.line.unshift(...G.line.splice(i, 1)); }
        if (p === '/api/v1/jobs/clear') G.ended = G.ended.filter(j => j.state !== 'failed');
        if (p === '/gw/unload') { if (G.inUse && !b.force) return json({ error: 'in-use' }, 409); G.st = { engine: 'off', ready: false }; }
        if (p === '/gw/use') { G.uses.push(b); return json({ ok: true, switching: true }, 202); }
        say(); return json({ ok: true });
      }
      if (/\/(t|x)\d+\.(jpg|png)$/.test(p)) return send(200, TYPES.svg, PIC(+p.match(/(\d+)\.\w+$/)[1]));
      if (p === '/gw/gallery') return json({ items: gallery, count: gallery.length });
      if (p === '/gw/chats') return json({ chats: TITLES.map((title, i) => ({ id: 'c_' + (i + 1), title, created: now - (i + 1) * 9e6, updated: now - (i + 1) * 6e6, count: 4 })) });
      if (/^\/gw\/chats\/c_\d$/.test(p)) return json({ id: p.slice(10), title: TITLES[p.slice(12) - 1], created: now - 9e6, updated: now - 6e6, messages: TALK });
      if (p === '/gw/notify') return json({ on: false, topic: 'test', server: 'https://ntfy.sh', details: false, types: {}, labels: { image: 'Pictures', video: 'Videos' }, quiet: { on: false, from: '22:00', to: '07:00' } });
      if (p === '/gw/memory') return json({ enabled: true, items: [] });
      if (p === '/gw/search') return json({ enabled: true, installed: true, running: true, preview: true, fetch: true, engines: ['duckduckgo'], allEngines: ['duckduckgo'], route: 'tor', code: 'private', codeWaits: false });
      if (p === '/gw/code/projects') return json({ root: 'C:\\Northstar\\Code', port: 8443, localPort: server.address().port, publicHost: 'northstar.test', projects: ['demo', 'notes-app', 'site'].map((name, i) => ({ name, path: 'C:\\Northstar\\Code\\' + name, git: !i, modified: now - i * 864e5 })) });
      if (p === '/gw/code/all') return json({ projects: ['demo', 'notes-app'].map((name, i) => ({ name, path: 'C:\\Northstar\\Code\\' + name, bytes: 2e6, files: 12, modified: now - i * 864e5 })), bytes: 4e6, free: 300 * GB });
      if (p === '/gw/code/chats') return json({ chats: [{ id: 'ses_demo1', title: 'Demo chat', updated: now }] });
      const files = k => Array.from({ length: k }, (_, i) => ({ path: `model-${i}.gguf`, file: `model-${i}.gguf`, name: i ? `Test Model ${i}` : MODEL, dir: '', bytes: (4 + i * 3) * GB, used: i ? [] : ['Chat', 'Code'], complete: true, parts: 1 }));
      if (p === '/gw/code/models') return json({ models: files(3), current: 'model-0.gguf' });
      if (p === '/gw/code/settings') return json(require('./mock').codeSettings());
      if (p === '/gw/code/tree') return json({ project: 'demo', path: 'C:\\Northstar\\Code\\demo', files: [], count: 0, bytes: 0, last: 0, truncated: false });
      if (p === '/gw/energy') return json(require('./mock').energy());
      if (p === '/gw/energy/details') return json(require('./mock').energyDetails());
      if (p === '/gw/models/engine') return json({ engine: 'llama', magnitude: { found: '', exe: '', port: 8091, limit: 300 } });
      if (p === '/gw/models') return json({ llm: { dir: 'C:\\E\\models', files: files(4) }, image: { dir: 'C:\\E\\image-models', folders: ['vae'], files: [] }, free: 300 * GB, hf_token: false, downloads: [], engines: [], storage: [{ key: 'studio', label: 'Studio creations', path: 'C:\\N\\Studio', bytes: 5 * GB, files: 120 }] });
      if (p.startsWith('/sdcpp/v1/jobs/')) return json({ id: p.split('/').pop(), status: 'queued', state: 'waiting', queue_position: 0, progress: null });
      if (p === '/gw/setup') return json({ first: !!(G.ui && G.ui.setup), gpu: 'Test GPU', vram_gb: 12, ram_gb: 32, free: 300 * GB, ctx: 32768, cpu_moe: -1, appName: 'Northstar', accent: '', density: '', startView: 'chat', shortcuts: require('./mock').shortcuts(), checks: [] });
      if (p.startsWith('/gw/task/')) return json({ id: p.split('/').pop(), status: 'running', stage: 'waiting', queue_position: 1 });
      if (p === '/__northstar/check') return send(204, 'text/plain', '');
      if (p.startsWith('/gw/') || p.startsWith('/llm/')) return json({});
      if (p.startsWith('/server/') || u.searchParams.has('directory') || /^\/[\w-]+\/session/.test(p)) return send(200, TYPES.html, '<!doctype html><title>OpenCode</title><body style="margin:0;background:#101820;color:#fff;font:16px sans-serif"><main style="padding:16px"><div contenteditable="true">A made-up workspace</div></main>');
      send(404, 'text/plain', '');
    });
  });
  const beat = setInterval(() => { if (!G.hang) for (const r of streams) r.write('event: here\ndata: {}\n\n'); }, 1000); beat.unref();
  await new Promise(done => server.listen(port, '127.0.0.1', done));
  return { G, say, streams, lock() { G.login.out = true; for (const r of streams) r.write('event: locked\ndata: {}\n\n'); }, url: `http://127.0.0.1:${server.address().port}`, drop() { for (const r of streams) r.destroy(); streams.clear(); }, stop() { clearInterval(beat); this.drop(); server.closeAllConnections(); return new Promise(done => server.close(done)); } };
};
if (require.main === module) exports.start(+process.argv[2] || 1260).then(f => console.log(f.url));
