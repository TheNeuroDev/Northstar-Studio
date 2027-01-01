// Manage > Add a model: one window for every kind. Find one that fits this computer (manage-find.js), or bring your own: a file on this
// device, or a link. No license is filtered, only named. Map: AGENTS.md "Code map".
import { el, button, sheet } from 'kit';
import { live } from 'live';
import { say } from 'say';
import { note, bar, wrong, many, ask, post } from 'manage-kit';
import { pasted, bare } from 'manage-group';
import { bring, lists } from 'manage-down';
import { find, pick, put, rules, filesOf, pageOf, search, studio, NOUN } from 'manage-find';

const KINDS = [['llm', 'Chat and Code'], ['image', 'Image'], ['edit', 'Edit'], ['video', 'Video'], ['upscale', 'Upscale'], ['voice', 'Voice'], ['music', 'Music']];
const FOLDERS = [['diffusion_models', 'The model itself'], ['text_encoders', 'Its text encoder'], ['vae', 'Its VAE, which turns the result into a picture']];
const ENDS = /\.(gguf|safetensors|ckpt|pt|pth|bin|onnx)$/i;
let w = null, kind = 'llm', way = 'find', end = () => {}, m = null;

export function add(k, from) {
  m = from; if (KINDS.some(([id]) => id === k)) { kind = k; way = 'find'; } w = w || build(); w.draw(true); w.win.open();
}
function choose(what, options, value) { const s = el('select'); s.setAttribute('aria-label', what); for (const [v, t] of options) { const o = el('option', null, t); o.value = v; s.append(o); } s.value = value; return s; }
function build() {
  const win = sheet('add-model', 'Add a model', 'small-sheet side mg-add'), kinds = pick('What the model is for', KINDS, kind, v => { kind = v; draw(); }), box = el('div', 'add-box'), use = el('label', 'add-use');
  kinds.classList.add('wrap');
  const ways = pick('How to get it', [['find', 'Find one that fits this computer'], ['own', 'Bring your own model']], way, v => { way = v; draw(); });
  const role = choose('Use it for', [['chat,code', 'Chat and Code'], ['chat', 'Chat'], ['code', 'Code'], ['', 'Nothing yet, only add it']], ''); use.append(el('span', null, 'Use it for'), role); win.body.append(kinds, ways, use, box);
  win.d.addEventListener('close', () => { if (!win.d.open) { end(); end = () => {}; box.replaceChildren(); } });
  const roles = () => kind === 'llm' ? role.value.split(',').filter(Boolean) : [];
  function draw(anew) {
    end(); end = () => {}; const offline = m.info.offline === true; if (offline) way = 'own'; ways.hidden = offline; kinds.set(kind); ways.set(way);
    // The first chat model is used right away; a further one only when you say so.
    if (anew) role.value = live.status && live.status.chat_model ? '' : 'chat,code';
    use.hidden = kind !== 'llm';
    if (way === 'find') end = find(box, kind, { roles, jump: () => { win.close(); m.jump('features'); } }); else own(box, kind, roles, offline, win);
  }
  return { win, draw, turn(k, v) { kind = k; way = v; draw(); } };
}

/* ---------------- bring your own ---------------- */
// What a file is and whether it belongs there, by its first bytes: { ok, is, say, to } (engine-room\src\models\what.rs). No answer: null, and
// the computer looks again while it arrives.
const fits = (file, kind, folder) => fetch('/api/v1/models/what?' + new URLSearchParams({ name: file.name, for: kind, folder }), { method: 'POST', body: file.slice(0, 1 << 20), signal: AbortSignal.timeout(15000) }).then(r => r.ok ? r.json() : null).catch(() => null);
async function send(file, kind, folder, to, win) {
  win.close(); const llm = kind === 'llm', there = bring(file, llm ? 'llm' : 'image', folder, llm ? '' : kind); m.jump('downloads'); const r = await there; if (!r) return;
  const n = bare(file.name);
  try { for (const role of to) await ask('/gw/models/use', { body: { role, path: r.path }, ms: 60000 }); } catch (e) { wrong(e, `${n} is on your computer, but it couldn't be set as the model in use.`); }
  say(`${n} is on your computer.`, kind === 'upscale' ? { seconds: 20, action: { label: 'Use it for Upscale', run: () => ask('/gw/models/use', { body: { role: 'upscale', path: r.path }, ms: 60000 }).then(() => { say(`Upscale uses ${n} from now on.`); lists.again(); }, wrong) } } : {}); lists.again();
}
function own(box, kind, roles, offline, win) {
  const name = KINDS.find(([k]) => k === kind)[1];
  if (kind === 'voice' || kind === 'music') return put(box, note(`${name} runs only the models made for its own program, so there is nothing to bring here. Find one that fits this computer instead.`));
  const llm = kind === 'llm', up = kind === 'upscale', f = el('input'), l = [], what = !llm && !up ? choose('What this file is', FOLDERS, FOLDERS[0][0]) : null, folder = () => up ? 'upscale_models' : what ? what.value : '';
  let gone = false; end = () => { gone = true; };
  f.type = 'file'; f.hidden = true; f.setAttribute('aria-label', 'Model file');
  // Before anything is copied, the file itself says what it is.
  const told = el('div', 'offers'), pick1 = button('btn', 'Choose a file', () => f.click());
  f.onchange = async () => {
    const file = f.files[0]; f.value = ''; if (!file) return; told.replaceChildren(); pick1.disabled = true;
    const r = ENDS.test(file.name) ? await fits(file, kind, folder()) : null; pick1.disabled = false; if (gone) return;
    if (!ENDS.test(file.name) || llm && !/\.gguf$/i.test(file.name) && (!r || r.ok || r.is === 'text')) return void say(llm ? 'Chat and Code run files that end in .gguf. Choose one of those.' : 'That is no model file. Its name should end in .safetensors, .gguf, .ckpt, .pt, .pth, .bin or .onnx.', { kind: 'error' });
    if (!r || r.ok) return send(file, kind, folder(), r && r.is === 'eyes' ? [] : roles(), win);
    const n = el('p', 'bad', r.say + (r.to ? ` ${r.to.label} instead?` : '')); n.setAttribute('role', 'alert'); put(told, n, ...(r.to ? [button('btn main', r.to.label, () => {
      // Voice and Music take no file of your own: there the list of what fits is the way.
      const k = r.to.kind, list = k === 'voice' || k === 'music'; w.turn(k, list ? 'find' : 'own'); if (!list) send(file, k, r.to.folder, roles(), win);
    })] : [])); told.querySelector('button')?.focus();
  };
  l.push(el('h3', null, 'A file on this device'));
  if (what) l.push(note('A model for pictures or video is often several files. With the link to its page, below, Northstar gets all of them and sets it up. A single file is only put in its place.'), what);
  l.push(note(llm ? 'It ends in .gguf. A copy goes to your computer; the file here stays as it is.' : 'A copy goes to your computer; the file here stays as it is.'), pick1, f, told);
  if (!offline) {
    const url = el('input'), out = el('div', 'offers'), go = button('btn', 'Look', check), line = el('div', 'add-link'); url.type = 'url'; url.placeholder = 'https://huggingface.co/...'; url.spellcheck = false; url.autocomplete = 'off'; url.setAttribute('aria-label', 'Link to the model'); url.onkeydown = e => { if (e.key === 'Enter' && !e.isComposing) check(); }; line.append(url, go);
    async function check() {
      const p = pasted(url.value); if (!p) return put(out, bad('That is no link to a model. Paste the whole address, starting with https://.'));
      go.disabled = true; const b = bar(null); b.setAttribute('aria-label', 'Looking'); put(out, b);
      try { const r = await (p.file ? file(p.file) : page(p)); if (!gone && r) put(out, ...r); } catch (e) { if (!gone) { out.replaceChildren(); wrong(e, 'That page couldn\'t be read. Nothing was changed.'); } } go.disabled = false;
    }
    async function file(href) {
      const to = roles(); await post('/gw/models/download', { kind: llm ? 'llm' : 'image', url: href, folder: folder(), ...(!llm && { for: kind }), ...(to.length && { use: to }) }); url.value = '';
      return [note(`It downloads now. You can follow it at the top of Manage.${up ? ' Once it is there, press Use for Upscale at its row.' : ''}`)];
    }
    async function page(p) {
      await rules();
      if (llm) { if (!p.repo) return [bad('Northstar can read pages on huggingface.co, or take the link to the file itself.')]; const r = pageOf(p.repo, await filesOf(p.repo), roles); return r.length ? r : [bad('There is no file on that page that Chat can run. Look for one whose name ends in GGUF.')]; }
      // Which files belong together depends on the kind of model it is made from.
      const fam = (await search(kind)).families || []; if (!fam.length) return [bad(`Northstar can't set up ${NOUN[kind]} models here.`)];
      const words = f => (f.label || '').toLowerCase().split(/[^a-z0-9]+/).filter(x => x.length > 1), t = url.value.toLowerCase(), like = f => words(f).filter(x => t.includes(x)).length / (words(f).length || 1), s = choose('What it is made from', fam.map(f => [f.id, f.label]), fam.slice().sort((a, b) => like(b) - like(a))[0].id), res = el('div', 'offers'), repo = p.repo || p.page;
      const see = button('btn', 'Show its files', async () => {
        see.disabled = true; try { const r = await ask(`/gw/picker?feature=${kind}&family=${encodeURIComponent(s.value)}&repo=${encodeURIComponent(repo)}`, { ms: 60000 }); if (!gone) put(res, ...((r && r.picks) || []).length ? r.picks.map(x => studio(x, { ...r, feature: kind }, '', '', true)) : [bad((r && r.error) || 'No file there is one that this kind of model can use.')]); } catch (e) { wrong(e); } see.disabled = false;
      });
      const row = el('div', 'add-link'); row.append(s, see); return [note(`What is it made from? ${many(fam.length, 'kind')} can be set up.`), row, res];
    }
    const bad = t => { const n = el('p', 'bad', t); n.setAttribute('role', 'alert'); return n; };
    l.push(el('h3', null, 'A link'), note(llm ? 'To a model\'s page on huggingface.co, or to the .gguf file itself.' : up ? 'To the page of the upscaler, or to its file.' : 'To the model\'s page on huggingface.co, or to one file.'), line, out);
  }
  put(box, ...l);
}
