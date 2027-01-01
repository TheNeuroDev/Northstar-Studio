// what the very first page of a browser does, with and without the help of a made-up graphics card
const { chromium } = require('playwright-core'), fake = require('./frame_fake.js');
(async () => {
  const args = ['--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream', '--autoplay-policy=no-user-gesture-required'];
  const one = async (b, name, o) => {
    const f = await fake.start(); f.G.chat = true; const c = await b.newContext({ viewport: { width: 1280, height: 860 }, ...o }), p = await c.newPage(), t = Date.now(), log = [], at = () => Date.now() - t;
    p.on('request', r => { const n = r.url().replace(/.*?:\d+/, '').slice(0, 34), s = at(); r.__n = [n, s]; log.push(r.__n); }); for (const k of ['requestfinished', 'requestfailed']) p.on(k, r => { if (r.__n) r.__n.push(at(), k === 'requestfailed' ? 'failed' : ''); }); p.on('console', m => log.push(['console ' + m.text().slice(0, 120), at(), at()])); p.on('pageerror', e => log.push(['error ' + String(e).slice(0, 120), at(), at()]));
    c.on('serviceworker', () => log.push(['worker is there', at(), at()]));
    await p.goto(f.url + '/#chat', { waitUntil: 'commit' }).catch(() => {}); const commit = at(); await p.waitForSelector('#splash.done', { state: 'attached', timeout: 40000 }).catch(() => {});
    console.log(name, 'commit', commit, 'done', at(), 'ready', await p.evaluate(() => performance.getEntriesByName('northstar-ready')[0]?.startTime), JSON.stringify(log.filter(l => !(l[2] - l[1] < 400)))); await c.close(); await f.stop();
  };
  for (const o of [{}, { serviceWorkers: 'block' }, {}]) { const b = await chromium.launch({ channel: 'msedge', args }); await Promise.all([1, 2].map(i => one(b, `page ${i} ${JSON.stringify(o)}`, o))); await one(b, 'page later', o); await b.close(); }
})();
