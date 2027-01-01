// Northstar page: Studio output: stage, audio cards, remix/re-roll, archive grid + select mode, clip library, viewer, misc.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
/* ---------------- stage ---------------- */
const canvas = $('#canvas'), fit = $('#fit'), preview = $('#preview'), finalImg = $('#final'), finalVid = $('#finalVid');
let stageAR = 1;
function layoutStage() {
  const mobile = matchMedia(PHONE).matches;
  const framed = canvas.classList.contains('has-frame'), audio = canvas.classList.contains('audio-mode');
  // Phones: min-height, not height, so the canvas can still grow when the GPU notice is taller than the picture.
  const frameH = mobile && framed && !audio ? Math.round(Math.min(canvas.clientWidth / stageAR, window.innerHeight * 0.72) + 24) : 0;
  canvas.style.height = '';
  canvas.style.minHeight = frameH ? frameH + 'px' : '';
  if (audio) return;
  const pad = mobile ? 12 : 28;
  const cw = canvas.clientWidth - pad * 2, ch = (frameH || canvas.clientHeight) - pad * 2 - (mobile ? 0 : 20);
  let w = cw, h = cw / stageAR;
  if (h > ch) { h = ch; w = ch * stageAR; }
  fit.style.width = Math.max(0, Math.round(w)) + 'px'; fit.style.height = Math.max(0, Math.round(h)) + 'px';
}
new ResizeObserver(layoutStage).observe(canvas);
window.addEventListener('resize', layoutStage);
function frameOn(ar) { stageAR = ar || 1; canvas.classList.add('has-frame'); canvas.classList.remove('is-empty', 'audio-mode'); $('#audioStage').classList.remove('on'); layoutStage(); }
function stopStageMedia() { finalVid.pause(); finalVid.classList.remove('on'); for (const a of $$('#audioStage audio')) a.pause(); }

// Why something in the line has not begun yet.
function waitWord(n, state, kind) {
  const st = S.st || {}, part = Install.part(kind === 'voice' || kind === 'music' ? kind : 'image');
  if (state === 'loading') return '<strong>Loading its model</strong>';
  if (part && part.state !== 'failed') return `<strong>In line</strong> · until ${part.label} is installed`;
  if (n > 0) return `<strong>In line</strong> · ${n} ahead`;
  if (st.parked) return '<strong>Paused</strong> · you freed the graphics card';
  if ((st.holds || []).length) return '<strong>In line</strong> · after the ' + ({ clip: 'clips', mesh: '3D model', cad: '3D model' }[st.holds[0]] || 'work') + ' being made';
  if (st.answering) return '<strong>In line</strong> · after the answer being written';
  return '<strong>Starting</strong>';
}
function showProgress(w) {
  const isTask = S.tasks.has(w.id);
  if (!S.pending) $('#sleep').classList.remove('on');   // a job that waits for this one keeps its notice (Run now instead, Cancel)
  $('#cancelBtn').style.display = isTask && !['clip', 'upscale', 'voice', 'music', 'cad'].includes(w.kind) ? 'none' : '';
  let pct = 4, label = '<strong>Queued</strong>';
  if (!isTask) {
    const j = w, p = j.progress || {};
    stopStageMedia();
    frameOn(j.body.width / j.body.height);
    $('#ph').style.display = '';
    finalImg.classList.remove('on', 'instant'); finalImg.style.opacity = 0;
    if (j.status === 'queued') label = lineOn() ? waitWord(j.queue, j.state, j.kind) : j.queue > 0 ? `<strong>Queued</strong> · ${j.queue} ahead` : '<strong>Starting</strong>';
    else if (p.stage === 'sampling' && p.total) { pct = 8 + 82 * (p.completed || 0) / p.total; label = `<strong>${j.kind === 'vid_gen' ? 'Rendering' : 'Developing'}</strong> · step ${Math.min(p.total, (p.completed || 0) + 1)} of ${p.total}`; }
    else if (p.stage === 'vae_decode' || p.stage === 'encoding') { pct = 95; label = '<strong>Finishing</strong>'; }
    else if (j.status === 'generating') { pct = 6; label = j.mode === 'edit' ? '<strong>Studying your image</strong>' : '<strong>Reading your prompt</strong>'; }
    if (j.body.batch_count > 1) label += ` · ${j.body.batch_count} images`;
    if (j.preview) {
      if (preview.src !== j.preview) preview.src = j.preview;
      preview.classList.add('on');
      const frac = p.total ? (p.completed || 0) / p.total : 0;
      preview.style.filter = `blur(${Math.max(0, 16 - frac * 16).toFixed(1)}px) saturate(${(0.6 + frac * 0.5).toFixed(2)})`;
    } else preview.classList.remove('on');
    $('#meta').classList.add('on');
    $('#metaPrompt').innerHTML = ''; $('#metaPrompt').append(el('b', null, j.body.prompt));
    const chips = [`${j.body.width}×${j.body.height}`];
    if (j.kind === 'vid_gen') chips.push(j.body.video_frames + ' frames');
    chips.push('seed ' + j.body.seed, j.body.sample_params.sample_steps + ' steps');
    setChips(chips);
    $('#strip').innerHTML = '';
  } else {
    const t = w, secs = (Date.now() - (t.startedAt || t.t0)) / 1000;
    const est = t.kind === 'voice' ? estimateTask('voice', t.title) : t.kind === 'music' ? estimate('music') : 30;
    pct = t.kind === 'clip' || t.kind === 'cad' ? 3 + 95 * Math.max(0, Math.min(1, +t.pct || 0)) : Math.min(92, 6 + 86 * (est ? secs / est : 0.5));
    if (t.kind === 'cad') { label = `<strong>Modeling</strong> · ${esc(t.progress || 'Starting')}`; $('#bar').classList.add('on'); $('#bar').style.width = pct + '%'; $('#hud').classList.add('on'); $('#hudText').innerHTML = label; return; }
    if (t.kind === 'clip') { const pc = Math.round((+t.pct || 0) * 100); label = `<strong>Clipping</strong> · ${esc(plainProgress(t.progress) || 'Starting')}${pc > 0 ? ' · ' + pc + '%' : ''}`; $('#bar').classList.add('on'); $('#bar').style.width = pct + '%'; $('#hud').classList.add('on'); $('#hudText').innerHTML = label; renderClipJob(t); return; }
    label = `<strong>${esc(t.label)}</strong>`;
    if (['waiting', 'loading'].includes(t.stage)) { label = waitWord(t.queue, t.stage, t.kind); pct = 4; }
    const say = plainProgress(t.progress);
    if (say) { if (say.toLowerCase() !== String(t.label).toLowerCase()) label += ' · ' + esc(say); }
    else if (t.stage && !['starting', 'speaking', 'upscaling', 'waiting', 'loading'].includes(t.stage)) label += ' · ' + esc(t.stage);
  }
  $('#bar').classList.add('on'); $('#bar').style.width = pct + '%';
  $('#hud').classList.add('on'); $('#hudText').innerHTML = label;
}
// Engines hand over their last log line as progress (ACE-Step: "06:29:35 | INFO | loading 5Hz LM tokenizer...",
// loguru: "2026-12-12 06:29:35.123 | INFO | module:func:42 - message"). Show only the message, in plain words.
function plainProgress(s) {
  let m = String(s || '').replace(/\s+/g, ' ').trim();
  m = m.replace(/^\[?\d{4}-\d{2}-\d{2}[ T]?/, '').replace(/^\d{1,2}:\d{2}(:\d{2}([.,]\d+)?)?\]?\s*/, '');
  m = m.replace(/^(\|\s*)?(TRACE|DEBUG|INFO|SUCCESS|WARNING|WARN|ERROR|CRITICAL)\s*\|\s*/i, '').replace(/^\|\s*/, '');
  m = m.replace(/^[\w.<>-]+:[\w.<>-]+:\d+\s+-\s+/, '');
  return m ? m[0].toUpperCase() + m.slice(1, 160) : '';
}
function estimateTask(kind, text) { const r = rateFor(g => kindOf(g) === kind, g => (g.prompt || '').length) || FALLBACK_RATE.voice; return r * (text || '').length / 1000; }
function hideProgress() { $('#bar').classList.remove('on'); $('#hud').classList.remove('on'); setTimeout(() => { if (!S.jobs.size && !S.tasks.size) $('#bar').style.width = '0'; }, 500); }
setInterval(() => {
  const a = activeWork();
  if (a) $('#hudTime').textContent = ((Date.now() - (a.startedAt || a.t0)) / 1000).toFixed(1) + 's';
}, 100);
$('#cancelBtn').onclick = async () => {
  const id = S.activeId;
  const ct = id && S.tasks.get(id);
  if (ct && ct.kind === 'cad') { ct.progress = 'Cancelling…'; toast('Cancelling the 3D model…', 'info', 2200); try { await api.cadCancel(id); } catch (e) { toast(e.message, 'error'); } return; }
  if (ct && ct.kind === 'clip') { ct.progress = 'Cancelling…'; if ($('#clipJob')) renderClipJob(ct); toast('Cancelling the clip job…', 'info', 2200); try { await api.clipCancel(id); } catch (e) { toast(e.message, 'error'); } return; }
  if (ct) {   // upscale, voice, music: the page stops at once; the gateway drops the result
    S.tasks.delete(id); afterWork(); pickActive(); renderQueue(); syncGo();
    try { await api.taskCancel(id); toast('Cancelled.', 'info', 2000); }
    catch (e) {
      if (e.status) { if (e.status !== 404) toast(e.message, 'error'); return; }
      // Nobody heard it: it is still being made there.
      S.tasks.set(id, ct); pickActive(); renderQueue(); syncGo(); pump(); toast("Your computer can't be reached, so this goes on.", 'error', 4000);
    }
    return;
  }
  if (!id || !S.jobs.has(id)) return;
  try { await api.cancel(id); toast('Cancelling…', 'info', 1800); } catch (e) { toast(e.message, 'error'); }
};

function setChips(list) { const c = $('#metaChips'); c.innerHTML = ''; for (const t of list) if (t) c.append(el('span', 'chip', t)); }
function showEntry(it, opts = {}) {
  if (!it) return;
  S.shown = it;
  const k = kindOf(it);
  if (k !== 'cad') cadStageOff();
  const dl = $('#dlBtn'); dl.href = fileUrl(it.file); dl.setAttribute('download', downloadName(it));
  // Same smart Download as the viewer: on phones that can share files, images and videos open the share
  // sheet (Save to Photos); everything else downloads. Desktop keeps the plain link.
  dl.onclick = deviceSharesFiles ? (e => { e.preventDefault(); dlSmart(it, dl); }) : null;
  $('#rerollBtn').style.display = isAudio(it) || k === 'cad' ? 'none' : '';
  $('#expandBtn').style.display = '';
  $('#meta').classList.add('on');
  $('#metaPrompt').innerHTML = ''; $('#metaPrompt').append(el('b', null, itemTitle(it)));
  if (k === 'image') {
    stopStageMedia();
    frameOn(it.width / it.height);
    const src = fileUrl(it.file);
    const done = () => {
      $('#ph').style.display = 'none';
      finalImg.classList.remove('on', 'instant'); void finalImg.offsetWidth;
      finalImg.style.opacity = '';
      finalImg.classList.add(opts.animate ? 'on' : 'instant');
      setTimeout(() => preview.classList.remove('on'), 500);
    };
    if (finalImg.getAttribute('src') === src) done(); else { finalImg.onload = done; finalImg.src = src; }
    finalImg.alt = it.prompt || '';
    const chips = [`${it.width}×${it.height}`];
    if (it.mode === 'edit') chips.push('edited'); else if (it.mode === 'upscale') chips.push('upscaled'); else chips.push('seed ' + it.seed);
    chips.push(fmtMs(it.ms));
    setChips(chips);
  } else if (k === 'video') {
    for (const a of $$('#audioStage audio')) a.pause();
    frameOn(it.width / it.height);
    $('#ph').style.display = 'none'; preview.classList.remove('on');
    finalImg.classList.remove('on', 'instant'); finalImg.style.opacity = 0;
    const src = fileUrl(it.file);
    if (finalVid.getAttribute('src') !== src) { finalVid.src = src; if (it.thumb) finalVid.poster = fileUrl(it.thumb); else finalVid.removeAttribute('poster'); }
    finalVid.classList.add('on');
    finalVid.muted = true; finalVid.play().catch(() => {});
    setChips([`${it.width}×${it.height}`, (it.duration || 0).toFixed(1) + 's', it.fps ? it.fps + ' fps' : '', fmtMs(it.ms)]);
  } else if (k === 'cad') {
    showCadStage(it);
  } else {
    stopStageMedia();
    canvas.classList.add('has-frame', 'audio-mode'); canvas.classList.remove('is-empty');
    const stage = $('#audioStage'); stage.innerHTML = ''; stage.append(audioCard(it)); stage.classList.add('on');
    layoutStage();
    setChips(k === 'voice' ? [it.voice || 'Default', fmtDur(it.duration), fmtMs(it.ms)] : [fmtDur(it.duration), it.bpm ? it.bpm + ' BPM' : '', it.key || '', fmtMs(it.ms)]);
  }
  for (const w of ['edit', 'video']) renderSource(w);
}
function showBatch(items) {
  const strip = $('#strip'); strip.innerHTML = '';
  if (items.length < 2) return;
  items.forEach((it, i) => {
    const b = el('button'); b.type = 'button'; b.setAttribute('aria-label', 'Show image ' + (i + 1));
    const im = el('img'); im.src = fileUrl(it.thumb || it.file); im.alt = ''; b.append(im);
    b.onclick = () => { showEntry(it); for (const x of strip.children) x.classList.toggle('on', x === b); };
    if (i === 0) b.classList.add('on');
    strip.append(b);
  });
}
function resetStage() {
  stopStageMedia(); cadStageOff();
  canvas.classList.remove('has-frame', 'audio-mode'); canvas.classList.add('is-empty');
  $('#audioStage').classList.remove('on');
  $('#meta').classList.remove('on'); $('#strip').innerHTML = ''; layoutStage();
}
$('#expandBtn').onclick = () => { if (S.shown) openLb(S.shown); };
// Close: back to the Studio start page (like New chat). A running job keeps its progress on the canvas.
$('#homeBtn').onclick = () => { S.shown = null; if (S.jobs.size || S.tasks.size) $('#meta').classList.remove('on'); else resetStage(); };
$('#remixBtn').onclick = () => { if (S.shown) remix(S.shown); };
$('#rerollBtn').onclick = () => { if (S.shown) reroll(S.shown); };

/* ---------------- audio card (stage + viewer) ---------------- */
const PEAKS = new Map();
async function peaksFor(it, n = 140) {
  if (PEAKS.has(it.id)) return PEAKS.get(it.id);
  const p = (async () => {
    const buf = await (await fetch(fileUrl(it.file))).arrayBuffer();
    const ab = await decode(buf), d = ab.getChannelData(0), step = Math.max(1, Math.floor(d.length / n)), out = [];
    let max = 0;
    for (let i = 0; i < n; i++) { let m = 0; for (let j = i * step, e = Math.min(d.length, j + step); j < e; j += 4) { const v = Math.abs(d[j]); if (v > m) m = v; } out.push(m); if (m > max) max = m; }
    return out.map(v => max ? Math.max(0.04, v / max) : 0.04);
  })();
  PEAKS.set(it.id, p);
  p.catch(() => PEAKS.delete(it.id));
  return p;
}
let nowPlaying = null;
function audioCard(it) {
  const k = kindOf(it);
  const card = el('div', 'acard');
  const top = el('div', 'acard-top');
  const cover = el('div', 'cover'); cover.style.background = coverBg(it); cover.innerHTML = k === 'voice' ? IC.voice : IC.music;
  const info = el('div', 'acard-info');
  info.append(el('div', 'acard-kind', k === 'voice' ? `Voice · ${it.voice || 'Default'}` : `Song${it.bpm ? ' · ' + it.bpm + ' BPM' : ''}${it.key ? ' · ' + it.key : ''}`),
              el('div', 'acard-title', itemTitle(it)),
              el('div', 'acard-meta', `${it.model || ''} · ${fmtDate(it.created)}`));
  top.append(cover, info);
  const audio = new Audio(); audio.preload = 'metadata'; audio.src = fileUrl(it.file);
  const player = el('div', 'player');
  const play = el('button', 'play'); play.type = 'button'; play.innerHTML = IC.play; play.setAttribute('aria-label', 'Play');
  const wave = el('div', 'wave'); const cv = el('canvas'); wave.append(cv);
  player.append(play, wave);
  const times = el('div', 'times'); const tNow = el('span', null, '0:00'), tAll = el('span', null, fmtDur(it.duration)); times.append(tNow, tAll);
  card.append(top, player, times, audio);
  let peaks = null, raf = 0;
  const draw = () => {
    const r = wave.getBoundingClientRect(), dpr = devicePixelRatio || 1;
    if (!r.width) return;
    cv.width = Math.round(r.width * dpr); cv.height = Math.round(r.height * dpr);
    const g = cv.getContext('2d'), n = peaks ? peaks.length : 70, bw = cv.width / n;
    const frac = audio.duration ? audio.currentTime / audio.duration : 0;
    const grad = g.createLinearGradient(0, 0, cv.width, 0); grad.addColorStop(0, '#ffb46b'); grad.addColorStop(.5, '#ff5d8f'); grad.addColorStop(1, '#8d6bff');
    for (let i = 0; i < n; i++) {
      const v = peaks ? peaks[i] : 0.12 + 0.08 * Math.sin(i * 0.7);
      const h = Math.max(2 * dpr, v * cv.height * 0.92), x = i * bw;
      g.fillStyle = (i + 0.5) / n <= frac ? grad : 'rgba(255,255,255,.2)';
      g.beginPath(); const rr = Math.min(bw * 0.3, 2 * dpr);
      if (g.roundRect) g.roundRect(x + bw * 0.18, (cv.height - h) / 2, bw * 0.64, h, rr); else g.rect(x + bw * 0.18, (cv.height - h) / 2, bw * 0.64, h);
      g.fill();
    }
  };
  const loop = () => { draw(); tNow.textContent = fmtDur(audio.currentTime); if (!audio.paused) raf = requestAnimationFrame(loop); };
  audio.addEventListener('play', () => { if (nowPlaying && nowPlaying !== audio) nowPlaying.pause(); nowPlaying = audio; play.innerHTML = IC.pause; play.setAttribute('aria-label', 'Pause'); cancelAnimationFrame(raf); loop(); });
  audio.addEventListener('pause', () => { play.innerHTML = IC.play; play.setAttribute('aria-label', 'Play'); cancelAnimationFrame(raf); draw(); });
  audio.addEventListener('ended', () => { audio.currentTime = 0; draw(); });
  audio.addEventListener('loadedmetadata', () => { if (isFinite(audio.duration)) tAll.textContent = fmtDur(audio.duration); });
  play.onclick = () => { if (audio.paused) audio.play().catch(e => toast('Could not play: ' + e.message, 'error')); else audio.pause(); };
  const seek = e => { const r = wave.getBoundingClientRect(); if (!audio.duration) return; audio.currentTime = Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)) * audio.duration; draw(); tNow.textContent = fmtDur(audio.currentTime); };
  wave.addEventListener('pointerdown', e => { seek(e); wave.setPointerCapture(e.pointerId); const mv = ev => seek(ev); wave.addEventListener('pointermove', mv); wave.addEventListener('pointerup', () => wave.removeEventListener('pointermove', mv), { once: true }); });
  new ResizeObserver(draw).observe(wave);
  peaksFor(it).then(p => { peaks = p; draw(); }).catch(() => {});
  return card;
}

/* ---------------- remix / re-roll ---------------- */
function nearestRatio(ar) { let best = RATIOS[0], bd = 9; for (const r of RATIOS) { const d = Math.abs(Math.log((r[1] / r[2]) / ar)); if (d < bd) { bd = d; best = r; } } return best[0]; }
function remix(it) {
  const k = kindOf(it);
  closeLb();
  if (k === 'cad' && it.mode === 'mesh') {   // the same mesh model, prompt and size again
    cfg.cad.kind = 'mesh'; if (it.model_id) cfg.cad.mesh = it.model_id; if (it.size) cfg.cad.size = it.size; cadSizeShow(); save();
    setMode('cad', false); T.cad.value = it.from_image && it.prompt === 'From a picture' ? '' : it.prompt || ''; T.cad.dispatchEvent(new Event('input'));
    $('.composer').scrollIntoView({ behavior: 'smooth', block: 'nearest' }); return;
  }
  if (k === 'cad' && !(it.files && it.files.py)) { toast('This part was opened from a STEP file, so there is no script to change.', 'info', 4000); return; }
  if (k === 'cad') { cadUse(it); $('.composer').scrollIntoView({ behavior: 'smooth', block: 'nearest' }); toast('Describe a change, or edit the dimensions and press Rebuild.', 'info', 3200); return; }
  if (k === 'image' && it.mode === 'edit') {
    setMode('edit', false);
    T.edit.value = it.prompt || ''; T.edit.dispatchEvent(new Event('input'));
    const parent = it.parent && S.gallery.find(g => g.id === it.parent); if (parent) setSourceItem('edit', parent);
  } else if (k === 'image') {
    setMode('image', false);
    cfg.image.model = IMG_MODELS.some(m => m[0] === profileOf(it)) ? profileOf(it) : DEFAULT_MODEL;
    T.image.value = it.prompt || ''; T.image.dispatchEvent(new Event('input'));
    cfg.image.ratio = nearestRatio(it.width / it.height);
    const m = it.width * it.height / 1048576; let bs = SIZES[1], bm = 9; for (const s of SIZES) { const d = Math.abs(s[2] - m); if (d < bm) { bm = d; bs = s; } }
    cfg.image.size = bs[0];
    if (it.seed) { cfg.image.seed = String(it.seed); cfg.image.seedLock = true; }
    if (it.steps) cfg.image.steps[cfg.image.model] = it.steps;
  } else if (k === 'video') {
    setMode('video', false);
    T.video.value = it.prompt || ''; T.video.dispatchEvent(new Event('input'));
    const ar = it.width / it.height; cfg.video.shape = ar > 1.25 ? '16:9' : ar < 0.8 ? '9:16' : '1:1';
    cfg.video.res = vidRes(Math.min(it.width, it.height) > 600 ? '704' : '480');
    const sec = (it.frames || 49) / VID_FPS; cfg.video.len = sec > 4 ? '5' : sec > 2.5 ? '3' : '2';
    if (it.seed) { cfg.video.seed = String(it.seed); cfg.video.seedLock = true; }
    if (it.steps) cfg.video.steps = it.steps;
    const parent = it.parent && S.gallery.find(g => g.id === it.parent); if (parent) setSourceItem('video', parent);
  } else if (k === 'voice') {
    setMode('voice', false);
    T.voice.value = it.prompt || ''; T.voice.dispatchEvent(new Event('input'));
    cfg.voice.voice = it.voice && it.voice !== 'Default' ? it.voice : ''; renderVoices();
  } else if (k === 'music') {
    setMode('music', false);
    T.music.value = it.prompt || ''; T.music.dispatchEvent(new Event('input'));
    const instr = !it.lyrics || it.lyrics === '[Instrumental]';
    cfg.music.instrumental = instr; cfg.music.auto = false;
    $('#musicLyrics').value = instr ? '' : it.lyrics; cfg.music.lyrics = $('#musicLyrics').value;
    $('#musicInstr').checked = instr; $('#musicAuto').checked = false;
    if (it.duration) cfg.music.duration = Math.max(10, Math.min(240, Math.round(it.duration / 5) * 5));
    $('#musicDur').value = cfg.music.duration;
    if (it.seed) { cfg.music.seed = String(it.seed).split(',')[0]; cfg.music.seedLock = !!cfg.music.seed; }
  }
  save(); syncComposer();
  const ta = T[cfg.mode]; ta.focus({ preventScroll: true }); autosize(ta); autosize($('#musicLyrics'));
  $('.composer').scrollIntoView({ behavior: 'smooth', block: 'nearest' });
  toast('Settings loaded. Tweak and go.', 'info', 2200);
}
function reroll(it) {
  const k = kindOf(it);
  closeLb();
  if (k === 'image' && it.mode !== 'edit' && it.mode !== 'upscale') {
    const model = profileOf(it);
    const s = snapshot('image', { prompt: it.prompt, w: it.width, h: it.height, seed: randSeed(), count: 1, steps: it.steps });
    s.model = model;
    setMode('image', false);
    ensure({ engine: 'image', profile: engProfile(model) }, PROFILE_LABEL[model], () => runImage(s)); if (S.pending) S.pending.mode = 'image';
  } else if (k === 'video') { remix(it); cfg.video.seedLock = false; cfg.video.seed = ''; save(); syncComposer(); go(); }
  else if (k === 'image' && it.mode === 'edit') { remix(it); cfg.edit.seedLock = false; cfg.edit.seed = ''; save(); syncComposer(); go(); }
  else remix(it);
}

/* ---------------- archive ---------------- */
const grid = $('#grid');
const PAGE = 40;
const FILTERS = [['all', 'All'], ['image', 'Images'], ['video', 'Video'], ['audio', 'Audio'], ['cad', '3D models']];
function buildFilters() {
  const box = $('#filters'); box.innerHTML = '';
  for (const [key, label] of FILTERS) {
    const b = el('button'); b.type = 'button'; b.dataset.key = key; b.innerHTML = `${label}<span class="n"></span>`;
    b.onclick = () => { cfg.filter = key; save(); syncFilters(); applyFilter(); };
    box.append(b);
  }
  syncFilters();
}
function syncFilters() {
  const c = { all: S.gallery.length, image: 0, video: 0, audio: 0, cad: 0 };
  for (const g of S.gallery) { const k = kindOf(g); if (k === 'image') c.image++; else if (k === 'video') c.video++; else if (k === 'cad') c.cad++; else c.audio++; }
  for (const b of $('#filters').children) { b.setAttribute('aria-pressed', b.dataset.key === cfg.filter); b.querySelector('.n').textContent = c[b.dataset.key] || ''; }
}
async function loadGallery(force) {
  let data;
  try { data = await api.gallery(); } catch { return; }
  const items = data.items || [];
  const newIds = new Set(items.map(i => i.id));
  const added = items.filter(i => !S.ids.has(i.id));
  const removed = [...S.ids].some(id => !newIds.has(id));
  const onlyPrepend = !removed && added.length && items.slice(0, added.length).every(i => !S.ids.has(i.id));
  S.gallery = items; S.ids = newIds; S.savedCount = data.count;
  if (S.sel.size) { for (const id of [...S.sel]) if (!newIds.has(id)) S.sel.delete(id); syncSel(); }
  $('#navCount').textContent = items.length;
  renderClips();
  const n = items.length;
  $('#archSub').textContent = n ? `${n} creation${n === 1 ? '' : 's'} · kept on your computer` : 'Everything you make is kept on your computer.';
  syncFilters();
  if (onlyPrepend && S.rendered) {
    const fresh = added.filter(matches);
    S.filtered = items.filter(matches);
    const first = grid.firstChild;
    for (const it of fresh) grid.insertBefore(tile(it), first);
    S.rendered += fresh.length;
  } else if (added.length || removed || force === 'reset' || !S.rendered) applyFilter();
  $('#archEmpty').hidden = items.length > 0;
  restoreSources();
  syncGo();
}
function matches(it) {
  const k = kindOf(it), f = cfg.filter;
  if (f === 'image' && k !== 'image') return false;
  if (f === 'video' && k !== 'video') return false;
  if (f === 'audio' && !isAudio(it)) return false;
  if (f === 'cad' && k !== 'cad') return false;
  if (!S.query) return true;
  return [it.prompt, it.lyrics, it.voice, it.model].some(v => String(v || '').toLowerCase().includes(S.query));
}
function applyFilter() { S.filtered = S.gallery.filter(matches); grid.innerHTML = ''; S.rendered = 0; renderMore(); syncSel(); }

/* ---------------- select mode: tick many tiles, delete them together (to the trash, with Undo) ---------------- */
const archive = $('#archive'), selBar = $('#selBar'), selDel = $('#selDel');
let selArm;
function setSelecting(on) {
  S.selecting = on; S.sel.clear(); disarmSel();
  archive.classList.toggle('selecting', on);
  $('#selBtn').setAttribute('aria-pressed', on); $('#selBtn').textContent = on ? 'Done' : 'Select';
  selBar.hidden = !on;
  for (const t of grid.children) { t.classList.remove('sel'); if (on) t.setAttribute('aria-pressed', 'false'); else t.removeAttribute('aria-pressed'); }
  syncSel();
}
function toggleSel(id, b) {
  if (S.sel.has(id)) S.sel.delete(id); else S.sel.add(id);
  const on = S.sel.has(id); b.classList.toggle('sel', on); b.setAttribute('aria-pressed', on);
  disarmSel(); syncSel();
}
function syncSel() {
  if (!S.selecting) return;
  const n = S.sel.size, total = S.filtered.length;
  const all = total > 0 && S.filtered.every(it => S.sel.has(it.id));
  $('#selCount').textContent = n ? `${n} selected` : 'Tap to select';
  $('#selAll').textContent = all ? 'Clear' : `All ${total}`;
  if (!selDel.classList.contains('armed')) selDel.textContent = n ? `Delete ${n}` : 'Delete';
  selDel.disabled = !n;
}
function disarmSel() { clearTimeout(selArm); selDel.classList.remove('armed'); }
$('#selBtn').onclick = () => setSelecting(!S.selecting);
$('#selCancel').onclick = () => setSelecting(false);
$('#selAll').onclick = () => {
  const all = S.filtered.length && S.filtered.every(it => S.sel.has(it.id));
  if (all) S.sel.clear(); else for (const it of S.filtered) S.sel.add(it.id);   // everything matching the filter/search, not only what's on screen
  for (const t of grid.children) { const on = S.sel.has(t.dataset.id); t.classList.toggle('sel', on); t.setAttribute('aria-pressed', on); }
  disarmSel(); syncSel();
};
selDel.onclick = async () => {
  const ids = [...S.sel]; if (!ids.length || selDel.dataset.busy) return;
  if (!selDel.classList.contains('armed')) {   // first tap arms, second tap deletes
    selDel.classList.add('armed'); selDel.textContent = `Tap to confirm (${ids.length})`;
    clearTimeout(selArm); selArm = setTimeout(() => { disarmSel(); syncSel(); }, 4000); return;
  }
  disarmSel(); selDel.dataset.busy = '1'; selDel.disabled = true; selDel.textContent = 'Deleting…';
  try {
    const r = await api.remove(ids);
    const gone = (r && r.ids) || [];
    if (S.shown && gone.includes(S.shown.id)) { S.shown = null; resetStage(); }
    setSelecting(false);
    await loadGallery('reset');
    undoToast(gone, r && r.removed);
  } catch (e) { toast('Delete failed: ' + e.message, 'error', 6000); }
  finally { delete selDel.dataset.busy; syncSel(); }
};
function undoToast(ids, n) {
  n = n || ids.length; if (!n) { toast('Nothing was deleted (already gone).', 'info'); return; }
  toast(`Deleted ${n} item${n === 1 ? '' : 's'}. They stay in the trash on your computer for 30 days.`, 'ok', 10000, ids.length ? { label: 'Undo', fn: () => restoreItems(ids) } : null);
}
async function restoreItems(ids) {
  try {
    const r = await api.restore(ids);
    await loadGallery('reset');
    const n = (r && r.restored) || 0;
    toast(n === ids.length ? `Restored ${n} item${n === 1 ? '' : 's'}.` : `Restored ${n} of ${ids.length}.`, n ? 'ok' : 'error', 3000);
  } catch (e) { toast('Undo failed: ' + e.message, 'error', 6000); }
}
document.addEventListener('keydown', e => { if (e.key === 'Escape' && S.selecting && !document.querySelector('dialog[open]')) setSelecting(false); });
function renderMore() {
  const next = S.filtered.slice(S.rendered, S.rendered + PAGE);
  const frag = document.createDocumentFragment();
  next.forEach((it, i) => { const t = tile(it); t.style.animationDelay = Math.min(i, 12) * 35 + 'ms'; frag.append(t); });
  grid.append(frag); S.rendered += next.length;
}
const hoverable = matchMedia('(hover: hover) and (pointer: fine)').matches;
function tile(it) {
  const k = kindOf(it);
  const b = el('button', 'tile'); b.type = 'button'; b.dataset.id = it.id;
  b.setAttribute('aria-label', 'Open: ' + itemTitle(it));
  b.onclick = () => { if (S.selecting) toggleSel(it.id, b); else openLb(it); };
  const tick = el('span', 'tick'); tick.innerHTML = IC.check; b.append(tick);
  if (S.selecting) { b.setAttribute('aria-pressed', S.sel.has(it.id)); if (S.sel.has(it.id)) b.classList.add('sel'); }
  if (isAudio(it)) {
    b.classList.add('audio'); b.style.background = coverBg(it);
    const ic = el('span', 'a-icon'); ic.innerHTML = k === 'voice' ? IC.voice : IC.music;
    const bars = el('span', 'bars'); for (let i = 0; i < 9; i++) { const x = el('i'); x.style.height = (6 + ((hue(it.id + i) % 24))) + 'px'; bars.append(x); }
    const meta = el('span', 'a-meta'); meta.append(el('span', null, k === 'voice' ? (it.voice || 'Voice') : 'Song'), el('span', null, fmtDur(it.duration)));
    b.append(ic, bars, el('span', 'a-text', itemTitle(it)), meta);
    return b;
  }
  b.style.aspectRatio = `${it.width || 1} / ${it.height || 1}`;
  if (it.thumb || k === 'image') {
    const im = el('img'); im.loading = 'lazy'; im.decoding = 'async'; im.alt = it.prompt || '';
    im.onload = () => im.classList.add('ld'); im.src = fileUrl(it.thumb || it.file);
    b.append(im);
  } else b.classList.add('noposter');
  if (k === 'video') {
    const badge = el('span', 'badge'); badge.innerHTML = IC.video + (it.mode === 'animate' ? 'Animated' : 'Video'); b.append(badge);
    const d = el('span', 'dur'); d.innerHTML = IC.play + fmtDur(it.duration); b.append(d);
    if (hoverable) {
      let v = null;
      b.addEventListener('mouseenter', () => { v = el('video', 'hover'); v.muted = true; v.loop = true; v.playsInline = true; v.src = fileUrl(it.file); b.append(v); v.play().catch(() => {}); });
      b.addEventListener('mouseleave', () => { if (v) { v.pause(); v.remove(); v = null; } });
    }
  } else if (k === 'cad') {
    b.classList.add('cad'); const badge = el('span', 'badge'); badge.innerHTML = IC.cad + '3D model'; b.append(badge);
  } else if (it.mode === 'edit' || it.mode === 'upscale') {
    const badge = el('span', 'badge'); badge.innerHTML = it.mode === 'edit' ? IC.edit + 'Edited' : IC.upscale + '4×'; b.append(badge);
  }
  const cap = el('span', 'cap'); cap.append(el('span', 'p', it.prompt || ''), el('span', 'm', `${k === 'cad' ? cadSize(it) : it.width + '×' + it.height} · ${fmtDate(it.created)}`));
  b.append(cap);
  return b;
}
/* ---------------- clip library (Clip mode): every clip job's results, newest first, one tap to save ---------------- */
let clipOpen = null;   // job id whose list is expanded (the newest by default)
function renderClips(openJob) {
  const box = $('#clipList'); if (!box) return;
  if (openJob) clipOpen = openJob;
  const clips = S.gallery.filter(g => g.mode === 'clip');
  const jobs = new Map();
  for (const c of clips) { const k = c.job || c.id; if (!jobs.has(k)) jobs.set(k, []); jobs.get(k).push(c); }
  $('#clipLibCount').textContent = clips.length ? `${clips.length} clip${clips.length > 1 ? 's' : ''}` : '';
  box.innerHTML = '';
  const running = clipTask();
  if (running) box.append(clipJobRow(running));
  if (!jobs.size && !running) { box.append(el('div', 'clip-empty', 'Clips you make show up here, ready to download.')); return; }
  const keys = [...jobs.keys()];
  if (!clipOpen || !jobs.has(clipOpen)) clipOpen = running ? null : keys[0];
  for (const k of keys.slice(0, 20)) {
    const list = jobs.get(k).sort((a, b) => (a.rank || 0) - (b.rank || 0));
    const first = list[0];
    const g = el('details', 'clip-group'); g.open = k === clipOpen;
    g.ontoggle = () => { if (g.open) clipOpen = k; };
    const sum = el('summary');
    const th = el('span', 'clip-cover'); if (first.thumb) { const im = el('img'); im.src = fileUrl(first.thumb); im.alt = ''; im.loading = 'lazy'; th.append(im); } else th.innerHTML = IC.clip;
    const meta = el('span', 'clip-meta');
    meta.append(el('b', null, first.source || itemTitle(first)), el('small', null, `${list.length} clip${list.length > 1 ? 's' : ''} · ${fmtDate(first.created)}`));
    sum.append(th, meta, el('span', 'chev'));
    sum.querySelector('.chev').innerHTML = svg('<path d="M6 9l6 6 6-6"/>');
    g.append(sum);
    const ul = el('div', 'clip-items');
    for (const c of list) {
      const row = el('div', 'clip-item');
      const play = el('button', 'clip-play'); play.type = 'button'; play.setAttribute('aria-label', 'Play ' + itemTitle(c));
      if (c.thumb) { const im = el('img'); im.src = fileUrl(c.thumb); im.alt = ''; im.loading = 'lazy'; play.append(im); }
      const pi = el('i'); pi.innerHTML = IC.play; play.append(pi);
      play.onclick = () => openLb(c);
      const info = el('div', 'clip-info');
      info.append(el('b', null, itemTitle(c)), el('small', null, [fmtDur(c.duration), c.ratio || (c.width && c.height ? `${c.width}×${c.height}` : ''), fmtBytes(c.bytes)].filter(Boolean).join(' · ')));
      if (c.hook) info.append(el('span', 'clip-hook', c.hook));
      const dl = el('a', 'clip-dl'); dl.href = fileUrl(c.file); dl.setAttribute('download', clipFileName(c)); dl.innerHTML = IC.download + '<span>Save</span>';
      dl.setAttribute('aria-label', 'Download ' + itemTitle(c));
      dl.dataset.file = c.file; clipDlPaint(dl);   // keeps a save in progress visible when the list redraws
      dl.addEventListener('click', e => clipSave(e, dl, c));
      const acts = el('div', 'clip-acts'); acts.append(dl);
      row.append(play, info, acts);
      if (window.clipAi) row.append(window.clipAi(c));   // clip-ai.js: the AI's text for this clip (Instructions box)
      ul.append(row);
    }
    const all = window.clipAiAll && list.length > 1 && window.clipAiAll(list);
    if (all) g.append(all);
    g.append(ul);
    box.append(g);
  }
}
// Save a clip with visible progress: the file is fetched here (percent on the button), then handed to the browser
// as a download, and the button says Saved. Where the device can share files (iPhone, Android), the next tap on
// Saved opens the share sheet, so the clip can go to Photos. If anything fails, the plain link takes over.
const clipSaved = new Map();    // file -> Blob, for the share sheet after a save
const clipSaving = new Map();   // file -> label while saving ('42%')
function clipDlPaint(dl) {
  const f = dl.dataset.file, busy = clipSaving.get(f), done = clipSaved.has(f);
  dl.dataset.state = busy != null ? 'busy' : done ? 'done' : '';
  dl.innerHTML = (done && busy == null ? IC.check : IC.download) + `<span>${busy != null ? busy : done ? 'Saved' : 'Save'}</span>`;
  dl.style.setProperty('--p', busy != null ? (parseInt(busy) || 0) + '%' : '0%');
}
const clipDlPaintAll = f => document.querySelectorAll('.clip-dl').forEach(d => { if (d.dataset.file === f) clipDlPaint(d); });
async function clipSave(e, dl, c) {
  if (clipSaving.has(c.file)) { e.preventDefault(); return; }
  const name = clipFileName(c), have = clipSaved.get(c.file);
  if (have && navigator.canShare) {
    const f = new File([have], name, { type: 'video/mp4' });
    if (navigator.canShare({ files: [f] })) {
      e.preventDefault();
      try { await navigator.share({ files: [f], title: itemTitle(c) }); } catch (_) { /* closed the sheet */ }
      return;
    }
  }
  if (!window.ReadableStream || !window.fetch) return;   // old browser: the link downloads it as before
  e.preventDefault();
  const setLbl = t => { clipSaving.set(c.file, t); clipDlPaintAll(c.file); };
  setLbl('0%');
  try {
    const res = await fetch(dl.href, { cache: 'no-store' });
    if (!res.ok || !res.body) throw new Error('HTTP ' + res.status);
    const total = +res.headers.get('Content-Length') || c.bytes || 0, rd = res.body.getReader(), parts = [];
    let got = 0;
    for (;;) {
      const { done, value } = await rd.read();
      if (done) break;
      parts.push(value); got += value.length;
      const p = total ? Math.min(99, Math.floor(got / total * 100)) : 0;
      setLbl(total ? p + '%' : fmtBytes(got));
    }
    const blob = new Blob(parts, { type: 'video/mp4' });
    const u = URL.createObjectURL(blob), a = el('a'); a.href = u; a.download = name; document.body.append(a); a.click(); a.remove();
    setTimeout(() => URL.revokeObjectURL(u), 60000);
    clipSaved.set(c.file, blob); clipSaving.delete(c.file); clipDlPaintAll(c.file);
    const share = navigator.canShare && navigator.canShare({ files: [new File([blob], name, { type: 'video/mp4' })] });
    toast(share ? `Saved ${fmtBytes(blob.size)} to Downloads. Tap it again to send it to Photos, YouTube or another app.` : `Saved ${fmtBytes(blob.size)} to your Downloads as ${name}.`, 'ok', 5200);
    Dbg.log(`clip save ok ${blob.size}`);
  } catch (err) {
    clipSaving.delete(c.file); clipDlPaintAll(c.file);
    toast('The download did not finish (' + err.message + '). Tap Save to try again.', 'error', 6000);
    Dbg.log('clip save failed ' + err.message);
  }
}
// One smart Download button for an item. On devices that can share files (iPhone, Android) images and
// videos open the share sheet so they can go to Photos, Files, YouTube or another app; everything else
// (songs, desktop browsers) downloads to Files/Downloads. The file is fetched with progress on the button;
// the share sheet only opens right after a tap, so a file that had to come down asks for one more tap.
const MIME_BY_EXT = { mp4: 'video/mp4', webm: 'video/webm', png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', webp: 'image/webp', mp3: 'audio/mpeg', wav: 'audio/wav', flac: 'audio/flac' };
const mimeOf = it => it.mime || MIME_BY_EXT[String(it.file).split('.').pop().toLowerCase()] || 'application/octet-stream';
// True where the browser can share files (phones). Desktop browsers get the plain download instead.
const deviceSharesFiles = (() => { try { return !!(navigator.canShare && navigator.canShare({ files: [new File([new Uint8Array(1024)], 'probe.png', { type: 'image/png' })] })); } catch { return false; } })();
function dlAnchor(blob, name) {
  const u = URL.createObjectURL(blob), a = el('a'); a.href = u; a.download = name; document.body.append(a); a.click(); a.remove();
  setTimeout(() => URL.revokeObjectURL(u), 60000);
}
async function fetchBlob(url, total0, onProg) {
  const res = await fetch(url, { cache: 'no-store' });
  if (!res.ok || !res.body) throw new Error('HTTP ' + res.status);
  const total = +res.headers.get('Content-Length') || total0 || 0, rd = res.body.getReader(), parts = [];
  let got = 0;
  for (;;) {
    const { done, value } = await rd.read();
    if (done) break;
    parts.push(value); got += value.length;
    onProg(total ? Math.min(99, Math.floor(got / total * 100)) + '%' : fmtBytes(got));
  }
  return new Blob(parts);
}
async function dlSmart(it, b) {
  const name = (kindOf(it) === 'clip' || it.mode === 'clip') ? clipFileName(it) : downloadName(it);
  const type = mimeOf(it);
  const lbl = t => { const s = b.querySelector('span'); if (s) s.textContent = t; else b.title = t; };
  const plain = () => { const a = el('a'); a.href = fileUrl(it.file); a.download = name; document.body.append(a); a.click(); a.remove(); };
  const shareIt = blob => {
    const f = new File([blob], name, { type });
    if (!(navigator.canShare && navigator.canShare({ files: [f] }))) { dlAnchor(blob, name); lbl('Download'); b.classList.remove('ready'); return Promise.resolve(); }
    return navigator.share({ files: [f], title: itemTitle(it) }).then(
      () => { lbl('Download'); b.classList.remove('ready'); },
      e => { if (e.name === 'NotAllowedError') { lbl('Tap to share'); b.classList.add('ready'); } else toast('Could not share: ' + e.message, 'error', 5000); });
  };
  if (/^image\/|^video\//.test(type) && deviceSharesFiles) {
    const blob = clipSaved.get(it.file);
    if (blob) return shareIt(blob);
    if (b.dataset.state === 'busy') return;
    b.dataset.state = 'busy'; b.classList.add('busy'); lbl('0%');
    try {
      const blob2 = await fetchBlob(fileUrl(it.file), it.bytes, lbl);
      clipSaved.set(it.file, blob2);
      b.dataset.state = ''; b.classList.remove('busy');
      await shareIt(blob2);
    } catch (e) {
      b.dataset.state = ''; b.classList.remove('busy'); lbl('Download');
      toast('Could not get the file (' + e.message + '). Try again.', 'error', 6000);
    }
    return;
  }
  plain();
}
function clipFileName(c) {
  const slug = String(itemTitle(c)).toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '').slice(0, 48) || 'clip';
  return `${BRAND.slug}-clip-${c.rank || 1}-${slug}.mp4`;
}
// The running job as the first row of the list, with its own progress bar (phones see this without scrolling up).
function clipJobRow(t) {
  const row = el('div', 'clip-job'); row.id = 'clipJob';
  const pc = Math.round(Math.max(0, Math.min(1, +t.pct || 0)) * 100);
  const top = el('div', 'clip-job-top');
  top.append(el('b', null, t.title || 'Video'), el('span', null, pc + '%'));
  const bar = el('div', 'clip-job-bar'); const fill = el('i'); fill.style.width = Math.max(3, pc) + '%'; bar.append(fill);
  const sub = el('div', 'clip-job-sub', plainProgress(t.progress) || 'Starting');
  const stop = el('button', 'tool'); stop.type = 'button';
  const stopping = /^Cancelling/.test(t.progress || '');
  stop.innerHTML = IC.x + (stopping ? 'Cancelling…' : 'Cancel'); stop.disabled = stopping;
  stop.onclick = async () => {
    // Show it took at once: the request can take a few seconds over a slow connection.
    const was = t.progress; t.progress = 'Cancelling…'; renderClipJob(t);
    try { await api.clipCancel(t.id); } catch (e) { t.progress = was; renderClipJob(t); toast(e.message, 'error'); }
  };
  const foot = el('div', 'clip-job-foot'); foot.append(sub, stop);
  row.append(top, bar, foot);
  return row;
}
function renderClipJob(t) {
  const cur = $('#clipJob');
  if (cur) cur.replaceWith(clipJobRow(t)); else renderClips();
}function flashTiles(ids) {
  for (const id of ids) { const t = grid.querySelector(`[data-id="${CSS.escape(id)}"]`); if (t) { t.classList.add('fresh'); setTimeout(() => t.classList.remove('fresh'), 4000); } }
}
new IntersectionObserver(es => { if (es.some(e => e.isIntersecting) && S.rendered < S.filtered.length) renderMore(); }, { rootMargin: '800px' }).observe($('#sentinel'));
let qTimer;
$('#search').addEventListener('input', e => { clearTimeout(qTimer); qTimer = setTimeout(() => { S.query = e.target.value.trim().toLowerCase(); applyFilter(); }, 140); });

/* ---------------- viewer ---------------- */
const lb = $('#lb'), lbImg = $('#lbImg'), lbVid = $('#lbVid'), lbAudio = $('#lbAudio');
function openLb(it) {
  S.lbList = S.filtered.some(x => x.id === it.id) ? S.filtered : S.gallery;
  S.lbIndex = Math.max(0, S.lbList.findIndex(x => x.id === it.id));
  if (S.lbIndex < 0 || !S.lbList[S.lbIndex]) { S.lbList = [it]; S.lbIndex = 0; }
  stopStageMedia();
  renderLb();
  if (!lb.open) { lb.showModal(); document.documentElement.classList.add('lb-lock'); }
}
function stopLbMedia() { lbVid.pause(); for (const a of $$('audio', lbAudio)) a.pause(); cadLbView.stop(); }
function renderLb() {
  const it = S.lbList[S.lbIndex]; if (!it) return closeLb();
  lb.scrollTop = 0;   // a new item starts at its picture (the viewer scrolls as one column in narrow windows)
  const k = kindOf(it);
  stopLbMedia();
  lbImg.hidden = k !== 'image'; lbVid.hidden = k !== 'video'; lbAudio.hidden = !isAudio(it); $('#lbCad').hidden = k !== 'cad';
  if (k === 'image') {
    lbImg.style.animation = 'none'; void lbImg.offsetWidth; lbImg.style.animation = '';
    const full = fileUrl(it.file), thumb = fileUrl(it.thumb || it.file);
    lbImg.src = thumb; lbImg.alt = it.prompt || '';
    if (full !== thumb) { const hi = new Image(); hi.onload = () => { if (S.lbList[S.lbIndex] === it) lbImg.src = full; }; hi.src = full; }
  } else if (k === 'video') {
    lbVid.src = fileUrl(it.file); if (it.thumb) lbVid.poster = fileUrl(it.thumb); else lbVid.removeAttribute('poster');
    lbVid.muted = false; lbVid.play().catch(() => { lbVid.muted = true; lbVid.play().catch(() => {}); });
  } else if (k === 'cad') cadLbView.show(it);
  else { lbAudio.innerHTML = ''; lbAudio.append(audioCard(it)); }
  $('#lbCount').textContent = `${S.lbIndex + 1} / ${S.lbList.length}`;
  $('#lbPrompt').textContent = itemTitle(it);
  const lyr = k === 'music' && it.lyrics && it.lyrics !== '[Instrumental]' ? it.lyrics : '';
  $('#lbLyricsHead').hidden = !lyr; $('#lbLyrics').hidden = !lyr; $('#lbLyrics').textContent = lyr;
  const specs = $('#lbSpecs'); specs.innerHTML = '';
  const file = `${(it.format || String(it.file).split('.').pop() || '').toUpperCase()} · ${fmtBytes(it.bytes)}`;
  let rows;
  if (k === 'image') rows = [['Size', `${it.width} × ${it.height}`], ['Model', it.model ? String(it.model).split(/[\\/]/).pop() : (PROFILE_LABEL[FALLBACK_PROFILE] || 'Image model')],
    it.mode === 'upscale' || it.mode === 'edit' ? ['Made by', it.mode === 'edit' ? 'Editing' : 'Upscaling'] : ['Seed', it.seed || '—'],
    ['Steps', it.steps || '—'], ['Render time', fmtMs(it.ms)], ['Created', fmtDate(it.created)], ['File', file]];
  else if (k === 'video') rows = [['Size', `${it.width} × ${it.height}`], ['Length', `${(it.duration || 0).toFixed(1)}s · ${it.frames || '?'} frames`],
    ['Model', it.model || PROFILE_LABEL.video || 'Video model'], ['Seed', it.seed || '—'], ['Steps', it.steps || '—'], ['Render time', fmtMs(it.ms)], ['Created', fmtDate(it.created)], ['File', file]];
  else if (k === 'cad') rows = cadSpecs(it);
  else if (k === 'voice') rows = [['Voice', it.voice || 'Default'], ['Length', fmtDur(it.duration)], ['Model', it.model || ENGINE_LABEL.voice],
    ['Render time', fmtMs(it.ms)], ['Created', fmtDate(it.created)], ['File', file]];
  else rows = [['Length', fmtDur(it.duration)], ['Tempo', it.bpm ? it.bpm + ' BPM' : '—'], ['Key', it.key || '—'], ['Seed', it.seed || '—'],
    ['Model', it.model || ENGINE_LABEL.music], ['Render time', fmtMs(it.ms)], ['Created', fmtDate(it.created)], ['File', file]];
  for (const [a, b] of rows) { const d = el('div', 'spec'); d.append(el('dt', null, a), el('dd', null, String(b))); specs.append(d); }
  renderLbActions(it);
  $('#lbPrev').disabled = S.lbIndex <= 0; $('#lbNext').disabled = S.lbIndex >= S.lbList.length - 1;
  $('#lbPrev').style.opacity = S.lbIndex <= 0 ? .3 : 1; $('#lbNext').style.opacity = S.lbIndex >= S.lbList.length - 1 ? .3 : 1;
}
function renderLbActions(it) {
  const box = $('#lbActions'); box.innerHTML = '';
  const k = kindOf(it);
  const btn = (icon, label, fn, opts = {}) => { const b = el('button', 'btn' + (opts.cls ? ' ' + opts.cls : '')); b.type = 'button'; b.innerHTML = icon + `<span>${label}</span>`; if (opts.title) b.title = opts.title; if (opts.disabled) b.disabled = true; b.onclick = fn; box.append(b); return b; };
  // One smart Download button: on phones that can share files, images and videos open the share sheet
  // (Save to Photos); songs and desktop browsers download straight to Files/Downloads.
  if (deviceSharesFiles) btn(IC.download, 'Download', function () { dlSmart(it, this); }, { cls: 'primary', title: 'Save to this device, or send to Photos and other apps' });
  else { const a = el('a', 'btn primary'); a.href = fileUrl(it.file); a.setAttribute('download', downloadName(it)); a.innerHTML = IC.download + 'Download'; box.append(a); }
  if (k === 'image') {
    btn(IC.edit, 'Edit', () => { closeLb(); setMode('edit', true); setSourceItem('edit', it); T.edit.focus({ preventScroll: true }); });
    btn(IC.animate, 'Animate', () => { closeLb(); setMode('video', true); setSourceItem('video', it); T.video.focus({ preventScroll: true }); });
    const big = Math.max(it.width, it.height) * 4 > 8192;
    btn(IC.upscale, 'Upscale 4×', () => runUpscale(it), { disabled: big, title: big ? 'Too large to upscale 4× (limit 8192 px)' : `To ${it.width * 4} × ${it.height * 4}` });
    btn(IC.chat, 'Ask in Chat', () => { closeLb(); Chat.askAboutUrl(fileUrl(it.file)); }, { title: 'Start a chat about this image' });
    if (cadMeshList && cadMeshList.some(m => m.ready && m.input !== 'text')) btn(IC.cad, 'Make 3D', () => cadFromPicture(it), { title: 'Make a 3D model from this image with your mesh model' });
  }
  if (k === 'cad' && it.mode === 'mesh') { cadDownloads(it, box); btn(IC.reroll, 'Make again', () => remix(it), { title: 'The same description and size again in 3D Models' }); }
  else if (k === 'cad') { cadDownloads(it, box); if (it.files && it.files.py) btn(IC.edit, 'Change', () => remix(it), { title: 'Change this part in 3D Models: describe a change or edit its dimensions' }); }
  else btn(IC.remix, 'Remix', () => remix(it));
  if (!isAudio(it) && it.mode !== 'upscale' && k !== 'cad') btn(IC.reroll, 'Re-roll', () => reroll(it));
  btn(IC.copy, k === 'voice' ? 'Copy text' : 'Copy prompt', () => copyText(it.prompt || ''));
  const del = btn(IC.trash, 'Delete', () => deleteItem(it, del), { cls: 'danger' });
  if (box.children.length % 2 === 0) del.classList.add('wide');
}
async function copyText(p) {
  try { await navigator.clipboard.writeText(p); toast('Copied.', 'ok', 1600); }
  catch { const t = el('textarea'); t.value = p; document.body.append(t); t.select(); try { document.execCommand('copy'); toast('Copied.', 'ok', 1600); } catch { toast('Copy failed.', 'error'); } t.remove(); }
}
let armTimer;
async function deleteItem(it, b) {
  if (!b.classList.contains('armed')) { b.classList.add('armed'); b.querySelector('span').textContent = 'Tap again to delete'; clearTimeout(armTimer); armTimer = setTimeout(() => { b.classList.remove('armed'); b.querySelector('span').textContent = 'Delete'; }, 3500); return; }
  if (b.disabled) return;
  clearTimeout(armTimer);
  const lbl = b.querySelector('span');
  b.disabled = true; b.classList.remove('armed'); b.classList.add('busy'); lbl.textContent = 'Deleting…';
  try {
    stopLbMedia();
    const r = await api.remove([it.id]);
    if (!r || !r.removed) throw new Error('it was already gone');
    toast('Deleted. It stays in the trash on your computer for 30 days.', 'ok', 8000, { label: 'Undo', fn: () => restoreItems([it.id]) });
    if (S.shown && S.shown.id === it.id) { S.shown = null; resetStage(); }
    await loadGallery('reset');
    S.lbList = S.filtered;
    if (!S.lbList.length) { closeLb(); return; }
    S.lbIndex = Math.min(S.lbIndex, S.lbList.length - 1); renderLb();
  } catch (e) {
    toast('Delete failed: ' + e.message, 'error', 6000);
    b.disabled = false; b.classList.remove('busy'); lbl.textContent = 'Delete';
  }
}
function closeLb() { stopLbMedia(); if (lb.open) lb.close(); }
lb.addEventListener('close', () => { stopLbMedia(); document.documentElement.classList.remove('lb-lock'); });
function step(n) { const i = S.lbIndex + n; if (i >= 0 && i < S.lbList.length) { S.lbIndex = i; renderLb(); } }
$('#lbPrev').onclick = () => step(-1); $('#lbNext').onclick = () => step(1); $('#lbClose').onclick = closeLb;
lb.addEventListener('click', e => { if ((e.target === lb || e.target === $('#lbView')) && pressedOn(lb, $('#lbView'))) closeLb(); });
lb.addEventListener('keydown', e => { if (e.key === 'ArrowLeft') step(-1); else if (e.key === 'ArrowRight') step(1); });
let tx = null, ty = null, top0 = 0;   // top0: the viewer's scroll when the touch began (swipe down closes only from the top)
$('#lbView').addEventListener('touchstart', e => { if (e.target.closest('.wave, video')) { tx = null; return; } tx = e.touches[0].clientX; ty = e.touches[0].clientY; top0 = lb.scrollTop; }, { passive: true });
$('#lbView').addEventListener('touchend', e => {
  if (tx == null) return; const dx = e.changedTouches[0].clientX - tx, dy = e.changedTouches[0].clientY - ty; tx = null;
  if (Math.abs(dx) > 50 && Math.abs(dx) > Math.abs(dy)) step(dx < 0 ? 1 : -1); else if (dy > 90 && Math.abs(dy) > Math.abs(dx) && top0 <= 0) closeLb();
}, { passive: true });

/* ---------------- misc ---------------- */
let queueWas = '';
function renderQueue() {
  const q = $('#queue'), a = activeWork(), paused = a && lineOn() && S.st.parked && (a.state === 'waiting' || a.stage === 'waiting');
  // Drawn again only when it changed: a button that is replaced under your finger never hears the press.
  const is = JSON.stringify([lineOn(), S.activeId, paused, [...S.jobs.values()].map(j => [j.id, j.body.prompt, j.state === 'loading']), [...S.tasks.values()].map(t => [t.id, t.label, t.title, t.stage === 'loading'])]);
  if (is === queueWas && q.childElementCount) return;
  queueWas = is; q.innerHTML = '';
  // On the engine room's list every waiting one can be put first, or taken off.
  const now = (it, id, loading) => {
    if (!lineOn() || loading) return;   // its model is loading: it is the next one
    const b = el('button', 'now', 'Run now'); b.type = 'button'; b.title = 'Put this one first. A picture, video or song that is being made starts over after it.';
    b.onclick = async () => {
      if (lost() && !confirm(`Run this now? It stops ${lost()} for good.`)) return;
      b.disabled = true;
      try { await api.jobNow(id); } catch (e) { toast(e.message, e.status === 404 ? 'info' : 'error'); }
      b.disabled = false;
    };
    it.append(b);
  };
  if (paused) { const it = el('div', 'qitem'); it.append(el('span', null, a.title || a.body.prompt)); now(it, a.id); q.append(it); }
  for (const j of S.jobs.values()) {
    if (j.id === S.activeId) continue;
    const it = el('div', 'qitem'); it.append(el('span', null, j.body.prompt)); now(it, j.id, j.state === 'loading');
    const x = el('button'); x.type = 'button'; x.setAttribute('aria-label', 'Remove from queue'); x.innerHTML = '<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>';
    x.onclick = async () => { try { await api.cancel(j.id); } catch (e) { toast(e.message, 'error'); } };
    it.append(x); q.append(it);
  }
  for (const t of S.tasks.values()) {
    if (t.id === S.activeId) continue;
    const it = el('div', 'qitem'); it.append(el('span', null, `${t.label}: ${t.title}`));
    if (lineOn() && IN_LINE.includes(t.kind)) {
      now(it, t.id, t.stage === 'loading');
      const x = el('button'); x.type = 'button'; x.setAttribute('aria-label', 'Remove from queue'); x.innerHTML = IC.x;
      x.onclick = async () => { x.disabled = true; try { await api.taskCancel(t.id); } catch (e) { if (e.status !== 404) toast(e.message, 'error'); } };
      it.append(x);
    }
    q.append(it);
  }
}
function buildIdeas() {
  const box = $('#ideas'); box.innerHTML = '';
  const mode = cfg.mode;
  const pool = [...IDEAS[mode]].sort(() => Math.random() - .5).slice(0, 3);
  for (const p of pool) { const b = el('button', 'idea', p); b.type = 'button'; b.onclick = () => { T[mode].value = p; T[mode].dispatchEvent(new Event('input')); T[mode].focus(); }; box.append(b); }
}
window.addEventListener('scroll', () => { $('#top').classList.toggle('scrolled', scrollY > 8); }, { passive: true });
document.addEventListener('keydown', e => {
  if (e.key === '/' && !lb.open && !/INPUT|TEXTAREA/.test(document.activeElement.tagName)) { e.preventDefault(); if (V.view === 'chat') $('#chatInput').focus(); else if (V.view === 'studio') T[cfg.mode]?.focus(); }
});
document.addEventListener('visibilitychange', () => {
  document.documentElement.classList.toggle('away', document.hidden);   // pauses the background animations (base.css)
  if (!document.hidden) tickStatus();
});
