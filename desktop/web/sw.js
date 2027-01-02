// Northstar's frame: keeps the page on this device, so it opens at once, without the black moment while your computer is asked for it.
// The kept copy is only what stands there during the star. The page is asked for in the same moment, and when it is another one by now,
// it is kept instead and opened before the star goes (frame.js), so nobody works in an old version. Only the frame, the page inside it
// and their scripts and styles are kept; what you make and write never is, nor your settings or the names of your models (page.rs leaves them out, frame-kit.js asks for them).
// With the sign-in on the program marks the page as one that nobody keeps (no-store). A device that can't keep anything (full, or its store is
// broken) gets the page from your computer every time, as without this file. At its end: notifications. Map: AGENTS.md "Code map".
'use strict';
const KEEP = 'northstar-page', PAGES = ['/', '/?inside=1'];
addEventListener('install', () => self.skipWaiting());
addEventListener('activate', e => e.waitUntil(self.clients.claim()));
addEventListener('fetch', e => {
  const q = e.request, u = new URL(q.url), at = u.pathname + u.search; if (q.method !== 'GET' || u.origin !== location.origin) return;
  if (q.mode === 'navigate') { if (PAGES.includes(at)) e.respondWith(page(e, at)); }
  else if (/^\/[\w-]+\.(js|css)\?v=\w+$/.test(at)) e.respondWith(file(q));   // its address says what is in it, so it never gets old
});
// The store. Whatever goes wrong with it, the page only finds nothing there.
const box = () => caches.open(KEEP).catch(() => null);
const find = async (b, q) => { try { return b ? await b.match(q) : undefined; } catch { return undefined; } };
const forget = () => caches.delete(KEEP).catch(() => {});
let keeps = true;   // false: the page may not be kept, so its files aren't either (the browser has them by their address)
let trust = true;   // false: what is kept may be old and can't be replaced, so it is not used any more
let fresh = false;   // the frame was replaced, and the page inside not yet
// Is what stands there still the right one? The frame asks as soon as the page inside it is there too, and for itself alone ('first') right away.
const checks = {};   // per page: a promise of 'same', 'new' or 'away'
addEventListener('message', e => e.waitUntil(Promise.all(e.data === 'first' ? [checks['/']] : Object.values(checks)).then(l => e.source.postMessage({ first: e.data === 'first',  page: l.includes('new') ? 'new' : l.includes('away') ? 'away' : 'same', kept: trust }))));
async function page(e, at) {
  const b = await box(), had = trust ? await find(b, at) : undefined, was = had ? await had.clone().text().catch(() => null) : null;
  const news = (async () => {
    const r = await fetch(e.request), no = r.status === 401 || r.status === 403;
    // Northstar itself is off or starts, and something in between says so (Tailscale: 502). That is no news about the page.
    if (!r.ok && !no) return [r, 'away'];
    const t = no ? '' : await r.clone().text();
    if (!/<html[^>]* data-frame=/.test(t) || (at === '/' && !t.includes('id="sections"'))) { await forget(); return [r, 'new']; }   // the new look is off, or this device may not come in any more
    keeps = !/no-store/.test(r.headers.get('cache-control') || ''); if (!keeps) { if (had) await forget(); return [r, had ? 'new' : 'same']; }
    if (t === was) return [r, 'same'];
    // The two are never of different versions. Another frame, or one that wasn't kept: the page inside is asked for, too. Another page inside, and the frame is not a
    // new one that came just before it: then the update came between the two questions, and the frame is asked for the next time.
    if (b && (at === '/' || had && !fresh)) await b.delete(PAGES[at === '/' ? 1 : 0]).catch(() => {});
    fresh = at === '/';
    try { await b.put(at, r.clone()); trust = true; } catch { trust = false; await forget(); }
    await tidy(b).catch(() => {});
    return [r, 'new'];
  })();
  checks[at] = news.then(([, is]) => had || is === 'away' ? is : 'same', () => 'away'); e.waitUntil(checks[at]);
  return had || (await news)[0];
}
async function file(q) {
  const b = await box(), had = await find(b, q); if (had) return had;
  const r = await fetch(q);
  // An address of another version gets today's file, and may not keep it (page.rs says which is which).
  if (b && keeps && r.ok && /immutable/.test(r.headers.get('cache-control') || '')) b.put(q, r.clone()).catch(() => {});
  return r;
}
// Scripts and styles that neither page uses any more.
async function tidy(b) {
  const pages = []; for (const p of PAGES) { const r = await b.match(p); if (!r) return; pages.push(await r.text()); }
  for (const q of await b.keys()) { const u = new URL(q.url), at = u.pathname + u.search; if (/\?v=/.test(at) && !pages.some(t => t.includes(at))) await b.delete(q); }
}

/* ---------------- notifications (Settings > Remote access, Phone notifications, engine-room\src\manage\push.rs) ---------------- */
// Shown whatever else is going on: an iPhone takes the permission away from a page that gets one and shows nothing. Each one is told to
// your computer. While that can't be reached, it waits here and is told with the next one, or when Northstar is opened.
const CAME = 'northstar-pings';
addEventListener('push', e => {
  let d = {}; try { d = e.data.json(); } catch {}
  const o = { body: d.body || '', tag: d.id, data: { go: d.go || '' }, icon: '/icon-192.png', badge: '/icon-192.png', silent: !!d.silent };
  e.waitUntil(Promise.all([self.registration.showNotification(d.title || 'Northstar', o), d.id ? came(d.id, Date.now()) : null]));
});
async function came(id, at) {
  try { await (await caches.open(CAME)).put('/came/' + encodeURIComponent(id), new Response(JSON.stringify({ id, at }))); } catch { return post([{ id, at }]).catch(() => {}); }   // no room to keep it: told at once, or not at all
  await report();
}
const post = list => fetch('/api/v1/manage/pings', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ do: 'came', list }), signal: AbortSignal.timeout(15000) }).then(r => { if (!r.ok) throw new Error(r.status); });
async function report() {
  try {
    if (!await caches.has(CAME)) return; const b = await caches.open(CAME), l = await b.keys(); if (!l.length) return;
    await post(await Promise.all(l.map(async q => (await b.match(q)).json()))); for (const q of l) await b.delete(q);
    if (!(await b.keys()).length) await caches.delete(CAME);
  } catch {}
}
addEventListener('message', e => e.waitUntil(report()));   // the page asks something each time it opens
// A press opens what it was about: in the Northstar that is open already, else in a new one.
addEventListener('notificationclick', e => {
  e.notification.close(); const go = (e.notification.data || {}).go || '';
  e.waitUntil((async () => {
    const l = await self.clients.matchAll({ type: 'window', includeUncontrolled: true }), c = l.find(c => c.frameType !== 'nested' && new URL(c.url).pathname === '/' && !new URL(c.url).search);
    if (!c) return self.clients.openWindow('/' + (go && '#' + go));
    await c.focus().catch(() => {}); if (go) c.postMessage({ go });
  })());
});
