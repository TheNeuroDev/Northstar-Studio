// Settings: Storage. Each drive that Northstar uses with a bar (Northstar's share in it), then a bar of what is inside that share, and each kind. The computer counts beside and keeps
// its last numbers, so they are here at once; they are counted again when they are old, or by a press. Program: engine-room\src\manage\storage.rs.
import { el, button } from 'kit';
import { live } from 'live';
import { ask, post, row, list, twice, words, reveal, size, many, dot, wrong, note, gap, D } from 'manage-kit';

export const ago = ms => { const m = Math.round((Date.now() - ms) / 60000); return m < 1 ? 'just now' : m < 60 ? many(m, 'minute') + ' ago' : m < 1440 ? many(Math.round(m / 60), 'hour') + ' ago' : many(Math.round(m / 1440), 'day') + ' ago'; };
const NOTES = { features: 'Engines, without models', copies: 'Previous versions of your data and of Northstar, kept for rollback', deleted: 'Deleted automatically after 30 days', logs: 'Diagnostic and network logs', northstar: 'Interface, settings and components' };

function disk(d0) {
  const c = el('div', 'card pad'), top = el('div', 'disk-top'), name = el('b'), left = el('span'), bar = el('div', 'disk'), keys = el('div', 'disk-key'); bar.setAttribute('role', 'img');
  const seg = {}, key = {}; for (const [k, t] of [['ours', 'Northstar'], ['rest', 'Everything else'], ['free', 'Free']]) { seg[k] = el('i', 'disk-' + k); const s = el('span'), n = el('span'); s.append(el('i', 'disk-' + k), n); key[k] = [n, t]; keys.append(s); if (k !== 'free') bar.append(seg[k]); }
  top.append(name, left); c.append(top, bar, keys);
  return { row: c, set({ d, counted }) {
    const ours = Math.min(d.ours, d.total - d.free), is = { ours, rest: d.total - d.free - ours, free: d.free };
    words(name, (/^\w:$/.test(d.name) ? 'Drive ' : '') + d.name); words(left, `${size(d.free)} free of ${size(d.total)}`);
    // Something that is there stays to be seen, however small it is.
    for (const k of ['ours', 'rest']) seg[k].style.width = is[k] ? Math.max(1, 100 * is[k] / d.total).toFixed(2) + '%' : '0';
    for (const k in key) words(key[k][0], `${key[k][1]} ${k === 'free' || counted ? size(is[k]) : '…'}`);
    bar.setAttribute('aria-label', `${d.name}: Northstar uses ${counted ? size(ours) : 'an amount still being calculated'}, everything else ${size(is.rest)}, ${size(d.free)} of ${size(d.total)} are free.`);
  } };
}

// What is inside Northstar's share, in six parts: each kind counts to one. In the order of the bar.
const PARTS = [['models', 'Models', ['models', 'image-models', 'sound-models']], ['engines', 'Engines', ['features']], ['made', 'Your creations', ['studio']], ['code', 'Code projects', ['code']], ['chats', 'Chats and memory', ['chats']], ['other', 'Other', null]];
function share() {
  const c = el('div', 'card pad'), top = el('div', 'disk-top'), sum = el('span'), bar = el('div', 'disk'), keys = el('div', 'disk-key'), seg = {}, key = {}, named = PARTS.flatMap(p => p[2] || []); bar.setAttribute('role', 'img'); c.dataset.part = 'share';
  for (const [k, t] of PARTS) { const s = el('span'), n = el('span'); seg[k] = el('i', 'disk-' + k); s.append(el('i', 'disk-' + k), n); key[k] = [n, t]; bar.append(seg[k]); keys.append(s); }
  top.append(el('b', null, 'Northstar'), sum); c.append(top, bar, keys);
  return { row: c, set(kinds, counted) {
    const is = {}; for (const [k, , l] of PARTS) is[k] = kinds.filter(x => l ? l.includes(x.key) : !named.includes(x.key)).reduce((n, x) => n + x.bytes, 0); const all = Object.values(is).reduce((a, b) => a + b, 0);
    words(sum, counted || all ? size(all) : '…'); for (const k in key) { words(key[k][0], `${key[k][1]} ${counted || is[k] ? size(is[k]) : '…'}`); seg[k].style.width = is[k] ? Math.max(1, 100 * is[k] / all).toFixed(2) + '%' : '0'; }
    bar.setAttribute('aria-label', counted ? `Northstar, ${size(all)}: ` + PARTS.map(([k, t]) => `${t} ${size(is[k])}`).join(', ') + '.' : 'Northstar: still being calculated.');
  } };
}
function make(body, m) {
  const disks = el('div', 'mg-body'), card = el('div', 'card'), foot = el('div', 'mg-acts'), when = note(''), again = button('btn', 'Recalculate', () => go({ do: 'count' })); const none = gap(body, 'Storage usage'), inside = share(); let now = null, asked = 0;
  when.setAttribute('role', 'status'); foot.append(again); disks.hidden = inside.row.hidden = card.hidden = true; body.append(disks, inside.row, card, when, foot);
  const dl = list(disks, x => x.d.name, x => disk(x.d));
  const kl = list(card, k => k.key, k => {
    const acts = []; if (k.open) { const b = button('small', 'Open', () => k.open === 'models' ? m.jump('models') : m.go(k.open)); b.setAttribute('aria-label', 'Open ' + k.name); acts.push(b); }
    const empty = k.key === 'deleted' && m.info.own ? twice('Delete now', D.trash, () => go({ do: 'empty' }), { cls: 'small', again: 'Press again to delete permanently', busy: 'Deleting' }) : null; if (empty) acts.push(empty);
    const r = row({ name: k.name, note: ' ', side: ' ', acts });
    r.row.dataset.k = k.key;
    return { row: r.row, set(k) { const known = now.counted || k.bytes; r.say('note', dot(NOTES[k.key], k.files && known ? many(k.files, 'file') : '', now.disks.length > 1 ? 'on ' + k.disk : '')); r.say('side', known ? size(k.bytes) : '…'); r.row.title = k.path; if (empty) empty.hidden = !k.files; } };
  });
  function draw(o) {
    none.over(); foot.hidden = when.hidden = false; now = o; again.hidden = !m.info.own; again.disabled = o.counting;
    dl.set(o.disks.map(d => ({ d, counted: o.counted || d.ours }))); inside.set(o.kinds, !!o.counted); kl.set(o.kinds); reveal(disks); reveal(inside.row); reveal(card);
    words(when, o.counting ? o.counted ? `Recalculating. Current figures are from ${ago(o.counted)}.` : 'Calculating. This can take a few minutes on a full drive and runs in the background.' : o.counted ? `Calculated ${ago(o.counted)}.` : 'Not calculated yet.');
  }
  async function go(what) { try { draw(await post('storage', what)); } catch (e) { load(); throw e; } }
  again.onclick = () => go({ do: 'count' }).catch(e => wrong(e, 'The calculation failed to start. Try again.'));
  async function load() { const me = ++asked; try { const o = await ask('storage'); if (me === asked) draw(o); } catch (e) { if (me === asked && !now) { foot.hidden = when.hidden = true; none.fail(e, load); } } }
  return {
    show: load,
    live(kind) { if (kind !== 'manage') return; const s = live.manage.storage; if (s) { asked++; draw(s); } else if (now?.counting) load(); },
  };
}
export default { id: 'storage', title: 'Storage', make };
