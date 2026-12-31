// The measuring kit (measure.js) measures what it says: a fake gateway with known faults has to show up in its rows, and
// one without them has to pass. No desktop, no GPU.   node tests/measure_test.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)
const fs = require('fs'), path = require('path'), http = require('http'), { spawn } = require('child_process');
const WEB = path.join(__dirname, '..', 'desktop', 'web'), UI = { labels: { fast: 'Test' }, picker: [['fast', 'Fast', 'test']], steps: { fast: [4, 12, 8, ''] }, engines: {}, startView: 'studio', defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast' };
const STATUS = { engine: 'off', ready: false, profile: null, image: 'off', llm: false, code: false, ws: false, chat_model: 'Test', code_model: 'Test', same_model: true, busy: 0, switching: null, pending: 0, tasks: 0, saved: 1, answering: 0, clip: null, parked: true, running: [], installed: { fast: true, code: true, edit: true, video: true, voice: true, music: true, clip: true } };
// faults: slowOpen (the gallery takes 1.4 s), slowPress (every press works for 150 ms), jank (every scroll works for 70 ms), oneLoop (from the first slow reader on, everyone waits)
const start = fault => new Promise(done => {
  const posts = []; let held = 0; const huge = JSON.stringify({ items: [], count: 0, pad: 'x'.repeat(2e7) });
  const bad = { slowPress: `addEventListener('pointerdown', () => { const t = performance.now(); while (performance.now() - t < 150); });`, jank: `addEventListener('scroll', () => { const t = performance.now(); while (performance.now() - t < 70); }, true);` }[fault] || '';
  const s = http.createServer((q, r) => {
    const p = q.url.split('?')[0], send = (type, b, ms = 0) => setTimeout(() => { r.writeHead(200, { 'Content-Type': type, 'Cache-Control': 'no-store' }); r.end(b); }, ms), json = (o, ms) => send('application/json', JSON.stringify(o), ms);
    if (q.method === 'POST') { posts.push(p); return json({ ok: true }); }
    if (p === '/') return send('text/html', fs.readFileSync(path.join(WEB, 'index.html'), 'utf8').replace('<script src="/gw/ui.js"></script>', () => `<script>window.NORTHSTAR_UI = ${JSON.stringify({ ...UI, setup: fault === 'setup' })};${bad}</script>`));
    const f = path.join(WEB, p.slice(1)); if (/^\/[\w-]+\.(js|css|webmanifest)$/.test(p) && fs.existsSync(f)) return send(p.endsWith('.js') ? 'text/javascript' : p.endsWith('.css') ? 'text/css' : 'application/json', fs.readFileSync(f));
    if (p === '/gw/status') return json(STATUS, held ? 700 : 0);
    if (p === '/gw/health') return json(fault === 'setup' ? { version: 'abc1234', deployed: '' } : { deployed: 'commit test / x' });
    if (p === '/gw/setup') return json({ first: true, appName: 'Northstar', checks: [] });
    if (p === '/gw/gallery') { if (q.headers['accept-encoding']) return q.headers['user-agent'].includes('Mozilla') ? json({ items: [], count: 0 }, fault === 'slowOpen' ? 1400 : 0) : send('application/json', huge); if (fault === 'oneLoop') { held = 1; } return send('application/json', huge); }
    if (p === '/gw/chats') return json({ chats: [] });
    return p.startsWith('/gw/') ? json({}) : (r.writeHead(404), r.end());
  });
  s.listen(0, '127.0.0.1', () => done({ s, posts, url: `http://127.0.0.1:${s.address().port}` }));
});
const kit = (url, only) => new Promise(done => { let o = '', e = ''; const p = spawn(process.execPath, [path.join(__dirname, 'measure.js'), url, '--quick', '--headless', ...(only ? ['--only', only] : [])], { env: process.env }); p.stdout.on('data', d => { o += d; }); p.stderr.on('data', d => { e += d; }); p.on('close', code => { let j = null; try { j = JSON.parse(o.trim().split('\n').pop()); } catch {} done({ code, j, e }); }); });
(async () => {
  let fails = 0; const check = (ok, m, more) => { if (!ok) fails++; console.log(`${ok ? 'ok  ' : 'FAIL'} ${m}${ok || more === undefined ? '' : ': ' + more}`); };
  const runs = [];   // one after the other: side by side they would slow each other down
  for (const [f, only] of [[null], ['slowOpen', 'open'], ['slowPress', 'press'], ['jank', 'scroll'], ['oneLoop', 'crawl'], ['setup', 'press'], ['setup', 'scroll']]) { const g = await start(f), r = await kit(g.url, only); g.s.close(); g.s.closeAllConnections && g.s.closeAllConnections(); runs.push({ f, ...r, posts: g.posts }); }
  const at = (f, id) => ((runs.find(x => x.f === f).j || {}).rows || []).find(x => x.id === id) || {};
  const clean = runs[0]; check(clean.code === 0 && clean.j && ['open', 'open-first', 'open-chat', 'press', 'chat-open', 'scroll', 'crawl'].every(id => at(null, id).n > 0), 'a healthy Northstar gives every row', clean.e);
  check(at(null, 'crawl').ok === true, 'and nobody waits for its slow device', JSON.stringify(at(null, 'crawl')));
  check(clean.j && clean.j.version === 'commit test', 'the version it measured is written down');
  check(runs.every(x => x.posts.every(p => p === '/gw/debug')), 'nothing is saved, loaded or changed', runs.map(x => x.posts.filter(p => p !== '/gw/debug').join()).join());
  check(at('slowOpen', 'open').ok === false && at('slowOpen', 'open').middle > at(null, 'open').middle + 1000, 'a slow gallery shows in the time to open', `${at('slowOpen', 'open').middle} against ${at(null, 'open').middle}`);
  check(at('slowPress', 'press').ok === false && at('slowPress', 'press').middle >= 150, 'work after a press shows in the time to react', JSON.stringify(at('slowPress', 'press')));
  check(at('jank', 'scroll').ok === false, 'work while scrolling shows as late frames', JSON.stringify(at('jank', 'scroll')));
  check(at('oneLoop', 'crawl').ok === false && at('oneLoop', 'crawl').middle >= 700, 'one that waits for a slow device is caught', JSON.stringify(at('oneLoop', 'crawl')));
  const su = runs.filter(x => x.f === 'setup'), rowsOf = x => ((x.j || {}).rows || [])[0] || {};
  check(su.length === 2 && su.every(x => x.code === 0) && rowsOf(su[0]).n > 5 && /setup window closed/.test(rowsOf(su[0]).note) && su[1].j.rows.some(r => r.id === 'scroll' && r.n > 0), 'an unfinished first-time setup: presses and scrolling are measured all the same, and it says so', JSON.stringify(su.map(x => x.j)));
  check(su[0] && su[0].j && su[0].j.version === 'abc1234', "an installed Northstar's own version is written down (no deploy record)");
  console.log(fails ? `measure_test: ${fails} failed` : 'measure_test: all passed'); process.exit(fails ? 1 : 0);
})();
