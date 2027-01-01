// Northstar's frame: how it looks and moves on this device: text size, motion, hints. Kept in this browser, because a phone and a
// big screen want different things. The page inside gets the same (inside.js). Map: AGENTS.md "Code map".
import { UI, el, button, get, store, sheet, arrows } from 'kit';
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
function keep(o) { Object.assign(own, o); store.set('look', own); use(); draw(); }
less.addEventListener('change', use);

// The page that is kept on this device (sw.js) is the new look: gone before the old one opens. Its helper stays where it brings notifications.
async function forget() { try { for (const r of await navigator.serviceWorker.getRegistrations()) if (!await r.pushManager?.getSubscription().catch(() => null)) await r.unregister(); await caches.delete('northstar-page'); } catch {} }

// The way back for this device. Where the computer has no new look any more, today's page comes anyway.
export async function leave() {
  try { await get('/api/v1/frame', { body: { use: 'old' } }); } catch (e) { if (![404, 405, 409].includes(e.status)) return void say('That didn\'t work. Try it once more.', { kind: 'error', details: e.message }); }
  await forget(); location.replace('/'); location.reload();
}

/* ---------------- its window ---------------- */
const win = sheet('look', 'Look and comfort', 'side');
export const open = () => { win.open(); draw(); };
function choice(name, note, all, now, pick) {
  const f = el('fieldset', 'choice'); f.append(el('legend', null, name));
  const row = el('div', 'choice-row');
  for (const [k, l] of all) { const b = button('', l, () => { pick(k); row.isConnected || win.body.querySelector(`[data-name="${name}"] [data-k="${k}"]`)?.focus(); }); b.dataset.k = k; b.setAttribute('aria-pressed', k === now); row.append(b); }
  arrows(row, () => [...row.children]); f.dataset.name = name; f.append(row); if (note) f.append(el('p', 'note', note)); return f;
}
function toggle(name, note, on, turn) {
  const b = button('switch-row', '', () => { turn(!on); win.body.querySelector(`[data-name="${name}"]`)?.focus(); }); b.dataset.name = name; b.setAttribute('role', 'switch'); b.setAttribute('aria-checked', on);
  const t = el('span', 'switch-t'); t.append(el('b', null, name), el('small', null, note)); b.replaceChildren(t, el('i', 'switch')); return b;
}
function draw() {
  if (!win.d.open) return;
  const l = [
    choice('Text size', '', [['small', 'Small'], ['normal', 'Normal'], ['large', 'Large']], own.text, text => keep({ text })),
    choice('Motion', { full: 'Everything moves, with a shooting star now and then.', calm: 'Still stars, a soft glow, nothing flies.', off: 'Nothing moves. Progress still fills.' }[motion()] + (own.motion ? '' : ' As this device asks for.'), [['full', 'Full'], ['calm', 'Calm'], ['off', 'Off']], motion(), m => keep({ motion: m })),
    toggle('Hints', 'One small hint the first time you open a section.', own.hints, on => keep({ hints: on, seen: on ? [] : own.seen })),
  ];
  const s = el('section'); s.append(el('h3', null, 'While this look is new'),
    toggle('Studio and Code as pages of their own', 'If typing or scrolling in them is off on this device.', own.full, full => keep({ full })),
    button('row', 'Back to the old look on this device', leave));
  win.body.replaceChildren(...l, s);
}

/* ---------------- hints ---------------- */
// One per section, once, and never two at a time. One press closes it, one switch ends them all.
const HINT = {
  chat: 'Your earlier chats are at the top left.',
  studio: 'Follow what you make in Activity, at the top right.',
  code: 'A project stays open while you are in another section.',
  manage: 'Text size and motion are under Look and comfort.',
};
let hangs = null;
export function hint(where) {
  if (hangs && hangs.dataset.at !== where) { hangs.remove(); hangs = null; }
  if (hangs || !own.hints || own.seen.includes(where) || !HINT[where] || UI.setup || !document.querySelector('#splash.done')) return;
  const h = hangs = el('div', 'hint'); h.dataset.at = where; h.setAttribute('role', 'note');
  h.append(el('p', null, HINT[where]), button('small', 'OK', () => { h.remove(); hangs = null; keep({ seen: [...own.seen, where] }); }));
  document.getElementById('page').append(h);
}
export function start(f) { inside = f; use(); }
