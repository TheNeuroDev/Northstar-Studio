// Manage, as a section of the frame: what Northstar can do on this computer, your models, the room they take, and Northstar itself. One
// page with large headings, nothing folded away. This file lays the sections out; each is a file of its own (manage-*.js), and one that
// fails says so in its place and leaves the others alone. Program: engine-room\src\manage\. Map: AGENTS.md "Code map".
import { $, el, button } from 'kit';
import { live } from 'live';
import { ask } from 'manage-kit';

// In the order of the page. One line each.
const ALL = [
  () => import('manage-features'),   // Downloads (while there are any), Features
  () => import('manage-models'),
  () => import('manage-storage'),
  () => import('manage-updates'),
  () => import('manage-power'),
  () => import('manage-remote'),
  () => import('manage-pings'),      // Notifications on your phone: needs the remote connection
  () => import('manage-move'),
  () => import('manage-here'),       // This Northstar, Advanced
  () => import('manage-uninstall'),  // before Advanced, which is always the last
];

export default async function make(box, { go, today }) {
  $('#manageCss').media = 'all';
  const inner = el('div', 'mg'), index = el('nav', 'mg-index'), page = el('div', 'mg-page'); index.setAttribute('aria-label', 'Parts of Manage'); inner.append(index, page); box.append(inner);
  let at = '';   // which section the way through marks. Named before the sections are made: they may hide themselves at once
  const m = { go, today, info: await ask('/api/v1/manage'), parts: [], jump };
  for (const get of ALL) {
    let l; try { l = [(await get()).default].flat(); } catch (e) { console.error(e); l = [{ id: 'gap' + m.parts.length, title: '', make: b => b.append(el('p', 'note', 'A part of this page didn\'t open. Reload the page to try again.')) }]; }
    for (const s of l) {
      const sec = el('section', 'mg-sec'), h = el('h2', null, s.title), body = el('div', 'mg-body'); sec.id = 'mg-' + s.id; h.id = sec.id + '-h'; h.tabIndex = -1; sec.setAttribute('aria-labelledby', h.id); sec.append(h, body);
      const p = { ...s, sec, now: null }, end = m.parts.findIndex(p => p.id === 'advanced'); page.insertBefore(sec, end < 0 ? null : m.parts[end].sec); m.parts.splice(end < 0 ? m.parts.length : end, 0, p);
      try { p.now = s.make(body, m, { show(is) { sec.hidden = !is; draw(); } }) || {}; } catch (e) { console.error(e); body.append(el('p', 'note', 'This part didn\'t open. Reload the page to try again.')); p.now = {}; }
    }
  }
  // The way through a long page, on wide windows only.
  function draw() {
    const l = m.parts.filter(p => !p.sec.hidden && p.title);
    index.replaceChildren(...l.map(p => { const b = button('', p.title, () => jump(p.id)); b.dataset.k = p.id; return b; })); mark(at, true);
  }
  function mark(k, anew) { if (k === at && !anew) return; at = k; for (const b of index.children) if (b.dataset.k === k) b.setAttribute('aria-current', 'true'); else b.removeAttribute('aria-current'); }
  box.addEventListener('scroll', () => { const y = box.getBoundingClientRect().top + 96; let k = ''; for (const p of m.parts) if (!p.sec.hidden && p.title && p.sec.getBoundingClientRect().top <= y) k = p.id; if (box.scrollTop + box.clientHeight >= box.scrollHeight - 4) k = m.parts.filter(p => !p.sec.hidden && p.title).at(-1)?.id || k; mark(k); }, { passive: true });
  function jump(id) { const p = m.parts.find(p => p.id === id); if (!p) return; p.sec.scrollIntoView({ block: 'start', behavior: document.documentElement.dataset.motion === 'full' ? 'smooth' : 'instant' }); $('h2', p.sec).focus({ preventScroll: true }); }
  draw(); mark(m.parts.find(p => !p.sec.hidden && p.title)?.id || '');

  // What goes on, as it happens. Only while this section shows.
  let off = null;
  const tell = kind => { for (const p of m.parts) try { p.now.live?.(kind); } catch (e) { console.error(e); } };
  return {
    show(o = {}) {
      off = off || live.on(kind => tell(kind));
      for (const p of m.parts) try { p.now.show?.(o); } catch (e) { console.error(e); }
      if (o.at) requestAnimationFrame(() => jump(o.at));
    },
    hide() { off?.(); off = null; for (const p of m.parts) p.now.hide?.(); },
  };
}
