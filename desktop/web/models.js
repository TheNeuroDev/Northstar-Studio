// Northstar page: Manage sheet (rail > Manage): where your work is stored, and your models: add (download link or
// upload), rename, delete, and pick Chat's or Code's model. Gateway: gw\models.ps1 (/gw/models*).
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
const Models = (() => {
  let data = null, poll = null, kind = 'llm';
  const sheet = $('#modelsSheet');
  const GB = b => (b / 1073741824).toFixed(b >= 10737418240 ? 0 : 1) + ' GB';
  const size = b => (b >= 1073741824 ? GB(b) : fmtBytes(b));
  // Where each place opens in the app.
  const OPEN = { studio: ['Open Archive', () => { sheet.close(); $('#railArch').click(); }],
                 chats: ['Open Chat', () => { sheet.close(); goView('chat', { user: true }); }],
                 code: ['Open Code', () => { sheet.close(); goView('code', { user: true }); }] };

  async function load() {
    try { data = await req('/gw/models'); render(); }
    catch (e) { $('#mdStorage').replaceChildren(el('div', 'ag-empty', 'Could not reach the desktop: ' + e.message)); }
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
    if (data.free != null) st.append(el('div', 'md-free', `${GB(data.free)} free on the desktop`));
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
    list($('#mdLlm'), data.llm.files, 'llm');
    list($('#mdImage'), data.image.files, 'image');
    const fs = $('#mdFolder'), cur = fs.value; fs.innerHTML = '';
    for (const f of data.image.folders || []) { const o = el('option', null, f); o.value = f; fs.append(o); }
    if (cur) fs.value = cur;
    $('#mdHfNote').hidden = !!data.hf_token;
  }
  function list(box, files, k) {
    box.innerHTML = '';
    if (!files.length) { box.append(el('div', 'ag-empty', 'None yet. Add one below.')); return; }
    for (const f of files) box.append(fileRow(f, k));
  }
  function fileRow(f, k) {
    const row = el('div', 'md-row'), t = el('div', 'md-t');
    const tags = [size(f.bytes), f.parts > 1 ? f.parts + ' parts' : '', f.vision ? 'vision projector' : '', f.complete ? '' : 'not marked complete'].filter(Boolean).join(' · ');
    t.append(el('b', null, f.path), el('small', null, tags));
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
    const ren = el('button', 'icon-btn', null); ren.type = 'button'; ren.innerHTML = IC.edit; ren.title = 'Rename'; ren.setAttribute('aria-label', 'Rename ' + f.path);
    ren.onclick = () => rename(row, t, f, k);
    const del = el('button', 'icon-btn ag-rm', null); del.type = 'button'; del.innerHTML = IC.x; del.title = 'Delete'; del.setAttribute('aria-label', 'Delete ' + f.path);
    del.onclick = () => remove(del, f, k);
    acts.append(ren, del); row.append(acts);
    return row;
  }
  function rename(row, t, f, k) {
    const leaf = f.path.split('/').pop(), inp = el('input', 'text-input md-ren'); inp.value = leaf; inp.setAttribute('aria-label', 'New name');
    t.replaceChildren(inp); inp.focus(); inp.setSelectionRange(0, leaf.lastIndexOf('.') > 0 ? leaf.lastIndexOf('.') : leaf.length);
    let done = false;
    const finish = async ok => {
      if (done) return; done = true;
      const to = inp.value.trim();
      if (!ok || !to || to === leaf) { render(); return; }
      try { await post('/gw/models/rename', { kind: k, path: f.path, to }); toast('Renamed. Settings that used it were updated.', 'ok', 2800); }
      catch (e) { toast(e.message, 'error'); }
      load();
    };
    inp.onkeydown = e => { if (e.key === 'Enter') finish(true); if (e.key === 'Escape') finish(false); };
    inp.onblur = () => finish(true);
  }
  // Delete: two taps. If a setting uses the file, the second tap says which, and a third deletes it anyway.
  async function remove(btn, f, k) {
    if (!btn.classList.contains('armed')) { btn.classList.add('armed'); btn.title = 'Tap again to delete'; setTimeout(() => { btn.classList.remove('armed'); delete btn.dataset.force; }, 4000); return; }
    try {
      const r = await post('/gw/models/delete', { kind: k, paths: [f.path], force: btn.dataset.force === '1' });
      if (r.failed && r.failed.length) toast(r.failed[0].error, 'error', 5200); else toast('Deleted ' + f.path, 'ok', 2400);
      load();
    } catch (e) {
      if (e.status === 409 && e.data && e.data.used) { btn.dataset.force = '1'; toast(`${e.data.used[0].used.join(', ')} uses this. Tap delete once more to delete it anyway.`, 'warn', 5200); return; }
      toast(e.message, 'error');
    }
  }
  // Add: a download link, or a file from this device (streamed to the desktop with progress).
  function syncAdd() {
    for (const b of $$('#mdKind button')) b.setAttribute('aria-pressed', b.dataset.kind === kind);
    $('#mdFolderRow').hidden = kind !== 'image';
    $('#mdGo').disabled = !$('#mdUrl').value.trim();
  }
  for (const b of $$('#mdKind button')) b.onclick = () => { kind = b.dataset.kind; syncAdd(); };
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
  function open() { syncAdd(); load(); sheet.showModal(); }
  sheet.addEventListener('close', () => clearTimeout(poll));
  $('#railManage').onclick = open;
  return { open, load };
})();
