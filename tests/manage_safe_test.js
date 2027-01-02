// The recovery code never lands in what this device keeps: sw.js is played here with a made-up browser, a planted code and every kind of
// request that carries one. And the texts of the page's file say nothing with it.   node tests\manage_safe_test.js
'use strict';
const fs = require('fs'), path = require('path'), vm = require('vm'), web = path.join(__dirname, '..', 'desktop', 'web');
const CODE = '3K7Q-PLNT-ED00-8XWM-4TRG-C2HV-91ZB', HERE = 'http://127.0.0.1:1240'; let fails = 0;
const ok = (n, c, got) => { if (!c) fails++; console.log(`${c ? 'ok  ' : 'FAIL'} ${n}${c || got === undefined ? '' : ' -> ' + JSON.stringify(got)}`); };
(async () => {
  const on = {}, kept = new Map(), url = q => new URL(q.url || q, HERE).href, asked = [];
  const box = { match: async q => kept.get(url(q))?.clone(), put: async (q, r) => { kept.set(url(q), r); }, delete: async q => kept.delete(url(q)), keys: async () => [...kept.keys()].map(u => ({ url: u })) };
  const PAGE = '<html data-frame="new"><i id="sections"></i><script src="/manage-safe.js?v=abc"></script>';
  const fetch = async q => { asked.push(q.url); const u = new URL(q.url); return q.mode === 'navigate' ? new Response(PAGE) : u.pathname.endsWith('.js') ? new Response('// a script', { headers: { 'cache-control': 'public, max-age=31536000, immutable' } }) : new Response(JSON.stringify({ code: CODE, name: 'K7QF' }), { headers: { 'cache-control': 'no-store' } }); };
  const self = { addEventListener: (k, f) => { on[k] = f; }, skipWaiting() {}, clients: { claim: async () => {} } };
  vm.runInNewContext(fs.readFileSync(path.join(web, 'sw.js'), 'utf8'), { self, addEventListener: self.addEventListener, caches: { open: async () => box, delete: async () => kept.clear() }, fetch, location: new URL(HERE), URL, Promise, Object, JSON, console });
  const play = async q => { let mine = null; const waits = []; on.fetch({ request: { method: 'GET', mode: 'cors', ...q, url: HERE + q.url }, respondWith: r => { mine = r; }, waitUntil: p => waits.push(p) }); if (mine) await mine; await Promise.all(waits); return !!mine; };
  ok('the page itself is kept (or this test sees nothing)', await play({ url: '/', mode: 'navigate' }) && await play({ url: '/manage-safe.js?v=abc' }) && kept.size === 2, [...kept.keys()]);
  const api = '/api/v1/manage/safe'; let touched = [];
  for (const q of [{ url: api + '/code', method: 'POST' }, { url: api + '/confirm', method: 'POST' }, { url: api + '/look', method: 'POST' }, { url: api }, { url: api + '/code' }, { url: api + '/code?v=abc' }, { url: api + '/places' }, { url: '/api/v1/live' }]) if (await play(q)) touched.push(q.url);
  ok('no question about the safety copy goes through it', !touched.length, touched);
  const text = (await Promise.all([...kept.values()].map(r => r.clone().text()))).join() + [...kept.keys()].join();
  ok('and the code is in nothing that it keeps', !text.includes(CODE) && !text.includes('PLNT') && kept.size === 2, [...kept.keys()]);
  const js = fs.readFileSync(path.join(web, 'manage-safe.js'), 'utf8').split('\n').filter(l => !l.trim().startsWith('//')).join('\n');
  ok('the page\'s file puts nothing into a store, an address or the log', !/localStorage|sessionStorage|indexedDB|\bstore\b|history\.|location\.|console\.(log|info|warn)|title\s*=.*secret/.test(js));
  ok('the code is named only where it shows and where it is copied', (js.match(/secret\.code/g) || []).length === 2, js.match(/.{20}secret\.code.{20}/g));
  ok('no field with a code is remembered or sent to a spelling service', (js.match(/maxLength: 80/g) || []).length === 2 && (js.match(/autocomplete: 'off', spellcheck: false, autocapitalize: 'characters', maxLength: 80/g) || []).length === 2);
  // The password that an export is offered (manage-move.js): as long as it says, every letter as likely, and never the same twice.
  const make = /export (function password\(\) \{[\s\S]*?\n\})/.exec(fs.readFileSync(path.join(web, 'manage-move.js'), 'utf8'))[1], word = vm.runInNewContext(`(${make})`, { crypto: globalThis.crypto || require('crypto').webcrypto, Uint8Array }), all = Array.from({ length: 4000 }, word), count = {}; for (const c of all.join('').replace(/-/g, '')) count[c] = (count[c] || 0) + 1;
  ok('a password for an export: four groups of four, nothing that looks like something else', all.every(p => /^([a-hjkmnp-z2-9]{4}-){3}[a-hjkmnp-z2-9]{4}$/.test(p)) && new Set(all).size === 4000, all[0]);
  ok('each of its 31 letters is as likely as the others', Object.keys(count).length === 31 && Object.values(count).every(n => Math.abs(n - 64000 / 31) < 300), count);
  if (fails) process.exitCode = 1;
})();
