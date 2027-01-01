// Northstar's frame: keeps the page on this device, so it opens at once, without the black moment while your computer is asked for it.
// The kept copy is only what stands there during the star. The page is asked for in the same moment, and when it is another one by now,
// it is kept instead and opened before the star goes (frame.js), so nobody works in an old version. Only the frame, the page inside it
// and their scripts and styles are kept; what you make and write never is, nor your settings or the names of your models (page.rs leaves them out, frame-kit.js asks for them).
// With the sign-in on the program marks the page as one that nobody keeps (no-store). A device that can't keep anything (full, or its store is
// broken) gets the page from your computer every time, as without this file. Map: AGENTS.md "Code map".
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
