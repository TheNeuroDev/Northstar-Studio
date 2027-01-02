// Northstar's frame: the small things that its other files share. Map: AGENTS.md "Code map".
export const $ = (s, at = document) => at.querySelector(s);
// The page's settings: labels, names, is this the first start. frame.html asks for them while it opens; they never stand in the page that
// is kept on this device (sw.js). Your computer may be off, so this waits for them, and the frame opens meanwhile.
export let UI = {};
const ask = () => fetch('/gw/ui.js', { cache: 'no-store', signal: AbortSignal.timeout(20000) }).then(r => r.ok ? r.json() : null).catch(() => null);
let fresh = null;
export async function settings() { for (let p = window.NORTHSTAR_UI || ask(); ; p = ask()) { const v = await p; if (v) return UI = fresh = v; await wait(1000); } }
// For the page inside, which needs them before its first script. When it loads once more they are asked for anew.
export function uiNow() {
  if (!fresh) try { const q = new XMLHttpRequest(); q.open('GET', '/gw/ui.js', false); q.send(); if (q.status === 200) fresh = UI = JSON.parse(q.responseText); } catch {}
  fresh = null; return UI;
}
export const phone = matchMedia('(max-width: 640px)');
export const wait = ms => new Promise(r => setTimeout(r, ms));
export function el(tag, cls, text) { const n = document.createElement(tag); if (cls) n.className = cls; if (text != null) n.textContent = text; return n; }
export function icon(d) { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); s.setAttribute('viewBox', '0 0 24 24'); s.setAttribute('aria-hidden', 'true'); s.innerHTML = d; return s; }   // d: only ever a drawing from this program
export function button(cls, text, press, d) { const b = el('button', cls); b.type = 'button'; if (d) b.append(icon(d)); if (text) b.append(el('span', null, text)); b.onclick = press; return b; }
// Money as an amount in the person's own currency and way of writing. Less than its smallest coin says so instead of 0.
export function cash(n, cur) {
  const how = c => new Intl.NumberFormat(undefined, { style: 'currency', currency: c, currencyDisplay: 'narrowSymbol' }); let f; try { f = how(cur || 'USD'); } catch { f = how('USD'); }
  const least = 10 ** -f.resolvedOptions().maximumFractionDigits; return n > 0 && n < least ? 'under ' + f.format(least) : f.format(+n || 0);
}
export const store = {
  get(k, or) { try { const v = localStorage.getItem('northstar.' + k); return v == null ? or : JSON.parse(v); } catch { return or; } },
  set(k, v) { try { localStorage.setItem('northstar.' + k, JSON.stringify(v)); } catch {} },
};
// An answer as an object, or an error with the computer's own words in it. Nothing waits for ever.
export async function get(url, { body, ms = 10000 } = {}) {
  const how = { cache: 'no-store', signal: AbortSignal.timeout(ms) };
  if (body) Object.assign(how, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
  const r = await fetch(url, how), d = await r.json().catch(() => null);
  if (!r.ok) throw Object.assign(new Error((d && d.error) || `HTTP ${r.status}`), { status: r.status, data: d });
  return d;
}
/* ---------------- how things come and go ---------------- */
// Nothing is suddenly there or suddenly gone. What you open comes from the button you pressed and goes back to it, a little faster; what
// nobody called comes from behind. Only place, size and transparency move, never what you can do meanwhile. Motion "calm": things only
// fade; "off": they are simply there. Times and curves for everything in the frame: AGENTS.md "Nothing pops up".
export const IN = 'cubic-bezier(.16, .84, .3, 1)', motion = () => document.documentElement.dataset.motion || 'full';
const runs = new WeakMap();
export function come(e, { from = 'scale(.9)', ms = 200, out = 160 } = {}) {
  const old = runs.get(e); runs.delete(e); if (motion() === 'off' || !e.animate) return;
  if (old && old.then && old.a.playState === 'running') { old.then = null; old.a.playbackRate = 1; runs.set(e, old); return; }   // called back halfway: it turns around
  const a = e.animate([{ opacity: 0, transform: motion() === 'full' ? from : 'none' }, { opacity: 1, transform: 'none' }], { duration: motion() === 'full' ? ms : Math.min(ms, 320), easing: IN, fill: 'backwards' });
  runs.set(e, { a, out, from, ms, then: null });
}
export function leave(e, then, how = {}) {
  let r = runs.get(e); if (motion() === 'off' || !e.animate || !e.isConnected) return then();
  if (r && r.then) return;
  if (!r || r.a.playState === 'idle') { come(e, how); r = runs.get(e); r.a.finish(); }
  r.then = then; r.a.effect.updateTiming({ fill: 'both' }); r.a.playbackRate = -r.a.effect.getTiming().duration / r.out; r.a.play();
  const end = () => { if (r.then !== then) return; r.then = null; runs.delete(e); then(); r.a.cancel(); };
  r.a.onfinish = end; setTimeout(end, r.out + 250);   // a page in the background doesn't play
}
// The others make room first: what stands under something new, or under what goes, slides to its new place.
export function room(box, change) {
  const was = [...box.children].map(c => [c, c.getBoundingClientRect().top]); change(); if (motion() !== 'full') return;
  for (const [c, y] of was) { const d = c.isConnected && y - c.getBoundingClientRect().top; if (Math.abs(d) > 1) c.animate({ transform: [`translateY(${d}px)`, 'none'] }, { duration: 260, easing: IN }); }
}
// Words that change fade in. They are true at once.
export function word(e, text) { if (e.textContent === text) return; const first = !e.textContent; e.textContent = text; if (!first && motion() !== 'off' && e.animate) e.animate({ opacity: [0, 1] }, { duration: 150 }); }
let pressed = null, when = -1e9; addEventListener('click', e => { pressed = e.target.closest && e.target.closest('button, a'); when = performance.now(); }, true);
// Where it comes from: the button pressed just now, else the middle.
function source(e) {
  const r = e.getBoundingClientRect(), b = performance.now() - when < 1500 && pressed && pressed.isConnected && !e.contains(pressed) ? pressed.getBoundingClientRect() : null;
  e.style.transformOrigin = b && b.width ? `${Math.round(b.left + b.width / 2 - r.left)}px ${Math.round(b.top + b.height / 2 - r.top)}px` : '50% 50%';
}

// What lies over the page and is closed by Back, the last one first: windows of the frame, each with its close(). frame.js adds those of
// the page inside. A window leaves the list in close() itself: the browser's own "close" event comes only later.
export const over = [];
export const heard = new EventTarget();
const tell = () => heard.dispatchEvent(new Event('over'));
// A window of the frame: beside the button that opened it, or from the bottom on a phone. Esc, Back, the cross and a press beside it close it.
export function sheet(name, title, cls = '') {
  const d = el('dialog', 'sheet ' + cls), head = el('div', 'sheet-head'), body = el('div', 'sheet-body'), h = el('h2', null, title);
  h.id = 'sheet-' + name; d.id = name; d.setAttribute('aria-labelledby', h.id);
  const x = button('ib', '', () => me.close(), '<path d="M6 6l12 12M18 6L6 18"/>'); x.setAttribute('aria-label', 'Close');
  head.append(h, x); d.append(head, body); document.body.append(d);
  let from = null;   // only a press that began beside it closes it, not a text selection that ended there
  d.addEventListener('pointerdown', e => { from = e.target; });
  d.addEventListener('click', e => { if (e.target === d && from === d) me.close(); });
  const out = () => { const i = over.indexOf(me); if (i >= 0) { over.splice(i, 1); tell(); } };
  const how = cls === 'menu' ? { ms: 200, out: 160 } : { from: 'scale(.86)', ms: 340, out: 240 };
  const me = {
    d, body, title: h,
    open() { if (d.open) return; const back = d.classList.contains('leaves'); d.classList.remove('leaves'); d.inert = false; d.showModal(); if (!back) source(d); come(d, how); over.push(me); tell(); },
    // It is closed at once, for the keyboard and for the page under it. Only its picture is still on its way back.
    close() { if (!d.open) return; d.close(); out(); if (motion() === 'off') return; d.classList.add('leaves'); d.inert = true; leave(d, () => { d.classList.remove('leaves'); d.inert = false; }, how); },
  };
  d.addEventListener('close', () => { if (!d.open) out(); });
  // Closed with Esc, and what opened it is gone (it was in the page inside): the keyboard goes on at the section, not at the top again.
  d.addEventListener('cancel', e => { e.preventDefault(); me.close(); setTimeout(() => { if (document.activeElement === document.body) $('#sections [aria-current]')?.focus(); }, 60); });
  return me;
}
// The arrow keys inside a group of buttons (tabs, sections, choices): one stop for Tab, arrows move, Home and End jump.
export function arrows(group, items, press = false) {
  group.addEventListener('keydown', e => {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1, Home: -Infinity, End: Infinity }[e.key]; if (!step) return;
    const l = items(), at = l.indexOf(document.activeElement); if (at < 0) return;
    const to = l[step === Infinity ? l.length - 1 : step === -Infinity ? 0 : (at + step + l.length) % l.length];
    e.preventDefault(); to.focus(); if (press) to.click();
  });
}
