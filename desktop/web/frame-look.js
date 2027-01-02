// Northstar's frame: how it looks and moves on this device: how much of the space shows, its environment, text size, motion, hints. Kept in
// this browser, because a phone and a big screen want different things. Only the theme color belongs to the computer: every device has it. The
// page inside gets the same (inside.js). Map: AGENTS.md "Code map".
import { UI, el, button, get, store, sheet, arrows, room, come, leave as goes, word, motion as moving, IN } from 'kit';
import { say } from 'say';
import * as sky from 'sky';

const Way = typeof Entrance === 'undefined' ? null : Entrance;   // space.js
const root = document.documentElement, less = matchMedia('(prefers-reduced-motion: reduce)');
const TEXT = { small: .92, normal: 1, large: 1.18 };
export const own = { text: 'normal', motion: '', hints: true, full: false, seen: [], show: 50, planets: true, galaxies: false, keep: 0, ...store.get('look', {}) };   // motion '': as this device asks for
const motion = () => own.motion || (less.matches ? 'calm' : 'full');
export const moves = () => motion() === 'full';
let inside = () => null;
function use() {
  root.style.fontSize = 16 * (TEXT[own.text] || 1) + 'px'; root.dataset.motion = motion();
  light(); sky.show({ planets: own.planets, galaxies: own.galaxies });
  const a = inside(); if (a) pass(a);
}
// How much of the space shows: the pages get more see-through and the stars behind them brighter, together. The two quieter colors of text get
// lighter with that, so that they still read over a lit world; with worlds or a galaxy never below .55, because setup has no page behind its text.
// (Measured for every kind of environment: tests\frame_e2e.js sky.)
let shades = {};
function light() {
  const s = Math.min(100, Math.max(0, +own.show || 0)) / 100, k = Math.max(s, own.planets || own.galaxies ? .55 : 0);
  const mix = from => '#' + [1, 3, 5].map(i => Math.round(parseInt(from.slice(i, i + 2), 16) * (1 - k) + parseInt('#dfdce5'.slice(i, i + 2), 16) * k).toString(16).padStart(2, '0')).join('');
  shades = { '--glass': (.9 - .68 * s).toFixed(2), '--muted': mix('#a19daa'), '--faint': mix('#8a8594') };
  for (const k in shades) root.style.setProperty(k, shades[k]); Way?.bright?.(.5 + .5 * s);
}
export function pass(a) { a.look({ text: TEXT[own.text] || 1, motion: motion(), shades }); }

/* ---------------- the theme color ---------------- */
const HUES = [['#9a6bff', 'Purple'], ['#e05dff', 'Magenta'], ['#ff5d8f', 'Rose'], ['#ff7a45', 'Orange'], ['#f5b83d', 'Amber'], ['#37c98b', 'Green'], ['#2bb8d9', 'Cyan'], ['#5b8cff', 'Blue']];   // the first is the default, also in page.rs
const color = () => (root.style.getPropertyValue('--accent').trim() || HUES[0][0]).toLowerCase();
export function tint(c) { root.dataset.accent = ''; root.style.setProperty('--accent', c || HUES[0][0]); Way?.color(c || HUES[0][0]); }
function wear(c) { tint(c); inside()?.color(c); now.forEach(f => f()); }
// A color of your own is never used raw: it is made lighter or darker until it reads on the dark sky, between 4.5 and 12 to 1 against it.
const bright = c => { const [r, g, b] = c.map(v => v / 255).map(v => v <= .03928 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4); return .2126 * r + .7152 * g + .0722 * b; };
export function reads(hex) {
  let c = [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16)); const on = () => (bright(c) + .05) / (bright([7, 7, 10]) + .05);
  for (let i = 0; i < 60 && on() < 4.55; i++) c = c.map(v => Math.min(255, v + (255 - v) * .06 + 1)); for (let i = 0; i < 60 && on() > 12; i++) c = c.map(v => v * .96);
  return '#' + c.map(v => Math.round(v).toString(16).padStart(2, '0')).join('');
}
async function save(c, before) {
  try { await get('/gw/setup', { body: { accent: c } }); if (UI.brand) UI.brand.accent = c; }
  catch (e) { wear(before); say('The theme color was not saved.', { kind: 'error', details: e.message }); }
}
function keep(o) { Object.assign(own, o); store.set('look', own); use(); now.forEach(f => f()); }
less.addEventListener('change', () => { use(); now.forEach(f => f()); });

// The page that is kept on this device (sw.js) is the new look: gone before the old one opens. Its helper stays where it brings notifications.
async function forget() { try { for (const r of await navigator.serviceWorker.getRegistrations()) if (!await r.pushManager?.getSubscription().catch(() => null)) await r.unregister(); await caches.delete('northstar-page'); } catch {} }

// The way back for this device. Where the computer has no new look any more, today's page comes anyway.
export async function leave() {
  try { await get('/api/v1/frame', { body: { use: 'old' } }); } catch (e) { if (![404, 405, 409].includes(e.status)) return void say('The previous look could not be enabled.', { kind: 'error', details: e.message }); }
  await forget(); location.replace('/'); location.reload();
}

/* ---------------- its window ---------------- */
const win = sheet('look', 'Appearance', 'side');
export const open = () => { now.forEach(f => f()); win.open(); };
const now = [];   // brings what stands in it up to date. It is built once: what you press moves, and keeps the keyboard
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
const head = (name, note) => { const h = el('div', 'set-head'); h.append(el('b', null, name)); if (note) h.append(el('small', null, note)); return h; };
function colors() {
  const s = el('section'), row = el('div', 'hues'), note = el('p', 'note huenote'), own = el('label', 'hue custom'), input = el('input'); let before = '';
  row.setAttribute('role', 'radiogroup'); row.setAttribute('aria-label', 'Theme color'); note.setAttribute('role', 'status'); s.dataset.name = 'Theme color';
  const tell = text => { if (note.textContent !== text) room(s.parentElement || s, () => { note.textContent = text; }); if (text) come(note); };
  const marks = (e, is) => { e.setAttribute('role', 'radio'); now.push(() => e.setAttribute('aria-checked', is())); };
  for (const [c, name] of HUES) { const b = button('hue', '', () => { const was = color(); tell(''); if (c === was) return; wear(c); save(c, was); }); b.style.setProperty('--c', c); b.setAttribute('aria-label', name); b.title = name; marks(b, () => color() === c); row.append(b); }
  input.type = 'color'; input.setAttribute('aria-label', 'Custom color'); own.title = 'Custom color'; marks(own, () => !HUES.some(h => h[0] === color())); own.append(input); row.append(own);
  // While you drag in the picker the color follows. It is saved, and something is said, only once you have picked.
  input.addEventListener('click', () => { before = color(); input.value = before; });
  input.addEventListener('input', () => wear(reads(input.value)));
  input.addEventListener('change', () => { const c = reads(input.value); wear(c); tell(c === input.value.toLowerCase() ? '' : 'Adjusted for contrast against the background'); save(c, before || c); before = c; });
  arrows(row, () => [...row.querySelectorAll('button, input')]); s.append(head('Theme color'), row, note); return s;
}
// For setup's first screen: the same swatches (setup-new.js).
export function palette() { const s = colors(); now.forEach(f => f()); return s; }
function clear() {
  const s = el('section'), row = el('label', 'range'), input = el('input'), out = el('output'); s.dataset.name = 'Window transparency';
  Object.assign(input, { type: 'range', min: 0, max: 100, step: 1 }); input.setAttribute('aria-label', 'Window transparency');
  now.push(() => { input.value = own.show; out.textContent = own.show + '%'; });
  input.addEventListener('input', () => { own.show = +input.value; out.textContent = own.show + '%'; use(); }); input.addEventListener('change', () => keep({ show: +input.value }));
  row.append(input, out); s.append(head('Window transparency', 'Transparency of page backgrounds over the environment'), row); return s;
}
function worlds() {
  const s = el('section'), row = el('div', 'togs'); s.dataset.name = 'Environment'; row.setAttribute('role', 'group'); row.setAttribute('aria-label', 'Shown in the environment');
  for (const [k, l] of [['planets', 'Planets'], ['galaxies', 'Galaxies']]) { const b = button('tog', l, () => keep({ [k]: !own[k] })); now.push(() => b.setAttribute('aria-pressed', !!own[k])); row.append(b); }
  const two = el('div', 'choice-row long'); two.setAttribute('role', 'group'); two.setAttribute('aria-label', 'At the next start');
  for (const [l, is, press] of [['Keep this environment', () => !!own.keep, () => keep({ keep: sky.number() })], ['Take me somewhere new', () => !own.keep, () => { sky.another(); keep({ keep: 0 }); }]]) { const b = button('', l, press); now.push(() => b.setAttribute('aria-pressed', is())); two.append(b); }
  arrows(two, () => [...two.children]); s.append(head('Environment', 'Each start of Northstar draws a new environment'), row, two); return s;
}
// The same controls twice: in this window, which the page of before opens, and in Settings, Appearance (manage-look.js). A new one goes in here.
export function controls() {
  const l = [
    colors(), clear(), worlds(),
    choice('Text size', null, [['small', 'Small'], ['normal', 'Normal'], ['large', 'Large']], () => own.text, text => keep({ text })),
    choice('Motion', () => 'Calm keeps fades over a static sky. Off disables all motion.' + (own.motion ? '' : ' Follows this device\'s setting until changed.'), [['full', 'Full'], ['calm', 'Calm'], ['off', 'Off']], motion, m => keep({ motion: m })),
    toggle('Hints', 'One per section, on first visit', () => own.hints, on => keep({ hints: on, seen: on ? [] : own.seen })),
  ];
  const s = el('section'); s.append(el('h3', null, 'Compatibility'),
    toggle('Studio and Code as separate pages', 'For devices where typing or scrolling inside them fails', () => own.full, full => keep({ full })),
    button('row', 'Return to the previous look on this device', leave));
  now.forEach(f => f()); return [...l, s];
}
win.body.replaceChildren(...controls());

/* ---------------- hints ---------------- */
// One per section, once, and never two at a time. One press closes it, one switch ends them all.
const HINT = {
  chat: 'Earlier chats are in the list at the top left.',
  studio: 'Progress is shown in Activity, at the top right.',
  code: 'A project stays open while other sections are in use.',
  manage: 'Theme color, environment and motion are under Appearance.',
};
let hangs = null;
export function hint(where) {
  if (hangs && hangs.dataset.at !== where) { unhang(hangs); hangs = null; }
  if (hangs || !own.hints || own.seen.includes(where) || !HINT[where] || UI.setup || !document.querySelector('#splash.done')) return;
  const h = hangs = el('div', 'hint'); h.dataset.at = where; h.setAttribute('role', 'note');
  const p = el('p'); p.append(el('b', null, 'Hint:'), ' ' + HINT[where]); h.append(p, button('small', 'OK', () => { unhang(h); hangs = null; keep({ seen: [...own.seen, where] }); }));
  document.getElementById('page').append(h); space(h, 1); come(h);
}
// It has a row of its own: that opens first and closes last, so nothing under it jumps.
function space(h, on) { if (moving() !== 'full' || !h.animate) return; const s = [-(h.offsetHeight + 4) + 'px', '4px']; h.animate({ marginBottom: on ? s : s.reverse() }, { duration: 260, easing: IN }); }
function unhang(h) { h.inert = true; goes(h, () => { h.style.opacity = 0; space(h, 0); setTimeout(() => h.remove(), moving() === 'full' ? 250 : 0); }); }
export function start(f) { inside = f; sky.start({ planets: own.planets, galaxies: own.galaxies }, own.keep); use(); }
