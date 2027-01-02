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
const FOLDERS = [['diffusion_models', 'Model'], ['text_encoders', 'Text encoder'], ['vae', 'VAE']];
let w = null, kind = 'llm', way = 'find', end = () => {}, m = null;

export function add(k, from) {
  m = from; if (KINDS.some(([id]) => id === k)) { kind = k; way = 'find'; } w = w || build(); w.draw(true); w.win.open();
}
function choose(what, options, value) { const s = el('select'); s.setAttribute('aria-label', what); for (const [v, t] of options) { const o = el('option', null, t); o.value = v; s.append(o); } s.value = value; return s; }
function build() {
  const win = sheet('add-model', 'Add a model', 'small-sheet side mg-add'), kinds = pick('Purpose', KINDS, kind, v => { kind = v; draw(); }), box = el('div', 'add-box'), use = el('label', 'add-use');
  kinds.classList.add('wrap');
  const ways = pick('Source', [['find', 'Compatible models'], ['own', 'Bring your own model']], way, v => { way = v; draw(); });
  const role = choose('Use it for', [['chat,code', 'Chat and Code'], ['chat', 'Chat'], ['code', 'Code'], ['', 'None, add only']], ''); use.append(el('span', null, 'Use it for'), role); win.body.append(kinds, ways, use, box);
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
// What a file is and where it goes, from its first bytes, before all of it is copied (engine-room\src\models\what.rs): { ok } or why not, with
// what else it fits. Where nobody can tell, it asks (ask). No answer at all: null, and the copy is looked at on its way in.
const called = k => KINDS.find(([id]) => id === k)[1], feature = k => k === 'llm' ? 'chat' : k, kindOf = f => f === 'chat' || f === 'code' ? 'llm' : f;   // Chat and Code take the same ones
async function look(file, kind) {
  for (let n = 1 << 20; ;) {
    let r, d; try { r = await fetch('/gw/models/look?' + new URLSearchParams({ name: file.name, size: file.size, for: feature(kind) }), { method: 'POST', body: file.slice(0, n), signal: AbortSignal.timeout(60000) }); d = await r.json(); } catch { return null; }
    if (!r.ok) return { ok: false, fits: [], error: d.error }; if (!(d.more > n)) return d; n = d.more;
  }
}
async function send(file, kind, where, to, win) {
  win.close(); const there = bring(file, { for: feature(kind), ...where }, called(kind)); m.jump('downloads'); const r = await there; if (!r) return;
  const n = bare(file.name);
  try { for (const role of to) await ask('/gw/models/use', { body: { role, path: r.path }, ms: 60000 }); } catch (e) { wrong(e, `${n} was added but could not be set as the active model.`); }
  say(`${n} added for ${called(kind)}.`, kind === 'upscale' ? { seconds: 20, action: { label: 'Use it for Upscale', run: () => ask('/gw/models/use', { body: { role: 'upscale', path: r.path }, ms: 60000 }).then(() => { say(`Upscale now uses ${n}.`); lists.again(); }, wrong) } } : {}); lists.again();
}
function own(box, kind, roles, offline, win) {
  const name = called(kind);
  if (kind === 'voice' || kind === 'music') return put(box, note(`${name} supports only models made for its engine. Select a compatible model instead.`));
  const llm = kind === 'llm', up = kind === 'upscale', f = el('input'), l = [], folder = () => up ? 'upscale_models' : llm ? '' : FOLDERS[0][0];
  let gone = false; end = () => { gone = true; };
  f.type = 'file'; f.hidden = true; f.setAttribute('aria-label', 'Model file');
  // Before anything is copied, the file itself says what it is, and so where it goes. Only what nobody can tell from it is asked.
  const told = el('div', 'offers'), pick1 = button('btn', 'Choose a file', () => f.click());
  const says = (t, ...acts) => { const n = el('p', acts.length ? '' : 'bad', t), d = el('div', 'mg-acts'); n.setAttribute('role', 'alert'); d.append(...acts); put(told, n, d); d.querySelector('button')?.focus(); };
  f.onchange = async () => {
    const file = f.files[0]; f.value = ''; if (!file) return; told.replaceChildren();
    const go = (k, where = {}) => { if (k !== kind) w.turn(k, 'own'); send(file, k, where, r && r.what === 'eyes' ? [] : roles(), win); };
    pick1.disabled = true; const r = await look(file, kind); pick1.disabled = false; if (gone) return;
    if (!r || r.ok) return go(kind);
    if (!r.ask) {
      // Voice and Music take no file of your own: there the list of what fits is the way. A text encoder is often a whole chat model.
      const text = !llm && !up && ['language', 'language-parts', 'eyes'].includes(r.what);
      return says(r.error, ...[...new Set((r.fits || []).map(kindOf))].map((k, i) => r.kind ? button(i ? 'btn' : 'btn main', `Add to ${called(k)}`, () => go(k)) : button('btn main', `Show models for ${called(k)}`, () => w.turn(k, 'find'))), ...(text ? [button('btn', `Add as a text encoder for ${name}`, () => go(kind, { kind: 'image', folder: 'text_encoders' }))] : []));
    }
    const gguf = /\.gguf$/i.test(file.name), can = KINDS.filter(([k]) => k === 'llm' ? gguf : k === 'upscale' ? /\.(pth|safetensors)$/i.test(file.name) : ['image', 'edit', 'video'].includes(k)), at = choose('Component type of an image or video model', FOLDERS, FOLDERS[0][0]);
    says('The purpose of this file could not be identified. Select one.', ...can.map(([k, t]) => button(k === kind ? 'btn main' : 'btn', t, () => go(k, k === 'llm' ? { kind: 'llm' } : { kind: 'image', folder: k === 'upscale' ? 'upscale_models' : at.value })))); told.append(note('For Image, Edit and Video: select the component type.'), at);
  };
  l.push(el('h3', null, 'Local file'));
  l.push(note('Northstar identifies the model and copies it to the PC. The original file is unchanged.'));
  if (!llm && !up) l.push(note('Image and video models often consist of several files. A link to the model page retrieves all of them.'));
  l.push(pick1, f, told);
  if (!offline) {
    const url = el('input'), out = el('div', 'offers'), go = button('btn', 'Check', check), line = el('div', 'add-link'); url.type = 'url'; url.placeholder = 'https://huggingface.co/...'; url.spellcheck = false; url.autocomplete = 'off'; url.setAttribute('aria-label', 'Link to the model'); url.onkeydown = e => { if (e.key === 'Enter' && !e.isComposing) check(); }; line.append(url, go);
    async function check() {
      const p = pasted(url.value); if (!p) return put(out, bad('Invalid link. Enter the full address, starting with https://.'));
      go.disabled = true; const b = bar(null); b.setAttribute('aria-label', 'Reading the page'); put(out, b);
      try { const r = await (p.file ? file(p.file) : page(p)); if (!gone && r) put(out, ...r); } catch (e) { if (!gone) { out.replaceChildren(); wrong(e, 'The page could not be read. Nothing was changed.'); } } go.disabled = false;
    }
    async function file(href) {
      const to = roles(); await post('/gw/models/download', { kind: llm ? 'llm' : 'image', url: href, folder: folder(), ...(to.length && { use: to }) }); url.value = '';
      return [note(`Download started. Progress is shown at the top of Settings.${up ? ' Select Use for Upscale when it completes.' : ''}`)];
    }
    async function page(p) {
      await rules();
      if (llm) { if (!p.repo) return [bad('Supported links: model pages on huggingface.co and direct file links.')]; const r = pageOf(p.repo, await filesOf(p.repo), roles); return r.length ? r : [bad('No compatible file on this page. Chat requires a GGUF file.')]; }
      // Which files belong together depends on the kind of model it is made from.
      const fam = (await search(kind)).families || []; if (!fam.length) return [bad(`Importing ${NOUN[kind]} models is not supported here.`)];
      const words = f => (f.label || '').toLowerCase().split(/[^a-z0-9]+/).filter(x => x.length > 1), t = url.value.toLowerCase(), like = f => words(f).filter(x => t.includes(x)).length / (words(f).length || 1), s = choose('Base model', fam.map(f => [f.id, f.label]), fam.slice().sort((a, b) => like(b) - like(a))[0].id), res = el('div', 'offers'), repo = p.repo || p.page;
      const see = button('btn', 'Show files', async () => {
        see.disabled = true; try { const r = await ask(`/gw/picker?feature=${kind}&family=${encodeURIComponent(s.value)}&repo=${encodeURIComponent(repo)}`, { ms: 60000 }); if (!gone) put(res, ...((r && r.picks) || []).length ? r.picks.map(x => studio(x, { ...r, feature: kind })) : [bad((r && r.error) || 'No compatible file for this model type.')]); } catch (e) { wrong(e); } see.disabled = false;
      });
      const row = el('div', 'add-link'); row.append(s, see); return [note(`Select the base model. ${many(fam.length, 'type')} supported.`), row, res];
    }
    const bad = t => { const n = el('p', 'bad', t); n.setAttribute('role', 'alert'); return n; };
    l.push(el('h3', null, 'A link'), note(llm ? 'A model page on huggingface.co, or a direct link to a .gguf file.' : up ? 'The upscaler\'s page, or a direct file link.' : 'A model page on huggingface.co, or a direct file link.'), line, out);
  }
  put(box, ...l);
}
