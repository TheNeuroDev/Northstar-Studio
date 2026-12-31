// Chat: the open conversation. Your computer keeps the chat and writes the answers into it (engine-room\src\chat); this page shows it and says
// what was pressed. So another device sees the same at the same moment, and closing the page stops nothing. What the two say to each other:
// the frame's one stream tells the chat ("chat": whole messages that changed) and the piece of the answer being written ("piece").
// The list: chats-list.js. The message box: chats-box.js. Settings: chats-set.js. Movement: chats-move.js. Map: AGENTS.md "Code map".
import { $, el, icon, button, get, store, phone, wait } from 'kit';
import { live } from 'live';
import { say } from 'say';
import { arrive, leave, open, shut, swap, word, menu, win } from 'chat-move';
import { render, Growing } from 'chat-md';
import * as list from 'chat-list';
import * as box from 'chat-box';
import * as talk from 'chat-talk';

export const API = '/api/v1/chat/';
export const ask = (what, body, ms) => get(API + what, { body, ms });
const root = document.documentElement, letters = 'abcdefghijklmnopqrstuvwxyz0123456789';
const made = (k, n) => { const r = crypto.getRandomValues(new Uint8Array(n)); return k + [...r].map(b => letters[b % 36]).join(''); };
export const newAsk = () => made('a_', 16);
export const narrow = matchMedia('(max-width: 900px)');   // from here on the list is a window, not a column
export const I = {
  pen: '<path d="M4 20l4.5-1 10-10a2.1 2.1 0 00-3-3l-10 10L4 20z"/>', copy: '<rect x="8.5" y="8.5" width="11" height="11" rx="2.5"/><path d="M15.5 8.5V7A2.5 2.5 0 0013 4.500H7A2.5 2.5 0 004.5 7v6A2.5 2.5 0 007 15.500h1.5"/>',
  again: '<path d="M19.5 12a7.5 7.5 0 11-2.2-5.300L19.5 9"/><path d="M19.5 4.500V9H15"/>', aloud: '<path d="M4.5 9.500v5h3.200l4.3 3.700V5.800L7.7 9.500z"/><path d="M15.5 9.200a4 4 0 010 5.600M18 6.700a7.5 7.5 0 010 10.6"/>', stop: '<rect x="6.5" y="6.5" width="11" height="11" rx="2"/>',
  down: '<path d="M12 5v14M6 13l6 6 6-6"/>', left: '<path d="M14.5 6l-6 6 6 6"/>', right: '<path d="M9.5 6l6 6-6 6"/>', chev: '<path d="M7 10l5 5 5-5"/>', check: '<path d="M5 12.500l4.5 4.500L19 7.5"/>', x: '<path d="M6 6l12 12M18 6L6 18"/>',
  globe: '<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.500c2.5 2.4 3.7 5.3 3.7 8.500s-1.2 6.1-3.7 8.500c-2.5-2.4-3.7-5.3-3.7-8.500S9.5 5.9 12 3.500z"/>', think: '<path d="M9 18.500h6M10 21h4"/><path d="M12 3a6.2 6.2 0 00-3.6 11.200c.6.5 1 1.2 1 2v.3h5.200v-.3c0-.8.4-1.5 1-2A6.2 6.2 0 0012 3z"/>',
  memory: '<path d="M7 4.500h10v15l-5-3.6-5 3.600z"/>', file: '<path d="M14 3.500H7.500A2 2 0 005.5 5.500v13a2 2 0 002 2h9a2 2 0 002-2V8z"/><path d="M14 3.500V8h4.500M9 12.500h6M9 16h4"/>', set: '<path d="M4 7h10M18 7h2M4 17h4M12 17h8"/><circle cx="16" cy="7" r="2"/><circle cx="10" cy="17" r="2"/>', dots: '<circle cx="6" cy="12" r="1"/><circle cx="12" cy="12" r="1"/><circle cx="18" cy="12" r="1"/>',
};
export const sign = (name, d, run, cls = 'ib') => { const b = button(cls, '', run, d); b.title = name; b.setAttribute('aria-label', name); return b; };

// What is open. at: place of all[0] on the branch that shows. all: the numbers of the loaded messages, in order. of: number -> message.
export const S = { id: '', win: null, at: 0, all: [], of: new Map(), set: store.get('chats.set', { web: false, think: false, model: {}, memory: 'off', open: 'last' }), sending: [], loaded: false };
let frame = { tell() {}, ready() {}, need() {}, act() {} };
const nodes = new Map();   // number -> its row
const page = el('section', 'chats'), main = el('div', 'talk'), scroll = el('div', 'thread'), msgs = el('div', 'msgs'), start = el('div', 'start'), foot = el('div', 'foot'), bar = el('div', 'standing');
page.id = 'chat'; page.setAttribute('aria-label', 'Chat'); page.hidden = true; scroll.tabIndex = -1; msgs.setAttribute('role', 'log'); msgs.setAttribute('aria-label', 'Conversation'); msgs.setAttribute('aria-live', 'off');
const heard = el('p', 'only-heard'); heard.setAttribute('role', 'status');   // for a screen reader: that an answer is there, not every word of it as it comes
export const trouble = (e, what = 'That didn\'t work. Nothing was changed.') => say(e.status ? e.message : live.up === false ? 'Your computer doesn\'t answer. Nothing was changed.' : what, { kind: 'error', details: e.status ? `HTTP ${e.status}: ${e.message}` : e.message });

/* ---------------- which chat ---------------- */
export function openChat(id, to = 0) {
  if (id === S.id && !to) return;
  box.keep(); talk.stop();
  const same = id === S.id; S.id = id; store.set('chats.open', id); list.mark();
  if (!same) { S.win = null; S.loaded = false; S.want = to; live.chat(id); box.take(); if (!id) { S.loaded = true; clear(); drawStart(); frame.ready(); } else { S.slow = setTimeout(() => { if (!S.loaded) scroll.classList.add('waits'); }, 400); } }
  else goTo(to);
  tellFrame();
}
export const newChat = () => { openChat(''); if (matchMedia('(hover: hover)').matches) box.focus(); };
function clear() { clearTimeout(S.slow); scroll.classList.remove('waits'); S.at = 0; S.all = []; S.of.clear(); nodes.clear(); msgs.replaceChildren(); S.sending = S.sending.filter(p => p.chat === S.id); for (const p of S.sending) msgs.append(p.node); }

/* ---------------- the news ---------------- */
function heardChat(o) {
  if (o.id !== S.id) return;
  if (o.gone) { if (S.sending.some(p => p.chat === o.id)) return; const was = S.loaded; openChat(''); if (was) say('This chat was deleted. It waits in Recently deleted for 30 days.', { kind: 'info' }); return; }
  const fresh = !S.loaded, end = nearEnd(), order = o.order || o.messages.map(m => m.n), had = new Set(S.all);
  if (fresh) { clear(); }
  const was = S.win; S.win = { ...o, messages: undefined }; for (const m of o.messages) S.of.set(m.n, m);
  // What was loaded above stays, as long as it belongs to the branch that shows now.
  const k = o.first - S.at, fits = !fresh && k >= 0 && k <= S.all.length && (k === S.all.length || S.all[k] === order[0]);
  if (fits) S.all = [...S.all.slice(0, k), ...order]; else { S.all = [...order]; S.at = o.first; }
  S.loaded = true;
  // Your message is there now: the one that stood in for it becomes it.
  for (const m of order.map(n => S.of.get(n))) if (m && m.role === 'user' && !had.has(m.n)) { const p = S.sending.find(p => p.chat === S.id && (p.n === m.n || !p.n && p.text === (m.text || ''))); if (p) { S.sending = S.sending.filter(x => x !== p); nodes.set(m.n, p.node); p.node.classList.remove('sending', 'unsent'); p.node.querySelector('.unsent-row')?.remove(); p.node.dataset.n = m.n; p.node.adopt = true; drawn.delete(p.node); } }
  draw(fresh, new Set(o.messages.map(m => m.n)), fits);
  if (fresh) { drawStart(); if (S.want) goTo(S.want); else toEnd(false); S.want = 0; frame.ready(); }
  else if (end || S.mine) toEnd(true);
  S.mine = false;
  if (!was || was.title !== o.title) tellFrame();
  box.stand(); list.writing(o.id, writingNow());
}
export const writingNow = () => { const m = S.of.get(S.all.at(-1)); return m && m.state ? m : S.all.slice(-8).map(n => S.of.get(n)).find(m => m && m.state) || null; };
const soFar = new Map();   // number -> { text, think, step }: what is being written
function heardPiece(o) {
  if (o.id !== S.id) return; const m = S.of.get(o.n); if (!m) return;
  const f = soFar.get(o.n) || { text: '', think: '', step: '' }; soFar.set(o.n, f);
  for (const k of ['text', 'think']) if (o[k]) f[k] = (o[k].at ? f[k].slice(0, o[k].at) : '') + o[k].more;
  if (o.step != null) f.step = o.step;
  due(o.n);
}
// While an answer is written it is drawn a few times a second, and only its end: what stands above it is finished.
const waits = new Set(); let timer = 0;
function due(n) { waits.add(n); if (!timer) timer = setTimeout(() => { timer = 0; const end = nearEnd(), l = [...waits]; waits.clear(); for (const n of l) { const m = S.of.get(n), r = nodes.get(n); if (m && r) grow(r, m); } if (end) stick(); }, document.hidden ? 1000 : 90); }

/* ---------------- drawing ---------------- */
const drawn = new WeakMap();   // row -> what it shows, so that nothing is drawn twice
function draw(fresh, changed, fits) {
  const want = new Set(S.all.map(String));
  for (const c of [...msgs.children]) if (c.dataset.n && !want.has(c.dataset.n) && !c.dataset.goes) { nodes.delete(+c.dataset.n); if (fresh || !fits) c.remove(); else { c.dataset.goes = 1; shut(c, 'message'); } }
  let after = null; const come = [];
  for (const n of S.all) {
    const m = S.of.get(n); let r = nodes.get(n);
    if (!r) { r = el('article', 'msg'); r.dataset.n = n; nodes.set(n, r); if (!fresh && fits) come.push(r); fill(r, m, true); } else if (changed.has(n)) fill(r, m, false);
    const at = after ? after.nextSibling : msgs.firstChild; let next = at; while (next && (next.dataset.goes)) next = next.nextSibling;
    if (next !== r) msgs.insertBefore(r, after ? after.nextSibling : msgs.firstChild);
    after = r;
  }
  for (const p of S.sending) if (p.chat === S.id && msgs.lastChild !== p.node) msgs.append(p.node);
  for (const r of msgs.children) r.classList.toggle('last', r === msgs.lastElementChild);
  if (!fresh && !fits) arrive(msgs, 'fade');   // another branch shows
  for (const r of come) open(r, 'message');
  more.hidden = S.at === 0; skim(come);
}
// The browser skips what is out of sight. Each row gets its real height first, so the thread never jumps under your finger.
function skim(except = []) {
  requestAnimationFrame(() => { if (!msgs.offsetWidth) return; const l = [...msgs.children].filter(r => !r.classList.contains('skim') && !except.includes(r) && !r.classList.contains('last') && !r.classList.contains('sending')), h = l.map(r => r.offsetHeight); l.forEach((r, i) => { r.style.containIntrinsicSize = `auto ${h[i]}px`; r.classList.add('skim'); }); });
}
const names = { user: 'You', assistant: 'Answer' };
function fill(r, m, first) {
  r.className = 'msg ' + (m.role === 'user' ? 'mine' : 'its') + (r.classList.contains('last') ? ' last' : ''); r.setAttribute('aria-label', names[m.role] || '');
  if (m.role === 'user') mine(r, m, first); else its(r, m, first);
}
function branches(m) {
  if (!m.at_of) return null; const [i, all] = m.at_of, b = el('div', 'branch'); b.setAttribute('role', 'group'); b.setAttribute('aria-label', `Version ${i} of ${all}`);
  const go = async d => { try { await ask('show', { chat: S.id, n: m.n, step: d }); } catch (e) { trouble(e); } };
  const l = sign('The version before', I.left, () => go(-1), 'mini'), n = sign('The next version', I.right, () => go(1), 'mini'); l.disabled = i <= 1; n.disabled = i >= all;
  b.append(l, el('span', null, `${i} of ${all}`), n); return b;
}
export async function copy(text, b) {
  let ok = true; try { await navigator.clipboard.writeText(text); } catch { ok = false; const t = el('textarea'); t.value = text; document.body.append(t); t.select(); try { ok = document.execCommand('copy'); } catch {} t.remove(); b.focus(); }
  const s = b.querySelector('svg'), was = s.innerHTML; swap(b, () => { s.innerHTML = ok ? I.check : I.x; }); heard.textContent = ok ? 'Copied' : 'Could not copy'; await wait(1500); swap(b, () => { s.innerHTML = was; });
}

/* ----- your message ----- */
export function fileCard(f, off) {
  const what = { pdf: 'PDF', word: 'Word', video: 'Video', audio: 'Sound' }[f.kind] || 'Text', n = f.pages > 1 && f.kind !== "text" ? `, ${f.pages} pages` : '';
  const c = el(f.open && !off ? 'a' : 'div', 'file-card'); if (f.open && !off) { c.href = f.open; c.target = '_blank'; c.rel = 'noopener noreferrer'; }
  const t = el('span', 'file-t'); t.append(el('b', null, f.name), el('small', null, f.note || what + n)); c.append(icon(I.file), t); c.title = f.name; if (off) c.append(off); return c;
}
function mine(r, m) {
  const k = JSON.stringify([m.text, m.images, m.files, m.at_of]); if (drawn.get(r) === k) return; drawn.set(r, k);
  const l = [];
  const had = r.adopt && r.querySelector('.pics'); r.adopt = false;   // the same pictures are there already: no second look at them
  if (had && m.images && had.children.length === m.images.length) l.push(had);
  else if (m.images && m.images.length) { const p = el('div', 'pics'); for (const u of m.images) { const b = button('pic', '', () => show(u, b)); b.setAttribute('aria-label', 'Open the picture'); const i = el('img'); i.src = u; i.alt = 'A picture you sent'; i.loading = 'lazy'; i.decoding = 'async'; b.append(i); p.append(b); } l.push(p); }
  if (m.files && m.files.length) { const p = el('div', 'files'); p.append(...m.files.map(f => fileCard(f))); l.push(p); }
  if (m.text) { const b = el('div', 'bubble'); b.textContent = m.text; b.dir = 'auto'; l.push(b); }
  const acts = el('div', 'acts'); if (m.n) { acts.append(sign('Edit this message', I.pen, () => box.edit(m), 'mini')); if (m.text) { const c = sign('Copy', I.copy, () => copy(m.text, c), 'mini'); acts.append(c); } const b = branches(m); if (b) { acts.append(b); acts.classList.add('stays'); } }
  l.push(acts); r.replaceChildren(...l);
  // A finger has no "over it": a tap on the message brings its buttons.
  r.onclick = e => { if (!matchMedia('(hover: none)').matches || e.target.closest('button, a') || String(getSelection())) return; const on = !r.classList.contains('on'); for (const o of msgs.querySelectorAll('.mine.on')) if (o !== r) o.classList.remove('on'); r.classList.toggle('on', on); };
}

/* ----- an answer ----- */
function its(r, m, first) {
  let p = r.parts;
  if (!p) {
    p = r.parts = { think: el('div', 'think'), steps: el('div', 'steps'), body: el('div', 'body md'), line: el('div', 'step-line'), end: el('div', 'end'), acts: el('div', 'acts') };
    p.body.dir = 'auto'; p.line.hidden = true; r.replaceChildren(p.think, p.steps, p.body, p.line, p.end, p.acts);
    p.body.addEventListener('click', e => { codeCopy(e); const c = e.target.closest('.cite'), s = c && p.end.querySelector(`[data-i="${c.dataset.i}"]`); if (s) { s.scrollIntoView({ block: 'nearest', inline: 'center', behavior: root.dataset.motion === 'full' ? 'smooth' : 'auto' }); s.focus({ preventScroll: true }); } });
  }
  const writing = !!m.state, was = r.dataset.state || ''; r.dataset.state = m.state || ''; r.setAttribute('aria-busy', writing);
  if (writing) { const f = soFar.get(m.n) || { text: '', think: '', step: '' }; if (m.step && !f.step) f.step = m.step; soFar.set(m.n, f); grow(r, m); }
  else {
    const f = soFar.get(m.n); soFar.delete(m.n); word2(p.line, '');
    thoughts(p, m.think || '', false, m);
    const text = m.text || ''; if (p.full !== text || p.src !== JSON.stringify(m.sources || 0)) { p.full = text; p.src = JSON.stringify(m.sources || 0); p.body.replaceChildren(safe(text, m)); } p.grows = null;
    if (was && f) heard.textContent = m.cut ? m.cut.say : 'The answer is there.';
  }
  ends(p.steps, steps(m), first); ends(p.end, under(m), first); acts(p, m, writing);
}
const safe = (text, m) => { try { return render(text, { sources: m.sources || [] }); } catch (e) { console.error(e); const f = document.createDocumentFragment(), q = el('p', 'plain', text); f.append(q); return f; } };
// What is new in an answer.
function grow(r, m) {
  const p = r.parts, f = soFar.get(m.n); if (!p || !f) return;
  thoughts(p, f.think, !f.text, m);
  if (f.text !== p.full) {   // finished blocks stay as they are, the last one grows in place
    p.full = f.text; p.src = '';
    try { if (!p.grows) { p.grows = new Growing(p.body); } p.grows.set(f.text); } catch (e) { console.error(e); p.grows = null; p.body.textContent = f.text; }
  }
  word2(p.line, f.text && !f.step ? '' : f.step || (m.state === 'waiting' ? 'Waiting for its turn' : f.think ? '' : 'Reading your message'));
}
function word2(e, text) { if (e.dataset.is === text) return; e.dataset.is = text; if (!text) { if (!e.hidden) shut(e, 'row', { keep: true }).then(() => { if (e.dataset.is) e.hidden = false; }); return; } if (e.hidden) { e.hidden = false; e.replaceChildren(el('i', 'dot'), el('span', null, text)); open(e); } else word(e.lastChild, text); }
function thoughts(p, text, now, m) {
  if (!text) { if (p.think.firstChild) p.think.replaceChildren(); return; }
  if (!p.think.firstChild) {
    const b = button('think-b', 'Thoughts', () => { const on = b.getAttribute('aria-expanded') !== 'true'; b.setAttribute('aria-expanded', on); if (on) { t.hidden = false; open(t); } else shut(t, 'row', { keep: true }); }, I.think), t = el('div', 'thoughts'); t.hidden = true; t.tabIndex = 0; b.append(icon(I.chev)); b.setAttribute('aria-expanded', 'false'); p.think.append(b, t); if (p.think.isConnected && now) open(b);
  }
  const [b, t] = p.think.children, s = m.think_ms ? Math.max(1, Math.round(m.think_ms / 1000)) : 0; b.classList.toggle('now', now);
  word(b.querySelector('span'), now ? 'Thinking' : s ? `Thought for ${s} second${s > 1 ? 's' : ''}` : 'Thoughts');
  if (t.textContent !== text) { const down = t.scrollHeight - t.scrollTop - t.clientHeight < 40; if (t.firstChild && text.startsWith(t.firstChild.data)) t.firstChild.appendData(text.slice(t.firstChild.data.length)); else t.textContent = text; if (down) t.scrollTop = t.scrollHeight; }
}
// Small rows with a name each: what is new comes, what is gone goes, the rest stays as it is.
function ends(at, want, first) {
  const has = new Map([...at.children].filter(c => !c.dataset.goes).map(c => [c.dataset.k, c])); let prev = null;
  for (const [k, make] of want) { let c = has.get(k); has.delete(k); if (!c) { c = make(); c.dataset.k = k; if (prev) prev.after(c); else at.prepend(c); if (!first) open(c); } prev = c; }
  for (const c of has.values()) { if (first) c.remove(); else { c.dataset.goes = 1; shut(c); } }
}
const host = u => { try { return new URL(u).hostname.replace(/^www\./, ''); } catch { return ''; } };
const link = (u, cls) => { const a = el('a', cls); if (/^https?:\/\//i.test(u)) { a.href = u; a.target = '_blank'; a.rel = 'noopener noreferrer'; } return a; };
function steps(m) {
  const l = (m.steps || []).map((s, i) => [`${i}${s.do}${s.q || s.url}${s.found ?? s.ok}`, () => {
    const d = el('div', 'did'), bad = s.do === 'search' ? !s.found : !s.ok; d.append(icon(s.do === 'search' ? I.globe : I.file));
    const t = el('span'); if (s.do === 'search') t.append(s.found ? 'Searched for ' : 'Nothing found for ', el('b', null, s.q), s.found ? `, ${s.found} result${s.found > 1 ? 's' : ''}` : '', s.why ? `. ${s.why}` : ''); else t.append(s.ok ? 'Read ' : 'Could not read ', el('b', null, s.title || host(s.url)), s.why ? `. ${s.why}` : '');
    d.classList.toggle('bad', bad); d.append(t); return d;
  }]);
  if (m.asks) l.push(['asks' + m.asks.q, () => {
    const d = el('form', 'asks'), i = el('input'), go = button('small main', 'Search'), no = button('small', 'Don\'t search', () => tell(null)); i.type = 'text'; i.value = m.asks.q; i.maxLength = 200; i.setAttribute('aria-label', 'Words to search for'); go.type = 'submit';
    const tell = async q => { try { await ask('preview', { chat: S.id, n: m.n, q }); } catch (e) { trouble(e); } }; d.onsubmit = e => { e.preventDefault(); if (i.value.trim()) tell(i.value.trim()); };
    const row = el('div', 'row-2'); row.append(go, no); d.append(el('p', null, 'These words would go out to the search engines:'), i, row); return d;
  }]);
  return l;
}
function under(m) {
  const l = [];
  if (m.cut) l.push(['cut' + m.cut.why + m.cut.say, () => {
    const d = el('div', 'cut'), can = m.text || m.think; d.append(el('span', null, m.cut.say));
    d.append(can && m.cut.why !== 'model' ? button('small main', 'Continue', () => press('go-on', { n: m.n })) : button('small main', 'Try again', () => press('again', { ask: newAsk(), n: m.n }))); return d;
  }]);
  if (m.sources && m.sources.length) l.push(['src' + m.sources.length, () => {
    const d = el('div', 'sources'); d.setAttribute('role', 'list'); d.setAttribute('aria-label', 'Sources'); d.append(...m.sources.map(s => { const a = link(s.url, 'source'); a.setAttribute('role', 'listitem'); a.dataset.i = s.i; a.append(el('b', null, String(s.i)), el('span', null, s.title || s.host), el('small', null, s.host || host(s.url))); a.title = s.title || ''; return a; })); return d;
  }]);
  for (const u of m.used || []) l.push(['used' + u.name + u.pages, () => { const d = el('div', 'did'), p = spans(u.pages || []); d.append(icon(I.file)); const t = el('span'); t.append('From ', el('b', null, u.name), p ? `: ${(u.pages.length > 1 ? 'pages ' : 'page ') + p}${u.of ? ' of ' + u.of : ''}` : ''); d.append(t); return d; }]);
  for (const n of m.notes || []) l.push(['note' + n.i + n.state, () => note(m, n)]);
  return l;
}
export const spans = l => { const out = []; for (const n of [...l].sort((a, b) => a - b)) { const o = out.at(-1); if (o && n === o[1] + 1) o[1] = n; else out.push([n, n]); } return out.map(([a, b]) => a === b ? a : `${a} to ${b}`).join(', '); };
function note(m, n) {
  const d = el('div', 'noted ' + n.state), t = el('span'), send = what => ask('note', { chat: S.id, n: m.n, i: n.i, do: what }).catch(trouble); d.append(icon(I.memory), t);
  if (n.state === 'asks') { t.append('Remember this? ', el('b', null, n.text)); if (n.why === 'web' || n.why === 'file') t.append(el('small', null, n.why === 'web' ? 'This chat used a web page, so it waits for you.' : 'This chat used a file, so it waits for you.')); d.append(button('small main', 'Keep', () => send('keep')), button('small', 'Don\'t', () => send('no'))); }
  else if (n.state === 'undone') t.append('Not remembered: ', el('b', null, n.text)); else { t.append('Saved: ', el('b', null, n.text)); d.append(button('small', 'Undo', () => send('undo'))); }
  return d;
}
function acts(p, m, writing) {
  const k = writing ? 'w' : JSON.stringify([m.at_of, m.stats, !!m.text, S.set.voice]); if (p.actsAre === k) return; const first = p.actsAre == null; p.actsAre = k;
  p.acts.classList.toggle('waits', writing); if (writing) return;
  const l = []; if (m.text) { const c = sign('Copy', I.copy, () => copy(m.text, c), 'mini'); l.push(c); }
  l.push(sign('Try again', I.again, () => press('again', { ask: newAsk(), n: m.n }), 'mini'));
  if (m.text && S.set.voice) l.push(talk.aloud(m));
  const b = branches(m); if (b) l.push(b); if (m.stats) l.push(el('span', 'stats', m.stats)); p.acts.replaceChildren(...l);
}
export async function press(what, more) { S.mine = true; try { await ask(what, { chat: S.id, ...more }); } catch (e) { trouble(e); } }
const codeCopy = e => { const b = e.target.closest('[data-copy]'), c = b && b.closest('.code'); if (!c) return; navigator.clipboard?.writeText(c.querySelector('pre').textContent).then(() => { const t = b.lastChild; word(b, 'Copied'); setTimeout(() => word(b, 'Copy'), 1500); }, () => say('Your browser didn\'t allow copying. Mark the text instead.', { kind: 'info' })); };

/* ---------------- sending ---------------- */
// It stands in the thread at once. If your computer doesn't hear it, it stays, says so, and goes out again under the same name: never twice.
export async function send(o) {
  const chat = S.id || made('c_', 14), p = { chat, ask: newAsk(), text: o.text, node: el('article', 'msg mine sending'), o }; S.sending.push(p);
  if (!S.id) { S.id = chat; S.loaded = true; S.at = 0; S.all = []; store.set('chats.open', chat); S.win = null; }   // empty, and known to be: what comes, comes with movement
  mine(p.node, { text: o.text, images: o.images, files: o.show }); msgs.append(p.node); if (!start.hidden) leave(start, 'fade', { keep: true }).then(() => { if (S.id) start.hidden = true; });
  open(p.node, 'message'); toEnd(true); S.mine = true; await out(p); box.stand();
}
async function out(p) {
  const { text, images, files, web, think, parts } = p.o;
  for (let i = 0; ; i++) {
    try {
      const r = await get(API + 'send', { body: { chat: p.chat, ask: p.ask, text, images, files, web, think, parts }, ms: 60000 }); p.n = r.n;
      if (S.id === p.chat) live.chat(p.chat); list.soon(); return;
    } catch (e) {
      if (!e.status && i < 4) { await wait(700 * (i + 1)); while (document.hidden) await wait(400); continue; }   // the phone slept, or changed its network
      p.node.classList.add('unsent'); const row = el('div', 'unsent-row'), again = button('small main', 'Send again', async () => { await shut(row); p.node.classList.remove('unsent'); out(p); }), back = button('small', 'Back into the box', () => { S.sending = S.sending.filter(x => x !== p); shut(p.node, 'message'); box.put(p.o); });
      row.append(el('span', null, e.status ? e.message : 'Not sent. Your computer didn\'t answer.'), again, back); p.node.append(row); open(row); toEnd(true); return;
    }
  }
}
export async function change(m, o) { S.mine = true; await ask('edit', { chat: S.id, ask: newAsk(), n: m.n, text: o.text, images: o.images, files: o.files, keep: o.kept, web: o.web, think: o.think, parts: o.parts }, 60000); }

/* ---------------- scrolling ---------------- */
const nearEnd = () => scroll.scrollHeight - scroll.scrollTop - scroll.clientHeight < 90; let held = false, run = 0;
const stick = () => { if (!held) scroll.scrollTop = scroll.scrollHeight; };
function toEnd(smooth) {   // follows the end for a moment: rows open their room meanwhile
  const me = ++run, t0 = performance.now(), go = smooth && root.dataset.motion === 'full'; held = false; const from = scroll.scrollTop;
  const step = () => { if (me !== run) return; const t = Math.min(1, (performance.now() - t0) / 320), end = scroll.scrollHeight - scroll.clientHeight, e = 1 - (1 - t) ** 3; scroll.scrollTop = go ? Math.max(from, end - 1.5 * scroll.clientHeight) + (end - Math.max(from, end - 1.5 * scroll.clientHeight)) * e : end; if (performance.now() - t0 < 600) requestAnimationFrame(step); };
  step();
}
for (const e of ['wheel', 'touchstart', 'pointerdown', 'keydown']) scroll.addEventListener(e, () => { run++; held = false; }, { passive: true });
const more = el('div', 'more', ''); more.hidden = true; more.append(el('i', 'dot'), el('span', null, 'Earlier messages'));
let fetching = null;
function earlier() {
  return fetching = fetching || (async () => {
    const id = S.id, n = S.all[0]; if (!n || !S.at) return false;
    const o = await get(`${API}before?chat=${encodeURIComponent(id)}&n=${n}`); if (id !== S.id || S.all[0] !== n || !o.messages.length) return false;
    for (const m of o.messages) S.of.set(m.n, m); S.all = [...o.messages.map(m => m.n), ...S.all]; S.at = o.first;
    // The line you look at stays where it is.
    const first = nodes.get(n), top = first.getBoundingClientRect().top, d = document.createDocumentFragment(); scroll.style.overflowAnchor = 'none';
    for (const m of o.messages) { const r = el('article', 'msg'); r.dataset.n = m.n; nodes.set(m.n, r); fill(r, m, true); d.append(r); } msgs.prepend(d); more.hidden = S.at === 0;
    scroll.scrollTop += first.getBoundingClientRect().top - top; skim(); requestAnimationFrame(() => { scroll.style.overflowAnchor = ''; }); return true;
  })().catch(e => { trouble(e, 'The earlier messages didn\'t come. Scroll up to try again.'); return false; }).finally(() => { fetching = null; });
}
const jump = sign('To the end', I.down, () => { toEnd(true); box.focus(true); }, 'jump'); jump.hidden = true; let jumps = false;
scroll.addEventListener('scroll', () => {
  if (scroll.scrollTop < 900 && S.at && S.loaded && !fetching) earlier();
  const is = scroll.scrollHeight - scroll.scrollTop - scroll.clientHeight > 500 && S.all.length > 1; if (is !== jumps) { jumps = is; if (is) { jump.hidden = false; arrive(jump, 'menu'); } else leave(jump, 'menu', { keep: true }).then(() => { if (!jumps) jump.hidden = true; }); }
}, { passive: true });
async function goTo(n) {
  for (let i = 0; !S.all.includes(n) && S.at && i < 60; i++) if (!await earlier()) break;
  if (!S.all.includes(n)) { try { await ask('show', { chat: S.id, n, step: 0 }); await wait(400); for (let i = 0; !S.all.includes(n) && S.at && i < 60; i++) if (!await earlier()) break; } catch { return; } }
  const r = nodes.get(n); if (!r) return; run++; r.classList.remove('skim'); r.scrollIntoView({ block: 'center' }); requestAnimationFrame(() => r.scrollIntoView({ block: 'center' })); if (root.dataset.motion !== 'off') { r.classList.add('found'); setTimeout(() => r.classList.remove('found'), 1800); }
}

/* ---------------- a picture, large ---------------- */
let big = null;
export function show(u, by) {
  if (!big) { big = win('chat-pic', 'Picture', 'big-pic'); big.img = el('img'); big.body.append(big.img); }
  big.img.src = u; big.img.alt = 'The picture, large'; big.open(by);
}

/* ---------------- before the first message ---------------- */
function drawStart() {
  const is = !S.id || S.loaded && !S.all.length && !S.sending.length; if (!is) { if (!start.hidden) { start.hidden = true; } return; }
  const l = [el('h2', null, 'What\'s on your mind?')], recent = list.recent(4);
  if (narrow.matches && recent.length) { const r = el('div', 'recent'); r.setAttribute('role', 'group'); r.setAttribute('aria-label', 'Recent chats'); r.append(...recent.map(c => { const b = button('recent-b', c.title || 'New chat', () => openChat(c.id)); b.title = c.title; return b; })); l.push(r); }
  const was = start.hidden; start.replaceChildren(...l); start.hidden = false; if (was && S.loaded && !page.hidden) arrive(start, 'up');
}

/* ---------------- how the model stands ---------------- */
// One small line above the box, never a card, except while the first model is still coming.
const GB = b => (b / 2 ** 30).toFixed(1), left = s => s < 50 ? 'less than a minute' : s < 5400 ? `about ${Math.round(s / 60) || 1} minute${Math.round(s / 60) > 1 ? 's' : ''}` : `about ${Math.round(s / 3600)} hours`;
function standing() {
  const st = live.status, d = ((live.downloads && live.downloads.list) || []).find(d => d.feature === 'chat' && !['done', 'stopped', 'failed'].includes(d.state)), name = (st && st.chat_model) || S.set.model.name || '';
  if (d && !name) return ['coming', d];
  if (!st || live.up === false) return ['']; const sw = st.switching, loads = sw && !['done', 'error'].includes(sw.stage) && ['llm', 'talk'].includes(sw.engine);
  if (!name) return ['none']; if (loads) return ['loads', name];
  if (sw && sw.stage === 'error' && sw.engine === 'llm') return ['failed', sw.error || '']; if (['llm', 'talk'].includes(st.engine) && st.ready || writingNow()) return ['']; return ['off', name];
}
let stood = '';
function drawStanding() {
  const [k, x] = standing(), key = k + (k === 'coming' ? '' : x || '');
  if (k === 'coming' && stood === key) return coming(x); if (key === stood) return; stood = key;
  const put = () => {
    bar.className = 'standing ' + k; bar.replaceChildren();
    if (k === 'off') bar.append(el('span', null, 'The model isn\'t loaded. It loads when you send.'), button('small', 'Load it now', () => get('/gw/use', { body: { engine: 'llm', profile: '', force: false } }).catch(trouble)));
    if (k === 'loads') { const m = el('div', 'meter turns'); m.append(el('i')); bar.append(el('span', null, `Loading ${x}`), m); }
    if (k === 'failed') bar.append(el('span', null, 'The model didn\'t load.'), button('small main', 'Try again', () => get('/gw/use', { body: { engine: 'llm', profile: '', force: false } }).catch(trouble)), button('small', 'Show details', () => say('The model didn\'t load.', { kind: 'error', details: x || 'No reason was given.' })));
    if (k === 'none') bar.append(el('span', null, 'There is no chat model yet. What you write waits for it.'), button('small main', 'Choose a model', () => frame.go('manage')));
    if (k === 'coming') { const t = el('div'), m = el('div', 'meter'); t.append(el('b', null, 'Your chat model is being downloaded'), el('small')); m.append(el('i')); bar.append(t, m); coming(x); }
  };
  if (!k) return void shut(bar, 'row', { keep: true }).then(() => { if (!stood) bar.replaceChildren(); else bar.hidden = false; }); if (bar.hidden) { put(); bar.hidden = false; open(bar); } else swap(bar, put);
}
function coming(d) { const f = d.bytes ? (d.have || 0) / d.bytes : null; bar.querySelector('small').textContent = [d.bytes ? `${GB(d.have || 0)} of ${GB(d.bytes)} GB` : '', d.left ? left(d.left) + ' left' : ''].filter(Boolean).join(', ') + '. What you write now is sent when it\'s ready.'; bar.querySelector('.meter').classList.toggle('turns', f == null); if (f != null) bar.querySelector('i').style.width = f * 100 + '%'; }

/* ---------------- the model, once, at the top ---------------- */
export async function models() { return await get(API + 'models'); }
export async function pick(m) {
  if ((live.status && live.status.answering) || writingNow()) return say('An answer is still being written. Stop it or let it finish, then change the model.', { kind: 'info' });
  try { await get('/gw/models/use', { body: { role: 'chat', path: m.file } }); await get('/gw/use', { body: { engine: 'llm', profile: '', force: false } }); say(`Chat uses ${m.name} now.`); await settings(); } catch (e) { trouble(e, 'The model was not changed.'); }
}
async function modelMenu(by) {
  let o; try { o = await models(); } catch (e) { return trouble(e); }
  const runs = { slowly: 'Runs, but slowly', no: 'Not recommended' };
  menu(by, [...o.models.map(m => ({ icon: icon(m.current ? I.check : ''), text: m.name, note: [`${GB(m.bytes)} GB`, m.sees && 'sees pictures', runs[m.runs], !m.ready && 'still coming'].filter(Boolean).join(', '), off: !m.ready, run: () => { if (!m.current) pick(m); } })), { icon: icon(I.set), text: 'Get another model', run: () => frame.go('manage') }]);
}
export async function settings() { try { S.set = await get(API + 'settings'); store.set('chats.set', S.set); } catch (e) { if (!e.status) return; } tellFrame(); box.stand(); drawStanding(); }

/* ---------------- the frame around it ---------------- */
const ACTS = [{ k: 'new', l: 'New chat', i: I.pen }, { k: 'set', l: 'Chat settings', i: I.set }];
function tellFrame() { frame.tell({ view: 'chat', part: '', title: (S.win && S.win.title) || (S.id && list.title(S.id)) || 'New chat', sub: (live.status && live.status.chat_model) || S.set.model.name || 'No model yet', menu: narrow.matches, acts: ACTS, tabs: [], over: 0, full: false }); }
export const visible = on => { page.hidden = false; page.classList.toggle('away-now', !on); page.inert = !on; if (on) { tellFrame(); box.stand(); } else { box.keep(); talk.stop(); } };
export function act(k, by) { if (k === 'new') newChat(); if (k === 'set') import('chat-set').then(m => m.open(by)); if (k === 'model') modelMenu(by); if (k === 'menu') list.toggle(by); }
export async function picture(url) { newChat(); try { box.picture(await (await fetch(url)).blob()); } catch (e) { trouble(e, 'The picture didn\'t come.'); } }
export async function begin(f) {
  frame = f; foot.append(jump, bar, box.node); bar.hidden = true; scroll.append(more, msgs); main.append(scroll, start, foot, heard); page.append(list.node, main); start.hidden = true; $('#page').append(page); page.hidden = false;
  live.on((kind, o) => { if (kind === 'chat') heardChat(o); else if (kind === 'piece') heardPiece(o); else { if (kind === 'chats') list.news(o); if (['status', 'downloads', 'up'].includes(kind)) { drawStanding(); if (kind === 'status') tellFrame(); } } });
  narrow.addEventListener('change', () => { tellFrame(); drawStart(); });
  box.begin(); const set = settings(), first = list.load();
  let id = S.set.open === 'new' ? '' : store.get('chats.open', null);
  if (id === null) { await Promise.race([first, wait(1500)]); id = (list.recent(1)[0] || {}).id || ''; }   // this device was never here: the newest one
  S.id = '\n'; openChat(id); first.then(() => { drawStart(); tellFrame(); });
  set.then(async () => { if (S.set.first) (await import('chat-set')).first(); });
}
