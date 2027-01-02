// Settings > Advanced, Diagnostic log: what went wrong in the last week, in plain words, newest first; the folder of the logs; and a text for a bug report that
// has no name, folder, file or address of yours in it (the computer takes them out: engine-room\src\manage\clean.rs). For the owner
// only. Nothing is sent from here. Program: engine-room\src\manage\logs.rs.
import { el, button } from 'kit';
import { ask, post, row, list, words, many, dot, copy, come, leave, reveal, note, gap, wrong } from 'manage-kit';

const when = ms => new Date(ms).toLocaleString(undefined, { weekday: 'short', month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' });

function make(body, m, { show }) {
  if (!m.info.own) { show(false); return {}; }   // another account's device: the computer wouldn't answer it
  let now = null; const none = gap(body, 'Logs'), lead = note('Reading the last 7 days'), card = el('div', 'card'), acts = el('div', 'mg-acts'), place = el('div', 'mg-hold'), said = el('div', 'mg-hold');
  card.hidden = true;
  const rows = list(card, i => i.text, i => {
    const more = button('small', 'Show details', () => {
      const open = raw.hidden; more.setAttribute('aria-expanded', open); words(more.lastChild, open ? 'Hide details' : 'Show details');
      if (open) reveal(raw); else leave(raw, () => { raw.hidden = true; });
    }), r = row({ name: i.text, acts: [more] }), raw = el('div', 'mg-raw'); raw.hidden = true; r.t.append(raw); more.setAttribute('aria-expanded', 'false'); more.setAttribute('aria-label', `Show details: ${i.text}`);
    return { row: r.row, set(i) { r.say('note', dot(when(i.at), i.times > 1 && many(i.times, 'time'))); const t = i.lines.map(l => `${new Date(l.at).toLocaleTimeString()}  ${l.text}`).join('\n'); if (raw.textContent !== t) raw.textContent = t; } };
  });
  const report = () => [`Northstar ${m.info.version} (${m.info.commit})`, ...now.items.map(i => `${new Date(i.at).toISOString().slice(0, 16).replace('T', ' ')}Z  ${i.text}${i.times > 1 ? ` (${i.times} times)` : ''}\n${i.lines.map(l => '  ' + l.text).join('\n')}`)].join('\n\n');
  let box = null; const get = button('btn', 'Copy for a bug report', async () => {
    const text = report(); let ok = true; if (!box) { said.append(box = el('div', 'lo-said')); const t = el('textarea', 'raw'), a = el('a', null, 'Open GitHub'); t.rows = 9; t.setAttribute('aria-label', 'Copied text'); a.href = 'https://github.com/TheNeuroDev/Northstar-Studio/issues/new'; a.target = '_blank'; a.rel = 'noopener noreferrer'; const n = note('Bug reports are public. Names, folders and addresses are removed where detected: review the text before posting. Northstar sends nothing itself. '); n.append(a); box.append(t, n); box.text = t; }
    const fresh = !box.text.value; box.text.value = text; if (fresh) come(box);
    try { await navigator.clipboard.writeText(text); } catch { ok = false; box.text.focus(); box.text.select(); }
    words(get.lastChild, ok ? 'Copied' : 'Marked: copy it'); setTimeout(() => words(get.lastChild, 'Copy for a bug report'), 2500);
  });
  let path = null; const open = button('btn', 'Open folder', async () => {
    try { await post('logs/open'); } catch (e) { if (e.status !== 409) return wrong(e); if (!path) { place.append(path = copy(now.folder)); path.lastChild.setAttribute('aria-label', 'Copy the folder of the logs'); come(path); } }   // started before anybody signed in: no window of its own
  });
  acts.append(get, open); acts.hidden = true;
  body.append(lead, card, acts, place, said, note('Records errors and their time. Contains no prompts, chats or generated content.'));
  async function load() {
    try { now = await ask('logs'); none.over(); } catch (e) { if (!now) { lead.hidden = true; none.fail(e, load); } return; }
    const gone = now.unread || [], unread = gone.length ? `The log can't be read completely (${gone.join(', ')}), so errors may be missing.` : '';
    lead.hidden = false; words(lead, now.items.length ? `Errors recorded in the last ${now.days} days. ${now.left ? `${many(now.left, 'more kind is', 'more kinds are')} listed only in the log folder. ` : ''}No action is required while Northstar works normally.${unread && ' ' + unread}` : unread ? unread : `No errors in the last ${now.days} days.`);
    rows.set(now.items); if (now.items.length) reveal(card); else card.hidden = true;
    get.hidden = !now.items.length; open.hidden = !now.folder; if (!get.hidden || !open.hidden) reveal(acts); else acts.hidden = true;
  }
  return { show: load };
}
export default { id: 'logs', title: 'Diagnostic log', make };
