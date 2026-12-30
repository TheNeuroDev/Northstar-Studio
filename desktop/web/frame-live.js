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
  soon,                 // something was pressed: look now, if it is asked for and not told
};
const SUBJECTS = ['status', 'jobs', 'downloads'];
const hear = new Set(), QUIET = 45000;   // the computer says "here" at least every 20 seconds
let from = null, dog = 0, again = 0, tries = 0, ever = false, asks = false;

function news(kind) { for (const f of hear) { try { f(kind); } catch (e) { console.error(e); } } }
// "Away" is told again at every try: how long it lasts decides what is shown.
function set(up) { if (live.up === up && up) return; if (live.up !== up) { live.up = up; live.since = performance.now(); } news('up'); }
function take(kind, o) { live[kind] = o; news(kind); }

function stop() { if (from) from.close(); from = null; clearTimeout(dog); clearTimeout(again); }
function open() {
  stop(); if (document.hidden) return;
  const me = from = new EventSource('/api/v1/live');
  const alive = () => { clearTimeout(dog); dog = setTimeout(lost, QUIET); tries = 0; set(true); };
  me.onopen = () => { ever = true; alive(); };
  for (const k of SUBJECTS) me.addEventListener(k, e => { alive(); take(k, JSON.parse(e.data)); });
  me.addEventListener('here', alive);
  const lost = () => { if (me !== from) return; stop(); if (!ever) check(); else later(); };
  me.onerror = lost;
  dog = setTimeout(lost, 10000);   // away from your network a phone gets no answer at all, not even a no
}
function later() { set(false); again = setTimeout(open, Math.min(8000, 100 * 4 ** tries++)); }
// It didn't open. Is your computer away, or is this only an engine room that has no such address?
async function check() {
  try { await look(); asks = true; again = setTimeout(turn, 2000); } catch { later(); }
}
let busy = false;
async function look() {
  if (busy) return; busy = true;
  try {
    const st = await get('/gw/status'); set(true); take('status', st);
    if (st.queue) take('jobs', await get('/api/v1/jobs')); else take('jobs', { jobs: (st.running || []).map(j => ({ ...j, state: j.state || 'running' })), ended: [], stopped: false });
  } finally { busy = false; }
}
async function turn() {
  clearTimeout(again); if (document.hidden) return;
  try { await look(); } catch { set(false); }
  const st = live.status; again = setTimeout(turn, live.up && st && !st.busy && !(st.switching && !['done', 'error'].includes(st.switching.stage)) ? 4000 : 1500);
}
function soon() { if (asks) { clearTimeout(again); again = setTimeout(turn, 500); } }
// Not while nobody looks: a hidden page costs your computer nothing, and has all of it again as soon as it is back.
export function begin() {
  document.addEventListener('visibilitychange', () => { if (document.hidden) stop(); else { asks = false; open(); } });
  addEventListener('online', () => { if (!live.up) asks ? turn() : open(); });
  open();
}
