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

// For a public report: takes out what it can recognize as a folder, an address, a key or your own words. It can't know every name of yours,
// so the text is shown before it goes anywhere, and you take it there yourself.
export function clean(t) {
  const PLACE = '(?:file:\\/{2,3})?(?:\\b[a-z]:[\\\\/]|\\\\\\\\)';
  return String(t)
    .replace(new RegExp(`(["'\`])${PLACE}[^"'\`\\n]*\\1`, 'gi'), '$1<a file>$1').replace(new RegExp(`${PLACE}(?:[^"'<>|\\n]*?\\.\\w{1,8}\\b|[^\\s"'<>|]*)`, 'gi'), '<a file>')
    .replace(/(^|[\s"'(=]|file:\/\/)\/(?:users|home|mnt|var|tmp|opt|volumes)\/[^\s"')]+/gi, '$1<a file>').replace(/(\/gw\/file\/)[^\s"')]+/gi, '$1<a file>')
    .replace(/\b(\w*prompt|text|title|content|lyrics|message)(["']?\s*[:=]\s*)(?:"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|[^\n]*)/gi, '$1$2...')
    .replace(/[\w.+-]+@[\w-]+(\.[\w-]+)+/g, '<an address>').replace(/\bhttps?:\/\/(?!127\.0\.0\.1|localhost)[^\s"')]+/gi, '<a web address>')
    .replace(/\b(?!127\.0\.0\.1\b)\d{1,3}(\.\d{1,3}){3}\b/g, '<an address>').replace(/\b(?=[\da-f:]*\d)(?=[\da-f:]*::|(?:[\da-f]+:){4})[\da-f]{1,4}(?:::?[\da-f]{1,4}){1,7}\b/gi, '<an address>')
    .replace(/\b[\w-]+(\.[\w-]+)*\.ts\.net\b/gi, '<a web address>').replace(/\b(hf_|gh[pousr]_|sk-|tskey-)[\w-]+/g, '<a key>')
    .replace(/\b(project|computer|host|device|folder)(\s+)(?:(["'])[^"'\n]*\3|[A-Z][A-Z\d-]*\d*\b(?![a-z]))/g, '$1$2<a name>').slice(0, 1500);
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
