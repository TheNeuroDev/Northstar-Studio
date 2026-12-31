// Manage > Add a model: the ones that fit this computer. Which to suggest first and why are the rules of the page of before (rank.js,
// fit.js, picker.js: plain scripts, fetched when you first ask). Program: engine-room\src\models\find.rs. Map: AGENTS.md "Code map".
/* global Rank, Fit, Picker */
import { el, button } from 'kit';
import { live } from 'live';
import { say } from 'say';
import { row, bar, note, size, dot, words, wrong, trouble, ask, post } from 'manage-kit';
import { bare, both } from 'manage-group';
import { open } from 'manage-down';

const HAVE = { rank: () => typeof Rank !== 'undefined', fit: () => typeof Fit !== 'undefined', picker: () => typeof Picker !== 'undefined' };
export async function rules() {
  for (const k in HAVE) if (!HAVE[k]()) await new Promise((ok, no) => { const s = el('script'); s.src = import.meta.resolve(k); s.onload = ok; s.onerror = () => { s.remove(); no(new Error(`${k}.js didn't come`)); }; document.head.append(s); });
}
const look = (path, ms = 180000) => ask(path, { ms }).then(r => { if (!r || typeof r !== 'object') throw new Error('The answer was empty or cut off.'); return r; });
// Another content in the same place: it fades in.
export function put(box, ...l) { box.replaceChildren(...l); if (document.documentElement.dataset.motion !== 'off' && box.animate) box.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 200 }); }
export function pick(what, options, value, fn) {
  const g = el('div', 'choice-row'); g.setAttribute('role', 'group'); g.setAttribute('aria-label', what);
  for (const [v, text, more] of options) { const b = button('', text, () => { g.set(v); fn(v); }); if (more) b.append(el('small', null, more)); b.of = v; g.append(b); }
  g.set = v => { for (const b of g.children) b.setAttribute('aria-pressed', b.of === v); }; g.set(value); return g;
}

/* ---------------- one press, one download ---------------- */
const going = new Map();   // what was pressed -> { id, at }; at 0: still asking
// start() answers the number of the download, or null when all of it was here already.
export function getter(key, name, verb, start, main) {
  const b = button('small' + (main ? ' main' : ''), verb, async () => {
    if (going.has(key)) return; const g = { id: '', at: 0 }; going.set(key, g); b.look();
    try { const id = await start(); if (id == null) { going.delete(key); say(`${name} is ready.`); } else { g.id = id; g.at = Date.now(); say(`Downloading ${name}. You can follow it at the top of Manage.`); } } catch (e) { going.delete(key); wrong(e, `${name} couldn't be downloaded. Nothing was changed.`); }
    b.look(); setTimeout(b.look, 8100);
  });
  b.dataset.get = key; b.verb = v => { verb = v; b.classList.toggle('main', !!main && v !== 'Try anyway'); b.look(); };
  b.look = () => {
    const g = going.get(key), d = g && ((live.downloads && live.downloads.list) || []).find(d => d.id === g.id); if (g && g.at && (d ? !open(d) && d.state !== 'paused' : Date.now() - g.at > 8000)) going.delete(key);
    const is = going.get(key), text = is ? is.at ? 'Downloading' : 'Starting' : d && d.state === 'done' ? 'On this computer' : verb; words(b.lastChild, text); b.disabled = b.off || !!is || text === 'On this computer'; b.setAttribute('aria-label', `${text === 'Try anyway' ? 'Try anyway: download' : text}: ${name}`);
  };
  b.verb(verb); return b;
}
const verb = s => s === 'slowly' || s === 'no' ? 'Try anyway' : 'Download', TAG = { well: 'good', slowly: 'soso', no: 'danger' };
export function offer({ name, role, runs, why, reason, side, bits = [], tags = [], more = [], b }) {
  const r = row({ name, side, cls: 'wide offer', acts: [b] }), how = el('span', 'tags'); r.row.setAttribute('role', 'group'); r.row.setAttribute('aria-label', name); if (role) r.t.prepend(el('small', 'offer-role', role));
  const say1 = el('small'), set = (s, w) => { how.replaceChildren(...[Rank.RUNS[s] && [Rank.RUNS[s], TAG[s]], ...tags].filter(Boolean).map(([t, c]) => el('span', 'tag ' + (c || ''), t))); how.hidden = !how.children.length; say1.textContent = w || ''; say1.hidden = !w; };
  r.note.remove(); set(runs, why); r.t.append(how, say1); if (reason) r.t.append(el('small', null, reason)); const l = dot(...bits); if (l) r.t.append(el('small', null, l)); r.t.append(...more); r.again = set; return r;
}

/* ---------------- a chat model ---------------- */
export async function fetchChat(repo, all, f, name, roles, ctx) {
  let id = ''; for (const j of Fit.jobs(repo, all, f, name, true, roles.join(','), ctx)) { const r = await post('/gw/models/download', j); id = id || (r && r.id) || ''; } return id;
}
export const filesOf = repo => look('/gw/models/hf?repo=' + encodeURIComponent(repo), 40000).then(r => r.files || []);
const LENGTH = { well: 'There is enough memory for this length too.', slowly: 'This length needs more memory, so replies come slower.', no: 'This length needs more memory than there is.' };
function chat(x, sys, roles) {
  const m = x.m, name = Fit.friendly(m.name), all = (Array.isArray(m.contexts) ? m.contexts : []).filter(c => c && c.ctx > 0), best = all.find(c => c.best) || all[0]; let ctx = best;
  const pages = c => c.pages ? `about ${c.pages.toLocaleString()} pages` : '', how = () => [(ctx && Rank.RUNS[ctx.runs] && ctx.runs) || Rank.runs(m), ctx && ctx !== best ? ctx.why || LENGTH[ctx.runs] : Rank.llmWhy(m, sys)];
  const more = []; if (all.length > 1) { const w = el('div', 'offer-len'); w.append(el('small', null, 'How much it reads at once'), pick(`How much ${name} reads at once`, all.map(c => [c, c.name || String(c.ctx), pages(c)]), best, c => { ctx = c; r.again(...how()); b.verb(verb(how()[0])); })); more.push(w); }
  const b = getter('llm ' + m.name, name, verb(how()[0]), async () => {
    for (const repo of m.repos) { const l = await filesOf(repo), f = Fit.choose(l, m.quant); if (f) return fetchChat(repo, m.caps.includes('vision') ? l : l.filter(f => !/mmproj/i.test(f.path)), f, name, roles(), ctx && ctx.ctx); }
    throw Object.assign(new Error('no file'), { status: 404, data: { error: `No file of ${name} was found to download. Try another one.` } });
  }, !!x.label);
  const r = offer({ name, role: x.label, runs: how()[0], why: how()[1], reason: x.reason, side: typeof m.bytes === 'number' ? size(m.bytes) : `about ${size(Fit.about(m))}`, tags: [m.caps.includes('vision') && ['Can see images'], m.open === null && ['Not known if censored']].filter(Boolean), bits: [m.license ? `License: ${m.license}` : 'No license listed', x.label ? '' : m.name], more, b });
  return r.row;
}
/* ---------------- a model for pictures, video, sound ---------------- */
export function studio(p, r, role, about, own) {
  const name = p.label + (p.quant ? ' ' + p.quant : ''), runs = Rank.runs(p), left = typeof p.left === 'number' ? p.left : p.bytes, more = []; let lang = null;
  if (p.languages && p.languages.length) {
    const names = new Intl.DisplayNames([navigator.language || 'en'], { type: 'language' }); lang = el('select'); lang.setAttribute('aria-label', 'Language it speaks');
    for (const c of p.languages) { const o = el('option', null, names.of(c) || c); o.value = c; lang.append(o); } lang.value = p.languages.includes('en') ? 'en' : p.languages[0]; more.push(lang);
  }
  if (/^https:\/\//.test(p.link || '')) { const a = el('a', null, 'Its page'); a.href = p.link; a.target = '_blank'; a.rel = 'noopener noreferrer'; more.unshift(a); }
  const b = getter(p.id, name, verb(runs), async () => { const a = await post(r.install || '/gw/picker/install', { id: p.id, feature: r.feature, ...(lang && { language: lang.value }) }) || {}; return a.id || ((a.tasks || []).length ? '' : null); }, !!role);
  if (p.disk_ok === false) { b.off = true; b.look(); more.push(el('small', 'bad', 'There isn\'t enough free room on this computer for it.')); }
  return offer({ name, role, runs, why: Rank.studioWhy(p, r.vram_gb), reason: about || p.about, side: left === 0 ? 'Here already' : left ? size(left) : '', b, more,
    tags: [own && p.open === true && ['Uncensored'], p.new && ['New', 'good'], p.nc && ['Non-commercial'], p.gated && ['Needs a Hugging Face token', 'soso'], !p.official && ['Community'], p.open === null && /^(image|edit|video)$/.test(r.feature) && ['Not known if censored']].filter(Boolean),
    bits: [p.license ? `License: ${p.license}` : 'No license listed', p.uploader && `by ${p.uploader}`, left && left < p.bytes && 'the rest is here already'] }).row;
}

/* ---------------- the list ---------------- */
export const NOUN = { llm: 'chat', image: 'picture', edit: 'editing', video: 'video', upscale: 'upscaling', voice: 'voice', music: 'music' };
export const search = (kind, again) => look(`/gw/picker?feature=${kind}${again ? '&refresh=1' : ''}`).then(r => ({ ...r, feature: kind }));
// Draws into box; what it answers ends it. Every opening asks anew, so one that failed is tried again.
export function find(box, kind, { roles, jump }) {
  let gone = false, free = false, shown = 0; const off = live.on(k => { if (k === 'downloads') for (const b of box.querySelectorAll('[data-get]')) b.look(); });
  const all = el('div', 'offers');
  async function load(again) {
    const w = el('div', 'looking'), b = bar(null); w.setAttribute('role', 'status'); b.setAttribute('aria-label', 'Looking'); w.append(el('p', null, `Looking for ${NOUN[kind]} models that fit this computer.`), note(kind === 'llm' ? 'It compares them with your graphics card, memory and free room.' : 'The first time takes about half a minute.'), b); put(box, w);
    let r; try { await rules(); r = kind === 'llm' ? await look('/gw/models/fit') : await search(kind, again); if (!gone) (kind === 'llm' ? language : other)(r); } catch (e) { console.error(e); if (!gone) put(box, trouble('The suggestions', e, () => load(true))); }
  }
  // Censored or uncensored: one choice for every kind, kept by the program for the next time and the next device.
  function half(r, draw) {
    if (typeof r.open_first !== 'boolean' || !/^(llm|image|edit|video)$/.test(kind)) return { node: '', of: l => l, none: null };
    free = r.open_first; const node = pick('Which models to show', [[false, 'Censored'], [true, 'Uncensored']], free, turn);
    function turn(v) { free = v; node.set(v); shown = 0; draw(); post('/api/v1/models/open', { open: v }).catch(e => wrong(e, 'This choice couldn\'t be kept for the next time.')); }
    return { node, of: l => l.filter(m => (m.open === true) === free), none: () => { const n = el('div', 'none'); n.append(note(`No ${free ? 'uncensored' : 'censored'} ${NOUN[kind]} model was found.`), button('small', free ? 'Show the censored ones' : 'Show the uncensored ones', () => { turn(!free); node.querySelector('[aria-pressed="true"]').focus(); })); return n; } };
  }
  const press = (text, busy, run, cls = 'btn') => { const b = button(cls, text, async () => { b.disabled = true; words(b.lastChild, busy); try { await run(); if (!gone) load(); } catch (e) { wrong(e); } b.disabled = false; words(b.lastChild, text); }); return b; };
  function language(r) {
    if (!r.installed) return put(box, note('Suggestions come from llmfit, a small free program that compares your graphics card and memory with a list of models. It sends nothing about your computer.'), press('Get it, about 10 MB', 'Getting it', () => post('/gw/models/fit/install', {}, { ms: 900000 }), 'btn main'));
    const s = r.system || {}, list = (r.models || []).filter(m => !/embed|rerank/i.test((m.category || '') + ' ' + m.name)), q = el('input'), rest = el('div', 'offers'), h = half(r, draw); q.type = 'search'; q.placeholder = 'Search by name'; q.setAttribute('aria-label', 'Search models by name'); q.oninput = () => { shown = 12; others(); };
    let l = [], top = [];
    function draw() { l = h.of(list); top = Fit.picks(l); q.hidden = true; q.value = ''; put(all, ...(top.length ? top.map(x => chat(x, s, roles)) : [h.none && list.length ? h.none() : note('The list came back empty. Get the newest one below, or bring your own model.')])); others(); }
    function others() {
      const names = new Set(top.map(x => x.m.name)), want = q.value.trim().toLowerCase().split(/\s+/), f = l.filter(m => !names.has(m.name) && want.every(w => m.name.toLowerCase().includes(w))).sort(Rank.compare), had = rest.contains(document.activeElement), from = rest.querySelectorAll('.mrow').length;
      rest.replaceChildren(...f.slice(0, shown).map(m => chat({ m }, s, roles))); if (shown && !f.length) rest.append(note('No model in the list has that name.'));
      if (f.length > shown) rest.append(button('btn wide', shown ? `Show more (${f.length - shown})` : `Show all ${f.length} others`, () => { shown += 12; q.hidden = false; others(); }));
      if (had) (rest.querySelectorAll('.mrow')[from]?.querySelector('[data-get]') || q).focus();
    }
    draw(); put(box, h.node, note(`For ${s.gpu || 'this computer'}${s.vram_gb ? ` (${s.vram_gb} GB)` : ''} with ${Math.round(s.ram_gb || 0)} GB of memory.${r.listed ? ` List from ${r.listed}.` : ''}`), all, q, rest, press('Get the newest list, about 23 MB', 'Getting it', () => post('/gw/models/fit/catalog', {}, { ms: 300000 }), 'small'));
  }
  function other(r) {
    const name = kind[0].toUpperCase() + kind.slice(1);
    if (r.engine === false) { const b = button('btn main', 'Show the features', jump); return put(box, note(`${name} isn't on this computer yet. Add it under Features first, then pick its model here.`), b); }
    if (r.source === 'none' || r.error) { const n = el('div', 'none'); n.append(note(r.error || 'The search found nothing this time.'), button('btn', 'Try again', () => load(true))); return put(box, n); }
    const h = half(r, draw), bad = (r.families || []).filter(f => !f.ok).map(f => f.label), place = p => ['well', 'slowly', '', 'no'].indexOf(Rank.runs(p));
    function draw() {
      const l = h.of(r.picks || []), top = Picker.three(l, r.families), names = new Set(top.map(x => x.p.id)), rest = l.filter(p => !names.has(p.id)).sort((a, b) => place(a) - place(b) || (b.downloads || 0) - (a.downloads || 0));
      put(all, ...(top.length ? top.map(x => studio(x.p, r, x.size, x.about)) : [h.none && (r.picks || []).length ? h.none() : note('No model was found this time.')]));
      if (rest.length) { const b = button('btn wide', `Show ${rest.length} more`, () => { b.replaceWith(...rest.map(p => studio(p, r))); all.children[top.length]?.querySelector('[data-get]')?.focus(); }); all.append(b); }
    }
    const old = kind === 'video' && live.status && live.status.installed && live.status.installed.video;
    draw(); put(box, h.node, note(dot(r.note || '', old ? 'A new video model takes the place of the one you have. The old files stay.' : '') || 'Sizes count everything that the model needs.'), all, bad.length ? note(`Not found this time: ${both(bad)}.`) : '', button('small', 'Search again', () => load(true)));
  }
  load(); return () => { gone = true; off(); };
}
// All files on one page that Chat can run, the one to start with first.
export function pageOf(repo, all, roles) {
  const first = Fit.choose(all, ''), l = Fit.mains(all).sort((a, b) => (b === first) - (a === first) || (a.bytes || 0) - (b.bytes || 0)), eyes = all.some(f => /mmproj/i.test(f.path));
  return l.map(f => { const name = bare(f.path); return offer({ name, role: f === first && l.length > 1 ? 'A good one to start with' : '', side: size(Fit.bytesOf(all, f, true)), tags: eyes ? [['Can see images']] : [], b: getter(`${repo} ${f.path}`, name, 'Download', () => fetchChat(repo, all, f, name, roles()), f === first) }).row; });
}
