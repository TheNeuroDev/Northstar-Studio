// Northstar's frame: how it looks and moves on this device: text size, motion, hints. Kept in this browser, because a phone and a
// big screen want different things. The page inside gets the same (inside.js). Map: AGENTS.md "Code map".
import { UI, el, button, get, store, sheet, arrows, come, leave as goes, word, motion as moving, IN } from 'kit';
import { say } from 'say';

const root = document.documentElement, less = matchMedia('(prefers-reduced-motion: reduce)');
const TEXT = { small: .92, normal: 1, large: 1.18 };
export const own = { text: 'normal', motion: '', hints: true, full: false, seen: [], ...store.get('look', {}) };   // motion '': as this device asks for
const motion = () => own.motion || (less.matches ? 'calm' : 'full');
export const moves = () => motion() === 'full';
let inside = () => null;
function use() {
  root.style.fontSize = 16 * (TEXT[own.text] || 1) + 'px'; root.dataset.motion = motion();
  const a = inside(); if (a) pass(a);
}
export function pass(a) { a.look({ text: TEXT[own.text] || 1, motion: motion() }); }
function keep(o) { Object.assign(own, o); store.set('look', own); use(); now.forEach(f => f()); }
less.addEventListener('change', () => { use(); now.forEach(f => f()); });

// The page that is kept on this device (sw.js) is the new look: gone before the old one opens. Its helper stays where it brings notifications.
async function forget() { try { for (const r of await navigator.serviceWorker.getRegistrations()) if (!await r.pushManager?.getSubscription().catch(() => null)) await r.unregister(); await caches.delete('northstar-page'); } catch {} }

// The way back for this device. Where the computer has no new look any more, today's page comes anyway.
export async function leave() {
  try { await get('/api/v1/frame', { body: { use: 'old' } }); } catch (e) { if (![404, 405, 409].includes(e.status)) return void say('That didn\'t work. Try it once more.', { kind: 'error', details: e.message }); }
  await forget(); location.replace('/'); location.reload();
}

/* ---------------- its window ---------------- */
const win = sheet('look', 'Appearance', 'side');
export const open = () => { now.forEach(f => f()); win.open(); };
const now = [];   // brings what stands on the page up to date. It is built once: what you press moves, and keeps the keyboard
function choice(name, note, all, is, pick) {
  const f = el('fieldset', 'choice'); f.append(el('legend', null, name));
  const row = el('div', 'choice-row');
  for (const [k, l] of all) { const b = button('', l, () => pick(k)); b.dataset.k = k; now.push(() => b.setAttribute('aria-pressed', k === is())); row.append(b); }
  arrows(row, () => [...row.children]); f.dataset.name = name; f.append(row); if (note) { const n = el('p', 'note'); now.push(() => word(n, note())); f.append(n); } return f;
}
function toggle(name, note, is, turn) {
  const b = button('switch-row', '', () => turn(!is())); b.dataset.name = name; b.setAttribute('role', 'switch'); now.push(() => b.setAttribute('aria-checked', is()));
  const t = el('span', 'switch-t'); t.append(el('b', null, name), el('small', null, note)); b.replaceChildren(t, el('i', 'switch')); return b;
}
// The same controls twice: in this window, which the page of before opens, and in Settings, Appearance (manage-look.js). A new one goes in here.
export function controls() {
  const l = [
    choice('Text size', null, [['small', 'Small'], ['normal', 'Normal'], ['large', 'Large']], () => own.text, text => keep({ text })),
    choice('Motion', () => 'Calm keeps fades over a static sky. Off disables all motion.' + (own.motion ? '' : ' Follows this device\'s own setting until you choose.'), [['full', 'Full'], ['calm', 'Calm'], ['off', 'Off']], motion, m => keep({ motion: m })),
    toggle('Hints', 'One per page, on first visit', () => own.hints, on => keep({ hints: on, seen: on ? [] : own.seen })),
  ], s = el('section'); s.append(el('h3', null, 'Compatibility'),
    toggle('Open Studio and Code as separate pages', 'Use this if typing or scrolling in them fails on this device', () => own.full, full => keep({ full })),
    button('row', 'Use the previous interface on this device', leave));
  now.forEach(f => f()); return [...l, s];
}
win.body.replaceChildren(...controls());

/* ---------------- hints ---------------- */
// One per section, once, and never two at a time. One press closes it, one switch ends them all.
const HINT = {
  chat: 'Your earlier chats are at the top left.',
  studio: 'Follow what you make in Activity, at the top right.',
  code: 'A project stays open while you are in another section.',
  manage: 'Text size and motion are under Appearance.',
};
let hangs = null;
export function hint(where) {
  if (hangs && hangs.dataset.at !== where) { unhang(hangs); hangs = null; }
  if (hangs || !own.hints || own.seen.includes(where) || !HINT[where] || UI.setup || !document.querySelector('#splash.done')) return;
  const h = hangs = el('div', 'hint'); h.dataset.at = where; h.setAttribute('role', 'note');
  h.append(el('p', null, HINT[where]), button('small', 'OK', () => { unhang(h); hangs = null; keep({ seen: [...own.seen, where] }); }));
  document.getElementById('page').append(h); space(h, 1); come(h);
}
// It has a row of its own: that opens first and closes last, so nothing under it jumps.
function space(h, on) { if (moving() !== 'full' || !h.animate) return; const s = [-(h.offsetHeight + 4) + 'px', '4px']; h.animate({ marginBottom: on ? s : s.reverse() }, { duration: 260, easing: IN }); }
function unhang(h) { h.inert = true; goes(h, () => { h.style.opacity = 0; space(h, 0); setTimeout(() => h.remove(), moving() === 'full' ? 250 : 0); }); }
export function start(f) { inside = f; use(); }
