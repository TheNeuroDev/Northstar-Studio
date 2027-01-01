// Manage: your models, by what they are for, each with its size and a trash can; use, rename, delete, and one button to add one. Which
// files are one model: manage-group.js. Program: engine-room\src\models\files.rs (/gw/models...). Map: AGENTS.md "Code map".
import { el, button, sheet } from 'kit';
import { say } from 'say';
import { D, list, row, marks, twice, words, size, many, dot, wrong, trouble, note, ask } from 'manage-kit';
import { groups, held, bare, leaf } from 'manage-group';
import { lists, once, coming } from 'manage-down';
import { add } from 'manage-add';
import { pick, put, rules } from 'manage-find';

const RUNS = { well: ['Runs well', 'good'], slowly: ['Runs, but slowly', 'soso'], no: ['Not recommended', 'danger'] };
const send = (path, body) => ask('/gw/models/' + path, { body, ms: 120000 });

/* ---------------- how much of a chat it has in view ---------------- */
const SHORT = { slowly: 'slower', no: 'too long' }, inView = c => `Context: ${c.text}`;
let win = null;
// Automatic is what Northstar chose. Nothing changes before a press. What doesn't run here isn't offered, and the program says why it refuses one.
function context(it, load) {
  const w = win = win || sheet('context', 'Context', 'small-sheet side mg-add'), c = it.context, l = c.choices, hint = note(''); let now = c.set ? c.now : 0; hint.setAttribute('role', 'status');
  const own = now && !l.some(x => x.ctx === now) ? [[now, c.text]] : [], row = pick(`Context of ${it.name}`, [[0, 'Automatic', (l.find(x => x.best) || l[0]).text], ...own, ...l.map(x => [x.ctx, x.text, SHORT[x.runs]])], now, async v => {
    try { const a = v === now ? null : await send('context', { path: it.main.path, ctx: v || null }); now = v; words(hint, a ? [a.why, 'It counts from your next message.'].filter(Boolean).join(' ') : ''); if (a) await load(); } catch (e) { row.set(now); wrong(e); }
  });
  row.classList.add('wrap'); put(w.body, note(`How much of a chat ${it.name} has in view at once, in tokens. Longer takes more memory.${it.uses.includes('Chat') && it.uses.includes('Code') ? ' Chat and Code use it with the same length.' : ''}`), row, hint); w.open();
}

/* ---------------- censored or not, where nothing says it ---------------- */
let tell = null;
function label(it, load) {
  const w = tell = tell || sheet('label', 'Censored or uncensored?', 'small-sheet side mg-add'), row = pick(`Label of ${it.name}`, [['censored', 'Censored'], ['uncensored', 'Uncensored'], ['', 'Not labeled']], it.label, async v => {
    try { for (const f of it.own) await send('label', { kind: it.kind, path: f.path, label: v }); w.close(); await load(); document.querySelector(`.model[data-key="${CSS.escape(it.id)}"] .lbl`)?.focus({ preventScroll: true }); } catch (e) { row.set(it.label); wrong(e); }
  });
  row.classList.add('wrap'); put(w.body, note(`Nothing in ${it.name} says it, so you can. It is only a label: the model stays as it is.`), row); w.open();
}

export default { id: 'models', title: 'Models', make(body, m) {
  const top = el('div', 'mg-foot'), room = note('Reading your models'), box = el('div', 'mg-uses'), called = new Map(); let data = null;
  top.append(room, button('btn main', 'Add a model', () => add('', m), D.plus)); body.append(top, box);
  const load = once(async () => {
    let d; try { [d] = await Promise.all([ask('/gw/models', { ms: 60000 }), rules()]); if (!d || !d.llm) throw new Error('The answer was empty.'); }
    catch (e) { console.error(e); if (!data) { room.hidden = true; box.replaceChildren(trouble('Your models', e, load)); } return; }
    if (!data) box.replaceChildren(); data = d; draw();
  });
  lists.hear.add(load);
  const empty = note('No models yet. Press Add a model: Northstar finds ones that fit this computer, or takes your own.');
  const uses = list(box, g => g.id, use);
  // A model that got another name keeps its row, and a new one that has its old name gets one of its own.
  const key = it => called.get(it.id) || ([...called.values()].includes(it.id) ? it.id + ' (new)' : it.id);
  function draw() {
    const l = groups(data), n = l.reduce((a, g) => a + g.items.length, 0); room.hidden = !n;
    words(room, n ? many(n, 'model') : ''); if (n) empty.remove(); else box.before(empty);
    uses.set(l);
  }
  function use(g) {
    const n = el('div', 'mg-use'), h = el('h3'), t = document.createTextNode(''), s = el('small'), card = el('div', 'card'), own = note('Its program downloads these again when it needs them.'), rows = list(card, key, model); h.append(t, s); n.append(h, card, own); n.dataset.use = g.id;
    return { row: n, set(g) { t.data = g.title; s.textContent = g.uses.length ? '' : `${many(g.items.length, 'model')}, ${size(g.bytes)}`; own.hidden = !g.items.every(m => m.kind === 'engine'); rows.set(g.items); } };
  }

  // A model in parts is in the list with its first one: while the others come it says how far they are.
  const due = it => it.whole ? '' : coming(d => it.main && d.name === bare(it.main.path));

  /* ---------------- one model ---------------- */
  function model(first) {
    const r = row({ cls: 'wide model' }), tags = el('span', 'tags'), why = el('small'), view = button('small view', ' ', () => context(it, load)); let it = first, sig = '', typing = false; r.t.append(tags, view, why); view.title = 'Change how much of a chat it has in view'; r.row.setAttribute('role', 'group');
    const choice = () => it.whole && it.context && (it.context.choices || []).length > 0;
    const pen = () => r.acts.querySelector('[data-act="rename"]');
    function acts() {
      const f = it.main, roles = !f || !it.whole ? [] : it.kind === 'llm' ? ['Chat', 'Code'].filter(u => !it.uses.includes(u)) : /^upscale_models\/[^/]+\.(pth|safetensors)$/i.test(f.path) && !it.uses.includes('Upscale') ? ['Upscale'] : [];
      const now = JSON.stringify([it.id, it.name, roles, !!f]); if (now === sig) return; const had = sig && r.acts.contains(document.activeElement); sig = now;
      const l = roles.map(u => button('small', 'Use for ' + u, e => take(e.currentTarget, u)));
      if (f) { const p = button('ib', '', rename, D.pen); p.dataset.act = 'rename'; p.title = 'Rename'; p.setAttribute('aria-label', `Rename ${it.name}`); l.push(p); }
      r.press(...l, twice(`Delete ${it.name}`, D.trash, remove)); if (had) (r.acts.querySelector('button')).focus();
    }
    function set(is) {
      it = is; r.row.dataset.key = it.id; if (typing) return;   // what you are typing in stays as it is; the rest comes when you are done
      const f = it.main, state = f && f.runs && RUNS[f.runs]; r.name.textContent = it.name; r.row.setAttribute('aria-label', it.name); r.say('side', size(it.bytes));
      r.say('note', it.kind === 'engine' ? dot(it.by && `by ${it.by}`, it.shared && 'in the folder that other AI programs on this computer share') : it.lone ? 'It lets a chat model see images or hear sound. No model here goes with it.'
        : dot(f ? leaf(f.path).replace(/-\d{5}-of-\d{5}(?=\.)/, '') : many(it.files.length, 'file'), f && f.parts > 1 && `${f.parts} parts`, it.context && !choice() && inView(it.context), it.stays && !it.sees && `${many(it.stays, 'file')} shared with another model`));
      tags.replaceChildren(...[state, it.now && ['In use', ''], !it.whole && !due(it) && ['Not complete', 'soso']].filter(Boolean).map(([t, c]) => el('span', 'tag ' + c, t))); tags.hidden = !tags.children.length;
      view.hidden = !choice(); if (!view.hidden) { words(view.lastChild, inView(it.context)); view.setAttribute('aria-label', `${inView(it.context)}. Change it for ${it.name}`); }
      const d = due(it); why.textContent = d || (state && f.runs !== 'well' ? f.why || '' : ''); marks(r, it, it.label, it.whole && it.own && it.own.length ? () => label(it, load) : null); why.hidden = !why.textContent; acts();
    }
    async function take(b, u) {
      b.disabled = true; try { const a = await send('use', { role: u.toLowerCase(), path: it.main.path }); say(`${u} uses ${a.name || it.name} from now on.`); await load(); } catch (e) { wrong(e); } b.disabled = false;
    }
    // The first press on the trash can asks, the second deletes. If a setting uses it, the button says which, and one more press deletes it anyway.
    async function remove(sure) {
      const next = r.row.nextElementSibling || r.row.previousElementSibling; let a;
      try { a = await send(it.kind === 'engine' ? 'engine-delete' : 'delete', it.kind === 'engine' ? { key: it.key, dir: it.dir, force: sure } : { kind: it.kind, paths: it.goes.map(f => f.path), force: sure }); }
      catch (e) { if (e.status === 409 && e.data && e.data.used) return { sure: held(e.data.used) }; throw e; }
      if (a.failed && a.failed.length) say(a.failed[0].error, { kind: 'error' }); else say(`${it.name} is deleted.`);
      await load(); if (it.kind === 'engine') lists.again();
      if (document.activeElement === document.body) (next && next.isConnected && !next.inert ? next.querySelector('.twice') : top.querySelector('button')).focus({ preventScroll: true });   // the keyboard goes on at its neighbour
    }
    // In its place. Enter or Save keeps the new name, Esc only leaves the renaming. Nothing else saves it: no news, no press beside it.
    function rename() {
      const was = bare(it.main.path), old = it, inp = el('input'), keep = button('small main', 'Save', save), no = button('small', 'Cancel', end); let busy = false;
      typing = true; inp.type = 'text'; inp.value = was; inp.maxLength = 120; inp.spellcheck = false; inp.autocomplete = 'off'; inp.enterKeyHint = 'done'; inp.setAttribute('aria-label', `New name for ${it.name}`);
      r.name.hidden = r.marks.hidden = true; r.t.prepend(inp); r.press(keep, no); sig = ''; inp.focus(); inp.select();
      inp.onkeydown = e => { if (e.isComposing) return; if (e.key === 'Enter') { e.preventDefault(); save(); } if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); end(); } };
      function end() { typing = false; inp.remove(); r.name.hidden = false; r.marks.hidden = !r.marks.children.length; set(it); pen()?.focus({ preventScroll: true }); }
      async function save() {
        const to = inp.value.trim(); if (busy) return; if (!to || to === was) return end();
        busy = keep.disabled = inp.readOnly = true;
        try {
          const a = await send('rename', { kind: old.kind, path: old.main.path, to }), eye = old.sees && old.goes.length === 2 && old.goes.find(f => f.vision), id = `${old.kind}:${a.path}`;
          // The file that lets it see images is found by its name, so it is called after the model again.
          if (eye) await send('rename', { kind: 'llm', path: eye.path, to: bare(a.path) + '-mmproj' }).catch(e => console.error(e));
          const mine = key(old); for (const [k, v] of called) if (v === mine) called.delete(k); if (id !== mine) called.set(id, mine);
          await load(); end();
        } catch (e) { busy = keep.disabled = inp.readOnly = false; inp.focus(); wrong(e, 'The new name couldn\'t be saved. Nothing was changed.'); }
      }
    }
    return { row: r.row, set };
  }
  return { show(o) { const l = load(); if (o && o.add) add(o.add, m); return l; }, live(kind) { if (kind === 'downloads' && data && data.llm.files.some(f => f.complete === false)) draw(); } };
} };
