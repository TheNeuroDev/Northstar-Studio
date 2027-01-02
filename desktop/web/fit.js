// Northstar page: model picks for this PC's hardware, from llmfit (gw\fit.ps1, /gw/models/fit, /gw/models/hf).
// Fit.mount(box, {onStarted, use, simple}) draws into any box. Setup (simple) shows three picks that download with one
// press; the Manage sheet's "Add a model" shows the whole list with a file picker. Downloads go through
// /gw/models/download like a pasted link. Suggest is what every suggestion shows, here and in Studio's picks (picker.js):
// the label, the size, the Censored / Uncensored switch, how much a chat model reads at once, and a Download that starts once.
// A server that sends none of the new fields (runs, why, open, open_first, contexts, bytes) shows nothing new.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
const Suggest = (() => {
  const G = 1073741824, sz = b => b < G ? Math.max(1, Math.round(b / 1048576)) + ' MB' : (b / G).toFixed(b >= 10 * G ? 0 : 1) + ' GB';
  const size = b => typeof b !== 'number' ? 'Size unknown' : b ? sz(b) + ' download' : 'Installed';
  // The size stands out, the rest of the line doesn't.
  function sizeLine(line, bytes, bits, about) { line.replaceChildren(el('b', null, typeof bytes !== 'number' && about ? `about ${sz(about)}` : size(bytes)), ...bits.filter(Boolean).map(x => ' · ' + x)); return line; }
  // "Runs well", "Runs, but slowly" or "Not recommended", and the sentence that says why. set() changes it in place.
  function label(state, why) {
    const box = el('div', 'fit-runs'), tag = el('span'), line = el('small');
    const set = (s, w) => { tag.textContent = Rank.RUNS[s] || ''; tag.className = 'fit-tag ' + s; tag.hidden = !s; line.textContent = w || ''; };
    set(state, why); box.append(tag, line); return { box, set };
  }
  // What a model can take in beside words: one small icon each, beside the name and never part of it.
  const TAKES = { pictures: ['Image input', '<rect x="3" y="5" width="18" height="14" rx="2"/><circle cx="8.5" cy="10" r="1.5"/><path d="M4 17l5-4 3 2 4-4 4 4"/>'],
                  video: ['Video input', '<rect x="3" y="6" width="12" height="12" rx="2"/><path d="M15 10.5l6-3v9l-6-3z"/>'],
                  audio: ['Audio input', '<path d="M5 10v4M9 7v10M13 4v16M17 8v8M21 11v2"/>'] };
  function icons(m) {
    const l = Array.isArray(m.takes) ? m.takes.filter(k => Object.hasOwn(TAKES, k)) : []; if (!l.length) return '';
    const box = el('span', 'fit-takes');
    for (const k of l) { const i = el('i'); i.title = TAKES[k][0]; i.setAttribute('role', 'img'); i.setAttribute('aria-label', TAKES[k][0]); i.innerHTML = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${TAKES[k][1]}</svg>`; box.append(i); }
    return box;
  }
  // Equal parts to choose one from: real radio buttons, so the arrow keys and a screen reader work as people know them.
  let n = 0;
  function choice(what, options, value, fn) {
    const g = el('div', 'seg fit-choice'), name = 'fit-choice-' + ++n;
    g.setAttribute('role', 'radiogroup'); g.setAttribute('aria-label', what);
    for (const [v, text, note] of options) {
      const l = el('label'), i = el('input'), t = el('span'); i.type = 'radio'; i.name = name; i.checked = v === value; i._value = v;
      i.onchange = () => { if (i.checked) fn(v); };
      t.append(el('b', null, text)); if (note) t.append(el('small', null, note)); l.append(i, t); g.append(l);
    }
    g.set = v => { for (const i of $$('input', g)) i.checked = i._value === v; };
    return g;
  }

  // Censored or Uncensored: one choice for every kind of model. The server keeps it (open_first) for the next time and the next device.
  let open = false, presses = 0; const switches = new Set();
  const shown = () => { for (const x of switches) if (x.node.isConnected) x.draw(); else switches.delete(x); };
  function choose(v) {
    if (v === open) return;
    open = v; presses++; shown();
    post('/api/v1/models/open', { open: v }).catch(e => toast('The selection could not be saved: ' + e.message, 'error', 5200));
  }
  // draw() is called when it changes, here or in another list on the page. hear(answer) takes over what the server says; it stays
  // hidden with an older server, which can't tell the two apart.
  function openSwitch(draw) {
    const node = choice('Content filter', [[false, 'Censored'], [true, 'Uncensored']], open, choose); node.classList.add('fit-open'); node.hidden = true;
    const x = { node, draw: () => { node.set(open); if (!node.hidden) draw(); } };
    return { node, ask: () => presses, hear: (res, asked, on = true) => {   // asked: ask() when the question went out; a press since then is newer than the answer
      node.hidden = !(on && res && typeof res.open_first === 'boolean'); switches.add(x);
      if (!node.hidden && asked === presses && open !== res.open_first) { open = res.open_first; shown(); }
      node.set(open);
    } };
  }
  // The half that is chosen. One that nobody knows about stands with the censored ones. Each one says which it is (openTag).
  const half = (list, sw) => sw.node.hidden ? list : list.filter(m => (m.open === true) === open);
  const openTag = m => m.open === true ? 'Uncensored' : m.open === false ? 'Censored' : m.open === null ? 'Unlabeled' : '';
  // Nothing in this half: one line, and the way to the other one.
  function noneHere(what, sw) {
    const box = el('div', 'fit-none'), b = el('button', 'btn', open ? 'Show censored models' : 'Show uncensored models');
    box.setAttribute('role', 'status'); b.type = 'button'; b.onclick = () => { choose(!open); $('input:checked', sw.node).focus(); };
    box.append(el('span', null, `No ${open ? 'uncensored' : 'censored'} ${what} found.`), b); return box;
  }

  // One press, one download. The button changes at once and stays off until the download has ended; an older server doesn't say when,
  // so there it comes back after eight seconds (that server refuses the same file twice).
  const OPEN = new Set(['waiting', 'looking', 'getting', 'checking', 'finishing', 'paused']);
  const going = new Map(); let list = null, off = null;   // what was pressed -> { id, at }; at 0: still asking
  function paint(b) { const g = going.get(b.dataset.get); b.disabled = !!g || !!b.dataset.off; b.textContent = !g ? b.dataset.text : g.at ? 'Downloading' : 'Starting…'; b.setAttribute('aria-label', `${b.textContent === 'Try anyway' ? 'Try anyway: download' : b.textContent} ${b.dataset.name}`); }
  const paintAll = () => { for (const b of $$('[data-get]')) paint(b); };
  function check() {
    for (const [k, g] of going) {
      const d = g.id && list && list.find(x => x.id === g.id);
      if (g.at && (d ? !OPEN.has(d.state) : Date.now() - g.at >= 8000)) going.delete(k);
    }
    paintAll(); if (off && ![...going.values()].some(g => g.id)) { off(); off = null; list = null; }
  }
  async function press(key, start) {
    if (going.has(key)) return false;
    const g = { id: '', at: 0 }; going.set(key, g); paintAll();
    try {
      const id = await start();
      if (id === null) { going.delete(key); paintAll(); return true; }   // it was here already
      g.id = id || ''; g.at = Date.now();
    } catch (e) { going.delete(key); paintAll(); toast(e.message, 'error', 6000); return false; }
    if (g.id && !off && window.Live) off = window.Live.on('downloads', v => { list = v && v.list || []; check(); });
    setTimeout(check, 8100); paintAll(); return true;
  }
  // key: what it gets, the same one in every list. text: "Download", "Get" or "Try anyway".
  function button(key, text, name, fn, primary) {   // primary: a pick; bright only when it runs well
    const b = el('button', 'btn'); b.type = 'button'; b.dataset.get = key; b.dataset.name = name; b.onclick = fn;
    b.say = t => { b.dataset.text = t; b.classList.toggle('primary', !!primary && t !== 'Try anyway'); paint(b); };
    b.say(text); return b;
  }
  const verb = (state, good = 'Download') => state === 'slowly' || state === 'no' ? 'Try anyway' : good;

  // How much a chat model reads at once: Short, Medium, Long, the best one chosen already. null when the server doesn't say.
  function lengths(m, fn) {
    const all = Array.isArray(m.contexts) ? m.contexts.filter(c => c && c.ctx > 0) : [];
    if (!all.length) return null;
    const best = all.find(c => c.best) || all[0], pages = c => c.pages ? `about ${c.pages.toLocaleString()} page${c.pages === 1 ? '' : 's'}` : '';
    if (all.length < 2 && !best.pages) return null;
    if (!all.includes(m._length)) m._length = best;
    const box = el('div', 'fit-len');
    box.append(el('small', null, all.length > 1 ? 'Context size' : `Context size: ${pages(best)}`));
    if (all.length > 1) box.append(choice('Context size', all.map(c => [c, c.name || '', pages(c)]), m._length, c => { m._length = c; fn(c, c === best); }));
    return box;
  }
  const LENGTH = { well: 'Fits in available memory.', slowly: 'Exceeds VRAM. Responses are slower.', no: 'Exceeds available memory.' };
  // The label of a chat model at the length that is chosen.
  function chatLabel(m, sys) {
    const now = () => { const c = m._length, other = c && !c.best && RUNS(c.runs); return [c && RUNS(c.runs) || Rank.runs(m), other ? c.why || LENGTH[c.runs] : Rank.llmWhy(m, sys)]; };
    const l = label(...now()); return { box: l.box, state: () => now()[0], again: () => l.set(...now()) };
  }
  const RUNS = r => Rank.RUNS[r] ? r : '';
  // Offline first: nothing is searched or suggested, models come as files (engine-room\src\network.rs).
  const OFFLINE = 'Model search is unavailable in Offline first. Add a model file, or change the network mode in Settings.', offline = e => e.status === 409 && !!e.data && e.data.code === 'offline';
  return { OFFLINE, offline, sizeLine, icons, sz, label, openSwitch, half, openTag, noneHere, press, button, verb, lengths, chatLabel };
})();
const Fit = (() => {
  const USES = [['', 'All'], ['chat', 'Chat'], ['coding', 'Coding'], ['reasoning', 'Reasoning'], ['multimodal', 'Vision']];
  // llmfit files each model under one category, so an all-rounder that also sees images is only "Multimodal". It chats,
  // codes and reasons too, so it shows under those as well.
  const fits = (m, use) => { const c = (m.category || '').toLowerCase(); return !use || c === use || (use === 'multimodal' ? m.caps.includes('vision') : c === 'multimodal' || c === 'general'); };
  // "Best for this computer" ranks by quality and how well it runs here (web\rank.js; size only breaks a tie). Q1/Q2 files are squeezed so hard that a bigger
  // model is no longer a better one. All of them stay in the list.
  const year = () => new Date(Date.now() - 365 * 864e5).toISOString().slice(0, 10);
  const squeezed = m => /^I?Q[12]/i.test(m.quant || '');
  const SORTS = { best: ['Best match', Rank.compare],
                  score: ['llmfit score', (a, b) => b.score - a.score],
                  params: ['Biggest', (a, b) => b.params_b - a.params_b], date: ['Newest', (a, b) => (b.date || '').localeCompare(a.date || '')] };

  // Setup's picks: the best for this computer, a lighter one and a stronger but slower one (or another good one), ranked by
  // web\rank.js with a reason each. Rules only, no model names, so the list follows llmfit's catalogue. Left out: what isn't
  // recommended, tight fits, Q1/Q2 files, embedding models and (when there are enough others) code-only or reasoning-only
  // ones. Re-uploads and fine-tunes of one model count once, and the original wins over uncensored remixes (with a server
  // that tells the two apart, the switch has already chosen). When nothing is left, the one that comes closest, never nothing.
  const ALLROUND = /^(general|chat|multimodal)$/i, REMIX = /abliterat|uncensor|heretic|obliterat|nsfw|roleplay/i;
  const family = m => { const n = (m.name || '').split('/').pop().toLowerCase(); return n.split(/[-_\s.]/)[0] + ':' + ((/(\d+(?:\.\d+)?)b(?![a-z])/.exec(n) || [])[1] || Math.round(m.params_b)); };
  function picks(all) {
    const own = Rank.tagged(all, Rank.llmGood); if (own) return own;
    const models = all.filter(m => !/embed|rerank/i.test((m.category || '') + ' ' + m.name));
    const ok = m => (Rank.RUNS[m.runs] ? m.runs !== 'no' : m.fit !== 'marginal') && !squeezed(m);
    const round = m => ALLROUND.test(m.category || 'general');
    let pool = models.filter(m => ok(m) && round(m) && (m.date || '') > year());
    if (pool.length < 3) pool = models.filter(m => ok(m) && round(m));
    if (pool.length < 3) pool = models.filter(ok);
    if (!pool.length) pool = models.filter(m => Rank.runs(m) !== 'no');
    if (!pool.length) {   // nothing is recommended: the smallest asks the least of this computer
      const m = models.slice().sort((a, b) => a.params_b - b.params_b)[0];
      return m ? [Object.assign(Rank.llm([m])[0], { role: 'closest', label: 'Closest fit' })] : [];
    }
    const best = new Map();
    for (const m of [...pool].sort((a, b) => REMIX.test(a.name) - REMIX.test(b.name) || b.repos.length - a.repos.length || (b.date || '').localeCompare(a.date || '') || b.score - a.score))
      if (!best.has(family(m))) best.set(family(m), m);
    // A family for "Also good": the model's maker line (qwen3.5, gemma-4…), not its size.
    for (const [k, m] of best) m._family = k.split(':')[0];
    return Rank.llm([...best.values()]);
  }

  // Files in a model's repo that are not the model: vision files (offered on their own), draft heads that only speed up
  // another model (dflash, mtp, eagle, draft), importance matrices and LoRAs. They must never be downloaded as the model.
  // A name that starts with one of these, a folder of that name, or a vision/imatrix/LoRA/draft tag anywhere. "MTP" inside
  // a model's own name (a model that keeps its MTP layers) is not a helper, so mtp and eagle count only as a prefix.
  const HELPER_START = /^(mmproj|dflash|mtp|draft|eagle\d*|imatrix|lora)[-_.]/i, HELPER_TAG = /[-_.](mmproj|imatrix|lora|draft|dflash)([-_.]|$)/i;
  const helper = p => p.split('/').some((seg, i, a) => i < a.length - 1 ? /^(mmproj|dflash|mtp|draft|eagle\d*|imatrix|lora)$/i.test(seg) : HELPER_START.test(seg) || HELPER_TAG.test(seg));
  const FULL = /(^|[_.-])(bf16|fp?16|fp?32)([_.-]|$)/i;
  const shard = /-(\d{5})-of-(\d{5})\.gguf$/i;
  const mains = all => all.filter(f => !helper(f.path) && (!shard.test(f.path) || /-00001-of-/i.test(f.path)));
  // The file to get for llmfit's quality (e.g. Q4_K_M), matched on the file's own name; then Q4_K_M; then any Q4 file.
  // Full-size BF16/F16/F32 copies are never chosen for you.
  function choose(all, quant) {
    const files = mains(all).filter(f => !FULL.test(f.path.split('/').pop())), tag = q => new RegExp('[-_.]' + q.replace(/[^\w]/g, '') + '(?=[-.]|$)', 'i');
    const by = re => files.find(f => re.test(f.path.split('/').pop()));
    return (quant && by(tag(quant))) || by(tag('Q4_K_M')) || by(/[-_.]I?Q4[-_.]/i) || null;
  }
  const visionFile = all => { const v = all.filter(x => /mmproj/i.test(x.path)); return v.find(x => /f16/i.test(x.path) && !/bf16/i.test(x.path)) || v[0] || null; };
  const partsOf = (all, f) => shard.test(f.path) ? all.filter(x => x.path.replace(shard, '') === f.path.replace(shard, '') && shard.test(x.path)) : [f];
  const fileUrl = (repo, p) => `https://huggingface.co/${repo}/resolve/main/${p.split('/').map(encodeURIComponent).join('/')}`;
  const bytesOf = (all, f, vision) => partsOf(all, f).concat(vision && visionFile(all) || []).reduce((a, x) => a + (x.bytes || 0), 0);
  // Download jobs for one file: every split part (they keep their -00001-of-00002 numbering, the loader needs it), plus
  // the vision file if asked. The vision file is matched to its model by the model's name (gw\models.ps1 Set-LlmModel).
  // One press is one group. ctx: the length that was chosen, for the settings of whoever uses the model.
  function jobs(repo, all, f, name, vision, use, ctx) {
    const out = partsOf(all, f).map(x => ({ kind: 'llm', url: fileUrl(repo, x.path), name: name + ((x.path.match(shard) || [])[0] || '.gguf'), main: x.path === f.path })), mp = vision && visionFile(all);
    if (mp) out.push({ kind: 'llm', url: fileUrl(repo, mp.path), name: `${name}-mmproj.gguf` });
    const group = 'g' + Date.now().toString(36);
    for (const j of out) { Object.assign(j, { group, count: out.length }); if (use) j.use = use.split(','); if (use && ctx) j.ctx = ctx; }
    return out;
  }
  async function start(...what) { let id = ''; for (const j of jobs(...what)) { const r = await post('/gw/models/download', j); id = id || r && r.id || ''; } return id; }
  const files = repo => req('/gw/models/hf?repo=' + encodeURIComponent(repo)).then(r => r.files);
  // The file that Download gets: from the first of its sources that has one. Asked for once.
  const found = new Map();
  function source(m) {
    const key = m.name + ' ' + m.quant;
    if (!found.has(key)) found.set(key, (async () => {
      for (const repo of m.repos) { const all = await files(repo), f = choose(all, m.quant); if (f) return { repo, all, f, bytes: bytesOf(all, f, m.caps.includes('vision')) }; }
      return null;
    })().catch(e => { found.delete(key); throw e; }));
    return found.get(key);
  }
  // What a file of so many billion parameters takes, by how far it was made smaller (Q4: a bit under five bits each).
  const BITS = [['F32', 32], ['F16', 16], ['Q8', 8.5], ['Q6', 6.6], ['Q5', 5.7], ['Q4', 4.85], ['Q3', 3.9], ['Q2', 3], ['Q1', 2]];
  const about = m => (m.params_b || 0) * 1e9 * (BITS.find(([q]) => (m.quant || '').toUpperCase().includes(q)) || [0, 4.85])[1] / 8;
  const GB = b => (b / 1073741824).toFixed(1) + ' GB';
  // A short name to start from: "org/Model-35B-A3B-it-GGUF" -> "Model-35B it". It becomes the file name, which is what
  // Chat, Code and Manage show.
  function friendly(name) {
    const parts = name.split('/').pop().split(/[-_\s]+/).filter(p => p && !/^(A\d+(\.\d+)?B|GGUF|UD|I?Q\d\w*)$/i.test(p));
    return parts.reduce((a, p) => a + (a ? (/^\d+(\.\d+)?B$/i.test(p) ? '-' : ' ') : '') + p, '') || 'My model';
  }

  // opts.simple (setup): only the three picks above, each one Download press; the file, source, name and vision file are
  // chosen for you. Otherwise (Manage > Add a model): every model llmfit rates, with filters, and a file picker.
  function mount(box, opts = {}) {
    let use = '', sort = 'best', shown = 12, res = null, find = '';
    box.classList.add('llmfit');
    const head = el('div', 'fit-head'), uses = el('div', 'seg fit-uses'), sel = el('select', 'text-input fit-sort'), body = el('div', 'md-list'), q = el('input', 'text-input fit-find');
    const again = () => { shown = 12; if (res && res.installed) draw(); }, sw = Suggest.openSwitch(again);
    uses.setAttribute('role', 'group'); uses.setAttribute('aria-label', 'What for');
    for (const [v, label] of USES) { const b = el('button', null, label); b.type = 'button'; b.dataset.use = v; b.onclick = () => { use = v; mark(); again(); }; uses.append(b); }
    for (const [v, [label]] of Object.entries(SORTS)) { const o = el('option', null, label); o.value = v; sel.append(o); }
    sel.setAttribute('aria-label', 'Sort'); sel.onchange = () => { sort = sel.value; again(); };
    q.type = 'search'; q.placeholder = 'Search by name'; q.setAttribute('aria-label', 'Search models'); q.oninput = () => { find = q.value.trim().toLowerCase(); again(); };
    head.append(uses, sel, q); box.replaceChildren(sw.node, ...(opts.simple ? [] : [head]), body);

    const mark = () => { for (const b of uses.children) b.setAttribute('aria-pressed', b.dataset.use === use); };
    // Setup's waiting state: a sweep over a small star chart, so it reads as working rather than stuck.
    function scanning() {
      const w = el('div', 'fit-scan'), dial = el('div', 'fit-dial'), t = el('div', 'fit-scan-t'); w.setAttribute('role', 'status');
      dial.append(el('i', 'fit-sweep'), el('b', 'fit-north'));
      t.append(el('b', null, 'Searching for compatible models'), el('small', null, 'Compares models with the GPU, memory and free disk space.'));
      w.append(dial, t); return w;
    }
    async function load() {
      mark();
      body.replaceChildren(opts.simple ? scanning() : el('div', 'ag-empty', 'Searching for compatible models…'));
      res = null;
      let r; const asked = sw.ask();
      try { r = await req('/gw/models/fit'); }
      catch (e) { if (Suggest.offline(e)) { head.hidden = true; body.replaceChildren(el('div', 'ag-empty', Suggest.OFFLINE)); } else failed(e.message); return; }
      head.hidden = false;
      // req() gives null when the answer is empty or cut off (a dropped connection, a phone that slept, an older gateway):
      // never draw from that, say so and offer Try again.
      if (!r || typeof r !== 'object' || (r.installed && !Array.isArray(r.models))) { failed(''); return; }
      if (r.installed) Rank.settle(r.models, r.system); sw.hear(r, asked, !!r.installed); res = r;
      try { draw(); } catch (e) { res = null; failed(e.message); }
    }
    // The check didn't finish: why, Try again, and in setup the way to pick a model yourself (the button under this box).
    function failed(why) {
      const row = el('div', 'md-row fit-fail'), t = el('div', 'md-t'), b = el('button', 'btn', 'Retry');
      row.setAttribute('role', 'status');
      t.append(el('b', null, 'Compatibility check failed'), el('small', null, [why || 'The response was empty or incomplete.',
        opts.simple ? 'Retry, or use More ways to add a model below.' : 'Retry, or add a model by link.'].join(' ')));
      b.type = 'button'; b.onclick = load;
      row.append(t, b); body.replaceChildren(row);
    }
    function draw() {
      body.innerHTML = '';
      if (!res.installed) {
        const row = el('div', 'md-row'), t = el('div', 'md-t'), b = el('button', 'btn primary', opts.simple ? 'Download llmfit' : 'Download llmfit');
        t.append(el('b', null, opts.simple ? 'Find compatible models' : 'Recommendations require llmfit'), el('small', null, 'Recommendations are calculated locally by llmfit, a free tool (MIT) that compares the GPU and memory with a model list. About 10 MB from GitHub. It sends no data about this PC.'));
        b.type = 'button';
        b.onclick = async () => { b.disabled = true; b.textContent = 'Downloading…'; try { const r = await post('/gw/models/fit/install', {}); toast('llmfit ' + r.version + ' installed.', 'ok', 2400); load(); } catch (e) { toast(e.message, 'error', 6000); b.disabled = false; b.textContent = opts.simple ? 'Download llmfit' : 'Download llmfit'; } };
        row.append(t, b); body.append(row); return;
      }
      const s = res.system || {}, pc = `${s.gpu || 'this computer'}${s.vram_gb ? ` (${s.vram_gb} GB)` : ''}, ${Math.round(s.ram_gb)} GB RAM`;
      if (opts.simple) {
        const top = picks(Suggest.half(res.models, sw));
        if (top.length) body.append(el('small', 'md-note', `Selected for ${pc}.`), ...top.map(simpleRow));
        else body.append(picks(res.models).length ? Suggest.noneHere('chat model', sw) : el('div', 'ag-empty', 'The model list is empty. Use More ways to add a model below.'));
        return;
      }
      body.append(el('small', 'md-note', `Calculated for ${pc}. ${res.listed ? 'Model list from ' + res.listed + '.' : 'Built-in llmfit model list. Recent models may be missing.'}`));
      const up = el('button', 'btn fit-more', 'Download the latest model list'); up.type = 'button'; up.title = 'About 23 MB from GitHub';
      up.onclick = async () => { up.disabled = true; up.textContent = 'Downloading…'; try { const r = await post('/gw/models/fit/catalog', {}); toast(`${r.models.toLocaleString()} models listed.`, 'ok', 2400); load(); } catch (e) { toast(e.message, 'error', 6000); up.disabled = false; up.textContent = 'Download the latest model list'; } };
      body.append(up);
      // The weekly update of that list (gw\fit.ps1): off until it is turned on here; off, only the button above gets a new one.
      const wk = el('label', 'toggle fit-weekly'), ws = el('span'), wi = el('input'), wsw = el('span', 'switch');
      ws.append(el('b', null, 'Weekly refresh of model recommendations'), el('small', null, 'Downloads the latest model list from GitHub once a week, about 23 MB.'));
      wi.type = 'checkbox'; wi.checked = res.weekly === true; wk.append(ws, wi, wsw);
      wi.onchange = async () => { wi.disabled = true; try { await post('/gw/models/fit/weekly', { on: wi.checked });  } catch (e) { wi.checked = !wi.checked; toast(e.message, 'error', 6000); } wi.disabled = false; };
      body.append(wk);
      const match = res.models.filter(m => fits(m, use) && (!find || find.split(/\s+/).every(w => m.name.toLowerCase().includes(w)))), list = Suggest.half(match, sw).sort(SORTS[sort][1]);
      if (!list.length) { body.append(match.length ? Suggest.noneHere('matching model', sw) : el('div', 'ag-empty', 'No model matches. Select All or change the search.')); return; }
      for (const m of list.slice(0, shown)) body.append(row(m));
      if (list.length > shown) { const more = el('button', 'btn fit-more', `Show more (${list.length - shown})`); more.type = 'button'; more.onclick = () => { shown += 12; draw(); }; body.append(more); }
    }
    // The size line. How big the file is only its site knows, and no site is asked before Download is pressed. Until then: worked out.
    function sizeLine(m, bits) {
      const line = el('small', 'fit-size'), say = () => Suggest.sizeLine(line, m.bytes, [Suggest.openTag(m), ...bits], about(m));
      say(); line._say = b => { m.bytes = b; say(); }; return line;
    }
    const sees = m => !Array.isArray(m.takes) && m.caps.includes('vision') ? 'image input' : '';   // an older server: words in place of the icon
    const named = (m, text) => { const b = el('b', null, text), i = Suggest.icons(m); if (i) b.append(i); return b; };
    // One pick in setup: what it's for, how well it runs here and why, its size, how much it reads at once, then Download.
    // Nothing about files, quants or sources.
    function simpleRow({ role, label, reason, m }) {
      const r = el('div', 'md-row fit-row fit-simple'), t = el('div', 'md-t'), name = friendly(m.name);
      r.dataset.role = role;
      const len = Suggest.lengths(m, () => { how.again(); b.say(Suggest.verb(how.state())); }), how = Suggest.chatLabel(m, res.system), size = sizeLine(m, [sees(m)]);
      t.append(named(m, `${label} · ${name}`), how.box, el('small', 'fit-reason', reason), size); if (len) t.append(len);
      const b = Suggest.button(m.name, Suggest.verb(how.state()), name, async () => {
        const ok = await Suggest.press(m.name, async () => {
          const got = await source(m); if (got && got.bytes) size._say(got.bytes);
          if (!got) throw new Error(`No compatible file of ${name} found. Use More ways to add a model below.`);
          return start(got.repo, got.all, got.f, name, m.caps.includes('vision'), opts.use || '', m._length && m._length.ctx);
        });
        if (ok) { toast(`Downloading ${name}. Progress is shown in Activity.`, 'ok', 3200); if (opts.onStarted) opts.onStarted(name); }
      }, true);
      r.append(t, b); return r;
    }
    function row(m) {
      const r = el('div', 'md-row fit-row'), t = el('div', 'md-t'), how = Suggest.chatLabel(m, res.system);
      const b = Suggest.button(m.name, Suggest.verb(how.state(), 'Get'), m.name, () => pick(t, b, m, how));
      t.append(named(m, m.name), how.box, sizeLine(m, [m.params + (m.moe ? ' MoE' : ''), sees(m)]));
      r.append(t, b); return r;
    }
    // Choose where from (llmfit lists GGUF repos) and which file (size/quality), then download it.
    async function pick(t, b, m, how) {
      b.hidden = true;
      const form = el('div', 'fit-pick'), src = el('select', 'text-input'), q = el('select', 'text-input'), vis = el('label', 'fit-vis'), cb = el('input'), go = el('button', 'btn primary', 'Download'), no = el('button', 'btn', 'Cancel');
      src.setAttribute('aria-label', 'From'); q.setAttribute('aria-label', 'File');
      for (const x of m.repos) { const o = el('option', null, x); o.value = x; src.append(o); }
      cb.type = 'checkbox'; vis.append(cb, ' Include the vision component (image input in Chat)'); go.type = 'button'; no.type = 'button';
      no.onclick = () => { form.remove(); b.hidden = false; };
      const nm = el('input', 'text-input'), role = el('select', 'text-input');
      nm.value = friendly(m.name); nm.maxLength = 80; nm.setAttribute('aria-label', 'Display name'); nm.title = 'Display name in Chat, Code and Settings';
      role.setAttribute('aria-label', 'Use for');
      for (const [v, label] of [['chat,code', 'Use for Chat and Code'], ['chat', 'Use for Chat'], ['code', 'Use for Code'], ['', 'Download only']]) { const o = el('option', null, label); o.value = v; role.append(o); }
      role.value = opts.use || '';
      const len = Suggest.lengths(m, () => how.again());
      form.append(el('small', 'md-note', [`Recommended file: ${m.quant}.`, m.license ? `License: ${m.license}.` : 'No license listed.'].join(' ')), src, q, nm, role, ...(len ? [len] : []), vis, go, no); t.append(form);
      let all = [];
      async function list() {
        q.innerHTML = ''; q.append(el('option', null, 'Loading…')); go.disabled = true; vis.hidden = true;
        try {
          all = await files(src.value);
          const models = mains(all), hasVision = all.some(f => /mmproj/i.test(f.path));
          q.innerHTML = '';
          for (const f of models) {
            const o = el('option', null, `${f.path.split('/').pop().replace(shard, '.gguf')} · ${GB(bytesOf(all, f))}`);
            o.value = f.path; o._file = f; q.append(o);
          }
          if (!models.length) { q.append(el('option', null, 'No GGUF files')); return; }
          const hit = choose(all, m.quant); if (hit) q.value = hit.path;
          vis.hidden = !hasVision; cb.checked = hasVision && m.caps.includes('vision'); go.disabled = false;
        } catch (e) { q.innerHTML = ''; q.append(el('option', null, 'Files could not be listed: ' + e.message)); }
      }
      src.onchange = list; await list();
      go.onclick = async () => {
        const o = q.selectedOptions[0];
        const name = nm.value.trim().replace(/\.gguf$/i, '').replace(/[<>:"\/\\|?*]/g, '');
        if (!name) { toast('Enter a name.', 'info'); nm.focus(); return; }
        go.disabled = true; go.textContent = 'Starting…';
        if (await Suggest.press(m.name, () => start(src.value, all, o._file, name, cb.checked && !vis.hidden, role.value, m._length && m._length.ctx))) {
          toast(`Downloading ${name}. Progress is shown in Activity.`, 'ok', 3200); form.remove(); b.hidden = false; if (opts.onStarted) opts.onStarted(name);
        } else { go.disabled = false; go.textContent = 'Download'; }
      };
    }
    load();
    return { reload: load };
  }
  return { mount, picks, choose, mains, about, bytesOf, friendly, jobs };   // the rules are Manage's too (manage-find.js)
})();
