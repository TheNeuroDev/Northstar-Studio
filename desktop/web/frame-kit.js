// Northstar's frame: the small things that its other files share. Map: AGENTS.md "Code map".
export const $ = (s, at = document) => at.querySelector(s);
export const UI = window.NORTHSTAR_UI || {};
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
  const me = { d, body, title: h, open() { if (d.open) return; d.showModal(); over.push(me); tell(); }, close() { out(); d.close(); } };
  d.addEventListener('close', () => { if (!d.open) out(); });   // Esc
  // Closed with Esc, and what opened it is gone (it was in the page inside): the keyboard goes on at the section, not at the top again.
  d.addEventListener('cancel', () => setTimeout(() => { if (document.activeElement === document.body) $('#sections [aria-current]')?.focus(); }, 60));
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
