// Chat: the list of your chats. A column beside the conversation; on a small screen a window from the left. The pinned ones first, then Today,
// Yesterday, This week and Older. Find looks inside every message. Map: AGENTS.md "Code map".
import { el, icon, button, get, arrows } from 'kit';
import { say } from 'say';
import { arrive, instead, rows, trade, word, menu, win } from 'chat-move';
import { API, I, S, ask, narrow, sign, trouble } from 'chat-base';
import { openChat, newChat, newPrivate } from 'chat';

let all = [], sync = -1, now = new Set(), asked = 0;
export const node = el('nav', 'list'); node.setAttribute('aria-label', 'Your chats');
const head = el('div', 'list-head'), find = el('input', 'find'), scroll = el('div', 'list-scroll'), body = el('div', 'list-body'), hits = el('div', 'list-body hits'), fresh = button('btn new', 'New chat', () => { shutDrawer(); newChat(); }, I.pen), alone = sign('Private chat: nothing of it is kept', I.moon, () => { shutDrawer(); newPrivate(); }), news_ = el('div', 'list-new');
find.type = 'search'; find.placeholder = 'Find in all chats'; find.setAttribute('aria-label', 'Find in all chats'); find.enterKeyHint = 'search'; find.autocomplete = 'off'; hits.hidden = true;
const search = el('label', 'find-box'); search.append(icon('<circle cx="11" cy="11" r="6.5"/><path d="M16 16l4 4"/>'), find); news_.append(fresh, alone); head.append(search, news_); scroll.append(body, hits); node.append(head, scroll);
const nodes = new Map(), heads = new Map();   // kept, so that a row that changes its place glides there

export const recent = n => [...all].sort((a, b) => b.at - a.at).slice(0, n);
export const title = id => (all.find(c => c.id === id) || {}).title || '';
export async function load() {
  const me = ++asked;
  try { const o = await get(API + 'list'); if (me !== asked) return; sync = o.sync; all = o.chats || []; draw(); } catch (e) { if (!all.length) empty('Your chats didn\'t come. They are safe on your computer.', button('small', 'Try again', load)); }
}
let later = 0; export const soon = () => { clearTimeout(later); later = setTimeout(load, 120); };
export function news(o) { if (!o) return; now = new Set(o.writing || []); if (o.sync !== sync) soon(); for (const [id, r] of nodes) r.classList.toggle('writes', now.has(id)); }
export function writing(id, is) { is ? now.add(id) : now.delete(id); nodes.get(id)?.classList.toggle('writes', !!is); }
export function mark() { for (const [id, r] of nodes) { const b = r.firstChild; if (id === S.id) b.setAttribute('aria-current', 'page'); else b.removeAttribute('aria-current'); } }

const start = d => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
export function group(at, today = new Date()) {
  const t = start(today); if (at >= t) return 'Today'; const y = new Date(today); y.setDate(y.getDate() - 1); if (at >= start(y)) return 'Yesterday';
  const w = new Date(today); w.setDate(w.getDate() - 6); return at >= start(w) ? 'This week' : 'Older';
}
let drawn = false;
function empty(text, b) { if (!b && body.textContent === text) return; const e = el('div', 'list-empty'); e.append(el('p', null, text)); if (b) e.append(b); trade(body, () => body.replaceChildren(e)); }
function draw() {
  if (!all.length) { nodes.clear(); empty('Your chats will be here.'); drawn = true; return; }
  if (body.querySelector('.list-empty')) trade(body, () => body.replaceChildren()); const want = []; let g = '';
  for (const c of [...all.filter(c => c.pinned), ...all.filter(c => !c.pinned)]) {
    const k = c.pinned ? 'Pinned' : group(c.at); if (k !== g) { g = k; let h = heads.get(k); if (!h) heads.set(k, h = el('h3', null, k)); want.push(h); }
    want.push(row(c));
  }
  for (const id of [...nodes.keys()]) if (!all.some(c => c.id === id)) nodes.delete(id);
  const first = !drawn; rows(body, want, first || !node.offsetParent); if (first) arrive(body, 'fade'); drawn = true; mark();
}
function row(c) {
  let r = nodes.get(c.id);
  if (!r) {
    r = el('div', 'chat-row'); const b = button('chat-b', '', () => { shutDrawer(); openChat(c.id); }), t = el('span'), more = sign('More', I.dots, () => options(r.chat, more), 'mini'); b.append(t); more.setAttribute('aria-haspopup', 'menu'); more.setAttribute('aria-expanded', 'false'); r.append(b, el('i', 'dot'), more); t.textContent = c.title || 'New chat'; nodes.set(c.id, r);
    b.addEventListener('contextmenu', e => { if (matchMedia('(hover: hover)').matches) { e.preventDefault(); options(r.chat, more); } });
  }
  r.chat = c; const t = r.querySelector('.chat-b span'); if (t) word(t, c.title || 'New chat'); r.firstChild.title = c.title || ''; r.lastChild.setAttribute('aria-label', `More for ${c.title || 'New chat'}`); r.classList.toggle('writes', now.has(c.id) || !!c.writing); return r;
}
arrows(body, () => [...body.querySelectorAll('.chat-b')]); arrows(hits, () => [...hits.querySelectorAll('.hit')]);
find.addEventListener('keydown', e => { if (e.key === 'ArrowDown') { e.preventDefault(); (finds ? hits : body).querySelector('.chat-b, .hit')?.focus(); } if (e.key === 'Escape' && find.value) { e.preventDefault(); e.stopPropagation(); find.value = ''; look(); } });

/* ---------------- the menu of one chat ---------------- */
function options(c, by) {
  menu(by, [
    { icon: icon(I.pen), text: 'Rename', run: () => rename(c) },
    { icon: icon('<path d="M9 4h6l-1 6 3 3.500H7L10 10z"/><path d="M12 13.500V20"/>'), text: c.pinned ? 'Take off the pin' : 'Pin', run: () => change(c, { pinned: !c.pinned }) },
    { icon: icon('<path d="M12 4v11M7.5 10.500L12 15l4.5-4.5"/><path d="M5 19.500h14"/>'), text: 'Export', run: () => { const a = el('a'); a.href = `${API}export?chat=${encodeURIComponent(c.id)}`; a.download = ''; document.body.append(a); a.click(); a.remove(); } },
    { icon: icon('<path d="M5 7h14M10 7V4.500h4V7M7 7l.8 12.500h8.400L17 7"/>'), text: 'Delete', danger: true, run: () => remove(c) },
  ], { right: true });
}
async function change(c, o) { const was = { ...c }; Object.assign(c, o); draw(); try { await ask('set', { chat: c.id, ...o }); soon(); } catch (e) { Object.assign(c, was); draw(); trouble(e); } }
function rename(c) {
  const r = nodes.get(c.id), b = r.firstChild, i = el('input', 'rename'); i.value = c.title || ''; i.maxLength = 120; i.setAttribute('aria-label', 'Name of this chat'); let done = false;
  const end = keep => { if (done) return; done = true; i.replaceWith(b); arrive(b, 'fade'); b.focus(); const v = i.value.trim(); if (keep && v && v !== c.title) change(c, { title: v }); };
  i.onkeydown = e => { e.stopPropagation(); if (e.isComposing) return; if (e.key === 'Enter') { e.preventDefault(); end(true); } if (e.key === 'Escape') { e.preventDefault(); end(false); } }; i.onblur = () => end(true); b.replaceWith(i); arrive(i, 'fade'); i.focus(); i.select();
}
async function remove(c) {
  const at = all.indexOf(c), open = S.id === c.id; all = all.filter(x => x !== c); draw(); if (open) newChat();
  try { await ask('delete', { chat: c.id }); } catch (e) { all.splice(at, 0, c); draw(); return trouble(e); }
  say('Deleted. It stays in Recently deleted for 30 days.', { seconds: 8, action: { label: 'Undo', run: async () => { try { await get('/api/v1/deleted/restore', { body: { kind: 'chats', ids: [c.id] } }); await load(); if (open) openChat(c.id); } catch (e) { trouble(e, 'It didn\'t come back. It is still in Recently deleted.'); } } } });
}

/* ---------------- find ---------------- */
let wait = 0, turn = 0, finds = false;   // finds: the hits stand where the list was
find.addEventListener('input', () => { clearTimeout(wait); wait = setTimeout(look, find.value.trim().length > 1 ? 180 : 0); });
async function look() {
  const q = find.value.trim(), me = ++turn; if (q.length < 2) { if (finds) { finds = false; instead(hits, body); } return; }
  let l; try { l = (await get(`${API}find?q=${encodeURIComponent(q)}`)).found; } catch (e) { if (me === turn) trouble(e, 'The search didn\'t work.'); return; } if (me !== turn) return;
  const put = () => hits.replaceChildren(...(l.length ? l.map(hit) : [el('p', 'list-empty', `Nothing with \u201c${q}\u201d in your chats.`)])); hits.setAttribute('aria-label', `${l.length} found`);
  if (!finds) { finds = true; put(); instead(body, hits); } else trade(hits, put);
}
function hit(h) {
  const b = button('hit', '', () => { shutDrawer(); openChat(h.chat, h.n || 0); }), s = el('small'); b.append(el('b', null, h.title || 'New chat'), s);
  for (const [i, p] of String(h.bit || '').split(/[\u00ab\u00bb]/).entries()) if (p) s.append(i % 2 ? el('mark', null, p) : p); return b;
}

/* ---------------- on a small screen: a window from the left ---------------- */
let drawer = null;
function shutDrawer() { drawer?.close(); }
export function toggle() { if (!drawer) drawer = win('chat-list', 'Your chats', 'drawer', 'left'); drawer.body.append(node); draw(); drawer.open(); }
narrow.addEventListener('change', () => { if (!narrow.matches && drawer) { if (drawer.d.open) drawer.close(); document.querySelector('#chat').prepend(node); } });
