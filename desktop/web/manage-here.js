// Manage: This Northstar (which one it is, whether it is all right, how it looks, setting it up again, the way back to today's Manage) and
// Advanced (the engines that do the work and where they are). Program: engine-room\src\manage\health.rs.
import { el, icon, button } from 'kit';
import { ask, post, row, list, words, dot, copy, come, leave, reveal, note, gap, toggle } from 'manage-kit';

const I = { good: '<path d="M5 12.5l4.5 4.5L19 7.5"/>', look: '<path d="M12 7v6M12 16.6v.1"/><circle cx="12" cy="12" r="9"/>', bad: '<path d="M12 9v5M12 17.1v.1M12 3.5L22 20H2z"/>' };
const day = ms => new Date(ms).toLocaleDateString(undefined, { year: 'numeric', month: 'long', day: 'numeric' });

function here(body, m) {
  const card = el('div', 'card'), lines = el('div', 'mg-lines'), hold = el('div', 'mg-hold');
  const v = row({ name: 'Northstar ' + m.info.version, note: dot(m.info.name, m.info.commit && 'build ' + m.info.commit.slice(0, 7)) });
  let good = null, open = null, asked = 0;
  const more = button('small', 'Show details', () => {   // a box of its own each time: one that is just leaving can't come back
    if (open) { leave(open); open = null; } else { hold.append(open = el('div')); open.append(lines); come(open); }
    more.setAttribute('aria-expanded', !!open); words(more.lastChild, open ? 'Hide details' : 'Show details');
  });
  const h = row({ d: I.good, name: 'Looking', note: '', acts: [more] }); h.row.id = 'mg-health'; h.t.setAttribute('role', 'status'); more.setAttribute('aria-expanded', 'false'); more.hidden = true;
  const again = button('small', 'Try again', () => load());
  const ll = list(lines, l => l.is + l.text, () => { const r = row({ d: I.good, name: '' }), raw = el('div', 'mg-raw'); r.t.append(raw); let was = 'good'; return { row: r.row, set(l) { words(r.name, l.text); raw.hidden = !l.more; raw.textContent = l.more; if (was !== l.is) { was = l.is; r.row.firstChild.replaceWith(icon(I[l.is])); } r.row.dataset.is = l.is; } }; });
  const press = (name, text, label, run) => { const b = button('small', label, run); b.setAttribute('aria-label', `${label}: ${name}`); return row({ name, note: text, acts: [b] }).row; };
  card.append(v.row, h.row, hold,
    press('Look and comfort', 'Text size, motion, hints and how sections open', 'Open', () => window.NorthstarFrame.settings()),
    press('Set up again', 'The first steps once more. Nothing you have is changed by looking', 'Open', () => m.today(api => api.setup({}))),
    press('The page of before', 'Settings as they were, if something is missing here', 'Open', () => m.go('manage', { today: true })));
  // This computer's own icons (gw\setup.ps1, /gw/shortcuts). Only the computer itself has a say in them, so elsewhere the switches aren't there.
  const icons = el('div'), turns = {}, taken = note('A "Northstar" icon that opens something else stays as it is. This one is called "Northstar on this computer".'); icons.id = 'mg-icons'; icons.hidden = taken.hidden = true;
  for (const [k, name, text] of [['desktop', 'Icon on the desktop', 'Opens Northstar on this computer'], ['start', 'Icon in the Start menu', 'So you can also find it by typing its name']]) icons.append(turns[k] = toggle(name, text, false, async on => shown(await post('/gw/shortcuts', { [k]: on }))));
  const shown = s => { for (const k in turns) turns[k].setAttribute('aria-checked', !!s[k]); taken.hidden = !s.taken; if (s.here) reveal(icons); else icons.hidden = true; };
  icons.append(taken); card.append(icons);
  body.append(card);
  function draw(o) {
    const n = o.lines.filter(l => l.is !== 'good'), is = n.some(l => l.is === 'bad') ? 'bad' : n.length ? 'look' : 'good';
    if (good !== is) { good = is; h.row.firstChild.replaceWith(icon(I[is])); } h.row.dataset.is = is;
    // One thing is said at once; for more there is the list.
    words(h.name, !n.length ? 'Good' : n.length === 1 ? n[0].text : `${n.length} things need a look`);
    h.say('note', dot(o.updated && 'Updated ' + day(o.updated), 'running since ' + new Date(o.since).toLocaleString(undefined, { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' })).replace(/^r/, 'R'));
    ll.set([...n, ...o.lines.filter(l => l.is === 'good')]); more.hidden = false; if (!more.isConnected) h.press(more);
  }
  async function load() {
    const me = ++asked;
    try { const o = await ask('health'); if (me === asked) draw(o); }
    catch (e) { if (me !== asked) return; words(h.name, 'Your computer didn\'t say how it is'); h.say('note', 'It may be starting again just now.'); h.press(again); good = null; h.row.firstChild.replaceWith(icon(I.look)); }
  }
  return { show() { load(); ask('/gw/shortcuts').then(shown, () => {}); } };   // today's gateway is starting: no switches this time
}

function advanced(body) {
  body.append(note('Which programs do the work, and where they are. Nothing here needs your attention.'));
  const card = el('div', 'card'), empty = note('No feature is installed yet. Add one under Features.'), none = gap(body, 'The programs'); card.hidden = empty.hidden = true; body.append(empty, card);
  const engines = list(card, e => e.key, e => {
    const b = el('div', 'eng'), top = el('div', 'eng-top'), v = el('small'), by = el('small', null, 'Powered by '), a = el('a', null, e.by.name), c = copy(e.path); a.href = e.by.url; a.target = '_blank'; a.rel = 'noopener'; by.append(a);
    top.append(el('b', null, e.name), v, by); b.append(top, c); c.lastChild.setAttribute('aria-label', `Copy the folder of ${e.name}`);
    return { row: b, set(e) { words(v, e.version ? 'Version ' + e.version : ''); v.hidden = !e.version; if (c.firstChild.textContent !== e.path) c.set(e.path); } };
  });
  async function load() {
    try { const l = (await ask('health/engines')).engines; none.over(); engines.set(l); empty.hidden = !!l.length; if (l.length) reveal(card); else card.hidden = true; } catch (e) { if (card.hidden) none.fail(e, load); }
  }
  return { show: load };
}
export default [{ id: 'here', title: 'This Northstar', make: here }, { id: 'advanced', title: 'Advanced', make: advanced }];
