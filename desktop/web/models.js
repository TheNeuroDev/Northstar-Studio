// Northstar page: Manage sheet (rail > Manage): where your work is stored, and your models: add (download link or
// upload), rename, delete, and pick Chat's or Code's model. Gateway: gw\models.ps1 (/gw/models*).
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
// One live stream for the whole page (GET /api/v1/live), however many parts of it listen. Live.on(subject, fn) calls fn with the whole
// present state of that subject whenever it changes, and answers a function that ends the listening. Two more subjects: 'here' (the
// server's sign of life, every 20 seconds) and 'up' (true or false: the stream stands). A stream that says nothing for 45 seconds is dead
// and is opened again. Nothing is open while nobody listens or the page is hidden. A server without the stream (404) is asked once each
// time that somebody starts to listen or the page is shown again.
window.Live = window.Live || (() => {
  const QUIET = 45000, fns = new Map(), last = new Map();
  let es = null, heard = new Set(), quiet = 0, later = 0, tries = 0, known = false, up = null;
  const tell = (k, v) => { last.set(k, v); for (const f of [...(fns.get(k) || [])]) try { f(v); } catch (e) { console.error(e); } };
  const stands = v => { if (up !== v) { up = v; tell('up', v); } };
  const wait = () => { clearTimeout(quiet); quiet = setTimeout(() => { stands(false); open(); }, QUIET); };
  function close() { clearTimeout(quiet); clearTimeout(later); if (es) es.close(); es = null; heard = new Set(); last.clear(); }
  function listen(k) {
    if (k === 'up') return; heard.add(k);
    es.addEventListener(k, e => { known = true; tries = 0; wait(); stands(true); let v; try { v = JSON.parse(e.data); } catch { return; } tell(k, v); });
  }
  function open() {
    close(); if (typeof EventSource !== 'function' || document.hidden || !fns.size) return;
    const mine = es = new EventSource('/api/v1/live');
    for (const k of new Set(['here', ...fns.keys()])) listen(k);
    es.onerror = () => {
      if (es !== mine) return; stands(false);
      if (es.readyState !== 2) return;   // the browser asks again by itself
      close(); if (known) later = setTimeout(open, Math.min(30000, 1000 * 2 ** tries++));
    };
    wait();
  }
  function on(k, fn) {
    if (!fns.has(k)) fns.set(k, new Set()); fns.get(k).add(fn);
    if (!es || (k !== 'up' && !heard.has(k))) open(); else if (last.has(k)) fn(last.get(k));   // a subject is told whole when a stream opens
    return () => { const s = fns.get(k); if (!s || !s.delete(fn) || s.size) return; fns.delete(k); if (!fns.size) { close(); up = null; } };
  }
  document.addEventListener('visibilitychange', () => { if (document.hidden) close(); else if (fns.size) open(); });
  addEventListener('online', () => { if (fns.size && up !== true) open(); });
  return { on };
})();
const Models = (() => {
  let data = null, poll = null, kind = 'llm', live = null, offs = [];   // live: the downloads as the stream tells them; null: it doesn't
  const opened = new Set();   // groups left open stay open when the list redraws
  const sheet = $('#modelsSheet');
  const GB = b => (b / 1073741824).toFixed(b >= 10737418240 ? 0 : 1) + ' GB';
  const size = b => (b >= 1073741824 ? GB(b) : fmtBytes(b));
  // Where each place opens in the app.
  const OPEN = { studio: ['Open Gallery', () => { sheet.close(); $('#railArch').click(); }],
                 chats: ['Open Chat', () => { sheet.close(); goView('chat', { user: true }); }],
                 code: ['Open Code', () => { sheet.close(); goView('code', { user: true }); }] };

  async function load() {
    try { data = await req('/gw/models'); render(); }
    catch (e) { $('#mdStorage').replaceChildren(el('div', 'ag-empty', 'The PC is unreachable: ' + e.message)); }
    // Only without the stream (an older server): asking again while something downloads.
    const busy = !live && data && (data.downloads || []).some(d => d.state ? Down.open(d) : d.status === 'running');
    clearTimeout(poll); if (busy && sheet.open && !document.hidden) poll = setTimeout(load, 2000);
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
    Down.draw(live || data.downloads || []);
    list($('#mdLlm'), data.llm.files, 'llm');
    list($('#mdImage'), data.image.files, 'image');
    engines(data.engines || []);
    const fs = $('#mdFolder'), cur = fs.value; fs.innerHTML = '';
    for (const f of data.image.folders || []) { const o = el('option', null, f); o.value = f; fs.append(o); }
    if (cur) fs.value = cur;
    $('#mdHfNote').hidden = !!data.hf_token;
  }
  // The downloads. Each row stays the same element while its numbers change once a second, so a button keeps the focus and its
  // "Press again to stop". Which buttons there are: the server's `can`. A download of an older server has only Cancel.
  const Down = (() => {
    const box = $('#mdDownloads'), rows = new Map(), says = el('div', 'sr-only'), note = el('small', 'md-note', 'Connection to the PC lost. Reconnecting…');
    says.setAttribute('role', 'status'); sheet.append(says);
    const OPEN = ['waiting', 'looking', 'getting', 'checking', 'finishing'], NAMES = { chat: 'Chat', code: 'Code' };
    const ACTS = { pause: ['Pause', 'Pausing…'], 'go-on': ['Resume', 'Resuming…'], stop: ['Cancel', 'Cancelling…'], clear: ['Clear', 'Clearing…'] };
    const open = d => OPEN.includes(d.state), of = d => d.bytes ? (d.have ? `${size(d.have)} of ` : '') + size(d.bytes) : d.have ? size(d.have) + ' downloaded' : '';
    const dot = (...bits) => bits.filter(Boolean).join(' · ');
    // While it arrives: how long it takes first, then how much and how fast. All measured, in the megabytes of the sizes. No speed (too early), 0
    // (nothing comes) or a size that nobody knows: it says so, no guess. How far it is, is the line that fills, so no percentage.
    const left = s => s < 60 ? '<1 min left' : s < 5400 ? `${Math.round(s / 60)} min left` : s < 86400 ? `${Math.round(s / 3600)} h left` : 'More than 1 day left';
    const soon = d => d.state !== 'getting' || d.trying ? '' : d.speed === 0 ? 'Stalled' : !d.speed ? 'Starting' : d.left != null ? left(d.left) : 'Size unknown';
    const much = d => !d.bytes ? (d.have ? size(d.have) + ' downloaded' : '') : size(d.have || 0).split(' ')[1] === size(d.bytes).split(' ')[1] ? `${size(d.have).split(' ')[0]} of ${size(d.bytes)}` : of(d);
    const facts = d => [much(d), d.speed ? size(d.speed).replace(/\.\d(?= MB)/, '') + '/s' : ''].filter(Boolean).join(', ');
    function words(d) {
      if (!d.state) return d.status === 'running' ? d.stage : d.status === 'done' ? 'Downloaded' : (d.error || d.status);
      if (d.trying && open(d)) return dot(`${d.trying.why || 'Connection lost.'} Retrying automatically.`, of(d));
      const use = (d.use || []).map(u => NAMES[u]).filter(Boolean).join(' and ');
      switch (d.state) {
        case 'waiting': return dot('Queued', of(d));
        case 'looking': return 'Checking file size and free space';
        case 'getting': return dot(soon(d), facts(d));
        case 'checking': return 'Verifying the download';
        case 'finishing': return 'Installing';
        case 'done': return use ? `Ready for ${use}` : 'Ready';
        case 'paused': return dot(d.code === 'offline' ? 'Paused by Offline first' : 'Paused', of(d));
        case 'failed': return `${d.why || d.error || 'The download failed.'}${d.have && (d.can || []).includes('go-on') ? ` Downloaded data is kept (${of(d)}).` : ''}`;
        case 'stopped': return 'Cancelled. Downloaded data was deleted.';
        default: return d.stage || d.state;
      }
    }
    function make() {
      const row = el('div', 'md-row md-dl'), t = el('div', 'md-t'), name = el('b'), line = el('small'), bar = el('div', 'md-bar'), fill = el('i'), acts = el('div', 'md-acts');
      bar.setAttribute('role', 'progressbar'); bar.append(fill); t.append(name, line, bar); row.append(t, acts);
      const r = { row, set, d: null, busy: '', armed: 0 };
      function set(d) {
        const was = r.d; r.d = d;
        if (was && was.state !== d.state) { r.busy = ''; clearTimeout(r.armed); r.armed = 0; }
        name.textContent = d.name; line.textContent = words(d); if (soon(d)) line.replaceChildren(el('span', 'md-first', soon(d)), facts(d) ? ' · ' + facts(d) : ''); row.dataset.state = d.state || d.status;
        const full = d.state === 'checking' || d.state === 'finishing', p = full ? 100 : d.state ? (d.bytes ? 100 * (d.have || 0) / d.bytes : 0) : d.progress || 2;
        bar.hidden = d.state ? !(full || d.state === 'getting' || p && ['waiting', 'paused', 'failed'].includes(d.state)) : d.status !== 'running';
        fill.style.width = Math.min(100, p).toFixed(1).replace(/\.0$/, '') + '%'; bar.setAttribute('aria-valuenow', Math.round(p)); bar.setAttribute('aria-label', d.name);
        buttons();
      }
      function buttons() {
        const d = r.d, can = d.state ? (d.can || []).filter(k => ACTS[k]) : d.status === 'running' ? ['cancel'] : [];
        for (const b of [...acts.children]) if (!can.includes(b.dataset.act)) b.remove();
        can.forEach((k, i) => {
          let b = [...acts.children].find(x => x.dataset.act === k);
          if (!b) { b = el('button', 'btn'); b.type = 'button'; b.dataset.act = k; b.onclick = () => press(k); }
          if (acts.children[i] !== b) acts.insertBefore(b, acts.children[i] || null);
          const text = k === 'cancel' ? 'Cancel' : r.busy === k ? ACTS[k][1] : k === 'stop' && r.armed ? 'Press again to cancel' : ACTS[k][0];
          if (b.textContent !== text) b.textContent = text;
          b.setAttribute('aria-disabled', !!r.busy); b.classList.toggle('armed', k === 'stop' && !!r.armed); b.setAttribute('aria-label', `${text}${k === 'cancel' ? '' : ': ' + d.name}`);
        });
        acts.hidden = !can.length;
      }
      async function press(k) {
        if (r.busy) return;
        if (k === 'cancel') { post('/gw/models/cancel', { task: r.d.id }).then(load, e => toast(e.message, 'error')); return; }
        // Stop deletes what had arrived, so it takes two presses.
        if (k === 'stop' && !r.armed) { r.armed = setTimeout(() => { r.armed = 0; buttons(); }, 4000); buttons(); says.textContent = 'Press again to cancel. Downloaded data is deleted.'; return; }
        clearTimeout(r.armed); r.armed = 0; r.busy = k; buttons();
        try { await post(`/api/v1/downloads/${encodeURIComponent(r.d.id)}/${k}`); if (!live) load(); }
        catch (e) { toast(e.message, 'error', 5200); r.busy = ''; buttons(); return; }
        setTimeout(() => { if (r.busy === k) { r.busy = ''; buttons(); } }, 5000);   // it was so already, so the stream has nothing new to say
      }
      return r;
    }
    const all = el('button', 'btn md-clear', 'Clear completed'); all.type = 'button';
    all.onclick = async () => { all.disabled = true; try { await post('/api/v1/downloads/clear'); if (!live) load(); } catch (e) { toast(e.message, 'error', 5200); } all.disabled = false; };
    let first = true;
    function draw(list) {
      const seen = new Set(), told = [], had = box.contains(document.activeElement) && document.activeElement, hadRow = had && had.closest('.md-dl');
      list.forEach((d, i) => {
        const k = String(d.id); seen.add(k);
        let r = rows.get(k); const was = r && r.d && r.d.state; if (!r) rows.set(k, r = make());
        r.set(d); if (box.children[i] !== r.row) box.insertBefore(r.row, box.children[i] || null);
        if (d.state && d.state !== was && !first && !['looking', 'finishing'].includes(d.state)) told.push(`${d.name}: ${d.state === 'getting' ? 'Downloading' : words(d)}`);
      });
      for (const [k, r] of rows) if (!seen.has(k)) { r.row.remove(); rows.delete(k); }
      if (told.length) says.textContent = told.join('. '); first = false;
      if (list.filter(d => d.state === 'done' || d.state === 'stopped').length > 1) box.append(all); else all.remove();
      if (note.isConnected) box.append(note);
      // The focus stays where it was, or goes to the button that took its place.
      if (had && document.activeElement !== had) (had.isConnected ? had : $('button', hadRow && hadRow.isConnected ? hadRow : box) || $('#mdKind button')).focus();
    }
    let gone = 0;
    // The stream broke: after three seconds one line says that the numbers stand still.
    const line = ok => { clearTimeout(gone); if (ok || !live) note.remove(); else gone = setTimeout(() => { if (live) box.append(note); }, 3000); };
    return { draw, open, line };
  })();
  // While the sheet is open: the stream instead of asking. A download that ended brings new files, so the lists are read again.
  function watch(on) {
    for (const f of offs) f(); offs = []; live = null; Down.line(true); if (!on) return;
    offs = [window.Live.on('downloads', v => {
      const now = v && Array.isArray(v.list) ? v.list : [], was = live || []; live = now; clearTimeout(poll); Down.draw(now);
      if (now.some(d => d.state === 'done' && was.some(x => x.id === d.id && x.state !== 'done'))) load();
    }), window.Live.on('up', Down.line), window.Live.on('network', network)];
  }
  document.addEventListener('visibilitychange', () => { if (!document.hidden && sheet.open && !live) load(); });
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
    if (!files.length) { box.append(el('div', 'ag-empty', 'No models installed.')); return; }
    const all = groups(files, k), used = all.filter(g => g.used.size), idle = all.filter(g => !g.used.size);
    for (const g of used) box.append(group(g, k));
    if (idle.length) {
      box.append(el('div', 'md-sub', `Unused · ${idle.length} model${idle.length === 1 ? '' : 's'} · ${size(idle.reduce((a, g) => a + g.files.reduce((b, f) => b + f.bytes, 0), 0))}`));
      for (const g of idle) box.append(group(g, k));
    }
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
        const del = el('button', 'icon-btn ag-rm', null); del.type = 'button'; del.innerHTML = IC.x; del.title = 'Delete (downloaded again on demand)'; del.setAttribute('aria-label', 'Delete ' + p.name);
        del.onclick = () => remove(del, null, null, p.name, { url: '/gw/models/engine-delete', body: { key: e.key, dir: p.dir } });
        r.append(pt, del); inner.append(r);
      }
      inner.append(el('small', 'md-note', 'These files are managed by the engine. Missing files are downloaded again at its next start.'));
      d.append(inner); box.append(d);
    }
  }
  function group(g, k) {
    const d = el('details', 'md-group'), s = el('summary'), t = el('div', 'md-t'), bytes = g.files.reduce((a, f) => a + f.bytes, 0);
    const key = k + ':' + g.name; d.dataset.name = g.name; d.open = opened.has(key);
    d.ontoggle = () => { if (d.open) opened.add(key); else opened.delete(key); };
    t.append(el('b', null, g.name), el('small', null, `${g.files.length} file${g.files.length === 1 ? '' : 's'} · ${size(bytes)}`));
    if (g.used.size) t.append(el('span', 'md-inuse', 'In use · ' + [...g.used].join(', ')));
    // A vision file only joins a model's group once Chat or Code has it attached, so this tag means "this model can see images".
    if (g.files.some(f => f.vision) && g.files.some(f => !f.vision)) t.append(el('span', 'md-vision', 'image input'));
    const del = el('button', 'icon-btn ag-rm', null); del.type = 'button'; del.innerHTML = IC.x; del.title = 'Delete all its files'; del.setAttribute('aria-label', 'Delete ' + g.name);
    del.onclick = e => { e.preventDefault(); remove(del, g.files.map(f => f.path), k, g.name); };
    s.append(t, del); d.append(s);
    const box = el('div', 'md-list'); for (const f of g.files) box.append(fileRow(f, k)); d.append(box);
    return d;
  }
  function fileRow(f, k) {
    const row = el('div', 'md-row'), t = el('div', 'md-t');
    const tags = [size(f.bytes), f.parts > 1 ? f.parts + ' parts' : '', f.vision ? 'vision projector' : '', f.complete ? '' : 'incomplete'].filter(Boolean).join(' · ');
    t.append(el('b', null, f.path.replace(/-00001-of-\d{5}(?=\.gguf$)/, '')), el('small', null, tags));   // a split model counts as one: the tags say how many parts
    if (f.runs) t.append(Suggest.label(f.runs, f.why).box);   // from the model's own file; an older server doesn't say it
    if (f.used.length) { const u = el('div', 'md-used'); for (const x of f.used) u.append(el('span', null, x)); t.append(u); }
    row.append(t);
    const acts = el('div', 'md-acts');
    if (k === 'llm' && !f.vision) for (const role of ['chat', 'code']) {
      const label = role === 'chat' ? 'Chat' : 'Code';
      if (f.used.includes(label)) continue;
      const b = el('button', 'btn', 'Use for ' + label); b.type = 'button';
      b.onclick = async () => { try { const r = await post('/gw/models/use', { role, path: f.path }); toast(`${label} model: ${r.name}. Loaded at the next start of ${label}.`, 'ok', 3600); load(); } catch (e) { toast(e.message, 'error'); } };
      acts.append(b);
    }
    if (k === 'image' && /^upscale_models\/[^/]+\.(pth|safetensors)$/i.test(f.path) && f.complete && !f.used.includes('Upscale')) {   // your own upscaler, or one picked before
      const b = el('button', 'btn', 'Use for Upscale'); b.type = 'button';
      b.onclick = async () => { try { const r = await post('/gw/models/use', { role: 'upscale', path: f.path }); toast(`Upscale now uses ${r.name}.`, 'ok', 3600); load(); } catch (e) { toast(e.message, 'error'); } };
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
  let off = false;   // Offline first: no suggestions and no links, only files. The stream says it; an older server never does.
  const network = v => { const was = off; off = !!v && v.mode === 'offline'; if (was !== off) { syncAdd(); if (fit && !off) fit.reload(); } };
  function syncAdd() {
    for (const b of $$('#mdKind button')) b.setAttribute('aria-pressed', b.dataset.kind === kind);
    $('#mdFolderRow').hidden = kind !== 'image';
    $('#mdFitBox').hidden = off || kind !== 'llm';   // llmfit rates Chat/Code (LLM) models only
    for (const id of ['#mdLinkT', '#mdLink']) $(id).hidden = off; $('#mdLinkOff').hidden = !off;
    $('#mdHfBrowse').hidden = off || kind !== 'llm';
    $('#mdGo').disabled = !$('#mdUrl').value.trim();
  }
  for (const b of $$('#mdKind button')) b.onclick = () => { kind = b.dataset.kind; syncAdd(); };
  // Suggestions run llmfit on the desktop, so only when opened (first time per page load).
  let fit = null;
  $('#mdFitBox').ontoggle = () => { if ($('#mdFitBox').open && !fit) fit = Fit.mount($('#mdFit'), { onStarted: load }); };
  $('#mdUrl').oninput = syncAdd;
  $('#mdGo').onclick = async () => {
    const b = $('#mdGo'); b.disabled = true; b.textContent = 'Starting…';
    try { await post('/gw/models/download', { kind, url: $('#mdUrl').value.trim(), folder: kind === 'image' ? $('#mdFolder').value : '' }); $('#mdUrl').value = ''; toast('Download started. Progress is shown above.', 'ok', 3200); load(); }
    catch (e) { toast(e.message, 'error', 5200); }
    b.textContent = 'Download'; syncAdd();
  };
  $('#mdUpload').onclick = () => $('#mdFile').click();
  // What a file is, from its first part, before all of it is sent (engine-room\src\models\what.rs). null: an older server, which can't tell.
  async function look(f) {
    for (let n = 1 << 20, i = 0; i < 4; i++) {
      const r = await fetch('/gw/models/look?' + new URLSearchParams({ name: f.name, size: f.size }), { method: 'POST', body: f.slice(0, n) });
      if (!r.ok) return null;
      const d = await r.json(); if (!d.more) return d;
      n = d.more;
    }
    return null;
  }
  $('#mdFile').onchange = async () => {
    const f = $('#mdFile').files[0]; $('#mdFile').value = ''; if (!f) return;
    let d = null; try { d = await look(f); } catch { }
    if (d && !d.ok && !d.ask) { toast(d.error, 'error', 9000); return; }
    // It goes where it belongs. Only when nobody can tell what it is, the choices above count.
    const q = new URLSearchParams(d && d.ok ? { name: f.name, kind: d.kind, folder: d.folder } : { kind, name: f.name, folder: kind === 'image' ? $('#mdFolder').value : '' });
    const x = new XMLHttpRequest(), bar = $('#mdUpBar'), info = $('#mdUpInfo');
    $('#mdUpRow').hidden = false; info.textContent = `Uploading ${f.name}…`; bar.style.width = '1%';
    x.upload.onprogress = e => { if (e.lengthComputable) { bar.style.width = (100 * e.loaded / e.total).toFixed(1) + '%'; info.textContent = `Uploading ${f.name}: ${size(e.loaded)} of ${size(e.total)}`; } };
    x.onloadend = () => {
      $('#mdUpRow').hidden = true; let d = {}; try { d = JSON.parse(x.responseText); } catch { }
      if (x.status === 200) toast(d.name ? `${f.name} added. It is ${d.name}.` : `${f.name} added.`, 'ok', 4200); else toast(d.error || 'The upload failed.', 'error', 5200);
      load();
    };
    $('#mdUpCancel').onclick = () => x.abort();
    x.open('POST', '/gw/models/upload?' + q); x.send(f);
  };
  // open({ add: 'llm' }) (setup's More ways to add a model): Add a model for that kind, its suggestions open, scrolled to.
  function open(opts = {}) {
    if (opts.add) kind = opts.add;
    syncAdd(); const loaded = load(); Setup.icons($('#mdIcons')); sheet.showModal(); watch(true);
    if (!opts.add) return;
    const f = $('#mdFitBox'), to = () => { if (sheet.open) $('#modelsSheet .md-add').scrollIntoView({ block: 'start' }); };
    if (kind === 'llm' && !f.open) f.open = true;
    to(); Promise.resolve(loaded).finally(to);   // again once the lists above it are filled in, which moves it down
  }
  sheet.addEventListener('close', () => { clearTimeout(poll); watch(false); });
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
    $('#unNew').hidden = true; $('#unConfirm').value = ''; $('#unYes').disabled = true;
    un.showModal();
    let d;
    try { d = await req('/gw/uninstall'); } catch (e) { $('#unLead').textContent = 'The PC is unreachable: ' + e.message; return; }
    if (d.moved) { $('#unLead').textContent = 'Uninstalling is in the new Settings, under About Northstar.'; $('#unNew').hidden = false; return; }
    $('#unPlan').textContent = d.plan || ''; $('#unPlan').hidden = !d.plan;
    if (!d.here) { $('#unLead').textContent = 'Northstar can only be removed on the computer that runs it. On that computer, open Northstar and use this button, or run this in an administrator PowerShell:'; unCommand(d.command); return; }
    if (!d.admin) { $('#unLead').textContent = 'Northstar runs without administrator rights, so it can\'t remove itself from here. Run this in an administrator PowerShell on this computer, or double-click Uninstall.cmd in the repo:'; unCommand(d.command); return; }
    $('#unLead').textContent = 'This removes Northstar from this computer: everything listed below. Your files are kept. This page stops responding once it starts. Uninstall.cmd can also delete your files.';
    $('#unDo').hidden = false; $('#unConfirm').focus();
  }
  $('#unConfirm').oninput = () => { $('#unYes').disabled = $('#unConfirm').value !== 'REMOVE'; };
  // The new Settings is on and this device still shows today's page: over to it.
  $('#unOpen').onclick = async () => { const w = window.top; $('#unOpen').disabled = true; try { await post('/api/v1/frame', { use: 'new' }); w.history.replaceState(null, '', '/#settings'); w.location.reload(); } catch (e) { $('#unOpen').disabled = false; toast(e.message, 'error', 4000); } };
  $('#unNo').onclick = () => un.close();
  $('#unCopy').onclick = () => { navigator.clipboard.writeText($('#unCmd').textContent).then(() => toast('Command copied.', 'ok', 2000), () => toast('Copy failed: select the command instead.', 'error', 4000)); };
  $('#unYes').onclick = async () => {
    $('#unYes').disabled = true;
    try {
      await post('/gw/uninstall', { confirm: $('#unConfirm').value });
      $('#unDo').hidden = true; $('#unPlan').hidden = true;
      $('#unLead').textContent = 'Northstar is being removed. In a minute this page stops answering. The log is in your Temp folder, named northstar-uninstall- and the time.';
    } catch (e) {
      $('#unLead').textContent = e.message; unCommand(e.data && e.data.command); $('#unYes').disabled = $('#unConfirm').value !== 'REMOVE';
    }
  };
  $('#mdUninstall').onclick = openUninstall;
  return { open, load };
})();
