// Chat: the message box. One layout everywhere: + on the left (photos, files, web search, think longer), your words, and one button that is the
// microphone, Send or Stop. What you wrote and added stays with its chat, also when you leave it. Map: AGENTS.md "Code map".
import { el, icon, button, get } from 'kit';
import { say } from 'say';
import { arrive, leave, open, shut, swap, trade, menu, win } from 'chat-move';
import { API, I, S, ask, isPrivate, made, sign, trouble } from 'chat-base';
import { send, change, toStop, writingNow, models, pick, fileCard, settings } from 'chat';
import * as talk from 'chat-talk';

const MOST = 10, touch = matchMedia('(hover: none)');
export const node = el('form', 'writer');
const cards = el('div', 'cards'), editing = el('div', 'editing'), box = el('div', 'box'), chips = el('div', 'chips'), input = el('textarea'), go = el('button', 'go'), plus = sign('Attachments and options', '<path d="M12 5v14M5 12h14"/>', () => add(), 'ib plus'), pictures = el('input'), files = el('input');
input.rows = 1; input.placeholder = 'Message Northstar'; input.setAttribute('aria-label', 'Message'); input.dir = 'auto'; input.enterKeyHint = touch.matches ? 'enter' : 'send'; go.type = 'submit'; plus.setAttribute('aria-haspopup', 'menu'); plus.setAttribute('aria-expanded', 'false');
for (const [k, d] of [['mic', '<rect x="9" y="3.5" width="6" height="11" rx="3"/><path d="M5.5 11.5a6.5 6.5 0 0013 0M12 18v3"/>'], ['send', '<path d="M12 19V5M6 11l6-6 6 6"/>'], ['stop', '<rect x="7" y="7" width="10" height="10" rx="1.8"/>']]) { const i = icon(d); i.dataset.k = k; go.append(i); }
for (const f of [pictures, files]) { f.type = 'file'; f.multiple = true; f.hidden = true; f.onchange = () => { take_(f.files); f.value = ''; }; } pictures.accept = 'image/*'; pictures.setAttribute('aria-label', 'Photos'); files.setAttribute('aria-label', 'Files');
cards.hidden = editing.hidden = true; box.append(plus, chips, input, go); node.append(cards, editing, box, pictures, files);

let D = null, hearing = '';   // D: the draft of the chat that is open. In it, edit: the message being changed there, with what waits behind it. busy: it goes out as soon as its files are read
const drafts = new Map(), blank = () => ({ text: '', add: [], web: null, think: null, edit: null, busy: false });
const caps = () => ({ vision: S.set.model.vision, audio: S.set.model.audio, frames: S.set.frames || 8, soundSecs: S.set.sound_secs || 120 });
const on = k => D[k] ?? (S.win ? S.win[k] : S.set[k]) ?? false, web = () => on('web') && S.set.web_ready !== false;

/* ---------------- each chat keeps its own ---------------- */
// Your computer has it, so that no words of yours lie in this browser; a page that stays open also has its pictures.
const told = new Map(), fly = new Map();   // chat -> what your computer has of it, and what is on its way there
function tell(id, text, files) { const is = JSON.stringify([text, files]); if (isPrivate(id) || (told.get(id) || '["",[]]') === is) return; told.set(id, is); if (id === 'new') S.set.draft = null; const f = fetch(API + 'draft', { method: 'POST', keepalive: is.length < 60000, headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ chat: id === 'new' ? '' : id, text, files }) }).then(r => { if (!r.ok) told.delete(id); }, () => told.delete(id)).finally(() => { if (fly.get(id) === f) fly.delete(id); }); fly.set(id, f); }
// It had one: into the empty box, unless you have begun anew here.
export function given(o) { const id = S.id || 'new', f = o.files || []; if (told.has(id) || !D || D.edit || D.text || input.value || D.add.length) return; told.set(id, JSON.stringify([o.text || '', f])); D.text = input.value = o.text || ''; D.add = f.map(a => ({ ...a, kept: true })); deal(D.add); size(true); stand(); }
export const forget = id => { drafts.delete(id); };
// The cards of another chat come as its conversation does.
function deal(l) {
  const c = l.map(card), was = !cards.hidden && cards.isConnected && cards.offsetParent; cards.getAnimations().forEach(a => a.cancel()); cards.inert = false; cards.style.overflow = '';
  if (!c.length) { if (was) shut(cards, 'row', { keep: true }).then(rest); else { cards.replaceChildren(); cards.hidden = true; } return; }
  cards.replaceChildren(...c); cards.hidden = false; was ? arrive(cards, 'fade') : open(cards);
}
export function keep() {
  if (!D) return; (D.edit || D).text = input.value; const id = S.id || 'new', f = D.add.filter(a => a.id).map(({ kind, name, id, pages, parts }) => ({ kind, name, id, pages, parts }));
  drafts.set(id, D); tell(id, D.text, f);
}
export function take() {
  const id = S.id || 'new'; D = drafts.get(id) || blank(); drafts.set(id, D); input.value = (D.edit || D).text; deal(now()); drawEdit(); size(true); stand();
}
let soon = 0; const later = () => { clearTimeout(soon); soon = setTimeout(keep, 800); };
addEventListener('pagehide', keep);
export const focus = quiet => { if (!quiet || !touch.matches) input.focus({ preventScroll: true }); };
export function put(o) { input.value = [o.text, input.value].filter(Boolean).join('\n'); for (const u of o.images || []) attach({ kind: 'image', url: u, name: 'Picture' }); for (const f of o.show || []) if (f.id) attach(f); size(); stand(); focus(); }

/* ---------------- its size and its button ---------------- */
let high = 0;
function size(quiet) {
  input.style.transition = 'none'; input.style.height = 'auto'; const h = Math.min(input.scrollHeight, parseFloat(getComputedStyle(input).maxHeight) || 180); if (h === high || !h) { input.style.height = high ? high + 'px' : ''; return; }
  if (!quiet && high) { input.style.height = high + 'px'; void input.offsetHeight; } input.style.transition = quiet ? 'none' : ''; input.style.height = h + 'px'; high = h;
}
const full = () => !!(input.value.trim() || now().length);
export function stand() {
  if (!D) return; const is = hearing ? 'stop' : full() ? 'send' : writingNow() && !D.edit ? 'stop' : S.set.voice && navigator.mediaDevices ? 'mic' : 'send';
  go.dataset.is = is; go.disabled = is === 'send' && !full() || D.busy || hearing === 'writes'; input.readOnly = D.busy;
  const name = hearing === 'writes' ? 'Transcribing speech' : { mic: 'Voice input', send: D.edit ? 'Send edited message' : 'Send', stop: hearing ? 'Stop recording' : 'Stop generating' }[is]; go.setAttribute('aria-label', name); go.title = name; box.classList.toggle('hears', !!hearing);
  input.placeholder = hearing === 'listens' ? 'Listening' : hearing === 'writes' ? 'Transcribing' : 'Message Northstar';
  chip('web', web(), 'Web search', I.globe); chip('think', on('think'), 'Extended reasoning', I.think);
}
function chip(k, is, name, d) {
  let c = chips.querySelector(`[data-k="${k}"]:not([data-goes])`); if (!is) { if (c) { c.dataset.goes = 1; leave(c, 'menu'); } return; } if (c) return;
  c = button('chip', name, () => turn(k, false), d); c.dataset.k = k; c.title = `Turn off ${name}`; c.setAttribute('aria-label', c.title); c.append(icon(I.x)); k === 'web' ? chips.prepend(c) : chips.append(c); arrive(c, 'menu');
}
// Connected or Offline first, switched somewhere: what was chosen here for the web is from before.
export function otherNet() { for (const d of drafts.values()) d.web = null; }
async function turn(k, is) { D[k] = is; stand(); if (S.id && S.win) try { await ask('set', { chat: S.id, [k]: is }); if (S.win) S.win[k] = is; D[k] = null; } catch (e) { D[k] = !is; stand(); trouble(e); } }   // one that hasn't begun takes it along with its first message
input.addEventListener('input', () => { size(); stand(); later(); });
input.addEventListener('keydown', e => { if (e.key === 'Enter' && !e.shiftKey && !e.isComposing && !touch.matches) { e.preventDefault(); if (full()) submit(); } if (e.key === 'Escape' && D.edit) { e.preventDefault(); stopEdit(); } });
node.onsubmit = e => { e.preventDefault(); const is = go.dataset.is; if (hearing) return talk.dictate(); if (is === 'mic') return talk.dictate(t => { const a = input.selectionStart ?? input.value.length, was = input.value; input.value = was.slice(0, a) + (a && !/\s$/.test(was.slice(0, a)) ? ' ' : '') + t + was.slice(input.selectionEnd ?? a); D.spoke = true; size(); stand(); later(); focus(); }, h => { hearing = h; stand(); }); if (is === 'stop') return stopIt(); submit(); };
async function stopIt() { go.classList.add('asked'); try { await ask('stop', { chat: S.id, n: toStop() }); } catch (e) { trouble(e); } go.classList.remove('asked'); }

/* ---------------- + ---------------- */
function add() {
  menu(plus, [
    { icon: icon('<rect x="4" y="5" width="16" height="14" rx="3"/><circle cx="9" cy="10" r="1.6"/><path d="M5 17l4.5-4 3 2.5 3-3L20 16"/>'), text: 'Photos', run: () => pictures.click() },
    { icon: icon(I.file), text: 'Files', note: 'PDF, Word, text, code', run: async () => { try { files.accept = (await reader()).accept(caps()); } catch {} files.click(); } },
    { icon: icon(I.globe), text: 'Web search', note: S.set.web_ready === false ? 'Not installed. See Chat settings.' : 'The model searches when a question requires it', on: web(), off: S.set.web_ready === false, run: is => turn('web', is) },
    { icon: icon(I.think), text: 'Extended reasoning', note: 'Slower; improves results on complex questions', on: on('think'), run: is => turn('think', is) },
  ], { above: true });
}
const reader = () => import('chat-files');

/* ---------------- photos and files ---------------- */
const now = (d = D) => (d.edit || d).add;
// They have left. One that was added meanwhile stays.
function rest() { const l = now(); for (const c of [...cards.children]) if (!l.some(a => a.node === c)) c.remove(); cards.hidden = !l.length; }
function attach(a, l = now()) { l.push(a); const c = card(a); if (l !== now()) return a; if (cards.hidden) { cards.replaceChildren(c); cards.hidden = false; open(cards); } else { cards.append(c); arrive(c, 'menu'); } stand(); later(); return a; }
function off(a, l = now()) { const i = l.indexOf(a); if (i < 0) return; l.splice(i, 1); const c = a.node; if (l !== now()) return; if (!l.length) shut(cards, 'row', { keep: true }).then(rest); else if (c) leave(c, 'menu'); stand(); later(); }
function card(a) {
  const x = sign(`Remove ${a.name || 'file'}`, I.x, () => off(a), 'mini off'); let c;
  if (a.kind === 'image') { c = el('div', 'pic-card'); if (a.url) { const i = el('img'); i.src = a.url; i.alt = a.name || 'A picture'; c.append(i); } c.append(x); } else c = fileCard({ ...a, open: null }, x);
  c.classList.toggle('reads', !!a.reads); if (a.reads) c.querySelector('small') && (c.querySelector('small').textContent = 'Reading file'); a.node = c; return c;
}
function redraw(a) { const was = a.node, c = card(a); if (was && was.isConnected) swap(was.parentNode, () => was.replaceWith(c)); }
async function take_(list) {
  const l = [...list]; if (now().length + l.length > MOST) say(`A message holds up to 10 files. The others were not added.`, { kind: 'info' });
  for (const f of l.slice(0, Math.max(0, MOST - now().length))) one(f);
}
export function picture(b) { take_([new File([b], 'picture.' + ((b.type.split('/')[1] || 'png').split('+')[0]), { type: b.type || 'image/png' })]); if (!input.value) { input.value = 'Describe this picture, then suggest three ways to make it better.'; size(); } stand(); focus(); }
// It belongs to the chat that is open now, whatever is open when it has been read. A file of a private chat that has ended meanwhile goes nowhere.
async function one(f) {
  const chat = S.id, l = now(), ended = () => S.ended.has(chat); let R; try { R = await reader(); } catch (e) { return trouble(e, 'The file could not be read.'); } const kind = R.kindOf(f);
  if ((kind === 'image' || kind === 'video') && S.set.model.vision === false) { if (!await canSee()) return; }
  if (ended()) return; const a = attach({ kind: kind || 'text', name: f.name, reads: true }, l), gone = () => !l.includes(a) || ended();
  a.done = (async () => {
    try {
      const o = await R.read(f, caps()); if (gone()) return;
      if (o.kind === 'image') { Object.assign(a, o, { reads: false }); redraw(a); return; }
      const { left, note, ...body } = o, r = await get(API + 'file', { body: isPrivate(chat) ? { ...body, chat } : body, ms: 180000 }); Object.assign(a, { kind: o.kind, name: o.name, pages: o.pages && o.pages.length, times: o.times, id: r.id, reads: false }); redraw(a); if (o.note) say(o.note, { kind: 'info' });
      if (r.fits === false && !gone()) { if (l === now()) await tooLong(a, r, l); else a.parts = true; }   // not over another chat: then the parts that fit
    } catch (e) { if (!gone()) { off(a, l); say(e.status || e.plain ? e.message : `${f.name} could not be read.`, { kind: 'error', details: e.stack || e.message }); } }
  })().finally(() => { a.done = null; if (l === now()) later(); });
}
// Cells of a table come as words and as a picture of them: the words count. A picture that was copied has no words, and a file has its own name.
node.addEventListener('paste', e => { const c = e.clipboardData, f = [...((c && c.files) || [])]; if (!f.length || c.getData('text/plain').trim() && f.every(x => /^image\/\w+$/.test(x.type) && /^image\.\w+$/.test(x.name))) return; e.preventDefault(); take_(f); });
export function begin() {
  const page = document.querySelector('#chat-page'), drop = el('div', 'drop'); drop.append(icon(I.file), el('p', null, 'Drop files to attach them')); drop.hidden = true; page.append(drop); let over = 0;
  const has = e => e.dataTransfer && [...e.dataTransfer.types].includes('Files'), end = () => { over = 0; leave(drop, 'fade', { keep: true }).then(() => { if (!over) drop.hidden = true; }); };
  // Anywhere on the page, the bar too: a file that is let go beside the chat would open in this tab, and Northstar would be gone.
  const at = document, takes = () => !page.inert && !document.querySelector('dialog[open]');
  at.addEventListener('dragenter', e => { if (!has(e)) return; e.preventDefault(); if (!over++ && takes()) { drop.hidden = false; arrive(drop, 'fade'); } }); at.addEventListener('dragover', e => { if (!has(e)) return; e.preventDefault(); if (!takes()) e.dataTransfer.dropEffect = 'none'; });
  at.addEventListener('dragleave', e => { if (has(e) && --over <= 0) end(); }); at.addEventListener('drop', e => { if (!has(e)) return; e.preventDefault(); end(); if (takes()) take_(e.dataTransfer.files); });
}
// A picture, and the model has no eyes. What you wrote stays.
// Asked once, however many pictures come at the same time.
let eyes = null, asks = null;
const canSee = () => asks = asks || askEyes().finally(() => { asks = null; });
async function askEyes() {
  if (!eyes) { eyes = win('chat-eyes', 'This model does not support images', 'small-sheet'); } let l = []; try { l = (await models()).models.filter(m => m.sees && m.ready); } catch {}
  return new Promise(done => {
    let is = false; const row = el('div', 'sheet-row'), no = button('btn', 'Cancel', () => eyes.close()), first = l[0];
    const yes = button('btn main', first ? `Switch to ${first.name}` : 'Find a vision model', async () => { if (!first) { eyes.close(); document.querySelector('#sections [data-go="manage"]').click(); return; } is = true; eyes.close(); });
    eyes.body.replaceChildren(el('p', null, first ? `${first.name} is installed and supports images. Your message is kept while the model loads.` : 'No installed model supports images. Your message is kept.'));
    if (l.length > 1) { const s = el('div', 'others'); s.append(...l.slice(1, 4).map(m => button('row', m.name, async () => { is = m; eyes.close(); }))); eyes.body.append(s); } row.append(no, yes); eyes.body.append(row); if (first) eyes.body.append(button('quiet', 'Find another vision model', () => { eyes.close(); document.querySelector('#sections [data-go="manage"]').click(); }));
    eyes.d.addEventListener('close', async () => { if (is) { is = await pick(is === true ? first : is); if (is) S.set.model.vision = true; } done(!!is); }, { once: true }); eyes.open(); yes.focus();
  });
}
// More text than the model keeps in mind. One question for all that wait for an answer.
let long = null, longs = [];
function tooLong(a, r, l) {
  if (!long) { long = win('chat-long', '', 'small-sheet'); long.d.addEventListener('close', () => { const q = longs; longs = []; for (const x of q) { if (!long.is) off(x.a, x.l); else if (long.is === 'parts') x.a.parts = true; x.done(); } }); }
  return new Promise(done => {
    longs.push({ a, r, l, done }); const many = longs.length > 1, more = longs.map(x => x.r.longer).filter(Boolean).sort((a, b) => b.ctx - a.ctx)[0];
    const names = longs.map(x => x.a.name), all = names.length < 2 ? names[0] : names.slice(0, -1).join(', ') + ' and ' + names.at(-1); long.title.textContent = `${many ? 'These files exceed' : 'This file exceeds'} the model\'s context length`; const row = el('div', 'sheet-row stack');
    row.append(button('btn main', 'Use relevant sections', () => { long.is = 'parts'; long.close(); }));
    if (more) row.append(button('btn', 'Increase context length', async () => { const l = longs.map(x => x.a); long.is = 'longer'; long.close(); try { await ask('longer', { ctx: more.ctx }, 60000); say('The model is reloading with a longer context. Your message is sent when it is ready.', { kind: 'info' }); settings(); } catch (e) { for (const a of l) a.parts = true; trouble(e, 'The context length was not changed. Relevant sections are used instead.'); } }));
    row.append(button('btn quiet-btn', many ? 'Remove the files' : 'Remove the file', () => long.close()));
    const put = () => long.body.replaceChildren(el('p', null, `${all}${!many && a.pages > 1 ? ` has ${a.pages} pages` : ''}. Northstar can select the relevant sections for each question and cite their pages.${more ? ' A longer context holds more at once and uses more VRAM.' : ''}`), row);
    if (long.d.open) trade(long.body, put); else { long.is = ''; put(); long.open(); } row.firstChild.focus();
  });
}

/* ---------------- a message once more, changed ---------------- */
export function edit(m) {
  if (D.busy) return; if (D.edit) stopEdit(); D.text = input.value; D.edit = { m, text: m.text || '', add: [...(m.images || []).map(u => ({ kind: 'image', url: u, old: u, name: 'Picture' })), ...(m.files || []).map((f, i) => ({ ...f, old: i }))] };
  input.value = D.edit.text; deal(now()); drawEdit(); size(); stand(); input.focus(); input.setSelectionRange(input.value.length, input.value.length);
}
function drawEdit() {
  const is = !!D.edit; if (is && (editing.hidden || editing.inert)) { editing.replaceChildren(icon(I.pen), el('span', null, 'Editing an earlier message. The original is kept as a version.'), sign('Cancel edit', I.x, () => stopEdit(), 'mini')); editing.inert = false; editing.hidden = false; open(editing); }
  if (!is && !editing.hidden) shut(editing, 'row', { keep: true }).then(() => { if (D.edit) editing.hidden = false; });
}
function stopEdit() { if (!D.edit || D.busy) return; D.edit = null; input.value = D.text; drawEdit(); deal(D.add); size(); stand(); }

/* ---------------- away with it ---------------- */
// What is there at the press goes out, into the chat where it was pressed, also when another one is open by the time its files are read.
async function submit() {
  if (!D || D.busy || !full()) return; const d = D, e = d.edit, l = now(), took = [...l], chat = S.id, text = input.value.trim(), how = { web: web(), net: S.set.net, think: on('think') }, after = S.loaded && S.all.at(-1) || undefined, reads = took.filter(a => a.done), here = () => D === d;
  if (reads.length) { d.busy = true; keep(); stand(); say(`Your message is sent once ${reads.length > 1 ? 'the files are' : reads[0].name + ' is'} read.`, { kind: 'info' }); await Promise.all(reads.map(a => a.done)); d.busy = false; stand(); }
  const mine = took.filter(a => l.includes(a)), fresh = mine.filter(a => a.old == null); if (S.ended.has(chat) || !text && !mine.length) return;
  const o = { text, images: fresh.filter(a => a.kind === 'image').map(a => a.url), files: fresh.filter(a => a.id).map(a => a.id), ...how, parts: mine.some(a => a.parts), after };
  if (e) {
    o.kept = mine.filter(a => a.old != null).map(a => a.old); d.busy = true; stand();
    try { await change(chat, e.m, o); d.busy = false; if (here()) stopEdit(); else d.edit = null; } catch (x) { d.busy = false; trouble(x, 'The edited message was not sent. Its text is still in the message box.'); } stand(); return;
  }
  o.spoke = d.spoke; d.spoke = false; o.show = mine.filter(a => a.kind !== 'image').map(({ kind, name, pages, id, parts }) => ({ kind, name, pages, id, parts })); const was = chat || 'new', id = chat || made('c_', 14), is = here(); if (navigator.vibrate && touch.matches) try { navigator.vibrate(5); } catch {}
  d.text = ''; for (const a of mine) l.splice(l.indexOf(a), 1); drafts.delete(was); drafts.set(id, d); told.delete(was); if (was === 'new') S.set.draft = null;
  if (is) { input.value = ''; if (cards.children.length) { if (d.add.length) rest(); else shut(cards, 'row', { keep: true }).then(rest); } size(); }
  const late = fly.get(was), sent = send(o, id, is); stand(); await sent;
  if (late) { await late; const d = drafts.get(was); if (!d || !d.text) { told.set(was, 'sent'); tell(was, '', []); } }   // what was half typed may have come after the whole
}
