// Northstar page: Top-level views (Studio / Chat / Code): switching, boot screen, rail.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
/* ================= v3: Studio · Chat · Code ================= */
const VIEWS = ['studio', 'chat', 'code'];
const VIEW_NEED = { chat: { engine: 'llm', profile: null }, code: { engine: 'code', profile: null } };
const V = { view: 'studio', prev: 'studio', boot: null, bootTimer: null };
const chatModelName = () => (S.st && S.st.chat_model) || 'Local model';
const codeModelName = () => (S.st && S.st.code_model) || chatModelName();
// Chat and Code are separate modes on the GPU: the gateway reports engine 'llm' (Chat) or 'code' (Code).
const llmUp = () => !!(S.st && S.reachable && S.st.engine === 'llm' && S.st.ready && !switching());
const codeUp = () => !!(S.st && S.reachable && S.st.engine === 'code' && S.st.ready && S.st.code && !switching());
const onLlm = st => !!st && (st.engine === 'llm' || st.engine === 'code');
function viewNeed(v) { return v === 'studio' ? needFor(cfg.mode) : VIEW_NEED[v]; }
function viewReady(v) {
  if (v === 'chat') return llmUp();
  if (v === 'code') return codeUp();
  return isReady(viewNeed('studio'));
}
// Studio's mode tabs share the top row with the brand and the pills while they fit, and get a row of their own when
// they would not (class 'stacked', studio.css). Measured, not a fixed width: what sits in the bar changes (engine
// name, cost pill, phone pings button, display scale). Phones (<= 900 px) always stack, in CSS.
function fitTop() {
  const top = $('#top'), modes = $('#modes');
  top.classList.remove('stacked');
  if (modes.offsetParent && innerWidth > 900 && modes.scrollWidth > modes.clientWidth + 1) top.classList.add('stacked');
}
function setTopH() { fitTop(); document.documentElement.style.setProperty('--top-h', $('#top').offsetHeight + 'px'); }
{ let q = 0; const ro = new ResizeObserver(() => { if (!q) q = requestAnimationFrame(() => { q = 0; setTopH(); }); }); for (const e of [$('#top'), $('#modes'), $('#top .top-right')]) ro.observe(e); }
function applyView(v) {
  V.view = v; document.body.dataset.view = v;
  $('#viewName').textContent = v === 'studio' ? 'Studio' : v === 'chat' ? 'Chat' : 'Code';
  for (const b of $$('#views button')) b.setAttribute('aria-selected', b.dataset.view === v);
  const hash = v === 'studio' ? '' : '#' + v;
  if (location.hash !== hash && !(v === 'studio' && location.hash === '#archive')) history.replaceState(null, '', location.pathname + location.search + hash);
  store.set('view', v);
  requestAnimationFrame(setTopH);
  if (v === 'chat') { Chat.show(); }
  if (v === 'code') { Code.load(); }
  if (v === 'studio') { layoutStage(); window.scrollTo({ top: 0 }); }
}
// A click on Studio / Chat / Code: show that view behind the loading screen until its model is ready.
function goView(v, opts = {}) {
  if (!VIEWS.includes(v)) v = 'studio';
  if (v !== V.view) V.prev = V.view;
  applyView(v);
  if (viewReady(v)) { closeBoot(); return; }
  if (!S.st || !S.reachable) { openBoot(v, 'idle'); return; }
  // Studio needs no model to look around: Generate loads the one it needs (and asks before stopping Chat).
  if (v === 'studio') { closeBoot(); return; }
  if (opts.passive) { openBoot(v, isSwitchingTo(v) ? 'loading' : 'idle'); return; }
  // Chat <-> Code on the same model is a quick hand-off. Anything else waits a few seconds, so a stray tap or a
  // look at the tab doesn't stop what runs on the GPU (a game, a Studio model) and start a minute-long load.
  // Wait a moment first: quick taps back and forth (seen 2026-12-05: 10 hand-offs in 8 s from one phone) send only the last one.
  if (onLlm(S.st) && S.st.ready && S.st.same_model) { openBoot(v, 'loading'); clearTimeout(V.handT); V.handT = setTimeout(() => { if (V.view === v) startBoot(v, false); }, HANDOFF_MS); return; }
  if (isSwitchingTo(v)) { openBoot(v, 'loading'); return; }
  openBoot(v, 'soon');
}
const SOON_MS = 4000, HANDOFF_MS = 400;
function isSwitchingTo(v) {
  const sw = S.st && S.st.switching; if (!sw || !switching()) return false;
  const n = viewNeed(v);
  if (v === 'chat') return sw.engine === 'llm' || (sw.engine === 'code' && !!S.st.same_model);
  return sw.engine === n.engine && (!n.profile || sw.profile === n.profile);
}
async function startBoot(v, force) {
  const n = viewNeed(v);
  const localBusy = S.jobs.size + S.tasks.size;
  // Leaving Chat stops the answer it is writing: ask first (one stray tap used to cut it off).
  if (!force && v !== 'chat' && onLlm(S.st) && (Chat.streaming || (S.st && S.st.answering)) && !(v === 'code' && S.st.same_model)) { Dbg.log('switch to ' + v + ' asked: answer running'); openBoot(v, 'ask'); return; }
  if (!force && v !== 'studio' && ((S.st && S.st.busy) || localBusy) && !onLlm(S.st)) { openBoot(v, 'ask'); return; }
  openBoot(v, 'loading');
  try {
    // An explicit click on a mode means "switch the GPU", so it takes over from whatever runs (a chat answer asks first).
    const r = await api.use(n.engine, n.profile, true);
    if (r && r.ready) { await refreshStatus(); }
  } catch (e) {
    if (e.status === 409 && /switching/i.test(e.message)) { V.boot && (V.boot.retryAt = Date.now() + 2500); }
    else if (V.boot) { V.boot.state = 'error'; V.boot.error = e.message; }
  }
  pollStatusSoon(); renderBoot();
}
function openBoot(v, state) {
  V.boot = { view: v, state, t0: Date.now(), error: null, retryAt: 0, sawSwitch: false };
  $('#boot').classList.remove('out'); $('#boot').classList.add('on');
  clearInterval(V.bootTimer); V.bootTimer = setInterval(renderBoot, 1000);
  renderBoot();
}
function closeBoot() {
  clearInterval(V.bootTimer);
  const b = $('#boot');
  if (!b.classList.contains('on')) { V.boot = null; return; }
  b.classList.add('out');
  setTimeout(() => { b.classList.remove('on', 'out'); }, 450);
  const was = V.boot; V.boot = null;
  if (was && was.view === 'chat') setTimeout(() => $('#chatInput').focus({ preventScroll: true }), 300);
}
const VIEW_COPY = {
  studio: { name: 'Studio', model: () => needLabel(viewNeed('studio')), text: m => `Stopping ${S.st && S.st.engine === 'code' ? 'Code' : 'Chat'} and loading ${m}. Your images, voice and music tools come back as soon as it's ready.` },
  chat: { name: 'Chat', model: chatModelName, text: m => S.st && S.st.engine === 'code' ? `Stopping Code's model and loading ${m} onto your GPU. The first load takes about a minute.` : `Stopping the image, voice and music models and loading ${m} onto your GPU. The first load takes about a minute.` },
  code: { name: 'Code', model: codeModelName, text: m => S.st && S.st.same_model ? `Loading ${m} and starting your coding workspace. Code uses the same model as Chat, so if Chat is on this is quick.` : `Loading ${m}, your coding model, and starting the coding workspace.` }
};
function bootSteps(v, st) {
  const sw = st && st.switching, sws = switching() ? sw.stage : null;
  const run = st && st.engine;
  const want = viewNeed(v);
  const llmRun = run === 'llm' || run === 'code';
  // Chat/Code: the right model is loaded when this mode runs, or the other one runs on the same model.
  const engineUp = v === 'studio' ? (run === want.engine && st.ready) : !!(st && st.ready && (run === want.engine || (llmRun && st.same_model)));
  const steps = [];
  const freed = engineUp || sws === 'wait' || sws === 'load';
  steps.push(['Free the GPU', freed ? 'done' : 'active', freed ? '' : llmRun ? 'stopping ' + (run === 'code' ? 'Code' : 'Chat') : 'stopping media']);
  const label = v === 'studio' ? needLabel(want) : v === 'code' ? codeModelName() : chatModelName();
  steps.push(['Load ' + label, engineUp ? 'done' : freed ? 'active' : 'wait', '']);
  if (v === 'studio' && want.profile && want.profile !== UI.preloadProfile) steps[1][2] = 'weights load on first use';
  if (v === 'code') steps.push(['Start the workspace', st && st.code ? 'done' : engineUp ? 'active' : 'wait', 'OpenCode']);
  return steps;
}
function renderBoot() {
  const B = V.boot; if (!B) return;
  const st = S.st, v = B.view, copy = VIEW_COPY[v], model = copy.model();
  // Its model is up (loaded here, by another device, or the desktop came back): get out of the way. 'ask' waits for a tap.
  if (B.state !== 'ask' && viewReady(v)) { closeBoot(); return; }
  const sw = st && st.switching;
  if (B.state === 'loading' && switching()) B.sawSwitch = true;
  // The gateway reports a failed switch for our engine: show it.
  if (B.state === 'loading' && sw && sw.stage === 'error' && B.sawSwitch) { B.state = 'error'; B.error = sw.error || 'The model did not load.'; }
  // Opened (or reloaded) after a load for this view already failed: show that, not "asleep".
  if (B.state === 'idle' && sw && sw.stage === 'error' && (v === 'chat' ? ['llm', 'code'].includes(sw.engine) : sw.engine === viewNeed(v).engine)) { B.state = 'error'; B.error = sw.error || 'The model did not load.'; }
  // Loading but nothing happening (another device took the GPU, or the request was refused): ask again.
  if (B.state === 'loading' && !switching() && st && !viewReady(v) && Date.now() - B.t0 > 8000 && (B.sawSwitch || Date.now() > B.retryAt + 6000) && B.retryAt !== -1) {
    if (B.retryAt && Date.now() > B.retryAt) { B.retryAt = -1; startBoot(v, true); return; }
  }
  if (B.state === 'soon' && Date.now() - B.t0 >= SOON_MS) { startBoot(v, false); return; }
  const box = $('#boot'); box.classList.toggle('idle', B.state === 'idle' || B.state === 'soon'); box.classList.toggle('error', B.state === 'error'); box.classList.toggle('ask', B.state === 'ask');
  const title = $('#bootTitle'), text = $('#bootText'), eb = $('#bootEyebrow'), go = $('#bootGo'), back = $('#bootBack'), list = $('#bootSteps'), time = $('#bootTime');
  go.hidden = true; list.hidden = false; back.hidden = false;
  back.textContent = V.prev && V.prev !== v ? 'Back to ' + VIEW_COPY[V.prev].name : 'Not now';
  if (!S.reachable) {
    eb.textContent = 'Offline'; title.innerHTML = "Can't reach <em>your desktop.</em>";
    text.textContent = 'Check that the desktop is on and that Tailscale is connected on this device.'; list.hidden = true; time.textContent = '';
    return;
  }
  if (B.state === 'ask') {
    const ans = onLlm(st); eb.textContent = ans ? 'Chat is still answering' : 'Something is still rendering';
    title.innerHTML = `Switch to <em>${copy.name}?</em>`;
    text.textContent = ans ? `Your desktop runs one model at a time, and Chat is still writing an answer. Switching to ${copy.name} stops it.` : `Your desktop runs one model at a time, and a job is still running in Studio. Switching to ${copy.name} stops it.`;
    list.hidden = true; time.textContent = '';
    go.hidden = false; $('#bootGoLabel').textContent = 'Stop it and switch'; go.onclick = () => startBoot(v, true);
  } else if (B.state === 'soon') {
    const left = Math.max(1, Math.ceil((SOON_MS - (Date.now() - B.t0)) / 1000));
    const run = st && st.engine;
    eb.textContent = run && run !== 'off' ? 'The GPU is on ' + (run === 'image' ? 'Studio' : run === 'llm' ? 'Chat' : run === 'code' ? 'Code' : ENGINE_LABEL[run]) : st && st.parked ? 'The GPU was freed' : 'The GPU is idle';
    title.innerHTML = `Loading <em>${copy.name}</em> in ${left} s`;
    text.textContent = (run && run !== 'off' ? `This stops ${run === 'image' ? 'Studio' : run === 'llm' ? 'Chat' : run === 'code' ? 'Code' : ENGINE_LABEL[run]} and loads ${model}.` : `This loads ${model} onto your GPU.`) + ' Go back if you only meant to look.';
    list.hidden = true; time.textContent = '';
    go.hidden = false; $('#bootGoLabel').textContent = 'Load now'; go.onclick = () => startBoot(v, false);
  } else if (B.state === 'idle') {
    eb.textContent = st && st.engine && st.engine !== 'off' && st.engine !== 'llm' ? 'The GPU is on ' + (st.engine === 'image' ? 'Studio' : ENGINE_LABEL[st.engine]) : st && st.engine === 'llm' ? 'The GPU is on Chat' : 'The GPU is idle';
    title.innerHTML = `${copy.name} is <em>asleep.</em>`;
    text.textContent = v === 'studio' ? `Load ${model} to start making things. This stops Chat if it's running.` : `Load ${model} to start. This stops the image, voice and music models if one is running.`;
    list.hidden = true; time.textContent = '';
    go.hidden = false; $('#bootGoLabel').textContent = 'Load ' + copy.name; go.onclick = () => startBoot(v, false);
  } else if (B.state === 'error') {
    eb.textContent = 'Something went wrong';
    title.innerHTML = `Couldn't load <em>${copy.name}.</em>`;
    text.textContent = plainError(B.error) || 'The model did not load.'; list.hidden = true; time.textContent = '';
    go.hidden = false; $('#bootGoLabel').textContent = 'Try again'; go.onclick = () => startBoot(v, true);
  } else {
    eb.textContent = "Switching your desktop's GPU";
    title.innerHTML = `Loading <em>${copy.name}…</em>`;
    text.textContent = copy.text(model);
    list.innerHTML = '';
    for (const [label, s, sub] of bootSteps(v, st)) {
      const li = el('li'); li.dataset.s = s === 'wait' ? '' : s;
      li.append(el('span', 'st'), el('span', null, label)); if (sub) li.append(el('span', 'sub', sub)); list.append(li);
    }
    const secs = Math.round((Date.now() - B.t0) / 1000);
    time.textContent = secs > 1 ? secs + 's' : '';
  }
  back.onclick = () => { const to = V.prev && V.prev !== v ? V.prev : null; closeBoot(); if (to) { applyView(to); if (to !== 'studio' && !viewReady(to)) openBoot(to, isSwitchingTo(to) ? 'loading' : 'idle'); } else if (v !== 'studio') { applyView('studio'); } };
}
// Called after every /gw/status refresh.
function onViewStatus() {
  const st = S.st;
  for (const b of $$('#views button')) {
    const w = b.dataset.view;
    const live = !!st && S.reachable && (w === 'studio' ? ['image', 'voice', 'music'].includes(st.engine) && st.ready : w === 'chat' ? llmUp() : codeUp());
    b.classList.toggle('live', live);
    b.title = ({ studio: 'Studio', chat: 'Chat', code: 'Code' })[w] + (live ? ' · loaded on the GPU' : '');
  }
  $('#chatModel').textContent = chatModelName() + (llmUp() ? '' : ' · asleep');
  $('#chatEyebrow').textContent = chatModelName() + ' · running on your desktop';
  $('#codeEyebrow').textContent = 'OpenCode · ' + chatModelName() + ' · on your desktop';
  if (V.boot) { renderBoot(); return; }
  // Two status checks in a row failed: Chat and Code can't work, so say so instead of showing a box that can't send.
  if (V.view !== 'studio' && !S.reachable && S.downN >= 2 && !Chat.streaming) { openBoot(V.view, 'idle'); return; }
  // The model for the open view went away (another device took the GPU): say so.
  if (V.view !== 'studio' && st && S.reachable && !viewReady(V.view) && !Chat.streaming) openBoot(V.view, isSwitchingTo(V.view) ? 'loading' : 'idle');
  if (V.view === 'chat' && llmUp()) Chat.props();
  Chat.syncSend();
}
for (const b of $$('#views button')) b.onclick = () => { if (b.dataset.view === V.view && !V.boot) return; goView(b.dataset.view, { user: true }); };
for (const m of $$('.mark-link')) m.onclick = e => { e.preventDefault(); goView('studio', { user: true }); };
for (const b of $$('#views button')) b.title = { studio: 'Studio', chat: 'Chat', code: 'Code' }[b.dataset.view];
// Archive: browse saved work without switching the GPU.
$('#railArch').onclick = e => {
  e.preventDefault();
  if (V.view !== 'studio') { closeBoot(); applyView('studio'); }
  requestAnimationFrame(() => $('#archive').scrollIntoView({ behavior: 'smooth' }));
};
window.addEventListener('resize', setTopH);
