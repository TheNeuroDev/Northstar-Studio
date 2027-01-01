// Manage: the pieces that all its sections are made of. A section is { id, title, make(body, m) }, one per file (manage-*.js); manage.js puts
// them on the page. What comes and goes opens or closes its room first (motion-rules.md), and a list keeps its rows while their numbers
// change, so nothing you are pressing, typing in or listening to is replaced under you. Map: AGENTS.md "Code map".
import { el, icon, button, get } from 'kit';
import { say } from 'say';

export const D = {   // drawings
  trash: '<path d="M5 7h14M10 7V4.8h4V7M7 7l.8 12.2h8.4L17 7M10.4 10.5v5.5M13.6 10.5v5.5"/>', pen: '<path d="M4 20l4.5-1 10-10a2.1 2.1 0 00-3-3l-10 10L4 20z"/>', more: '<path d="M9 6l6 6-6 6"/>', plus: '<path d="M12 5v14M5 12h14"/>', get: '<path d="M12 4v11M7.5 11L12 15.5 16.5 11M5 19.5h14"/>', copy: '<rect x="8.5" y="8.5" width="11" height="11" rx="2"/><path d="M15.5 8.5v-2a2 2 0 00-2-2h-7a2 2 0 00-2 2v7a2 2 0 002 2h2"/>',
};
export const size = b => b == null ? '' : b >= 995e6 ? (b / 1e9).toFixed(b >= 995e7 ? 0 : 1) + ' GB' : b >= 1e6 ? Math.round(b / 1e6) + ' MB' : b > 0 ? Math.max(1, Math.round(b / 1e3)) + ' KB' : '0 KB';   // as Windows counts a download, and as the makers of models do
export const kilo = n => n % 1024 ? Math.round(n / 1000) + 'K' : n % 1048576 ? n / 1024 + 'K' : n / 1048576 + 'M';   // a length in tokens, as everybody writes it: 32768 is 32K
export const many = (n, one, more = one + 's') => `${n.toLocaleString()} ${n === 1 ? one : more}`;
export const dot = (...bits) => bits.filter(Boolean).join(' · ');
const ms = n => document.documentElement.dataset.motion === 'full' ? n : document.documentElement.dataset.motion === 'calm' ? Math.min(n, 200) : 0;
const calm = () => document.documentElement.dataset.motion !== 'full';

/* ---------------- coming and going ---------------- */
const IN = 'cubic-bezier(.16,.84,.3,1)', OUT = 'cubic-bezier(.5,0,.8,.4)';
// Opens the room for a row, then the row comes (in a part that is out of sight there is nothing to see). Turned around halfway it goes back from where it is: the running one is cancelled at its place.
export function come(n, at = null) {
  const t = ms(240), h = n.offsetHeight; if (!t || !h || !n.animate) return n;
  const g = getComputedStyle(n);
  n.animate(calm() ? [{ opacity: 0 }, { opacity: 1 }] : [{ height: '0px', opacity: 0, marginTop: '0px', marginBottom: '0px', paddingTop: '0px', paddingBottom: '0px', overflow: 'hidden' }, { height: h + 'px', opacity: 0, marginTop: g.marginTop, marginBottom: g.marginBottom, paddingTop: g.paddingTop, paddingBottom: g.paddingBottom, overflow: 'hidden', offset: .55 }, { height: h + 'px', opacity: 1, overflow: 'hidden' }], { duration: t, easing: IN });
  return n;
}
// The row goes, then its room closes. Resolves when it is out of the page. end: what happens then, for one that is only put out of sight.
export function leave(n, end = () => n.remove()) {
  if (n.leaving) return n.leaving; n.inert = true;
  const t = ms(180), h = n.offsetHeight;
  if (!t || !h || !n.animate) { end(); return Promise.resolve(); }
  const a = n.animate(calm() ? [{ opacity: 1 }, { opacity: 0 }] : [{ height: h + 'px', opacity: 1, overflow: 'hidden' }, { height: h + 'px', opacity: 0, overflow: 'hidden', offset: .45 }, { height: '0px', opacity: 0, marginTop: '0px', marginBottom: '0px', paddingTop: '0px', paddingBottom: '0px', overflow: 'hidden' }], { duration: t, easing: OUT, fill: 'forwards' });
  const p = n.leaving = a.finished.catch(() => {}).then(() => { if (n.leaving === p) { end(); a.cancel(); } }); return p;
}
// There or not, for something that is kept: put() gives it its place. Turned around halfway, it stays.
export function there(n, is, put) {
  if (is === (n.isConnected && !n.leaving)) return; if (!is) return void leave(n);
  n.leaving = null; n.inert = false; for (const a of n.getAnimations()) a.cancel(); put(); come(n);
}
// Something that is there all the time and has something to show now.
export function reveal(n) { if (n.hidden) { n.hidden = false; come(n); } return n; }
// Words that change fade; a number just counts (motion-rules.md 9).
export function words(n, text) {
  if (n.textContent === text) return n; const was = n.textContent, shape = s => s.replace(/[\d.,]+/g, '0'); n.textContent = text;
  const t = ms(150); if (t && was && n.isConnected && n.animate && shape(was) !== shape(text)) n.animate([{ opacity: .25 }, { opacity: 1 }], { duration: t });
  return n;
}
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
  return { row: r, t, name: b, note: s, side: e, acts: a, say(k, text) { words(this[k], text || ''); this[k].hidden = !text; }, press(...l) { a.replaceChildren(...l); a.hidden = !l.length; } };
}
// Beside a model's name: small drawings for what it takes besides text, and a quiet label. What isn't known isn't there,
// but for a label that you can give yourself: press() then asks for it.
const TAKES = { image: ['Sees images', '<rect x="3.5" y="5" width="17" height="14" rx="2"/><circle cx="8.7" cy="10" r="1.4"/><path d="M4.5 17l4.7-4 3 2.4 3.6-3.6 4.2 4"/>'], video: ['Watches videos', '<rect x="3" y="6.5" width="12.5" height="11" rx="2"/><path d="M15.5 10.8L21 7.8v8.4l-5.5-3"/>'], sound: ['Hears sound', '<path d="M4.5 10v4M8.3 7.5v9M12 4.5v15M15.7 8v8M19.5 10.5v3"/>'] };
export function marks(r, takes = {}, open = null, press = null) {
  const l = Object.keys(TAKES).filter(k => takes[k]), sig = l.join() + open + !!press; if (press) r.ask = press; if (r.sig === sig) return; r.sig = sig;
  if (!r.marks) { r.name.after(r.marks = el('span', 'marks')); r.t.classList.add('named'); }
  r.marks.replaceChildren(...l.map(k => { const s = el('span', 'takes'); s.append(icon(TAKES[k][1])); s.title = TAKES[k][0]; s.setAttribute('role', 'img'); s.setAttribute('aria-label', s.title); s.dataset.k = k; return s; }), ...(press ? [Object.assign(button('lbl', open == null ? 'Not labeled' : open ? 'Uncensored' : 'Censored', () => r.ask()), { title: 'Change this label' })] : open == null ? [] : [el('span', 'lbl', open ? 'Uncensored' : 'Censored')])); r.marks.hidden = !r.marks.children.length;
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
  let armed = 0, sure = false, words = null; const b = button(cls + ' twice', cls === 'ib' ? '' : name, press, d), t = b.querySelector('span') || b.appendChild(el('span', 'twice-t')), rest = t.textContent;
  b.setAttribute('aria-label', name); b.title = name;
  function calmDown() { clearTimeout(armed); armed = 0; sure = false; words = null; b.classList.remove('armed'); t.textContent = rest; b.setAttribute('aria-label', name); }
  function arm(text, long) { clearTimeout(armed); b.classList.add('armed'); t.textContent = text; b.setAttribute('aria-label', `${name}: ${text}`); armed = setTimeout(calmDown, long); }
  async function press(e) {
    e?.stopPropagation(); if (b.disabled) return;
    if (!armed) return arm(again, 4000);
    const s = sure; clearTimeout(armed); b.disabled = true; if (busy) t.textContent = busy;
    try { const r = await run(s); b.disabled = false; if (r && r.sure) { sure = true; arm(r.sure, 8000); b.focus(); return; } } catch (x) { wrong(x); }
    b.disabled = false; calmDown();
  }
  b.addEventListener('blur', () => { if (armed && !b.disabled) armed = (clearTimeout(armed), setTimeout(calmDown, 1200)); });
  return b;
}
export function bar(f) { const m = el('div', 'meter'), i = el('i'); m.append(i); m.setAttribute('role', 'progressbar'); m.set = f => { m.classList.toggle('turns', f == null); i.style.width = f == null ? '' : Math.min(100, Math.max(1, f * 100)).toFixed(1) + '%'; if (f == null) m.removeAttribute('aria-valuenow'); else m.setAttribute('aria-valuenow', Math.round(f * 100)); }; m.set(f); return m; }
// Text with a Copy button beside it, for a path or an address.
export function copy(text) {
  const w = el('div', 'copy'), c = el('code', null, text), b = button('small', 'Copy', async () => { let ok = true; try { await navigator.clipboard.writeText(c.textContent); } catch { ok = false; getSelection().selectAllChildren(c); } words(b.lastChild, ok ? 'Copied' : 'Marked: copy it'); setTimeout(() => words(b.lastChild, 'Copy'), 2500); }, D.copy);
  w.append(c, b); w.set = t => { c.textContent = t; }; return w;
}
export const note = t => el('p', 'note', t);

/* ---------------- your computer ---------------- */
// Its own sentence when it has one; the raw words only behind "Show details".
const plain = e => e.status && e.data && e.data.error && !/exception|at line|hresult|0x8|\w+Error:|stack|null-valued|cannot (call|bind|index|convert)|not recognized as/i.test(e.data.error) ? e.data.error : '';
export const wrong = (e, what = '') => { const own = plain(e); say(own || what || 'That didn\'t work. Nothing was changed.', { kind: 'error', details: own && !e.data.details ? '' : (e.data && e.data.details) || e.message }); };
// In place of something that couldn't be read: what it is ("Your models"), whether the computer answered at all, and the way to try again.
export function trouble(what, e, again) {
  const n = el('div', 'trouble'), own = plain(e), raw = el('pre', 'raw', (e.data && e.data.details) || e.message), acts = el('div', 'mg-acts'); n.setAttribute('role', 'alert'); raw.hidden = true;
  const more = button('small', 'Show details', () => { raw.hidden = !raw.hidden; more.lastChild.textContent = raw.hidden ? 'Show details' : 'Hide details'; more.setAttribute('aria-expanded', !raw.hidden); }); more.setAttribute('aria-expanded', 'false');
  acts.append(button('btn', 'Try again', again)); if (!own || e.data.details) acts.append(more);
  n.append(el('p', null, `${what} couldn't be read. ${own || (e.status ? 'Your computer answered, but something went wrong there.' : 'Your computer didn\'t answer in time.')}`), acts, raw); return n;
}
// The same for a part that has nothing to show yet: it stands at its top until one try works. Later the last things that were read stay.
export function gap(body, what) { let n = null; return { fail(e, again) { console.error(e); n?.remove(); body.prepend(n = trouble(what, e, again)); }, over() { n?.remove(); n = null; } }; }
const BASE = '/api/v1/manage/';
export const ask = (path, o) => get(path[0] === '/' ? path : BASE + path, { ms: 20000, ...o });
export const post = (path, body = {}, o) => ask(path, { body, ...o });
