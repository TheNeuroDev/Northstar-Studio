// Northstar's frame: Status (what is loaded, free the graphics card, today's cost) and Activity (what is being made, what waits,
// features being installed, downloads, what went wrong), each a button in the top bar on every page. Map: AGENTS.md "Code map".
import { $, el, icon, button, get, sheet, cash, come, leave, word, motion, arrows, store, IN } from 'kit';
import { live } from 'live';
import { say, question } from 'say';
import { moves } from 'look';

let to = { go: () => {}, act: () => {} };
const WHAT = { img_gen: 'Image', vid_gen: 'Video', upscale: 'Upscale', voice: 'Speech', music: 'Music', clip: 'Clips', cad: '3D model', mesh: '3D model' };
const what = j => j.mode === 'edit' ? 'Image edit' : WHAT[j.kind] || 'Job';
const ENGINE = { image: 'Studio', llm: 'Chat', code: 'Code', voice: 'Voice', music: 'Music', talk: 'Voice chat', freefall: 'Voice Control' };
const bad = e => say(e.status ? e.message : 'No response from the computer. Nothing was changed.', { kind: 'error', details: e.message });

/* ---------------- Status ---------------- */
// One truth for the dot, the words beside it and the window: from what your computer says, never a guess.
// downs: the downloads that are under way, feats: the features that are being installed.
export function stand(st, up, downs = [], feats = []) {
  if (up === false) return ['offline', 'Offline', 'No connection to the computer'];
  if (!st) return ['unknown', 'Connecting', 'Connecting to the computer'];
  const sw = st.switching, loads = sw && !['done', 'error'].includes(sw.stage), on = st.engine && st.engine !== 'off', name = ENGINE[st.engine] || 'A model';
  if (loads) return sw.engine === 'stop' ? ['busy', 'Freeing', 'Freeing the graphics card'] : ['busy', 'Loading', `Loading ${ENGINE[sw.engine] || 'a model'}`];
  if (st.answering) return ['busy', 'Answering', `${name} is generating a response`];
  const now = (st.running || []).find(j => j.state !== 'waiting');
  if (now) return ['busy', 'Working', `Running: ${what(now).toLowerCase()}`];
  if (st.busy && !(st.running || []).length) return ['busy', 'Working', 'A job is running'];
  if (on && !st.ready) return ['busy', 'Starting', `${name} is starting`];
  if (sw && sw.stage === 'error') return ['trouble', 'Load failed', `${ENGINE[sw.engine] || 'The model'} failed to load`];
  if (on) return ['ready', 'Ready', `${name} is loaded and ready`];
  if (feats.length) return ['busy', 'Installing', `Installing ${(feats.find(f => f.state === 'running') || feats[0]).name}`];
  if (downs.length) return ['busy', 'Downloading', `Downloading ${downs[0].name || 'a model'}${downs.length > 1 ? ` and ${downs.length - 1} more` : ''}`];
  return ['idle', 'Idle', 'No model is loaded. The graphics card is free'];
}
// Clips and 3D models can't go back into the line: whoever takes the graphics card from them ends them for good. What would be lost, in words.
const GONE = { update: 'the update of a component', clip: 'the current clips', mesh: 'the current 3D model', cad: 'the current 3D model' };
const lost = () => { const st = live.status || {}, h = st.queue && (st.holds || [])[0]; return h ? GONE[h] || 'the work of another program' : ''; };
const GB = b => (b / 2 ** 30).toFixed(b >= 10 * 2 ** 30 ? 0 : 1);
const status = sheet('status', 'Status', 'side');
function drawStatus() {
  const st = live.status, [state, short, line] = stand(st, live.up, lists().down.filter(d => d.state !== 'paused'), features().filter(f => f.state !== 'failed' && !f.goes)), b = $('#statusBtn');
  b.dataset.state = state; word($('#statusText'), short); b.setAttribute('aria-label', 'Status: ' + line); b.title = line;
  if (!status.d.open) return;
  const top = row(el('div', 'stand'), 'stand'); top.dataset.state = state; top.append(el('i', 'dot'), el('b', null, line));
  const list = [top];
  if (st && live.up) {
    const model = st.engine === 'image' ? st.profile_label : st.engine === 'code' ? st.code_model : st.engine === 'llm' ? st.chat_model : '';
    if (model && st.engine !== 'off') list.push(fact('Model', model));
    if (st.switching && st.switching.stage === 'error') list.push(row(el('p', 'note', st.switching.error || ''), 'why'));
    if (st.memory && st.memory.total) { const f = fact('Graphics memory', `${GB(st.memory.used)} of ${GB(st.memory.total)} GB`), m = el('div', 'meter'), i = el('i'); i.style.width = Math.min(100, st.memory.used / st.memory.total * 100) + '%'; m.append(i); f.append(m); list.push(f); }
    if (st.engine !== 'off' || st.llm) list.push(row(button('btn wide', 'Free the graphics card', free, '<path d="M12 3v8"/><path d="M6.4 6.6a8 8 0 1011.2 0"/>'), 'free'));
    if (st.cost) list.push(energy(st.cost));
  }
  keep(status.body, list);
}
// What the graphics card used, for the period you choose: today, this week (since Monday), this month or all of it. It stays one and the same
// while the rest of this window is drawn anew. The numbers are those of Settings > Power and cost; a computer that doesn't have them yet shows today.
const PERIODS = [['today', 'Today'], ['week', 'This week'], ['month', 'This month'], ['all', 'All time']];
let use = null;
function energy(cost) {
  if (!use) {
    use = row(el('div', 'use'), 'cost'); const name = el('b'), about = el('small'), pick = el('div', 'choice-row'), more = button('row', 'Power and cost', () => { status.close(); to.act('cost'); }); let p = null, at = -1e9, is = store.get('period', 'today');
    more.append(chev()); pick.setAttribute('role', 'group'); pick.setAttribute('aria-label', 'Period'); name.setAttribute('role', 'status'); pick.hidden = true;
    for (const [k, l] of PERIODS) { const b = button('', l, () => { is = k; store.set('period', k); use.set(); }); b.dataset.k = k; b.dataset.key = 'use-' + k; pick.append(b); } arrows(pick, () => [...pick.children]);
    use.append(name, about, pick, more);
    use.set = (c = use.cost) => {
      use.cost = c; const all = c.count === 'all', k = p ? is : 'today', wh = p && Object.entries(p.sums[k] || {}).reduce((n, [kind, wh]) => n + (kind !== 'idle' || all ? wh : 0), 0);
      name.textContent = `${PERIODS.find(x => x[0] === k)[1]}: ${k === 'today' || !p ? cash((all ? c.all_c : c.today_c) / 100, c.currency) : cash(wh / 1000 * p.price, p.currency)}`;
      const first = p && { week: 'since Monday', month: 'since the 1st', all: p.since && 'since ' + new Date(p.since + 'T12:00').toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric' }) }[k];
      about.textContent = p ? `${(wh / 1000).toLocaleString(undefined, { maximumFractionDigits: wh < 1000 ? 3 : 1 })} kWh${first ? ', ' + first : ''}` : all ? 'While Northstar was open' : 'During work';
      for (const b of pick.children) b.setAttribute('aria-pressed', b.dataset.k === k); pick.hidden = !p;
    };
    use.look = async () => { if (performance.now() - at < 30000) return; at = performance.now(); try { const v = await get('/api/v1/manage/power'); if (v && v.sums && v.sums.all) { p = v; use.set(); } } catch { /* without Settings' numbers it shows today */ } };
  }
  use.set(cost); use.look(); return use;
}
const chev = () => icon('<path d="M9 6l6 6-6 6"/>');
function fact(name, value) { const f = row(el('div', 'fact'), name); f.append(el('span', null, name), el('b', null, value)); return f; }
async function free() {
  try {
    try { await get('/gw/unload', { body: { force: false } }); }
    catch (e) {
      if (e.status !== 409) throw e;
      if (!await question('Stop all running work?', !(live.status || {}).queue ? 'The graphics card is in use. The current job and response are cancelled and cannot be resumed.' : lost() ? `This cancels ${lost()}, which cannot be resumed. A response in progress also ends.` : 'The graphics card is in use. The current job returns to the queue. A response in progress ends.', 'Stop and free', 'Cancel', { danger: true })) return;
      await get('/gw/unload', { body: { force: true } });
    }
    live.soon();
  } catch (e) { bad(e); }
}
// Draws a list anew without losing the place of somebody who is on it with the keyboard. A row (it has a name: row) that stood there
// before slides to its new place, a new one comes, and one that is gone leaves.
function row(e, k) { e.dataset.row = k; return e; }
function keep(box, nodes) {
  const rows = () => [...box.querySelectorAll('[data-row]:not(.gone)')], was = new Map(rows().map(r => [r.dataset.row, [r, r.getBoundingClientRect()]])), top = box.getBoundingClientRect();
  draws(box, nodes); if (!was.size || motion() === 'off') return;
  for (const r of rows()) {
    const old = was.get(r.dataset.row); was.delete(r.dataset.row);
    if (!old) come(r, { from: 'scale(.94)' }); else if (motion() === 'full') { const d = old[1].top - r.getBoundingClientRect().top; if (Math.abs(d) > 1) r.animate({ transform: [`translateY(${d}px)`, 'none'] }, { duration: 260, easing: IN }); }
  }
  for (const [r, at] of was.values()) { Object.assign(r.style, { position: 'absolute', left: at.left - top.left + 'px', top: at.top - top.top + box.scrollTop + 'px', width: at.width + 'px' }); r.classList.add('gone'); r.inert = true; box.append(r); leave(r, () => r.remove(), { from: 'scale(.94)' }); }
}
function draws(box, nodes) {
  const all = () => [...box.querySelectorAll('button')], at = all().indexOf(document.activeElement), key = document.activeElement && document.activeElement.dataset.key;
  box.replaceChildren(...nodes);
  if (at >= 0) (key && all().find(b => b.dataset.key === key) || all()[Math.min(at, all().length - 1)] || box.closest('dialog').querySelector('button')).focus();
}

/* ---------------- Activity ---------------- */
const act = sheet('activity', 'Activity', 'side');
const seen = new Set(), first = new Set();   // what you have seen of what is ready. Not by time: two clocks may differ
const see = l => { for (const x of [...l.done, ...l.downDone, ...l.featDone]) seen.add(x.id); };
// How far a job is, 0 to 1, by the steps that its engine has counted, or null when it doesn't say (then the bar moves without a number).
export function far(j) {
  const p = j.progress && (j.progress.progress || j.progress); if (!p || typeof p !== 'object') return null;
  return p.stage === 'sampling' && p.total ? Math.min(1, (p.completed || 0) / p.total) : null;
}
// The features that are being installed or removed, wait for it, or failed: from Settings (parts.rs), or from today's gateway while that isn't
// switched on. This is the one place that shows them, next to their own row in Settings: no bar comes into the page by itself.
const FEATURE = { llm: 'Chat', code: 'Code', image: 'Image and video', voice: 'Voice', music: 'Music', clip: 'Clip', cad: '3D models' };
function features() {
  const mine = live.manage && live.manage.parts, l = mine || ((live.status && live.status.install) || {}).parts || [];
  return l.filter(p => p.state !== 'off').map(p => ({ ...p, id: 'f_' + p.key, name: FEATURE[p.key] || p.label || 'A feature', goes: p.text === 'removing it', at: mine ? '/api/v1/manage/parts' : '/gw/install', line: p.line || p.again === 'line' }));
}
// What was being installed while this page is open and is now there. The computer keeps no list of that.
let went = new Map(), came = [];
function follow() {
  const l = features(), is = new Map(l.map(f => [f.id, f]));
  for (const f of went.values()) if (f.state === 'running' && !f.goes && !is.has(f.id)) came.unshift({ ...f, state: 'done', id: `${f.id} ${Date.now()}` });
  came = came.filter(f => !l.some(x => x.key === f.key)); went = is;
}
export function lists() {
  const line = live.jobs.jobs || [], known = new Set(line.map(j => j.id));
  const old = ((live.status && live.status.running) || []).filter(j => !known.has(j.id) && !(j.id || '').startsWith('j_')).map(j => ({ ...j, state: j.state || 'running', old: true }));
  const all = [...line, ...old], down = (live.downloads && live.downloads.list) || [];
  const feats = features();
  return {
    feats: feats.filter(f => f.state !== 'failed'), featBad: feats.filter(f => f.state === 'failed'), featDone: came,
    now: all.filter(j => j.state !== 'waiting'), wait: all.filter(j => j.state === 'waiting'), stopped: live.jobs.stopped,
    failed: (live.jobs.ended || []).filter(j => j.state === 'failed'), done: (live.jobs.ended || []).filter(j => j.state === 'done'),
    down: down.filter(d => !['done', 'stopped', 'failed'].includes(d.state)), downBad: down.filter(d => d.state === 'failed'), downDone: down.filter(d => d.state === 'done'),
  };
}
function drawActivity() {
  const l = lists(); if (act.d.open) see(l);   // the list is before you
  const moving = l.down.filter(d => d.state !== 'paused'), inst = l.feats.find(f => f.state === 'running'), b = $('#actBtn'), ring = $('#ring');
  // The ring: the job that is being made, else the downloads together, else the feature that is being installed. It turns when nobody can say how far it is.
  const f = l.now.length ? far(l.now[0]) : moving.some(d => d.bytes) ? moving.reduce((n, d) => n + (d.have || 0), 0) / moving.reduce((n, d) => n + (d.bytes || 0), 0) : !moving.length && inst && inst.total ? Math.min(1, inst.done / inst.total) : null;
  const on = l.now.length + moving.length + l.feats.length > 0, wrong = l.failed.length + l.downBad.length + l.featBad.length, news = [...l.done, ...l.downDone, ...l.featDone].filter(x => !seen.has(x.id)).length;
  b.dataset.state = on ? (f == null ? 'turns' : 'fills') : 'rests'; ring.style.strokeDasharray = `${Math.round((f == null ? .28 : Math.max(.03, f)) * 100)} 100`;
  const count = $('#actCount'), counts = !!(wrong || l.wait.length || news);
  if (counts) { if (count.hidden || count.inert) { count.hidden = count.inert = false; come(count, { from: 'scale(.3)' }); } } else if (!count.hidden && !count.inert) { count.inert = true; leave(count, () => { count.hidden = true; count.inert = false; }); }
  if (counts) count.className = 'count' + (wrong ? ' wrong' : !l.wait.length && news ? ' news' : '');
  if (counts) count.textContent = wrong ? '!' : l.wait.length || news;
  const words = [on && `${l.now.length ? what(l.now[0]) : moving.length ? 'Download' : `${(inst || l.feats[0]).goes ? 'Removing' : 'Installing'} ${(inst || l.feats[0]).name}`}${l.now.length || moving.length ? ' under way' : ''}${f == null ? '' : `, ${Math.round(f * 100)} percent`}`, l.wait.length && `${l.wait.length} waiting`, wrong && `${wrong} failed`, news && `${news} completed`].filter(Boolean).join(', ');
  b.setAttribute('aria-label', 'Activity' + (words ? ': ' + words : '')); b.title = words || 'Activity';
  if (act.d.open) keep(act.body, draw(l));
}
function draw(l) {
  const out = [], group = (name, rows, end) => { if (!rows.length) return; const s = el('section'), h = row(el('div', 'group-head'), 'group ' + name.split(',')[0]); h.append(el('h3', null, name)); if (end) h.append(end); s.append(h, ...rows); out.push(s); };
  if (l.stopped && l.wait.length) { const s = row(el('div', 'stand'), 'stopped'); s.append(el('b', null, 'The queue is paused.'), button('small main', 'Resume', () => press('/api/v1/jobs/go-on'))); out.push(s); }
  group('Running', l.now.map(job));
  group(l.wait.length > 1 ? `Queue, ${l.wait.length} waiting` : 'Queue', l.wait.map(job));
  group('Features', [...l.feats, ...l.featBad, ...l.featDone].map(feature), l.featDone.length ? button('small', 'Clear installed', () => { came = []; drawActivity(); }) : null);
  group('Downloads', [...l.down, ...l.downBad, ...l.downDone].map(download), l.downDone.length ? button('small', 'Clear finished', () => press('/api/v1/downloads/clear')) : null);
  group('Failed', l.failed.map(job), button('small', 'Clear', () => press('/api/v1/jobs/clear')));
  group('Completed', l.done.slice(0, 6).map(job));
  if (!out.length) out.push(row(el('p', 'empty', 'No jobs, downloads or installations. They appear here and continue when this page is closed.'), 'empty'));
  const p = row(button('row', 'Phone notifications', () => { act.close(); to.act('pings'); }, '<path d="M6 9a6 6 0 0112 0c0 5 2 6.5 2 6.5H4S6 14 6 9z"/><path d="M10 19a2 2 0 004 0"/>'), 'pings'); p.append(chev()); out.push(p);
  return out;
}
async function press(url, body = {}) { try { await get(url, { body }); live.soon(); } catch (e) { if (e.status !== 404) bad(e); live.soon(); } }
const cross = '<path d="M6 6l12 12M18 6L6 18"/>';
function key(b, k) { b.dataset.key = k; return b; }
function sign(name, k, run, d) { const b = key(button('ib', '', run, d), k); b.setAttribute('aria-label', name); b.title = name; return b; }
// Two rows have the same buttons, so each says whose it is.
function named(row, of) { for (const b of row.querySelectorAll('button')) b.setAttribute('aria-label', `${b.getAttribute('aria-label') || b.textContent}: ${of}`); return row; }
const long = s => s < 50 ? 'less than a minute' : s < 5400 ? `about ${Math.round(s / 60) || 1} minute${Math.round(s / 60) > 1 ? 's' : ''}` : `about ${Math.round(s / 3600)} hours`;
function job(j) {
  const r = row(el('div', 'job'), 'job ' + j.id), t = el('div', 'job-t'), title = j.title || (j.body && j.body.prompt) || '';
  const f = far(j), left = f != null && j.progress.left, stage = (j.progress?.progress || j.progress)?.stage;   // left: what the program measured on this very job (engines/work.rs), never worked out here
  const line = { waiting: 'Queued', loading: 'Loading the model', running: f == null ? (typeof j.progress?.text === 'string' && j.progress.text) || { vae_decode: 'Decoding', encoding: 'Encoding' }[stage] || 'In progress' : `${Math.round(f * 100)}%${left > 0 ? ', ' + long(left) + ' left' : ''}`, saving: 'Saving', done: 'Completed', failed: j.why || 'No reason was reported.', stopped: 'Stopped' }[j.state] || '';
  t.append(el('b', null, what(j) + (j.agent ? ', for Code' : '')), ...(title ? [el('span', 'job-of', title)] : []), el('small', null, line));
  if (['running', 'loading', 'saving'].includes(j.state)) t.append(bar(j.state === 'saving' ? 1 : j.state === 'loading' ? null : f));
  r.append(t);
  const at = '/api/v1/jobs/' + encodeURIComponent(j.id);
  if (j.state === 'waiting' && !j.old) r.append(key(button('small', 'Run now', async () => { if (!lost() || await question('Run this job now?', `This cancels ${lost()}, which cannot be resumed.`, 'Run now', 'Cancel', { danger: true })) press(at + '/now'); }), 'now' + j.id));
  if (['waiting', 'running', 'loading'].includes(j.state)) r.append(sign(j.state === 'waiting' ? 'Remove from the queue' : 'Stop', 'stop' + j.id, async () => { if (j.state === 'waiting' || !GONE[j.kind] || await question(`Stop ${GONE[j.kind]}?`, 'Its progress is lost.', 'Stop', 'Cancel', { danger: true })) j.old ? stopOld(j) : press(at + '/stop'); }, cross));
  if (j.state === 'failed' && !j.old) r.append(key(button('small', 'Try again', () => press(at + '/again')), 'again' + j.id));
  if (j.state === 'done') r.append(key(button('small', 'Show', () => { act.close(); to.go('gallery'); }), 'show' + j.id));
  return named(r, what(j) + (title ? ', ' + title.slice(0, 80) : ''));
}
// Made by today's gateway, which has an address per kind.
const stopOld = j => j.kind.endsWith('_gen') ? press(`/sdcpp/v1/jobs/${encodeURIComponent(j.id)}/cancel`) : press(j.kind === 'clip' ? '/gw/clip/cancel' : j.kind === 'cad' ? '/gw/cad/cancel' : '/gw/task/cancel', { task: j.id });
function bar(f) { const b = el('div', 'meter' + (f == null ? ' turns' : '')), i = el('i'); b.setAttribute('aria-hidden', 'true');   // the words beside it say it
  if (f != null) i.style.width = Math.round(f * 100) + '%'; b.append(i); return b; }
function download(d) {
  const r = row(el('div', 'job'), 'down ' + d.id), t = el('div', 'job-t'), f = d.bytes ? (d.have || 0) / d.bytes : null, at = '/api/v1/downloads/' + encodeURIComponent(d.id), can = d.can || [];
  const size = d.bytes ? `${GB(d.have || 0)} of ${GB(d.bytes)} GB` : '';
  const line = d.trying ? `${d.trying.why} Retries automatically.` : { waiting: 'Queued', looking: 'Checking the size', getting: [size, d.speed && `${(d.speed / 2 ** 20).toFixed(1)} MB/s`, d.left && long(d.left) + ' left'].filter(Boolean).join(', '), checking: 'Verifying the download', finishing: 'Installing', done: 'Ready', paused: 'Paused' + (size ? ', ' + size : ''), failed: d.why || 'No reason was reported.' }[d.state] || '';
  t.append(el('b', null, d.name || 'Download'), el('small', null, line));
  if (['getting', 'looking', 'checking', 'finishing', 'paused'].includes(d.state)) t.append(bar(d.state === 'looking' ? null : ['checking', 'finishing'].includes(d.state) ? 1 : f));
  r.append(t);
  if (can.includes('pause')) r.append(sign('Pause', 'pause' + d.id, () => press(at + '/pause'), '<path d="M9 6v12M15 6v12"/>'));
  if (can.includes('go-on')) r.append(key(button('small', d.state === 'failed' ? 'Try again' : 'Resume', () => press(at + '/go-on')), 'on' + d.id));
  if (can.includes('stop')) r.append(sign('Cancel and delete the partial file', 'stop' + d.id, async () => { if (await question('Cancel this download?', 'The partial file is deleted.', 'Cancel download', 'Keep downloading', { danger: true })) press(at + '/stop'); }, cross));
  else if (can.includes('clear')) r.append(sign('Remove from the list', 'clear' + d.id, () => press(at + '/clear'), cross));
  return named(r, d.name || 'Download');
}

const some = n => n >= 2 ** 30 ? GB(n) + ' GB' : Math.round(n / 2 ** 20) + ' MB';
function feature(f) {
  const r = row(el('div', 'job'), 'feat ' + f.id), t = el('div', 'job-t'), bad = f.state === 'failed', step = (f.text || '').replace(/^./, c => c.toUpperCase());
  const line = bad ? `${f.error || 'Installation failed.'}${f.line && f.at !== '/gw/install' ? ' Administrator rights are required: run the install line again on the PC itself.' : ''}` : f.state === 'done' ? 'Installed' : f.goes ? 'Removing' : f.state === 'waiting' ? 'Queued'
    : [step || 'Installing', f.total ? `${some(f.done)} of ${some(f.total)}` : f.done ? `${some(f.done)} downloaded` : ''].filter(Boolean).join(', ');
  t.append(el('b', null, f.name), el('small', null, line)); if (f.state === 'running') t.append(bar(f.total ? Math.min(1, f.done / f.total) : null)); r.append(t);
  if (bad && f.again && !f.line) r.append(key(button('small', 'Try again', () => press(f.at, { key: f.key, do: 'add' })), 'again' + f.id));
  if (f.state === 'waiting' || bad && !f.goes) r.append(sign(bad ? 'Remove from the list' : 'Skip this feature', 'skip' + f.id, () => press(f.at, { key: f.key, do: 'skip' }), cross));
  return named(r, f.name);
}

/* ---------------- into the line ---------------- */
// The button you pressed flies to Activity as a small copy, and Activity lights up in your color. With less motion only the light.
export function fly(from, words) {
  const b = $('#actBtn'), light = () => { b.classList.remove('lit'); void b.offsetWidth; b.classList.add('lit'); setTimeout(() => b.classList.remove('lit'), 1200); };
  if (!from || !moves()) return light();
  const page = $('#old').getBoundingClientRect(), k = page.width / ($('#old').clientWidth || page.width), to = b.getBoundingClientRect(), c = el('div', 'fly', words);
  const x = page.left + from.left * k, y = page.top + from.top * k, w = from.width * k, h = from.height * k;
  Object.assign(c.style, { left: x + 'px', top: y + 'px', width: w + 'px', height: h + 'px' }); document.body.append(c);
  const dx = to.left + to.width / 2 - x - w / 2, dy = to.top + to.height / 2 - y - h / 2;
  c.animate([{ transform: 'none', opacity: 1 }, { transform: `translate(${dx * .35}px, ${dy * .55 - 24}px) scale(.6)`, opacity: .95, offset: .5 }, { transform: `translate(${dx}px, ${dy}px) scale(${Math.min(.12, 26 / w)}, ${Math.min(.5, 26 / h)})`, opacity: .4 }], { duration: 620, easing: 'cubic-bezier(.45,.05,.3,1)' })
    .finished.catch(() => {}).then(() => { c.remove(); light(); });
}

export function start(how) {
  to = how;
  $('#statusBtn').onclick = () => { status.open(); drawStatus(); };
  $('#actBtn').onclick = () => { act.open(); drawActivity(); };
  act.d.addEventListener('close', drawActivity);
  live.on(kind => { if (kind === 'status' || kind === 'manage') follow(); if (!first.has(kind)) { first.add(kind); see(lists()); } drawStatus(); drawActivity(); });   // what was ready before this page opened is no news
  drawStatus(); drawActivity();
}
