// Manage > Safety copy and recovery code: the code for paper that opens your chats anywhere, a locked copy of them on another drive, new
// ones by themselves, and bringing back from one. The code is only in the one card that shows it: it is in no message, no store and no
// news, and gone from the page when that card closes. Program: engine-room\src\manage\safe.rs. Map: AGENTS.md "Code map".
import { el, button } from 'kit';
import { say } from 'say';
import { live } from 'live';
import { D, size, many, dot, come, words, row, list, toggle, twice, bar, note, wrong, ask, post, there, gap } from 'manage-kit';
import { day, stage, acts, card, field, came } from 'manage-move';
import { choice } from 'manage-power';

const DRIVE = '<rect x="3.5" y="7" width="17" height="10" rx="2"/><path d="M16.5 12h.01M7 12h5"/>', KEY = '<circle cx="8" cy="12" r="4"/><path d="M12 12h8.5M17.5 12v3.5"/>';
const date = t => t ? new Date(t).toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric' }) : '';
// "code K7QF, made Dec 31": which paper. A code from before there were names is told by its day alone.
const paper = c => dot(c.name ? 'code ' + c.name : 'the code', '').trim() + (c.code ? (c.name ? ', made ' : ' made ') + date(c.code) : '');
const DAYS = { day: 'Every day', week: 'Every week', month: 'Every month' };

export default { id: 'safe', title: 'Safety copy and recovery code', make(body, m, sec) {
  if (!m.info.own) { sec.show(false); return {}; }
  const here = m.info.here, none = gap(body, 'Your safety copies');
  let g = null, p = null, job = null, on = false, busy = false, more = [], opening = null, heard = 0, asked = 0, again = 0;   // heard: news of a running job, which is newer than an answer that was on its way
  let secret = null, step = '';   // the code, as long as its card is open
  const codes = el('div', 'mv-stage'), make = el('div', 'mv-stage'), back = el('div', 'mv-stage'), sc = stage(codes), sm = stage(make), sb = stage(back);
  const press = async (b, f) => { b.disabled = true; try { await f(); } catch (e) { wrong(e); } b.disabled = false; };
  const send = (what, o) => post('safe/' + what, o, { ms: 60000 }), close = () => send('close').then(load);

  const told = el('div', 'sf-told'), inIt = el('p', 'note');
  const copies = el('div', 'card'), kept = el('div', 'mg-body'), rows = list(copies, c => c.path, copyRow);
  body.append(note('If this computer breaks, is lost or has to be set up anew, a safety copy on another drive brings your chats back. It is locked: only your recovery code opens it, and that code is on paper, with you.'),
    told, el('h3', null, 'Recovery code'), codes, el('h3', null, 'Make a safety copy'), inIt, make);

  /* ---------------- the code ---------------- */
  // Nothing of it stays: not in what shows, not in a field, not here.
  function forget() { codes.querySelectorAll('.sf-code b').forEach(b => { b.textContent = ''; }); codes.querySelectorAll('input').forEach(i => { i.value = ''; }); secret = null; step = ''; }
  const leaveCode = async () => { codes.querySelectorAll('input').forEach(i => { i.value = ''; }); secret = null; step = ''; draw(); await load(); };
  function codeRow() {
    const r = row({ d: KEY, name: 'Recovery code' }), b = button('small main', 'Make a recovery code', () => press(b, async () => { const s = await send('code'); if (!on) return; secret = s; step = 'show'; draw(); })), c = el('div', 'card'); r.row.classList.add('wide'); r.press(...(here ? [b] : [])); c.append(r.row);
    return { node: c, set() {
      const q = g.recovery, is = q.is === 'checked'; words(b.lastChild, is ? 'Make a new code' : 'Make a recovery code'); b.classList.toggle('main', !is);
      r.say('name', is ? q.name ? `Code ${q.name}` : 'You have a recovery code' : 'You have no recovery code yet');
      r.say('note', is ? `Made ${date(q.made)}. ${q.name ? `${q.name} is its name, not the code: write it on the paper too, because each copy says which code opens it.` : 'Each copy says from which day the code is that opens it.'}` : q.is === 'unchecked' ? 'You made one and didn\'t type it back, so it doesn\'t count. Make a new one.' : here ? 'You write it on paper once. It opens your safety copies, and your chats here if Windows has to be set up anew.' : 'You can make one at the computer itself.');
    } };
  }
  function codeShow() {
    const box = el('div', 'sf-code'), name = el('p', 'sf-name'), old = el('p', 'note'), got = el('p', 'note'), c = el('div'), q = g.recovery;
    box.append(...secret.code.split('-').map(t => el('b', null, t))); name.append('Its name is ', el('b', null, secret.name), `. It belongs to the computer ${secret.computer}.`); got.setAttribute('role', 'status');
    old.textContent = q.is === 'checked' ? `Your older code${q.name ? ' ' + q.name : ''} counts until you have typed this one back. Copies that are there already open only with the older code, also later: keep that paper as long as you keep them.` : ''; old.hidden = !old.textContent;
    const cp = button('btn', 'Copy', async () => { let ok = true; try { await navigator.clipboard.writeText(secret.code); } catch { ok = false; getSelection().selectAllChildren(box); } words(got, ok ? 'Copied. Other programs can read what you copied, so copy something else once you have pasted it.' : 'It is marked: copy it with Ctrl and C.'); }, D.copy);
    const next = button('btn main', 'I wrote it down', () => { step = 'type'; draw(); }), x = button('btn', 'Cancel', () => press(x, leaveCode));
    c.append(box); return { node: card(el('b', null, 'Write this code on paper'), note('Write its name and the computer beside it. It is shown only now, and nobody can find it out for you later. Keep the paper away from this computer.'), c, name, old, acts(next, cp, x), got) };
  }
  function codeType() {
    const f = field(`The code from your paper, named ${secret.name}`, 'text', { autocomplete: 'off', spellcheck: false, autocapitalize: 'characters', maxLength: 80 }), bad = el('small', 'mv-bad'), x = button('btn', 'Cancel', () => press(x, leaveCode));
    const o = button('btn main', 'Check it', () => press(o, async () => {
      words(bad, ''); const n = secret.name; if (!f.i.value.trim()) return f.i.focus();
      try { await send('confirm', { code: f.i.value }); } catch (e) { if (![400, 403].includes(e.status)) throw e; words(bad, e.message); f.i.select(); return; }
      f.i.value = ''; await leaveCode(); say(`Right. From now on code ${n} counts.`);
    }));
    bad.setAttribute('role', 'alert'); f.i.onkeydown = e => { if (e.key === 'Enter') o.click(); };
    return { node: card(el('b', null, 'Now type it from your paper'), note('So you know that the paper is right. It counts only after that.'), f.l, bad, acts(o, button('btn', 'Show it again', () => { f.i.value = ''; step = 'show'; draw(); }), x)) };
  }

  /* ---------------- a copy ---------------- */
  function running() {
    const t = el('b'), n = el('small'), b = bar(null), stop = button('btn', 'Stop', () => press(stop, () => send('stop'))), c = card(t, b, n, acts(stop)); t.setAttribute('role', 'status');
    return { node: c, set(j) { const part = j.total > 0 && j.done > 0; words(t, j.text || ''); b.set(part ? Math.min(1, j.done / j.total) : null); words(n, part && j.do === 'copy' ? `${size(Math.min(j.done, j.total))} of about ${size(j.total)}` : 'You can close this page. It goes on.'); } };
  }
  function bad() {
    const t = el('b'), d = button('btn', 'Show details', () => say(t.textContent, { kind: 'error', details: d.words })), x = button('btn main', 'Close', () => press(x, close)), c = card(t, acts(x, d)); t.setAttribute('role', 'alert');
    return { node: c, set(j) { words(t, j.error || j.text || 'That didn\'t work.'); d.words = j.details || ''; d.hidden = !j.details; } };
  }
  const copyTo = to => send('copy', { to }).then(load);
  function choose() {
    const c = el('div', 'mg-body'), box = el('div', 'card'), last = note(''), why = el('p', 'mv-bad');
    if (!here) { const b = button('btn main', 'Make a copy now', () => press(b, () => copyTo(''))), n = note(''); c.append(last, n, acts(b)); return { node: c, set() { lastSays(last); const to = g.auto.to || g.last && g.last.place; b.hidden = !to || g.recovery.is !== 'checked'; words(n, b.hidden ? 'Make the first one at the computer itself. After that you can do it from here too.' : `It goes to ${to}, on the computer.`); } }; }
    const l = list(box, x => x.path || '', x => { const r = row({ d: DRIVE, name: x.name || '' }), b = button('small main', 'Make a copy', () => press(b, () => copyTo(r.path))); r.row.classList.add('wide'); if (x.path) { r.path = x.path; r.press(b); b.setAttribute('aria-label', `Make a safety copy in ${x.name}`); }
      return { row: r.row, set(x) { const short = p && x.path && x.free < p.need; b.disabled = short || g.recovery.is !== 'checked'; r.say('name', x.name); r.say('note', x.note || dot(short ? `Not enough room: the copy needs about ${size(p.need)}, and ${size(x.free)} are free` : `${size(x.free)} free`, x.copies.length && many(x.copies.length, 'copy', 'copies'), x.same === true ? 'on the same disk as your chats: when that breaks, both are gone' : x.same === null && 'choose it only if it is a disk of its own')); } }; });
    const f = field('Another folder, for example on a second computer at home', 'text', { placeholder: 'E:\\Backup', spellcheck: false, autocomplete: 'off' }), o = button('btn', 'Use it', () => press(o, async () => { if (!f.i.value.trim()) return f.i.focus(); const x = await send('place', { path: f.i.value }); more = more.filter(y => y.path !== x.path).concat(x); f.i.value = ''; draw(); })), w = el('div', 'mv-path'), again = button('btn', 'Look for drives again', () => press(again, places));
    f.i.onkeydown = e => { if (e.key === 'Enter') o.click(); }; w.append(f.l, o); c.append(last, box, why, w, acts(again));
    return { node: c, set() { lastSays(last); const all = drives(); l.set(!p ? [{ name: 'Looking for your drives', note: 'One that was asleep takes a moment.' }] : all.length ? all : [{ name: 'No other drive is there', note: 'Plug in a USB drive or an external disk, then press "Look for drives again".' }]); words(why, g.recovery.is !== 'checked' ? 'Make your recovery code first. Nothing else opens a copy.' : ''); } };
  }
  const drives = () => { const l = p ? p.places : []; return l.concat(more.filter(x => !l.some(y => y.path === x.path))); };
  const lastSays = n => words(n, !g.last ? 'There is no safety copy yet.' : `The last one: ${day(g.last.at)}, in ${g.last.place}. It opens with ${paper(g.last)}.${g.last.older ? ' That is your older code. Make a new copy, and until then keep the older paper.' : ''}`);
  function made() {
    const t = el('b', null, 'The safety copy is ready.'), n = el('small'), w = el('small'), lost = el('p', 'mv-bad'), ok = button('btn main', 'Done', () => press(ok, close)), tryIt = button('btn', 'Try it with your paper', () => press(tryIt, async () => { const j = job; await close(); open({ path: j.path, made: Date.now(), name: j.name, code: j.code }); })), c = card(t, w, n, lost, note('It was opened again and is whole. Unplug the drive and keep it somewhere else than this computer, and the paper somewhere else again.'), acts(ok, ...(here ? [tryIt] : []))); t.setAttribute('role', 'status');
    return { node: c, set(j) { words(w, j.path || ''); words(n, dot(many(j.chats || 0, 'chat'), many(j.memory || 0, 'memory note'), size(j.bytes), 'opens with ' + paper(j))); words(lost, j.lost ? `${many(j.lost, 'picture')} in your chats ${j.lost === 1 ? 'was' : 'were'} damaged here already, so ${j.lost === 1 ? 'it is' : 'they are'} not in the copy.` : ''); } };
  }

  /* ---------------- keep it fresh ---------------- */
  const freshCard = el('div', 'card'), how = el('div', 'sf-fresh'), state = el('p', 'note'), where = el('select'), stopIt = button('small', 'Stop', () => press(stopIt, () => send('stop')));
  const set = async o => { g = await send('auto', { on: g.auto.on, every: g.auto.every, to: g.auto.to, ...o }); draw(); };
  const fresh = toggle('Keep it fresh', 'Northstar makes a new copy by itself while it is open. The last three of these stay. A copy that you made yourself is never deleted by it.', false, async v => {
    const d = drives().filter(x => x.same !== true), to = g.auto.to || (d.find(x => g.last && g.last.path.startsWith(x.path)) || d[0] || {}).path || '';
    if (v && g.recovery.is !== 'checked') throw Object.assign(new Error(), { status: 409, data: { error: 'Make your recovery code first. Nothing else opens a copy.' } });
    if (v && !to) throw Object.assign(new Error(), { status: 409, data: { error: 'Plug in the drive for the copies first, then press "Look for drives again".' } });
    await set({ on: v, to });
  });
  const often = choice('How often', Object.entries(DAYS), k => set({ every: k })), place = el('label', 'mv-field');
  where.onchange = async () => { try { await set({ to: where.value }); } catch (e) { where.value = g.auto.to; wrong(e); } };
  place.append(el('span', null, 'Where'), where); state.setAttribute('role', 'status'); stopIt.hidden = true; how.append(often, place, state, stopIt); freshCard.append(fresh); kept.append(el('h3', null, 'Your safety copies'), copies); body.append(freshCard, back);
  if (!here) { fresh.disabled = where.disabled = true; for (const b of often.querySelectorAll('button')) b.disabled = true; }
  function drawFresh() {
    const a = g.auto, mine = job && job.alone && job.state === 'running'; fresh.set(a.on); often.set(a.every); there(how, a.on, () => freshCard.append(how));
    const l = drives().map(x => [x.path, x.name]); if (a.to && !l.some(x => x[0] === a.to)) l.unshift([a.to, here && p ? `${a.to} (not there now)` : a.to]);
    const key = JSON.stringify(l); if (where.key !== key) { where.key = key; where.replaceChildren(...l.map(([v, t]) => { const o = el('option', null, t); o.value = v; return o; })); } where.value = a.to;
    words(state, mine ? 'A new one is being made right now.' : a.why ? a.why : a.next > Date.now() ? `The next one comes ${day(a.next)}, or as soon as Northstar is open after that.` : 'The next one comes in a moment.'); stopIt.hidden = !mine;
  }

  /* ---------------- what is there, and bringing back ---------------- */
  function copyRow(c) {
    const r = row({ name: '' }), o = button('small', 'Open', () => open(c)), x = twice('Delete this copy', D.trash, () => send('drop', { path: c.path }).then(places).then(load)); r.row.classList.add('wide'); r.press(o, x);
    return { row: r.row, set(n) { c = n; const when = day(c.made); r.say('name', when); r.say('note', dot('Opens with ' + paper(c), many(c.chats || 0, 'chat'), size(c.bytes), c.alone && 'made by itself', !c.ours && `from ${c.computer || 'another computer'}`, c.at)); o.disabled = busy; o.setAttribute('aria-label', `Open the copy of ${when}`); } };
  }
  const open = c => { opening = c; draw(); };
  function unlock() {
    const c = opening, f = field(`Recovery ${paper(c).replace(/^the /, '')}`, 'text', { autocomplete: 'off', spellcheck: false, autocapitalize: 'characters', maxLength: 80 }), no = el('small', 'mv-bad'), x = button('btn', 'Cancel', () => { f.i.value = ''; opening = null; draw(); });
    const o = button('btn main', 'Open', () => press(o, async () => { words(no, ''); if (!f.i.value.trim()) return f.i.focus(); busy = true; words(o.lastChild, 'Opening'); try { await post('safe/look', { path: c.path, code: f.i.value }, { ms: 1200000 }); opening = null; } catch (e) { if (![400, 403].includes(e.status)) throw e; words(no, e.message); f.i.select(); return; } finally { busy = false; words(o.lastChild, 'Open'); if (!opening) f.i.value = ''; await load(); } }));
    no.setAttribute('role', 'alert'); f.i.onkeydown = e => { if (e.key === 'Enter') o.click(); }; setTimeout(() => f.i.focus(), 60);
    return { node: card(el('b', null, `Open the copy of ${day(c.made)}`), note('First you see what is in it. Nothing comes back before you say so.'), f.l, no, acts(o, x)) };
  }
  function looked() {
    const t = el('b'), l = el('div'), o = button('btn main', 'Bring back what is missing', () => press(o, () => send('back').then(load)), D.get), x = button('btn', 'Close', () => press(x, close)), n = note(''); let once = '';
    return { node: card(t, l, n, acts(o, x)), set(j) { const k = JSON.stringify(j); if (k === once) return; once = k; words(t, `The code is right. This is the copy of ${day(j.made)}${j.computer ? `, from ${j.computer}` : ''}.`); l.replaceChildren(came(named(j.parts))); o.hidden = !j.news; n.textContent = j.news ? 'Only what is missing here comes back. What you have here stays as it is, and what you deleted stays deleted.' : 'Everything in it is here already.'; } };
  }
  const KINDS = { chats: 'Chats', memory: 'Memory notes', settings: 'Settings', gallery: 'The list of your gallery' }, named = l => (l || []).map(x => ({ ...x, name: KINDS[x.key] || x.name || x.key, left: x.left || [] }));
  function done() {
    const t = el('b', null, 'It is all back.'), l = el('div'), ok = button('btn main', 'Done', () => press(ok, close)), c = card(t, l, note('Some settings count the next time Northstar starts.'), acts(ok)); t.setAttribute('role', 'status'); let once = '';
    return { node: c, set(j) { const k = JSON.stringify(j.parts); if (k !== once) { once = k; l.replaceChildren(came(named(j.parts))); } } };
  }

  /* ---------------- all of it ---------------- */
  function draw() {
    if (!g) return;
    const c = job && job.do === 'copy' && !job.alone ? job : null, b = job && job.do === 'back' ? job : null, runs = !!job && job.state === 'running';
    const h = g.holds, t = Object.entries(g.ways || {}).filter(([k, v]) => v && { chip: 1, windows: 1 }[k]).map(([k]) => k === 'chip' ? 'its security chip' : 'your Windows account');
    const news = (g.notices || []).concat(t.length ? [`At this computer nobody has to type anything: ${t.join(' and ')} opens your chats for you.`] : []); if (told.key !== news.join()) { told.key = news.join(); told.replaceChildren(...news.map(note)); }
    words(inIt, `In it: your ${many(h.chats || 0, 'chat')} with their pictures, ${many(h.memory || 0, 'memory note')}, your settings and the list of your gallery, together ${size(h.bytes)}. Not in it: the pictures, videos and songs of your gallery, voices, models and Code projects.`);
    sc(step || 'row', { '': codeRow, show: codeShow, type: codeType }[step]);
    sm(c ? c.state : 'choose', c ? { running, done: made }[c.state] || bad : choose, c);
    const k = b && !busy ? b.state : opening ? 'open' + opening.path : ''; sb(k, b && !busy ? { running, looked, done }[b.state] || bad : opening ? unlock : null, b);
    drawFresh();
    const all = drives().flatMap(x => x.copies.map(y => ({ ...y, at: 'in ' + x.name }))).sort((x, y) => y.made - x.made); rows.set(all); there(kept, !!all.length, () => freshCard.after(kept));
    make.inert = !!(runs && !c); copies.inert = !!(runs || busy); make.classList.toggle('waits', make.inert); copies.classList.toggle('sf-waits', copies.inert);
  }
  async function places() { if (!here) { p = { places: [], need: 0 }; return; } p = await ask('safe/places', { ms: 60000 }); more = await Promise.all(more.map(x => send('place', { path: x.path }).catch(() => null))).then(l => l.filter(Boolean)); draw(); }
  async function load() {
    clearTimeout(again); if (!on) return;
    const was = job && job.state, n = heard, me = ++asked; let a;
    // How a copy ended is told once, and only this answer says it: one that doesn't come is asked for again, and the newest counts.
    try { a = await ask('safe'); } catch (e) { if (!g) none.fail(e, load); else if (me === asked) again = setTimeout(load, 3000); return; }
    if (me !== asked) return;
    g = a; if (n === heard) job = g.job; none.over(); draw();
    if (!p || (was === 'running' && !(job && job.state === 'running'))) places().catch(e => { if (!p) { p = { places: [], need: 0 }; draw(); } console.error(e.message); });
  }
  return {
    show() { on = true; return load(); },
    // Another part of Northstar is opened: the code doesn't wait behind it.
    hide() { on = false; if (step) { forget(); codes.replaceChildren(); draw(); } if (opening) { opening = null; draw(); } p = null; },
    live(kind) { if (kind !== 'manage' || !g) return; const j = live.manage && live.manage.safe || null, was = job && job.state; if (j && j.state === 'running') { job = { ...j }; heard++; if (!busy) draw(); } else if ((j && j.state) !== was || (j && j.do) !== (job && job.do)) { if (!busy) load(); } },
  };
} };
