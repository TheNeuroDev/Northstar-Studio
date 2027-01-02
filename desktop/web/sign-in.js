// What every page does while the sign-in is on (Manage > Sign-in); while it is off this file does nothing. The first script of
// index.html and frame.html, after the star (which waits for nothing), so today's page, the frame and what is inside it all have it. The
// program says that it is on: <html data-login> (engine-room\src\page.rs).
//   - "Sign in first" as the answer to any question: the screen is cleared and the sign-in page opens, which leads back here. Whoever asked
//     hears nothing more, so no page needs an error of its own for it.
//   - "Locked" on the line of news: the same, at once, because this device was signed out (Lock now, a new password, the time without use).
//   - It tells the program that somebody is here: a touch, a key, the mouse. What a page asks by itself doesn't count as that.
//   - A page that comes back after a while, or out of the browser's memory, asks again before it shows anything.
'use strict';
(() => {
  const ask = window.fetch.bind(window), root = document.documentElement, top = window.top, HERE = 20000;
  let gone = false, on = root.hasAttribute('data-login'), after = 0, told = 0, left = 0, raw = root.getAttribute('data-login') || '';
  const cover = is => { for (const d of [root, top.document.documentElement]) d.style.visibility = is ? 'hidden' : ''; };
  function out() {
    if (gone) return; gone = true; cover(true); try { caches.delete('northstar-page').catch(() => {}); } catch {}
    const at = top.location; at.replace('/login?to=' + encodeURIComponent(at.pathname + at.search + at.hash));
  }
  const first = r => r.status === 401 && r.headers.get('x-northstar-login');
  window.fetch = async (...a) => { const r = await ask(...a); if (!first(r)) return r; out(); return new Promise(() => {}); };
  if (window.EventSource) window.EventSource = class extends window.EventSource { constructor(...a) { super(...a); this.addEventListener('locked', out); } };

  function here() {
    if (!on || gone || document.hidden || Date.now() - told < HERE) return; told = Date.now();
    ask('/api/v1/login/here', { method: 'POST', cache: 'no-store' }).then(async r => { if (first(r)) return out(); const s = await r.json(); on = s.on; after = s.after || 0; raw = s.raw || ''; }).catch(() => {});
  }
  for (const k of ['pointerdown', 'pointermove', 'keydown', 'wheel', 'touchmove']) addEventListener(k, e => { if (e.isTrusted) here(); }, { capture: true, passive: true });
  // away: for how long nobody saw it, in milliseconds. back: out of the browser's memory, which may be from before the sign-in was turned on.
  async function look(away, back) {
    if (gone || !on && !back) return; if (on && after && away >= after * 60000) return out();
    cover(true); let s = null; try { s = await (await ask('/api/v1/login', { cache: 'no-store', signal: AbortSignal.timeout(6000) })).json(); } catch {}
    if (gone) return; if (s && s.on && !s.in) return out();
    if (!s && on && back) return top.location.reload();   // nobody knows how old it is, so without an answer it isn't shown
    if (s) on = !!s.on; cover(false); here();   // no answer: it was open a moment ago
  }
  if (top === window) {
    addEventListener('pageshow', e => { if (!e.persisted) return; if (gone) top.location.reload(); else look(1e12, true); });   // gone: it was left covered, and you may be in again
    document.addEventListener('visibilitychange', () => { if (document.hidden) left = Date.now(); else if (left && Date.now() - left > 60000) look(Date.now() - left); });
  }
  // Manage > Sign-in says so when it was turned on or off in this very page.
  window.NorthstarSignIn = (is, minutes) => { on = is; after = minutes; raw = is ? raw : ''; told = 0; here(); };
  // A page in Code's preview has no cookie for what it loads: its address has this device's word in it (code.js, rawUrl).
  window.NorthstarSignIn.raw = () => raw && raw + '/';
  here();
})();
