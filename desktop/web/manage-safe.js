// Settings > Backup: an encrypted backup on another drive, what is in it, new ones by themselves, restoring from one, and the recovery code
// that opens it. The code is only in the one card that shows it: it is in no message, no store and no news, and gone from the page when that
// card closes. Program: engine-room\src\manage\safe.rs (chats, memory, settings) and kept.rs (everything large). Map: AGENTS.md "Code map".
import { el, button } from 'kit';
import { say } from 'say';
import { live } from 'live';
import { D, size, many, dot, words, row, list, twice, bar, note, wrong, ask, post, there, gap } from 'manage-kit';
import { day, stage, acts, card, field, came, tick, ended, list as items } from 'manage-move';
import { choice } from 'manage-power';
import { who } from 'manage-login';

const DRIVE = '<rect x="3.5" y="7" width="17" height="10" rx="2"/><path d="M16.5 12h.01M7 12h5"/>', KEY = '<circle cx="8" cy="12" r="4"/><path d="M12 12h8.5M17.5 12v3.5"/>';
const date = t => t ? new Date(t).toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric' }) : '';
// "recovery code K7QF, created Dec 31": which one. A code from before there were names is told by its day alone.
const paper = c => ['recovery code', c.name, c.code && `${c.name ? ', ' : ''}created ${date(c.code)}`].filter(Boolean).join(' ').replace(' ,', ',');
// Since when every file of a backup was read again and was good. Nothing is called verified that wasn't.
const sure = (checked, at) => !checked ? 'Not all files could be verified.' : date(checked) === date(at) ? 'Verified.' : `All files verified since ${date(checked)}.`;
const DAYS = { day: 'Every day', week: 'Every week', month: 'Every month' }, CODE = 'A recovery code is required first.';
const ABOUT = {   // what has to be known before it is picked
  code: 'Includes keys stored in project files. Excludes generated folders such as node_modules and .venv.', models: 'Copied unencrypted, with a checksum for each file.',
  engines: 'Built for this GPU type and Engine folder. On other hardware, install the engines in Features.',
};

export default { id: 'safe', title: 'Backup', make(body, m, sec) {
  if (!m.info.own) { sec.show(false); return {}; }
  const here = m.info.here, none = gap(body, 'Your backups');
  let g = null, p = null, job = null, on = false, busy = false, more = [], opening = null, picking = '', heard = 0, asked = 0, again = 0;   // picking: a destination, for 'now' or for 'auto'. heard: news of a running job, which is newer than an answer that was on its way
  let secret = null, step = '';   // the code, as long as its card is open
  const codes = el('div', 'mv-stage'), make = el('div', 'mv-stage'), back = el('div', 'mv-stage'), sc = stage(codes), sm = stage(make), sb = stage(back);
  const press = async (b, f) => { b.disabled = true; try { await f(); } catch (e) { wrong(e); } b.disabled = false; };
  const send = (what, o) => post('safe/' + what, o, { ms: 60000 }), close = () => send('close').then(load);
  const has = () => g.recovery.is === 'checked', to = () => g.auto.to || g.last && g.last.to || '', drives = () => { const l = p ? p.places : []; return l.concat(more.filter(x => !l.some(y => y.path === x.path))); };
  const called = path => (drives().find(x => x.path === path) || {}).name || g.auto.to === path && g.auto.label || g.last && g.last.to === path && g.last.label || path;

  const told = el('div', 'sf-told'), main = el('div', 'card'), kept = el('div', 'mg-body'), copies = el('div', 'card'), rows = list(copies, c => c.path, copyRow), what = el('div', 'card'), total = el('p', 'note');
  kept.append(el('h3', null, 'Restore points'), copies); total.setAttribute('role', 'status');
  if (m.setup) body.append(codes); else body.append(note('Backups on another drive. Personal data is encrypted, and is restored with the recovery code that was valid when the backup was made.'), told, main, make, back, el('h3', null, 'Recovery code'), codes, el('h3', null, 'Backup contents'), what, total);

  /* ---------------- the last one, and "Auto Backup" ---------------- */
  const last = row({ name: 'Last backup' }), now = button('small main', 'Back up now', () => press(now, () => here ? pick('now') : copyTo('')));
  const auto = row({ name: 'Auto Backup' }), change = button('small', 'Change', () => pick('auto')), sw = el('button', 'sf-switch'), state = el('p', 'note'), stopIt = button('small', 'Stop', () => press(stopIt, () => send('stop')));
  const often = choice('Frequency', Object.entries(DAYS), k => set({ every: k })), how = el('div', 'sf-fresh');
  const set = async o => { g = await send('auto', { on: g.auto.on, every: g.auto.every, to: g.auto.to, ...o }); draw(); };
  const pick = async k => { picking = k; draw(); await places(); };
  last.press(now); change.setAttribute('aria-label', 'Change the destination of Auto Backup'); sw.type = 'button'; sw.append(el('i', 'switch')); sw.setAttribute('role', 'switch'); sw.setAttribute('aria-label', 'Auto Backup'); state.setAttribute('role', 'status'); stopIt.hidden = true;
  sw.onclick = () => press(sw, async () => {
    if (g.auto.on) return set({ on: false }); if (!has()) return say(CODE, { kind: 'error' });
    if (g.auto.to) return set({ on: true }); await pick('auto');
  });
  auto.press(change, sw); for (const r of [last, auto]) r.row.classList.add('wide'); how.append(often, state, stopIt); main.append(last.row, auto.row);
  if (!here) { sw.disabled = true; for (const b of often.querySelectorAll('button')) b.disabled = true; }
  function drawMain() {
    const l = g.last, a = g.auto, mine = !!job && job.alone && job.state === 'running';
    last.say('note', !l ? here ? 'No backup yet' : 'The first backup must be made on this PC. Later ones can be started remotely.' : `${day(l.at)}, on ${l.label || l.place}. ${l.half ? `Incomplete. Not backed up: ${(l.half.kinds || []).join(', ')}. ${l.half.why || ''}`.trim() : sure(l.checked, l.at)}${l.older ? ` Opens with the previous ${paper(l)}; the next backup opens with the current one.` : ''}`);
    now.disabled = !has() || !!picking || !!(job && job.state === 'running') || (!here && !to());
    // The destination is all that is said. That it can't be reached only when that is so.
    auto.say('note', a.to ? dot(called(a.to), a.away && 'Drive not connected') : ''); change.hidden = !here || !a.to; sw.setAttribute('aria-checked', a.on); often.set(a.every); there(how, a.on, () => auto.row.after(how));
    words(state, mine ? 'Backup in progress.' : a.why && !(a.away && /not connected/.test(a.why)) ? a.why : a.next > Date.now() ? `Next backup: ${day(a.next)}, or when Northstar next opens.` : a.away ? 'The next backup starts when the drive is connected.' : 'Next backup starts shortly.'); stopIt.hidden = !mine;
  }

  /* ---------------- what is in it ---------------- */
  // pick: true, false, or the ones that were chosen. What is picked counts at once, and the program is told one after the other.
  const ticks = new Map(); let wants = null, tell = Promise.resolve(), open_ = new Set();
  const kinds = () => g.contents.kinds, chosen = k => { const w = wants[k.key], l = k.items; return w === true ? k.bytes : !w || !l ? 0 : l.filter(x => w.includes(x.id)).reduce((n, x) => n + x.bytes, 0); };
  const sum = () => kinds().reduce((n, k) => n + chosen(k), 0);
  const save = () => { drawWhat(); const w = JSON.parse(JSON.stringify(wants)); tell = tell.then(async () => { try { const s = await send('pick', { pick: w }); g.contents.pick = s.contents.pick; } catch (e) { wants = null; wrong(e); } drawWhat(); }); };
  function whatRow(k) {
    const box = el('div'), t = tick(k.name, '', '', false, v => { wants[k.key] = v; save(); }), sub = el('div', 'mv-more'), b = button('small', 'Select individually', () => { if (!open_.delete(k.key)) open_.add(k.key); drawWhat(); }), l = el('div'), one = new Map(); b.setAttribute('aria-expanded', 'false'); sub.append(b); box.append(t.row);
    return { row: box, set(k) {
      const w = wants[k.key], all = w === true, some = Array.isArray(w) && w.length > 0, can = (k.items || []).length > 1 && (all || some), shown = can && open_.has(k.key);
      t.set(all || some); t.row.disabled = !here || !k.n; t.say(!k.n ? 'None' : some ? `${w.length} of ${k.items.length} selected` : ABOUT[k.key] || (k.key === kinds()[0].key ? `The last ${g.contents.keeps.small} automatic backups of these are kept. Everything else is kept once.` : ''), k.n ? size(some ? chosen(k) : k.bytes) : '');
      there(sub, can && here, () => box.append(sub)); b.setAttribute('aria-expanded', shown); there(l, shown, () => sub.append(l));
      for (const x of k.items || []) { let r = one.get(x.id); if (!r) { one.set(x.id, r = tick(x.name, '', size(x.bytes), false, v => { const had = wants[k.key] === true ? k.items.map(i => i.id) : wants[k.key] || [], next = v ? had.concat(x.id) : had.filter(i => i !== x.id); wants[k.key] = next.length === k.items.length ? true : next.length ? next : false; save(); })); l.append(r.row); } r.set(all || some && w.includes(x.id)); }
    } };
  }
  const every = tick('Everything', '', '', false, v => { for (const k of kinds()) wants[k.key] = v; save(); }), wait = row({ name: 'Calculating size' }), whats = list(what, k => k.key, k => ticks.get(k.key) || (ticks.set(k.key, k.key === 'all' ? { row: every.row } : whatRow(k)), ticks.get(k.key)));
  function drawWhat() {
    const l = g && kinds(); if (!g) return; if (!l.length) { if (!wait.row.isConnected && !what.children.length) what.append(wait.row); return; } wait.row.remove();
    wants = wants || Object.fromEntries(l.map(k => [k.key, g.contents.pick[k.key] ?? true]));
    whats.set([{ key: 'all' }, ...l]); const full = l.filter(k => k.n); every.set(full.length && full.every(k => wants[k.key] === true)); every.row.disabled = !here; every.say('', size(l.reduce((n, k) => n + k.bytes, 0)));
    const n = sum(), d = drives().find(x => x.path === to()), tight = d && n > d.free && !(d.files || []).some(f => f.ours);
    words(total, !l.some(k => wants[k.key]) ? 'Nothing is selected, so no backup can be made.' : dot(`Selected: ${size(n)}`, d && (tight ? `insufficient space: ${size(d.free)} available on ${d.name}. Reduce the selection or choose another destination` : `${size(d.free)} available on ${d.name}`))); total.classList.toggle('mv-bad', !!tight);
  }

  /* ---------------- the code ---------------- */
  // Nothing of it stays: not in what shows, not in a field, not here.
  function forget() { codes.querySelectorAll('.sf-code b').forEach(b => { b.textContent = ''; }); codes.querySelectorAll('input').forEach(i => { i.value = ''; }); secret = null; step = ''; }
  const leaveCode = async () => { codes.querySelectorAll('input').forEach(i => { i.value = ''; }); secret = null; step = ''; draw(); await load(); };
  const MAKES = 'A recovery code opens your backups and can turn the sign-in off on this PC.';
  function codeRow() {
    const r = row({ d: KEY, name: 'Recovery code' }), b = button('small', 'Create recovery code', () => press(b, () => who({ title: 'Create a recovery code', about: MAKES, go: 'Continue', async run(proof) { const s = await send('code', proof ? { proof } : {}); if (!on) return; secret = s; step = 'show'; draw(); } }))), c = el('div', 'card'); r.row.classList.add('wide'); r.press(...(here ? [b] : [])); c.append(r.row);
    return { node: c, set() {
      const q = g.recovery, is = has(); words(b.lastChild, is ? 'Create new code' : 'Create recovery code'); b.classList.toggle('main', !is);
      r.say('name', is ? q.name ? `Code ${q.name}` : 'Recovery code created' : 'No recovery code');
      r.say('note', is ? `Created ${date(q.made)}. ${q.name ? `${q.name} is the name of the code, not the code itself.` : 'Each backup shows the date of the code that opens it.'}` : q.is === 'unchecked' ? 'The last code was not confirmed and is not active. Create a new one.' : here ? 'Opens backups, and restores access to your chats if Windows is reset.' : 'A code can be created only on this PC.');
    } };
  }
  function codeShow() {
    const box = el('div', 'sf-code'), name = el('p', 'sf-name'), old = el('p', 'note'), got = el('p', 'note'), c = el('div'), q = g.recovery, was = q.name ? ' ' + q.name : '';
    box.append(...secret.code.split('-').map(t => el('b', null, t))); name.append('Name: ', el('b', null, secret.name), `. PC: ${secret.computer}.`); got.setAttribute('role', 'status');
    old.textContent = has() ? `The previous code${was} stays active until the new one is confirmed. Existing backups always open with the previous code: keep it as long as those backups. If someone else may know it, delete them: a new code does not lock them again, and with a copy of an old backup the previous code can also open later ones.` : ''; old.hidden = !old.textContent;
    const cp = button('btn', 'Copy', async () => { let ok = true; try { await navigator.clipboard.writeText(secret.code); } catch { ok = false; getSelection().selectAllChildren(box); } words(got, ok ? 'Copied. Other applications can read the clipboard: replace its content after pasting.' : 'Selected: copy it with Ctrl+C.'); }, D.copy);
    const next = button('btn main', 'I saved the code', () => { step = 'type'; draw(); }), x = button('btn', 'Cancel', () => press(x, leaveCode));
    c.append(box); return { node: card(el('b', null, 'Save this code'), note('Note the code name and the PC. The code is shown once and cannot be recovered. Store it outside this PC.'), c, name, old, acts(next, cp, x), got) };
  }
  function codeType() {
    const f = field(`Recovery code ${secret.name}`, 'text', { autocomplete: 'off', spellcheck: false, autocapitalize: 'characters', maxLength: 80 }), bad = el('small', 'mv-bad'), x = button('btn', 'Cancel', () => press(x, leaveCode));
    const over = async () => { const n = secret.name; f.i.value = ''; await leaveCode(); say(`Code ${n} is now active.`); };
    const o = button('btn main', 'Confirm', () => press(o, async () => {
      words(bad, ''); if (!f.i.value.trim()) return f.i.focus();
      try { await send('confirm', { code: f.i.value }); } catch (e) {
        // It took longer than ten minutes, or another browser made it: once more who is there.
        if (e.data && e.data.again) { const code = f.i.value; if (await who({ title: 'Confirm the recovery code', about: MAKES, go: 'Confirm', run: proof => send('confirm', { code, proof }) })) await over(); return; }
        if (![400, 403].includes(e.status)) throw e; words(bad, e.message); f.i.select(); return;
      }
      await over();
    }));
    bad.setAttribute('role', 'alert'); f.i.onkeydown = e => { if (e.key === 'Enter') o.click(); };
    return { node: card(el('b', null, 'Enter the saved code'), note('The code becomes active after confirmation.'), f.l, bad, acts(o, button('btn', 'Show it again', () => { f.i.value = ''; step = 'show'; draw(); }), x)) };
  }

  /* ---------------- a backup ---------------- */
  function running() {
    const t = el('b'), n = el('small'), b = bar(null), stop = button('btn', 'Stop', () => press(stop, () => send('stop'))), c = card(t, b, n, acts(stop)); t.setAttribute('role', 'status');
    return { node: c, set(j) { const part = j.total > 0 && j.done > 0; words(t, j.text || ''); b.set(part ? Math.min(1, j.done / j.total) : null); words(n, part && j.total > 1e5 ? `${size(Math.min(j.done, j.total))} of about ${size(j.total)}` : 'Continues in the background.'); } };
  }
  function bad() {
    const t = el('b'), d = button('btn', 'Show details', () => say(t.textContent, { kind: 'error', details: d.words })), x = button('btn main', 'Close', () => press(x, close)), c = card(t, acts(x, d)); t.setAttribute('role', 'alert');
    return { node: c, set(j) { words(t, j.error || j.text || (j.do === 'back' ? 'The restore failed.' : 'The backup failed.')); d.words = j.details || ''; d.hidden = !j.details; } };
  }
  const copyTo = (to, picked) => send('copy', picked ? { to, picked } : { to }).then(load);
  // Where to: for one backup now, or for all that come by themselves.
  function choose() {
    const c = el('div', 'card pad'), box = el('div', 'sf-drives'), why = el('p', 'mv-bad'), isNow = picking === 'now', done = () => { picking = ''; draw(); }; let at = to(), mine = false;
    box.setAttribute('role', 'radiogroup'); box.setAttribute('aria-label', 'Destination');
    const l = list(box, x => x.path || '', x => {
      if (!x.path) { const r = row({ name: x.name }); return { row: r.row, set(x) { r.say('name', x.name); r.say('note', x.note); } }; }
      const b = button('tick-row', '', () => { at = x.path; mine = true; draw(); }), t = el('span'), s = el('small'), i = el('i', 'tick sf-radio'); b.replaceChildren(i, t); t.append(el('b', null, x.name), s); b.setAttribute('role', 'radio');
      return { row: b, set(x) { b.setAttribute('aria-checked', at === x.path); words(s, dot(`${size(x.free)} available`, x.most && `files over ${size(x.most)} do not fit on this drive's file system`, x.same == null && 'only if this is a separate physical drive')); } };
    });
    const go = button('btn main', isNow ? 'Back up' : 'Select', () => press(go, async () => { if (!at) return; if (isNow) { await copyTo(at, mine || at !== to()); } else await set({ on: true, to: at, picked: true }); done(); })), x = button('btn', 'Cancel', done), look = button('btn', 'Refresh drives', () => press(look, places));
    const f = field('Another folder, including a network location', 'text', { placeholder: 'E:\\Backup', spellcheck: false, autocomplete: 'off' }), o = button('btn', 'Add', () => press(o, async () => { if (!f.i.value.trim()) return f.i.focus(); const x = await send('place', { path: f.i.value }); more = more.filter(y => y.path !== x.path).concat(x); f.i.value = ''; at = x.path; mine = true; draw(); })), w = el('div', 'mv-path');
    f.i.onkeydown = e => { if (e.key === 'Enter') o.click(); }; w.append(f.l, o); why.setAttribute('role', 'alert');
    c.append(el('b', null, isNow ? 'Back up now' : 'Backup destination'), note('The drive that Northstar\'s data is on is not offered: a backup there would be lost together with it.'), box, why, w, acts(go, x, look));
    return { node: c, set() {
      const all = drives(); if (!all.some(x => x.path === at) && p) at = (all.find(x => x.same === false) || all[0] || {}).path || '';
      l.set(!p ? [{ name: 'Searching for drives', note: 'Sleeping drives take a moment to respond.' }] : all.length ? all : [{ name: 'No other drive found', note: 'Connect a USB or external drive, then press "Refresh drives".' }]);
      const d = all.find(x => x.path === at), n = wants ? sum() : p ? p.need : 0, tight = d && n > d.free && !(d.files || []).some(f => f.ours); go.disabled = !d || tight; words(why, tight ? `Insufficient space: ${size(n)} required, ${size(d.free)} available. Reduce the backup contents or choose another destination.` : '');
    } };
  }
  function made() {
    const where = note(''), t = el('b', null, 'Backup complete.'), n = el('small'), w = el('small'), lost = el('p', 'mv-bad'), l = el('div'), ok = button('btn main', 'Done', () => press(ok, close)), tryIt = button('btn', 'Test restore', () => press(tryIt, async () => { const j = job; await close(); open({ path: j.path || j.files.path, made: Date.now(), name: j.name, code: j.code }); })), c = card(t, w, n, lost, l, where, acts(ok, ...(here ? [tryIt] : []))); t.setAttribute('role', 'status'); let once = '';
    return { node: c, set(j) {
      const f = j.files; words(w, j.path || f && f.path || ''); words(n, dot(j.path && many(j.chats || 0, 'chat'), j.path && many(j.memory || 0, 'memory note'), j.path && size(j.bytes), f && `gallery, projects, voices, models and engines: ${size(f.new) || '0 KB'} new`, 'opens with ' + paper(j)));
      words(where, `${sure('checked' in j ? j.checked : Date.now(), Date.now())} Store the drive and the recovery code in separate places away from this PC.`); words(lost, j.lost ? `${many(j.lost, 'picture')} in your chats ${j.lost === 1 ? 'was' : 'were'} already damaged on this PC and could not be included.` : ''); const k = JSON.stringify(j.left || []); if (k !== once) { once = k; l.replaceChildren(...((j.left || []).length ? [items('Notes', j.left)] : [])); }
    } };
  }

  /* ---------------- what is there, and restoring ---------------- */
  function copyRow(c) {
    const r = row({ name: '' }), o = button('small', 'Open', () => open(c)), x = twice('Delete backup', D.trash, () => send('drop', { path: c.path }).then(async a => { await places(); await load(); if (a.kept) say(`The backup was deleted. ${many(a.kept, 'other file')} in its folder ${a.kept === 1 ? 'was' : 'were'} kept.`); })); r.row.classList.add('wide'); r.press(o, x);
    return { row: r.row, set(n) { c = n; const when = day(c.made); r.say('name', c.large ? 'Gallery, projects, voices, models and engines' : when); r.say('note', dot(c.large && when, !c.large && many(c.chats || 0, 'chat'), size(c.large ? Object.values(c.kinds || {}).reduce((n, k) => n + (k.bytes || 0), 0) : c.bytes), c.alone && 'automatic', !c.ours && `from ${c.computer || 'another PC'}`, c.at, `opens with ${paper(c)}`)); o.disabled = busy; o.setAttribute('aria-label', `Open the backup of ${when}`); } };
  }
  const open = c => { opening = c; draw(); };
  function unlock() {
    const c = opening, f = field(paper(c).replace(/^r/, 'R'), 'text', { autocomplete: 'off', spellcheck: false, autocapitalize: 'characters', maxLength: 80 }), no = el('small', 'mv-bad'), x = button('btn', 'Cancel', () => { f.i.value = ''; opening = null; draw(); });
    const o = button('btn main', 'Open', () => press(o, async () => { words(no, ''); if (!f.i.value.trim()) return f.i.focus(); busy = true; words(o.lastChild, 'Opening'); try { await post('safe/look', { path: c.path, code: f.i.value }, { ms: 1200000 }); opening = null; } catch (e) { if (![400, 403].includes(e.status)) throw e; words(no, e.message); f.i.select(); return; } finally { busy = false; words(o.lastChild, 'Open'); if (!opening) f.i.value = ''; await load(); } }));
    no.setAttribute('role', 'alert'); f.i.onkeydown = e => { if (e.key === 'Enter') o.click(); }; setTimeout(() => f.i.focus(), 60);
    return { node: card(el('b', null, `Open the backup of ${day(c.made)}`), note('Contents are listed before anything is restored.'), f.l, no, acts(o, x)) };
  }
  const named = l => (l || []).map(x => ({ ...x, name: x.name || x.key, left: x.left || [] })), BIG = ['gallery', 'code', 'models', 'engines'];
  function looked() {
    const t = el('b'), l = el('div'), also = el('div', 'card'), skip = new Set(), short = el('p', 'mv-bad'), left = el('div'), o = button('btn main', 'Restore missing items', () => press(o, () => send('back', { skip: [...skip] }).then(load)), D.get), x = button('btn', 'Close', () => press(x, close)), n = note(''); let once = '';
    return { node: card(t, l, also, short, left, n, acts(o, x)), set(j) {
      const k = JSON.stringify(j); if (k === once) return; once = k; const parts = named(j.parts); words(t, j.made ? `Backup of ${day(j.made)}${j.computer ? `, from ${j.computer}` : ''}` : 'Backup opened'); l.replaceChildren(came(parts));
      also.replaceChildren(...parts.filter(p => BIG.includes(p.key) && p.new + p.beside).map(p => tick(`Restore: ${p.name}`, '', size(p.bytes), true, v => { skip[v ? 'delete' : 'add'](p.key); short.hidden = !j.short || skip.size > 0; }).row)); also.hidden = !also.children.length;
      short.textContent = j.short || ''; short.hidden = !j.short; left.replaceChildren(...((j.left || []).length ? [items('Notes', j.left)] : [])); o.hidden = !j.news;
      n.textContent = j.news ? 'Restores only items missing on this PC. Existing items are unchanged and deleted items stay deleted.' : 'All contents are already on this PC.';
    } };
  }
  function done() {
    const t = el('b'), l = el('div'), ok = button('btn main', 'Done', () => press(ok, close)), c = card(t, l, note('Some settings apply after a restart.'), acts(ok)); t.setAttribute('role', 'status'); let once = '';
    return { node: c, set(j) { const k = JSON.stringify(j.parts); if (k !== once) { once = k; const parts = named(j.parts); t.textContent = ended(parts, 'Restore complete', 'Nothing was restored'); l.replaceChildren(came(parts)); } } };
  }

  /* ---------------- all of it ---------------- */
  function draw() {
    if (!g) return;
    if (m.setup) m.setup.changed(g);
    const c = job && job.do === 'copy' && !job.alone ? job : null, b = job && job.do === 'back' ? job : null, runs = !!job && job.state === 'running';
    const ways = Object.entries(g.ways || {}).filter(([k, v]) => v && { chip: 1, windows: 1 }[k]).map(([k]) => k === 'chip' ? 'its security chip' : 'your Windows account');
    const news = (g.notices || []).concat(ways.length ? [`On this PC your chats are unlocked automatically by ${ways.join(' and ')}.`] : []); if (told.key !== news.join()) { told.key = news.join(); told.replaceChildren(...news.map(note)); }
    drawMain(); drawWhat();
    sc(step || 'row', { '': codeRow, show: codeShow, type: codeType }[step]);
    sm(c ? c.state : picking, c ? { running, done: made }[c.state] || bad : picking ? choose : null, c);
    const k = b && !busy ? b.state : opening ? 'open' + opening.path : ''; sb(k, b && !busy ? { running, looked, done }[b.state] || bad : opening ? unlock : null, b);
    const all = drives().flatMap(x => x.copies.map(y => ({ ...y, at: 'on ' + x.name })).concat((x.files || []).map(y => ({ ...y, large: true, at: 'on ' + x.name })))).sort((x, y) => y.made - x.made); rows.set(all); there(kept, !!all.length, () => back.after(kept));
    make.inert = !!(runs && !c); copies.inert = !!(runs || busy); make.classList.toggle('waits', make.inert); copies.classList.toggle('sf-waits', copies.inert);
  }
  async function places() { if (!here) { p = { places: [], need: 0 }; return; } p = await ask('safe/places', { ms: 60000 }); more = await Promise.all(more.map(x => send('place', { path: x.path }).catch(() => null))).then(l => l.filter(Boolean)); draw(); }
  async function load() {
    clearTimeout(again); if (!on) return;
    const was = job && job.state, n = heard, me = ++asked; let a;
    // How a backup ended is told once, and only this answer says it: one that doesn't come is asked for again, and the newest counts.
    try { a = await ask('safe'); } catch (e) { if (!g) none.fail(e, load); else if (me === asked) again = setTimeout(load, 3000); return; }
    if (me !== asked) return;
    g = a; if (n === heard) job = g.job; if (job && job.do === 'copy' && !job.alone) picking = ''; none.over(); draw();
    if (g.contents.counting) again = setTimeout(load, 1000);
    if (!m.setup && (!p || (was === 'running' && !(job && job.state === 'running')))) places().catch(e => { if (!p) { p = { places: [], need: 0 }; draw(); } console.error(e.message); });
  }
  return {
    show() { on = true; return load(); },
    // Another part of Northstar is opened: the code doesn't wait behind it.
    hide() { on = false; clearTimeout(again); if (step) { forget(); codes.replaceChildren(); draw(); } if (opening || picking) { opening = null; picking = ''; draw(); } p = null; wants = null; },
    live(kind) { if (kind !== 'manage' || !g) return; const j = live.manage && live.manage.safe || null, was = job && job.state; if (j && j.state === 'running') { job = { ...j }; heard++; if (!busy) draw(); } else if ((j && j.state) !== was || (j && j.do) !== (job && job.do)) { if (!busy) load(); } },
  };
} };
