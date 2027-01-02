// Manage: the features. A checklist: tick what you want, press Add, and only then something downloads. What is in has a trash can. Program:
// engine-room\src\manage\parts.rs (GET and POST /api/v1/manage/parts, news as live.manage.parts). Map: AGENTS.md "Code map".
import { el, icon, button } from 'kit';
import { live } from 'live';
import { say } from 'say';
import { D, list, row, bar, twice, words, size, many, dot, wrong, trouble, ask, post } from 'manage-kit';
import downloads, { lists, once, coming } from 'manage-down';
import { add as addModel } from 'manage-add';

const RUNS = { well: ['Runs well', 'good'], slowly: ['Runs, but slowly', 'soso'], no: ['No model fits yet', 'danger'] };
const MODEL = { llm: 'llm', code: 'llm', cad: 'llm', image: 'image', voice: 'voice', music: 'music' };   // which kind of model a feature needs
// Is a model for this feature on its way? Then it says how far, in place of the button that would get one.
const FOR = { image: ['image', 'edit', 'video'] }, due = p => p.in && !p.state && p.model === 'needs' ? coming(d => p.key === 'code' ? (d.use || []).includes('code') : (FOR[p.key] || [{ llm: 'chat', cad: 'chat' }[p.key] || p.key]).includes(d.feature)) : '';
const CHECK = '<path d="M5 12.5l4.5 4.5L19 7.5"/>';

const features = { id: 'features', title: 'Features', make(body, m) {
  const card = el('div', 'card'), foot = el('div', 'mg-foot'), room = el('p', 'note'), go = button('btn main', 'Add features', add), who = el('p', 'note'), says = el('div', 'sr-only'), ticked = new Set(), told = new Set(), { own, here } = m.info;
  let parts = null, free = null, busy = '', adding = false; room.setAttribute('role', 'status'); foot.hidden = who.hidden = true; foot.append(room, go); says.setAttribute('role', 'status'); body.append(card, foot, who, says);
  who.textContent = !own ? 'Only the owner of this computer can add or remove features, here or on a device with the same Tailscale account.' : here ? 'When you remove a feature, your files and your models stay.'
    : 'You can add features from this device. To remove one, open Northstar on the computer itself.';

  const load = once(async () => {
    try { const r = await ask('parts'); if (!r || !Array.isArray(r.parts)) throw new Error('The answer was empty.'); if (!parts) card.replaceChildren(); parts = r.parts; free = r.free; busy = r.busy || ''; }
    catch (e) { console.error(e); if (!parts) { card.replaceChildren(trouble('Your features', e, load)); } return; }
    for (const s of now()) { const p = parts.find(p => p.key === s.key); if (p) { p.state = s; told.add(s.key); } }
    for (const k of ticked) if (!parts.some(p => p.key === k && !p.in && !p.state)) ticked.delete(k);
    who.hidden = false; draw();
  });
  lists.hear.add(load);
  const now = () => (live.manage && live.manage.parts) || [];
  // The news: whole each time, and only of those that wait, run or failed. One that isn't in it any more is in, or left out: read it all again.
  function news() {
    if (!parts) return; let ended = false; const SAID = { waiting: 'waits for its turn', running: 'is being added', failed: 'couldn\'t be added' };
    for (const p of parts) { const s = now().find(s => s.key === p.key); if (s) { if (s.state !== (p.state && p.state.state)) says.textContent = `${p.name} ${SAID[s.state] || ''}`; p.state = s; told.add(p.key); } else if (told.delete(p.key)) { p.state = null; ended = true; } }
    draw(); if (ended) lists.again();
  }
  const rows = list(card, p => p.key, make);
  function draw() { rows.set(parts); sum(); }

  /* ---------------- how much, and is there room ---------------- */
  function sum() {
    const l = parts.filter(p => !p.in && !p.state && ticked.has(p.key)), get = l.reduce((a, p) => a + (p.get || 0), 0), some = l.some(p => p.get == null), short = free != null && get > free;
    foot.hidden = !own || !parts.some(p => !p.in && !p.state); room.classList.toggle('bad', short);
    words(room, short ? `There isn't enough room: ${size(get - free)} more is needed. Make room, or untick something.` : free != null ? `${size(free)} is free on this computer. Nothing downloads before you press Add.` : 'Nothing downloads before you press Add.');
    words(go.lastChild, adding ? 'Adding' : l.length ? `Add ${many(l.length, 'feature')}${get ? `, ${some ? 'at least ' : ''}${size(get)}` : ''}` : 'Add features'); go.disabled = adding || !l.length || short;
    return l;
  }
  async function add() {
    const l = sum(); if (go.disabled) return; adding = true; sum();
    for (const p of l) try { await post('parts', { key: p.key, do: 'add' }); ticked.delete(p.key); p.state = p.state || { state: 'waiting', text: '' }; draw(); } catch (e) { wrong(e, `${p.name} couldn't be added.`); break; }
    adding = false; await load();
  }

  /* ---------------- one feature ---------------- */
  function make(first) {
    const r = row({ cls: 'wide feat' }), t = button('feat-tick', '', turn), box = el('span', 'tick'), is = el('span', 'feat-in'), how = el('span', 'feat-how'), tag = el('span'), why = el('small'), by = el('small', 'feat-by'), line = el('small', 'feat-now'), m2 = bar(null); let p = first, sig = '';
    box.append(icon(CHECK)); t.append(box); t.setAttribute('role', 'checkbox'); is.append(icon(CHECK), el('span', 'sr-only', 'On this computer')); how.append(tag, why); r.row.prepend(t, is); r.t.append(line, m2, how, by); r.t.onclick = e => { if (!e.target.closest('a')) t.click(); };
    r.name.id = 'feat-' + p.key; r.note.id = r.name.id + '-about'; how.id = r.name.id + '-how'; t.setAttribute('aria-labelledby', r.name.id); t.setAttribute('aria-describedby', `${r.note.id} ${how.id}`); r.row.setAttribute('role', 'group'); r.row.setAttribute('aria-labelledby', r.name.id); r.row.dataset.key = p.key;
    if (p.by && p.by.name) { by.append('Powered by '); if (/^https:\/\//.test(p.by.url || '')) { const a = el('a', null, p.by.name); a.href = p.by.url; a.target = '_blank'; a.rel = 'noopener noreferrer'; by.append(a); } else by.append(p.by.name); }
    function turn() { if (p.in || p.state || !own) return; ticked.has(p.key) ? ticked.delete(p.key) : ticked.add(p.key); face(); sum(); }
    function face() { t.setAttribute('aria-checked', !!p.state || ticked.has(p.key)); t.disabled = !!p.state || !own; }
    const act = (label, what) => button('small', label, async e => { const b = e.currentTarget; b.disabled = true; try { await post('parts', { key: p.key, do: what }); } catch (x) { wrong(x); } b.disabled = false; load(); });
    async function remove() { await post('parts', { key: p.key, do: 'remove' }, { ms: 600000 }); say(`${p.name} is removed.`); lists.again(); }
    return {
      row: r.row, set(is2) {
        p = is2; const s = p.state, bad = s && s.state === 'failed', n = (s && s.total) || 0;
        r.name.textContent = p.name; r.say('note', p.about); t.hidden = p.in; is.hidden = !p.in; face(); r.row.classList.toggle('can', !p.in && !s && own);
        r.say('side', p.in ? p.keep == null ? 'Counting' : size(p.keep) : p.get == null ? '' : size(p.get));
        const runs = !p.in && !s && RUNS[p.runs]; how.hidden = !runs; if (runs) { tag.className = 'tag ' + runs[1]; tag.textContent = runs[0]; why.textContent = [p.why, p.runs === 'no' ? 'You can tick it and try anyway.' : ''].filter(Boolean).join(' '); }
        const way = due(p); line.hidden = !(s || way || p.in && p.stays); line.classList.toggle('bad', !!bad);
        words(line, !s ? way ? 'Its model: ' + way : p.in ? p.stays || '' : '' : bad ? `${s.error || 'It couldn\'t be added.'}${s.line ? ' This one needs an administrator: on the computer itself, run the line that installed Northstar once more.' : ''}`
          : dot(s.text || (s.state === 'waiting' ? 'Waiting for its turn' : 'Adding it'), n ? `${size(s.done)} of ${size(n)}` : s.done ? size(s.done) + ' so far' : ''));
        m2.hidden = !s || s.state !== 'running'; if (!m2.hidden) m2.set(n ? s.done / n : null);
        const now = [bad && s.again && !s.line && 'again', s && s.state !== 'running' && own && 'skip', p.in && !s && p.model === 'needs' && !way && MODEL[p.key] && 'model', p.in && !s && p.removable && here && own && 'trash'].filter(Boolean), had = r.acts.contains(document.activeElement);
        if (now.join() !== sig) {
          sig = now.join(); r.press(...now.map(k => k === 'again' ? act('Try again', 'add') : k === 'skip' ? act('Leave out', 'skip') : k === 'model' ? button('small', 'Add a model', () => addModel(MODEL[p.key], m)) : twice('Remove ' + p.name, D.trash, remove, { again: 'Press again to remove', busy: 'Removing' })));
          if (had) (r.acts.querySelector('button') || (t.hidden || t.disabled ? null : t))?.focus();
        }
        const can = r.acts.querySelector('.twice:not(.armed)'); if (can && can.textContent !== 'Removing') can.disabled = !!busy && busy !== p.key;
      },
    };
  }
  return { show: load, live(kind) { if (kind === 'manage') news(); else if (kind === 'downloads' && parts && parts.some(p => p.in && p.model === 'needs')) rows.set(parts); } };
} };
export default [downloads, features];
