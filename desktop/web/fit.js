// Northstar page: model picks for this PC's hardware, from llmfit (gw\fit.ps1, /gw/models/fit, /gw/models/hf).
// Fit.mount(box, {onStarted}) draws the list into any box: the Manage sheet's "Add a model" uses it, and a first-start
// screen can too. Pick one, choose the file, and it downloads through /gw/models/download like a pasted link.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
const Fit = (() => {
  const USES = [['', 'All'], ['chat', 'Chat'], ['coding', 'Coding'], ['reasoning', 'Reasoning'], ['multimodal', 'Vision']];
  // llmfit files each model under one category, so an all-rounder that also sees images is only "Multimodal". It chats,
  // codes and reasons too, so it shows under those as well.
  const fits = (m, use) => { const c = (m.category || '').toLowerCase(); return !use || c === use || (use === 'multimodal' ? m.caps.includes('vision') : c === 'multimodal' || c === 'general'); };
  // "Strongest recent": the biggest models of the last year that this PC still runs at a comfortable speed come first.
  // llmfit's own score favors small models, which hid what a PC can really run. MoE models split between GPU and RAM get
  // a lower bar: llmfit estimated 8 tok/s for a 35B one that a 12 GB card really ran at over 30. Q1/Q2 files are squeezed so
  // hard that a bigger model is no longer a better one, so they don't count as strong. All of them stay in the list.
  const recent = m => (m.date || '') > new Date(Date.now() - 365 * 864e5).toISOString().slice(0, 10) && m.tps >= (m.run === 'moe_offload' ? 5 : 15) && m.fit !== 'marginal' && !/^I?Q[12]/i.test(m.quant || '');
  const SORTS = { strong: ['Strongest recent', (a, b) => recent(b) - recent(a) || b.params_b - a.params_b || b.repos.length - a.repos.length],
                  score: ['llmfit score', (a, b) => b.score - a.score], tps: ['Fastest', (a, b) => b.tps - a.tps],
                  params: ['Biggest', (a, b) => b.params_b - a.params_b], date: ['Newest', (a, b) => (b.date || '').localeCompare(a.date || '')] };
  const RUN = { gpu: 'on the GPU', moe_offload: 'GPU + RAM (MoE)', cpu_offload: 'GPU + RAM (slower)', cpu_only: 'CPU only', tensor_parallel: 'several GPUs' };
  const FIT = { perfect: 'fits easily', good: 'good fit', marginal: 'tight fit' };
  const GB = b => (b / 1073741824).toFixed(1) + ' GB';
  const shard = /-(\d{5})-of-(\d{5})\.gguf$/i;
  // A short name to start from: "org/Model-35B-A3B-it-GGUF" -> "Model-35B it". It becomes the file name, which is what
  // Chat, Code and Manage show.
  function friendly(name) {
    const parts = name.split('/').pop().split(/[-_\s]+/).filter(p => p && !/^(A\d+(\.\d+)?B|GGUF|UD|I?Q\d\w*)$/i.test(p));
    return parts.reduce((a, p) => a + (a ? (/^\d+(\.\d+)?B$/i.test(p) ? '-' : ' ') : '') + p, '') || 'My model';
  }

  function mount(box, opts = {}) {
    let use = '', sort = 'strong', shown = 12, res = null, find = '';
    box.classList.add('llmfit');
    const head = el('div', 'fit-head'), uses = el('div', 'seg fit-uses'), sel = el('select', 'text-input fit-sort'), body = el('div', 'md-list'), q = el('input', 'text-input fit-find');
    uses.setAttribute('role', 'group'); uses.setAttribute('aria-label', 'What for');
    for (const [v, label] of USES) { const b = el('button', null, label); b.type = 'button'; b.dataset.use = v; b.onclick = () => { use = v; shown = 12; mark(); if (res && res.installed) draw(); }; uses.append(b); }
    for (const [v, [label]] of Object.entries(SORTS)) { const o = el('option', null, label); o.value = v; sel.append(o); }
    sel.setAttribute('aria-label', 'Sort'); sel.onchange = () => { sort = sel.value; draw(); };
    q.type = 'search'; q.placeholder = 'Search by name'; q.setAttribute('aria-label', 'Search models'); q.oninput = () => { find = q.value.trim().toLowerCase(); shown = 12; if (res && res.installed) draw(); };
    head.append(uses, sel, q); box.replaceChildren(head, body);

    const mark = () => { for (const b of uses.children) b.setAttribute('aria-pressed', b.dataset.use === use); };
    async function load() {
      mark();
      body.replaceChildren(el('div', 'ag-empty', 'Checking what fits this PC…'));
      try { res = await req('/gw/models/fit'); draw(); }
      catch (e) { body.replaceChildren(el('div', 'ag-empty', 'llmfit could not run: ' + e.message)); }
    }
    function draw() {
      body.innerHTML = '';
      if (!res.installed) {
        const row = el('div', 'md-row'), t = el('div', 'md-t'), b = el('button', 'btn primary', 'Get llmfit');
        t.append(el('b', null, 'Suggestions need llmfit'), el('small', null, 'A free tool (MIT) that checks your GPU and RAM and rates open models for them. About 10 MB from its GitHub releases. It reads your hardware only and sends nothing.'));
        b.type = 'button';
        b.onclick = async () => { b.disabled = true; b.textContent = 'Getting it…'; try { const r = await post('/gw/models/fit/install', {}); toast('llmfit ' + r.version + ' installed.', 'ok', 2400); load(); } catch (e) { toast(e.message, 'error', 6000); b.disabled = false; b.textContent = 'Get llmfit'; } };
        row.append(t, b); body.append(row); return;
      }
      const s = res.system || {};
      body.append(el('small', 'md-note', `Rated by llmfit for ${s.gpu || 'this PC'}${s.vram_gb ? ` (${s.vram_gb} GB)` : ''}, ${Math.round(s.ram_gb)} GB RAM. Speeds are estimates. ${res.listed ? 'Model list from ' + res.listed + '.' : 'Model list built into llmfit, which can miss the newest models.'}`));
      const up = el('button', 'btn fit-more', 'Get the newest model list'); up.type = 'button'; up.title = 'About 23 MB from llmfit\'s GitHub';
      up.onclick = async () => { up.disabled = true; up.textContent = 'Getting it…'; try { const r = await post('/gw/models/fit/catalog', {}); toast(`${r.models.toLocaleString()} models listed.`, 'ok', 2400); load(); } catch (e) { toast(e.message, 'error', 6000); up.disabled = false; up.textContent = 'Get the newest model list'; } };
      body.append(up);
      const list = res.models.filter(m => fits(m, use) && (!find || find.split(/\s+/).every(w => m.name.toLowerCase().includes(w)))).sort(SORTS[sort][1]);
      if (!list.length) { body.append(el('div', 'ag-empty', 'Nothing in llmfit\'s list matches. Try All or another search, or add a model by link in Manage.')); return; }
      for (const m of list.slice(0, shown)) body.append(row(m));
      if (list.length > shown) { const more = el('button', 'btn fit-more', `Show more (${list.length - shown})`); more.type = 'button'; more.onclick = () => { shown += 12; draw(); }; body.append(more); }
    }
    function row(m) {
      const r = el('div', 'md-row fit-row'), t = el('div', 'md-t'), b = el('button', 'btn', 'Get');
      const bits = [m.params + (m.moe ? ' MoE' : ''), RUN[m.run] || m.run, m.tps ? `~${Math.round(m.tps)} tok/s` : '', FIT[m.fit] || m.fit, m.quant, m.caps.includes('vision') ? 'sees images' : '', m.license].filter(Boolean);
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
      let mmproj = [];
      async function files() {
        q.innerHTML = ''; q.append(el('option', null, 'Loading…')); go.disabled = true; vis.hidden = true;
        try {
          const d = await req('/gw/models/hf?repo=' + encodeURIComponent(src.value)), all = d.files;
          mmproj = all.filter(f => /mmproj/i.test(f.path));
          const models = all.filter(f => !/mmproj/i.test(f.path) && (!shard.test(f.path) || /-00001-of-/i.test(f.path)));
          q.innerHTML = '';
          for (const f of models) {
            const parts = shard.test(f.path) ? all.filter(x => x.path.replace(shard, '') === f.path.replace(shard, '') && shard.test(x.path)) : [f];
            const o = el('option', null, `${f.path.split('/').pop().replace(shard, '.gguf')} · ${GB(parts.reduce((a, x) => a + x.bytes, 0))}`);
            o.value = f.path; o._parts = parts; q.append(o);
          }
          if (!models.length) { q.append(el('option', null, 'No GGUF files here')); return; }
          const want = new RegExp('[-_.]' + (m.quant || 'Q4_K_M').replace(/[^\w]/g, '') + '(?=[-.]|$)', 'i');
          const hit = [...q.options].find(o => want.test(o.value)); if (hit) q.value = hit.value;
          vis.hidden = !mmproj.length; cb.checked = !!mmproj.length && m.caps.includes('vision'); go.disabled = false;
        } catch (e) { q.innerHTML = ''; q.append(el('option', null, 'Could not list files: ' + e.message)); }
      }
      src.onchange = files; await files();
      go.onclick = async () => {
        const o = q.selectedOptions[0], repo = src.value, url = p => `https://huggingface.co/${repo}/resolve/main/${p.split('/').map(encodeURIComponent).join('/')}`;
        const name = nm.value.trim().replace(/\.gguf$/i, '').replace(/[<>:"\/\\|?*]/g, '');
        if (!name) { toast('Give it a name first.', 'info'); nm.focus(); return; }
        // Parts keep their -00001-of-00002 numbering: the loader needs it.
        const jobs = o._parts.map(f => ({ kind: 'llm', url: url(f.path), name: name + ((f.path.match(shard) || [])[0] || '.gguf'), main: f.path === o.value }));
        if (cb.checked && !vis.hidden) {
          // The vision file is matched to its model by the model's name (gw\models.ps1 Set-LlmModel).
          const mp = mmproj.find(f => /f16/i.test(f.path) && !/bf16/i.test(f.path)) || mmproj[0];
          jobs.push({ kind: 'llm', url: url(mp.path), name: `${name}-mmproj.gguf` });
        }
        if (role.value) { const group = 'g' + Date.now().toString(36); for (const j of jobs) Object.assign(j, { use: role.value.split(','), group, count: jobs.length }); }
        go.disabled = true;
        try { for (const j of jobs) await post('/gw/models/download', j); toast(`Downloading ${name}. It keeps going if you close this.`, 'ok', 3200); form.remove(); b.hidden = false; if (opts.onStarted) opts.onStarted(name); }
        catch (e) { toast(e.message, 'error', 5200); go.disabled = false; }
      };
    }
    load();
    return { reload: load };
  }
  return { mount };
})();
