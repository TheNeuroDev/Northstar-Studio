// Northstar page: model picks for this PC's hardware, from llmfit (gw\fit.ps1, /gw/models/fit, /gw/models/hf).
// Fit.mount(box, {onStarted, use, simple}) draws into any box. Setup (simple) shows three picks (Large, Medium, Small) that
// download with one press; the Manage sheet's "Add a model" shows the whole list with a file picker. Downloads go through
// /gw/models/download like a pasted link.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
const Fit = (() => {
  const USES = [['', 'All'], ['chat', 'Chat'], ['coding', 'Coding'], ['reasoning', 'Reasoning'], ['multimodal', 'Vision']];
  // llmfit files each model under one category, so an all-rounder that also sees images is only "Multimodal". It chats,
  // codes and reasons too, so it shows under those as well.
  const fits = (m, use) => { const c = (m.category || '').toLowerCase(); return !use || c === use || (use === 'multimodal' ? m.caps.includes('vision') : c === 'multimodal' || c === 'general'); };
  // Speed in plain words, from where the model runs, not from llmfit's tok/s number: that is a formula guess, and it said
  // 8 tok/s for a 35B MoE model that a 12 GB card really ran at over 30. A MoE model reads only its active part (the "A3B"
  // in its name) for each word, so a small active part stays quick even with the rest in RAM. A dense model that spills into
  // RAM, or a big one on the CPU alone, is slow. No tok/s number is shown anywhere: we can't measure it without running it.
  const active = m => { const a = /[-_ ]A(\d+(?:\.\d+)?)B(?![a-z])/i.exec(m.name || ''); return a ? +a[1] : null; };
  function speed(m) {
    if (m.run === 'gpu' || m.run === 'tensor_parallel') return 'Fast';
    if (m.run === 'moe_offload') { const a = active(m); return a !== null && a <= 5 ? 'Fast' : 'Moderate'; }
    if (m.run === 'cpu_only') return (active(m) || m.params_b) <= 4 ? 'Moderate' : 'Slow';
    return 'Slow';
  }
  // "Strongest recent": the biggest models of the last year that this PC still runs at a comfortable speed come first.
  // llmfit's own score favors small models, which hid what a PC can really run. Q1/Q2 files are squeezed so hard that a
  // bigger model is no longer a better one, so they don't count as strong. All of them stay in the list.
  const year = () => new Date(Date.now() - 365 * 864e5).toISOString().slice(0, 10);
  const squeezed = m => /^I?Q[12]/i.test(m.quant || '');
  const recent = m => (m.date || '') > year() && speed(m) !== 'Slow' && m.fit !== 'marginal' && !squeezed(m);
  const SORTS = { strong: ['Strongest recent', (a, b) => recent(b) - recent(a) || b.params_b - a.params_b || b.repos.length - a.repos.length],
                  score: ['llmfit score', (a, b) => b.score - a.score],
                  params: ['Biggest', (a, b) => b.params_b - a.params_b], date: ['Newest', (a, b) => (b.date || '').localeCompare(a.date || '')] };

  // Setup's three picks: the biggest all-rounder this PC runs well (Large), one about half its size (Medium) and a small,
  // quick one (Small). Rules only, no model names, so the list follows llmfit's catalogue. Left out: tight fits, Q1/Q2
  // files, embedding models and (when there are enough others) code-only or reasoning-only ones. Re-uploads and fine-tunes
  // of one model count once, and the original wins over uncensored remixes.
  const ALLROUND = /^(general|chat|multimodal)$/i, REMIX = /abliterat|uncensor|heretic|obliterat|nsfw|roleplay/i;
  const family = m => { const n = (m.name || '').split('/').pop().toLowerCase(); return n.split(/[-_\s.]/)[0] + ':' + ((/(\d+(?:\.\d+)?)b(?![a-z])/.exec(n) || [])[1] || Math.round(m.params_b)); };
  function picks(models) {
    const ok = m => m.fit !== 'marginal' && !squeezed(m) && !/embed|rerank/i.test((m.category || '') + ' ' + m.name);
    const round = m => ALLROUND.test(m.category || 'general');
    let pool = models.filter(m => ok(m) && round(m) && (m.date || '') > year());
    if (pool.length < 3) pool = models.filter(m => ok(m) && round(m));
    if (pool.length < 3) pool = models.filter(ok);
    const best = new Map();
    for (const m of [...pool].sort((a, b) => REMIX.test(a.name) - REMIX.test(b.name) || b.repos.length - a.repos.length || (b.date || '').localeCompare(a.date || '') || b.score - a.score))
      if (!best.has(family(m))) best.set(family(m), m);
    const list = [...best.values()].sort((a, b) => b.params_b - a.params_b || (b.date || '').localeCompare(a.date || ''));
    const first = (max, min = 0) => { const fit = list.filter(m => m.params_b <= max && m.params_b >= min); return fit.find(m => speed(m) !== 'Slow') || fit[0]; };
    const large = first(Infinity), medium = large && first(large.params_b * 0.6, 1), small = first((medium || large || {}).params_b * 0.6, 1);
    return [['Large', 'The smartest that runs well on this PC. Takes the most space.', large],
            ['Medium', 'A good balance of smart and quick.', medium],
            ['Small', 'Quickest to download and answer. Fine for everyday tasks.', small]].filter(p => p[2]).map(([size, about, m]) => ({ size, about, m }));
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
  const partsOf = (all, f) => shard.test(f.path) ? all.filter(x => x.path.replace(shard, '') === f.path.replace(shard, '') && shard.test(x.path)) : [f];
  const fileUrl = (repo, p) => `https://huggingface.co/${repo}/resolve/main/${p.split('/').map(encodeURIComponent).join('/')}`;
  // Download jobs for one file: every split part (they keep their -00001-of-00002 numbering, the loader needs it), plus
  // the vision file if asked. The vision file is matched to its model by the model's name (gw\models.ps1 Set-LlmModel).
  function jobs(repo, all, f, name, vision, use) {
    const out = partsOf(all, f).map(x => ({ kind: 'llm', url: fileUrl(repo, x.path), name: name + ((x.path.match(shard) || [])[0] || '.gguf'), main: x.path === f.path }));
    const mmproj = all.filter(x => /mmproj/i.test(x.path));
    if (vision && mmproj.length) { const mp = mmproj.find(x => /f16/i.test(x.path) && !/bf16/i.test(x.path)) || mmproj[0]; out.push({ kind: 'llm', url: fileUrl(repo, mp.path), name: `${name}-mmproj.gguf` }); }
    if (use) { const group = 'g' + Date.now().toString(36); for (const j of out) Object.assign(j, { use: use.split(','), group, count: out.length }); }
    return out;
  }
  const RUN = { gpu: 'on the GPU', moe_offload: 'GPU + RAM (MoE)', cpu_offload: 'GPU + RAM (slower)', cpu_only: 'CPU only', tensor_parallel: 'several GPUs' };
  const FIT = { perfect: 'fits easily', good: 'good fit', marginal: 'tight fit' };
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
    let use = '', sort = 'strong', shown = 12, res = null, find = '';
    box.classList.add('llmfit');
    const head = el('div', 'fit-head'), uses = el('div', 'seg fit-uses'), sel = el('select', 'text-input fit-sort'), body = el('div', 'md-list'), q = el('input', 'text-input fit-find');
    uses.setAttribute('role', 'group'); uses.setAttribute('aria-label', 'What for');
    for (const [v, label] of USES) { const b = el('button', null, label); b.type = 'button'; b.dataset.use = v; b.onclick = () => { use = v; shown = 12; mark(); if (res && res.installed) draw(); }; uses.append(b); }
    for (const [v, [label]] of Object.entries(SORTS)) { const o = el('option', null, label); o.value = v; sel.append(o); }
    sel.setAttribute('aria-label', 'Sort'); sel.onchange = () => { sort = sel.value; if (res && res.installed) draw(); };
    q.type = 'search'; q.placeholder = 'Search by name'; q.setAttribute('aria-label', 'Search models'); q.oninput = () => { find = q.value.trim().toLowerCase(); shown = 12; if (res && res.installed) draw(); };
    head.append(uses, sel, q); box.replaceChildren(...(opts.simple ? [] : [head]), body);

    const mark = () => { for (const b of uses.children) b.setAttribute('aria-pressed', b.dataset.use === use); };
    // Setup's waiting state: a sweep over a small star chart, so it reads as working rather than stuck.
    function scanning() {
      const w = el('div', 'fit-scan'), dial = el('div', 'fit-dial'), t = el('div', 'fit-scan-t'); w.setAttribute('role', 'status');
      dial.append(el('i', 'fit-sweep'), el('b', 'fit-north'));
      t.append(el('b', null, 'Checking what fits this PC'), el('small', null, 'Matching models to your graphics card, memory and free space.'));
      w.append(dial, t); return w;
    }
    async function load() {
      mark();
      body.replaceChildren(opts.simple ? scanning() : el('div', 'ag-empty', 'Checking what fits this PC…'));
      res = null;
      let r;
      try { r = await req('/gw/models/fit'); }
      catch (e) { failed(e.message); return; }
      // req() gives null when the answer is empty or cut off (a dropped connection, a phone that slept, an older desktop):
      // never draw from that, say so and offer Try again.
      if (!r || typeof r !== 'object' || (r.installed && !Array.isArray(r.models))) { failed(''); return; }
      res = r;
      try { draw(); } catch (e) { res = null; failed(e.message); }
    }
    // The check didn't finish: why, Try again, and in setup the way to pick a model yourself (the button under this box).
    function failed(why) {
      const row = el('div', 'md-row fit-fail'), t = el('div', 'md-t'), b = el('button', 'btn', 'Try again');
      row.setAttribute('role', 'status');
      t.append(el('b', null, 'Couldn\'t check what fits this PC'), el('small', null, [why || 'The desktop\'s answer was empty or cut off.',
        opts.simple ? 'Try again, or pick a model yourself with Find a model on Hugging Face below.' : 'Try again, or add a model by its link.'].join(' ')));
      b.type = 'button'; b.onclick = load;
      row.append(t, b); body.replaceChildren(row);
    }
    function draw() {
      body.innerHTML = '';
      if (!res.installed) {
        const row = el('div', 'md-row'), t = el('div', 'md-t'), b = el('button', 'btn primary', opts.simple ? 'Check this PC' : 'Get llmfit');
        t.append(el('b', null, opts.simple ? 'Find models that fit this PC' : 'Suggestions need llmfit'), el('small', null, 'llmfit is a free tool (MIT) that checks your GPU and RAM and rates open models for them. About 10 MB from its GitHub releases. It reads your hardware only and sends nothing.'));
        b.type = 'button';
        b.onclick = async () => { b.disabled = true; b.textContent = 'Getting it…'; try { const r = await post('/gw/models/fit/install', {}); toast('llmfit ' + r.version + ' installed.', 'ok', 2400); load(); } catch (e) { toast(e.message, 'error', 6000); b.disabled = false; b.textContent = opts.simple ? 'Check this PC' : 'Get llmfit'; } };
        row.append(t, b); body.append(row); return;
      }
      const s = res.system || {}, pc = `${s.gpu || 'this PC'}${s.vram_gb ? ` (${s.vram_gb} GB)` : ''}, ${Math.round(s.ram_gb)} GB RAM`;
      if (opts.simple) {
        const top = picks(res.models);
        body.append(el('small', 'md-note', `Picked for ${pc}. Speed is a rough guide from where the model runs.`));
        if (!top.length) { body.append(el('div', 'ag-empty', 'No model in llmfit\'s list runs well on this PC. Find a model on Hugging Face instead.')); return; }
        for (const p of top) body.append(simpleRow(p));
        return;
      }
      body.append(el('small', 'md-note', `Rated by llmfit for ${pc}. Speed is a rough guide from where the model runs. ${res.listed ? 'Model list from ' + res.listed + '.' : 'Model list built into llmfit, which can miss the newest models.'}`));
      const up = el('button', 'btn fit-more', 'Get the newest model list'); up.type = 'button'; up.title = 'About 23 MB from llmfit\'s GitHub';
      up.onclick = async () => { up.disabled = true; up.textContent = 'Getting it…'; try { const r = await post('/gw/models/fit/catalog', {}); toast(`${r.models.toLocaleString()} models listed.`, 'ok', 2400); load(); } catch (e) { toast(e.message, 'error', 6000); up.disabled = false; up.textContent = 'Get the newest model list'; } };
      body.append(up);
      const list = res.models.filter(m => fits(m, use) && (!find || find.split(/\s+/).every(w => m.name.toLowerCase().includes(w)))).sort(SORTS[sort][1]);
      if (!list.length) { body.append(el('div', 'ag-empty', 'Nothing in llmfit\'s list matches. Try All or another search, or add a model by link in Manage.')); return; }
      for (const m of list.slice(0, shown)) body.append(row(m));
      if (list.length > shown) { const more = el('button', 'btn fit-more', `Show more (${list.length - shown})`); more.type = 'button'; more.onclick = () => { shown += 12; draw(); }; body.append(more); }
    }
    // One pick in setup: its size and speed in words, then Download. Nothing about files, quants or sources.
    function simpleRow({ size, about, m }) {
      const r = el('div', 'md-row fit-row fit-simple'), t = el('div', 'md-t'), b = el('button', 'btn primary', 'Download'), name = friendly(m.name);
      r.dataset.size = size.toLowerCase();
      t.append(el('b', null, `${size} · ${speed(m)}`), el('small', null, [name, about, m.caps.includes('vision') ? 'Can see images.' : ''].filter(Boolean).join(' ')));
      b.type = 'button'; b.setAttribute('aria-label', `Download ${name}`);
      b.onclick = async () => {
        b.disabled = true; b.textContent = 'Starting…';
        try {
          let got = null;
          for (const repo of m.repos) { const all = (await req('/gw/models/hf?repo=' + encodeURIComponent(repo))).files, f = choose(all, m.quant); if (f) { got = { repo, all, f }; break; } }
          if (!got) throw new Error(`Couldn't find a file of ${name} to download. Find a model on Hugging Face instead.`);
          for (const j of jobs(got.repo, got.all, got.f, name, m.caps.includes('vision'), opts.use || '')) await post('/gw/models/download', j);
          toast(`Downloading ${name}. It keeps going if you close this.`, 'ok', 3200); if (opts.onStarted) opts.onStarted(name);
        } catch (e) { toast(e.message, 'error', 6000); }
        b.disabled = false; b.textContent = 'Download';
      };
      r.append(t, b); return r;
    }
    function row(m) {
      const r = el('div', 'md-row fit-row'), t = el('div', 'md-t'), b = el('button', 'btn', 'Get');
      const bits = [m.params + (m.moe ? ' MoE' : ''), RUN[m.run] || m.run, speed(m).toLowerCase() + ' replies', FIT[m.fit] || m.fit, m.quant, m.caps.includes('vision') ? 'sees images' : '', m.license].filter(Boolean);
      t.append(el('b', null, m.name), el('small', null, bits.join(' · ')));
      b.type = 'button'; b.onclick = () => pick(r, t, b, m);
      r.append(t, b); return r;
    }
    // Choose where from (llmfit lists GGUF repos) and which file (size/quality), then download it.
    async function pick(r, t, b, m) {
      b.hidden = true;
      const form = el('div', 'fit-pick'), src = el('select', 'text-input'), q = el('select', 'text-input'), vis = el('label', 'fit-vis'), cb = el('input'), go = el('button', 'btn primary', 'Download'), no = el('button', 'btn', 'Cancel');
      src.setAttribute('aria-label', 'From'); q.setAttribute('aria-label', 'File');
      for (const x of m.repos) { const o = el('option', null, x); o.value = x; src.append(o); }
      cb.type = 'checkbox'; vis.append(cb, ' Also get its vision file (lets Chat see images)'); go.type = 'button'; no.type = 'button';
      no.onclick = () => { form.remove(); b.hidden = false; };
      const nm = el('input', 'text-input'), role = el('select', 'text-input');
      nm.value = friendly(m.name); nm.maxLength = 80; nm.setAttribute('aria-label', 'Name to show'); nm.title = 'Name to show in Chat, Code and Manage';
      role.setAttribute('aria-label', 'Use it for');
      for (const [v, label] of [['chat,code', 'Use for Chat and Code'], ['chat', 'Use for Chat'], ['code', 'Use for Code'], ['', 'Only download']]) { const o = el('option', null, label); o.value = v; role.append(o); }
      role.value = opts.use || '';
      form.append(src, q, nm, role, vis, go, no); t.append(form);
      let all = [];
      async function files() {
        q.innerHTML = ''; q.append(el('option', null, 'Loading…')); go.disabled = true; vis.hidden = true;
        try {
          all = (await req('/gw/models/hf?repo=' + encodeURIComponent(src.value))).files;
          const models = mains(all), hasVision = all.some(f => /mmproj/i.test(f.path));
          q.innerHTML = '';
          for (const f of models) {
            const o = el('option', null, `${f.path.split('/').pop().replace(shard, '.gguf')} · ${GB(partsOf(all, f).reduce((a, x) => a + x.bytes, 0))}`);
            o.value = f.path; o._file = f; q.append(o);
          }
          if (!models.length) { q.append(el('option', null, 'No GGUF files here')); return; }
          const hit = choose(all, m.quant); if (hit) q.value = hit.path;
          vis.hidden = !hasVision; cb.checked = hasVision && m.caps.includes('vision'); go.disabled = false;
        } catch (e) { q.innerHTML = ''; q.append(el('option', null, 'Could not list files: ' + e.message)); }
      }
      src.onchange = files; await files();
      go.onclick = async () => {
        const o = q.selectedOptions[0];
        const name = nm.value.trim().replace(/\.gguf$/i, '').replace(/[<>:"\/\\|?*]/g, '');
        if (!name) { toast('Give it a name first.', 'info'); nm.focus(); return; }
        go.disabled = true;
        try { for (const j of jobs(src.value, all, o._file, name, cb.checked && !vis.hidden, role.value)) await post('/gw/models/download', j); toast(`Downloading ${name}. It keeps going if you close this.`, 'ok', 3200); form.remove(); b.hidden = false; if (opts.onStarted) opts.onStarted(name); }
        catch (e) { toast(e.message, 'error', 5200); go.disabled = false; }
      };
    }
    load();
    return { reload: load };
  }
  return { mount, picks, speed, choose, mains };
})();
