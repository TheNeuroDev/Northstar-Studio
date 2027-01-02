// Northstar page: Manage sheet (rail > Manage): where your work is stored, and your models: add (download link or
// upload), rename, delete, and pick Chat's or Code's model. Gateway: gw\models.ps1 (/gw/models*).
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
const Models = (() => {
  let data = null, poll = null, kind = 'llm';
  const opened = new Set();   // groups left open stay open when the list redraws
  const sheet = $('#modelsSheet');
  const GB = b => (b / 1073741824).toFixed(b >= 10737418240 ? 0 : 1) + ' GB';
  const size = b => (b >= 1073741824 ? GB(b) : fmtBytes(b));
  // Where each place opens in the app.
  const OPEN = { studio: ['Open Gallery', () => { sheet.close(); $('#railArch').click(); }],
                 chats: ['Open Chat', () => { sheet.close(); goView('chat', { user: true }); }],
                 code: ['Open Code', () => { sheet.close(); goView('code', { user: true }); }] };

  async function load() {
    Engine.load();
    try { data = await req('/gw/models'); render(); }
    catch (e) { $('#mdStorage').replaceChildren(el('div', 'ag-empty', 'Could not reach your computer: ' + e.message)); }
    const busy = data && data.downloads.some(d => d.status === 'running');
    clearTimeout(poll); if (busy && sheet.open) poll = setTimeout(load, 2000);
  }
  function render() {
    // Storage: what the app has made, and how much room is left.
    const st = $('#mdStorage'); st.innerHTML = '';
    for (const p of data.storage || []) {
      const row = el('div', 'md-row'), t = el('div', 'md-t');
      t.append(el('b', null, p.label), el('small', null, `${size(p.bytes)} · ${p.files} file${p.files === 1 ? '' : 's'} · ${p.path}`));
      row.append(t);
      if (OPEN[p.key]) { const b = el('button', 'btn', OPEN[p.key][0]); b.type = 'button'; b.onclick = OPEN[p.key][1]; row.append(b); }
      st.append(row);
    }
    if (data.free != null) st.append(el('div', 'md-free', `${GB(data.free)} free on your computer`));
    // Downloads in progress.
    const dl = $('#mdDownloads'); dl.innerHTML = '';
    for (const d of data.downloads || []) {
      const row = el('div', 'md-row md-dl'), t = el('div', 'md-t');
      t.append(el('b', null, d.name), el('small', null, d.status === 'running' ? d.stage : d.status === 'done' ? 'Downloaded' : (d.error || d.status)));
      if (d.status === 'running') { const bar = el('div', 'md-bar'); const i = el('i'); i.style.width = (d.progress || 2) + '%'; bar.append(i); t.append(bar); }
      row.append(t);
      if (d.status === 'running') { const c = el('button', 'btn', 'Cancel'); c.type = 'button'; c.onclick = () => post('/gw/models/cancel', { task: d.id }).then(load, e => toast(e.message, 'error')); row.append(c); }
      dl.append(row);
    }
    llmList();
    list($('#mdImage'), data.image.files, 'image');
    engines(data.engines || []);
    const fs = $('#mdFolder'), cur = fs.value; fs.innerHTML = '';
    for (const f of data.image.folders || []) { const o = el('option', null, f); o.value = f; fs.append(o); }
    if (cur) fs.value = cur;
    $('#mdHfNote').hidden = !!data.hf_token;
  }
  // A model is often several files (split parts, a vision file, an image model's text encoder and VAE), so files are
  // shown under the model they belong to: an image model = the image setting that uses them; anything else = the
  // file name without its size/precision/part tags. Models in use first, each with a green "In use" tag.
  const family = p => p.split('/').pop().replace(/\.(gguf|safetensors|ckpt|pt|pth|bin|onnx)$/i, '').replace(/-\d{5}-of-\d{5}$/, '')
    .replace(/[-_.](UD[-_])?I?Q\d(_[A-Z0-9]+)*(?=$|[-_.])/gi, '').replace(/[-_.](bf16|fp16|f16|f32|fp32|fp8)(?=$|[-_.])/gi, '')
    .replace(/(^|[-_.])mmproj(?=$|[-_.])/gi, '').replace(/[-_.](high|low)(noise)?(?=$|[-_.])/gi, '').replace(/^[-_.]+|[-_.]+$/g, '') || p;
  const role = u => u.replace(/ \(vision\)$/, '');
  function groups(files, k) {
    const map = new Map(), add = (key, name, f, use) => {
      if (!map.has(key)) map.set(key, { name, files: [], used: new Set() });
      const g = map.get(key); g.files.push(f); if (use) g.used.add(use);
    };
    // A vision file Chat or Code uses joins the model that role uses, whatever it's called (it may have been renamed).
    const owner = {};
    for (const f of files) if (!f.vision) for (const u of f.used) owner[u] = owner[u] || family(f.path);
    for (const f of files) {
      const img = k === 'image' && f.used.filter(u => u.startsWith('Image: '));
      // "Image: <label> (<what for>)": grouped by label, tagged with what the app uses it for.
      if (img && img.length) { for (const u of img) { const m = u.slice(7).match(/^(.*?)(?: \((.*)\))?$/); add('i:' + m[1], m[1], f, m[2] || 'Image'); } continue; }
      const n = (f.vision && f.used.map(u => owner[role(u)]).find(Boolean)) || family(f.path);
      add('f:' + n.toLowerCase(), n, f, null); for (const u of f.used) map.get('f:' + n.toLowerCase()).used.add(role(u));
    }
    return [...map.values()];
  }
  function list(box, files, k) {
    box.innerHTML = '';
    if (!files.length) { box.append(el('div', 'ag-empty', 'None yet. Add one below.')); return; }
    const all = groups(files, k), used = all.filter(g => g.used.size), idle = all.filter(g => !g.used.size);
    for (const g of used) box.append(group(g, k));
    if (idle.length) {
      box.append(el('div', 'md-sub', `Not currently used · ${idle.length} model${idle.length === 1 ? '' : 's'} · ${size(idle.reduce((a, g) => a + g.files.reduce((b, f) => b + f.bytes, 0), 0))}`));
      for (const g of idle) box.append(group(g, k));
    }
  }
  // Chat & Code models: one list, showing what the engine picked above can run. llama.cpp = the files on the desktop.
  function llmList() {
    if (Engine.picked() === 'magnitude') Engine.models($('#mdLlm'));
    else if (data) list($('#mdLlm'), data.llm.files, 'llm');
  }
  // Voice, music and Clip engines keep their own model folders (gw\models.ps1 $engines): shown with sizes, not edited
  // here, since each engine downloads again whatever it finds missing.
  function engines(list) {
    const box = $('#mdEngines'); box.innerHTML = ''; $('#mdEngSec').hidden = !list.length;
    for (const e of list) {
      const d = el('details', 'md-group'), s = el('summary'), t = el('div', 'md-t'), key = 'eng:' + e.key;
      d.dataset.name = e.label; d.open = opened.has(key); d.ontoggle = () => { if (d.open) opened.add(key); else opened.delete(key); };
      t.append(el('b', null, e.label), el('small', null, `${size(e.bytes)} · ${e.path}`), el('span', 'md-inuse', 'In use · ' + e.used));
      s.append(t); d.append(s);
      const inner = el('div', 'md-list');
      for (const p of e.parts) {
        const r = el('div', 'md-row'), pt = el('div', 'md-t'); pt.append(el('b', null, p.name), el('small', null, size(p.bytes)));
        const del = el('button', 'icon-btn ag-rm', null); del.type = 'button'; del.innerHTML = IC.x; del.title = 'Delete (the engine downloads it again if it needs it)'; del.setAttribute('aria-label', 'Delete ' + p.name);
        del.onclick = () => remove(del, null, null, p.name, { url: '/gw/models/engine-delete', body: { key: e.key, dir: p.dir } });
        r.append(pt, del); inner.append(r);
      }
      inner.append(el('small', 'md-note', 'Its engine manages these files: one it needs and finds missing is downloaded again on its next start.'));
      d.append(inner); box.append(d);
    }
  }
  function group(g, k) {
    const d = el('details', 'md-group'), s = el('summary'), t = el('div', 'md-t'), bytes = g.files.reduce((a, f) => a + f.bytes, 0);
    const key = k + ':' + g.name; d.dataset.name = g.name; d.open = opened.has(key);
    d.ontoggle = () => { if (d.open) opened.add(key); else opened.delete(key); };
    t.append(el('b', null, g.name), el('small', null, `${g.files.length} file${g.files.length === 1 ? '' : 's'} · ${size(bytes)}`));
    // With Magnitude running Chat and Code, llama.cpp's chosen files are kept for when you switch back, not in use.
    const idle = k === 'llm' && Engine.inUse() === 'magnitude';
    if (g.used.size) t.append(el('span', idle ? 'md-inuse idle' : 'md-inuse', (idle ? 'For llama.cpp · ' : 'In use · ') + [...g.used].join(', ')));
    // A vision file only joins a model's group once Chat or Code has it attached, so this tag means "this model can see images".
    if (g.files.some(f => f.vision) && g.files.some(f => !f.vision)) t.append(el('span', 'md-vision', 'can see images'));
    const del = el('button', 'icon-btn ag-rm', null); del.type = 'button'; del.innerHTML = IC.x; del.title = 'Delete all its files'; del.setAttribute('aria-label', 'Delete ' + g.name);
    del.onclick = e => { e.preventDefault(); remove(del, g.files.map(f => f.path), k, g.name); };
    s.append(t, del); d.append(s);
    const box = el('div', 'md-list'); for (const f of g.files) box.append(fileRow(f, k)); d.append(box);
    return d;
  }
  function fileRow(f, k) {
    const row = el('div', 'md-row'), t = el('div', 'md-t');
    const tags = [size(f.bytes), f.parts > 1 ? f.parts + ' parts' : '', f.vision ? 'vision projector' : '', f.complete ? '' : 'not marked complete'].filter(Boolean).join(' · ');
    t.append(el('b', null, f.path.replace(/-00001-of-\d{5}(?=\.gguf$)/, '')), el('small', null, tags));   // a split model counts as one: the tags say how many parts
    if (f.used.length) { const u = el('div', 'md-used'); for (const x of f.used) u.append(el('span', null, x)); t.append(u); }
    row.append(t);
    const acts = el('div', 'md-acts');
    if (k === 'llm' && !f.vision) for (const role of ['chat', 'code']) {
      const label = role === 'chat' ? 'Chat' : 'Code';
      if (f.used.includes(label)) continue;
      const b = el('button', 'btn', 'Use for ' + label); b.type = 'button';
      b.onclick = async () => { try { const r = await post('/gw/models/use', { role, path: f.path }); toast(`${label} model: ${r.name}. It loads next time ${label} starts.`, 'ok', 3600); load(); } catch (e) { toast(e.message, 'error'); } };
      acts.append(b);
    }
    if (k === 'image' && /^upscale_models\/[^/]+\.(pth|safetensors)$/i.test(f.path) && f.complete && !f.used.includes('Upscale')) {   // your own upscaler, or one picked before
      const b = el('button', 'btn', 'Use for Upscale'); b.type = 'button';
      b.onclick = async () => { try { const r = await post('/gw/models/use', { role: 'upscale', path: f.path }); toast(`Upscale uses ${r.name} from now on.`, 'ok', 3600); load(); } catch (e) { toast(e.message, 'error'); } };
      acts.append(b);
    }
    const ren = el('button', 'icon-btn', null); ren.type = 'button'; ren.innerHTML = IC.edit; ren.title = 'Rename'; ren.setAttribute('aria-label', 'Rename ' + f.path);
    ren.onclick = () => rename(row, t, f, k);
    const del = el('button', 'icon-btn ag-rm', null); del.type = 'button'; del.innerHTML = IC.x; del.title = 'Delete'; del.setAttribute('aria-label', 'Delete ' + f.path);
    del.onclick = () => remove(del, [f.path], k, f.path);
    acts.append(ren, del); row.append(acts);
    return row;
  }
  function rename(row, t, f, k) {
    const leaf = f.path.split('/').pop(), inp = el('input', 'text-input md-ren');
    // Split models live as name-00001-of-00002.gguf + name-00002-of-00002.gguf and the loader needs that numbering,
    // so the box shows just the base name; the gateway puts the numbering back on every part.
    const split = leaf.match(/^(.*)-00001-of-\d{5}\.gguf$/), base = split ? split[1] : leaf;
    inp.value = base; inp.setAttribute('aria-label', 'New name');
    t.replaceChildren(inp); inp.focus(); inp.setSelectionRange(0, split ? base.length : (base.lastIndexOf('.') > 0 ? base.lastIndexOf('.') : base.length));
    if (split) t.append(el('small', 'md-note', 'Split files keep their -00001-of-00002 numbering: the loader needs it.'));
    let done = false;
    const finish = async ok => {
      if (done) return; done = true;
      const to = inp.value.trim();
      if (!ok || !to || to === leaf) { render(); return; }
      try {
        await post('/gw/models/rename', { kind: k, path: f.path, to });
        toast('Renamed. Settings that used it were updated.', 'ok', 2800);
      }
      catch (e) { toast(e.message, 'error'); }
      load();
    };
    inp.onkeydown = e => { if (e.key === 'Enter') finish(true); if (e.key === 'Escape') finish(false); };
    inp.onblur = () => finish(true);
  }
  // Delete: two taps. If a setting uses the file, the second tap says which, and a third deletes it anyway.
  async function remove(btn, paths, k, what, eng) {
    if (!btn.classList.contains('armed')) { btn.classList.add('armed'); btn.title = 'Tap again to delete'; setTimeout(() => { btn.classList.remove('armed'); delete btn.dataset.force; }, 4000); return; }
    try {
      const force = btn.dataset.force === '1';
      const r = eng ? await post(eng.url, { ...eng.body, force }) : await post('/gw/models/delete', { kind: k, paths, force });
      if (r.failed && r.failed.length) toast(r.failed[0].error, 'error', 5200); else toast('Deleted ' + what, 'ok', 2400);
      load();
    } catch (e) {
      if (e.status === 409 && e.data && e.data.used) { btn.dataset.force = '1'; toast(`${[...new Set(e.data.used.flatMap(u => u.used))].join(', ')} use${e.data.used.length > 1 || e.data.used[0].used.length > 1 ? '' : 's'} this. Tap delete once more to delete it anyway.`, 'warn', 5200); return; }
      toast(e.message, 'error');
    }
  }
  // Add: a download link, or a file from this device (streamed to the desktop with progress).
  function syncAdd() {
    for (const b of $$('#mdKind button')) b.setAttribute('aria-pressed', b.dataset.kind === kind);
    $('#mdFolderRow').hidden = kind !== 'image';
    $('#mdFitBox').hidden = kind !== 'llm';   // llmfit rates Chat/Code (LLM) models only
    $('#mdHfBrowse').hidden = kind !== 'llm';
    $('#mdGo').disabled = !$('#mdUrl').value.trim();
  }
  for (const b of $$('#mdKind button')) b.onclick = () => { kind = b.dataset.kind; syncAdd(); };
  // Suggestions run llmfit on the desktop, so only when opened (first time per page load).
  let fit = null;
  $('#mdFitBox').ontoggle = () => { if ($('#mdFitBox').open && !fit) fit = Fit.mount($('#mdFit'), { onStarted: load }); };
  $('#mdUrl').oninput = syncAdd;
  $('#mdGo').onclick = async () => {
    const b = $('#mdGo'); b.disabled = true;
    try { await post('/gw/models/download', { kind, url: $('#mdUrl').value.trim(), folder: kind === 'image' ? $('#mdFolder').value : '' }); $('#mdUrl').value = ''; toast('Download started. It keeps going if you close this.', 'ok', 3200); load(); }
    catch (e) { toast(e.message, 'error', 5200); }
    syncAdd();
  };
  $('#mdUpload').onclick = () => $('#mdFile').click();
  $('#mdFile').onchange = () => {
    const f = $('#mdFile').files[0]; $('#mdFile').value = ''; if (!f) return;
    const q = new URLSearchParams({ kind, name: f.name, folder: kind === 'image' ? $('#mdFolder').value : '' });
    const x = new XMLHttpRequest(), bar = $('#mdUpBar'), info = $('#mdUpInfo');
    $('#mdUpRow').hidden = false; info.textContent = `Uploading ${f.name}…`; bar.style.width = '1%';
    x.upload.onprogress = e => { if (e.lengthComputable) { bar.style.width = (100 * e.loaded / e.total).toFixed(1) + '%'; info.textContent = `Uploading ${f.name}: ${size(e.loaded)} of ${size(e.total)}`; } };
    x.onloadend = () => {
      $('#mdUpRow').hidden = true; let d = {}; try { d = JSON.parse(x.responseText); } catch { }
      if (x.status === 200) toast(`${f.name} added.`, 'ok', 2800); else toast(d.error || 'The upload failed.', 'error', 5200);
      load();
    };
    $('#mdUpCancel').onclick = () => x.abort();
    x.open('POST', '/gw/models/upload?' + q); x.send(f);
  };
  // Chat & Code engine: llama.cpp or Magnitude (gw\models.ps1 /gw/models/engine, northstar.json). The pros and cons
  // are plain text below: edit them when new measurements come in. Numbers are from one test PC, so they say so.
  const ENGINE_INFO = {
    llama: { name: 'llama.cpp', about: 'Pick this for the steadiest setup. It runs the model files in your list below, and it is the engine Northstar is built and tested on.',
      good: ['Loads fast: a first answer in about 11 s after a reload.',
             'Runs every model file in your list, including vision models (images in Chat and Code).',
             'Hands the GPU to Studio right away.'],
      watch: ['Answers more slowly: about 34 tokens (word pieces) a second.',
              'Long prompts start slowly: about 57 s before the first word at 24,000 tokens.'] },
    magnitude: { name: 'Magnitude', about: 'Pick this for faster answers and models bigger than your GPU. It runs models from its own list (magnitude.dev), streaming parts of big models from RAM and the SSD.',
      good: ['Answers about twice as fast: 60 to 71 tokens a second.',
             'Long prompts start quickly: about 6 s before the first word at 24,000 tokens.',
             'Runs models bigger than your GPU and RAM: a 74B model still gave 26 to 34 tokens a second.',
             "Code's tool calls were right 20 times out of 20 (llama.cpp: 19)."],
      watch: ['Loads slowly: about 42 s after a reload, and longer the first time while it tunes the model for your GPU.',
              'Tunes models on the GPU while idle, so Northstar closes it before Studio runs and reloads Chat afterwards.',
              "Runs only the models in Magnitude's own list, shown below. No vision models.",
              'Unloads a model after an hour unused (a Magnitude setting), so the next message waits for a load.',
              'Not yet tested over long runs, so stability is unconfirmed.'] },
    note: 'Measured Dec 23, 2026 on one computer with a 12 GB GPU and a 35B mixture-of-experts model, 3 runs each. Your computer will differ.'
  };
  const Engine = (() => {
    const box = $('#mdLlmEngine'); let cur = null, pick = '', mag = null, reading = false, magErr = '';   // pick: the engine being looked at; '' = the one in use
    const f = (id, label, input) => { const l = el('label', 'md-ef'); l.append(el('span', null, label), input); input.id = id; return l; };
    const inp = (ph, mode) => { const i = el('input', 'text-input'); i.type = 'text'; i.placeholder = ph; i.autocomplete = 'off'; i.spellcheck = false; i.setAttribute('autocapitalize', 'none'); if (mode) i.inputMode = mode; return i; };
    async function load() {
      try { cur = await req('/gw/models/engine'); pick = pick || cur.engine; draw(); }
      catch (e) { box.replaceChildren(el('div', 'ag-empty', 'Could not read the engine setting: ' + e.message)); }
    }
    function list(title, items, cls) { const d = el('div', 'md-eng-l ' + cls); d.append(el('b', null, title)); const u = el('ul'); for (const t of items) u.append(el('li', null, t)); d.append(u); return d; }
    function draw() {
      const m = cur.magnitude, info = ENGINE_INFO[pick];
      box.innerHTML = '';
      const seg = el('div', 'seg'); seg.setAttribute('role', 'group'); seg.setAttribute('aria-label', 'Engine for Chat and Code');
      for (const k of ['llama', 'magnitude']) {
        const b = el('button', null, ENGINE_INFO[k].name + (cur.engine === k ? ' · in use' : '')); b.type = 'button'; b.dataset.eng = k; b.setAttribute('aria-pressed', pick === k);
        b.onclick = () => { pick = k; draw(); llmList(); }; seg.append(b);
      }
      // One card: the choice, what the picked engine does, then its pros and cons (folded), its settings and Save, so the
      // description reads as part of the choice and not as a separate box.
      const card = el('div', 'md-eng-card'), facts = el('details', 'md-eng-info'), sum = el('summary', null, `Strengths and trade-offs of ${info.name}`);
      facts.append(sum, list('Strengths', info.good, 'good'), list('Trade-offs', info.watch, 'watch'), el('small', 'md-note', ENGINE_INFO.note));
      card.append(el('b', 'md-eng-title', 'Engine'), seg, el('p', 'md-eng-about', info.about), facts);
      box.append(card);
      if (pick === 'magnitude') {
        const mag = el('div', 'md-eng-mag');
        mag.append(
          el('small', 'md-note md-mag-found ' + (m.found ? 'ok' : 'bad'), m.found ? 'Magnitude found: ' + m.found : 'Magnitude is not installed on your computer yet (magnitude.dev), or not where Northstar looks. Set its path under More.'));
        const more = el('details', 'md-eng-more'), sum = el('summary', null, 'More');
        const quit = el('label', 'toggle'), qs = el('span'), qi = el('input'), sw = el('span', 'switch');
        qs.append(el('b', null, 'Quit Magnitude when Studio needs the GPU'), el('small', null, 'On: Studio gets the whole GPU, and Chat loads again afterwards. Off: only the model is unloaded, and Magnitude may keep tuning models on the GPU.'));
        qi.type = 'checkbox'; qi.id = 'mdMagQuit'; qi.checked = m.quitForGpu; quit.append(qs, qi, sw);
        const exe = inp('Found automatically'), port = inp('10100', 'numeric'), lim = inp('900', 'numeric');
        exe.value = m.exe; port.value = m.port; lim.value = m.loadTimeoutSec;
        more.append(sum, quit, f('mdMagExe', 'magnitude.exe', exe), f('mdMagPort', "Magnitude's port", port), f('mdMagLimit', 'Load time limit (seconds)', lim));
        mag.append(more); card.append(mag);
      }
      // Tapping an engine above only shows it; this button switches to it (one that isn't in use reads "Use <name>").
      const acts = el('div', 'md-eng-acts'), save = el('button', 'btn primary', pick !== cur.engine ? 'Use ' + info.name : 'Save'); save.type = 'button'; save.id = 'mdEngSave';
      acts.append(save, el('small', 'md-note', pick === 'magnitude' && !m.chat ? 'Pick a model below to start using Magnitude.' : 'Applies the next time Chat or Code loads its model.')); card.append(acts);
      const changed = () => {
        if (pick !== cur.engine) return true; if (pick !== 'magnitude') return false;
        const v = id => $('#' + id).value.trim();
        return v('mdMagExe') !== m.exe || v('mdMagPort') !== String(m.port) || v('mdMagLimit') !== String(m.loadTimeoutSec) || $('#mdMagQuit').checked !== m.quitForGpu;
      };
      const sync = () => { save.disabled = !changed() || (pick === 'magnitude' && !m.chat); };
      box.oninput = sync; box.onchange = sync; sync();
      save.onclick = async () => {
        const body = { engine: pick };
        if (pick === 'magnitude') {
          const v = id => $('#' + id).value.trim();
          body.magnitude = { exe: v('mdMagExe'), port: parseInt(v('mdMagPort'), 10) || 0,
            loadTimeoutSec: parseInt(v('mdMagLimit'), 10) || 0, quitForGpu: $('#mdMagQuit').checked };
        }
        save.disabled = true;
        await apply(body); sync();
      };
    }
    async function apply(body) {
        try {
          const r = await post('/gw/models/engine', body), was = cur.engine; cur = r; pick = r.engine; draw(); llmList();
          const name = ENGINE_INFO[r.engine].name;
          if (r.loaded) toast(`Saved. ${name} runs Chat and Code from the next model load.`, 'ok', 9000,
            { label: 'Reload now', fn: () => { const e = S.st && S.st.engine === 'code' ? 'code' : 'llm'; post('/gw/use', { engine: e }).then(() => { toast(`Loading the model with ${name}…`, 'info', 3000); pollStatusSoon(); }, e2 => toast(e2.message, 'error')); } });
          else toast(was === r.engine ? 'Saved.' : `Saved. ${name} runs Chat and Code from now on.`, 'ok', 3600);
        } catch (e) { toast(e.message, 'error', 6000); }
    }
    // Magnitude's models in the Chat & Code list. "Use for" also makes Magnitude the engine: one choice, not two.
    async function read(refresh) {
      reading = true; magErr = ''; llmList();
      try { mag = (await req('/gw/models/magnitude' + (refresh ? '?refresh=1' : ''))).models; } catch (e) { magErr = e.message; }
      reading = false; llmList();
    }
    function models(box) {
      const m = cur.magnitude, on = cur.engine === 'magnitude';
      if (!mag && !reading && !magErr) { read(); return; }
      box.innerHTML = '';
      if (reading) { box.append(el('div', 'ag-empty', "Reading Magnitude's models. This takes about 10 seconds if it isn't running.")); return; }
      if (magErr) box.append(el('div', 'ag-empty', magErr));
      else if (!mag.length) box.append(el('div', 'ag-empty', 'Magnitude has no models yet. Add one in Magnitude, then read the list again.'));
      const uses = { chat: m.chat, code: m.code || m.chat };
      for (const x of mag || []) {
        const row = el('div', 'md-row'), t = el('div', 'md-t'), acts = el('div', 'md-acts');
        t.append(el('b', null, x.name), el('small', null, x.id.startsWith('local:') ? 'From your model files' : x.id.replace(/^hf:/, '').split('/').slice(0, 2).join('/')));
        const used = [['chat', 'Chat'], ['code', 'Code']].filter(([r]) => on && uses[r] === x.id).map(r => r[1]);
        if (used.length) t.append(el('span', 'md-inuse', 'In use · ' + used.join(', ')));
        for (const [r, label] of [['chat', 'Chat'], ['code', 'Code']]) {
          if (used.includes(label)) continue;
          const b = el('button', 'btn', 'Use for ' + label); b.type = 'button';
          b.onclick = () => { const n = { ...uses, [r]: x.id }; n.chat = n.chat || x.id; b.disabled = true; apply({ engine: 'magnitude', magnitude: { chat: n.chat, code: n.code === n.chat ? '' : n.code } }).then(() => { b.disabled = false; }); };
          acts.append(b);
        }
        row.append(t, acts); box.append(row);
      }
      if (on && mag && !magErr) for (const id of new Set(Object.values(uses))) if (id && !mag.some(x => x.id === id)) box.append(el('small', 'md-note', 'Chosen but no longer in Magnitude: ' + id));
      const again = el('button', 'btn', 'Read the list again'); again.type = 'button'; again.id = 'mdMagRead'; again.onclick = () => read(true);
      box.append(el('small', 'md-note', 'To rename or delete model files, tap llama.cpp above.'), again);
    }
    return { load, models, picked: () => pick, inUse: () => cur && cur.engine, reset: () => { pick = ''; magErr = ''; } };
  })();
  // open({ add: 'llm' }) (setup's More ways to add a model): Add a model for that kind, its suggestions open, scrolled to.
  function open(opts = {}) {
    if (opts.add) kind = opts.add;
    syncAdd(); Engine.reset(); const loaded = load(); Setup.icons($('#mdIcons')); sheet.showModal();
    if (!opts.add) return;
    const f = $('#mdFitBox'), to = () => { if (sheet.open) $('#modelsSheet .md-add').scrollIntoView({ block: 'start' }); };
    if (kind === 'llm' && !f.open) f.open = true;
    to(); Promise.resolve(loaded).finally(to);   // again once the lists above it are filled in, which moves it down
  }
  sheet.addEventListener('close', () => clearTimeout(poll));
  $('#railManage').onclick = open;
  $('#mdVersion').textContent = UI.version ? `Version ${UI.version}` : '';
  $('#mdSetup').onclick = () => { sheet.close(); Setup.open({ again: true }); };
  $('#mdFeatures').onclick = () => { sheet.close(); Setup.open({ again: true, step: 'pc' }); };
  $('#mdFindImage').onclick = () => { sheet.close(); Setup.open({ again: true, step: 'studio' }); };   // the live picker (picker.js)

  // Uninstall Northstar (gw\setup.ps1 /gw/uninstall): shows tools\uninstall.ps1's plan first. Removing works only on the
  // PC that runs Northstar, as its own Windows user; anywhere else the sheet shows the command to run there.
  const un = $('#uninstallSheet');
  function unCommand(cmd) { $('#unCmd').textContent = cmd || ''; $('#unCmdRow').hidden = !cmd; }
  async function openUninstall() {
    sheet.close();
    $('#unLead').textContent = 'Checking what would be removed…'; $('#unPlan').hidden = true; $('#unDo').hidden = true; unCommand('');
    $('#unDelete').checked = false; $('#unConfirm').value = ''; $('#unYes').disabled = true;
    un.showModal();
    let d;
    try { d = await req('/gw/uninstall'); } catch (e) { $('#unLead').textContent = 'Could not reach your computer: ' + e.message; return; }
    $('#unPlan').textContent = d.plan || ''; $('#unPlan').hidden = !d.plan;
    if (!d.here) { $('#unLead').textContent = 'Northstar can only be removed on the computer that runs it. On that computer, open Northstar and use this button, or run this in an administrator PowerShell:'; unCommand(d.command); return; }
    if (!d.admin) { $('#unLead').textContent = 'Northstar runs without administrator rights, so it can\'t remove itself from here. Run this in an administrator PowerShell on this computer, or double-click Uninstall.cmd in the repo:'; unCommand(d.command); return; }
    $('#unLead').textContent = 'This removes Northstar from this computer: everything listed below. Your files are kept unless you turn on the switch. This page stops working once it starts.';
    $('#unDo').hidden = false; $('#unConfirm').focus();
  }
  $('#unConfirm').oninput = () => { $('#unYes').disabled = $('#unConfirm').value !== 'REMOVE'; };
  $('#unNo').onclick = () => un.close();
  $('#unCopy').onclick = () => { navigator.clipboard.writeText($('#unCmd').textContent).then(() => toast('Command copied.', 'ok', 2000), () => toast('Copy failed: select the command instead.', 'error', 4000)); };
  $('#unYes').onclick = async () => {
    $('#unYes').disabled = true;
    try {
      await post('/gw/uninstall', { confirm: $('#unConfirm').value, deleteMyFiles: $('#unDelete').checked });
      $('#unDo').hidden = true; $('#unPlan').hidden = true;
      $('#unLead').textContent = 'Northstar is being removed. In a minute this page stops answering. The log is in your Temp folder, named northstar-uninstall- and the time.';
    } catch (e) {
      $('#unLead').textContent = e.message; unCommand(e.data && e.data.command); $('#unYes').disabled = $('#unConfirm').value !== 'REMOVE';
    }
  };
  $('#mdUninstall').onclick = openUninstall;
  return { open, load };
})();
