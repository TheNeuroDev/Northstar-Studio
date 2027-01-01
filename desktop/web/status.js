// Northstar page: Engine status: the GPU pill, polling /gw/status, switching engines, GPU notices.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
/* ---------------- engine status ---------------- */
function needFor(mode) {
  if (mode === 'image') return { engine: 'image', profile: engProfile(cfg.image.model) };
  if (mode === 'edit') return { engine: 'image', profile: EDIT_PROFILE };
  if (mode === 'video') return { engine: 'image', profile: 'video' };
  if (mode === 'clip') return { engine: 'llm', profile: null };   // the chat model picks the moments
  if (mode === 'cad') return { engine: 'llm', profile: null };    // the chat model writes the CAD script
  return { engine: mode, profile: null };
}
// Fill model names in the static page from the configured labels (elements with data-label="edit|video|voice|music").
function applyUiLabels() {
  const L = Object.assign({}, ENGINE_LABEL, { voice: audioName('voice'), music: audioName('music') }, PROFILE_LABEL);
  document.querySelectorAll('[data-label]').forEach(e => { const t = L[e.dataset.label]; if (t && e.textContent !== t) e.textContent = t; });
}
function needLabel(n) { return n.profile ? PROFILE_LABEL[n.profile] : n.engine === 'image' ? 'the image engine' : ENGINE_LABEL[n.engine]; }
function installed(mode) {
  const i = (S.st && S.st.installed) || {};
  if (mode === 'image') return !!(UI.picker && UI.picker.length) && (cfg.image.model === UI.preloadProfile || i[engProfile(cfg.image.model)] !== false);   // no profile at all = no image model yet
  if (mode === 'edit') return i.edit !== false;
  if (mode === 'video') return i.video !== false;
  if (mode === 'voice') return i.voice !== false && i.voice_model !== false;   // the engine and a model picked for it
  if (mode === 'music') return i.music !== false && i.music_model !== false;   // the engine and a model picked for it
  if (mode === 'clip') return i.clip !== false;
  if (mode === 'cad') return cfg.cad.kind === 'mesh' || i.cad !== false;   // a mesh model needs no CadQuery
  return true;
}
const switching = () => !!(S.st && S.st.switching && !['done', 'error'].includes(S.st.switching.stage));
function isReady(n) {
  const st = S.st; if (!st || !S.reachable) return false;
  if (n.engine === 'talk') return st.engine === 'llm' && !!st.ready && !!st.talk_ready && !switching();   // Chat model + voice (mode.ps1 talk)
  return st.engine === n.engine && !!st.ready && (!n.profile || st.profile === n.profile) && !switching();
}
// For the words only: is the model this tab needs in the GPU now? Code can hold the very same model as Chat, and Chat
// with voice holds the voice model beside its own.
function isLoaded(n) {
  const st = S.st; if (isReady(n)) return true;
  if (!st || !S.reachable || !st.ready || switching()) return false;
  return n.engine === 'llm' ? st.engine === 'code' && !!st.same_model && st.code_loaded !== false : n.engine === 'voice' && !!st.talk_ready;
}
function isLoading(n) {
  const st = S.st, sw = switching() ? st.switching : null, p = S.pending;
  if (sw) return sameNeed(sw, n) || (n.engine === 'llm' && sw.engine === 'code' && !!st.same_model);
  return !!(p && sameNeed(p.need, n) && p.requested && !p.error) || (st.engine === n.engine && !st.ready && !n.profile);
}
// The voice or music model's name: the one that is loaded, or else the picked one (/gw/status audio).
const audioName = e => (S.st && S.st.audio && S.st.audio[e]) || ENGINE_LABEL[e];
const sameNeed = (a, b) => a && b && a.engine === b.engine && (a.profile || null) === (b.profile || null);

// Made in turn from the list on your computer: nothing waits in this page, and nothing here needs the model to be ready.
const IN_LINE = ['image', 'edit', 'video', 'voice', 'music', 'upscale'];
async function ensure(need, label, run, mode) {
  if (isReady(need) || (lineOn() && IN_LINE.includes(mode))) return run();
  if (S.pending && S.pending.run !== run && !sameNeed(S.pending.need, need)) toast(`Only one thing can wait here: ${S.pending.label} won't start now.`, 'info', 4500);
  S.pending = { need, label, run, mode, t0: Date.now(), requested: false, llm: false, error: null, retryAt: 0 };
  S.dismissed = null;
  renderEngine();
  await requestSwitch(false);
  pollStatusSoon();
}
async function requestSwitch(force, again) {
  const p = S.pending; if (!p) return;
  p.requested = true; p.askedAt = Date.now(); p.llm = false; p.error = null;
  try {
    const r = await api.use(p.need.engine, p.need.profile, force, again); p.wait = false; p.inst = '';
    if (r && r.ready) { await refreshStatus(); return; }
  } catch (e) {
    if (e.status === 409 && e.data && e.data.error === 'llm-busy') { p.llm = true; p.requested = false; }
    else if (e.status === 409) { p.requested = false; p.retryAt = Date.now() + 2500; p.wait = ['media-busy', 'mesh-job'].includes(e.data && e.data.error); p.inst = e.data && e.data.error === 'installing' ? e.data.part : ''; }   // a job has the GPU, or its engine is still being installed: wait for it
    else { p.error = e.message; p.wait = false; p.inst = ''; }
  }
  renderEngine();
}
// Being made right now: what waits in the line is not.
const nowMade = st => ((st && st.running) || []).filter(w => JOB_WORD[w.kind] && w.state !== 'waiting');
// What the graphics card is busy with, as a whole sentence.
function waitsFor(st) {
  const r = nowMade(st);
  if (!r.length && st && st.answering) return st.engine === 'code' ? "Code's agent is still working." : 'An answer is still being written.';
  if (!r.length && lineOn() && !(st.holds || []).length && !st.waiting) return 'The model that is loaded was used a moment ago.';
  return `${runningWord(st)} is still being made.`;
}
// What is being made right now, in words: "A video and 1 more".
const JOB_WORD = { img_gen: 'A picture', vid_gen: 'A video', upscale: 'An upscale', voice: 'Speech', music: 'A song', clip: 'A clip job', cad: 'A 3D model' };
function runningWord(st) {
  const r = nowMade(st);
  return r.length ? JOB_WORD[r[0].kind] + (r.length > 1 ? ` and ${r.length - 1} more` : '') : (st && st.waiting) ? 'What is in line before it' : 'Another job';
}
function onStatus() {
  const p = S.pending;
  if (!p) return;
  if (isReady(p.need)) {
    S.pending = null;
    renderEngine();
    try { p.run(); } catch (e) { toast(e.message, 'error'); }
    return;
  }
  const sw = S.st && S.st.switching;
  if (sw && sw.stage === 'error' && sw.engine === p.need.engine && (sw.profile || null) === (p.need.profile || null) && p.requested) {
    p.error = sw.error || 'The model did not load.'; p.requested = false;
  } else if (p.requested && lineOn() && Date.now() - p.askedAt > (switching() || S.st.wish ? 20000 : 3000)) {
    requestSwitch(false, true);   // still waiting: said again, or it would be forgotten. The answer says what became of it.
  } else if (!p.requested && !p.llm && !p.error && !switching() && Date.now() > p.retryAt) {
    requestSwitch(false, true);
  }
}
let statusTimer = null;
function pollStatusSoon() { clearTimeout(statusTimer); statusTimer = setTimeout(tickStatus, 900); }
// In the background the page only looks while something waits for the GPU: a Studio job, or a message for its model. It must
// see when its turn comes (browsers slow this down to about once a minute in a tab hidden for long). A locked phone stops
// the page itself; it looks again as soon as it is back on screen (archive.js).
async function tickStatus() {
  clearTimeout(statusTimer);
  if (!document.hidden || S.pending || V.load) await refreshStatus();
  statusTimer = setTimeout(tickStatus, (S.pending || switching() || V.boot || V.load) ? 1000 : Install.going() ? 2000 : 4000);
}
async function refreshStatus() {
  try {
    const st = await api.status(); if (!st) throw new Error('The answer was cut off.');
    S.st = st; S.reachable = true; S.downN = 0;
    if (st.note && st.note !== S.note) { S.note = st.note; toast(st.note, 'info', 60000, { label: 'OK', fn: () => post('/gw/models/note', {}).catch(() => {}) }); }   // said until its OK, once per page
    if (st.saved !== S.savedCount) { S.savedCount = st.saved; S.galleryIn = loadGallery(); }
    if (!S.autoWoke) {
      S.autoWoke = true;
      if (V.launch) { V.launch = false; launchPick(st); }
      // Like before: if nothing is running, start the image engine so Generate is quicker (weights load on the first job).
      // Not after a deliberate unload (power button): the GPU stays free until a mode is picked.
      if (V.view === 'studio' && st.engine === 'off' && !st.llm && !st.parked && !switching() && cfg.mode === 'image' && installed('image')) api.use('image', engProfile(cfg.image.model)).then(pollStatusSoon).catch(() => {});
    }
    if (st.engine === 'voice' && st.ready && !S.voicesLoaded) loadVoices();
    // A clip job runs for minutes: pick it up again after a reload, or when it was started on another device.
    // Work still running on the desktop (this page was reloaded, or it was started on another device): show it and
    // pick up its result. S.seen keeps a job this page already finished from coming back off a slightly older status.
    for (const w of st.running || (st.clip ? [{ id: st.clip, kind: 'clip' }] : [])) {
      if (S.seen.has(w.id)) continue;
      if (w.kind === 'img_gen' || w.kind === 'vid_gen') {
        const body = Object.assign({ prompt: w.title || '', width: 1024, height: 1024, seed: '?', video_frames: '?' }, w.body || {});
        if (!body.sample_params) body.sample_params = { sample_steps: '?' };
        S.seen.add(w.id);
        S.jobs.set(w.id, { id: w.id, kind: w.kind, mode: w.mode === 'edit' ? 'edit' : w.kind === 'vid_gen' ? 'video' : 'image', status: 'queued', body, t0: Date.now(), progress: null, preview: null, queue: 0, errors: 0 });
        pickActive(); renderQueue(); pump();
      } else if (TASK_LABEL[w.kind]) addTask(w.id, w.kind, TASK_LABEL[w.kind], w.title || TASK_TITLE[w.kind]);
    }
  } catch { S.reachable = false; S.downN = (S.downN || 0) + 1; }
  onStatus();
  if (V.view === 'code') Code.sync();
  renderEngine();
  Install.onStatus();
  try { Cost.onStatus(S.reachable ? S.st : null); } catch {}
  onViewStatus();
}

// Opened from the laptop's Northstar Studio shortcut (#launch): land on whatever already runs on the GPU.
// Nothing running: stay on Studio's image mode, and the auto-wake in refreshStatus loads its model.
function launchPick(st) {
  const e = st.engine, p = st.profile;
  if (e === 'code') return goView('code', { passive: true });
  if (e === 'llm' || (e === 'off' && st.llm)) return goView('chat', { passive: true });
  if (e === 'voice' || e === 'music') setMode(e, false);
  else if (e === 'image' && p === 'video') setMode('video', false);
  else if (e === 'image') {
    if (p && engProfile(cfg.image.model) !== p && IMG_MODELS.some(m => m[0] === p)) cfg.image.model = p;
    setMode('image', false);
  } else setMode('image', false);
  goView('studio', { passive: true });
}

function renderEngine() {
  const st = S.st, e = $('#engine'), txt = $('#engineText');
  let state = 'unknown', a = 'Connecting', b = ' to your computer…';
  if (!S.reachable) { state = 'unreachable'; a = 'Offline'; b = ' · computer unreachable'; }
  else if (st) {
    const sw = st.switching;
    if (switching() && sw.engine === 'stop') { state = 'switching'; a = 'Unloading'; b = ' model…'; }
    else if (switching()) { state = 'switching'; a = 'Loading'; b = ' ' + esc(needLabel(sw)) + '…'; }
    else if (st.engine === 'off') { state = st.llm ? 'llm' : 'idle'; a = st.llm ? 'GPU on Chat' : 'GPU idle'; b = ''; }
    else if ((st.engine === 'llm' || st.engine === 'code') && !st.ready) { state = 'starting'; a = 'Starting'; b = st.engine === 'code' ? ' Code…' : ' Chat…'; }
    else if (st.engine === 'llm' || st.engine === 'code') { state = 'llm'; a = '<b>' + (st.engine === 'code' ? 'Code' : 'Chat') + '</b>'; b = st.engine === 'llm' && st.talk ? ' + voice · ready' : ' · ready'; }
    else if (!st.ready) { state = 'starting'; a = 'Starting'; b = ' ' + esc(st.engine === 'image' ? 'images' : ENGINE_LABEL[st.engine]) + '…'; }
    else {
      state = 'ready';
      const lbl = st.engine === 'image' ? (PROFILE_LABEL[st.profile] || 'Images') : audioName(st.engine);
      a = '<b>' + esc(lbl) + '</b>'; b = ' · ready';
    }
  }
  e.dataset.state = state;
  txt.innerHTML = a + '<span class="long">' + b + '</span>';
  applyUiLabels();
  renderGpuBtn();
  renderOverlay();
  syncGo();
}

// Power button beside the GPU pill: unload whatever model holds the GPU (e.g. before gaming),
// or, when nothing is loaded, load the model the open view needs.
function renderGpuBtn() {
  const btn = $('#gpuBtn'), st = S.st;
  if (!btn) return;
  const show = !!st && S.reachable && !switching();
  btn.hidden = !show;
  if (!show) return;
  const loaded = st.engine !== 'off' || st.llm;
  const lbl = loaded ? 'Unload the model to free the GPU' : 'Load the model for this view';
  btn.dataset.act = loaded ? 'unload' : 'load';
  btn.title = lbl; btn.setAttribute('aria-label', lbl);
}
async function gpuClick() {
  const btn = $('#gpuBtn');
  if (btn.disabled) return;
  btn.disabled = true;
  try {
    if (btn.dataset.act === 'load') {
      if (V.view !== 'studio') { startLoad(V.view, false); return; }
      const n = viewNeed('studio');
      await api.use(n.engine, n.profile, false);
      toast('Loading the model…', 'info', 2400);
    } else {
      try { await api.unload(false); }
      catch (e) {
        if (!(e.status === 409 && e.data && e.data.error === 'in-use')) throw e;
        if (!confirm(!lineOn() ? 'Something is still running on the GPU (a job, a chat answer or a clip). Stop it and unload anyway?' : lost() ? `Free the graphics card anyway? This stops ${lost()} for good.` : 'Free the graphics card anyway? What is being made goes back into the line and starts over when you go on. An answer that is being written stops.')) return;
        await api.unload(true);
      }
      toast('Unloading the model. The GPU is free in a few seconds.', 'info', 3200);
    }
  } catch (e) { toast(e.message, 'error'); }
  finally { btn.disabled = false; pollStatusSoon(); }
}
$('#gpuBtn').addEventListener('click', gpuClick);

// No connection, in words: at the computer itself Northstar isn't running; anywhere else it is the computer or Tailscale. [title, text]
const offlineWords = () => AT_PC ? [esc(BRAND.appName) + " isn't <em>running.</em>", 'Start it again with its shortcut on the desktop or in the Start menu. This page reconnects by itself.']
  : ["Can't reach <em>your computer.</em>", 'Check that your computer is on and that Tailscale is connected on this device. This page keeps trying by itself.'];
async function tryAgain(b) { b.disabled = true; await tickStatus(); b.disabled = false; }
// Chat's or Code's model has the graphics card, and something in Studio needs it: what a switch would stop. [title, text, button]
function chatHasGpu(st, label) {
  const one = 'Your computer runs one model at a time.', code = st && st.engine === 'code';
  if (Chat.streaming || (st && st.answering)) return [`${code ? 'Code' : 'Chat'} is still <em>writing an answer.</em>`, `${one} Switching stops that answer so ${label} can load.`, `Stop ${code ? 'Code' : 'Chat'} and switch`];
  if (st && (st.clip || (st.running || []).length)) return [`${runningWord(st)} is <em>still being made.</em>`, `${one} Switching stops it so ${label} can load, and it is lost.`, 'Stop it and switch'];
  if (code) return ["Code's model is <em>loaded.</em>", `${one} Switching makes room for ${label}. If Code's agent is at work, that stops it.`, 'Switch'];
  return ["Chat's model is <em>loaded.</em>", `${one} Switching makes room for ${label}. Your chats are saved, and no answer is being written.`, 'Switch'];
}

function renderOverlay() {
  const sl = $('#sleep'), p = S.pending, st = S.st;
  const title = $('#sleepTitle'), text = $('#sleepText'), bar = $('#swBar'), time = $('#swTime');
  const go = $('#wakeBtn'), cancel = $('#sleepCancel');
  let show = false;
  bar.style.display = 'none'; time.textContent = ''; go.style.display = ''; cancel.style.display = '';
  if (!S.reachable && S.st) {
    show = true;
    [title.innerHTML, text.textContent] = offlineWords();
    $('#wakeLabel').textContent = 'Try again'; go.disabled = false; cancel.style.display = 'none';
    go.onclick = () => tryAgain(go);
  } else if (st && st.agent_job && ['switching', 'returning'].concat(p ? ['running'] : []).includes(st.agent_job.stage) && (p || S.dismissed !== 'agent')) {
    // The Code agent's Studio job holds the GPU (gw\agentjob.ps1). Anything asked for here waits for it, unless stopped.
    // While it renders, this stays out of the way so Studio shows the job's progress like any other (unless the user
    // asked for something that has to wait).
    show = true;
    const aj = st.agent_job, what = { image: 'an image', voice: 'speech', music: 'music' }[aj.mode] || 'a Studio job';
    title.innerHTML = 'Northstar Code is using <em>the GPU right now.</em>';
    text.textContent = (aj.stage === 'returning' ? `The ${aj.mode === 'image' ? 'image' : aj.mode === 'voice' ? 'speech' : 'song'} is done. Loading Code again so the agent can carry on (about 2 minutes).`
                       : aj.stage === 'switching' ? `Loading Studio to make ${what} for the agent.` : `It's making ${what} for the agent.`) +
      ` You'll get a ping when the agent has finished.` + (p ? ` ${p.label} starts after that.` : '');
    $('#wakeLabel').textContent = 'Stop it and use the GPU'; go.disabled = false;
    go.onclick = () => post('/gw/agent/job/cancel', {}).then(() => toast('Stopped. The agent hears about it next time it runs.', 'info', 3200)).catch(x => toast(x.message, 'error')).finally(pollStatusSoon);
    cancel.textContent = p ? 'Cancel' : 'Hide';
    cancel.onclick = () => { if (S.pending) S.pending = null; else S.dismissed = 'agent'; renderEngine(); };
    sl.classList.add('on');
    return;
  } else if (p && p.llm) {
    show = true;
    [title.innerHTML, text.textContent, $('#wakeLabel').textContent] = chatHasGpu(st, p.label); go.disabled = false;
    go.onclick = () => requestSwitch(true).then(pollStatusSoon);
  } else if (p && p.inst) {
    show = true;
    title.innerHTML = 'Still <em>being installed.</em>';
    text.textContent = `${Install.wait(p.inst)} Yours starts by itself after that, as long as this page stays open.`;
    go.style.display = 'none'; cancel.textContent = 'Cancel';
  } else if (p && p.wait) {
    // Never stopped by itself: the new job waits here, unless "Run now instead" is pressed.
    show = true;
    title.innerHTML = 'Waiting for <em>the GPU.</em>';
    text.textContent = `${waitsFor(st)} Yours starts by itself after that, as long as this page stays open.${matchMedia('(pointer: coarse)').matches ? ' A phone that is locked or shows another app holds it up: then it starts when you come back.' : ''} ${lineOn() && !lost() ? (nowMade(st).length ? 'Run it now, and what is being made starts over after yours.' : st.answering ? 'Running it now stops that answer.' : '') : `Running it now stops ${lost() || 'the other one'}, and ${/clips/.test(lost()) ? 'they are' : 'it is'} lost.`}`;
    $('#wakeLabel').textContent = 'Run now instead'; go.disabled = false;
    go.onclick = () => requestSwitch(true).then(pollStatusSoon);
  } else if (p && p.error) {
    show = true;
    title.innerHTML = `Couldn't load <em>${esc(p.label)}.</em>`;
    text.textContent = plainError(p.error);
    $('#wakeLabel').textContent = 'Try again'; go.disabled = false;
    go.onclick = () => { p.error = null; requestSwitch(false).then(pollStatusSoon); };
  } else if (p || (switching() && st.switching.engine !== 'stop')) {
    const sw = st && st.switching;
    const key = sw ? sw.engine + '/' + (sw.profile || '') : '';
    show = !!p || S.dismissed !== key;
    const lbl = p ? p.label : needLabel(sw);
    title.innerHTML = `Loading <em>${esc(lbl)}…</em>`;
    text.textContent = p ? `Your ${MODES.find(m => m.key === p.mode)?.verb || 'request'} starts by itself as soon as it's ready. The first load of a model can take a minute.`
                         : 'Your computer is switching models. This usually takes under a minute.';
    bar.style.display = '';
    const secs = sw && switching() ? sw.elapsed : p ? Math.round((Date.now() - p.t0) / 1000) : 0;
    time.textContent = secs ? secs + 's' : '';
    go.style.display = 'none';
    cancel.textContent = p ? 'Cancel' : 'Hide';
  }
  cancel.onclick = () => {
    if (S.pending) { const w = S.pending.wait, k = S.pending.inst; S.pending = null; unwish(); toast(k ? 'Cancelled. The install goes on.' : w ? 'Cancelled. The other job goes on.' : 'Cancelled. The model keeps loading in the background.', 'info', 2600); }
    else if (st && st.switching) S.dismissed = st.switching.engine + '/' + (st.switching.profile || '');
    renderEngine();
  };
  // Phones: Generate sits at the bottom of a long page, so bring a newly shown notice into view.
  if (show && !sl.classList.contains('on') && matchMedia(PHONE).matches && V.view === 'studio')
    requestAnimationFrame(() => $('#canvas').scrollIntoView({ behavior: 'smooth', block: 'start' }));
  sl.classList.toggle('on', show);
}
const esc = s => String(s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
