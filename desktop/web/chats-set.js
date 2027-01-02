// Chat: its settings on one open page, with a large heading for each part. What can harm is red and says
// why. Memory notes are the same as Code's (/gw/memory), the web search is config\search.json (/gw/search). Map: AGENTS.md "Code map".
import { el, button, get, arrows } from 'kit';
import { say } from 'say';
import { arrive, open as room, shut, rows, win } from 'chat-move';
import { I, S, ask, copyText, sign, trouble } from 'chat-base';
import { settings } from 'chat';

// One that could not be kept shows what holds again, not what was pressed.
const save = async o => { const was = { ...S.set }; Object.assign(S.set, o); let bad = false; try { await ask('settings', o); } catch (e) { S.set = was; bad = true; trouble(e, 'The setting was not saved.'); } await settings(); if (bad) anew(); };
function anew() { if (!page || !page.d.open) return; const at = page.body.scrollTop, k = document.activeElement && document.activeElement.getAttribute('aria-label'); draw(); page.body.scrollTop = at; if (k) [...page.body.querySelectorAll('[aria-label]')].find(e => e.getAttribute('aria-label') === k)?.focus({ preventScroll: true }); notes(); }

/* ---------------- the pieces ---------------- */
function part(name, about, ...l) { const s = el('section', 'part'), h = el('h3', null, name); s.append(h); if (about) s.append(el('p', 'note', about)); s.append(...l.filter(Boolean)); return s; }
// One of a few, each with a line that says what it does.
function pickOne(name, all, now, run) {
  const f = el('div', 'picks'); f.setAttribute('role', 'radiogroup'); f.setAttribute('aria-label', name);
  const l = all.map(([k, t, note, danger]) => { const b = button('pick-row' + (danger ? ' danger' : ''), '', () => { for (const x of l) { x.setAttribute('aria-checked', x === b); x.tabIndex = x === b ? 0 : -1; } run(k); }), w = el('span'); w.append(el('b', null, t)); if (danger) w.append(warn(danger)); if (note) w.append(el('small', null, note)); b.append(el('i', 'round'), w); b.dataset.k = k; b.setAttribute('role', 'radio'); b.setAttribute('aria-checked', k === now); b.tabIndex = k === now ? 0 : -1; return b; });
  if (!l.some(b => b.tabIndex === 0)) l[0].tabIndex = 0; f.append(...l); arrows(f, () => l, true); return f;
}
const warn = why => { const w = el('span', 'warn'); w.append(el('strong', null, 'Potentially Dangerous'), ' ' + why); return w; };
function turn(name, note, is, run, danger) {
  const b = button('switch-row' + (danger ? ' danger' : ''), '', () => { is = !is; b.setAttribute('aria-checked', is); run(is); }), t = el('span', 'switch-t'); b.setAttribute('role', 'switch'); b.setAttribute('aria-checked', is); t.append(el('b', null, name)); if (danger) t.append(warn(danger)); if (note) t.append(el('small', null, note)); b.append(t, el('i', 'switch')); return b;
}
function number(name, note, now, lo, hi, run) {
  const l = el('label', 'num'), t = el('span', 'switch-t'), i = el('input'); t.append(el('b', null, name)); if (note) t.append(el('small', null, note)); i.type = 'number'; i.min = lo; i.max = hi; i.value = now; i.inputMode = 'numeric';
  i.onchange = () => { const v = Math.round(+i.value); if (!i.value || !Number.isFinite(v) || v < lo || v > hi) { i.value = now; say(`Enter a number from ${lo} to ${hi}.`, { kind: 'info' }); return; } now = v; run(v); }; l.append(t, i); return l;
}

/* ---------------- the page ---------------- */
let page = null, web = null;
export async function open() {
  if (!page) page = win('chat-settings', 'Chat settings', 'settings'); draw(); page.open();
  try { web = await get('/gw/search'); } catch { web = null; } const at = page.body.querySelector('[data-part="web"]'); if (at && web) { const n = webPart(); at.replaceWith(n); arrive(n, 'fade'); } notes();
}
function draw() {
  const s = S.set, box = el('textarea', 'text');
  box.value = s.persona || ''; box.rows = 4; box.maxLength = 8000; box.placeholder = 'Example: Answer concisely. I have a background in electronics.'; box.setAttribute('aria-label', 'Custom instructions'); box.onchange = () => save({ persona: box.value.trim() });
  page.body.replaceChildren(...[
    part('On launch', '', pickOne('On launch', [['new', 'New chat'], ['last', 'Last chat']], s.open || 'new', v => save({ open: v }))),
    part('Memory', 'Short notes about you that are included with every new answer. They are stored on this PC and shared with Code.',
      pickOne('Memory', [['off', 'Off', 'No notes are saved or used.'], ['show', 'Save automatically', 'Each saved note appears under the answer with Undo. In chats with web pages or files, notes require confirmation.'], ['ask', 'Ask before saving', 'Notes are saved only after you confirm them.'], ['told', 'On request', 'Notes are saved only when you ask for it.']], s.memory || 'show', async v => { await save({ memory: v }); notes(); }), noteBox()),
    Object.assign(webPart(), {}),
    part('Responses', '', wrap('Custom instructions', box), heat(s.creativity ?? .7, v => save({ creativity: v }), 'Temperature').row, turn('Extended reasoning', 'Default for new chats. Slower; improves results on complex questions.', !!s.think, v => save({ think: v })), number('Maximum response length', 'In tokens. 0 sets no limit.', s.longest || 0, 0, 100000, v => save({ longest: v }))),
    thisChat(),
    part('Voice and media', s.voice && !navigator.mediaDevices ? 'Voice input requires an https address. Open Northstar at its https address on this device to use the microphone.' : '', s.voice && turn('Read answers aloud after voice input', '', !!s.aloud, v => save({ aloud: v })), number('Frames per video', 'More frames add detail and processing time.', s.frames || 8, 2, 16, v => save({ frames: v })), number('Audio length', 'Seconds of audio sent to models with audio input.', s.sound_secs || 120, 10, 600, v => save({ sound_secs: v })))].filter(Boolean));
}
// What is different in the chat that is open.
function thisChat() {
  const w = S.win; if (!w || !S.id) return null; const one = async o => { try { await ask('set', { chat: S.id, ...o }); } catch (e) { trouble(e, 'The setting was not saved.'); anew(); } }, t = el('textarea', 'text'), c = heat(w.creativity ?? S.set.creativity ?? .7, v => { back.hidden ? (back.hidden = false, room(back)) : 0; one({ creativity: v }); }, 'Temperature in this chat'), back = button('small', 'Use default', () => { one({ creativity: null }); c.put(S.set.creativity ?? .7); shut(back, 'row', { keep: true }); });
  t.value = w.persona || ''; t.rows = 2; t.maxLength = 8000; t.placeholder = 'Uses the instructions above when empty'; t.onchange = () => one({ persona: t.value.trim() || null }); back.hidden = w.creativity == null;
  return part('This chat', 'Overrides the settings above for the open chat.', wrap('Instructions', t), c.row, back);
}
// A slider with its value.
function heat(now, run, name) {
  const i = el('input'), says = el('output'), row = el('label', 'num wide'), t = el('span', 'switch-t'); t.append(el('b', null, 'Temperature'), el('small', null, 'Higher values produce more varied and less accurate answers.'));
  i.type = 'range'; i.min = 0; i.max = 1.5; i.step = .05; i.setAttribute('aria-label', name); const tell = () => { says.textContent = (+i.value).toFixed(2); i.setAttribute('aria-valuetext', says.textContent); }, put = v => { i.value = v; tell(); }; put(now); i.oninput = tell; i.onchange = () => run(+i.value); row.append(t, says, i); return { row, put };
}
function wrap(name, x) { const l = el('label', 'field'); l.append(el('b', null, name), x); return l; }

/* ----- web search ----- */
const ENGINES = { duckduckgo: 'DuckDuckGo', brave: 'Brave', bing: 'Bing', google: 'Google', qwant: 'Qwant', stackoverflow: 'Stack Overflow', github: 'GitHub', mdn: 'MDN', pypi: 'PyPI' };
const saveWeb = async o => { const was = web.installed; try { web = await get('/gw/search', { body: o }); if (web.installed === was) return void settings(); } catch (e) { trouble(e, 'The setting was not saved.'); } again(); };   // what was pressed shows it already; drawn anew only when that isn't so
function again() { const at = page.body.querySelector('[data-part="web"]'), key = document.activeElement && document.activeElement.dataset.k; if (at) { const n = webPart(); at.replaceWith(n); if (key) n.querySelector(`[data-k="${key}"]`)?.focus(); } settings(); }
function webPart() {
  const s = S.set, l = []; let about = 'The model searches when a question requires it. Only the search terms are sent, never your message.';
  if (web && !web.installed) {
    about = 'The private search is not installed on this PC (about 200 MB). Run this command in PowerShell:'; const p = el('pre', 'raw', web.setup || ''), c = button('small', 'Copy', () => copyText(p.textContent, c).then(ok => ok ? say('Copied.') : getSelection().selectAllChildren(p))); l.push(p, c);
  } else {
    l.push(turn('Enable in new chats', 'Can be changed for each chat in the + menu.', !!s.web && s.web_ready !== false, v => save({ web: v }).then(() => v && web && !web.enabled && saveWeb({ enabled: true }))), turn('Review searches before sending', 'Each search waits for your approval, and its terms can be edited.', !!s.web_show, v => save({ web_show: v })));
    if (web) {
      l.push(turn('Read result pages', 'Pages are loaded without cookies or scripts, through the same connection.', !!web.fetch, v => saveWeb({ fetch: v })), el('h4', null, 'Connection'));
      const proxy = el('input', 'text'); proxy.value = web.proxy || ''; proxy.placeholder = 'socks5h://127.0.0.1:1080'; proxy.spellcheck = false; proxy.setAttribute('aria-label', 'Proxy address'); proxy.onchange = () => saveWeb({ proxy: proxy.value.trim(), route: 'proxy' }); const pw = wrap('Proxy address', proxy); pw.hidden = web.route !== 'proxy';
      l.push(pickOne('Connection', [['tor', 'Tor', 'Search engines see a Tor address. Slower, and some engines refuse it at times.'], ['proxy', 'Custom proxy', 'Search engines see the address of your proxy or VPN.'], ['direct', 'Direct', '', 'Search engines and every page that is read see your public IP address.']], web.route, v => { if (v === 'proxy' && pw.hidden) { pw.hidden = false; room(pw); } else if (v !== 'proxy' && !pw.hidden) shut(pw, 'row', { keep: true }); if (v === 'proxy' && !proxy.value.trim()) return proxy.focus(); saveWeb({ route: v }); }), pw, el('h4', null, 'Search engines'));
      const g = el('div', 'ticks'); for (const k of web.allEngines || []) { const on = (web.engines || []).includes(k), b = button('tick', ENGINES[k] || k, () => { const next = (web.allEngines || []).filter(x => (x === k) !== (web.engines || []).includes(x)); if (next.length) { b.setAttribute('aria-checked', next.includes(k)); web.engines = next; saveWeb({ engines: next }); } else say('At least one search engine is required.', { kind: 'info' }); }, I.check); b.dataset.k = k; b.setAttribute('role', 'checkbox'); b.setAttribute('aria-checked', on); g.append(b); } l.push(g);
    }
  }
  const p = part('Web search', about, ...l); p.dataset.part = 'web'; return p;
}

/* ----- the notes ----- */
let list = null, all = [];
const TOPIC = { about: 'About you', prefs: 'Preferences', projects: 'Projects', other: 'Other' };
function noteBox() {
  const d = el('div', 'notes'), i = el('input', 'text'), f = el('form', 'note-new'); i.placeholder = 'Add a note'; i.maxLength = 1000; i.setAttribute('aria-label', i.placeholder); f.append(i, button('btn', 'Add')); f.lastChild.type = 'submit'; f.lastChild.onclick = null;
  f.onsubmit = async e => { e.preventDefault(); if (!i.value.trim()) return; try { await get('/gw/memory/add', { body: { text: i.value.trim(), from: 'you', topic: 'other' } }); i.value = ''; notes(); } catch (x) { trouble(x, 'The note was not saved.'); } }; list = el('div', 'note-list'); d.append(f, list); return d;
}
const known = new Map();
async function notes() {
  if (!list) return; try { all = (await get('/gw/memory')).items || []; } catch { return; } const want = []; let g = '';
  for (const k of Object.keys(TOPIC)) for (const n of all.filter(x => (TOPIC[x.topic] ? x.topic : 'other') === k).reverse()) { if (g !== k) { g = k; let h = known.get(k); if (!h) known.set(k, h = el('h4', null, TOPIC[k])); want.push(h); } want.push(noteRow(n)); }
  if (!all.length) { let e = known.get('none'); if (!e) known.set('none', e = el('p', 'note', 'No notes')); want.push(e); } const first = !list.childElementCount; rows(list, want, first); if (first) arrive(list, 'fade');
}
function noteRow(n) {
  let r = known.get(n.id); if (!r) { r = el('div', 'note-row'); known.set(n.id, r); } if (r.is === n.text + n.topic) return r; r.is = n.text + n.topic;
  const b = button('note-b', n.text, () => {
    const t = el('textarea', 'text'); t.value = n.text; t.maxLength = 1000; t.rows = 2; t.setAttribute('aria-label', 'Edit note'); let done = false; const end = async keep => { if (done) return; done = true; t.replaceWith(b); b.focus(); const v = t.value.trim(); if (keep && v && v !== n.text) { try { await get('/gw/memory/edit', { body: { id: n.id, text: v } }); } catch (e) { trouble(e, 'The note was not changed.'); } notes(); } };
    t.onkeydown = e => { if (e.isComposing) return; if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); end(true); } if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); end(false); } }; t.onblur = () => end(true); b.replaceWith(t); arrive(t, 'fade'); t.focus();
  }); b.title = 'Edit note';
  r.replaceChildren(b, sign('Delete note', I.x, async () => { try { await get('/gw/memory/delete', { body: { ids: [n.id] } }); } catch (e) { return trouble(e, 'The note was not deleted.'); } notes(); say('Note deleted.', { action: { label: 'Undo', run: () => get('/gw/memory/restore', { body: { items: [n] } }).then(notes, trouble) } }); }, 'mini')); return r;
}
