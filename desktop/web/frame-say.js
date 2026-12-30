// Northstar's frame: what it says to you. A plain sentence; one button when the way out is known; what went wrong stays until you
// close it, with its details to copy and a report that you send yourself. Also questions, and the screen for "can't reach your computer".
import { $, el, icon, button, sheet, wait } from 'kit';

const box = el('div', 'says'); box.setAttribute('role', 'region'); box.setAttribute('aria-label', 'Messages'); document.body.append(box);
const SECONDS = 5;
// kind: ok, info or error. action: { label, run }. details: the computer's own words; with them it stays until you close it.
export function say(text, { kind = 'ok', action = null, details = '', seconds = 0 } = {}) {
  const bad = kind === 'error';
  for (const s of box.children) if (s.dataset.text === text) s.remove();   // the same thing twice is one message
  const m = el('div', 'say ' + kind); m.dataset.text = text; m.setAttribute('role', bad ? 'alert' : 'status');
  const line = el('p', null, text), row = el('div', 'say-row'), end = () => m.remove();
  if (action) row.append(button('small main', action.label, () => { end(); action.run(); }));
  if (bad && details) row.append(button('small', 'Show details', () => more(text, details)));
  const x = button('ib', '', end, '<path d="M6 6l12 12M18 6L6 18"/>'); x.setAttribute('aria-label', 'Close this message');
  m.append(el('i', 'dot'), line, x); if (row.children.length) m.append(row);
  place(); box.append(m);
  while (box.children.length > 3) (box.querySelector('.say:not(.error)') || box.firstChild).remove();
  // It waits while you are on it, or while nobody looks.
  if (!bad || !details) (async () => {
    let left = (seconds || (bad ? 9 : SECONDS)) * 1000, at = performance.now();
    while (left > 0 && m.isConnected) { await wait(Math.min(250, left)); const now = performance.now(); if (!m.matches(':hover, :focus-within') && !document.hidden) left -= now - at; at = now; }
    end();
  })();
  return end;
}
// An open window lies over everything else in the page, so messages stand inside it as long as it is open.
function place() { const d = [...document.querySelectorAll('dialog[open]')].pop() || document.body; if (box.parentNode !== d) d.append(box); }
document.addEventListener('close', () => { const d = box.parentNode; if (d && d.tagName === 'DIALOG' && !d.open) document.body.append(box); }, true);

const why = sheet('why', 'What happened', 'small-sheet'), says = el('p'), raw = el('pre', 'raw');
why.body.append(says, raw, (() => { const r = el('div', 'sheet-row'); r.append(
  button('btn', 'Copy', async e => { const b = e.currentTarget; let ok = true; try { await navigator.clipboard.writeText(raw.textContent); } catch { ok = false; const s = getSelection(); s.selectAllChildren(raw); } b.lastChild.textContent = ok ? 'Copied' : 'Selected: copy it now'; setTimeout(() => { b.lastChild.textContent = 'Copy'; }, 2500); }),
  button('btn', 'Report this problem', () => report(says.textContent, raw.textContent))); return r; })(),
  el('p', 'note', 'A report opens on GitHub, filled in for you to read. Nothing is sent until you press Submit there. Names of folders, addresses and what you wrote are left out.'));
function more(text, details) { says.textContent = text; says.hidden = text === String(details); raw.textContent = String(details).slice(0, 4000); why.open(); }

// What a public report may hold: no folder of yours, no address, no name, no long text.
export function clean(t) {
  return String(t)
    .replace(/\b[a-z]:\\[^\s"'<>|]*(?: [^\s"'<>|\\]*\\[^\s"'<>|]*)*/gi, '<a file>').replace(/(^|[\s"'(=])\/(?:users|home|mnt|var|tmp|opt)\/[^\s"')]+/gi, '$1<a file>')
    .replace(/[\w.+-]+@[\w-]+(\.[\w-]+)+/g, '<an address>').replace(/\bhttps?:\/\/(?!127\.0\.0\.1|localhost)[^\s"')]+/gi, '<a web address>')
    .replace(/\b(?!127\.0\.0\.1\b)\d{1,3}(\.\d{1,3}){3}\b/g, '<an address>').replace(/\b[\w-]+(\.[\w-]+)*\.ts\.net\b/gi, '<a web address>').replace(/\b(hf_|gh[pousr]_|sk-|tskey-)[\w-]+/g, '<a key>')
    .replace(/("(?:prompt|text|title|content|lyrics|message)"\s*:\s*)"(?:[^"\\]|\\.)*"/gi, '$1"..."').slice(0, 1500);
}
async function report(text, details) {
  const tab = window.open('', '_blank'); if (tab) tab.opener = null;   // opened by the press itself, or the browser holds it back
  let version = 'unknown'; try { const v = await (await fetch('/api/v1/version', { signal: AbortSignal.timeout(3000) })).json(); version = `${v.version} (${v.commit})`; } catch {}
  const words = `**What happened**\n${clean(text)}\n\n**What I did just before**\n\n\n**Details**\n\`\`\`\n${clean(details)}\n\`\`\`\n\nNorthstar ${version}, ${/iPhone|iPad/.test(navigator.userAgent) ? 'iPhone or iPad' : /Android/.test(navigator.userAgent) ? 'Android' : 'computer'}`;
  const to = 'https://github.com/TheNeuroDev/Northstar-Studio/issues/new?title=' + encodeURIComponent(clean(text).slice(0, 90)) + '&body=' + encodeURIComponent(words);
  if (tab) tab.location = to; else location.href = to;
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

// Nothing works without your computer, so this says it in one place, over all sections, and goes by itself.
let away = null;
export function offline(is) {
  if (is === !!away) return;
  if (!is) { away.remove(); away = null; return; }
  const here = /^(localhost|127\.0\.0\.1)$/.test(location.hostname);
  away = el('div', 'away'); away.setAttribute('role', 'alert');
  const b = button('btn main', 'Try again', () => { b.lastChild.textContent = 'Looking...'; dispatchEvent(new Event('online')); setTimeout(() => { if (away) b.lastChild.textContent = 'Try again'; }, 4000); });
  away.append(icon('<path d="M4 4l16 16M8.5 16.5a5 5 0 017 0M5 12.8a10 10 0 014-2.4M2 9a15 15 0 014.5-2.8M19 12.8a10 10 0 00-2-1.4M22 9a15 15 0 00-9.5-4"/>'), el('h2', null, here ? 'Northstar isn\'t running' : 'Can\'t reach your computer'),
    el('p', null, here ? 'Start it again with its shortcut on this computer. This page goes on by itself once it is there.' : 'Is it on, and is this device connected to it (Tailscale)? This page goes on by itself once it answers.'), b);
  $('#page').append(away);
}
