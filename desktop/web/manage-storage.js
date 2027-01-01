// Manage: Storage. Each disk that Northstar uses with a bar, and what takes the room, kind by kind. The computer counts beside and keeps
// its last numbers, so they are here at once; they are counted again when they are old, or by a press. Program: engine-room\src\manage\storage.rs.
import { el, button } from 'kit';
import { live } from 'live';
import { ask, post, row, list, twice, words, reveal, size, many, dot, wrong, note, D } from 'manage-kit';

export const ago = ms => { const m = Math.round((Date.now() - ms) / 60000); return m < 1 ? 'just now' : m < 60 ? many(m, 'minute') + ' ago' : m < 1440 ? many(Math.round(m / 60), 'hour') + ' ago' : many(Math.round(m / 1440), 'day') + ' ago'; };
const NOTES = { features: 'The programs that do the work, without your models', copies: 'Older versions of your data and of Northstar, so there is a way back', deleted: 'Goes by itself after 30 days', logs: 'What Northstar wrote down about its work', northstar: 'Its page, settings and small helpers' };

function disk(d0) {
  const c = el('div', 'card pad'), top = el('div', 'disk-top'), name = el('b'), left = el('span'), bar = el('div', 'disk'), keys = el('div', 'disk-key'); bar.setAttribute('role', 'img');
  const seg = {}, key = {}; for (const [k, t] of [['ours', 'Northstar'], ['rest', 'Everything else'], ['free', 'Free']]) { seg[k] = el('i', 'disk-' + k); const s = el('span'), n = el('span'); s.append(el('i', 'disk-' + k), n); key[k] = [n, t]; keys.append(s); if (k !== 'free') bar.append(seg[k]); }
  top.append(name, left); c.append(top, bar, keys);
  return { row: c, set({ d, counted }) {
    const ours = Math.min(d.ours, d.total - d.free), is = { ours, rest: d.total - d.free - ours, free: d.free };
    words(name, d.name); words(left, `${size(d.free)} free of ${size(d.total)}`);
    // Something that is there stays to be seen, however small it is.
    for (const k of ['ours', 'rest']) seg[k].style.width = is[k] ? Math.max(1, 100 * is[k] / d.total).toFixed(2) + '%' : '0';
    for (const k in key) words(key[k][0], `${key[k][1]} ${k === 'free' || counted ? size(is[k]) : '…'}`);
    bar.setAttribute('aria-label', `${d.name}: Northstar uses ${counted ? size(ours) : 'an amount that is being counted'}, everything else ${size(is.rest)}, ${size(d.free)} of ${size(d.total)} are free.`);
  } };
}

function make(body, m) {
  const disks = el('div', 'mg-body'), card = el('div', 'card'), foot = el('div', 'mg-acts'), when = note(''), again = button('btn', 'Count again', () => go({ do: 'count' })); let now = null, asked = 0;
  when.setAttribute('role', 'status'); foot.append(again); disks.hidden = card.hidden = true; body.append(disks, card, when, foot);
  const dl = list(disks, x => x.d.name, x => disk(x.d));
  const kl = list(card, k => k.key, k => {
    const acts = []; if (k.open) { const b = button('small', 'Open', () => k.open === 'models' ? m.jump('models') : m.go(k.open)); b.setAttribute('aria-label', 'Open ' + k.name); acts.push(b); }
    const empty = k.key === 'deleted' && m.info.own ? twice('Delete now', D.trash, () => go({ do: 'empty' }), { cls: 'small', again: 'Delete for good?', busy: 'Deleting' }) : null; if (empty) acts.push(empty);
    const r = row({ name: k.name, note: ' ', side: ' ', acts });
    r.row.dataset.k = k.key;
    return { row: r.row, set(k) { const known = now.counted || k.bytes; r.say('note', dot(NOTES[k.key], k.files && known ? many(k.files, 'file') : '', now.disks.length > 1 ? 'on ' + k.disk : '')); r.say('side', known ? size(k.bytes) : '…'); r.row.title = k.path; if (empty) empty.hidden = !k.files; } };
  });
  function draw(o) {
    now = o; again.hidden = !m.info.own; again.disabled = o.counting;
    dl.set(o.disks.map(d => ({ d, counted: o.counted || d.ours }))); kl.set(o.kinds); reveal(disks); reveal(card);
    words(when, o.counting ? o.counted ? `Counting again. These numbers are from ${ago(o.counted)}.` : 'Counting for the first time. On a full disk that takes a few minutes, and you can go on meanwhile.' : o.counted ? `Counted ${ago(o.counted)}.` : 'Not counted yet.');
  }
  async function go(what) { try { draw(await post('storage', what)); } catch (e) { load(); throw e; } }
  again.onclick = () => go({ do: 'count' }).catch(e => wrong(e, 'Counting didn\'t start. Try again.'));
  // The first time there is something to say when it fails; later the last numbers stay.
  async function load() { const me = ++asked; try { const o = await ask('storage'); if (me === asked) draw(o); } catch (e) { if (me !== asked) return; words(when, 'Your computer didn\'t say how full it is. Open Manage again to ask once more.'); } }
  return {
    show: load,
    live(kind) { if (kind !== 'manage') return; const s = live.manage.storage; if (s) { asked++; draw(s); } else if (now?.counting) load(); },
  };
}
export default { id: 'storage', title: 'Storage', make };
