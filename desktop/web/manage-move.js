// Manage > Move to another PC: everything of yours in one file, and in again on the other computer. The program does the work and goes on
// when this page is closed; what shows here is how it stands ("manage.move" in the stream of news). Program: engine-room\src\manage\
// moving.rs, move_out.rs, move_in.rs. Map: AGENTS.md "Code map".
import { el, icon, button } from 'kit';
import { say } from 'say';
import { live } from 'live';
import { D, size, many, dot, come, leave, words, row, toggle, there, bar, copy, note, wrong, ask, post } from 'manage-kit';

const TICK = '<path d="M5 12.5l4.5 4.5L19 7.5"/>', FILE = '<path d="M6 3.5h8l4 4v13H6z"/><path d="M14 3.5v4h4"/>', LOCK = '<rect x="5.5" y="10.5" width="13" height="9.5" rx="2"/><path d="M8.5 10.5V8a3.5 3.5 0 017 0v2.5"/>';
export const day = t => t ? new Date(t).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' }) : '';
// A row with a tick: name, a line under it, a size at its right.
function tick(name, small, side, on, turn) {
  const b = button('tick-row', '', () => { const v = b.getAttribute('aria-checked') !== 'true'; b.setAttribute('aria-checked', v); turn(v); }), t = el('span'), s = el('small', null, small), e = el('span', 'mv-side', side), i = el('i', 'tick'); i.append(icon(TICK));
  b.setAttribute('role', 'checkbox'); b.setAttribute('aria-checked', !!on); t.append(el('b', null, name), s); s.hidden = !small; b.append(i, t, e);
  return { row: b, on: () => b.getAttribute('aria-checked') === 'true', say(small, side) { words(s, small || ''); s.hidden = !small; words(e, side || ''); } };
}
// One place whose content is of one kind at a time: another kind comes when the one before has gone. The same kind is only told its news.
export function stage(box) {
  let key = null, now = null;
  return (k, make, news) => {
    if (k !== key) { const had = [...box.children].filter(n => !n.leaving), held = box.contains(document.activeElement); key = k; now = make ? make() : null; const n = now && now.node; for (const x of had) leave(x); if (n) { box.append(n); if (had.length) come(n); if (held) { n.tabIndex = -1; n.focus({ preventScroll: true }); } } }
    if (now && now.set) now.set(news);
    return now;
  };
}
export const list = (title, l) => { const d = el('div', 'mv-list'), u = el('ul'); u.append(...l.map(t => el('li', null, t))); d.append(el('b', null, title), u); return d; };
export const acts = (...l) => { const d = el('div', 'mg-acts'); d.append(...l); return d; };
export const card = (...l) => { const c = el('div', 'card pad'); c.append(...l); return c; };
export const field = (label, type, o = {}) => { const l = el('label', 'mv-field'), i = el('input'); i.type = type; Object.assign(i, o); l.append(el('span', null, label), i); return { l, i }; };
// A password that Northstar makes up: 16 letters and digits in groups of four, none that looks like another (no 0 and o, no 1, i and l). Each is
// one of 31, all as likely: 79 bits, so nobody finds it by trying, not with every computer there is.
export function password() {
  const from = 'abcdefghjkmnpqrstuvwxyz23456789', got = [];
  while (got.length < 16) for (const b of crypto.getRandomValues(new Uint8Array(32))) if (b < 248 && got.length < 16) got.push(from[b % 31]);   // 248 = 8 x 31
  return got.join('').replace(/.{4}(?!$)/g, '$&-');
}
// The same letters, however a keyboard makes them: \u00e4 is one sign on Windows and can be two on a Mac.
const word = i => i.value.normalize('NFC');

const LINE = p => dot(p.new && `${p.new.toLocaleString()} new`, p.beside && `${p.beside.toLocaleString()} beside another version`, p.here && `${p.here.toLocaleString()} here already`, p.gone && `${p.gone.toLocaleString()} deleted here, and they stay deleted`) || 'nothing new';
// What came, or would come, of each kind.
export function came(parts, title) {
  const d = el('div', 'mv-parts'); if (title) d.append(el('b', null, title));
  for (const p of parts) { d.append(row({ name: p.name, note: LINE(p), side: p.bytes ? size(p.bytes) : '' }).row); if (p.left.length) d.append(list(p.key === 'settings' ? 'Kept as they are here' : 'Left out', p.left)); } return d;
}

export default { id: 'move', title: 'Move to another PC', make(body, m, sec) {
  if (!m.info.own) { sec.show(false); return {}; }
  const here = m.info.here, out = el('div', 'mv-stage'), into = el('div', 'mv-stage'), so = stage(out), si = stage(into);
  body.append(note('Everything of yours goes into one file: chats, memory, settings, voices and gallery. Take the file to the other PC, on a USB drive for example, and import it there. Importing only adds: nothing on that PC changes or disappears, and what is there already doesn\'t come twice.'),
    el('h3', null, 'Export to another PC'), out, el('h3', null, 'Import from another PC'), into);
  let g = null, job = null, on = false, soon = 0, sending = null, trying = false, heard = 0;   // trying: a password; its field stays meanwhile. heard: news of a running job, which is newer than an answer that was on its way
  const press = async (b, f) => { b.disabled = true; try { await f(); } catch (e) { wrong(e); } b.disabled = false; };
  const send = (what, o) => post('move/' + what, o, { ms: 60000 }), close = () => send('close').then(load);

  /* ---------------- how it stands, for both ---------------- */
  function running() {
    const t = el('b', null, ''), n = el('small'), b = bar(null), stop = button('btn', 'Stop', () => press(stop, async () => { if (sending) sending.abort(); await send('stop'); })), c = card(t, b, n, acts(stop)); t.setAttribute('role', 'status');
    return { node: c, set(j) { words(t, j.text || ''); const part = j.total > 0 && j.done > 0; b.set(part ? Math.min(1, j.done / j.total) : null); words(n, part ? `${size(Math.min(j.done, j.total))} of about ${size(j.total)}` : 'You can close this page. It goes on.'); } };
  }
  // again(j): what the way on is called and does, or null when there is only "Close".
  function bad(again) {
    return () => { let way = null; const t = el('b'), n = el('div'), more = button('btn', 'Show details', () => say(t.textContent, { kind: 'error', details: more.words })), b = button('btn main', ' ', () => press(b, () => way[1]())), x = button('btn', 'Close', () => press(x, close)), c = card(t, n, acts(b, more, x)); t.setAttribute('role', 'alert');
      return { node: c, set(j) { way = again(j); b.hidden = !way; if (way) b.lastChild.textContent = way[0]; words(t, j.error || j.text || 'That didn\'t work.'); more.words = j.details || ''; more.hidden = !j.details; n.replaceChildren(...(j.parts && j.parts.some(p => p.new + p.beside) ? [came(j.parts, 'What came in before that')] : [])); } }; };
  }

  /* ---------------- export ---------------- */
  function choose() {
    const kinds = el('div', 'card'), rows = new Map(), extra = el('div', 'card'), more = { models: el('div', 'mv-more'), code: el('div', 'mv-more') }, off = { models: new Set(), code: new Set() }, ticks = {}, sum = el('p', 'note'), left = el('div'), c = el('div', 'mg-body');
    const first = field('Password, at least 12 characters', 'password', { autocomplete: 'new-password', maxLength: 200 }), second = field('The same password again', 'password', { autocomplete: 'new-password', maxLength: 200 }), pass = el('div', 'mv-pass');
    // One that is made up shows, so that it can be written down. Changed by hand it is a password like any other.
    const made = copy(''), risk = note('Anyone who gets this file can read it.'), make = button('btn', 'Make one for me', () => { const p = first.i.value = second.i.value = password(); made.set(p); there(made, true, () => how.after(made)); }), how = acts(make), own = () => there(made, false); first.i.oninput = second.i.oninput = own;
    pass.append(first.l, second.l, how, note('Write this password down. Nobody can recover it, Northstar can\'t either: without it the file can never be opened again.'));
    const locks = el('div', 'card'), hold = el('div'), lock = toggle('Protect the file with a password', 'Then it opens only with that password.', false, v => { words(risk, v ? '' : 'Anyone who gets this file can read it.'); if (v) { hold.append(pass); come(pass); first.i.focus(); } else { first.i.value = second.i.value = ''; own(); leave(pass).then(() => { delete pass.leaving; pass.inert = false; pass.getAnimations().forEach(a => a.cancel()); }); } });
    locks.append(lock, hold);
    const picked = k => ticks[k] && ticks[k].on() ? g[k].filter(x => !off[k].has(x.id)) : [], bytes = () => g.kinds.filter(k => !['models', 'code'].includes(k.key)).concat(picked('models'), picked('code')).reduce((n, k) => n + k.bytes, 0);
    const go = button('btn main', 'Export', () => press(go, async () => {
      const p = lock.getAttribute('aria-checked') === 'true' ? word(first.i) : '';
      if (lock.getAttribute('aria-checked') === 'true') { if (!p) { first.i.focus(); return say('Type a password, or switch the protection off.', { kind: 'error' }); } if ([...p].length < 12) { first.i.focus(); return say('A password for this file needs at least 12 characters. Northstar can make one for you.', { kind: 'error' }); } if (p !== word(second.i)) { second.i.focus(); return say('The two passwords are not the same.', { kind: 'error' }); } }
      await send('out', { models: picked('models').map(x => x.id), code: picked('code').map(x => x.id), password: p }); first.i.value = second.i.value = ''; own(); await load();
    }), D.get);
    c.append(kinds, el('b', 'mv-head', 'Also take along'), extra, locks, risk, sum, acts(go), left);
    function total() { const n = bytes(), to = (g.to || []).find(t => t.free > n) || (g.to || [])[0]; words(sum, !g.kinds ? '' : dot(`The file will be about ${size(n)}`, to && to.free < n ? `there is not enough room: ${size(to.free)} are free` : to && `it goes to ${to.path}`) + '.'); }
    const WHAT = { models: ['Models', 'They are big. The other PC can also download them again.'], code: ['Code projects', 'As they are, with keys that you keep in their files. Without folders that are made again, such as node_modules and .venv.'] };
    return { node: c, set() {
      const l = g.kinds || []; go.disabled = !l.length;
      if (!l.length) { if (!rows.size) { const r = row({ name: 'Counting' }); rows.set('', r); kinds.append(r.row); } return; }
      if (rows.has('')) { rows.get('').row.remove(); rows.delete(''); }
      for (const k of l) {
        const side = k.n ? dot(k.n.toLocaleString(), k.bytes && size(k.bytes)) : 'none';
        if (!WHAT[k.key]) { let r = rows.get(k.key); if (!r) { r = row({ name: k.name }); rows.set(k.key, r); kinds.append(r.row); } r.say('side', k.key === 'settings' ? k.n ? `${k.n} that you changed` : 'none changed' : side); continue; }
        if (!ticks[k.key]) {
          const t = ticks[k.key] = tick(WHAT[k.key][0], '', '', false, v => { const b = more[k.key]; if (v && g[k.key].length > 1) { b.replaceChildren(...g[k.key].map(x => tick(x.name, '', size(x.bytes), !off[k.key].has(x.id), is => { off[k.key][is ? 'delete' : 'add'](x.id); total(); }).row)); t.row.after(b); come(b); } else if (b.isConnected) { const old = b; more[k.key] = el('div', 'mv-more'); leave(old); } total(); }); extra.append(t.row);
        }
        ticks[k.key].say(k.n ? WHAT[k.key][1] : 'There are none.', k.n ? side : ''); ticks[k.key].row.disabled = !k.n;
      }
      total(); if (!left.children.length && g.left) left.append(list('What stays on this PC', g.left));
    } };
  }
  function made() {
    const t = el('b', null, 'The file is ready.'), p = copy(''), n = el('small'), left = el('div'), show = button('btn', 'Show in folder', () => press(show, () => send('show'))), get = el('a', 'btn main'), ok = button('btn', 'Done', () => press(ok, close)), c = card(t, p, n, acts(get, show, ok), left); t.setAttribute('role', 'status');
    get.append(icon(D.get), el('span', null, 'Download it to this device')); get.href = '/api/v1/manage/move/file'; get.download = ''; get.hidden = here;
    return { node: c, set(j) { show.hidden = !(g && g.show); p.set(j.path); words(n, dot(size(j.bytes), j.locked ? 'protected with your password' : 'without a password: anyone who gets it can read it')); if (!left.children.length && j.left && j.left.length) left.append(list('Not in the file', j.left)); } };
  }

  /* ---------------- import ---------------- */
  // Straight to the program, however big it is. It says itself how far it is; this only starts it, and can break it off.
  function bring(f) {
    const x = sending = new XMLHttpRequest(); x.open('POST', '/api/v1/manage/move/upload?name=' + encodeURIComponent(f.name));
    const end = async t => { sending = null; await load(); if (t && !(job && job.state === 'failed')) say(t, { kind: 'error' }); };
    x.onload = () => { let e = ''; try { e = JSON.parse(x.responseText).error; } catch { e = x.status === 200 ? '' : 'The file could not be brought over.'; } end(x.status === 200 || e === 'stopped' ? '' : e); };
    x.onerror = () => end('The connection broke while the file was coming over. Choose it again.'); x.onabort = () => end(''); x.send(f);
  }
  function pick() {
    const c = el('div', 'mg-body'), found = el('div', 'card'), had = new Map(), f = el('input'), b = button('btn main', 'Choose the file', () => f.click(), FILE); f.type = 'file'; f.hidden = true; f.accept = '.northstar,.zip'; f.onchange = () => { if (f.files[0]) bring(f.files[0]); f.value = ''; };
    c.append(found, note('The file that the other PC made. It ends with .northstar. First you see what is in it, nothing comes in before you say so.'), acts(b, f)); found.hidden = true;
    if (here) { const p = field('Or its path, which saves a copy of a big file', 'text', { placeholder: 'D:\\Northstar 2026-12-31.northstar', spellcheck: false, autocomplete: 'off' }), o = button('btn', 'Look inside', () => press(o, () => look(p.i.value))), w = el('div', 'mv-path'); p.i.onkeydown = e => { if (e.key === 'Enter') o.click(); }; w.append(p.l, o); c.append(w); }
    return { node: c, set() { for (const x of g && g.found || []) if (!had.has(x.path)) { const o = button('small', 'Look inside', () => press(o, () => look(x.path))); had.set(x.path, 1); found.append(row({ d: FILE, name: x.name, note: dot(day(x.at), size(x.bytes)), acts: [o] }).row); } found.hidden = !had.size; } };
  }
  const look = async p => { if (!p.trim()) return; await send('look', { path: p }); await load(); };
  function locked() {
    const t = el('b'), p = field('Password', 'password', { autocomplete: 'off', maxLength: 200 }), n = el('small', 'mv-bad'), o = button('btn main', 'Open', async () => { o.disabled = trying = true; words(n, ''); try { await send('look', { password: word(p.i) }); } catch (e) { if (e.status === 403) { words(n, e.message); p.i.select(); } else wrong(e); } trying = o.disabled = false; await load(); }), x = button('btn', 'Cancel', () => press(x, close)); n.setAttribute('role', 'alert'); p.i.onkeydown = e => { if (e.key === 'Enter') o.click(); };
    return { node: card(t, p.l, n, acts(o, x)), set(j) { words(t, `${j.name} is protected with a password.`); } };
  }
  function looked() {
    const t = el('b'), n = el('small'), l = el('div'), also = el('div', 'card'), short = el('p', 'mv-bad'), skip = new Set(), left = el('div'), o = button('btn main', 'Import', () => press(o, () => send('in', { skip: [...skip] }).then(load)), D.get), x = button('btn', 'Cancel', () => press(x, close)), c = card(t, n, l, also, short, acts(o, x), left); let once = '';
    return { node: c, set(j) {
      const key = JSON.stringify(j); if (key === once) return; once = key;
      const news = j.parts.some(p => p.new + p.beside); words(t, j.name); words(n, dot(size(j.bytes), j.made && `made ${day(j.made)}`)); l.replaceChildren(came(j.parts));
      also.replaceChildren(...j.parts.filter(p => ['models', 'code'].includes(p.key) && p.new + p.beside).map(p => tick(`Take in the ${p.key === 'code' ? 'projects' : 'models'} too`, '', size(p.bytes), true, v => { skip[v ? 'delete' : 'add'](p.key); short.hidden = !j.short || skip.size > 0; }).row)); also.hidden = !also.children.length;
      short.textContent = j.short || ''; short.hidden = !j.short; o.hidden = !news; if (!news) l.append(note('Everything in this file is here already.')); left.replaceChildren(...(j.left && j.left.length ? [list('What stayed on the other PC', j.left)] : []));
    } };
  }
  function done() {
    const t = el('b', null, 'Everything is in.'), l = el('div'), ok = button('btn main', 'Done', () => press(ok, close)), c = card(t, l, note('Some settings count the next time Northstar starts. Pick your Chat and Code model under Models.'), acts(ok)); t.setAttribute('role', 'status'); let once = '';
    return { node: c, set(j) { const key = JSON.stringify(j.parts); if (key !== once) { once = key; l.replaceChildren(came(j.parts)); } } };
  }
  const again = { out: () => null, in: j => j.state === 'cut' || j.parts ? ['Go on', () => send('look').then(load, async e => { if (e.status !== 404) throw e; await close(); })] : null };

  /* ---------------- all of it ---------------- */
  function draw() {
    if (trying) return;
    const o = job && job.do === 'out' ? job : null, i = job && job.do === 'in' ? job : null, busy = job && job.state === 'running';
    if (o) so(o.state, { running, done: made }[o.state] || bad(again.out), o); else so('choose', choose);
    if (i) si(i.state, { running, password: locked, looked, done }[i.state] || bad(again.in), i); else si('pick', pick);
    // One at a time: the other half waits.
    out.inert = !!(busy && i); into.inert = !!(busy && o); out.classList.toggle('waits', out.inert); into.classList.toggle('waits', into.inert);
  }
  async function load() {
    clearTimeout(soon); if (!on) return;
    const n = heard; try { g = await ask('move'); if (n === heard) job = g.job; draw(); } catch (e) { if (!g) { so('gone', () => ({ node: note('Your computer doesn\'t answer. This comes back when it does.') })); } }
    if (on && (!g || g.counting)) soon = setTimeout(load, 1000);
  }
  return {
    show() { on = true; return load(); }, hide() { on = false; clearTimeout(soon); },
    // The news says that something runs, and how far it is. How it ended (names, paths, what is new) only the owner's page may ask for.
    live(kind) { if (kind !== 'manage' || !g) return; const j = live.manage && live.manage.move || null, was = job && job.state; if (j && j.state === 'running') { job = { ...j }; heard++; draw(); } else if ((j && j.state) !== was || (j && j.do) !== (job && job.do)) load(); },
  };
} };
