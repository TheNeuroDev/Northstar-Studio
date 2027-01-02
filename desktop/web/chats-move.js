// Chat: how things come, move and leave (Northstar's motion rules). Nothing is there or gone in one step: a menu grows out of its button, a
// window comes from the button that opened it, a new row makes its room first. Only position, size and transparency move, and every movement
// can turn round halfway. Calm: only soft fades. Off: things are simply there. The timings are in chats.css (:root). Map: AGENTS.md "Code map".
import { sheet, icon } from 'kit';

const root = document.documentElement, still = () => root.dataset.motion === 'off', calm = () => root.dataset.motion === 'calm';
const times = {};
export const time = k => times[k] || (times[k] = parseFloat(getComputedStyle(root).getPropertyValue('--t-' + k)) || 200);
const IN = 'cubic-bezier(.16,.84,.3,1)', OUT = 'cubic-bezier(.3,.5,.7,1)', going = new WeakMap();
// How each kind looks before it is there.
const FAR = { menu: 'scale(.9)', window: 'scale(.86)', message: 'translateY(14px)', row: 'translateY(6px)', left: 'translateX(-28px)', up: 'translateY(28px)', fade: 'none' };

// One movement per element, played forward to come and backward (faster) to leave. A second press turns it round where it is.
function play(e, kind, on, from) {
  let m = going.get(e);
  if (!m || m.kind !== kind) {
    if (m) m.a.cancel();
    const far = calm() ? 'none' : from || FAR[kind] || 'none', t = calm() ? Math.min(320, time(kind)) : time(kind);
    const a = e.animate([{ opacity: 0, transform: far }, { opacity: 1, transform: 'none' }], { duration: t, easing: on ? IN : OUT, fill: 'both' });   // IN played backward would stay and then be gone within one picture
    m = { a, kind }; going.set(e, m); if (!on) a.finish();
  }
  m.on = on; const out = time(kind) / (time(kind + '-out') || time(kind) * .66);
  m.a.updatePlaybackRate(on ? 1 : -out); m.a.play();
  // A page in the background draws nothing, and its movements would never end.
  const end = Promise.race([m.a.finished.catch(() => {}), new Promise(r => setTimeout(r, time(kind) + 150))]);
  return end.then(() => { if (!document.hidden && m.on === on && m.a.playState === 'running') return m.a.finished.catch(() => {}); }).then(() => { if (m.on === on && going.get(e) === m && (m.a.playState === 'finished' || document.hidden)) { going.delete(e); if (on) m.a.cancel(); return true; } return false; });
}
// Where something was called from, as the far end of its way: it grows out of that button.
function out(e, from) {
  if (!from) return '';
  const a = from.getBoundingClientRect ? from.getBoundingClientRect() : from, b = e.getBoundingClientRect(); if (!b.width || !a.width) return '';
  const x = Math.round((a.left + a.width / 2 - b.left - b.width / 2) * .35), y = Math.round((a.top + a.height / 2 - b.top - b.height / 2) * .35);
  return `translate(${x}px,${y}px) scale(.86)`;
}
export function arrive(e, kind = 'row', from = null) { if (still()) return Promise.resolve(true); return play(e, kind, true, out(e, from)); }
// It leaves, and is taken away afterwards unless it was called back meanwhile.
export async function leave(e, kind = 'row', { keep = false } = {}) {
  if (!still() && e.isConnected) { e.inert = true; const gone = await play(e, kind, false); e.inert = false; if (!gone) return false; const m = going.get(e); if (m) { m.a.cancel(); going.delete(e); } }
  if (!keep) e.remove(); return true;
}
// A row opens its room, then shows. And the other way round.
export async function open(e, kind = 'row') {
  if (still() || calm() || !e.isConnected) return arrive(e, kind);
  const h = e.offsetHeight, s = getComputedStyle(e), box = ['marginTop', 'marginBottom', 'paddingTop', 'paddingBottom'].map(k => [k, s[k]]);
  const shut = Object.fromEntries([['height', '0px'], ...box.map(([k]) => [k, '0px'])]), wide = Object.fromEntries([['height', h + 'px'], ...box]);
  e.style.overflow = 'clip';
  const a = e.animate([shut, wide], { duration: time('room'), easing: IN }), done = arrive(e, kind);
  await Promise.race([a.finished.catch(() => {}), new Promise(r => setTimeout(r, time('room') + 150))]); e.style.overflow = ''; return done;
}
export async function shut(e, kind = 'row', { keep = false } = {}) {
  if (still() || calm() || !e.isConnected) return leave(e, kind, { keep });
  const h = e.offsetHeight, s = getComputedStyle(e), box = ['marginTop', 'marginBottom', 'paddingTop', 'paddingBottom'].map(k => [k, s[k]]);
  e.style.overflow = 'clip'; e.inert = true;
  const t = time('row-out'), a = e.animate([Object.fromEntries([['height', h + 'px'], ['opacity', 1], ...box]), Object.fromEntries([['height', '0px'], ['opacity', 0], ...box.map(([k]) => [k, '0px'])])], { duration: t + 60, easing: IN, fill: 'forwards' });
  await Promise.race([a.finished.catch(() => {}), new Promise(r => setTimeout(r, t + 200))]);
  if (keep) { e.hidden = true; e.inert = false; e.style.overflow = ''; a.cancel(); } else e.remove();
  return true;
}
// Replaces what is in a box: the old goes, the new comes. For a few words, or a whole list.
export function swap(e, put) {
  if (still() || !e.isConnected || !e.firstChild) { put(); return; }
  put(); e.animate([{ opacity: .15 }, { opacity: 1 }], { duration: time('word'), easing: 'linear' });
}
// What stands in a place goes while something else comes there: the old fades where it is, over the new. put() fills the place.
export function trade(e, put) {
  if (still() || !e.isConnected || !e.firstChild || !e.checkVisibility()) return put();
  const g = e.cloneNode(false), o = e.offsetParent, at = o && { left: e.offsetLeft, top: e.offsetTop, width: e.offsetWidth, height: e.offsetHeight }; if (!at) return put();
  g.removeAttribute('id'); g.removeAttribute('role'); g.setAttribute('aria-hidden', 'true'); g.classList.add('ghost'); g.append(...e.childNodes); put();
  Object.assign(g.style, { position: 'absolute', margin: 0, gridArea: 'auto', alignSelf: 'start', justifySelf: 'start', ...Object.fromEntries(Object.entries(at).map(([k, v]) => [k, v + 'px'])) }); e.after(g); g.dataset.goes = 1;
  leave(g, 'fade'); arrive(e, 'fade');
}
// The same for two that take turns in one place.
export function instead(a, b) {
  if (still() || !a.checkVisibility()) { a.hidden = true; b.hidden = false; return; }
  const now = { left: a.offsetLeft, top: a.offsetTop, width: a.offsetWidth }; b.style.cssText = ''; b.hidden = false; a.style.cssText = `position:absolute;left:${now.left}px;top:${now.top}px;width:${now.width}px`;
  leave(a, 'fade', { keep: true }).then(gone => { if (gone) { a.hidden = true; a.style.cssText = ''; } }); arrive(b, 'fade');
}
export function word(e, text) { if (e.textContent === text) return; const was = e.textContent; swap(e, () => { e.textContent = text; }); if (!was) arrive(e, 'fade'); }
// Rows that change places glide there; new ones open their room, those that are gone close it.
export function rows(box, want, quiet = false) {
  const now = [...box.children].filter(c => !c.dataset.goes), at = quiet || still() ? null : new Map(now.map(c => [c, c.getBoundingClientRect().top])), fresh = want.filter(w => w.parentNode !== box);
  for (const c of now) if (!want.includes(c)) { if (quiet) c.remove(); else { c.dataset.goes = 1; shut(c); } }
  let next = null; for (let i = want.length - 1; i >= 0; i--) { const w = want[i]; let n = w.nextSibling; while (n && n.dataset && n.dataset.goes) n = n.nextSibling; if (w.parentNode !== box || n !== next) box.insertBefore(w, next); next = w; }
  if (!at) return;
  if (!calm()) for (const [c, top] of at) { if (!c.isConnected || c.dataset.goes) continue; const d = top - c.getBoundingClientRect().top; if (Math.abs(d) > 1 && Math.abs(d) < 2000 && !fresh.length) c.animate([{ transform: `translateY(${d}px)` }, { transform: 'none' }], { duration: time('room'), easing: IN }); }
  for (const f of fresh) open(f);
}

/* ---------------- windows and menus ---------------- */
// A window of the frame (frame-kit.js): from the button which called it, and back there. The list comes from its side.
export const win = (name, title, cls = '', kind = 'window') => sheet(name, title, 'moves ' + cls, { from: FAR[kind], ms: time(kind), out: time(kind + '-out') });

// A small menu beside its button. items: [{ icon, text, marks (small grey pictures, each [icon, words]), note, on (a switch: true or false), danger, run }]
let menuNow = null;
export function menu(by, items, { above = false, right = false } = {}) {
  if (menuNow) { const same = menuNow.by === by; menuNow.close(); if (same) return null; }
  const m = document.createElement('div'); m.className = 'menu-pop'; m.setAttribute('role', 'menu'); m.tabIndex = -1;
  const close = async (focus = false) => { if (menuNow !== me) return; menuNow = null; by.setAttribute('aria-expanded', 'false'); removeEventListener('pointerdown', off, true); removeEventListener('resize', close); if (focus) by.focus(); await leave(m, 'menu'); };
  const off = e => { if (!m.contains(e.target) && !by.contains(e.target)) close(); };
  const me = menuNow = { by, close, m };
  const can = () => l.filter(b => !b.disabled), l = items.filter(Boolean).map(i => {
    const b = document.createElement('button'); b.type = 'button'; b.className = 'menu-row' + (i.danger ? ' danger' : ''); b.setAttribute('role', i.on == null ? 'menuitem' : 'menuitemcheckbox'); if (i.on != null) b.setAttribute('aria-checked', i.on);
    if (i.icon) b.append(i.icon); const t = document.createElement('span'); t.textContent = i.text; b.append(t);
    for (const [d, words] of i.marks || []) { const s = icon(d); s.classList.add('mark'); s.removeAttribute('aria-hidden'); s.setAttribute('role', 'img'); s.setAttribute('aria-label', words); const w = document.createElementNS('http://www.w3.org/2000/svg', 'title'); w.textContent = words; s.prepend(w); t.append(s); }
    if (i.note) { const s = document.createElement('small'); s.textContent = i.note; t.append(s); }
    if (i.on != null) { const s = document.createElement('i'); s.className = 'switch'; b.append(s); }
    b.disabled = !!i.off; b.onclick = () => { if (i.on != null) { i.on = !i.on; b.setAttribute('aria-checked', i.on); i.run(i.on); setTimeout(() => close(true), still() ? 0 : 220); } else { close(true); i.run(); } }; return b;
  });
  m.append(...l); (by.closest('dialog') || document.body).append(m);
  const r = by.getBoundingClientRect(), w = m.offsetWidth, h = m.offsetHeight, gap = 6, x = Math.max(8, Math.min(innerWidth - w - 8, right ? r.right - w : r.left));
  const up = above || r.bottom + h + gap > innerHeight - 8 && r.top - h - gap > 8; m.style.left = x + 'px'; m.style.top = Math.max(8, up ? r.top - h - gap : Math.min(r.bottom + gap, innerHeight - h - 8)) + 'px';
  m.style.transformOrigin = `${Math.round(r.left + r.width / 2 - x)}px ${up ? '100%' : '0'}`;
  by.setAttribute('aria-expanded', 'true'); arrive(m, 'menu'); addEventListener('pointerdown', off, true); addEventListener('resize', close);
  m.addEventListener('keydown', e => {
    const on = can(), at = on.indexOf(document.activeElement), to = { ArrowDown: at + 1, ArrowUp: at < 0 ? on.length - 1 : at - 1, Home: 0, End: on.length - 1 }[e.key];
    if (to != null) { e.preventDefault(); on[(to + on.length) % on.length]?.focus(); } else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); close(true); } else if (e.key === 'Tab') close();
  });
  (can()[0] || m).focus({ preventScroll: true }); return me;
}
