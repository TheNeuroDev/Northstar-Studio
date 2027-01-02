// Manage: the pieces that all its sections are made of. A section is { id, title, make(body, m) }, one per file (manage-*.js); manage.js puts
// them on the page. What comes and goes opens or closes its room first (motion-rules.md), and a list keeps its rows while their numbers
// change, so nothing you are pressing, typing in or listening to is replaced under you. Map: AGENTS.md "Code map".
import { el, icon, button, get, motion, IN, word, come as fade } from 'kit';
import { say } from 'say';

export const D = {   // drawings
  trash: '<path d="M5 7h14M10 7V4.8h4V7M7 7l.8 12.2h8.4L17 7M10.4 10.5v5.5M13.6 10.5v5.5"/>', pen: '<path d="M4 20l4.5-1 10-10a2.1 2.1 0 00-3-3l-10 10L4 20z"/>', more: '<path d="M9 6l6 6-6 6"/>', plus: '<path d="M12 5v14M5 12h14"/>', get: '<path d="M12 4v11M7.5 11L12 15.5 16.5 11M5 19.5h14"/>', copy: '<rect x="8.5" y="8.5" width="11" height="11" rx="2"/><path d="M15.5 8.5v-2a2 2 0 00-2-2h-7a2 2 0 00-2 2v7a2 2 0 002 2h2"/>',
};
export const size = b => b == null ? '' : b >= 995e6 ? (b / 1e9).toFixed(b >= 995e7 ? 0 : 1) + ' GB' : b >= 1e6 ? Math.round(b / 1e6) + ' MB' : b > 0 ? Math.max(1, Math.round(b / 1e3)) + ' KB' : '0 KB';   // as Windows counts a download, and as the makers of models do
export const kilo = n => n % 1024 ? Math.round(n / 1000) + 'K' : n % 1048576 ? n / 1024 + 'K' : n / 1048576 + 'M';   // a length in tokens, as everybody writes it: 32768 is 32K
export const many = (n, one, more = one + 's') => `${n.toLocaleString()} ${n === 1 ? one : more}`;
export const dot = (...bits) => bits.filter(Boolean).join(' · ');

/* ---------------- coming and going ---------------- */
// As everything in the frame (frame-kit.js), but what comes here stands in the middle of a long page: with full motion it opens and closes
// its room step by step, so that manage.js can keep what you point at where it is. With less it only fades; out of sight there is nothing to see.
// What stands beside others (a button, a size) only fades too, and the others slide to their places.
const SHUT = { height: '0px', minHeight: '0px', opacity: 0, marginTop: '0px', marginBottom: '0px', paddingTop: '0px', paddingBottom: '0px', overflow: 'hidden' };
const beside = (n, g) => { const p = n.parentElement && getComputedStyle(n.parentElement); return g.display.startsWith('inline') || !!p && (/flex/.test(p.display) ? !p.flexDirection.startsWith('column') : /grid/.test(p.display) && p.gridTemplateColumns.split(' ').length > 1); };
export function come(n) {
  const h = n.offsetHeight; if (!h || !n.animate) return n; const g = getComputedStyle(n), side = beside(n, g); if (side || motion() !== 'full') { fade(n, side ? { from: 'none' } : {}); return n; }
  n.animate([SHUT, { height: h + 'px', minHeight: '0px', opacity: 0, marginTop: g.marginTop, marginBottom: g.marginBottom, paddingTop: g.paddingTop, paddingBottom: g.paddingBottom, overflow: 'hidden', offset: .55 }, { height: h + 'px', minHeight: '0px', opacity: 1, overflow: 'hidden' }], { duration: 240, easing: IN });
  return n;
}
// What stands in box slides to where change() puts it.
function slide(box, change) {
  const was = box && motion() === 'full' ? [...box.children].map(c => [c, c.getBoundingClientRect()]) : []; change();
  for (const [c, r] of was) { const s = c.getBoundingClientRect(), x = r.x - s.x, y = r.y - s.y; if (c.isConnected && !c.leaving && r.width && s.width && Math.abs(x) + Math.abs(y) > 1) c.animate({ transform: [`translate(${x}px, ${y}px)`, 'none'] }, { duration: 200, easing: IN, composite: 'add' }); }
}
// It goes, then its room closes. Resolves when it is out of the page. end: what happens then, for one that is only put out of sight.
// still: it fades and nothing around it moves.
export function leave(n, end = () => n.remove(), still = false) {
  if (n.leaving) return n.leaving; n.inert = true;
  const h = n.offsetHeight; if (!h || !n.animate || motion() === 'off' || document.hidden) { end(); return Promise.resolve(); }
  const g = getComputedStyle(n), o = g.opacity, side = !still && beside(n, g), only = still || side || motion() !== 'full';
  // Beside others it lies over the place it had, and they can have it at once.
  if (side) { n.style0 ??= n.style.cssText; const at = { left: n.offsetLeft + 'px', top: n.offsetTop + 'px', width: g.width, height: g.height }; slide(n.parentElement, () => Object.assign(n.style, { position: 'absolute', gridArea: 'auto', margin: 0, zIndex: 1, ...at })); }
  const a = n.way = n.animate(only ? [{ opacity: o }, { opacity: 0 }] : [{ height: h + 'px', minHeight: '0px', opacity: o, overflow: 'hidden' }, { height: h + 'px', minHeight: '0px', opacity: 0, overflow: 'hidden', offset: .45 }, SHUT], { duration: only ? 160 : 180, easing: only ? 'linear' : 'cubic-bezier(.5,0,.8,.4)', fill: 'forwards' });
  const p = n.leaving = a.finished.catch(() => {}).then(() => { if (n.leaving === p) { end(); a.cancel(); } }); return p;
}
// Called back while it goes: it stays, and turns around where it is. Answers whether it did, or has to come anew.
export function back(n) {
  const a = n.leaving && n.way, kin = n.kin || []; n.leaving = n.kin = null; n.inert = false; if (n.style0 != null) { n.style.cssText = n.style0; n.style0 = null; }
  for (const x of kin) if (n.hidden || !x.hidden) back(x); else leave(x, () => back(x));   // it stays, but these in it still go
  if (!a || a.playState !== 'running') { a?.cancel(); return false; } a.reverse(); return true;
}
// What was just put out of sight (hidden) leaves as it came. manage.js tells of it before a picture is drawn. `hidden` is true at once, for
// whoever asks; only its picture is still on its way.
export function gone(l) {
  for (const n of l) { n.style0 = n.style.cssText; n.hidden = false; const d = getComputedStyle(n).display; n.hidden = true; n.style.setProperty('display', d, 'important'); }
  for (const n of l) if (!l.some(x => x !== n && x.contains(n))) { n.kin = l.filter(x => x !== n && n.contains(x)); leave(n, () => back(n)); }   // what stands in one of them goes with it
}
// There or not, for something that is kept: put() gives it its place.
export function there(n, is, put) { if (is === (n.isConnected && !n.leaving)) return; if (!is) return void leave(n); const turned = back(n); put(); if (!turned) come(n); }
// Something that is there all the time and has something to show now.
export function reveal(n) { if (n.hidden) { n.hidden = false; if (!back(n)) come(n); } return n; }
// Words that change fade; a number just counts (motion-rules.md 9). The first ones come and the last ones go as anything else, with their room.
const shape = s => s.replace(/[\d.,]+/g, '0');
export function words(n, text) {
  if (!text) { if (n.textContent && !n.leaving) { n.empties = true; leave(n, () => { n.textContent = ''; back(n); }); } return n; }
  if (n.empties) { n.empties = false; if (n.leaving) back(n); } if (!n.textContent) { n.textContent = text; return come(n); }
  if (shape(n.textContent) === shape(text)) n.textContent = text; else word(n, text); return n; }
// A list whose rows stay: make(item) -> { row, set(item) } for a new one, set for one that is there. The keyboard's place is kept, or goes to
// the row that took its place. key: what an item is called.
export function list(box, key, make) {
  const rows = new Map(); let first = true;
  return {
    rows, set(items) {
      const now = new Set(items.map(key)), had = box.contains(document.activeElement) ? document.activeElement : null, gone = had && [...rows].find(([k, r]) => !now.has(k) && r.row.contains(had)), next = gone && (gone[1].row.nextElementSibling || gone[1].row.previousElementSibling);
      for (const [k, r] of rows) if (!now.has(k)) { rows.delete(k); if (first) r.row.remove(); else leave(r.row); }
      let after = null;
      for (const it of items) {
        const k = key(it); let r = rows.get(k), fresh = !r; if (fresh) rows.set(k, r = make(it)); r.set?.(it);
        const at = after ? after.nextElementSibling : box.firstElementChild; let to = at; while (to && to.inert && to !== r.row) to = to.nextElementSibling;   // one that is just leaving keeps its place meanwhile
        if (to !== r.row) box.insertBefore(r.row, to); after = r.row; if (fresh && !first) come(r.row);
      }
      if (gone && next && next.isConnected) (next.querySelector('button, input, [tabindex]') || box).focus?.();
      first = false;
    },
  };
}

/* ---------------- rows and buttons ---------------- */
// A row: a drawing, a name, a line under it, what stands at its right. Everything may be left out. Its parts are there to be changed.
export function row({ d, name = '', note = '', side = '', acts = [], cls = '' } = {}) {
  const r = el('div', 'mrow ' + cls), t = el('div', 'mrow-t'), b = el('b', null, name), s = el('small', null, note), e = el('span', 'mrow-s', side), a = el('div', 'mrow-a');
  if (d) r.append(icon(d)); t.append(b, s); a.append(...acts); r.append(t, e, a); s.hidden = !note; e.hidden = !side; a.hidden = !acts.length;
  return { row: r, t, name: b, note: s, side: e, acts: a, say(k, text) { if (text) words(this[k], text); this[k].hidden = !text; }, press: (...l) => press(a, l) };
}
// The buttons of a row, or other ones in their place. One that stays isn't touched, so it keeps the keyboard; one that goes fades where it stood.
export function press(a, l) {
  const was = [...a.children].filter(b => !b.leaving), go = was.filter(b => !l.includes(b)), fresh = l.filter(b => !was.includes(b)); if (!go.length && !fresh.length) { if (!a.children.length) a.hidden = true; return; }
  const turned = fresh.filter(back); if (l.length) a.hidden = false; const out = go.map(b => leave(b));   // first these, or the new ones would push them away
  slide(a, () => { let at = null; for (const b of l) { let to = at ? at.nextElementSibling : a.firstElementChild; while (to && to !== b && to.leaving) to = to.nextElementSibling; if (to !== b) a.insertBefore(b, to); at = b; } }); for (const b of fresh) if (!turned.includes(b)) come(b);
  Promise.all(out).then(() => { if (!a.children.length) a.hidden = true; });
}
// Beside a model's name: small drawings for what it takes besides text (fit.js), and a quiet label: "censored", "uncensored", or "" for not
// labeled. What isn't known isn't there, but for a label that you can give yourself: press() then asks for it.
/* global Suggest */
const LABEL = { censored: 'Censored', uncensored: 'Uncensored', '': 'Not labeled' };
export function marks(r, m, label = null, press = null) {
  const sig = [m.takes, label, !!press].join(); if (press) r.ask = press; if (r.sig === sig) return; r.sig = sig;
  if (!r.marks) { r.name.after(r.marks = el('span', 'marks')); r.t.classList.add('named'); }
  const l = [Suggest.icons(m), press ? Object.assign(button('lbl', LABEL[label], () => r.ask()), { title: 'Change this label' }) : label && el('span', 'lbl', LABEL[label])].filter(Boolean); r.marks.replaceChildren(...l); r.marks.hidden = !l.length;
}
export function toggle(name, note, on, turn) {
  const b = button('switch-row', '', async () => { const to = b.getAttribute('aria-checked') !== 'true'; b.setAttribute('aria-checked', to); b.disabled = true; try { await turn(to); } catch (e) { b.setAttribute('aria-checked', !to); wrong(e); } b.disabled = false; b.focus(); });
  const t = el('span', 'switch-t'); t.append(el('b', null, name)); if (note) t.append(el('small', null, note)); b.setAttribute('role', 'switch'); b.setAttribute('aria-checked', !!on); b.replaceChildren(t, el('i', 'switch'));
  b.set = v => { if (!b.disabled) b.setAttribute('aria-checked', !!v); }; return b;
}
// What can't be taken back needs a second press on the same button: it turns red and says so, and forgets the first press after a few
// seconds. run() may answer { sure: 'words' }: then it stays armed with these words (an engine uses this file), and the next press is
// run(true). Nothing redraws it meanwhile, because its row stays (list above).
export function twice(name, d, run, { again = 'Press again to delete', cls = 'ib', busy = '' } = {}) {
  let armed = 0, sure = false; const b = button(cls + ' twice', cls === 'ib' ? '' : name, press, d), t = b.querySelector('span') || b.appendChild(el('span', 'twice-t')), rest = t.textContent;
  b.setAttribute('aria-label', name); b.title = name;
  // The red goes as it came: color and words fade, and only then the button is small again. What it says and does is so at once.
  function calmDown() { clearTimeout(armed); armed = 0; sure = false; b.setAttribute('aria-label', name); if (!b.classList.contains('armed')) { word(t, rest); return; } b.classList.add('calms'); leave(t, () => { b.classList.remove('armed', 'calms'); t.textContent = rest; back(t); if (rest) fade(t, { from: 'none' }); }, true); }
  function arm(text, long) { clearTimeout(armed); const turned = back(t), first = !b.classList.contains('armed'); b.classList.remove('calms'); b.classList.add('armed'); if (first) t.textContent = text; else word(t, text); if (first && !turned) fade(t, { from: 'none' }); b.setAttribute('aria-label', `${name}: ${text}`); armed = setTimeout(calmDown, long); }
  async function press(e) {
    e?.stopPropagation(); if (b.disabled) return;
    if (!armed) return arm(again, 4000);
    const s = sure; clearTimeout(armed); b.disabled = true; if (busy) word(t, busy);
    try { const r = await run(s); b.disabled = false; if (r && r.sure) { sure = true; arm(r.sure, 8000); b.focus(); return; } } catch (x) { wrong(x); }
    b.disabled = false; calmDown();
  }
  b.addEventListener('blur', () => { if (armed && !b.disabled) armed = (clearTimeout(armed), setTimeout(calmDown, 1200)); });
  return b;
}
export function bar(f) { const m = el('div', 'meter'), i = el('i'); m.append(i); m.setAttribute('role', 'progressbar'); m.set = f => { m.classList.toggle('turns', f == null); i.style.width = f == null ? '' : Math.min(100, Math.max(1, f * 100)).toFixed(1) + '%'; if (f == null) m.removeAttribute('aria-valuenow'); else m.setAttribute('aria-valuenow', Math.round(f * 100)); }; m.set(f); return m; }
// Text with a Copy button beside it, for a path or an address.
export function copy(text) {
  const w = el('div', 'copy'), c = el('code', null, text), b = button('small', 'Copy', async () => { let ok = true; try { await navigator.clipboard.writeText(c.textContent); } catch { ok = false; getSelection().selectAllChildren(c); } words(b.lastChild, ok ? 'Copied' : 'Selected. Copy manually'); setTimeout(() => words(b.lastChild, 'Copy'), 2500); }, D.copy);
  w.append(c, b); w.set = t => { c.textContent = t; }; return w;
}
export const note = t => el('p', 'note', t);

/* ---------------- your computer ---------------- */
// Its own sentence when it has one; the raw words only behind "Show details".
const plain = e => e.status && e.data && e.data.error && !/exception|at line|hresult|0x8|\w+Error:|stack|null-valued|cannot (call|bind|index|convert)|not recognized as/i.test(e.data.error) ? e.data.error : '';
export const wrong = (e, what = '') => { if (off.is && e.status === 404) return; const own = plain(e); say(own || what || 'The operation failed. Nothing was changed.', { kind: 'error', details: own && !e.data.details ? '' : (e.data && e.data.details) || e.message }); };
// In place of something that couldn't be read: what it is ("Your models"), whether the computer answered at all, and the way to try again.
export function trouble(what, e, again) {
  const n = el('div', 'trouble'), own = plain(e), raw = el('pre', 'raw', (e.data && e.data.details) || e.message), acts = el('div', 'mg-acts'); n.setAttribute('role', 'alert'); raw.hidden = true;
  const more = button('small', 'Show details', () => { raw.hidden = !raw.hidden; more.lastChild.textContent = raw.hidden ? 'Show details' : 'Hide details'; more.setAttribute('aria-expanded', !raw.hidden); }); more.setAttribute('aria-expanded', 'false');
  acts.append(button('btn', 'Try again', again)); if (!own || e.data.details) acts.append(more);
  n.append(el('p', null, `${what} couldn't be read. ${own || (e.status ? 'The Northstar PC returned an error.' : 'The Northstar PC did not respond in time.')}`), acts, raw); return n;
}
// The same for a part that has nothing to show yet: it stands at its top until one try works. Later the last things that were read stay.
export function gap(body, what) { let n = null; return { fail(e, again) { console.error(e); const was = n; n = trouble(what, e, again); if (was) was.replaceWith(n); else { body.prepend(n); come(n); } }, over() { if (n) leave(n); n = null; } }; }
const BASE = '/api/v1/manage/';
// The switch back to the page of before can be used while this one is open: then none of its addresses is there any more, not even the first.
// That is told once to whoever wants to hear of it (manage.js), not as the fault of the one thing that was asked for.
export const off = { is: false, hear: null };
export const ask = (path, o) => get(path[0] === '/' ? path : BASE + path, { ms: 20000, ...o }).catch(async e => {
  if (e.status === 404 && !off.is && (path[0] !== '/' || path === '/api/v1/manage') && await get('/api/v1/manage').then(() => false, x => x.status === 404)) { off.is = true; off.hear?.(); } throw e;
});
export const post = (path, body = {}, o) => ask(path, { body, ...o });
