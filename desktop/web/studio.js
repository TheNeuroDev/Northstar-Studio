// Northstar page: Studio: composer, edit/animate sources, voices + add-voice sheet, Run, Clip upload, background jobs.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
/* ---------------- composer ---------------- */
const T = { image: $('#imgPrompt'), edit: $('#editPrompt'), video: $('#vidPrompt'), voice: $('#voiceText'), music: $('#musicPrompt'), clip: $('#clipUrl'), cad: $('#cadPrompt') };
const TKEY = { image: 'prompt', edit: 'prompt', video: 'prompt', voice: 'text', music: 'prompt', clip: 'prompt', cad: 'prompt' };
const COUNT = { image: '#imgCount', edit: '#editCount', video: '#vidCount', voice: '#voiceCount', music: '#musicCount', clip: '#clipUrlState', cad: '#cadCount' };

function segButtons(container, items, get, set) {
  const box = $(container); box.innerHTML = '';
  for (const [key, label] of items) {
    const b = el('button', null, label); b.type = 'button'; b.dataset.key = key;
    b.onclick = () => { set(key); save(); syncComposer(); };
    box.append(b);
  }
  box._sync = () => { for (const b of box.children) b.setAttribute('aria-pressed', b.dataset.key === String(get())); };
}
function buildSeed(mode) {
  const box = $(`.seed[data-seed="${mode}"]`), c = cfg[mode];
  box.innerHTML = `<input inputmode="numeric" placeholder="Random" aria-label="Seed (leave empty for random)">
    <button type="button" class="dice" title="New random seed" aria-label="Roll a random seed">${IC.dice}</button>
    <button type="button" class="lock" aria-pressed="false" title="Lock the seed (otherwise every run gets a new one)" aria-label="Lock seed"></button>`;
  const inp = box.querySelector('input'), lock = box.querySelector('.lock');
  inp.value = c.seed || '';
  inp.addEventListener('input', () => { inp.value = inp.value.replace(/\D/g, '').slice(0, 10); c.seed = inp.value; c.seedLock = !!c.seed; save(); box._sync(); });
  box.querySelector('.dice').onclick = () => { c.seed = String(randSeed()); c.seedLock = true; inp.value = c.seed; save(); box._sync(); };
  lock.onclick = () => { c.seedLock = !c.seedLock; if (c.seedLock && !c.seed) c.seed = String(randSeed()); if (!c.seedLock) c.seed = ''; inp.value = c.seed; save(); box._sync(); };
  box._sync = () => { lock.setAttribute('aria-pressed', c.seedLock); lock.innerHTML = c.seedLock ? IC.lockShut : IC.lockOpen; inp.value = c.seed || ''; };
  box._sync();
}
const seedFor = mode => (cfg[mode].seedLock && cfg[mode].seed ? +cfg[mode].seed : randSeed());

function buildComposer() {
  // mode tabs
  const tabs = $('#modes');
  for (const m of MODES) {
    const b = el('button'); b.type = 'button'; b.setAttribute('role', 'tab'); b.dataset.mode = m.key;
    b.innerHTML = m.icon + `<span>${m.label}</span>`;
    b.onclick = () => setMode(m.key, true);
    tabs.append(b);
  }
  // text areas
  for (const [mode, ta] of Object.entries(T)) {
    ta.value = cfg[mode][TKEY[mode]] || '';
    ta.addEventListener('input', () => { cfg[mode][TKEY[mode]] = ta.value; save(); autosize(ta); countFor(mode); if (mode === 'voice' || mode === 'cad') syncGo(); });
    ta.addEventListener('keydown', e => { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); go(); } });
  }
  const lyr = $('#musicLyrics');
  lyr.value = cfg.music.lyrics || '';
  lyr.addEventListener('input', () => { cfg.music.lyrics = lyr.value; save(); autosize(lyr); });
  lyr.addEventListener('keydown', e => { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); go(); } });
  for (const b of $$('[data-surprise]')) b.onclick = () => surprise(b.dataset.surprise);
  for (const b of $$('[data-clear]')) b.onclick = () => { const ta = $('#' + b.dataset.clear); ta.value = ''; ta.dispatchEvent(new Event('input')); ta.focus(); };

  // image
  segButtons('#imgModel', IMG_MODELS, () => cfg.image.model, k => { cfg.image.model = k; });
  const ratios = $('#ratios');
  for (const [key, a, b] of RATIOS) {
    const btn = el('button', 'ratio'); btn.type = 'button'; btn.dataset.key = key;
    const g = el('span', 'glyph'); const s = 22 / Math.max(a, b); g.style.width = (a * s) + 'px'; g.style.height = (b * s) + 'px';
    btn.append(g, el('span', null, key)); btn.setAttribute('aria-label', 'Aspect ratio ' + key);
    btn.onclick = () => { cfg.image.ratio = key; save(); syncComposer(); };
    ratios.append(btn);
  }
  segButtons('#sizes', SIZES, () => cfg.image.size, k => { cfg.image.size = k; });
  segButtons('#formats', FORMATS, () => cfg.image.format, k => { cfg.image.format = k; });
  $('#countDown').onclick = () => { cfg.image.count = Math.max(1, cfg.image.count - 1); save(); syncComposer(); };
  $('#countUp').onclick = () => { cfg.image.count = Math.min(4, cfg.image.count + 1); save(); syncComposer(); };
  $('#imgSteps').addEventListener('input', e => { cfg.image.steps[cfg.image.model] = +e.target.value; save(); syncComposer(); });

  // edit
  segButtons('#editSizes', EDIT_SIZES, () => cfg.edit.size, k => { cfg.edit.size = k; });
  $('#editSteps').value = cfg.edit.steps;
  $('#editSteps').addEventListener('input', e => { cfg.edit.steps = +e.target.value; save(); syncComposer(); });

  // video
  segButtons('#vidShapes', VID_SHAPES, () => cfg.video.shape, k => { cfg.video.shape = k; });
  cfg.video.res = vidRes(cfg.video.res);
  segButtons('#vidRes', VID_RES, () => cfg.video.res, k => { cfg.video.res = k; });
  segButtons('#vidLengths', VID_LEN, () => cfg.video.len, k => { cfg.video.len = k; });
  $('#vidSteps').value = cfg.video.steps;
  $('#vidSteps').addEventListener('input', e => { cfg.video.steps = +e.target.value; save(); syncComposer(); });

  // voice
  const tags = $('#voiceTags');
  for (const t of VOICE_TAGS) { const b = el('button', null, t); b.type = 'button'; b.title = 'Insert ' + t; b.onclick = () => insertAtCursor(T.voice, t + ' '); tags.append(b); }
  $('#voiceTemp').value = cfg.voice.temp;
  $('#voiceTemp').addEventListener('input', e => { cfg.voice.temp = +e.target.value; save(); syncComposer(); });

  // music
  $('#musicInstr').checked = !!cfg.music.instrumental;
  $('#musicAuto').checked = !!cfg.music.auto;
  $('#musicInstr').onchange = e => { cfg.music.instrumental = e.target.checked; save(); syncComposer(); };
  $('#musicAuto').onchange = e => { cfg.music.auto = e.target.checked; save(); syncComposer(); };
  $('#musicDur').value = cfg.music.duration;
  $('#musicDur').addEventListener('input', e => { cfg.music.duration = +e.target.value; save(); syncComposer(); });

  // clip
  segButtons('#clipSources', CLIP_SOURCES, () => cfg.clip.source, k => { cfg.clip.source = k; });
  $('#clipFileInput').onchange = e => { const f = e.target.files && e.target.files[0]; e.target.value = ''; if (f) clipUpload(f); };
  renderClipFile();
  segButtons('#clipCounts', CLIP_COUNTS, () => cfg.clip.count, k => { cfg.clip.count = +k; });
$('#clipLen').value = Math.max(0, CLIP_LENS.indexOf(cfg.clip.len || 0));
$('#clipLen').addEventListener('input', e => { cfg.clip.len = CLIP_LENS[+e.target.value] || 0; save(); syncComposer(); });
  segButtons('#clipRatios', CLIP_RATIOS, () => cfg.clip.ratio, k => { cfg.clip.ratio = k; });
  segButtons('#clipStyles', CLIP_STYLES, () => cfg.clip.style, k => { cfg.clip.style = k; });
  cadBuild();
  T.clip.addEventListener('input', () => { if (/\n/.test(T.clip.value)) { T.clip.value = T.clip.value.replace(/\s+/g, ''); cfg.clip.prompt = T.clip.value; save(); } syncGo(); });
  T.clip.addEventListener('keydown', e => { if (e.key === 'Enter' && !e.ctrlKey && !e.metaKey) { e.preventDefault(); go(); } });   // Ctrl+Enter: the shared handler
  $('#clipPaste').onclick = async () => {
    try { const v = (await navigator.clipboard.readText()).trim(); if (!v) return; T.clip.value = v; T.clip.dispatchEvent(new Event('input')); }
    catch { T.clip.focus(); toast('Long-press the box and choose Paste.', 'info', 2600); }
  };

  for (const m of ['image', 'edit', 'video', 'music']) buildSeed(m);
  buildSource('edit'); buildSource('video');
  // A video model that takes only a prompt has no image to start from; one that always starts from an image needs one.
  const vsf = $('.src[data-src="video"]').closest('.field');
  vsf.hidden = VID.inputs === 'text'; vsf.querySelector('.label > :last-child').textContent = VID.inputs === 'image' ? 'needed' : 'optional';
  renderVoices();
  $('#goBtn').onclick = () => go();
  for (const ta of [...Object.values(T), lyr]) autosize(ta);
  for (const m of Object.keys(T)) countFor(m);
  setMode(cfg.mode, false);
}
function countFor(mode) {
  if (mode === 'clip') { const v = T.clip.value.trim(); $('#clipUrlState').textContent = !v ? '' : clipUrlKind(v); $('#clipUrlState').classList.toggle('bad', !!v && !clipUrlOk(v)); return; }
  const n = T[mode].value.length; $(COUNT[mode]).textContent = mode === 'voice' ? `${n} / 6000` : n; }
function autosize(ta) { const min = ta.classList.contains('line') ? 50 : ta.classList.contains('short') ? 92 : ta.classList.contains('mono') ? 140 : 120; ta.style.height = 'auto'; ta.style.height = Math.min(360, Math.max(min, ta.scrollHeight)) + 'px'; }
function insertAtCursor(ta, text) {
  const s = ta.selectionStart ?? ta.value.length, e = ta.selectionEnd ?? s;
  const before = ta.value.slice(0, s), pad = before && !/\s$/.test(before) ? ' ' : '';
  ta.value = before + pad + text + ta.value.slice(e);
  const pos = s + pad.length + text.length; ta.focus(); ta.setSelectionRange(pos, pos);
  ta.dispatchEvent(new Event('input'));
}
function surprise(mode) {
  const pool = IDEAS[mode], ta = T[mode]; let p;
  do { p = pool[Math.floor(Math.random() * pool.length)]; } while (p === ta.value && pool.length > 1);
  ta.value = p; ta.dispatchEvent(new Event('input'));
}

// The pill over Studio's welcome line: which model this tab runs on, and whether it is loaded now (the last status
// check). syncGo calls it, so it changes with every check, tab and pick. Clip and 3D Models run on the Chat model, or a
// mesh model that is loaded only while it makes something; a missing name never shows as "undefined".
function heroEyebrow() {
  const mode = cfg.mode, n = needFor(mode), st = S.st, mesh = mode === 'cad' && cfg.cad.kind === 'mesh', mm = mesh && cadMeshPick();
  const name = (mesh ? mm && mm.name : n.profile ? PROFILE_LABEL[n.profile] : n.engine === 'llm' ? chatModelName() : audioName(n.engine)) || 'Your model';
  const none = st && ModelStates.missing(mode, st.installed || {});
  let t;
  if (none) t = none.title;
  else if (!st || !S.reachable || (mesh && !mm)) t = name + ' · on your computer';
  else if (mesh ? !mm.ready : !installed(mode)) t = name + " · isn't on your computer yet";
  else if (mesh ? cadTask() : isLoaded(n)) t = name + ' · running on your computer';
  else if (!mesh && isLoading(n)) t = name + ' · loading';
  else t = `${name} · not loaded, starts when you press ${mode === 'cad' && !mesh && cadFrom() ? 'Change 3D model' : MODES.find(m => m.key === mode).go}`;
  const e = $('#heroEyebrow'); if (e.textContent !== t) e.textContent = t;
}
function setMode(mode, user) {
  cfg.mode = mode; save();
  for (const b of $('#modes').children) b.setAttribute('aria-selected', b.dataset.mode === mode);
  for (const p of $$('.panel')) p.classList.toggle('on', p.dataset.panel === mode);
  const [h, t] = HERO[mode];
  $('#heroTitle').innerHTML = h; $('#heroText').textContent = t;
  buildIdeas();
  if (mode === 'voice' && !S.voicesLoaded && S.st && S.st.engine === 'voice' && S.st.ready) loadVoices();
  syncComposer();
  for (const ta of Object.values(T)) autosize(ta);
  if (user && matchMedia(PHONE).matches) {
    const c = $('.composer'); if (c.getBoundingClientRect().top > innerHeight * .9) c.scrollIntoView({ behavior: 'smooth', block: 'start' });
  }
}

function syncComposer() {
  // image
  const model = cfg.image.model, [lo, hi, , hint] = stepRange(model);
  const steps = Math.min(hi, Math.max(lo, cfg.image.steps[model] || stepRange(model)[2]));
  cfg.image.steps[model] = steps;
  const st = $('#imgSteps'); st.min = lo; st.max = hi; st.value = steps; st.style.setProperty('--p', (hi > lo ? (steps - lo) / (hi - lo) * 100 : 100) + '%');
  st.closest('.field').hidden = hi === lo;   // 2.1 Turbo: the sigma schedule fixes the step count
  $('#imgStepsOut').textContent = steps; $('#imgStepsHint').textContent = hint;
  $('#imgModelNote').textContent = (IMG_MODELS.find(m => m[0] === model) || [])[2] || '';
  for (const b of $('#ratios').children) b.setAttribute('aria-pressed', b.dataset.key === cfg.image.ratio);
  const { w, h } = dims();
  $('#dimsLabel').textContent = `${w} × ${h}`; $('#mpLabel').textContent = (w * h / 1e6).toFixed(1) + ' MP';
  $('#countOut').textContent = cfg.image.count;
  $('#countDown').disabled = cfg.image.count <= 1; $('#countUp').disabled = cfg.image.count >= 4;
  // edit
  const ed = editDims(); $('#editDims').textContent = ed ? `${ed.w} × ${ed.h}` : '—';
  { const [lo, hi, , hint] = stepRange(EDIT_PROFILE), es = $('#editSteps');
    es.min = lo; es.max = hi; es.value = cfg.edit.steps; es.style.setProperty('--p', (hi > lo ? (cfg.edit.steps - lo) / (hi - lo) * 100 : 100) + '%');
    es.closest('details').hidden = hi === lo;   // a fixed-schedule edit model (Lightning) has nothing to tune
    $('#editStepsOut').textContent = cfg.edit.steps; if (hint) $('#editStepsHint').textContent = hint; }
  // video
  const vd = vidDims(); $('#vidDims').textContent = `${vd.w} × ${vd.h} · ${vidFrames()} frames`;
  const vs = $('#vidSteps'); $('#vidStepsOut').textContent = cfg.video.steps; vs.style.setProperty('--p', ((cfg.video.steps - 8) / 32 * 100) + '%');
  // voice
  $('#voiceTempOut').textContent = (+cfg.voice.temp).toFixed(2).replace(/0$/, '');
  $('#voiceTemp').style.setProperty('--p', ((cfg.voice.temp - 0.4) / 0.8 * 100) + '%');
  // music
  const instr = cfg.music.instrumental;
  $('#autoLyricsRow').style.display = instr ? 'none' : '';
  $('#lyricsField').style.display = instr || cfg.music.auto ? 'none' : '';
  $('#musicDurOut').textContent = fmtDur(cfg.music.duration);
  $('#musicDur').style.setProperty('--p', ((cfg.music.duration - 10) / 230 * 100) + '%');
  // clip
  const fromFile = cfg.clip.source === 'file';
  $('#clipFileField').hidden = !fromFile; $('#clipLinkField').hidden = fromFile;
  $('#clipSourceNote').textContent = CLIP_SOURCE_NOTE[cfg.clip.source] || '';
  $('#clipRatioNote').textContent = CLIP_RATIO_NOTE[cfg.clip.ratio] || '';
  { const t = cfg.clip.len || 0, r = clipLenRange(t), i = Math.max(0, CLIP_LENS.indexOf(t));
    $('#clipLenOut').textContent = t ? `about ${t < 60 ? t + ' s' : fmtDur(t)}` : 'Auto';
    $('#clipLenHint').textContent = r ? `Clips run ${r[0]}–${r[1]} seconds and end on a full sentence.` : 'Auto: 20–75 seconds, whatever fits each moment.';
    $('#clipLen').style.setProperty('--p', (i / (CLIP_LENS.length - 1) * 100) + '%'); }
  $('#clipStyleNote').textContent = CLIP_STYLE_NOTE[cfg.clip.style] || '';
  cadSync();
  for (const box of $$('.seg, .seed')) if (box._sync) box._sync();
  // notes
  const i = (S.st && S.st.installed) || {};
  setNote('#editNote', i.edit === false ? 'The editing model is still downloading on your computer.' : '');
  setNote('#clipNote', i.clip === false ? 'The clip engine is not installed on your computer yet (run tools\\setup-clip.ps1 in the Northstar folder).' : '');
  setNote('#vidNote', i.video === false ? 'The video model is still downloading on your computer. It will appear here when it finishes.' : '');
  syncGo();
}
function setNote(sel, msg) { const n = $(sel); n.hidden = !msg; n.innerHTML = msg ? IC.info + '<span>' + esc(msg) + '</span>' : ''; }

function syncGo() {
  if (typeof ModelStates !== 'undefined') ModelStates.sync();   // the Add a model card, one model's name or a switch
  const mode = cfg.mode, m = MODES.find(x => x.key === mode), need = needFor(mode);
  const go = $('#goBtn');
  let label = m.go, sub = '', disabled = false;
  if (mode === 'image' && cfg.image.count > 1) label = `Generate ${cfg.image.count}`;
  if (!S.reachable) { label = 'Computer unreachable'; disabled = true; }
  else if (!installed(mode)) { const dl = S.st && S.st.downloads; label = dl ? 'Model still downloading' : 'No model yet'; sub = dl ? '' : 'add one in Manage'; disabled = true; }
  else if (mode === 'edit' && !S.src.edit) { label = 'Choose an image to edit'; disabled = true; }
  else if (mode === 'video' && VID.inputs === 'image' && !S.src.video) { label = 'Choose an image to start from'; disabled = true; }
  else if (mode === 'clip' && clipTask()) { label = 'Clipping…'; disabled = true; }
  else if (mode === 'clip' && cfg.clip.source === 'file' && !S.clipUp) { label = 'Choose a video'; disabled = true; }
  else if (mode === 'clip' && cfg.clip.source === 'file' && S.clipUp.status === 'uploading') { label = `Uploading… ${clipUpPct()}%`; disabled = true; }
  else if (mode === 'clip' && cfg.clip.source === 'file' && S.clipUp.status !== 'ready') { label = 'Choose the video again'; disabled = true; }
  else if (mode === 'clip' && cfg.clip.source !== 'file' && !clipUrlOk(T.clip.value.trim())) { label = 'Paste a video link'; disabled = true; }
  else if (mode === 'cad' && cadGoLabel()) [label, sub, disabled] = cadGoLabel();   // a running job, or Change / Rebuild an earlier model (Rebuild needs no AI)
  else if (S.pending && sameNeed(S.pending.need, need)) { label = 'Loading model…'; disabled = true; }
  else if (isReady(need) || (lineOn() && IN_LINE.includes(mode))) {
    if (lineOn() ? S.jobs.size + S.tasks.size : need.engine === 'image' && S.jobs.size) label = 'Add to queue';
    sub = fmtEst(estimate(mode));
  } else sub = '+ load model';
  go.disabled = disabled; $('#goWhy').hidden = !sub.startsWith('≈');
  $('#goLabel').textContent = label; $('#goSub').textContent = sub;
  heroEyebrow();
}

/* ---------------- sources (edit / animate) ---------------- */
function buildSource(which) {
  const box = $(`.src[data-src="${which}"]`);
  box.addEventListener('dragover', e => { e.preventDefault(); box.classList.add('drag'); });
  box.addEventListener('dragleave', () => box.classList.remove('drag'));
  box.addEventListener('drop', e => { e.preventDefault(); box.classList.remove('drag'); const f = e.dataTransfer.files && e.dataTransfer.files[0]; if (f && f.type.startsWith('image/')) setSourceFile(which, f); });
  renderSource(which);
}
function renderSource(which) {
  const box = $(`.src[data-src="${which}"]`), s = S.src[which];
  box.classList.toggle('has', !!s); box.innerHTML = '';
  const th = el('div', 'src-thumb');
  if (s) { const im = el('img'); im.src = s.thumb || s.url; im.alt = ''; th.append(im); } else th.innerHTML = IC.image;
  const body = el('div', 'src-body');
  const need = which === 'edit' || (which === 'video' && VID.inputs === 'image');
  body.append(el('div', 'src-title', s ? (s.title || 'Image') : need ? 'No image chosen' : 'None, start from text'),
              el('div', 'src-sub', s ? `${s.w} × ${s.h}` : which === 'edit' ? 'Pick one from your gallery or upload' : which === 'cad' ? 'Make the 3D model from one of your images' : need ? 'This video model starts from one of your images' : 'Optional: animate one of your images'));
  const btns = el('div', 'src-btns');
  const mk = (html, fn, title) => { const b = el('button', 'tool'); b.type = 'button'; b.innerHTML = html; if (title) b.title = title; b.onclick = fn; btns.append(b); };
  mk(IC.archive + 'Gallery', () => openPicker(which), 'Choose from your gallery');
  mk(IC.upload + 'Upload', () => { S.pickFor = which; $('#imgFile').value = ''; $('#imgFile').click(); }, 'Upload an image');
  if (S.shown && kindOf(S.shown) === 'image' && (!s || s.item !== S.shown)) mk(IC.current + 'Current', () => setSourceItem(which, S.shown), 'Use the image on the canvas');
  if (s) mk(IC.x + 'Remove', () => { setSource(which, null); }, 'Remove');
  body.append(btns);
  box.append(th, body);
}
function setSource(which, src) {
  const old = S.src[which]; if (old && old.objectUrl) URL.revokeObjectURL(old.objectUrl);
  S.src[which] = src;
  cfg[which].srcId = src && src.item ? src.item.id : null; save();
  if (which === 'video' && src) {   // pick the closest shape to the image
    const ar = src.w / src.h; cfg.video.shape = ar > 1.25 ? '16:9' : ar < 0.8 ? '9:16' : '1:1'; save();
  }
  renderSource(which); syncComposer();
}
function setSourceItem(which, it) {
  if (!it) return;
  setSource(which, { item: it, url: fileUrl(it.file), thumb: fileUrl(it.thumb || it.file), w: it.width, h: it.height, title: it.prompt || 'Image' });
}
function setSourceFile(which, file) {
  const url = URL.createObjectURL(file), im = new Image();
  im.onload = () => setSource(which, { item: null, url, objectUrl: url, w: im.naturalWidth, h: im.naturalHeight, title: file.name || 'Uploaded image' });
  im.onerror = () => { URL.revokeObjectURL(url); toast("That file isn't an image this browser can read.", 'error'); };
  im.src = url;
}
$('#imgFile').addEventListener('change', e => { const f = e.target.files && e.target.files[0]; if (f && S.pickFor) setSourceFile(S.pickFor, f); });
function restoreSources() {
  for (const which of ['edit', 'video', 'cad']) {
    if (S.src[which] || !cfg[which].srcId) continue;
    const it = S.gallery.find(g => g.id === cfg[which].srcId);
    if (it) setSourceItem(which, it);
  }
}
// Draw a source into a w×h canvas (cover crop) and return a JPEG data URL.
function sourceDataUrl(src, w, h) {
  return new Promise((res, rej) => {
    const im = new Image();
    im.onload = () => {
      const c = document.createElement('canvas'); c.width = w; c.height = h;
      const g = c.getContext('2d'); g.imageSmoothingQuality = 'high';
      const s = Math.max(w / im.naturalWidth, h / im.naturalHeight);
      const dw = im.naturalWidth * s, dh = im.naturalHeight * s;
      g.drawImage(im, (w - dw) / 2, (h - dh) / 2, dw, dh);
      res(c.toDataURL('image/jpeg', 0.95));
    };
    im.onerror = () => rej(new Error('Could not read the source image.'));
    im.src = src.url;
  });
}
function openPicker(which) {
  S.pickFor = which;
  const grid = $('#pickGrid'); grid.innerHTML = '';
  const imgs = S.gallery.filter(g => kindOf(g) === 'image').slice(0, 300);
  if (!imgs.length) grid.append(el('div', 'pick-empty', 'No images yet. Make one first, or upload a file.'));
  for (const it of imgs) {
    const b = el('button'); b.type = 'button'; b.title = it.prompt || '';
    const im = el('img'); im.loading = 'lazy'; im.src = fileUrl(it.thumb || it.file); im.alt = it.prompt || '';
    b.append(im); b.onclick = () => { setSourceItem(which, it); $('#picker').close(); };
    grid.append(b);
  }
  $('#picker').showModal();
}
for (const d of $$('dialog.sheet')) {
  d.addEventListener('click', e => { if (e.target === d || e.target.closest('[data-close]')) d.close(); });
}

/* ---------------- voices ---------------- */
async function loadVoices() {
  try { const d = await api.voices(); S.voices = (d.voices || []).map(v => v.name); S.voicesLoaded = true; store.set('voices', S.voices);
    if (d.ref && d.ref.max) { store.set('voiceRef', d.ref); if ($('#voiceSheet').open) showVoiceRef(); } }
  catch {}
  if (cfg.voice.voice && !S.voices.includes(cfg.voice.voice) && S.voicesLoaded) { cfg.voice.voice = ''; save(); }
  renderVoices();
}
let armedVoice = null, armTimerV;
function renderVoices() {
  const box = $('#voices'); box.innerHTML = '';
  const chip = (name, label) => {
    const b = el('button', 'vchip'); b.type = 'button'; b.setAttribute('aria-pressed', cfg.voice.voice === name);
    b.append(el('span', null, label));
    if (name) {
      const x = el('span', 'x'); x.innerHTML = armedVoice === name ? IC.trash : IC.x; x.title = armedVoice === name ? 'Tap again to delete' : 'Delete voice'; x.setAttribute('role', 'button');
      x.onclick = e => { e.stopPropagation(); deleteVoice(name); };
      b.append(x);
    }
    b.onclick = () => { cfg.voice.voice = name; save(); renderVoices(); };
    box.append(b);
  };
  chip('', 'Default');
  for (const v of S.voices) chip(v, v);
  const add = el('button', 'vchip add'); add.type = 'button'; add.innerHTML = IC.plus + '<span>Add voice</span>'; add.onclick = openVoiceSheet; box.append(add);
  $('#voiceNote').textContent = cfg.voice.voice ? 'cloned' : 'built-in';
}
function deleteVoice(name) {
  if (armedVoice !== name) { armedVoice = name; clearTimeout(armTimerV); armTimerV = setTimeout(() => { armedVoice = null; renderVoices(); }, 3500); renderVoices(); toast(`Tap the bin again to delete “${name}”.`, 'info', 2400); return; }
  armedVoice = null;
  ensure({ engine: 'voice', profile: null }, 'the voice engine', async () => {
    try { await api.delVoice(name); if (cfg.voice.voice === name) { cfg.voice.voice = ''; save(); } toast(`Deleted “${name}”.`, 'info', 2000); }
    catch (e) { toast('Delete failed: ' + e.message, 'error'); }
    loadVoices();
  });
}

/* ----- add-voice sheet: record or upload, convert to WAV in the browser ----- */
const VS = { blob: null, rec: null, stream: null, t0: 0, timer: null, url: null };
/* Read-aloud passages for a voice sample. Each takes about 15 s at a normal pace and covers most English
   consonants and vowels, a question and an exclamation (pitch), and words that show an accent: aunt/laughed
   (bath vowel), Mary/ferry (merger), car/harbor/north (r after a vowel), caught/coffee (cot-caught), water/buttered
   (t sound), about/house (ou vowel), orange, route, usual/measure (zh). The user can edit, replace or hide it. */
const VOICE_SCRIPTS = [
  ['Accent check', 'Can you guess where I\u2019m from? My aunt Mary parked the car by the harbor and caught the early ferry. She brought a jug of water, buttered toast and her usual coffee. Is this the right route? Yes, thanks! Just keep going north and follow the noisy birds.'],
  ['A short story', 'Wait, did you hear that? Something tapped on the window last night. I grabbed a flashlight, my heart pounding, and tiptoed down the stairs. It was only the neighbor\u2019s orange cat, purring loudly and wanting dinner. Honestly, I laughed so hard I nearly woke the whole house.'],
  ['Calm and clear', 'Good morning. Today will be cool and cloudy, about sixty degrees, with light rain after four. Measure twice, cut once, and remember why you began. The quick brown fox jumps over the lazy dog. Thank you, and have a pleasant evening.']
];
function showVoiceScript() {
  const v = cfg.voice, n = VOICE_SCRIPTS.length, i = ((+v.scriptIdx || 0) % n + n) % n;
  $('#vScriptOn').checked = v.scriptOn !== false;
  $('#vScriptBox').hidden = v.scriptOn === false;
  $('#vScript').value = v.scriptText || VOICE_SCRIPTS[i][1];
  $('#vScriptName').textContent = v.scriptText ? 'Your text' : `${VOICE_SCRIPTS[i][0]} \u00b7 ${i + 1} of ${n}`;
  $('#vScriptReset').hidden = !v.scriptText;
  fitVoiceScript();
}
function fitVoiceScript() {   // grow to the whole passage so nothing scrolls inside the box while reading
  const t = $('#vScript'); t.style.height = 'auto'; t.style.height = (t.scrollHeight + 2) + 'px';
}
$('#vScriptOn').addEventListener('change', e => { cfg.voice.scriptOn = e.target.checked; save(); showVoiceScript(); });
$('#vScript').addEventListener('input', e => {
  const t = e.target.value, i = (+cfg.voice.scriptIdx || 0) % VOICE_SCRIPTS.length;
  cfg.voice.scriptText = t.trim() && t !== VOICE_SCRIPTS[i][1] ? t : ''; save();
  $('#vScriptName').textContent = cfg.voice.scriptText ? 'Your text' : `${VOICE_SCRIPTS[i][0]} \u00b7 ${i + 1} of ${VOICE_SCRIPTS.length}`;
  $('#vScriptReset').hidden = !cfg.voice.scriptText;
  fitVoiceScript();
});
$('#vScriptNext').onclick = () => {
  if (cfg.voice.scriptText && !confirm('Replace your text with another passage?')) return;
  cfg.voice.scriptText = ''; cfg.voice.scriptIdx = ((+cfg.voice.scriptIdx || 0) + 1) % VOICE_SCRIPTS.length; save(); showVoiceScript();
};
$('#vScriptReset').onclick = () => { cfg.voice.scriptText = ''; save(); showVoiceScript(); };
/* What the voice engine needs and uses of a sample: GET /gw/voice/voices reports ref {min, max} seconds (remembered for
   when the engine is off). Recording never stops by itself: only the user's Stop ends it. */
function voiceRef() { const r = store.get('voiceRef', null) || {}; return { min: +r.min || 5, max: +r.max || 0 }; }
function showVoiceRef() {
  const r = voiceRef();
  $('#vSampleNote').textContent = r.max ? `${r.min + 1}\u2013${Math.round(r.max)} s is plenty, one speaker, no music` : `over ${r.min} s, one speaker, no music`;
}
function openVoiceSheet() {
  resetVoiceSheet();
  $('#voiceSheet').showModal();
  showVoiceRef();
  showVoiceScript();   // after showModal: the box can only measure its text once the sheet is shown
  setTimeout(() => $('#vName').focus(), 50);
}
function resetVoiceSheet() {
  stopRecording(true);
  VS.blob = null; if (VS.url) URL.revokeObjectURL(VS.url); VS.url = null;
  $('#vName').value = ''; $('#vRecTime').textContent = 'No sample yet'; $('#vPreview').hidden = true; $('#vPreview').removeAttribute('src');
  $('#vRec').classList.remove('live'); $('#vRecBtn span').textContent = 'Record';
  syncVoiceSave();
}
function syncVoiceSave() { $('#vSave').disabled = !(VS.blob && $('#vName').value.trim()); }
$('#vName').addEventListener('input', syncVoiceSave);
$('#voiceSheet').addEventListener('close', () => stopRecording(true));
function setSample(blob, label) {
  VS.blob = blob; if (VS.url) URL.revokeObjectURL(VS.url); VS.url = URL.createObjectURL(blob);
  const a = $('#vPreview'); a.src = VS.url; a.hidden = false;
  $('#vRecTime').textContent = label; syncVoiceSave();
}
$('#vUpBtn').onclick = () => $('#vFile').click();
$('#vFile').addEventListener('change', e => { const f = e.target.files && e.target.files[0]; if (f) { setSample(f, f.name); if (!$('#vName').value) $('#vName').value = f.name.replace(/\.[^.]+$/, '').slice(0, 40); syncVoiceSave(); } e.target.value = ''; });
$('#vRecBtn').onclick = async () => {
  if (VS.rec) { stopRecording(false); return; }
  if (!navigator.mediaDevices || !window.MediaRecorder) { toast('This browser cannot record audio here. Upload a file instead.', 'error'); return; }
  try {
    VS.stream = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: false, noiseSuppression: true } });
    const chunks = [];
    VS.rec = new MediaRecorder(VS.stream);
    VS.rec.ondataavailable = e => { if (e.data.size) chunks.push(e.data); };
    VS.rec.onstop = () => {
      const secs = (Date.now() - VS.t0) / 1000;
      if (chunks.length && !VS.discard) setSample(new Blob(chunks, { type: VS.rec.mimeType || 'audio/webm' }), `Recorded ${secs.toFixed(1)}s`);
      VS.rec = null;
    };
    VS.discard = false; VS.t0 = Date.now(); VS.rec.start();
    $('#vRec').classList.add('live'); $('#vRecBtn span').textContent = 'Stop';
    if (!$('#vScriptBox').hidden) $('#vScriptBox').scrollIntoView({ block: 'start', behavior: 'smooth' });   // passage and Stop on screen together (phones)
    VS.timer = setInterval(() => {
      const s = (Date.now() - VS.t0) / 1000, max = voiceRef().max;   // no time limit: only Stop ends it
      $('#vRecTime').textContent = `Recording… ${s.toFixed(1)}s` + (max && s >= max ? ` \u00b7 enough, tap Stop` : '');
    }, 100);
  } catch (e) { toast('Microphone unavailable: ' + (e.message || e.name), 'error'); stopRecording(true); }
};
function stopRecording(discard) {
  clearInterval(VS.timer); VS.timer = null;
  if (VS.rec && VS.rec.state !== 'inactive') { VS.discard = discard; VS.rec.stop(); }
  if (VS.stream) { VS.stream.getTracks().forEach(t => t.stop()); VS.stream = null; }
  $('#vRec').classList.remove('live'); $('#vRecBtn span').textContent = 'Record';
}
let AC = null;
const audioCtx = () => AC || (AC = new (window.AudioContext || window.webkitAudioContext)());
function decode(buf) { const c = audioCtx(); return new Promise((res, rej) => { const p = c.decodeAudioData(buf, res, rej); if (p && p.then) p.then(res, rej); }); }
function wavBase64(abuf, maxSecs = Infinity) {
  const sr = abuf.sampleRate, n = Math.min(abuf.length, Math.floor(sr * maxSecs)), chs = abuf.numberOfChannels;
  const mono = new Float32Array(n);
  for (let c = 0; c < chs; c++) { const d = abuf.getChannelData(c); for (let i = 0; i < n; i++) mono[i] += d[i] / chs; }
  const out = new DataView(new ArrayBuffer(44 + n * 2));
  const w = (o, s) => { for (let i = 0; i < s.length; i++) out.setUint8(o + i, s.charCodeAt(i)); };
  w(0, 'RIFF'); out.setUint32(4, 36 + n * 2, true); w(8, 'WAVE'); w(12, 'fmt '); out.setUint32(16, 16, true);
  out.setUint16(20, 1, true); out.setUint16(22, 1, true); out.setUint32(24, sr, true); out.setUint32(28, sr * 2, true);
  out.setUint16(32, 2, true); out.setUint16(34, 16, true); w(36, 'data'); out.setUint32(40, n * 2, true);
  for (let i = 0; i < n; i++) { const s = Math.max(-1, Math.min(1, mono[i])); out.setInt16(44 + i * 2, s < 0 ? s * 0x8000 : s * 0x7fff, true); }
  const bytes = new Uint8Array(out.buffer); let bin = '';
  for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode.apply(null, bytes.subarray(i, i + 0x8000));
  return { b64: btoa(bin), secs: n / sr };
}
$('#vSave').onclick = async () => {
  const name = $('#vName').value.trim(); if (!VS.blob || !name) return;
  const btn = $('#vSave'); btn.disabled = true; btn.textContent = 'Preparing…';
  try {
    const abuf = await decode(await VS.blob.arrayBuffer());
    const { b64, secs } = wavBase64(abuf);
    if (secs <= voiceRef().min) throw new Error(`The sample is too short. The voice engine needs more than ${voiceRef().min} seconds of clear speech.`);
    $('#voiceSheet').close();
    ensure({ engine: 'voice', profile: null }, 'the voice engine', async () => {
      try { const r = await api.addVoice(name, b64); cfg.voice.voice = r.name || name; save(); toast(`Saved “${r.name || name}”.`, 'ok', 2200); await loadVoices(); }
      catch (e) { toast('Could not save the voice: ' + e.message, 'error', 5000); }
    });
  } catch (e) { toast(e.message || 'Could not read that audio.', 'error', 5000); }
  finally { btn.textContent = 'Save voice'; syncVoiceSave(); }
};

/* ---------------- run ---------------- */
function go(over) {
  const mode = cfg.mode;
  const ta = T[mode];
  if (mode === 'cad' && cfg.cad.kind === 'mesh') { if (cadTask()) toast('A 3D model is already being made.', 'info'); else cadMeshGo(over); return; }   // a mesh model: the desktop frees the GPU itself
  const needsText = (mode !== 'music' || !cfg.music.instrumental) && !(mode === 'clip' && cfg.clip.source === 'file') && !(mode === 'cad' && cadFrom());
  if (needsText && !ta.value.trim() && !(over && over.prompt)) { shake(ta.closest('.prompt-wrap')); ta.focus(); return; }
  if (mode === 'edit' && !S.src.edit) { shake($('.src[data-src="edit"]')); return; }
  if (mode === 'video' && VID.inputs === 'image' && !S.src.video) { shake($('.src[data-src="video"]')); return; }
  if (mode === 'clip' && cfg.clip.source === 'file' && !(S.clipUp && S.clipUp.status === 'ready')) { shake($('#clipFile')); return; }
  if (mode === 'clip' && cfg.clip.source !== 'file' && !clipUrlOk(ta.value.trim())) { shake(ta.closest('.prompt-wrap')); ta.focus(); return; }
  if (mode === 'clip' && clipTask()) { toast('A clip job is already running.', 'info'); return; }
  if (mode === 'cad' && cadTask()) { toast('A 3D model is already being made.', 'info'); return; }
  if (mode === 'cad' && cadRebuild()) { runCad(snapshot(mode, over)); return; }   // new dimensions only: CadQuery rebuilds the script, no Chat model needed
  if (mode === 'cad' && cfg.cad.writer && installed(mode)) { cadGo(over); return; }   // an AI model picked in 3D Models > Settings loads first
  if (!installed(mode)) { toast('That model is still downloading on your computer.', 'info'); return; }
  const m = MODES.find(x => x.key === mode), need = needFor(mode);
  const run = { image: runImage, edit: runEdit, video: runVideo, voice: runVoice, music: runMusic, clip: runClip, cad: runCad }[mode];
  const snap = snapshot(mode, over);
  ensure(need, needLabel(need), () => run(snap), mode);
  renderEngine();
}
// Capture the settings now, so a model switch in between doesn't change what runs.
function snapshot(mode, over = {}) {
  const s = JSON.parse(JSON.stringify(cfg[mode]));
  s.prompt = over.prompt != null ? over.prompt : (mode === 'voice' ? cfg.voice.text : cfg[mode].prompt);
  s.seedValue = over.seed != null ? over.seed : (s.seedLock !== undefined ? seedFor(mode) : null);
  s.over = over;
  if (mode === 'edit' || mode === 'video') s.src = S.src[mode];
  return s;
}
async function submitSd(kind, body, meta, mode) {
  try {
    const job = await api.submit(kind, body, meta);
    S.seen.add(job.id);
    S.jobs.set(job.id, { id: job.id, kind, mode, status: job.status || 'queued', body, t0: Date.now(), progress: null, preview: null, queue: 0, errors: 0 });
    pickActive(); renderQueue(); syncGo();
    const j = S.jobs.get(S.activeId); if (j) showProgress(j);
    pump();
    if (matchMedia(PHONE).matches) $('#canvas').scrollIntoView({ behavior: 'smooth', block: 'start' });
    return job.id;
  } catch (e) {
    toast(e.status === 503 ? 'The image engine is not ready. Try again in a moment.' : 'Could not start: ' + e.message, 'error', 5000);
    pollStatusSoon();
  }
}
function runImage(s) {
  const o = s.over || {};
  const d = o.w ? { w: o.w, h: o.h } : dims(s.ratio, s.size, s.model);
  const steps = o.steps || s.steps[s.model];
  const sp = Object.assign({ sample_steps: steps }, samplerFor(s.model, d.w, d.h));
  const body = { prompt: s.prompt, negative_prompt: '', width: d.w, height: d.h, seed: s.seedValue,
    batch_count: o.count || s.count, output_format: s.format, output_compression: s.format === 'jpeg' ? 92 : 100,
    preview: 'proj', preview_interval: 1, sample_params: sp };
  submitSd('img_gen', body, { model: PROFILE_LABEL[s.model], profile: engProfile(s.model), mode: 'create' }, 'image');
}
async function runEdit(s) {
  const src = s.src; if (!src) return;
  const mp0 = (EDIT_SIZES.find(x => x[0] === s.size) || EDIT_SIZES[1])[2], ar = src.w / src.h;
  const w = r16(Math.sqrt(mp0 * 1048576 * ar)), h = r16(Math.sqrt(mp0 * 1048576 / ar));
  let ref; try { ref = await sourceDataUrl(src, w, h); } catch (e) { toast(e.message, 'error'); return; }
  const body = { prompt: s.prompt, negative_prompt: '', width: w, height: h, seed: s.seedValue, batch_count: 1,
    ref_images: [ref], output_format: 'png', output_compression: 100, preview: 'proj', preview_interval: 1,
    sample_params: Object.assign({ sample_steps: s.steps }, samplerFor(EDIT_PROFILE, w, h)) };
  submitSd('img_gen', body, { model: PROFILE_LABEL.edit, profile: EDIT_PROFILE, mode: 'edit', parent: src.item ? src.item.id : null }, 'edit');
}
async function runVideo(s) {
  const [w, h] = VID_DIMS[vidRes(s.res)][s.shape], frames = (VID_LEN.find(l => l[0] === s.len) || VID_LEN[0])[2];
  const src = VID.inputs === 'text' ? null : s.src;   // a prompt-only model gets no starting image
  const body = { prompt: s.prompt, negative_prompt: '', width: w, height: h, seed: s.seedValue, video_frames: frames, fps: VID_FPS,
    output_format: 'webm', output_compression: 100, preview: 'proj', preview_interval: 1, sample_params: Object.assign({ sample_steps: s.steps }, samplerFor('video', w, h)) };
  if (src) { try { body.init_image = await sourceDataUrl(src, w, h); } catch (e) { toast(e.message, 'error'); return; } }
  submitSd('vid_gen', body, { model: PROFILE_LABEL.video, profile: 'video', mode: src ? 'animate' : 'video', parent: src && src.item ? src.item.id : null }, 'video');
}
async function runVoice(s) {
  try {
    const r = await api.tts({ text: s.prompt, voice: s.voice || '', temperature: s.temp });
    addTask(r.task, 'voice', 'Speaking', s.prompt);
  } catch (e) { toast('Could not start: ' + e.message, 'error', 5000); pollStatusSoon(); }
}
async function runMusic(s) {
  const body = { prompt: s.prompt, lyrics: s.instrumental || s.auto ? '' : s.lyrics, duration: s.duration,
    instrumental: !!s.instrumental, auto_lyrics: !s.instrumental && !!s.auto };
  if (s.seedLock && s.seed) body.seed = +s.seed;
  try { const r = await api.music(body); addTask(r.task, 'music', 'Composing', s.prompt || 'Instrumental'); }
  catch (e) { toast('Could not start: ' + e.message, 'error', 5000); pollStatusSoon(); }
}
async function runClip(s) {
  const up = s.source === 'file' ? S.clipUp : null;
  if (s.source === 'file' && !(up && up.status === 'ready')) { toast('Choose a video first.', 'info'); return; }
  const body = up ? { upload: up.id, count: s.count, ratio: s.ratio, style: s.style } : { url: s.prompt.trim(), count: s.count, ratio: s.ratio, style: s.style };
  const lr = clipLenRange(s.len || 0);
  if (lr) { body.min = lr[0]; body.max = lr[1]; }
  try {
    const r = await api.clip(body);
    addTask(r.task, 'clip', 'Clipping', up ? up.name.replace(/\.[^.]+$/, '') : 'Video link');
    if (up && S.clipUp === up) { S.clipUp = null; renderClipFile(); }   // the job owns the file now and deletes it when done
  }
  catch (e) {
    if (e.status === 409 && e.message === 'needs-llm') { toast('The Chat model stopped before the job started. Press Make clips again.', 'error', 6000); pollStatusSoon(); return; }
    toast('Could not start: ' + e.message, 'error', 6000); pollStatusSoon();
  }
}
const clipTask = () => [...S.tasks.values()].find(t => t.kind === 'clip') || null;

/* ----- Clip: upload a video from this device (streams straight to the desktop; the clip job deletes it after) ----- */
const fmtGb = n => n < 1048576 ? Math.max(1, Math.round(n / 1024)) + ' KB' : n < 1073741824 ? (n / 1048576).toFixed(n < 104857600 ? 1 : 0) + ' MB' : (n / 1073741824).toFixed(2) + ' GB';
const clipUpPct = () => { const u = S.clipUp; return u && u.size ? Math.min(100, Math.floor(u.loaded / u.size * 100)) : 0; };
function clipDrop() {   // forget the current upload, and tell the desktop to delete it
  const u = S.clipUp; S.clipUp = null;
  if (u) { if (u.xhr && u.status === 'uploading') u.xhr.abort(); if (u.id) api.clipDiscard(u.id).catch(() => {}); }
  renderClipFile(); syncGo();
}
function clipUpload(f) {
  if (!CLIP_EXT.test(f.name) && !/^video\//.test(f.type)) { toast('Choose a video file (MP4, MOV, MKV, WebM or AVI).', 'error', 4500); return; }
  if (f.size > CLIP_MAX) { toast(`That video is ${fmtGb(f.size)}. Videos up to 4 GB.`, 'error', 5000); return; }
  if (!f.size) { toast('That file is empty.', 'error'); return; }
  clipDrop();
  // Phones sometimes hand over a file without its extension: name it by its type so the desktop accepts it.
  const ext = { 'video/quicktime': '.mov', 'video/webm': '.webm', 'video/x-matroska': '.mkv', 'video/x-msvideo': '.avi', 'video/x-m4v': '.m4v' }[f.type] || '.mp4';
  const name = CLIP_EXT.test(f.name) ? f.name : (f.name || 'video').replace(/\.[^.]*$/, '') + ext;
  const u = { name, size: f.size, loaded: 0, status: 'uploading', id: null, dur: 0, t0: Date.now(), err: '' };
  S.clipUp = u;
  // Length, for the card (best effort: some formats the browser can't read still clip fine on the desktop).
  try {
    const v = document.createElement('video'), src = URL.createObjectURL(f);
    v.preload = 'metadata'; v.muted = true;
    v.onloadedmetadata = () => { if (isFinite(v.duration)) { u.dur = v.duration; if (S.clipUp === u) renderClipFile(); } URL.revokeObjectURL(src); };
    v.onerror = () => URL.revokeObjectURL(src);
    v.src = src;
  } catch {}
  const x = new XMLHttpRequest(); u.xhr = x;
  x.open('POST', '/gw/clip/upload?name=' + encodeURIComponent(name));
  let last = 0;
  x.upload.onprogress = e => { u.loaded = e.loaded; const now = Date.now(); if (now - last > 250 && S.clipUp === u) { last = now; renderClipFile(); syncGo(); } };
  x.onload = () => {
    let d = null; try { d = JSON.parse(x.responseText); } catch {}
    if (x.status >= 200 && x.status < 300 && d && d.upload) { u.id = d.upload; u.status = 'ready'; u.loaded = u.size; }
    else { u.status = 'error'; u.err = (d && d.error) || `Upload failed (HTTP ${x.status})`; }
    if (S.clipUp === u) { renderClipFile(); syncGo(); if (u.status === 'ready') toast('Video uploaded. Press Make clips.', 'ok', 2600); else toast(u.err, 'error', 6000); }
    else if (u.id) api.clipDiscard(u.id).catch(() => {});   // replaced while it was finishing
  };
  x.onerror = () => { if (u.status !== 'uploading') return; u.status = 'error'; u.err = 'The upload stopped: the connection dropped. Keep this page open while it uploads.'; if (S.clipUp === u) { renderClipFile(); syncGo(); toast(u.err, 'error', 6000); } };
  x.send(f);
  renderClipFile(); syncGo();
}
window.addEventListener('beforeunload', e => { if (S.clipUp && S.clipUp.status === 'uploading') { e.preventDefault(); e.returnValue = ''; } });
function renderClipFile() {
  const box = $('#clipFile'); if (!box) return;
  const u = S.clipUp, pick = () => $('#clipFileInput').click();
  box.innerHTML = ''; box.className = 'clip-file' + (u ? ' ' + u.status : '');
  $('#clipFileState').textContent = !u ? '' : u.status === 'ready' ? 'uploaded' : u.status === 'error' ? 'failed' : clipUpPct() + '%';
  $('#clipFileState').classList.toggle('bad', !!u && u.status === 'error');
  if (!u) {
    const b = el('button', 'clip-file-pick'); b.type = 'button'; b.onclick = pick;
    b.innerHTML = IC.upload + '<span><b>Choose a video</b><small>MP4, MOV, MKV or WebM · up to 4 GB</small></span>';
    box.append(b); return;
  }
  const top = el('div', 'clip-file-top');
  const ic = el('span', 'clip-file-ic'); ic.innerHTML = IC.video;
  const meta = el('div', 'clip-file-meta');
  const sub = u.status === 'uploading' ? `${fmtGb(u.loaded)} of ${fmtGb(u.size)}` + (u.loaded > 0 && Date.now() - u.t0 > 3000 ? ` · ${fmtLeft(u)}` : '')
    : u.status === 'error' ? u.err : [fmtGb(u.size), u.dur ? fmtDur(u.dur) : ''].filter(Boolean).join(' · ');
  meta.append(el('b', null, u.name), el('small', null, sub));
  top.append(ic, meta);
  box.append(top);
  if (u.status === 'uploading') { const bar = el('div', 'clip-job-bar'); const fill = el('i'); fill.style.width = Math.max(2, clipUpPct()) + '%'; bar.append(fill); box.append(bar); }
  const btns = el('div', 'clip-file-btns');
  if (u.status !== 'uploading') { const ch = el('button', 'tool'); ch.type = 'button'; ch.innerHTML = IC.upload + (u.status === 'error' ? 'Try again' : 'Change'); ch.onclick = pick; btns.append(ch); }
  const rm = el('button', 'tool right'); rm.type = 'button'; rm.innerHTML = IC.x + (u.status === 'uploading' ? 'Stop' : 'Remove'); rm.onclick = clipDrop; btns.append(rm);
  box.append(btns);
}
function fmtLeft(u) {
  const rate = u.loaded / Math.max(1, Date.now() - u.t0) * 1000, s = (u.size - u.loaded) / Math.max(1, rate);
  return s < 60 ? 'under a minute left' : s < 3600 ? `about ${Math.round(s / 60)} min left` : `about ${(s / 3600).toFixed(1)} h left`;
}
function runUpscale(it) {
  if (Math.max(it.width, it.height) * 4 > 8192) { toast('This image is too large to upscale 4× (the limit is 8192 px).', 'info', 4000); return; }
  if (!(S.st && S.st.installed && S.st.installed.upscale !== false)) {
    if (S.st && S.st.downloads) { toast('The upscaler is still downloading.', 'info'); return; }
    closeLb(); toast('No upscaler yet. Pick one that fits your computer.', 'info', 3600); Setup.open({ again: true, step: 'studio', feature: 'upscale' }); return;   // picker.js
  }
  // Any image model will do: the one that is loaded, or the one you use.
  ensure({ engine: 'image', profile: S.st.engine === 'image' ? null : engProfile(cfg.image.model) }, 'the image engine', async () => {
    try { const r = await api.upscale(it.id, 1); addTask(r.task, 'upscale', 'Upscaling 4×', it.prompt || 'Image', it); }
    catch (e) { toast('Could not upscale: ' + e.message, 'error', 5000); }
  }, 'upscale');
  closeLb();
}

/* ---------------- background work: sd jobs + gateway tasks ---------------- */
const TASK_LABEL = { clip: 'Clipping', voice: 'Speaking', music: 'Composing', upscale: 'Upscaling 4×', cad: 'Modeling' };
const TASK_TITLE = { clip: 'Video link', voice: 'Voice', music: 'Instrumental', upscale: 'Image', cad: '3D model' };
function addTask(id, kind, label, title, source) {
  S.seen.add(id);
  S.tasks.set(id, { id, kind, label, title, source, t0: Date.now(), status: 'running', stage: 'starting', progress: '', errors: 0 });
  pickActive(); renderQueue(); syncGo();
  const a = activeWork(); if (a) showProgress(a);
  pump();
}
function activeWork() { return (S.activeId && (S.jobs.get(S.activeId) || S.tasks.get(S.activeId))) || null; }
function pickActive() {
  let pick = null;
  for (const j of S.jobs.values()) { if (j.status === 'generating') { pick = j; break; } if (!pick || (lineOn() && (j.queue || 0) < (pick.queue || 0))) pick = j; }
  const task = [...S.tasks.values()].sort((a, b) => (a.queue || 0) - (b.queue || 0))[0];
  if (task && (!pick || (lineOn() && pick.status !== 'generating' && (task.queue || 0) < (pick.queue || 0)))) pick = task;
  S.activeId = pick ? pick.id : null;
}
async function pump() {
  if (S.pumping) return; S.pumping = true;
  try {
    while (S.jobs.size || S.tasks.size) {
      for (const j of [...S.jobs.values()]) {
        try {
          const d = await api.job(j.id);
          j.errors = 0;
          if (d.status === 'generating' && j.status !== 'generating') j.startedAt = Date.now();
          j.status = d.status; j.state = d.state; j.progress = d.progress; j.queue = d.queue_position || 0;
          if (d.preview && d.preview.b64_json) j.preview = 'data:image/png;base64,' + d.preview.b64_json;
          if (d.status === 'completed') { S.jobs.delete(j.id); await onJobDone(j, d); }
          else if (d.status === 'failed' || d.status === 'cancelled') {
            S.jobs.delete(j.id); cadPreviewGone(j.id);
            if (d.status === 'failed') toast((d.error && d.error.message) || 'Generation failed.', 'error', 6000);
            else toast('Cancelled.', 'info', 2000);
            afterWork();
          }
        } catch (e) {
          // No answer at all: your computer is off or the connection is down. The job goes on there, so the page waits for it.
          if (e.status && ++j.errors > 25) { S.jobs.delete(j.id); S.seen.delete(j.id); toast('Lost track of a job. It may still appear in your gallery.', 'error', 6000); afterWork(); }
        }
      }
      for (const t of [...S.tasks.values()]) {
        try {
          const d = await api.task(t.id);
          t.errors = 0; t.queue = d.queue_position || 0;
          if (['waiting', 'loading'].includes(t.stage) && !['waiting', 'loading'].includes(d.stage)) t.startedAt = Date.now();   // the time in line is not the time it took
          t.stage = d.stage || t.stage; t.progress = d.progress || ''; t.pct = d.pct;
          if (t.kind === 'clip' && d.title && !/^https?:/.test(d.title)) t.title = d.title;
          if (d.status === 'done') { S.tasks.delete(t.id); await onTaskDone(t, d.entry, d); }
          else if (d.status === 'failed') { S.tasks.delete(t.id); toast(d.error || 'That failed.', 'error', 7000); afterWork(); }
          else if (d.status === 'cancelled') { S.tasks.delete(t.id); toast('Cancelled.', 'info', 2000); afterWork(); }
        } catch (e) {
          // 404: the gateway doesn't know this job, so it restarted (an update or a crash) and the job ended with it.
          if (e.status === 404) { S.tasks.delete(t.id); toast(`${BRAND.appName} restarted on your computer, so ${({ clip: 'the clip job', voice: 'the voice', music: 'the song', upscale: 'the upscale', cad: 'the 3D model' })[t.kind] || 'this job'} stopped. Start it again.`, 'error', 9000); afterWork(); }
          else if (e.status && ++t.errors > 25) { S.tasks.delete(t.id); S.seen.delete(t.id); toast('Lost track of a task. It may still appear in your gallery.', 'error', 6000); afterWork(); }
        }
      }
      pickActive(); renderQueue(); syncGo();
      const a = activeWork(); if (a) showProgress(a);
      await sleep(!S.reachable ? 3000 : S.jobs.size ? 1200 : 1000);   // each job poll carries a full preview image: keep phone data down
    }
  } finally { S.pumping = false; }
}
function afterWork() { renderClips(); if (!S.jobs.size && !S.tasks.size) { hideProgress(); if (S.shown) showEntry(S.shown); else resetStage(); } }
async function onJobDone(job, data) {
  await loadGallery(true);
  const items = S.gallery.filter(g => g.job === job.id).sort((a, b) => String(a.id).localeCompare(String(b.id), undefined, { numeric: true }));
  cadPreviewDone(job.id, items[0]);   // a 3D Models mesh preview waits for Use this
  if (!S.jobs.size && !S.tasks.size) hideProgress();
  const secs = ((job.startedAt ? Date.now() - job.startedAt : Date.now() - job.t0) / 1000);
  if (items.length) {
    if (!S.jobs.size || !S.jobs.has(S.activeId)) { showEntry(items[0], { animate: true }); showBatch(items); }
    const what = job.kind === 'vid_gen' ? 'Video' : items.length > 1 ? items.length + ' images' : job.mode === 'edit' ? 'Edit' : 'Image';
    toast(`${what} saved to your computer · ${fmtMs(secs * 1000)}`, 'ok', 2600);
    flashTiles(items.map(i => i.id));
  } else {
    const r = data.result || {};
    if (job.kind === 'img_gen' && r.images && r.images[0]) {
      $('#ph').style.display = 'none'; const f = $('#final'); f.src = `data:image/${r.output_format || 'png'};base64,${r.images[0].b64_json}`; f.classList.add('instant');
    }
    toast('Finished, but your computer could not save it. Check logs\\gateway.log in the Northstar folder on your computer.', 'error', 7000);
  }
}
async function onTaskDone(t, entry, d) {
  await loadGallery(true);
  if (t.kind === 'clip') {
    const n = (d && d.entries && d.entries.length) || 1;
    if (!S.jobs.size && !S.tasks.size) hideProgress();
    const it = (entry && S.gallery.find(g => g.id === entry.id)) || entry;
    if (it) { showEntry(it, { animate: true }); flashTiles(S.gallery.filter(g => g.job === t.id).map(g => g.id)); }
    renderClips(t.id);
    toast(`${n} clip${n > 1 ? 's' : ''} saved to your computer · ${fmtMs(Date.now() - t.t0)}`, 'ok', 3200);
    return;
  }
  if (!S.jobs.size && !S.tasks.size) hideProgress();
  const it = (entry && S.gallery.find(g => g.id === entry.id)) || entry;
  if (it) { showEntry(it, { animate: true }); flashTiles([it.id]); }
  if (t.kind === 'cad') cadAfterDone(it);   // the next prompt changes this part
  const what = { voice: 'Voice clip', music: 'Song', upscale: 'Upscaled image', cad: '3D model' }[t.kind] || 'Result';
  toast(`${what} saved to your computer · ${fmtMs(Date.now() - (t.startedAt || t.t0))}`, 'ok', 2800);
}
