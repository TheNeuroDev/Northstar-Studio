// Chat: what all its parts share: which chat is open and what is known of it, the way to the computer, the drawn icons. It imports none of
// the parts, so that each of them can use it from its first line. Map: AGENTS.md "Code map".
import { button, el, get, store } from 'kit';
import { live } from 'live';
import { say } from 'say';

export const API = '/api/v1/chat/';
export const ask = (what, body, ms) => get(API + what, { body, ms });
const letters = 'abcdefghijklmnopqrstuvwxyz0123456789';
export const made = (k, n) => { const r = crypto.getRandomValues(new Uint8Array(n)); return k + [...r].map(b => letters[b % 36]).join(''); };
export const newAsk = () => made('a_', 16);
export const narrow = matchMedia('(max-width: 900px)');   // from here on the list is a window, not a column
export const I = {
  pen: '<path d="M4 20l4.5-1 10-10a2.1 2.1 0 00-3-3l-10 10L4 20z"/>', copy: '<rect x="8.5" y="8.5" width="11" height="11" rx="2.5"/><path d="M15.5 8.5V7A2.5 2.5 0 0013 4.500H7A2.5 2.5 0 004.5 7v6A2.5 2.5 0 007 15.500h1.5"/>',
  again: '<path d="M19.5 12a7.5 7.5 0 11-2.2-5.300L19.5 9"/><path d="M19.5 4.500V9H15"/>', aloud: '<path d="M4.5 9.500v5h3.200l4.3 3.700V5.800L7.7 9.500z"/><path d="M15.5 9.200a4 4 0 010 5.600M18 6.700a7.5 7.5 0 010 10.6"/>', stop: '<rect x="6.5" y="6.5" width="11" height="11" rx="2"/>',
  down: '<path d="M12 5v14M6 13l6 6 6-6"/>', left: '<path d="M14.5 6l-6 6 6 6"/>', right: '<path d="M9.5 6l6 6-6 6"/>', chev: '<path d="M7 10l5 5 5-5"/>', check: '<path d="M5 12.500l4.5 4.500L19 7.5"/>', x: '<path d="M6 6l12 12M18 6L6 18"/>',
  globe: '<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.500c2.5 2.4 3.7 5.3 3.7 8.500s-1.2 6.1-3.7 8.500c-2.5-2.4-3.7-5.3-3.7-8.500S9.5 5.9 12 3.500z"/>', think: '<path d="M9 18.500h6M10 21h4"/><path d="M12 3a6.2 6.2 0 00-3.6 11.200c.6.5 1 1.2 1 2v.3h5.200v-.3c0-.8.4-1.5 1-2A6.2 6.2 0 0012 3z"/>',
  eye: '<path d="M3 12s3.300-6 9-6 9 6 9 6-3.300 6-9 6-9-6-9-6z"/><circle cx="12" cy="12" r="2.600"/>', film: '<rect x="3.5" y="6.500" width="11.500" height="11" rx="2.500"/><path d="M15 11l5.500-3v8L15 13"/>', ear: '<path d="M5 10v4M8.500 7v10M12 4.500v15M15.500 8v8M19 10.500v3"/>', moon: '<path d="M19.500 14.500A8 8 0 019.500 4.500a8 8 0 1010 10z"/>',
  memory: '<path d="M7 4.500h10v15l-5-3.6-5 3.600z"/>', file: '<path d="M14 3.500H7.500A2 2 0 005.5 5.500v13a2 2 0 002 2h9a2 2 0 002-2V8z"/><path d="M14 3.500V8h4.500M9 12.500h6M9 16h4"/>', set: '<path d="M4 7h10M18 7h2M4 17h4M12 17h8"/><circle cx="16" cy="7" r="2"/><circle cx="10" cy="17" r="2"/>', dots: '<circle cx="6" cy="12" r="1"/><circle cx="12" cy="12" r="1"/><circle cx="18" cy="12" r="1"/>',
};
export const sign = (name, d, run, cls = 'ib') => { const b = button(cls, '', run, d); b.title = name; b.setAttribute('aria-label', name); return b; };

// What is open. at: place of all[0] on the branch that shows. all: the numbers of the loaded messages, in order. of: number -> message.
export const S = { id: '', win: null, at: 0, all: [], of: new Map(), set: store.get('chats.set', { web: false, think: false, model: {}, memory: 'show', open: 'new' }), sending: [], loaded: false, ended: new Set() };   // sending: what isn't in the store yet, of every chat. ended: private chats that are gone for good
// A private chat: your computer has it only in its memory, and it is gone when you leave it.
export const isPrivate = (id = S.id) => id.startsWith('p_');
// This browser keeps of the settings only what it needs to draw the first picture, and nothing that you wrote.
export const keepSet = () => store.set('chats.set', (({ open, web, web_ready, think, voice, frames, sound_secs, model }) => ({ open, web, web_ready, think, voice, frames, sound_secs, model }))(S.set));
// Opened by plain http from another device, a browser has no clipboard to write to. Then the old way: words that are marked can be copied.
export async function copyText(text, at = document.activeElement) {
  try { await navigator.clipboard.writeText(text); return true; } catch {}
  const t = el('textarea'); t.value = text; t.setAttribute('aria-hidden', 'true'); t.style.cssText = 'position:fixed;opacity:0'; (at && at.closest('dialog') || document.body).append(t); t.select(); let ok = false; try { ok = document.execCommand('copy'); } catch {} t.remove(); if (at) at.focus({ preventScroll: true }); return ok;
}
export const trouble = (e, what = 'That didn\'t work. Nothing was changed.') => say(e.status ? e.message : live.up === false ? 'Your computer doesn\'t answer. Nothing was changed.' : what, { kind: 'error', details: e.status ? `HTTP ${e.status}: ${e.message}` : e.message });
