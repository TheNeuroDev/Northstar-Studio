// Northstar's frame: keeps the page on this device, so it opens at once, without the black moment while your computer is asked for it.
// The kept copy is only what stands there during the star. The page is asked for in the same moment, and when it is another one by now,
// it is kept instead and opened before the star goes (frame.js), so nobody works in an old version. Only the frame, the page inside it
// and their scripts and styles are kept; what you make and write never is. Map: AGENTS.md "Code map".
'use strict';
const KEEP = 'northstar-page', PAGES = ['/', '/?inside=1'];
addEventListener('install', () => self.skipWaiting());
addEventListener('activate', e => e.waitUntil(self.clients.claim()));
addEventListener('fetch', e => {
  const q = e.request, u = new URL(q.url), at = u.pathname + u.search; if (q.method !== 'GET' || u.origin !== location.origin) return;
  if (q.mode === 'navigate') { if (PAGES.includes(at)) e.respondWith(page(e, at)); }
  else if (/^\/[\w-]+\.(js|css)\?v=\w+$/.test(at)) e.respondWith(file(q));   // its address says what is in it, so it never gets old
});
// Is what stands there still the right one? The frame asks as soon as the page inside it is there too.
const checks = {};   // per page: a promise of 'same', 'new' or 'away'
addEventListener('message', e => e.waitUntil(Promise.all(Object.values(checks)).then(l => e.source.postMessage({ page: l.includes('new') ? 'new' : l.includes('away') ? 'away' : 'same' }))));
async function page(e, at) {
  const box = await caches.open(KEEP), had = await box.match(at), was = had ? await had.clone().text() : null;
  const news = (async () => {
    const r = await fetch(e.request), t = r.ok ? await r.clone().text() : '';
    if (!t || !/<html[^>]* data-frame=/.test(t) || (at === '/' && !t.includes('id="sections"'))) await caches.delete(KEEP);   // the new look is off, or this device may not come in any more
    else if (t !== was) { await box.put(at, r.clone()); await tidy(box); }
    return [r, t === was];
  })();
  checks[at] = news.then(([, same]) => !had || same ? 'same' : 'new', () => 'away'); e.waitUntil(checks[at]);
  return had || (await news)[0];
}
async function file(q) {
  const box = await caches.open(KEEP), had = await box.match(q); if (had) return had;
  const r = await fetch(q); if (r.ok) box.put(q, r.clone()).catch(() => {});
  return r;
}
// Scripts and styles that neither page uses any more.
async function tidy(box) {
  const pages = []; for (const p of PAGES) { const r = await box.match(p); if (!r) return; pages.push(await r.text()); }
  for (const q of await box.keys()) { const u = new URL(q.url), at = u.pathname + u.search; if (/\?v=/.test(at) && !pages.some(t => t.includes(at))) await box.delete(q); }
}
