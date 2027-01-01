// Manage: This Northstar (which one it is, whether it is all right, how it looks, setting it up again, the way back to today's Manage) and
// Advanced (the engines that do the work, where they are, what they keep for themselves). Program: engine-room\src\manage\health.rs.
import { el, icon, button } from 'kit';
import { ask, row, list, words, size, dot, copy, come, leave, reveal, note } from 'manage-kit';

const I = { good: '<path d="M5 12.5l4.5 4.5L19 7.5"/>', look: '<path d="M12 7v6M12 16.6v.1"/><circle cx="12" cy="12" r="9"/>', bad: '<path d="M12 9v5M12 17.1v.1M12 3.5L22 20H2z"/>' };
const day = ms => new Date(ms).toLocaleDateString(undefined, { year: 'numeric', month: 'long', day: 'numeric' });

function here(body, m) {
  const card = el('div', 'card'), lines = el('div', 'mg-lines'), hold = el('div', 'mg-hold'), slot = el('div', 'mg-body'); slot.id = 'mg-uninstall-slot';
  const v = row({ name: 'Northstar ' + m.info.version, note: dot(m.info.name, m.info.commit && 'build ' + m.info.commit.slice(0, 7)) });
  let good = null, open = null, asked = 0;
  const more = button('small', 'Show details', () => {   // a box of its own each time: one that is just leaving can't come back
    if (open) { leave(open); open = null; } else { hold.append(open = el('div')); open.append(lines); come(open); }
    more.setAttribute('aria-expanded', !!open); words(more.lastChild, open ? 'Hide details' : 'Show details');
  });
  const h = row({ d: I.good, name: 'Looking…', note: '', acts: [more] }); h.row.id = 'mg-health'; h.t.setAttribute('role', 'status'); more.setAttribute('aria-expanded', 'false'); more.hidden = true;
  const again = button('small', 'Try again', () => load());
  const ll = list(lines, l => l.is + l.text, () => { const r = row({ d: I.good, name: '' }), raw = el('div', 'mg-raw'); r.t.append(raw); let was = 'good'; return { row: r.row, set(l) { words(r.name, l.text); raw.hidden = !l.more; raw.textContent = l.more; if (was !== l.is) { was = l.is; r.row.firstChild.replaceWith(icon(I[l.is])); } r.row.dataset.is = l.is; } }; });
  const press = (name, text, label, run) => { const b = button('small', label, run); b.setAttribute('aria-label', `${label}: ${name}`); return row({ name, note: text, acts: [b] }).row; };
  card.append(v.row, h.row, hold,
    press('Look and comfort', 'Text size, motion, hints and how sections open', 'Open', () => window.NorthstarFrame.settings()),
    press('Set up again', 'The first steps once more. Nothing you have is changed by looking', 'Open', () => m.today(api => api.setup({}))),
    press('Today\'s Manage', 'The page of before, if something is missing here', 'Open', () => m.go('manage', { today: true })));
  body.append(card, slot);
  function draw(o) {
    const n = o.lines.filter(l => l.is !== 'good'), is = n.some(l => l.is === 'bad') ? 'bad' : n.length ? 'look' : 'good';
    if (good !== is) { good = is; h.row.firstChild.replaceWith(icon(I[is])); } h.row.dataset.is = is;
    // One thing is said at once; for more there is the list.
    words(h.name, !n.length ? 'Everything is fine' : n.length === 1 ? n[0].text : `${n.length} things need a look`);
    h.say('note', dot(o.updated && 'Updated ' + day(o.updated), 'running since ' + new Date(o.since).toLocaleString(undefined, { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' })).replace(/^r/, 'R'));
    ll.set([...n, ...o.lines.filter(l => l.is === 'good')]); more.hidden = false; if (!more.isConnected) h.press(more);
  }
  async function load() {
    const me = ++asked;
    try { const o = await ask('health'); if (me === asked) draw(o); }
    catch (e) { if (me !== asked) return; words(h.name, 'Your computer didn\'t say how it is'); h.say('note', 'It may be starting again just now.'); h.press(again); good = null; h.row.firstChild.replaceWith(icon(I.look)); }
  }
  return { show: load };
}

function advanced(body) {
  body.append(note('Which programs do the work, and where they are. Nothing here needs your attention.'));
  const card = el('div', 'card'), own = el('div', 'mg-body'), h = el('h3', null, 'Models that the engines keep for themselves'), models = el('div', 'card'), gap = note('Looking…'); own.hidden = card.hidden = true; own.append(h, models); body.append(gap, card, own);
  const engines = list(card, e => e.key, e => {
    const b = el('div', 'eng'), top = el('div', 'eng-top'), v = el('small'), by = el('small', null, 'Powered by '), a = el('a', null, e.by.name), c = copy(e.path); a.href = e.by.url; a.target = '_blank'; a.rel = 'noopener'; by.append(a);
    top.append(el('b', null, e.name), v, by); b.append(top, c); c.lastChild.setAttribute('aria-label', `Copy the folder of ${e.name}`);
    return { row: b, set(e) { words(v, e.version ? 'Version ' + e.version : ''); v.hidden = !e.version; if (c.firstChild.textContent !== e.path) c.set(e.path); } };
  });
  const ml = list(models, x => x.key, () => { const r = row({ note: ' ', side: ' ' }); return { row: r.row, set(x) { words(r.name, x.name); r.say('note', x.of); r.say('side', size(x.bytes)); } }; });
  return {
    async show() {
      try { const o = await ask('health/engines'); engines.set(o.engines); if (o.engines.length) { reveal(card); if (gap.isConnected) leave(gap); } else words(gap, 'No feature is installed yet. Add one under Features.'); }
      catch { words(gap, 'Your computer didn\'t say which programs it has. Open Manage again to ask once more.'); }
      // Their sizes may take a moment: folders are added up for them. Without an answer this part just isn't there.
      try { const l = ((await ask('/gw/models', { ms: 120000 })).engines || []).flatMap(e => (e.parts.length ? e.parts : [{ dir: '', name: e.label, bytes: e.bytes }]).map(p => ({ key: e.key + '/' + p.dir, name: p.name, of: dot(e.used, p.in_use && 'in use', e.key === 'voice-shared' && 'in the folder that other AI programs share'), bytes: p.bytes }))); ml.set(l); if (l.length) reveal(own); else own.hidden = true; } catch {}
    },
  };
}
export default [{ id: 'here', title: 'This Northstar', make: here }, { id: 'advanced', title: 'Advanced', make: advanced }];
