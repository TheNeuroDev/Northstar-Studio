// Chat: the message box. One layout everywhere: + on the left (photos, files, web search, think longer), your words, and one button that is the
// microphone, Send or Stop. What you wrote and added stays with its chat, also when you leave it. Map: AGENTS.md "Code map".
import { el, icon, button, get } from 'kit';
import { say } from 'say';
import { arrive, leave, open, shut, swap, menu, win } from 'chat-move';
import { API, I, S, ask, isPrivate, sign, trouble } from 'chat-base';
import { send, change, writingNow, models, pick, fileCard, settings } from 'chat';
import * as talk from 'chat-talk';

const MOST = 10, touch = matchMedia('(hover: none)');
export const node = el('form', 'writer');
const cards = el('div', 'cards'), editing = el('div', 'editing'), box = el('div', 'box'), chips = el('div', 'chips'), input = el('textarea'), go = el('button', 'go'), plus = sign('Add photos, files and more', '<path d="M12 5v14M5 12h14"/>', () => add(), 'ib plus'), pictures = el('input'), files = el('input');
input.rows = 1; input.placeholder = 'Message Northstar'; input.setAttribute('aria-label', 'Your message'); input.dir = 'auto'; input.enterKeyHint = touch.matches ? 'enter' : 'send'; go.type = 'submit'; plus.setAttribute('aria-haspopup', 'menu'); plus.setAttribute('aria-expanded', 'false');
for (const [k, d] of [['mic', '<rect x="9" y="3.5" width="6" height="11" rx="3"/><path d="M5.5 11.5a6.5 6.5 0 0013 0M12 18v3"/>'], ['send', '<path d="M12 19V5M6 11l6-6 6 6"/>'], ['stop', '<rect x="7" y="7" width="10" height="10" rx="1.8"/>']]) { const i = icon(d); i.dataset.k = k; go.append(i); }
for (const f of [pictures, files]) { f.type = 'file'; f.multiple = true; f.hidden = true; f.onchange = () => { take_(f.files); f.value = ''; }; } pictures.accept = 'image/*'; pictures.setAttribute('aria-label', 'Photos'); files.setAttribute('aria-label', 'Files');
cards.hidden = editing.hidden = true; box.append(plus, chips, input, go); node.append(cards, editing, box, pictures, files);

let D = null, edits = null, hearing = '', busy = false;   // D: the draft of the chat that is open. edits: the message being changed, with the draft that waits behind it
const drafts = new Map(), blank = () => ({ text: '', add: [], web: null, think: null });
const caps = () => ({ vision: S.set.model.vision, audio: S.set.model.audio, frames: S.set.frames || 8, soundSecs: S.set.sound_secs || 120 });
const on = k => D[k] ?? (S.win ? S.win[k] : S.set[k]) ?? false, web = () => on('web') && S.set.web_ready !== false;

/* ---------------- each chat keeps its own ---------------- */
// Your computer has it, so that no words of yours lie in this browser; a page that stays open also has its pictures.
const told = new Map(), fly = new Map();   // chat -> what your computer has of it, and what is on its way there
function tell(id, text, files) { const is = JSON.stringify([text, files]); if (isPrivate(id) || (told.get(id) || '["",[]]') === is) return; told.set(id, is); const f = fetch(API + 'draft', { method: 'POST', keepalive: is.length < 60000, headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ chat: id === 'new' ? '' : id, text, files }) }).then(r => { if (!r.ok) told.delete(id); }, () => told.delete(id)).finally(() => { if (fly.get(id) === f) fly.delete(id); }); fly.set(id, f); }
// It had one: into the empty box, unless you have begun anew here.
export function given(o) { const id = S.id || 'new', f = o.files || []; if (told.has(id) || edits || !D || D.text || input.value || D.add.length) return; told.set(id, JSON.stringify([o.text || '', f])); D.text = input.value = o.text || ''; D.add = f.map(a => ({ ...a, kept: true })); deal(D.add); size(true); stand(); }
export const forget = id => { drafts.delete(id); };
// The cards of another chat come as its conversation does.
function deal(l) {
  const c = l.map(card), was = !cards.hidden && cards.isConnected && cards.offsetParent; cards.getAnimations().forEach(a => a.cancel()); cards.inert = false; cards.style.overflow = '';
  if (!c.length) { if (was) shut(cards, 'row', { keep: true }).then(() => { if (!now().length) cards.replaceChildren(); else cards.hidden = false; }); else { cards.replaceChildren(); cards.hidden = true; } return; }
  cards.replaceChildren(...c); cards.hidden = false; was ? arrive(cards, 'fade') : open(cards);
}
export function keep() {
  if (!D || edits) { if (edits) stopEdit(); } if (!D) return; D.text = input.value; const id = S.id || 'new', f = D.add.filter(a => a.id).map(({ kind, name, id, pages, parts }) => ({ kind, name, id, pages, parts }));
  drafts.set(id, D); tell(id, D.text, f);
}
export function take() {
  const id = S.id || 'new'; D = drafts.get(id) || blank(); drafts.set(id, D); input.value = D.text; deal(D.add); size(true); stand();
}
let soon = 0; const later = () => { clearTimeout(soon); soon = setTimeout(() => { if (!edits) keep(); }, 800); };
addEventListener('pagehide', () => { if (!edits) keep(); });
export const focus = quiet => { if (!quiet || !touch.matches) input.focus({ preventScroll: true }); };
export function put(o) { input.value = [o.text, input.value].filter(Boolean).join('\n'); for (const u of o.images || []) attach({ kind: 'image', url: u, name: 'Picture' }); for (const f of o.show || []) if (f.id) attach(f); size(); stand(); focus(); }

/* ---------------- its size and its button ---------------- */
let high = 0;
function size(quiet) {
  input.style.transition = 'none'; input.style.height = 'auto'; const h = Math.min(input.scrollHeight, parseFloat(getComputedStyle(input).maxHeight) || 180); if (h === high || !h) { input.style.height = high ? high + 'px' : ''; return; }
  if (!quiet && high) { input.style.height = high + 'px'; void input.offsetHeight; } input.style.transition = quiet ? 'none' : ''; input.style.height = h + 'px'; high = h;
}
const full = () => !!(input.value.trim() || (edits ? edits.add : D.add).length);
export function stand() {
  if (!D) return; const is = hearing ? 'stop' : full() ? 'send' : writingNow() && !edits ? 'stop' : S.set.voice && navigator.mediaDevices ? 'mic' : 'send';
  go.dataset.is = is; go.disabled = is === 'send' && !full() || busy || hearing === 'writes';
  const name = hearing === 'writes' ? 'Writing down what you said' : { mic: 'Speak instead of typing', send: edits ? 'Send the changed message' : 'Send', stop: hearing ? 'Stop and write it down' : 'Stop the answer' }[is]; go.setAttribute('aria-label', name); go.title = name; box.classList.toggle('hears', !!hearing);
  input.placeholder = hearing === 'listens' ? 'Listening' : hearing === 'writes' ? 'Writing it down' : 'Message Northstar';
  chip('web', web(), 'Web search', I.globe); chip('think', on('think'), 'Think longer', I.think);
}
function chip(k, is, name, d) {
  let c = chips.querySelector(`[data-k="${k}"]:not([data-goes])`); if (!is) { if (c) { c.dataset.goes = 1; leave(c, 'menu'); } return; } if (c) return;
  c = button('chip', name, () => turn(k, false), d); c.dataset.k = k; c.title = `${name} is on. Press to turn it off.`; c.setAttribute('aria-label', c.title); c.append(icon(I.x)); k === 'web' ? chips.prepend(c) : chips.append(c); arrive(c, 'menu');
}
async function turn(k, is) { D[k] = is; stand(); if (S.id && S.win) try { await ask('set', { chat: S.id, [k]: is }); if (S.win) S.win[k] = is; D[k] = null; } catch (e) { D[k] = !is; stand(); trouble(e); } }   // one that hasn't begun takes it along with its first message
input.addEventListener('input', () => { size(); stand(); later(); });
input.addEventListener('keydown', e => { if (e.key === 'Enter' && !e.shiftKey && !e.isComposing && !touch.matches) { e.preventDefault(); if (full()) submit(); } if (e.key === 'Escape' && edits) { e.preventDefault(); stopEdit(); } });
node.onsubmit = e => { e.preventDefault(); const is = go.dataset.is; if (hearing) return talk.dictate(); if (is === 'mic') return talk.dictate(t => { const a = input.selectionStart ?? input.value.length, was = input.value; input.value = was.slice(0, a) + (a && !/\s$/.test(was.slice(0, a)) ? ' ' : '') + t + was.slice(input.selectionEnd ?? a); D.spoke = true; size(); stand(); later(); focus(); }, h => { hearing = h; stand(); }); if (is === 'stop') return stopIt(); submit(); };
async function stopIt() { go.classList.add('asked'); try { await ask('stop', { chat: S.id }); } catch (e) { trouble(e); } go.classList.remove('asked'); }

/* ---------------- + ---------------- */
function add() {
  menu(plus, [
    { icon: icon('<rect x="4" y="5" width="16" height="14" rx="3"/><circle cx="9" cy="10" r="1.6"/><path d="M5 17l4.5-4 3 2.5 3-3L20 16"/>'), text: 'Photos', run: () => pictures.click() },
    { icon: icon(I.file), text: 'Files', note: 'PDF, Word, text, code', run: async () => { try { files.accept = (await reader()).accept(caps()); } catch {} files.click(); } },
    { icon: icon(I.globe), text: 'Web search', note: S.set.web_ready === false ? 'Not set up yet. Chat settings say how.' : 'The model searches when it needs to', on: web(), off: S.set.web_ready === false, run: is => turn('web', is) },
    { icon: icon(I.think), text: 'Think longer', note: 'Slower, better at hard questions', on: on('think'), run: is => turn('think', is) },
  ], { above: true });
}
const reader = () => import('chat-files');

/* ---------------- photos and files ---------------- */
const now = () => (edits ? edits.add : D.add);
function attach(a) { const l = now(); l.push(a); const c = card(a); if (cards.hidden) { cards.replaceChildren(c); cards.hidden = false; open(cards); } else { cards.append(c); arrive(c, 'menu'); } stand(); if (!edits) later(); return a; }
function off(a) { const l = now(), i = l.indexOf(a); if (i < 0) return; l.splice(i, 1); const c = a.node; if (!l.length) shut(cards, 'row', { keep: true }).then(() => { if (!now().length) { cards.replaceChildren(); cards.hidden = true; } else cards.hidden = false; }); else if (c) leave(c, 'menu'); stand(); if (!edits) later(); }
function card(a) {
  const x = sign(`Take ${a.name || 'it'} out`, I.x, () => off(a), 'mini off'); let c;
  if (a.kind === 'image') { c = el('div', 'pic-card'); if (a.url) { const i = el('img'); i.src = a.url; i.alt = a.name || 'A picture'; c.append(i); } c.append(x); } else c = fileCard({ ...a, open: null }, x);
  c.classList.toggle('reads', !!a.reads); if (a.reads) c.querySelector('small') && (c.querySelector('small').textContent = 'Reading it'); a.node = c; return c;
}
function redraw(a) { const was = a.node, c = card(a); if (was && was.isConnected) swap(was.parentNode, () => was.replaceWith(c)); }
async function take_(list) {
  const l = [...list]; if (now().length + l.length > MOST) say(`Ten at a time. The rest was left out.`, { kind: 'info' });
  for (const f of l.slice(0, Math.max(0, MOST - now().length))) one(f);
}
export function picture(b) { take_([new File([b], 'picture.' + ((b.type.split('/')[1] || 'png').split('+')[0]), { type: b.type || 'image/png' })]); if (!input.value) { input.value = 'Describe this picture, then suggest three ways to make it better.'; size(); } stand(); focus(); }
async function one(f) {
  let R; try { R = await reader(); } catch (e) { return trouble(e, 'The file could not be read.'); } const kind = R.kindOf(f), where = D, ed = edits;
  if ((kind === 'image' || kind === 'video') && S.set.model.vision === false) { if (!await canSee()) return; }
  const a = attach({ kind: kind || 'text', name: f.name, reads: true }), gone = () => !(ed ? ed.add : where.add).includes(a);
  a.done = (async () => {
    try {
      const o = await R.read(f, caps()); if (gone()) return;
      if (o.kind === 'image') { Object.assign(a, o, { reads: false }); redraw(a); return; }
      const { left, note, ...body } = o, r = await get(API + 'file', { body: isPrivate() ? { ...body, chat: S.id } : body, ms: 180000 }); Object.assign(a, { kind: o.kind, name: o.name, pages: o.pages && o.pages.length, times: o.times, id: r.id, reads: false }); redraw(a); if (o.note) say(o.note, { kind: 'info' });
      if (r.fits === false && !gone()) await tooLong(a, r);
    } catch (e) { if (!gone()) { off(a); say(e.status || e.plain ? e.message : `${f.name} could not be read.`, { kind: 'error', details: e.stack || e.message }); } }
  })().finally(() => { a.done = null; if (!edits) later(); });
}
node.addEventListener('paste', e => { const f = [...((e.clipboardData && e.clipboardData.files) || [])]; if (f.length) { e.preventDefault(); take_(f); } });
export function begin() {
  const page = document.querySelector('#chat'), drop = el('div', 'drop'); drop.append(icon(I.file), el('p', null, 'Drop it here to add it to your message')); drop.hidden = true; page.append(drop); let over = 0;
  const has = e => e.dataTransfer && [...e.dataTransfer.types].includes('Files'), end = () => { over = 0; leave(drop, 'fade', { keep: true }).then(() => { if (!over) drop.hidden = true; }); };
  page.addEventListener('dragenter', e => { if (!has(e)) return; e.preventDefault(); if (!over++) { drop.hidden = false; arrive(drop, 'fade'); } }); page.addEventListener('dragover', e => { if (has(e)) e.preventDefault(); });
  page.addEventListener('dragleave', e => { if (has(e) && !--over) end(); }); page.addEventListener('drop', e => { if (!has(e)) return; e.preventDefault(); end(); take_(e.dataTransfer.files); });
}
// A picture, and the model has no eyes. What you wrote stays.
let eyes = null;
async function canSee() {
  if (!eyes) { eyes = win('chat-eyes', 'This model can\'t see pictures', 'small-sheet'); } let l = []; try { l = (await models()).models.filter(m => m.sees && m.ready); } catch {}
  return new Promise(done => {
    let is = false; const row = el('div', 'sheet-row'), no = button('btn', 'Cancel', () => eyes.close()), first = l[0];
    const yes = button('btn main', first ? `Use ${first.name}` : 'Find a model that can', async () => { if (!first) { eyes.close(); document.querySelector('#sections [data-go="manage"]').click(); return; } is = true; eyes.close(); });
    eyes.body.replaceChildren(el('p', null, first ? `${first.name} is on this computer and can. The change takes a moment, and what you wrote stays.` : 'What you wrote stays. There is no model on this computer yet that can see pictures.'));
    if (l.length > 1) { const s = el('div', 'others'); s.append(...l.slice(1, 4).map(m => button('row', m.name, async () => { is = m; eyes.close(); }))); eyes.body.append(s); } row.append(no, yes); eyes.body.append(row); if (first) eyes.body.append(button('quiet', 'Find another model that can', () => { eyes.close(); document.querySelector('#sections [data-go="manage"]').click(); }));
    eyes.d.addEventListener('close', async () => { if (is) { await pick(is === true ? first : is); S.set.model.vision = true; } done(!!is); }, { once: true }); eyes.open(plus); yes.focus();
  });
}
// More text than the model keeps in mind.
let long = null;
function tooLong(a, r) {
  if (!long) long = win('chat-long', '', 'small-sheet');
  return new Promise(done => {
    let is = false; long.title.textContent = 'This file is longer than the model can keep in mind'; const row = el('div', 'sheet-row stack');
    row.append(button('btn main', 'Use the parts that fit my question', () => { is = true; a.parts = true; long.close(); }));
    if (r.longer) row.append(button('btn', 'Use a longer context', async () => { is = true; long.close(); try { await ask('longer', { ctx: r.longer.ctx }, 60000); say('The model is loaded anew with a longer context. Your message goes out when it is ready.', { kind: 'info' }); settings(); } catch (e) { a.parts = true; trouble(e, 'The context was not changed. The parts that fit are used instead.'); } }));
    row.append(button('btn quiet-btn', 'Leave the file out', () => long.close()));
    long.body.replaceChildren(el('p', null, `${a.name}${a.pages > 1 ? ` has ${a.pages} pages` : ''}. For each question Northstar can pick the parts that fit it, and the answer names the pages.${r.longer ? ' A longer context takes in more at once, and uses more graphics memory.' : ''}`), row);
    long.d.addEventListener('close', () => { if (!is) off(a); done(); }, { once: true }); long.open(plus); row.firstChild.focus();
  });
}

/* ---------------- a message once more, changed ---------------- */
export function edit(m) {
  if (edits) stopEdit(); D.text = input.value; edits = { m, add: [...(m.images || []).map(u => ({ kind: 'image', url: u, old: u, name: 'Picture' })), ...(m.files || []).map((f, i) => ({ ...f, old: i }))] };
  input.value = m.text || ''; deal(edits.add); editing.replaceChildren(icon(I.pen), el('span', null, 'You change an earlier message. The old one stays as another version.'), sign('Leave it as it was', I.x, () => stopEdit(), 'mini')); editing.hidden = false; open(editing); size(); stand(); input.focus(); input.setSelectionRange(input.value.length, input.value.length);
}
function stopEdit() { if (!edits) return; edits = null; shut(editing, 'row', { keep: true }).then(() => { if (edits) editing.hidden = false; }); input.value = D.text; deal(D.add); size(); stand(); }

/* ---------------- away with it ---------------- */
async function submit() {
  if (busy || !full()) return; const l = now(), reads = l.filter(a => a.done);
  if (reads.length) { busy = true; stand(); say(`It goes out as soon as ${reads.length > 1 ? 'your files are' : reads[0].name + ' is'} read.`, { kind: 'info' }); await Promise.all(reads.map(a => a.done)); busy = false; stand(); if (!full()) return; }
  const text = input.value.trim(), o = { text, images: now().filter(a => a.kind === 'image' && a.old == null).map(a => a.url), files: now().filter(a => a.id && a.old == null).map(a => a.id), web: web(), think: on('think'), parts: now().some(a => a.parts) };
  if (edits) {
    const e = edits; o.kept = e.add.filter(a => a.old != null).map(a => a.old); busy = true; stand();
    try { await change(e.m, o); edits = null; stopEditDone(); } catch (x) { trouble(x, 'The changed message was not sent. It is still in the box.'); } busy = false; stand(); return;
  }
  o.spoke = D.spoke; D.spoke = false; o.show = D.add.filter(a => a.kind !== 'image').map(({ kind, name, pages, id, parts }) => ({ kind, name, pages, id, parts })); const was = S.id || 'new'; if (navigator.vibrate && touch.matches) try { navigator.vibrate(5); } catch {}
  input.value = ''; D.text = ''; D.add = []; const c = [...cards.children]; if (c.length) shut(cards, 'row', { keep: true }).then(() => { for (const x of c) x.remove(); cards.hidden = !cards.children.length; }); size(); drafts.delete(was); told.delete(was);
  const late = fly.get(was), sent = send(o); drafts.set(S.id, D); stand(); await sent;
  if (late) { await late; const d = drafts.get(was); if (!d || !d.text) { told.set(was, 'sent'); tell(was, '', []); } }   // what was half typed may have come after the whole
}
function stopEditDone() { shut(editing, 'row', { keep: true }); input.value = D.text; deal(D.add); size(); stand(); }
