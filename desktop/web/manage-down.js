// Manage: the downloads, while there are any, and what you bring to your computer from this device. A row stays the same one while its
// numbers change, so a button keeps the focus and its second press. Which buttons there are, the program says ("can"). Map: AGENTS.md.
import { el, button } from 'kit';
import { live } from 'live';
import { list, row, bar, twice, words, size, dot, wrong, ask, post } from 'manage-kit';

// Something came, went or got another name: whoever shows what is on this computer reads it again (manage-features.js, manage-models.js).
export const lists = { hear: new Set(), again() { for (const f of lists.hear) f(); } };
// One reading at a time. Who asks meanwhile gets the next one, so what they see is never older than their question.
export function once(read) { let on = null, next = null; const go = () => on ? next = next || on.then(() => { next = null; return go(); }) : on = read().finally(() => { on = null; }); return go; }

const OPEN = ['waiting', 'looking', 'getting', 'checking', 'finishing'], NAMES = { chat: 'Chat', code: 'Code' };
const ACTS = { pause: ['Pause', 'Pausing'], 'go-on': ['Resume', 'Resuming'], clear: ['Clear', 'Clearing'] };
export const open = d => OPEN.includes(d.state);
const of = d => d.bytes ? (d.have ? size(d.have) + ' of ' : '') + size(d.bytes) : d.have ? size(d.have) + ' downloaded' : '';
// The same line as in the page of before (models.js): how long it takes first, then how much and how fast. All measured; where nothing can be said
// yet it says so, no guess.
const left = s => s < 60 ? '<1 min left' : s < 5400 ? `${Math.round(s / 60)} min left` : s < 86400 ? `${Math.round(s / 3600)} h left` : 'More than 1 day left';
const soon = d => d.speed === 0 ? 'Stalled' : !d.speed ? 'Starting' : d.left != null ? left(d.left) : 'Size unknown';
const much = d => d.bytes && size(d.have || 0).split(' ')[1] === size(d.bytes).split(' ')[1] ? `${size(d.have || 0).split(' ')[0]} of ${size(d.bytes)}` : of(d);
export function line(d) {
  if (d.up) return d.state === 'checking' ? 'Download complete. Moving files into place' : dot(d.for && `For: ${d.for}`, 'Copying to this PC', of(d));
  if (d.trying && open(d)) return dot(`${d.trying.why || 'Connection lost.'} Retrying automatically.`, of(d));
  const use = (d.use || []).map(u => NAMES[u]).filter(Boolean).join(' and ');
  switch (d.state) {
    case 'waiting': return dot('Queued', of(d));
    case 'looking': return 'Checking file size and free space';
    case 'getting': return dot(soon(d), [much(d), d.speed ? size(d.speed).replace(/\.\d(?= MB)/, '') + '/s' : ''].filter(Boolean).join(', '), d.files > 1 && d.file ? `file ${d.file} of ${d.files}` : '');
    case 'checking': return 'Verifying the download';
    case 'finishing': return 'Installing';
    case 'done': return use ? `Ready for ${use}` : 'Ready';
    case 'paused': return dot(d.code === 'offline' ? 'Paused by Offline first' : 'Paused', of(d));
    case 'failed': return `${d.why || 'Download incomplete.'}${d.have && (d.can || []).includes('go-on') ? ` Downloaded data is kept (${of(d)}).` : ''}`;
    case 'stopped': return 'Cancelled. Downloaded data was deleted.';
    default: return '';
  }
}

// Something that is on its way, for the rows that wait for it: what the program says of the first one that f takes, or ''.
export function coming(f) { const d = ((live.downloads && live.downloads.list) || []).find(d => (open(d) || d.state === 'paused') && f(d)); return d ? (d.state === 'getting' && !d.trying ? 'Downloading · ' : '') + line(d) : ''; }

/* ---------------- a file from this device ---------------- */
const ups = []; let tell = () => {}, n = 0;
addEventListener('beforeunload', e => { if (ups.length) e.preventDefault(); });   // the copy ends with the page
// Resolves with { path } once it is there, or with null. where: what it is for, and its kind and folder when you said them; the computer
// looks itself whether the file is that (engine-room\src\models\files.rs). as: what it is for, in words, for its row.
export function bring(file, where, as) {
  return new Promise(done => {
    const x = new XMLHttpRequest(), u = { id: 'up' + ++n, up: true, for: as, name: file.name, state: 'getting', bytes: file.size, have: 0, can: ['stop'] }; let ended = false;
    u.stop = () => { ended = true; x.abort(); }; ups.unshift(u); tell();
    x.upload.onprogress = e => { u.have = e.loaded; if (e.loaded === e.total) { u.state = 'checking'; u.can = []; } tell(); };
    x.onloadend = () => {
      ups.splice(ups.indexOf(u), 1); tell(); let d = null; try { d = JSON.parse(x.responseText); } catch {}
      if (x.status === 200) { lists.again(); return done(d || {}); }
      if (!ended) wrong({ status: x.status, data: d, message: `HTTP ${x.status}` }, `Copying ${file.name} was interrupted. Nothing was changed. Check that the PC is on.`);
      done(null);
    };
    x.open('POST', '/gw/models/upload?' + new URLSearchParams({ name: file.name, ...where })); x.send(file);
  });
}

/* ---------------- the rows ---------------- */
function make(own) {
  const r = row({ cls: 'wide dl' }), m = bar(0), all = new Map(); let d = null, busy = '', since = 0; r.t.append(m); r.row.setAttribute('role', 'group');
  const go = k => post(`/api/v1/downloads/${encodeURIComponent(d.id)}/${k}`).then(() => { if (!live.downloads) pull(); });
  function face(k) { const b = all.get(k); if (!b || k === 'stop') return; words(b.lastChild, ACTS[k][busy === k ? 1 : 0]); b.setAttribute('aria-disabled', !!busy); }
  async function press(k) {
    if (busy) return; busy = k; [...all.keys()].forEach(face);
    try { await go(k); since = setTimeout(rest, 5000); } catch (e) { wrong(e); rest(); }   // it may have been so already: then there is no news of it
  }
  function rest() { clearTimeout(since); busy = ''; [...all.keys()].forEach(face); }
  return {
    row: r.row, set(now) {
      if (d && d.state !== now.state) { d = now; rest(); } d = now; r.row.dataset.state = d.state; r.row.setAttribute('aria-label', d.name);
      r.name.textContent = d.name; r.say('note', line(d));
      const full = ['checking', 'finishing'].includes(d.state), part = d.bytes ? (d.have || 0) / d.bytes : 0; m.hidden = !(full || d.state === 'getting' || part && ['waiting', 'paused', 'failed'].includes(d.state)); m.set(full ? 1 : d.bytes || d.state !== 'getting' ? part : null);
      const can = own ? (d.can || []).filter(k => k === 'stop' || ACTS[k]) : [], had = r.acts.contains(document.activeElement);
      for (const k of all.keys()) if (!can.includes(k)) all.delete(k);
      for (const k of can) {
        if (!all.has(k)) all.set(k, k === 'stop' ? twice('Cancel', null, () => d.up ? d.stop() : go('stop'), { again: 'Press again to cancel and delete', cls: 'small', busy: 'Cancelling' }) : button('small', ACTS[k][0], () => press(k)));
        face(k);
      }
      r.press(...can.map(k => all.get(k))); if (had && !r.acts.querySelector(':focus:not([inert])')) r.acts.querySelector('button:not([inert])')?.focus();
    },
  };
}

let pull = () => {};
export default { id: 'downloads', title: 'Downloads', make(body, m, sec) {
  const card = el('div', 'card'), says = el('div', 'sr-only'), own = m.info.own !== false, rows = list(card, d => d.id, () => make(own)), was = new Map(); let first = true, asked = null; says.setAttribute('role', 'status');
  const clear = button('small', 'Clear completed', async () => { clear.disabled = true; try { await post('/api/v1/downloads/clear'); if (!live.downloads) await pull(); } catch (e) { wrong(e); } clear.disabled = false; }), acts = el('div', 'mg-acts'); acts.append(clear); body.append(card, acts, says);
  sec.show(false);
  function draw() {
    const l = [...ups, ...((live.downloads || asked || {}).list || [])], told = []; let came = false;
    for (const d of l) { const s = was.get(d.id); if (s === d.state) continue; was.set(d.id, d.state); if (first) continue; if (d.state === 'done' && s) came = true; if (!['looking', 'finishing'].includes(d.state)) told.push(`${d.name}: ${d.state === 'getting' ? 'Downloading' : line(d)}`); }
    if (told.length) says.textContent = told.join('. '); first = false;
    acts.hidden = !own || l.filter(d => ['done', 'stopped'].includes(d.state)).length < 2;
    rows.set(l); sec.show(l.length > 0);
    if (came) lists.again();
  }
  tell = draw;
  // Only while nothing is told (live.js then asks too).
  pull = async () => { try { asked = await ask('/api/v1/downloads'); draw(); } catch (e) { console.error(e); } };
  return { show() { if (live.downloads) draw(); else return pull(); }, live(kind) { if (kind === 'downloads') draw(); else if (kind === 'status' && !live.downloads) pull(); } };
} };
