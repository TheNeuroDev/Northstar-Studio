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
const called = k => KINDS.find(([id]) => id === k)[1];
const fits = (file, kind, folder) => fetch('/api/v1/models/what?' + new URLSearchParams({ name: file.name, for: kind, folder }), { method: 'POST', body: file.slice(0, 1 << 20), signal: AbortSignal.timeout(15000) }).then(r => r.ok ? r.json() : null).catch(() => null);
async function send(file, kind, folder, to, win) {
  win.close(); const llm = kind === 'llm', there = bring(file, llm ? 'llm' : 'image', folder, llm ? '' : kind, called(kind)); m.jump('downloads'); const r = await there; if (!r) return;
  const n = bare(file.name);
  try { for (const role of to) await ask('/gw/models/use', { body: { role, path: r.path }, ms: 60000 }); } catch (e) { wrong(e, `${n} is on your computer, but it couldn't be set as the model in use.`); }
  say(`${n} is on your computer, for ${called(kind)}.`, kind === 'upscale' ? { seconds: 20, action: { label: 'Use it for Upscale', run: () => ask('/gw/models/use', { body: { role: 'upscale', path: r.path }, ms: 60000 }).then(() => { say(`Upscale uses ${n} from now on.`); lists.again(); }, wrong) } } : {}); lists.again();
}
function own(box, kind, roles, offline, win) {
  const name = called(kind);
  if (kind === 'voice' || kind === 'music') return put(box, note(`${name} runs only the models made for its own program, so there is nothing to bring here. Find one that fits this computer instead.`));
  const llm = kind === 'llm', up = kind === 'upscale', f = el('input'), l = [], folder = () => up ? 'upscale_models' : llm ? '' : FOLDERS[0][0];
  let gone = false; end = () => { gone = true; };
  f.type = 'file'; f.hidden = true; f.setAttribute('aria-label', 'Model file');
  // Before anything is copied, the file itself says what it is, and so where it goes. Only what nobody can tell from it is asked.
  const told = el('div', 'offers'), pick1 = button('btn', 'Choose a file', () => f.click());
  const says = (t, ...acts) => { const n = el('p', acts.length ? '' : 'bad', t), d = el('div', 'mg-acts'); n.setAttribute('role', 'alert'); d.append(...acts); put(told, n, d); d.querySelector('button')?.focus(); };
  f.onchange = async () => {
    const file = f.files[0]; f.value = ''; if (!file) return; told.replaceChildren();
    const gguf = /\.gguf$/i.test(file.name), go = (k, at, to) => { if (k !== kind) w.turn(k, 'own'); send(file, k, at, to || roles(), win); }; if (!ENDS.test(file.name)) return void say('That is no model file. Its name should end in .gguf, .safetensors, .ckpt, .pt, .pth, .bin or .onnx.', { kind: 'error' });
    pick1.disabled = true; const r = await fits(file, kind, folder()); pick1.disabled = false; if (gone) return;
    // A language model in another form looks like a text encoder.
    if (llm && !gguf && r && (r.is === 'text' || r.ok && r.is)) return void say('Chat and Code run files that end in .gguf. Choose one of those.', { kind: 'error' });
    if (r && r.ok && r.is) return go(kind, folder(), r.is === 'eyes' ? [] : null);
    if (r && !r.ok) {
      // Voice and Music take no file of your own: there the list of what fits is the way. A text encoder is often a whole chat model.
      const t = r.to, list = t && (t.kind === 'voice' || t.kind === 'music'), part = !llm && !up && ['chat', 'eyes', 'finds'].includes(r.is);
      return says(r.say + (t && !list ? ` For: ${called(t.kind)}.` : ''), ...(t ? [button('btn main', t.label, () => list ? w.turn(t.kind, 'find') : go(t.kind, t.folder, r.is === 'eyes' ? [] : null))] : []), ...(part ? [button('btn', `Add it as a text encoder for ${name}`, () => go(kind, 'text_encoders'))] : []));
    }
    const can = KINDS.filter(([k]) => k === 'llm' ? gguf : k === 'upscale' ? /\.(pth|safetensors)$/i.test(file.name) : ['image', 'edit', 'video'].includes(k)), at = choose('Which part of an image or video model it is', FOLDERS, FOLDERS[0][0]);
    says('Northstar can\'t tell from this file what it is for. What is it for?', ...can.map(([k, t]) => button(k === kind ? 'btn main' : 'btn', t, () => go(k, k === 'llm' ? '' : k === 'upscale' ? 'upscale_models' : at.value)))); told.append(note('For Image, Edit and Video: which part of the model is it?'), at);
  };
  l.push(el('h3', null, 'A file on this device'));
  l.push(note('Northstar reads the file and puts it where it belongs. A copy goes to your computer; the file here stays as it is.'));
  if (!llm && !up) l.push(note('A model for pictures or video is often several files. With the link to its page, below, Northstar gets all of them and sets it up.'));
  l.push(pick1, f, told);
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
        see.disabled = true; try { const r = await ask(`/gw/picker?feature=${kind}&family=${encodeURIComponent(s.value)}&repo=${encodeURIComponent(repo)}`, { ms: 60000 }); if (!gone) put(res, ...((r && r.picks) || []).length ? r.picks.map(x => studio(x, { ...r, feature: kind })) : [bad((r && r.error) || 'No file there is one that this kind of model can use.')]); } catch (e) { wrong(e); } see.disabled = false;
      });
      const row = el('div', 'add-link'); row.append(s, see); return [note(`What is it made from? ${many(fam.length, 'kind')} can be set up.`), row, res];
    }
    const bad = t => { const n = el('p', 'bad', t); n.setAttribute('role', 'alert'); return n; };
    l.push(el('h3', null, 'A link'), note(llm ? 'To a model\'s page on huggingface.co, or to the .gguf file itself.' : up ? 'To the page of the upscaler, or to its file.' : 'To the model\'s page on huggingface.co, or to one file.'), line, out);
  }
  put(box, ...l);
}
