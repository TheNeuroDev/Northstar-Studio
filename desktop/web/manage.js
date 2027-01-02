// Manage, as a section of the frame: what Northstar can do on this computer, your models, the room they take, and Northstar itself. One
// page with large headings, nothing folded away. This file lays the sections out; each is a file of its own (manage-*.js), and one that
// fails says so in its place and leaves the others alone. Program: engine-room\src\manage\. Map: AGENTS.md "Code map".
import { $, el, button, wait, come, motion, store } from 'kit';
import { live } from 'live';
import { cover, covers } from 'say';
import { ask, back, gone as out, leave, off as shut, reveal } from 'manage-kit';

// One line each, in the order in which they are made: what stands inside another part comes after it.
const ALL = [
  () => import('manage-features'),   // Downloads (while there are any), Features
  () => import('manage-look'),       // Appearance
  () => import('manage-models'),
  () => import('manage-login'),      // App lock
  () => import('manage-remote'),     // Remote access
  () => import('manage-pings'),      // in it: Phone notifications
  () => import('manage-safe'),
  () => import('manage-move'),
  () => import('manage-storage'),
  () => import('manage-power'),
  () => import('manage-updates'),
  () => import('manage-here'),       // Advanced, About Northstar
  () => import('manage-logs'),       // in Advanced: Diagnostic log. For the owner only
  () => import('manage-uninstall'),  // in About Northstar
];
// The order of the page (Chandler's, Jan 2): what is opened most comes first, what moves or removes things last. One flat list, no groups.
// 'chat' is the Chat section's place; its part comes with the new Chat.
const ORDER = ['downloads', 'look', 'chat', 'features', 'models', 'login', 'remote', 'safe', 'move', 'storage', 'power', 'updates', 'advanced', 'here'];
const INSIDE = { pings: 'remote', logs: 'advanced', uninstall: 'here' };
const rank = id => { const i = ORDER.indexOf(id); return i < 0 ? ORDER.length : i; };

export default async function make(box, { go, today }) {
  const css = $('#manageCss'), all = ALL.map(get => get().then(f => [f.default].flat(), e => { console.error(e); return null; }));   // asked for at once, not one after the other
  css.media = 'all'; if (!css.sheet) await Promise.race([new Promise(ok => { css.onload = ok; }), wait(2000)]);
  const inner = el('div', 'mg'), index = el('nav', 'mg-index'), page = el('div', 'mg-page'); index.setAttribute('aria-label', 'Settings sections'); inner.append(index, page);
  // Switched off meanwhile (config\engine-room.json): nothing here works any more and its numbers are old, so this lies over them, with the way on.
  shut.hear = () => { inner.inert = true; const c = cover('This settings page was turned off on the PC', 'Reload to open the current one.', button('btn main', 'Reload', () => { store.set('manage', true); location.reload(); })); covers(c, c => box.append(c)); c.querySelector('button').focus(); };
  const info = await ask('/api/v1/manage').catch(e => { if (!shut.is) throw e; }); if (!info) return { show() {}, hide() {} };
  const m = { go, today, info, parts: [], jump };
  const shown = () => m.parts.filter(p => p.on && p.title && !p.inside), top = n => n.getBoundingClientRect().top;   // before the sections: one that hides itself while it is made asks for them already
  for (const get of all) for (const s of await get || [{ id: 'gap' + m.parts.length, title: '', make: b => b.append(el('p', 'note', 'A section couldn\'t be loaded. Reload the page to try again.')) }]) {
    const inside = m.parts.find(p => p.id === INSIDE[s.id]), sec = el('section', inside ? 'mg-sub' : 'mg-sec'), h = el(inside ? 'h3' : 'h2', null, s.title), body = el('div', 'mg-body'), way = button('', s.title, () => jump(s.id)); sec.id = 'mg-' + s.id; h.id = sec.id + '-h'; h.tabIndex = -1; sec.setAttribute('aria-labelledby', h.id); sec.append(h, body); way.dataset.k = s.id;
    const p = { ...s, sec, way, h, inside, on: true, now: null }, next = inside ? null : m.parts.find(p => !p.inside && rank(p.id) > rank(s.id));
    if (inside) inside.sec.append(sec); else { page.insertBefore(sec, next ? next.sec : null); index.insertBefore(way, next ? next.way : null); }
    m.parts.splice(next ? m.parts.indexOf(next) : m.parts.length, 0, p); way.hidden = !s.title;
    try { p.now = s.make(body, m, { show: is => show(p, is) }) || {}; } catch (e) { console.error(e); body.append(el('p', 'note', 'This section couldn\'t be loaded. Reload the page to try again.')); p.now = {}; }
  }
  // A section comes and goes as a whole. Downloads keep their place in the way through, or it would move under the mouse when one starts.
  function show(p, is) {
    if (is === p.on) return; p.on = is; if (p.id !== 'downloads') p.way.hidden = !is; else if (is) { const turned = back(p.way); p.way.style.visibility = ''; if (!turned) come(p.way, { from: 'none' }); } else leave(p.way, () => { p.way.style.visibility = 'hidden'; }, true);
    if (is) { back(p.sec); reveal(p.sec); } else leave(p.sec, () => { p.sec.hidden = true; });
    mark();
  }

  /* ---------------- where you are ---------------- */
  function mark() {
    const l = shown(), y = top(box) + 96, end = box.scrollTop && box.scrollTop + box.clientHeight >= box.scrollHeight - 4, k = ((end ? l.at(-1) : l.filter(p => top(p.sec) <= y).at(-1)) || l[0] || {}).id;
    for (const p of m.parts) if (p.id === k) p.way.setAttribute('aria-current', 'true'); else p.way.removeAttribute('aria-current');
  }
  // What you point at, have chosen or read stays where it is when news opens or closes a row above it: the page moves by as much. (What
  // browsers do for this by themselves ends at the top of the page, and an iPhone doesn't do it at all.) aim: where a jump goes meanwhile.
  // held stands at y. In a frame the browser may tell of a scroll before the observer hears of the room that opened, and then a look at held
  // would take the new place for the right one: so a scroll moves y by as much as it scrolled, and only the observer measures again. gone: out of sight meanwhile, where nothing scrolls.
  let over = null, held = null, y = 0, was = 0, aim = 0, gone = false; const at = n => top(n) - top(box);   // from the top of the section, which slides itself when it comes in
  const moved = () => { const by = gone ? 0 : box.scrollTop - was; y -= by; was += by; return by; };
  const seen = n => { if (!n || !page.contains(n) || !n.checkVisibility()) return false; const r = n.getBoundingClientRect(), b = box.getBoundingClientRect(); return r.bottom > b.top && r.top < b.bottom; };
  function hold(anew) { if (box.hidden) return; moved(); const b = box.getBoundingClientRect(), n = [over, document.activeElement, document.elementFromPoint(b.left + b.width / 2, b.top + 24)].find(seen)?.closest('button, a, input, select, .mrow, h2, h3, .mg-sec') || shown().map(p => p.sec).find(seen); if (n !== held || anew && n && Math.abs(at(n) - y) >= 1) { held = n; y = n ? at(n) : 0; } }
  box.style.overflowAnchor = 'none';
  new ResizeObserver(() => { if (box.hidden) { gone = true; return; } moved(); gone = false; if (aim) to(aim, true); else if (held && held.isConnected && Math.abs(at(held) - y) >= .5) box.scrollTop += at(held) - y; was = box.scrollTop; hold(true); mark(); }).observe(page);
  box.addEventListener('scroll', () => { if (!box.hidden && moved()) { if (over) over = document.elementFromPoint(px, py); hold(); } mark(); }, { passive: true });
  // A mouse that rests gets a pointerover too, whenever something moves under it, and before the observer could move it back: that is no pointing.
  let px = -1, py = -1;
  page.addEventListener('pointerover', e => { const mouse = e.pointerType === 'mouse'; if (mouse && e.clientX === px && e.clientY === py && over && over.isConnected) return; px = e.clientX; py = e.clientY; over = mouse ? e.target : null; hold(); }); page.addEventListener('pointerleave', () => { over = null; }); page.addEventListener('focusin', () => hold());
  // What a part puts out of sight and shows again fades, wherever it is: nothing is suddenly there or gone. What opens and closes its own room (come and leave in
  // manage-kit.js) does so already, and what was put in just now was never seen, so it has no way out.
  const sight = new MutationObserver(l => {
    const seen = new Set(), off = [], fresh = l.flatMap(r => [...r.addedNodes]);
    for (const { type, target: n, oldValue } of l) {
      if (type !== 'attributes' || seen.has(n)) continue; seen.add(n); if (!n.isConnected || motion() === 'off') continue;
      if (n.hidden) { if (oldValue === null && !n.leaving && !fresh.some(f => f.contains(n))) off.push(n); }
      else if (oldValue !== null) { if (n.leaving ? !back(n) : !n.getAnimations().length) come(n, { from: 'none' }); }
    }
    if (off.length && !box.hidden) { out(off); sight.takeRecords(); }
  });
  sight.observe(inner, { subtree: true, childList: true, attributes: true, attributeFilter: ['hidden'], attributeOldValue: true });
  const to = (p, now) => p.sec.scrollIntoView({ block: 'start', behavior: !now && document.documentElement.dataset.motion === 'full' ? 'smooth' : 'instant' });
  function jump(id, now) { const p = m.parts.find(p => p.id === id && p.on); if (!p) return; aim = p; setTimeout(() => { if (aim === p) aim = 0; hold(true); }, 900); to(p, now); p.h.focus({ preventScroll: true }); }

  // What goes on, as it happens. Only while this section shows.
  let off = null, here = false;
  const each = f => m.parts.map(p => { try { return f(p.now); } catch (e) { console.error(e); return null; } });
  return {
    async show(o = {}) {
      off = off || live.on(kind => each(n => n.live?.(kind))); const first = !here, got = Promise.all(each(n => n.show?.(o))); here = true;
      // The first time all of it comes together, unless your computer takes long to look: then the rest opens where it belongs.
      if (first) { await Promise.race([got, wait(250)]); box.append(inner); come(inner, { from: 'none' }); mark(); hold(true); }
      if (o.at) requestAnimationFrame(() => jump(o.at, first));
    },
    hide() { off?.(); off = null; each(n => n.hide?.()); },
  };
}
