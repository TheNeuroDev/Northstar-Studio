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
const ACTS = { pause: ['Pause', 'Pausing'], 'go-on': ['Go on', 'Going on'], clear: ['Clear', 'Clearing'] };
export const open = d => OPEN.includes(d.state);
const of = d => d.bytes ? (d.have ? size(d.have) + ' of ' : '') + size(d.bytes) : d.have ? size(d.have) + ' so far' : '';
const left = s => s < 60 ? 'less than a minute left' : s < 5400 ? `about ${Math.round(s / 60)} min left` : `about ${Math.round(s / 3600)} hours left`;
export function line(d) {
  if (d.up) return d.state === 'checking' ? 'All of it is there. Your computer puts it away' : dot(d.for && `For: ${d.for}`, 'Copying to your computer', of(d));
  if (d.trying && open(d)) return dot(`${d.trying.why || 'The connection dropped.'} It tries again by itself.`, of(d));
  const use = (d.use || []).map(u => NAMES[u]).filter(Boolean).join(' and ');
  switch (d.state) {
    case 'waiting': return dot('Waiting for its turn', of(d));
    case 'looking': return 'Checking its size and the free room';
    case 'getting': return dot(['Downloading…', of(d)].filter(Boolean).join(' '), d.speed ? size(d.speed).replace(/\.\d(?= GB)/, '') + ' a second' : '', d.left != null ? left(d.left) : '', d.files > 1 && d.file ? `file ${d.file} of ${d.files}` : '');
    case 'checking': return 'Checking that all of it arrived whole';
    case 'finishing': return 'Setting it up';
    case 'done': return use ? `Ready for ${use}` : 'Ready';
    case 'paused': return dot('Paused', of(d));
    case 'failed': return `${d.why || 'It did not finish.'}${d.have && (d.can || []).includes('go-on') ? ` What has arrived is kept (${of(d)}).` : ''}`;
    case 'stopped': return 'Stopped. What had arrived is deleted.';
    default: return '';
  }
}

// Something that is on its way, for the rows that wait for it: what the program says of the first one that f takes, or ''.
export function coming(f) { const d = ((live.downloads && live.downloads.list) || []).find(d => (open(d) || d.state === 'paused') && f(d)); return d ? line(d) : ''; }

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
      if (!ended) wrong({ status: x.status, data: d, message: `HTTP ${x.status}` }, `The copy of ${file.name} broke off. Is your computer still on? Nothing was changed.`);
      done(null);
    };
    x.open('POST', '/gw/models/upload?' + new URLSearchParams({ name: file.name, ...where })); x.send(file);
  });
}

/* ---------------- the rows ---------------- */
function make() {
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
      const can = (d.can || []).filter(k => k === 'stop' || ACTS[k]), had = r.acts.contains(document.activeElement);
      for (const [k, b] of all) if (!can.includes(k)) { b.remove(); all.delete(k); }
      can.forEach((k, i) => {
        if (!all.has(k)) all.set(k, k === 'stop' ? twice('Stop', null, () => d.up ? d.stop() : go('stop'), { again: 'Press again to stop and delete it', cls: 'small', busy: 'Stopping' }) : button('small', ACTS[k][0], () => press(k)));
        if (r.acts.children[i] !== all.get(k)) r.acts.insertBefore(all.get(k), r.acts.children[i] || null); face(k);
      });
      r.acts.hidden = !can.length; if (had && !r.acts.contains(document.activeElement)) r.acts.querySelector('button')?.focus();
    },
  };
}

let pull = () => {};
export default { id: 'downloads', title: 'Downloads', make(body, m, sec) {
  const card = el('div', 'card'), says = el('div', 'sr-only'), rows = list(card, d => d.id, make), was = new Map(); let first = true, asked = null; says.setAttribute('role', 'status');
  const clear = button('small', 'Clear all that ended', async () => { clear.disabled = true; try { await post('/api/v1/downloads/clear'); if (!live.downloads) await pull(); } catch (e) { wrong(e); } clear.disabled = false; }), acts = el('div', 'mg-acts'); acts.append(clear); body.append(card, acts, says);
  sec.show(false);
  function draw() {
    const l = [...ups, ...((live.downloads || asked || {}).list || [])], told = []; let came = false;
    for (const d of l) { const s = was.get(d.id); if (s === d.state) continue; was.set(d.id, d.state); if (first) continue; if (d.state === 'done' && s) came = true; if (!['looking', 'finishing'].includes(d.state)) told.push(`${d.name}: ${d.state === 'getting' ? 'Downloading' : line(d)}`); }
    if (told.length) says.textContent = told.join('. '); first = false;
    acts.hidden = l.filter(d => ['done', 'stopped'].includes(d.state)).length < 2;
    rows.set(l); sec.show(l.length > 0);
    if (came) lists.again();
  }
  tell = draw;
  // Only while nothing is told (live.js then asks too).
  pull = async () => { try { asked = await ask('/api/v1/downloads'); draw(); } catch (e) { console.error(e); } };
  return { show() { if (live.downloads) draw(); else return pull(); }, live(kind) { if (kind === 'downloads') draw(); else if (kind === 'status' && !live.downloads) pull(); } };
} };
