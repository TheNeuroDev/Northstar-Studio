// Northstar's frame: how things stand on your computer, as one stream of news (GET /api/v1/live) instead of a question every second.
// Every piece of news is the whole present state of its subject, never a difference: after a gap the first ones bring the page up to
// date, so nothing is missed. Without that address (an engine room of an older version) it asks, as today's page does. Map: AGENTS.md.
import { get } from 'kit';

export const live = {
  up: null,             // does your computer answer: true, false, or null while nobody knows yet
  status: null, jobs: { jobs: [], ended: [], stopped: false }, downloads: null,
  since: performance.now(),   // when `up` changed last
  downFor: () => live.up === false ? performance.now() - live.since : 0,
  on(f) { hear.add(f); return () => hear.delete(f); },
  // The open chat didn't come: now, with patience. What was said before about waiting counts no more.
  again() { slow = 0; if (document.hidden) return; tries = asks = 0; open(SLOW); },
  soon,                 // something was pressed: look now, if it is asked for and not told
  // Which chat is open (chats.js): the same line tells it too. f(kind, news): 'chat' and 'piece' are news of it, not a state to be kept.
  chat(id) { if (id === talk) return; talk = id; if (live.up !== null || from) { tries = asks = slow = 0; open(ANSWER); } },
};
const SUBJECTS = ['status', 'jobs', 'downloads', 'chats', 'chat', 'piece'];
let talk = '';
// The computer says "here" every three seconds. A connection that dies without a word is noticed by the silence: after QUIET a new line is
// tried, and has ANSWER to say something. Only then is your computer away, since it was heard last.
const hear = new Set(), QUIET = 7000, ANSWER = 3000, ONCE_MORE = 60000, SLOW = 15000;
let from = null, dog = 0, again = 0, tries = 0, asks = 0, heard = performance.now();   // asks: since when it is asked for instead, or 0
let slow = 0;   // how often in a row no line opened although your computer answers. With a chat open there is no reading it without one, so the next try comes at once and with patience (a phone that wakes needs more than three seconds), then after 4, 16 and 60

function news(kind, o) { for (const f of hear) { try { f(kind, o); } catch (e) { console.error(e); } } }
// "Away" is told again at every try, and once more as soon as it has lasted long enough to be shown (LONG).
export const LONG = 7000;
function set(up) {
  if (up) heard = performance.now(); if (live.up === up && up) return;
  if (live.up !== up) { live.since = up || live.up == null ? performance.now() : heard; live.up = up; if (!up) setTimeout(() => { if (live.up === false) news('up'); }, Math.max(0, LONG + 50 - live.downFor())); }
  news('up');
}
function take(kind, o) { if (kind !== 'chat' && kind !== 'piece') live[kind] = o; news(kind, o); }   // live.chat is the way to choose one

function stop() { if (from) from.close(); from = null; clearTimeout(dog); clearTimeout(again); }
function open(ms = 10000) {   // away from your network a phone gets no answer at all, not even a no
  stop(); if (document.hidden) return;
  const me = from = new EventSource('/api/v1/live' + (talk ? '?chat=' + encodeURIComponent(talk) : ''));
  const alive = () => { if (me !== from) return; clearTimeout(dog); dog = setTimeout(open, QUIET, ANSWER); tries = asks = slow = 0; set(true); };
  me.onopen = alive;
  for (const k of SUBJECTS) me.addEventListener(k, e => { alive(); take(k, JSON.parse(e.data)); });
  me.addEventListener('here', alive);
  // A cut: the first new try comes at once and says nothing about your computer yet.
  me.onerror = () => { if (me !== from) return; stop(); if (live.up === true && !tries) retry(); else check(); };
  dog = setTimeout(() => { stop(); if (!slow) set(false); check(); }, ms);
}
function retry() { again = setTimeout(open, Math.min(8000, 100 * 4 ** tries++), ANSWER); }
// It didn't open. Is your computer away, or has it no such address (an older engine room, or the way back to today's gateway)?
// (`from`: a line was opened meanwhile, so what is asked here doesn't count any more.)
async function check() {
  let is = true; try { await look(ANSWER); } catch { is = false; }
  if (from) return; if (is) { asks = performance.now(); slow++; again = setTimeout(turn, talk ? 300 : 2000); } else { set(false); retry(); }
}
let busy = null;
function look(ms = 8000) {
  return busy = busy || (async () => {
    const st = await get('/gw/status', { ms }); set(true); take('status', st);
    if (st.queue) take('jobs', await get('/api/v1/jobs')); else take('jobs', { jobs: (st.running || []).map(j => ({ ...j, state: j.state || 'running' })), ended: [], stopped: false });
  })().finally(() => { busy = null; });
}
async function turn() {
  clearTimeout(again); if (document.hidden) return;
  if (performance.now() - asks > (talk ? Math.min(ONCE_MORE, slow < 2 ? 0 : 1000 * 4 ** (slow - 1)) : ONCE_MORE)) { asks = 0; return open(talk ? SLOW : ANSWER); }   // perhaps it has that address again
  try { await look(); } catch { set(false); }
  const st = live.status; if (!from) again = setTimeout(turn, live.up && st && !st.busy && !(st.switching && !['done', 'error'].includes(st.switching.stage)) ? 4000 : 1500);
}
function soon() { if (asks) { clearTimeout(again); again = setTimeout(turn, 500); } }
// Not while nobody looks: a hidden page costs your computer nothing, and has all of it again as soon as it is back.
export function begin() {
  document.addEventListener('visibilitychange', () => { if (document.hidden) stop(); else { asks = slow = 0; heard = performance.now(); open(); } });
  addEventListener('online', () => { if (!live.up) asks ? turn() : open(); });
  addEventListener('offline', () => { if (!asks) open(ANSWER); });   // the device says so itself: look at once
  open();
}
