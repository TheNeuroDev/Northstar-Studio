// Manage > Add a model: the ones that fit this computer. Which to suggest first and why are the rules of the page of before (rank.js,
// fit.js, picker.js: plain scripts, fetched when you first ask). Program: engine-room\src\models\find.rs. Map: AGENTS.md "Code map".
/* global Rank, Fit, Picker */
import { el, button, come } from 'kit';
import { live } from 'live';
import { say } from 'say';
import { row, marks, bar, note, size, kilo, dot, words, wrong, trouble, ask, post } from 'manage-kit';
import { bare, both } from 'manage-group';
import { open } from 'manage-down';

window.el = el;   // fit.js draws the small pictures beside a name with it
const HAVE = { rank: () => typeof Rank !== 'undefined', fit: () => typeof Fit !== 'undefined', picker: () => typeof Picker !== 'undefined' };
async function bringAll() {
  for (const k in HAVE) if (!HAVE[k]()) await new Promise((ok, no) => { const s = el('script'); s.src = import.meta.resolve(k); s.onload = ok; s.onerror = () => { s.remove(); no(new Error(`${k}.js didn't come`)); }; document.head.append(s); });
}
let here = null; export const rules = () => here = here || bringAll().catch(e => { here = null; throw e; });   // once; when one didn't come, the next question fetches what is missing
const look = (path, ms = 180000) => ask(path, { ms }).then(r => { if (!r || typeof r !== 'object') throw new Error('The answer was empty or cut off.'); return r; });
// Another content in the same place: it fades in.
export function put(box, ...l) { box.replaceChildren(...l); come(box, { from: 'none' }); }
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
    try { const id = await start(); if (id == null) { going.delete(key); say(`${name} is ready.`); } else { g.id = id; g.at = Date.now(); if (!document.body.classList.contains('setting')) say(`Downloading ${name}. Progress is shown in Activity.`); } } catch (e) { going.delete(key); wrong(e, `${name} could not be downloaded. Nothing was changed.`); }
    b.look(); setTimeout(b.look, 8100);
  });
  b.dataset.get = key; b.verb = v => { verb = v; b.classList.toggle('main', !!main && v !== 'Try anyway'); b.look(); };
  b.look = () => {
    const g = going.get(key), d = g && ((live.downloads && live.downloads.list) || []).find(d => d.id === g.id); if (g && g.at && (d ? !open(d) && d.state !== 'paused' : Date.now() - g.at > 8000)) going.delete(key);
    const is = going.get(key), text = is ? is.at ? 'Downloading' : 'Starting' : d && d.state === 'done' ? 'Installed' : verb; words(b.lastChild, text); b.disabled = b.off || !!is || text === 'Installed'; b.setAttribute('aria-label', `${text === 'Try anyway' ? 'Try anyway: download' : text}: ${name}`);
  };
  b.verb(verb); return b;
}
const verb = s => s === 'slowly' || s === 'no' ? 'Try anyway' : 'Download', TAG = { well: 'good', slowly: 'soso', no: 'danger' };
export function offer({ name, role, runs, why, reason, side, bits = [], tags = [], takes, open, more = [], b }) {   // open: true, false, or null where nobody knows
  const r = row({ name, side, cls: 'wide offer', acts: [b] }), how = el('span', 'tags'); r.row.setAttribute('role', 'group'); r.row.setAttribute('aria-label', name); if (role) r.t.prepend(el('small', 'offer-role', role));
  const say1 = el('small'), set = (s, w) => { how.replaceChildren(...[Rank.RUNS[s] && [Rank.RUNS[s], TAG[s]], ...tags].filter(Boolean).map(([t, c]) => el('span', 'tag ' + (c || ''), t))); how.hidden = !how.children.length; say1.textContent = w || ''; say1.hidden = !w; };
  r.note.remove(); marks(r, { takes }, open == null ? null : open ? 'uncensored' : 'censored'); set(runs, why); r.t.append(how, say1); if (reason) r.t.append(el('small', null, reason)); const l = dot(...bits); if (l) r.t.append(el('small', null, l)); r.t.append(...more); r.again = set; return r;
}

/* ---------------- a chat model ---------------- */
export async function fetchChat(repo, all, f, name, roles, ctx) {
  let id = ''; for (const j of Fit.jobs(repo, all, f, name, true, roles.join(','), ctx)) { const r = await post('/gw/models/download', j); id = id || (r && r.id) || ''; } return id;
}
export const filesOf = repo => look('/gw/models/hf?repo=' + encodeURIComponent(repo), 40000).then(r => r.files || []);
const LENGTH = { well: 'Fits in available memory.', slowly: 'Exceeds VRAM. Responses are slower.', no: 'Exceeds available memory.' };
function chat(x, sys, roles) {
  const m = x.m, name = Fit.friendly(m.name), all = (Array.isArray(m.contexts) ? m.contexts : []).filter(c => c && c.ctx > 0), best = all.find(c => c.best) || all[0]; let ctx = best;
  const how = () => [(ctx && Rank.RUNS[ctx.runs] && ctx.runs) || Rank.runs(m), ctx && ctx !== best ? ctx.why || LENGTH[ctx.runs] : Rank.llmWhy(m, sys)];
  const more = []; if (all.length > 1) { const w = el('div', 'offer-len'); w.append(el('small', null, 'Context'), pick(`Context of ${name}`, all.map(c => [c, kilo(c.ctx)]), best, c => { ctx = c; r.again(...how()); b.verb(verb(how()[0])); })); more.push(w); }
  const b = getter('llm ' + m.name, name, verb(how()[0]), async () => {
    for (const repo of m.repos) { const l = await filesOf(repo), f = Fit.choose(l, m.quant); if (f) return fetchChat(repo, m.caps.includes('vision') ? l : l.filter(f => !/mmproj/i.test(f.path)), f, name, roles(), ctx && ctx.ctx); }
    throw Object.assign(new Error('no file'), { status: 404, data: { error: `No compatible file of ${name} found.` } });
  }, !!x.label);
  const r = offer({ name, role: x.label || m.tag_text, runs: how()[0], why: how()[1], reason: x.reason || m.tag_why, side: typeof m.bytes === 'number' ? size(m.bytes) : `about ${size(Fit.about(m))}`, takes: m.takes, open: m.open, bits: [all.length === 1 && `Context: ${kilo(best.ctx)}`, m.license ? `License: ${m.license}` : 'No license listed', x.label ? '' : m.name], more, b });
  return r.row;
}
/* ---------------- a model for pictures, video, sound ---------------- */
const LIMITS = /^(llm|image|edit|video)$/;   // where censored or not means something
export function studio(p, r, role, about) {
  const name = p.label + (p.quant ? ' ' + p.quant : ''), runs = Rank.runs(p), left = typeof p.left === 'number' ? p.left : p.bytes, more = []; let lang = null;
  if (p.languages && p.languages.length) {
    const names = new Intl.DisplayNames([navigator.language || 'en'], { type: 'language' }); lang = el('select'); lang.setAttribute('aria-label', 'Language');
    for (const c of p.languages) { const o = el('option', null, names.of(c) || c); o.value = c; lang.append(o); } lang.value = p.languages.includes('en') ? 'en' : p.languages[0]; more.push(lang);
  }
  if (/^https:\/\//.test(p.link || '')) { const a = el('a', null, 'Model page'); a.href = p.link; a.target = '_blank'; a.rel = 'noopener noreferrer'; more.unshift(a); }
  const b = getter(p.id, name, verb(runs), async () => { const a = await post(r.install || '/gw/picker/install', { id: p.id, feature: r.feature, ...(lang && { language: lang.value }) }) || {}; return a.id || ((a.tasks || []).length ? '' : null); }, !!role);
  if (p.disk_ok === false) { b.off = true; b.look(); more.push(el('small', 'bad', 'Insufficient disk space on this PC.')); }
  return offer({ name, role: role || p.tag_text, runs, why: Rank.studioWhy(p, r.vram_gb), reason: about || p.tag_why || p.about, side: left === 0 ? 'Installed' : left ? size(left) : '', b, more, takes: p.takes,
    open: LIMITS.test(r.feature) ? p.open : null, tags: [p.new && ['New', 'good'], p.nc && ['Non-commercial'], p.gated && ['Requires a Hugging Face token', 'soso'], !p.official && ['Community']].filter(Boolean),
    bits: [p.license ? `License: ${p.license}` : 'No license listed', p.uploader && `by ${p.uploader}`, left && left < p.bytes && 'remaining files installed'] }).row;
}

/* ---------------- the list ---------------- */
export const NOUN = { llm: 'chat', image: 'picture', edit: 'editing', video: 'video', upscale: 'upscaling', voice: 'voice', music: 'music' };
export const search = (kind, again) => look(`/gw/picker?feature=${kind}${again ? '&refresh=1' : ''}`).then(r => ({ ...r, feature: kind }));
// Draws into box; what it answers ends it. Every opening asks anew, so one that failed is tried again.
export function find(box, kind, { roles, jump }) {
  let gone = false, shown = 0; const off = live.on(k => { if (k === 'downloads') for (const b of box.querySelectorAll('[data-get]')) b.look(); });
  const all = el('div', 'offers');
  async function load(again) {
    const w = el('div', 'looking'), b = bar(null); w.setAttribute('role', 'status'); b.setAttribute('aria-label', 'Searching'); w.append(el('p', null, `Searching for compatible ${NOUN[kind]} models.`), note(kind === 'llm' ? 'Compares models with the GPU, memory and free disk space.' : 'The first search takes about 30 seconds.'), b); put(box, w);
    let r; try { await rules(); r = kind === 'llm' ? await look('/gw/models/fit') : await search(kind, again); if (!gone) (kind === 'llm' ? language : other)(r); } catch (e) { console.error(e); if (!gone) put(box, trouble('The suggestions', e, () => load(true))); }
  }
  // All in one list, each with its label. What is suggested first is a censored one, as long as there is any (decided by the owner).
  const first = l => { const c = l.filter(m => m.open !== true); return c.length ? c : l; };
  const press = (text, busy, run, cls = 'btn') => { const b = button(cls, text, async () => { b.disabled = true; words(b.lastChild, busy); try { await run(); if (!gone) load(); } catch (e) { wrong(e); } b.disabled = false; words(b.lastChild, text); }); return b; };
  function language(r) {
    if (!r.installed) return put(box, note('Recommendations are calculated locally by llmfit, a free tool that compares the GPU and memory with a model list. It sends no data about this PC.'), press('Download, about 10 MB', 'Getting it', () => post('/gw/models/fit/install', {}, { ms: 900000 }), 'btn main'));
    const s = r.system || {}, list = (r.models || []).filter(m => !/embed|rerank/i.test((m.category || '') + ' ' + m.name)), q = el('input'), rest = el('div', 'offers'); q.type = 'search'; q.placeholder = 'Search by name'; q.setAttribute('aria-label', 'Search models by name'); q.oninput = () => { shown = 12; others(); };
    const top = Fit.picks(first(list)); q.hidden = true; put(all, ...(top.length ? top.map(x => chat(x, s, roles)) : [note('The model list is empty. Download the latest list below, or bring your own model.')]));
    function others() {
      const names = new Set(top.map(x => x.m.name)), want = q.value.trim().toLowerCase().split(/\s+/), f = list.filter(m => !names.has(m.name) && want.every(w => m.name.toLowerCase().includes(w))).sort(Rank.compare), had = rest.contains(document.activeElement), from = rest.querySelectorAll('.mrow').length;
      rest.replaceChildren(...f.slice(0, shown).map(m => chat({ m }, s, roles))); if (shown && !f.length) rest.append(note('No model matches this name.'));
      if (f.length > shown) rest.append(button('btn wide', shown ? `Show more (${f.length - shown})` : `Show all ${f.length} models`, () => { shown += 12; q.hidden = false; others(); }));
      if (had) (rest.querySelectorAll('.mrow')[from]?.querySelector('[data-get]') || q).focus();
    }
    others(); put(box, note(`For ${s.gpu || 'this hardware'}${s.vram_gb ? ` (${s.vram_gb} GB)` : ''} with ${Math.round(s.ram_gb || 0)} GB of memory.${r.listed ? ` List from ${r.listed}.` : ''}`), all, q, rest, press('Download the latest list, about 23 MB', 'Getting it', () => post('/gw/models/fit/catalog', {}, { ms: 300000 }), 'small'));
  }
  function other(r) {
    const name = kind[0].toUpperCase() + kind.slice(1);
    if (r.engine === false) { const b = button('btn main', 'Open Features', jump); return put(box, note(`${name} is not installed. Add it in Features first.`), b); }
    if (r.source === 'none' || r.error) { const n = el('div', 'none'); n.append(note(r.error || 'No results.'), button('btn', 'Try again', () => load(true))); return put(box, n); }
    const bad = (r.families || []).filter(f => !f.ok).map(f => f.label), place = p => ['well', 'slowly', '', 'no'].indexOf(Rank.runs(p));
    function draw() {
      const l = r.picks || [], top = Picker.three(first(l), r.families), names = new Set(top.map(x => x.p.id)), rest = l.filter(p => !names.has(p.id)).sort((a, b) => place(a) - place(b) || (b.downloads || 0) - (a.downloads || 0));
      put(all, ...(top.length ? top.map(x => studio(x.p, r, x.size, x.about)) : [note('No model found.')]));
      if (rest.length) { const b = button('btn wide', `Show ${rest.length} more`, () => { b.replaceWith(...rest.map(p => studio(p, r))); all.children[top.length]?.querySelector('[data-get]')?.focus(); }); all.append(b); }
    }
    const old = kind === 'video' && live.status && live.status.installed && live.status.installed.video;
    draw(); put(box, note(dot(r.note || '', old ? 'A new video model replaces the current one. The old files are kept.' : '') || 'Sizes include all required files.'), all, bad.length ? note(`Not available: ${both(bad)}.`) : '', button('small', 'Search again', () => load(true)));
  }
  load(); return () => { gone = true; off(); };
}
// All files on one page that Chat can run, the one to start with first.
export function pageOf(repo, all, roles) {
  const first = Fit.choose(all, ''), l = Fit.mains(all).sort((a, b) => (b === first) - (a === first) || (a.bytes || 0) - (b.bytes || 0)), eyes = all.some(f => /mmproj/i.test(f.path));
  return l.map(f => { const name = bare(f.path); return offer({ name, role: f === first && l.length > 1 ? 'Recommended first model' : '', side: size(Fit.bytesOf(all, f, true)), takes: eyes ? ['pictures'] : [], b: getter(`${repo} ${f.path}`, name, 'Download', () => fetchChat(repo, all, f, name, roles()), f === first) }).row; });
}
