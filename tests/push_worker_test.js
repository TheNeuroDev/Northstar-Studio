// What this device does with a notification (the end of desktop\web\sw.js), without a browser: it is shown, your computer hears that it came,
// also later when it can't be reached, and a press opens the right section.     node tests\push_worker_test.js
'use strict';
const fs = require('fs'), path = require('path'), vm = require('vm');
let fails = 0; const ok = (what, yes, got) => { if (!yes) fails++; console.log(`${yes ? 'ok  ' : 'FAIL'} ${what}${yes || got === undefined ? '' : ' -> ' + JSON.stringify(got)}`); };
function phone() {
  const on = {}, stores = new Map(), W = { shown: [], sent: [], opened: [], windows: [], up: true, full: false, stores };
  const key = q => typeof q === 'string' ? new URL(q, 'https://pc.test').href : q.url;
  const store = n => { if (!stores.has(n)) stores.set(n, new Map()); const s = stores.get(n); return { put: async (q, r) => { if (W.full) throw new Error('full'); s.set(key(q), r); }, match: async q => s.get(key(q))?.clone(), keys: async () => [...s.keys()].map(url => ({ url })), delete: async q => s.delete(key(q)) }; };
  const self = { skipWaiting() {}, clients: { claim() {}, matchAll: async () => W.windows, openWindow: async u => { W.opened.push(u); } }, registration: { showNotification: async (title, o) => { W.shown.push({ title, ...o }); } } };
  const caches = { open: async n => store(n), has: async n => stores.has(n), delete: async n => stores.delete(n) };
  const fetch = async (u, o) => { if (!W.up) throw new TypeError('offline'); W.sent.push([u, o && JSON.parse(o.body)]); return new Response('{}', { status: W.code || 200 }); };
  vm.runInNewContext(fs.readFileSync(path.join(__dirname, '..', 'desktop', 'web', 'sw.js'), 'utf8'), { self, caches, fetch, Response, URL, AbortSignal, location: { origin: 'https://pc.test' }, addEventListener: (t, f) => (on[t] = on[t] || []).push(f), console, Date });
  W.fire = async (t, e) => { const l = []; for (const f of on[t] || []) f({ waitUntil: p => l.push(p), ...e }); await Promise.all(l); };
  W.push = d => W.fire('push', { data: { json: () => { if (d === null) throw new Error('empty'); return d; } } });
  W.came = () => W.sent.filter(s => s[1] && s[1].do === 'came').map(s => s[1].list.map(x => x.id).join());
  return W;
}
(async () => {
  let w = phone();
  await w.push({ id: 'p-a-1', title: 'A picture is ready', body: '', go: 'gallery', silent: false });
  ok('it is shown', w.shown.length === 1 && w.shown[0].title === 'A picture is ready' && w.shown[0].tag === 'p-a-1' && w.shown[0].silent === false, w.shown);
  ok('your computer hears that it came, with the time', w.came().join('|') === 'p-a-1' && w.sent[0][0] === '/api/v1/manage/pings' && Math.abs(w.sent[0][1].list[0].at - Date.now()) < 5000, w.sent);
  ok('and nothing of it stays here', !w.stores.has('northstar-pings'), [...w.stores.keys()]);
  w.up = false; await w.push({ id: 't1-a-1', title: 'Trial 1 of 50' }); await w.push({ id: 't1-a-2', title: 'Trial 2 of 50' });
  ok('without a way to your computer it is shown all the same', w.shown.length === 3 && w.came().length === 1);
  w.up = true; await w.push({ id: 't1-a-3', title: 'Trial 3 of 50' });
  ok('and told with the next one', w.came()[1] === 't1-a-1,t1-a-2,t1-a-3', w.came());
  w.code = 503; await w.push({ id: 't1-a-4' }); w.code = 0; const n = w.sent.length; const told = []; await w.fire('message', { source: { postMessage: m => told.push(m) } });
  ok('or when Northstar is opened, which gets its answer as ever', w.sent.length === n + 1 && w.came().at(-1) === 't1-a-4' && told.length === 1 && 'page' in told[0], [w.came(), told]);
  await w.fire('message', { source: { postMessage() {} } }); ok('each once', w.sent.length === n + 1);
  await w.push(null); ok('one that can\'t be read is shown too: an iPhone takes the permission away otherwise', w.shown.at(-1).title === 'Northstar' && w.sent.length === n + 1);
  w = phone(); w.full = true; await w.push({ id: 'p-a-9' }); ok('a device that is full tells it at once', w.came().join() === 'p-a-9');

  w = phone(); const press = go => w.fire('notificationclick', { notification: { close() { w.closed = true; }, data: { go } } }), win = (url, frameType = 'top-level') => { const c = { url, frameType, focused: 0, told: [], focus: async () => { c.focused++; }, postMessage: m => c.told.push(m) }; return c; };
  await press('code'); ok('a press opens Northstar at the right section', w.opened.join() === '/#code' && w.closed, w.opened);
  const inner = win('https://pc.test/?inside=1', 'nested'), full = win('https://pc.test/?full=1#code'), top = win('https://pc.test/#chat'); w.windows = [inner, full, top]; await press('gallery');
  ok('or goes there in the one that is open', w.opened.length === 1 && top.focused === 1 && top.told[0].go === 'gallery' && !inner.focused && !full.focused, [w.opened, top.told]);
  await press(''); ok('without a section it only comes to the front', top.focused === 2 && top.told.length === 1);
  console.log(fails ? `push_worker_test: ${fails} FAILED` : 'push_worker_test: all passed'); process.exit(fails ? 1 : 0);
})();
