// Northstar's frame: what it says to you. A plain sentence; one button when the way out is known; what went wrong stays until you
// close it, with its details to copy and a report that you send yourself. Also questions, and the screen for "can't reach your computer".
import { $, el, icon, button, sheet, wait, come, leave, room, word, heard } from 'kit';

const box = el('div', 'says'); box.setAttribute('role', 'region'); box.setAttribute('aria-label', 'Messages'); document.body.append(box);
const SECONDS = 5;
// kind: ok, info or error. action: { label, run }. details: the computer's own words; with them it stays until you close it.
export function say(text, { kind = 'ok', action = null, details = '', seconds = 0 } = {}) {
  const bad = kind === 'error';
  const m = el('div', 'say ' + kind); m.dataset.text = text; m.setAttribute('role', bad ? 'alert' : 'status');
  const line = el('p', null, text), row = el('div', 'say-row'), end = () => away(m);
  if (action) row.append(button('small main', action.label, () => { end(); action.run(); }));
  if (bad && details) row.append(button('small', 'Show details', () => more(text, details)));
  const x = button('ib', '', end, '<path d="M6 6l12 12M18 6L6 18"/>'); x.setAttribute('aria-label', 'Close this message');
  m.append(el('i', 'dot'), line, x); if (row.children.length) m.append(row);
  place(); const same = [...box.children].find(s => s.dataset.text === text && !s.inert);   // the same thing twice is one message
  if (same) same.replaceWith(m); else { box.append(m); come(m, FROM); }
  // Three at most: the oldest leaves. However fast they come, only one is ever on its way out with them.
  const all = [...box.children].filter(s => !s.inert); if (all.length > 3) { for (const s of [...box.children]) if (s.inert) s.remove(); away(all[0]); }
  // It waits while you are on it, or while nobody looks.
  if (!bad || !details) (async () => {
    let left = (seconds || (bad ? 9 : SECONDS)) * 1000, at = performance.now();
    while (left > 0 && m.isConnected) { await wait(Math.min(250, left)); const now = performance.now(); if (!m.matches(':hover, :focus-within') && !document.hidden) left -= now - at; at = now; }
    end();
  })();
  return end;
}
// From behind, at the top, and back there.
const FROM = { from: 'translateY(-10px) scale(.7)', ms: 460, out: 240 };
const away = m => { if (m.inert) return; m.inert = true; leave(m, () => room(box, () => m.remove()), FROM); };
// An open window lies over everything else in the page, so messages stand inside it as long as it is open. Not while it still moves: it would take them along.
function place() {
  const d = [...document.querySelectorAll('dialog[open]')].pop() || document.body; if (box.parentNode === d) return;
  const moves = d !== document.body && d.getAnimations ? d.getAnimations().filter(a => a.playState === 'running') : [];
  if (moves.length) Promise.allSettled(moves.map(a => a.finished)).then(place); else d.append(box);
}
heard.addEventListener('over', () => { const d = box.parentNode; if (d.tagName === 'DIALOG' && !d.open) document.body.append(box); });

// Copies what `from` says. Where the browser doesn't allow it, the text is marked, ready to copy by hand.
function copyOf(from) {
  const b = button('btn', 'Copy', async () => {
    let ok = true; try { await navigator.clipboard.writeText(from.value ?? from.textContent); } catch { ok = false; if (from.select) { from.focus(); from.select(); } else getSelection().selectAllChildren(from); }
    word(b.lastChild, ok ? 'Copied' : 'Selected. Press Ctrl+C'); setTimeout(() => word(b.lastChild, 'Copy'), 2500);
  });
  return b;
}
const row = (...l) => { const r = el('div', 'sheet-row'); r.append(...l); return r; };
const why = sheet('why', 'Error details', 'small-sheet'), says = el('p'), raw = el('pre', 'raw');
why.body.append(says, raw, row(copyOf(raw), button('btn', 'Report this problem', () => report(says.textContent, raw.textContent))));
function more(text, details) { says.textContent = text; says.hidden = text === String(details); raw.textContent = String(details).slice(0, 4000); why.open(); }

// For a public report: takes out folders, files, projects, addresses, keys and your own words, each as a whole and before any single word of
// it. What is in doubt goes too. It can't know every name of yours, so the text is shown before it goes anywhere, and you take it there
// yourself. The program has the same rule and knows your names besides (engine-room\src\manage\clean.rs); tests\clean_cases.json holds the two together.
const FILE = '<a file>', NAME = '<a name>', TOPS = 'users|home|root|mnt|media|var|tmp|private|opt|srv|volumes|applications|library|usr|etc', set = t => new Set(t.split(' '));
const OWN = set('llama.cpp stable-diffusion.cpp node.js northstar.json paths.json models.json chat-model.json code-model.json code-settings.json notify.json electricity.json engine-room.json music.json voice.json memory.json gallery.jsonl updates.json versions.json storage.json safe.json push.json llm-state.json files.json opencode.json gateway.ps1 mode.ps1 llm-config.ps1');
const isOwn = w => OWN.has(w.toLowerCase()) || /^(?:(?:config|manage|gw|tools|logs|install|web|secrets)[\\/][\w.-]+|[a-z-]+\.(?:log|ps1:\d+))$/i.test(w);
const ENDS = 'png|jpe?g|webp|gif|bmp|svg|heic|tiff?|mp3|mp4|m4a|m4v|mov|mkv|webm|avi|wav|flac|ogg|opus|srt|vtt|gguf|safetensors|ckpt|pth?|onnx|bin|txt|md|docx?|xlsx?|pptx?|odt|rtf|pdf|csv|tsv|jsonl?|ya?ml|toml|xml|html?|css|m?js|tsx?|jsx|py|ipynb|rs|go|java|cpp|cs|rb|php|sh|ps1|bat|cmd|zip|rar|7z|tar|gz|step|stp|stl|3mf|glb|obj|northstar|part|upload|bak|db|log|ini|cfg|env|pem|key';
const BEFORE = set('upload file files remove removed delete deleted rename renamed read write written open save saved load loaded model picture image clip song video voice chat export missing name could not can\'t cannot failed was edited -> said config');
const CALLED = set('project projects computer host device folder account user named called profile skill'), PARTS = set('calling method property type cmdlet parameter argument module attribute');
const NONE = set('is was were are be has had have did does doesn\'t didn\'t can can\'t cannot could couldn\'t will would isn\'t wasn\'t that which who with without of to in on at for from by and or not no name names rename renamed created failed settings list already still lost memory driver id account folder folders file files needs behind as it its took saved load loaded');
const PATH = new RegExp(`^(?:[a-z]:[\\\\/]|\\\\\\\\[\\p{L}\\p{N}?]|file://|~[\\\\/]|%[a-z]+%[\\\\/]|/(?:${TOPS})(?=[\\\\/\\s"'\`:,;)]|$))`, 'iu'), WORD = /[\p{L}\p{N}]/u;
// So much of t belongs to the path it begins with: up to the quote it stands in; else all up to the last stroke, and of the last step what
// comes before its ending, or before what the sentence says of it.
function reach(t, quote) {
  const shut = quote && t.search(new RegExp(quote + '(?![\\p{L}\\p{N}])', 'u')); if (quote && shut >= 0) return shut;
  let all = t.split(/["`<>|\n]|'(?![\p{L}\p{N}])/u)[0]; const last = Math.max(all.lastIndexOf('/'), all.lastIndexOf('\\')) + 1, step = all.slice(last).split(/[:;,)\]](?=[ :]|$)/)[0], ends = [...step.matchAll(/\.[a-z][a-z0-9]{0,7}\b/gi)].pop();
  const says = (step + ' ').search(/ (?:links|could|couldn't|can't|cannot|because|doesn't|does not|didn't|did not|goes|was|is|->) | failed| stays/i); return last + (ends ? ends.index + ends[0].length : says >= 0 ? says : step.trimEnd().length);
}
function paths(t) {
  let out = '', i = 0, b = '';
  while (i < t.length) {
    const rest = t.slice(i, i + 2000), is = (b === '' || !(WORD.test(b) || /[/\\>.]/.test(b)) && !(b === ':' && rest[0] === '\\')) && PATH.test(rest);
    if (is) { i += Math.max(1, reach(t.slice(i), /["'`]/.test(b) ? b : '')); out += FILE; b = '>'; } else { out += b = t[i++]; }
  }
  return out;
}
function quoted(t) {
  return t.replace(/(^|[^\p{L}\p{N}])(["'`])(?=\S)(.+?)\2(?![\p{L}\p{N}])/gu, (all, a, q, inside, at) => {
    const word = (t.slice(0, at) + a).trimEnd().split(' ').pop().toLowerCase();
    return inside === '...' || /^(?:<|\/gw\/|\/api\/|[\d.]+$)/.test(inside) || isOwn(inside) || PARTS.has(word) && /^[\w.-]+$/.test(inside) ? all : a + q + '...' + q;
  });
}
function files(t) {
  const is = new RegExp(`^[^<>]*[^<>.]\\.(?:${ENDS})$`, 'i'), out = [];
  for (const w of t.split(' ')) {
    const [, lead, name, end] = w.match(/^([("'`[]*)(.*?)([:,.;)"'`]*)$/s) || [0, '', w, '']; if (!is.test(name) || isOwn(name)) { out.push(w); continue; }
    let open = ''; if (!lead) for (let n = 0; n < 12 && out.length; n++) { const p = out.at(-1); if (!p || /[:,;)>"'.]$/.test(p) || BEFORE.has(p.toLowerCase()) || isOwn(p)) break; out.pop(); if (p[0] === '(') { open = '('; break; } }
    out.push(open + lead + FILE + end);
  }
  return out.join(' ');
}
const called = t => { const out = []; for (const w of t.split(' ')) { const [, name, end] = w.match(/^(.*?)([:,.;)]*)$/s), low = name.toLowerCase(); out.push(out.length && CALLED.has(out.at(-1).toLowerCase()) && name && WORD.test(name[0]) && !NONE.has(low) && !CALLED.has(low) ? NAME + end : w); } return out.join(' '); };
export function clean(text) {
  let t = String(text).slice(0, 6000)
    .replace(/(^|[\s"'(=])(\/[^\s"'?]*)\?[^\s"']*?([:,.;)]*)(?=[\s"']|$)/g, '$1$2$3').replace(/(\/gw\/(?:file|thumb|code\/raw)\/)[^\s"']*[^\s"':,.;)]/g, '$1' + FILE)
    .replace(/[^\s"'<>()]*%[0-9a-f]{2}[^\s"'<>()]*/gi, w => { const end = w.match(/[:,.;]*$/)[0]; w = w.slice(0, w.length - end.length); return (w[0] === '/' ? w.split('/').map(s => s.includes('%') ? NAME : s).join('/') : FILE) + end; });
  t = files(quoted(paths(t)))
    .replace(/\b(\w*prompt|text|title|content|lyrics|message)(["']?\s*[:=]\s*)[^\n]+/gi, '$1$2...').replace(/[\w.+-]+@[\w-]+(\.[\w-]+)+/g, '<an address>')
    .replace(/\bhttps?:\/\/(?!127\.0\.0\.1|localhost)[^\s"')]*/gi, '<a web address>').replace(/\b[\w-]+(\.[\w-]+)*\.ts\.net\b/gi, '<a web address>').replace(/\b(?!127\.0\.0\.1\b)\d{1,3}(?:\.\d{1,3}){3}\b/g, '<an address>')
    .replace(/\b[\da-f]{1,4}(?:::?[\da-f]{1,4}){1,7}\b/gi, a => /\d/.test(a) && (a.includes('::') || a.split(':').length > 4) ? '<an address>' : a).replace(/\b(hf_|gh[pousr]_|github_pat_|sk-|tskey-|nsh_)[\w-]+/g, '<a key>');
  return called(t).slice(0, 1500);
}
const rep = sheet('report', 'Report this problem', 'small-sheet'), words = el('textarea', 'raw'); words.rows = 12; words.setAttribute('aria-label', 'Your report');
{
  const a = el('a', 'btn main', 'Open GitHub'); a.href = 'https://github.com/TheNeuroDev/Northstar-Studio/issues/new'; a.target = '_blank'; a.rel = 'noopener noreferrer';
  rep.body.append(el('p', null, 'Reports on GitHub are public. Folders, addresses and your own text are removed as far as Northstar can detect them. Review the text before you post it.'), words,
    row(copyOf(words), a), el('p', 'note', 'Copy the text and paste it into a new issue on GitHub. Northstar sends nothing itself.'));
}
async function report(text, details) {
  const fill = version => { words.value = `${clean(text)}\n\nSteps before the error:\n\n\nDetails:\n${clean(details)}\n\nNorthstar ${version}, ${/iPhone|iPad/.test(navigator.userAgent) ? 'iPhone or iPad' : /Android/.test(navigator.userAgent) ? 'Android' : 'computer'}`; };
  fill('(version unknown)'); const was = words.value; rep.open(); words.setSelectionRange(0, 0);
  try { const v = await (await fetch('/api/v1/version', { signal: AbortSignal.timeout(3000) })).json(); if (words.value === was) fill(`${v.version} (${v.commit})`); } catch {}
}

// A question with two answers. It comes back with true or false. The safe answer has the focus.
const q = sheet('question', '', 'small-sheet'), qText = el('p'), qRow = el('div', 'sheet-row'); q.body.append(qText, qRow);
export function question(title, text, yes, no = 'Not now', { danger = false } = {}) {
  return new Promise(done => {
    let is = false; q.title.textContent = title; qText.textContent = text; qText.hidden = !text;
    const n = button('btn', no, () => q.close());
    qRow.replaceChildren(n, button('btn main' + (danger ? ' danger' : ''), yes, () => { is = true; q.close(); }));
    q.d.addEventListener('close', () => done(is), { once: true }); q.open(); n.focus();
  });
}

// A sentence over all sections, with what you can do about it.
export function cover(title, text, ...buttons) {
  const c = el('div', 'away'), row = el('div', 'sheet-row'); c.setAttribute('role', 'alert'); row.append(...buttons);
  c.append(icon('<path d="M4 4l16 16M8.5 16.5a5 5 0 017 0M5 12.8a10 10 0 014-2.4M2 9a15 15 0 014.5-2.8M19 12.8a10 10 0 00-2-1.4M22 9a15 15 0 00-9.5-4"/>'), el('h2', null, title), el('p', null, text), row);
  return c;
}
// Nothing works without your computer, so this says it in one place, and goes by itself.
// It comes from a little further behind and covers what it is about.
const COVER = { from: 'scale(.96)', ms: 320, out: 240 };
export function uncover(c) { c.inert = true; leave(c, () => c.remove(), COVER); }
export function covers(c, put) { put(c); come(c, COVER); }
let gone = null;
export function offline(is) {
  if (is === !!gone) return;
  if (!is) { uncover(gone); gone = null; return; }
  // Being uninstalled (manage-uninstall.js): then this is how it should be.
  if (document.documentElement.dataset.removing) { gone = cover('Northstar no longer answers here', 'That is right: it is being removed. The window on this computer shows how it goes, and says when it is done. You can close this page.'); return void covers(gone, c => $('#page').append(c)); }
  const here = /^(localhost|127\.0\.0\.1)$/.test(location.hostname);
  const b = button('btn main', 'Try again', () => { word(b.lastChild, 'Connecting...'); dispatchEvent(new Event('online')); setTimeout(() => word(b.lastChild, 'Try again'), 4000); });
  gone = cover(here ? 'Northstar isn\'t running' : 'Can\'t reach your computer',
    here ? 'Start it from its shortcut on this computer. This page reconnects automatically.' : 'The computer must be on, and Tailscale connected on both devices. This page reconnects automatically.', b);
  covers(gone, c => $('#page').append(c));
}
