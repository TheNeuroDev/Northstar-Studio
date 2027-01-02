// Chat: the open conversation. Your computer keeps the chat and writes the answers into it (engine-room\src\chat); this page shows it and says
// what was pressed. So another device sees the same at the same moment, and closing the page stops nothing. What the two say to each other:
// the frame's one stream tells the chat ("chat": whole messages that changed) and the piece of the answer being written ("piece").
// The list: chats-list.js. The message box: chats-box.js. Settings: chats-set.js. Movement: chats-move.js. Map: AGENTS.md "Code map".
import { $, el, icon, button, get, store, phone, wait } from 'kit';
import { live } from 'live';
import { say } from 'say';
import { API, I, S, ask, copyText, isPrivate, keepSet, made, narrow, newAsk, sign, trouble } from 'chat-base';
import { arrive, leave, open, shut, swap, trade, word, menu, win } from 'chat-move';
import { render, Growing } from 'chat-md';
import * as list from 'chat-list';
import * as box from 'chat-box';
import * as talk from 'chat-talk';

const root = document.documentElement;
let frame = { tell() {}, ready() {}, need() {}, act() {} };
const nodes = new Map();   // number -> its row
const page = el('section', 'chats'), main = el('div', 'talk'), scroll = el('div', 'thread'), msgs = el('div', 'msgs'), start = el('div', 'start'), foot = el('div', 'foot'), late = el('div', 'late'), bar = el('div', 'standing');
// Not "chat": that stands in the address (#chat), and with each step back the browser would take the keyboard away from where it is.
page.id = 'chat-page'; page.setAttribute('aria-label', 'Chat'); page.hidden = true; scroll.tabIndex = -1; late.hidden = true; late.setAttribute('role', 'status'); msgs.setAttribute('role', 'log'); msgs.setAttribute('aria-label', 'Conversation'); msgs.setAttribute('aria-live', 'off');
const heard = el('p', 'only-heard'); heard.setAttribute('role', 'status');   // for a screen reader: that an answer is there, not every word of it as it comes

/* ---------------- which chat ---------------- */
export function openChat(id, to = 0) {
  if (id === S.id && !to) return;
  const same = id === S.id; box.keep(); same ? talk.stop() : talk.hush();
  const was = S.id; S.id = id; remember(id); list.mark(); root.toggleAttribute('data-private', isPrivate());
  if (!same) { if (isPrivate(was)) endPrivate(was, !!S.win || S.sending.some(p => p.chat === was)); S.win = null; S.loaded = false; S.want = to; live.chat(id); box.take(); clear(); if (!id) { S.loaded = true; if (S.set.draft) box.given(S.set.draft); drawStart(); frame.ready(); } else waiting(); }
  else goTo(to);
  tellFrame();
}
// It is asked for, and doesn't come at once: a quiet line, and after some seconds a sentence with something to press. It is never simply empty.
function waiting() {
  clearTimeout(S.slow); const still = k => () => { if (S.loaded) return; scroll.classList.add('waits'); lateSays(k); if (k === 'soon') S.slow = setTimeout(still('long'), 4600); }; S.slow = setTimeout(still('soon'), 400);
}
function lateSays(k) {
  if ((late.dataset.is || '') === k) return; late.dataset.is = k; if (!k) return void (late.hidden || leave(late, 'fade', { keep: true }).then(() => { if (!late.dataset.is) late.hidden = true; }));
  const put = () => late.replaceChildren(...(k === 'soon' ? [el('i', 'dot'), el('span', null, 'Opening chat')] : [el('p', null, 'This chat is taking longer than usual to load. It is stored on your PC.'), button('small', 'Try again', () => { lateSays('soon'); waiting(); live.again(); })]));
  if (late.hidden) { put(); late.hidden = false; arrive(late, 'fade'); } else trade(late, put);
}
const forgetTab = () => { try { sessionStorage.removeItem('northstar.chats.here'); } catch {} };
// A page that is only drawn anew (after an update, or by the phone) opens where you were. Of a private chat only this tab knows.
function remember(id) { try { sessionStorage.setItem('northstar.chats.here', id); if (!isPrivate(id)) store.set('chats.open', id); } catch {} }
export const newChat = () => { openChat(''); if (matchMedia('(hover: hover)').matches) box.focus(); };
// It opens without a word from your computer: there is nothing of it yet.
export function newPrivate() { openChat(made('p_', 14)); forgetTab(); S.loaded = true; clearTimeout(S.slow); drawStart(); box.stand(); frame.ready(); if (matchMedia('(hover: hover)').matches) box.focus(); }
// Left: gone, a moment later, in case your finger slipped.
const ends_ = new Map();
function endPrivate(id, had) {
  const end = () => { ends_.delete(id); S.ended.add(id); S.sending = S.sending.filter(p => p.chat !== id); box.forget(id); ask('delete', { chat: id }).catch(() => {}); }; if (!had) return end();
  ends_.set(id, setTimeout(end, 8000)); say('Private chat closed. Nothing was saved.', { kind: 'info', seconds: 7, action: { label: 'Reopen', run: () => { if (!ends_.has(id)) return; clearTimeout(ends_.get(id)); ends_.delete(id); openChat(id); } } });
}
// The conversation that was open fades where it stands while the next one comes.
function fade() {
  if (!msgs.firstChild || page.hidden || root.dataset.motion === 'off') return; const g = scroll.cloneNode(false), l = el('div', 'msgs'), at = scroll.scrollTop; g.classList.add('ghost'); g.removeAttribute('tabindex'); g.setAttribute('aria-hidden', 'true');
  if (!more.hidden) g.append(more.cloneNode(true)); l.append(...msgs.children); g.append(l); scroll.after(g); g.scrollTop = at; leave(g, 'fade');
}
function clear() { fade(); clearTimeout(S.slow); scroll.classList.remove('waits'); lateSays(''); S.at = 0; S.all = []; S.of.clear(); nodes.clear(); msgs.replaceChildren(); for (const p of S.sending) if (p.chat === S.id) msgs.append(p.node); }   // what waits for another chat stays, and is drawn again when that one opens

/* ---------------- the news ---------------- */
function heardChat(o) {
  if (o.id !== S.id) return;
  if (o.gone) {
    if (S.sending.some(p => p.chat === o.id) || isPrivate() && S.loaded && !S.win) return; const was = S.loaded, p = isPrivate(); S.win = null; openChat('');
    if (p) say('The private chat has ended. Nothing was saved.', { kind: 'info' }); else if (was) say('This chat was deleted. It is kept in Recently deleted for 30 days.', { kind: 'info' }); return;
  }
  const fresh = !S.loaded, end = nearEnd(), order = o.order || o.messages.map(m => m.n), had = new Set(S.all);
  if (fresh) { clear(); }
  const was = S.win; S.win = { ...o, messages: undefined }; if (fresh && o.draft) box.given(o.draft); for (const m of o.messages) S.of.set(m.n, m);
  // What was loaded above stays, as long as it belongs to the branch that shows now.
  const k = o.first - S.at, fits = !fresh && k >= 0 && k <= S.all.length && (k === S.all.length || S.all[k] === order[0]);
  if (fits) S.all = [...S.all.slice(0, k), ...order]; else { S.all = [...order]; S.at = o.first; }
  S.loaded = true;
  // Your message is there now: the one that stood in for it becomes it.
  for (const m of order.map(n => S.of.get(n))) if (m && m.role === 'user' && !had.has(m.n)) { const p = S.sending.find(p => p.chat === S.id && (p.n === m.n || !p.n && m.n > p.after && p.text === (m.text || ''))); if (p) { S.sending = S.sending.filter(x => x !== p); nodes.set(m.n, p.node); p.node.classList.remove('sending', 'unsent'); p.node.querySelector('.unsent-row')?.remove(); p.node.dataset.n = m.n; p.node.adopt = true; drawn.delete(p.node); } }
  draw(fresh, new Set(o.messages.map(m => m.n)), fits);
  if (fresh) { drawStart(); if (S.want) goTo(S.want); else toEnd(false); S.want = 0; frame.ready(); }
  else if (end || S.mine) toEnd(true);
  S.mine = false;
  if (!was || was.title !== o.title) tellFrame();
  box.stand(); list.writing(o.id, writingNow());
}
// Where the answer n stands, for the voice that reads it.
export const saidSoFar = n => { const m = S.of.get(n), f = soFar.get(n); return m && !m.state ? { text: m.text || '', over: true } : { text: (f && f.text) || '', over: false }; };
// Stop means the answer to what you asked here; without one, what is being written. Another device's question goes on.
const mine_ = new Set(); export function toStop() { const l = S.all.filter(n => (S.of.get(n) || {}).state), own = l.filter(n => mine_.has(n)), w = l => l.find(n => S.of.get(n).state === 'writing') || l[0]; return w(own) || w(l); }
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
  if (!fresh && !fits) { fade(); nodes.clear(); }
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
  if (fresh || !fits) arrive(msgs, 'fade');   // another chat, another branch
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
  const l = sign('Previous version', I.left, () => go(-1), 'mini'), n = sign('Next version', I.right, () => go(1), 'mini'); l.disabled = i <= 1; n.disabled = i >= all;
  b.append(l, el('span', null, `${i} of ${all}`), n); return b;
}
export async function copy(text, b) {
  const ok = await copyText(text, b), s = b.querySelector('svg'), was = s.innerHTML; swap(b, () => { s.innerHTML = ok ? I.check : I.x; }); heard.textContent = ok ? 'Copied' : 'Could not copy'; await wait(1500); swap(b, () => { s.innerHTML = was; });
}

/* ----- your message ----- */
// look: what a press does. A PDF is a link to its own address instead: the browser's viewer shows it in a window of its own, beside the chat.
export function fileCard(f, off, look) {
  const what = { pdf: 'PDF', word: 'Word', video: 'Video', audio: 'Audio' }[f.kind] || 'Text', n = (f.pages > 1 && f.kind !== "text" ? `, ${f.pages} pages` : '') + (f.cut ? ', beginning only' : '');
  const pdf = !off && /\.pdf$/.test(f.open || ''), c = pdf ? el('a', 'file-card') : look ? button('file-card', '', () => look(c)) : el('div', 'file-card'); if (pdf) { c.href = f.open; c.target = '_blank'; c.rel = 'noopener noreferrer'; }
  const t = el('span', 'file-t'); t.append(el('b', null, f.name), el('small', null, f.note || what + n)); c.append(icon(I.file), t); c.title = pdf || look ? `Open ${f.name}` : f.name; if (off) c.append(off); return c;
}
// A file that you sent, in a window over the chat: its words, the pictures that were taken from a video, a recording.
let looks = null;
async function lookAt(f, n, i, card) {
  if (card.classList.contains('asked')) return; card.classList.add('asked'); let o; try { o = await get(`${API}look?chat=${encodeURIComponent(S.id)}&n=${n}&i=${i}`); } catch (e) { return trouble(e, 'The file could not be opened.'); } finally { card.classList.remove('asked'); } if (!card.isConnected) return;
  if (!looks) looks = win('chat-look', ''); const l = [], note = t => l.push(el('p', 'note', t)), paged = f.kind === 'pdf' && o.pages.length > 1, drawn = f.kind === 'word' || /\.(md|markdown)$/i.test(f.name); looks.title.textContent = f.name;
  if (o.sound) { const a = el('audio'); a.controls = true; a.src = o.sound; a.setAttribute('aria-label', f.name); l.push(a); looks.d.addEventListener('close', () => a.pause(), { once: true }); }
  if (o.pictures.length) { const g = el('div', 'shots'); g.append(...o.pictures.map((u, k) => { const s = el('figure'), p = el('img'), t = (o.times || [])[k]; p.src = u; p.alt = t ? `At ${t}` : 'Video frame'; s.append(p); if (t) s.append(el('figcaption', null, t)); return s; })); l.push(g); note('Frames extracted from the video for the model. The video itself is not stored.'); }
  if (drawn && o.pages.length) { const b = el('div', 'md'); b.append(safe(o.pages.join('\n\n'), {})); l.push(b); } else if (o.pages.length) { const b = el('div', 'pages'); o.pages.forEach((t, k) => { if (paged) b.append(el('h3', null, `Page ${k + 1}`)); b.append(el('pre', f.kind === 'pdf' ? 'prose' : null, t)); }); l.push(b); }
  if (o.more) note('Only the beginning is shown.');
  if (f.open) { const a = el('a', 'btn', f.kind !== 'text' && /\.txt$/.test(f.open) ? 'Save text' : 'Save file'), r = el('div', 'sheet-row'); a.href = f.open; a.download = f.kind !== 'text' && /\.txt$/.test(f.open) ? `${f.name}.txt` : f.name; r.append(a); l.push(r); }
  looks.body.replaceChildren(...l); looks.open(); looks.body.scrollTop = 0;
}
function mine(r, m) {
  const k = JSON.stringify([m.text, m.images, m.files, m.at_of]); if (drawn.get(r) === k) return; drawn.set(r, k);
  const l = [];
  const had = r.adopt && r.querySelector('.pics'); r.adopt = false;   // the same pictures are there already: no second look at them
  if (had && m.images && had.children.length === m.images.length) l.push(had);
  else if (m.images && m.images.length) { const p = el('div', 'pics'); for (const u of m.images) { const b = button('pic', '', () => show(u, b)); b.setAttribute('aria-label', 'Open image'); const i = el('img'); i.src = u; i.alt = 'Attached image'; i.loading = 'lazy'; i.decoding = 'async'; b.append(i); p.append(b); } l.push(p); }
  if (m.files && m.files.length) { const p = el('div', 'files'); p.append(...m.files.map((f, i) => fileCard(f, null, f.look && (c => lookAt(f, m.n, i, c))))); l.push(p); }
  if (m.text) { const b = el('div', 'bubble'); b.textContent = m.text; b.dir = 'auto'; l.push(b); }
  const acts = el('div', 'acts'); if (m.n) { acts.append(sign('Edit message', I.pen, () => box.edit(m), 'mini')); if (m.text) { const c = sign('Copy', I.copy, () => copy(m.text, c), 'mini'); acts.append(c); } const b = branches(m); if (b) { acts.append(b); acts.classList.add('stays'); } }
  const touch = matchMedia('(hover: none)').matches; acts.hidden = touch && !acts.classList.contains('stays') && !r.classList.contains('on'); l.push(acts); r.replaceChildren(...l);
  // A finger has no "over it": a tap on the message brings its buttons.
  const turn = (o, on) => { const a = o.querySelector('.acts'); o.classList.toggle('on', on); if (!a || a.classList.contains('stays')) return; if (on) { a.hidden = false; open(a); } else shut(a, 'row', { keep: true }).then(() => { if (o.classList.contains('on')) a.hidden = false; }); };
  r.onclick = e => { if (!touch || !m.n || e.target.closest('button, a') || String(getSelection())) return; for (const o of msgs.querySelectorAll('.mine.on')) if (o !== r) turn(o, false); turn(r, !r.classList.contains('on')); };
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
  if (writing) { const f = soFar.get(m.n) || { text: p.full || '', think: '', step: '' };   /* Continue: what is there stays until the rest comes */ if (m.step && !f.step) f.step = m.step; soFar.set(m.n, f); grow(r, m); }
  else {
    const f = soFar.get(m.n); soFar.delete(m.n); word2(p.line, '');
    thoughts(p, m.think || '', false, m);
    const text = m.text || ''; if (p.full !== text || p.src !== JSON.stringify(m.sources || 0)) { p.full = text; p.src = JSON.stringify(m.sources || 0); p.body.replaceChildren(safe(text, m)); } p.grows = null;
    if (was && f) heard.textContent = m.cut ? m.cut.say : 'Answer complete.';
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
    try { const go = !p.grows, had = p.body.firstChild; if (go) p.grows = new Growing(p.body); p.grows.set(f.text); if (go && had) p.grows.end(); } catch (e) { console.error(e); p.grows = null; p.body.textContent = f.text; }
  }
  word2(p.line, m.asks || f.text && !f.step ? '' : f.step || (m.state === 'waiting' ? 'Queued' : f.think ? '' : 'Processing prompt'));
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
    const t = el('span'); const q = el('b', null, s.q), why = s.why && s.why !== 'No results.' ? ' ' + s.why : ''; if (s.do === 'search' && !s.q) t.append('No search was made.' + (why || ' There were no search terms.')); else if (s.do === 'search') t.append(...(s.found ? ['Searched for ', q, `, ${s.found} result${s.found > 1 ? 's' : ''}${why && '.' + why}`] : !why ? ['No results for ', q] : /^ You declined/.test(why) ? ['Not searched: ', q, '.' + why] : ['The search for ', q, ' failed.' + why])); else t.append(s.ok ? 'Read ' : 'Could not read ', el('b', null, s.title || host(s.url)), s.why ? `. ${s.why}` : '');
    d.classList.toggle('bad', bad); d.append(t); return d;
  }]);
  if (m.asks) l.push(['asks' + m.asks.q, () => {
    const d = el('form', 'asks'), i = el('input'), go = button('small main', 'Search'), no = button('small', 'Skip', () => tell(null)); i.type = 'text'; i.value = m.asks.q; i.maxLength = 200; i.setAttribute('aria-label', 'Search terms'); go.type = 'submit';
    const tell = async q => { try { await ask('preview', { chat: S.id, n: m.n, q }); } catch (e) { trouble(e); } }; d.onsubmit = e => { e.preventDefault(); if (i.value.trim()) tell(i.value.trim()); };
    const row = el('div', 'row-2'); row.append(go, no); d.append(el('p', null, 'Search terms to be sent:'), i, row); return d;
  }]);
  return l;
}
function under(m) {
  const l = [];
  if (m.left) l.push(['left' + m.left, () => { const d = el('div', 'did'); d.append(icon(I.dots), el('span', null, `Context limit reached: the first ${m.left > 1 ? m.left + ' messages' : 'message'} of this chat ${m.left > 1 ? 'were' : 'was'} not included.`)); return d; }]);
  if (m.cut) l.push(['cut' + m.cut.why + m.cut.say, () => {
    const d = el('div', 'cut'), can = m.text || m.think; d.append(el('span', null, m.cut.say));
    d.append(can && m.cut.why !== 'model' ? button('small main', 'Continue', () => press('go-on', { n: m.n })) : button('small main', 'Try again', () => press('again', { n: m.n }))); return d;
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
  if (n.state === 'asks') { t.append('Save to memory? ', el('b', null, n.text)); if (n.why === 'web' || n.why === 'file') t.append(el('small', null, n.why === 'web' ? 'Requires confirmation because this chat contains a web page.' : 'Requires confirmation because this chat contains a file.')); d.append(button('small main', 'Keep', () => send('keep')), button('small', 'Discard', () => send('no'))); }
  else if (n.state === 'undone') t.append('Not saved: ', el('b', null, n.text)); else { t.append('Saved: ', el('b', null, n.text)); d.append(button('small', 'Undo', () => send('undo'))); }
  return d;
}
function acts(p, m, writing) {
  const k = writing ? 'w' : JSON.stringify([m.at_of, m.stats, !!m.text, S.set.voice]); if (p.actsAre === k) return; const first = p.actsAre == null; p.actsAre = k;
  p.acts.classList.toggle('waits', writing); if (writing) return;
  const l = []; if (m.text) { const c = sign('Copy', I.copy, () => copy(m.text, c), 'mini'); l.push(c); }
  l.push(sign('Try again', I.again, () => press('again', { n: m.n }), 'mini'));
  if (m.text && S.set.voice) l.push(talk.aloud(m));
  const b = branches(m); if (b) l.push(b); if (m.stats) l.push(el('span', 'stats', m.stats)); p.acts.replaceChildren(...l);
}
// One name for one intent: a second press, or a second try after an answer that was lost, is not a second version. Later it is a new one.
const names_ = new Map();
async function once(k, run) { if (!names_.has(k)) names_.set(k, newAsk()); const a = names_.get(k); try { const r = await run(a); if (r && r.answer) mine_.add(r.answer); setTimeout(() => names_.delete(k), 2000); return r; } catch (e) { if (e.status) names_.delete(k); throw e; } }
export async function press(what, more) { const chat = S.id; S.mine = true; try { if (what === 'again') await once('again ' + more.n, a => ask(what, { chat, ask: a, ...more })); else { await ask(what, { chat, ...more }); mine_.add(more.n); } } catch (e) { trouble(e); } }
const codeCopy = e => { const b = e.target.closest('[data-copy]'), c = b && b.closest('.code'); if (c) copyText(c.querySelector('pre').textContent, b).then(ok => { if (ok) { word(b, 'Copied'); setTimeout(() => word(b, 'Copy'), 1500); } else say('The browser blocked copying. Select the text instead.', { kind: 'info' }); }); };

/* ---------------- sending ---------------- */
// It stands in the thread at once. If your computer doesn't hear it, it stays, says so, and goes out again under the same name: never twice.
// chat: where it was written. here: that one is still open. Otherwise it goes out all the same, and is seen when its chat is opened again.
export async function send(o, chat, here) {
  const p = { chat, ask: newAsk(), text: o.text, node: el('article', 'msg mine sending'), o, after: here && S.loaded ? S.all.at(-1) || 0 : Infinity }; S.sending.push(p);
  if (here && !S.id) { S.id = chat; S.loaded = true; S.at = 0; S.all = []; S.win = null; } if (here) remember(chat);   // empty, and known to be: what comes, comes with movement
  mine(p.node, { text: o.text, images: o.images, files: o.show }); if (here) { msgs.append(p.node); if (!start.hidden) drawStart(); open(p.node, 'message'); toEnd(true); S.mine = true; } await out(p); box.stand();
}
const drop = p => { S.sending = S.sending.filter(x => x !== p); };
async function out(p) {
  const { text, images, files, web, net, think, parts, after } = p.o, ms = images && images.length ? 60000 : 20000;
  for (let i = 0; ; i++) {
    const t0 = performance.now();
    try {
      const r = await get(API + 'send', { body: { chat: p.chat, ask: p.ask, after, text, images, files, web, net, think, parts }, ms }); p.n = r.n; mine_.add(r.answer);
      if (S.id !== p.chat) drop(p); else if (nodes.has(p.n) && nodes.get(p.n) !== p.node) { drop(p); p.node.remove(); }   // the chat's own news have it
      if (S.id === p.chat) { live.chat(p.chat); if (p.o.spoke && S.set.aloud) talk.follow(r.answer, () => S.id === p.chat ? saidSoFar(r.answer) : null); } list.soon(); return;
    } catch (e) {
      if (S.ended.has(p.chat)) return drop(p);
      if (isPrivate(p.chat) && e.data && e.data.code === 'gone') {   // nothing of it can come back: a new one takes the words
        drop(p); S.ended.add(p.chat); if (S.id !== p.chat) return; box.forget(p.chat); S.win = null; newPrivate(); box.put({ ...p.o, show: [] }); say('The private chat had ended and nothing was saved. Your text is in the message box of a new one.', { kind: 'info' }); return;
      }
      // The phone slept, or changed its network: again. But not when your computer took it and said nothing all that time: then you hear it now, not in minutes.
      if (!e.status && i < 4 && (e.name !== 'TimeoutError' || performance.now() - t0 > ms + 3000)) { await wait(700 * (i + 1)); while (document.hidden) await wait(400); continue; }
      if (!S.sending.includes(p)) return;   // it was heard all the same, and stands in the chat
      p.node.classList.add('unsent'); const row = el('div', 'unsent-row'), again = button('small main', 'Resend', async () => { await shut(row); p.node.classList.remove('unsent'); out(p); }), back = button('small', 'Move to message box', () => { drop(p); shut(p.node, 'message').then(() => drawStart()); box.put(p.o); });
      row.append(el('span', null, e.status ? e.message : 'Not sent. Your PC did not respond.'), again, back); p.node.append(row); open(row); if (S.id === p.chat) toEnd(true);
      else say(`A message was not sent. It is kept in its chat${list.title(p.chat) ? `, \u201c${list.title(p.chat)}\u201d` : ''}.`, { kind: 'error', action: { label: 'Open chat', run: () => openChat(p.chat) } }); return;
    }
  }
}
export const change = (chat, m, o) => { if (S.id === chat) S.mine = true; const b = { chat, n: m.n, text: o.text, images: o.images, files: o.files, keep: o.kept, web: o.web, net: o.net, think: o.think, parts: o.parts }; return once('edit ' + JSON.stringify(b), a => ask('edit', { ...b, ask: a }, 60000)); };

/* ---------------- scrolling ---------------- */
const nearEnd = () => scroll.scrollHeight - scroll.scrollTop - scroll.clientHeight < 90; let held = false, run = 0, busy = 0, pin = true;   // pin: you are at the end, so the end stays in view whatever grows
const stick = () => { if (!held) scroll.scrollTop = scroll.scrollHeight; };
const sized = new ResizeObserver(() => { if (pin && S.loaded && performance.now() > busy) stick(); }); sized.observe(msgs); sized.observe(scroll);   // the keyboard of a phone, too
function toEnd(smooth) {
  const me = ++run, t0 = performance.now(), go = smooth && root.dataset.motion === 'full'; held = false; pin = true; busy = go ? t0 + 330 : 0; const from = scroll.scrollTop;
  const step = () => { if (me !== run) return; const t = Math.min(1, (performance.now() - t0) / 320), end = scroll.scrollHeight - scroll.clientHeight, e = 1 - (1 - t) ** 3; scroll.scrollTop = go ? Math.max(from, end - 1.5 * scroll.clientHeight) + (end - Math.max(from, end - 1.5 * scroll.clientHeight)) * e : end; if (performance.now() - t0 < 330) requestAnimationFrame(step); };
  step();
}
for (const e of ['wheel', 'touchstart', 'pointerdown', 'keydown']) scroll.addEventListener(e, () => { run++; held = false; busy = 0; }, { passive: true });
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
  })().catch(e => { trouble(e, 'Earlier messages could not be loaded. Scroll up to retry.'); return false; }).finally(() => { fetching = null; });
}
const jump = sign('Scroll to latest', I.down, () => { toEnd(true); box.focus(true); }, 'jump'); jump.hidden = true; let jumps = false;
scroll.addEventListener('scroll', () => {
  if (performance.now() > busy) pin = nearEnd();
  if (scroll.scrollTop < 900 && S.at && S.loaded && !fetching) earlier();
  const is = scroll.scrollHeight - scroll.scrollTop - scroll.clientHeight > 500 && S.all.length > 1; if (is !== jumps) { jumps = is; if (is) { jump.hidden = false; arrive(jump, 'menu'); } else leave(jump, 'menu', { keep: true }).then(() => { if (!jumps) jump.hidden = true; }); }
}, { passive: true });
async function goTo(n) {
  for (let i = 0; !S.all.includes(n) && S.at && i < 60; i++) if (!await earlier()) break;
  if (!S.all.includes(n)) { try { await ask('show', { chat: S.id, n, step: 0 }); await wait(400); for (let i = 0; !S.all.includes(n) && S.at && i < 60; i++) if (!await earlier()) break; } catch { return; } }
  const r = nodes.get(n); if (!r) return; run++; busy = 0; pin = false; r.classList.remove('skim'); r.scrollIntoView({ block: 'center' }); requestAnimationFrame(() => r.scrollIntoView({ block: 'center' })); if (root.dataset.motion !== 'off') { r.classList.add('found'); setTimeout(() => r.classList.remove('found'), 1800); }
}

/* ---------------- a picture, large ---------------- */
let big = null;
export function show(u) {
  if (!big) { big = win('chat-pic', 'Picture', 'big-pic'); big.img = el('img'); big.body.append(big.img); }
  big.img.src = u; big.img.alt = 'Image viewer'; big.open();
}

/* ---------------- before the first message ---------------- */
function drawStart() {
  const is = () => !S.id || S.loaded && !S.all.length && !S.sending.length; if (!is()) { if (!start.hidden) leave(start, 'fade', { keep: true }).then(() => { if (!is()) start.hidden = true; }); return; }
  const p = isPrivate(), l = p ? [el('h2', null, 'Private chat'), el('p', 'start-note', 'This chat is not saved to your chats, memory or backups. It is deleted when you leave it.'), button('quiet', 'Leave private chat', newChat)] : [el('h2', null, 'What\'s on your mind?'), button('quiet', 'Private chat', newPrivate, I.moon)], recent = list.recent(4);
  if (!p && narrow.matches && recent.length) { const r = el('div', 'recent'); r.setAttribute('role', 'group'); r.setAttribute('aria-label', 'Recent chats'); r.append(...recent.map(c => { const b = button('recent-b', c.title || 'New chat', () => openChat(c.id)); b.title = c.title; return b; })); l.push(r); }
  const was = start.hidden, k = JSON.stringify([p, l.length > 2 && recent.map(c => [c.id, c.title])]), put = () => start.replaceChildren(...l); if (was) put(); else if (start.dataset.k !== k) trade(start, put); start.dataset.k = k; start.hidden = false; if (was && S.loaded && !page.hidden) arrive(start, 'up');
}

/* ---------------- how the model stands ---------------- */
// One small line above the box, never a card, except while the first model is still coming.
const GB = b => (b / 2 ** 30).toFixed(1), left = s => s < 50 ? 'less than a minute' : s < 5400 ? `about ${Math.round(s / 60) || 1} minute${Math.round(s / 60) > 1 ? 's' : ''}` : `about ${Math.round(s / 3600)} hours`;
const coming_ = () => ((live.downloads && live.downloads.list) || []).find(d => d.feature === 'chat' && !['done', 'stopped', 'failed'].includes(d.state)), modelName = () => (live.status && live.status.chat_model) || S.set.model.name || '';
function standing() {
  const st = live.status, d = coming_(), name = modelName();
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
    if (k === 'off') bar.append(el('span', null, 'The model is not loaded. It loads when you send a message.'), button('small', 'Load now', () => get('/gw/use', { body: { engine: 'llm', profile: '', force: false } }).catch(trouble)));
    if (k === 'loads') { const m = el('div', 'meter turns'); m.append(el('i')); bar.append(el('span', null, `Loading ${x}`), m); }
    if (k === 'failed') bar.append(el('span', null, 'The model could not be loaded.'), button('small main', 'Try again', () => get('/gw/use', { body: { engine: 'llm', profile: '', force: false } }).catch(trouble)), button('small', 'Show details', () => say('The model could not be loaded.', { kind: 'error', details: x || 'No error details are available.' })));
    if (k === 'none') bar.append(el('span', null, 'No chat model is installed. Messages are queued until one is.'), button('small main', 'Choose a model', () => frame.go('manage')));
    if (k === 'coming') { const t = el('div'), m = el('div', 'meter'); t.append(el('b', null, 'Downloading the chat model'), el('small')); m.append(el('i')); bar.append(t, m); coming(x); }
  };
  if (!k) return void shut(bar, 'row', { keep: true }).then(() => { if (!stood) bar.replaceChildren(); else bar.hidden = false; }); if (bar.hidden) { put(); bar.hidden = false; open(bar); } else trade(bar, put);
}
function coming(d) { const f = d.bytes ? (d.have || 0) / d.bytes : null; bar.querySelector('small').textContent = [d.bytes ? `${GB(d.have || 0)} of ${GB(d.bytes)} GB` : '', d.left ? left(d.left) + ' left' : ''].filter(Boolean).join(', ') + '. Messages are sent when it is ready.'; bar.querySelector('.meter').classList.toggle('turns', f == null); if (f != null) bar.querySelector('i').style.width = f * 100 + '%'; }

/* ---------------- the model, once, at the top ---------------- */
export async function models() { return await get(API + 'models'); }
export async function pick(m) {
  if ((live.status && live.status.answering) || writingNow()) return say('An answer is still being generated. Stop it or wait for it to finish, then change the model.', { kind: 'info' });
  try { await get('/gw/models/use', { body: { role: 'chat', path: m.file } }); await get('/gw/use', { body: { engine: 'llm', profile: '', force: false } }); say(`Chat model changed to ${m.name}.`); await settings(); return true; } catch (e) { trouble(e, 'The model was not changed.'); }
}
async function modelMenu(by) {
  let o; try { o = await models(); } catch (e) { return trouble(e); }
  const runs = { slowly: 'Runs, but slowly', no: 'Not recommended' }, takes = m => [m.sees && [I.eye, 'Image input'], m.sees && [I.film, 'Video input, as frames'], m.hears && [I.ear, 'Audio input']].filter(Boolean);
  menu(by, [...o.models.map(m => ({ icon: icon(m.current ? I.check : ''), text: m.name, marks: takes(m), note: [m.ready ? `${GB(m.bytes)} GB` : 'Downloading', m.ctx && `Context: ${Math.round(m.ctx / 1024)}K`, runs[m.runs]].filter(Boolean).join(', '), off: !m.ready, run: () => { if (!m.current) pick(m); } })), { icon: icon(I.set), text: 'Get another model', run: () => frame.go('manage') }]);
}
// Another model, chosen here, in Manage or on another device, or one that is loaded now: what it takes is asked anew.
let knows = null; function other() { const st = live.status || {}, k = (st.chat_model || '') + (['llm', 'talk'].includes(st.engine) && st.ready ? ' is there' : ''), was = knows; knows = k; if (was != null && was !== k) settings(); }
export async function settings() { try { S.set = await get(API + 'settings'); keepSet(); if (S.set.draft && !S.id) box.given(S.set.draft); } catch (e) { if (!e.status) return; } tellFrame(); box.stand(); drawStanding(); }

/* ---------------- the frame around it ---------------- */
const ACTS = [{ k: 'new', l: 'New chat', i: I.pen }, { k: 'set', l: 'Chat settings', i: I.set }];
function tellFrame() { frame.tell({ view: 'chat', part: '', title: isPrivate() && !(S.win && S.win.named) ? 'Private chat' : (S.win && S.win.title) || (S.id && list.title(S.id)) || 'New chat', sub: modelName() || (coming_() ? 'Downloading' : 'No model'), menu: narrow.matches, acts: ACTS, tabs: [], over: 0, full: false }); }
export const visible = on => { page.hidden = false; page.classList.toggle('away-now', !on); page.inert = !on; if (on) { tellFrame(); box.stand(); } else { box.keep(); talk.hush(); } };
export function act(k, by) { if (k === 'new') newChat(); if (k === 'set') import('chat-set').then(m => m.open()); if (k === 'model') modelMenu(by); if (k === 'menu') list.toggle(); }
export async function picture(url) { newChat(); try { box.picture(await (await fetch(url)).blob()); } catch (e) { trouble(e, 'The image could not be loaded.'); } }
export async function begin(f) {
  frame = f; foot.append(jump, bar, box.node); bar.hidden = true; scroll.append(more, msgs); main.append(scroll, late, start, foot, heard); page.append(list.node, main); start.hidden = true; $('#page').append(page); page.hidden = false;
  live.on((kind, o) => { if (kind === 'chat') heardChat(o); else if (kind === 'piece') heardPiece(o); else { if (kind === 'chats') { list.news(o); if (o && o.net != null && S.set.net != null && o.net !== S.set.net) { S.set.net = o.net; box.otherNet(); settings(); } } if (['status', 'downloads', 'up'].includes(kind)) { drawStanding(); tellFrame(); if (kind === 'status') other(); } } });
  narrow.addEventListener('change', () => { tellFrame(); drawStart(); });
  foot.inert = true;   // until a chat is open
  box.begin(); const set = settings(), first = list.load();
  if (!store.get('chats.set', null)) await Promise.race([set, wait(1500)]);
  let id = S.set.open === 'last' ? store.get('chats.open', null) : ''; try { id = sessionStorage.getItem('northstar.chats.here') ?? id; } catch {}
  if (id === null) { await Promise.race([first, wait(1500)]); id = (list.recent(1)[0] || {}).id || ''; }   // this device was never here: the newest one
  S.id = '\n'; openChat(id); foot.inert = false; first.then(() => { drawStart(); tellFrame(); });
  setTimeout(() => import('chat-set').catch(() => {}), 2500);   // so that the first press on it shows at once
}
