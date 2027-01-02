// Northstar page: Top-level views (Studio / Chat / Code): switching, boot screen, rail.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
/* ================= v3: Studio · Chat · Code ================= */
const VIEWS = ['studio', 'chat', 'code'];
const VIEW_NEED = { chat: { engine: 'llm', profile: null }, code: { engine: 'code', profile: null } };
const V = { view: 'studio', boot: false, load: null, loadTimer: null };
const chatModelName = () => (S.st && S.st.chat_model) || 'Local model';
const codeModelName = () => (S.st && S.st.code_model) || chatModelName();
// Chat and Code are separate modes on the GPU: the gateway reports engine 'llm' (Chat) or 'code' (Code).
const llmUp = () => !!(S.st && S.reachable && S.st.engine === 'llm' && S.st.ready && !switching());
const codeUp = () => !!(S.st && S.reachable && S.st.engine === 'code' && S.st.ready && S.st.code && S.st.code_loaded !== false && !switching());
// OpenCode itself needs no GPU: it can be open (chats, files) while its model isn't loaded.
const wsUp = () => !!(S.st && S.reachable && (S.st.ws || S.st.code));
// Chat's engine was left out in setup: Chat and Code offer to add it instead of loading a model.
const noChatEngine = () => !!(S.st && S.st.installed && S.st.installed.llm === false) && !Install.part('llm');
const onLlm = st => !!st && (st.engine === 'llm' || st.engine === 'code');
function viewNeed(v) { return v === 'studio' ? needFor(cfg.mode) : VIEW_NEED[v]; }
function viewReady(v) {
  if (v === 'chat') return llmUp();
  if (v === 'code') return codeUp();
  return isReady(viewNeed('studio'));
}
// Studio's mode tabs share the top row with the brand and the pills while they fit, and get a row of their own when
// they would not (class 'stacked', studio.css). Measured, not a fixed width: what sits in the bar changes (engine
// name, cost pill, phone pings button, display scale). Phones (PHONE, 640 px and under) always stack, in CSS.
function fitTop() {
  const top = $('#top'), modes = $('#modes');
  top.classList.remove('stacked'); top.classList.add('measuring');
  if (modes.offsetParent && !matchMedia(PHONE).matches && modes.scrollWidth > modes.clientWidth + 1) top.classList.add('stacked');
  top.classList.remove('measuring');
}
function setTopH() { fitTop(); document.documentElement.style.setProperty('--top-h', $('#top').offsetHeight + 'px'); }
{ let q = 0; const ro = new ResizeObserver(() => { if (!q) q = requestAnimationFrame(() => { q = 0; setTopH(); }); }); for (const e of [$('#top'), $('#modes'), $('#top .top-right')]) ro.observe(e); }
// Phones: the bottom tab bar is fixed to the browser's layout viewport. iOS (seen in the home-screen app, 2026-12-24) can leave
// that viewport offset from the screen, so while scrolling the bar floated up to mid-screen with content under it, by about a
// keyboard's height. The visual viewport is what's really on screen: --vv-b moves the bar (and the bars that sit on it, rail.css)
// by the gap between the bar's bottom and the screen's bottom, which is 0 wherever the browser keeps the bar in place (also
// Safari's toolbar sliding away). Not while a field is focused, so an open keyboard doesn't lift the bar. Not while the page
// is pulled past its top or bottom either (iOS rubber band, scrollY outside 0..max): mid-bounce the viewport numbers move with
// the pull, and the bar jumped up by about twice the pull (seen 2026-12-24); it keeps its place and is measured again once
// the page springs back. rail.css also turns the bounce off on phones where the browser allows it.
if (window.visualViewport) {
  const vv = visualViewport, root = document.documentElement, rail = $('#siderail'); let q = 0, shift = 0;
  const pin = () => {
    q = 0;
    const se = document.scrollingElement || root, max = Math.max(0, se.scrollHeight - innerHeight);
    if (scrollY < 0 || scrollY > max + 1) return;
    const flying = rail.getAnimations ? rail.getAnimations()[0] : null;   // coming in from the star (space.js): measured once it stands
    if (flying) { flying.finished.then(later, later); return; }
    const typing = document.activeElement && document.activeElement.matches('input, textarea, select, [contenteditable="true"]');
    let gap = 0;
    if (matchMedia(PHONE).matches && !typing && vv.scale < 1.01) gap = Math.round(vv.offsetTop + vv.height - (rail.getBoundingClientRect().bottom - shift));
    if (Math.abs(gap) <= 1) gap = 0;
    if (gap !== shift) { shift = gap; root.style.setProperty('--vv-b', gap + 'px'); }
  };
  const later = () => { if (!q) q = requestAnimationFrame(pin); };
  for (const [t, e] of [[vv, 'resize'], [vv, 'scroll'], [window, 'scroll'], [window, 'scrollend'], [window, 'resize'], [window, 'focusin'], [window, 'focusout']]) t.addEventListener(e, later, { passive: true });
  later();
}
function applyView(v) {
  V.view = v; document.body.dataset.view = v;
  $('#viewName').textContent = v === 'studio' ? 'Studio' : v === 'chat' ? 'Chat' : 'Code';
  pickTab('#views', b => b.dataset.view === v);
  const hash = v === 'studio' ? '' : v === 'code' ? VoiceControl.hash() : '#' + v;
  if (location.hash !== hash && !(v === 'studio' && location.hash === '#archive')) history.replaceState(null, '', location.pathname + location.search + hash);
  store.set('view', v);
  requestAnimationFrame(setTopH);
  if (typeof Entrance !== 'undefined') { const r = $('#siderail').getBoundingClientRect(); Entrance.look(VIEWS.indexOf(v), { up: r.height > r.width }); }   // the sections lie under or beside each other in the space, as they do on the page, and you move from one to the next
  if (v === 'chat') V.data = Chat.show();   // V.data: the view's own list is in (main.js waits for it before the loading screen goes)
  if (v === 'code') { V.data = Code.load(); VoiceControl.tick(); }
  if (v === 'studio') { layoutStage(); window.scrollTo({ top: 0 }); }
}
// A click on Studio / Chat / Code. Every view opens right away: Generate, a chat message or a Code prompt loads the model
// it needs (and asks before stopping something), and the load bar in Chat and Code (.loadbar) says where that stands.
function goView(v, opts = {}) {
  if (!VIEWS.includes(v)) v = 'studio';
  applyView(v);
  clearTimeout(V.handT);
  if (V.load && V.load.view !== v) V.load = null;   // the load goes on; the bar follows the open view
  showOffline(v !== 'studio' && !S.reachable && S.downN >= 2);
  renderLoad();
  if (!S.st || !S.reachable || v === 'studio' || opts.passive || noChatEngine() || viewReady(v) || switching()) return;
  const st = S.st, handoff = onLlm(st) && st.ready && st.same_model && (v === 'chat' || st.code_loaded !== false);
  // By itself only when that stops nothing: Chat <-> Code on the same model (a quick hand-off), or an idle GPU that wasn't
  // freed on purpose. Wait a moment first: quick taps back and forth (seen 2026-12-05: 10 hand-offs in 8 s from one phone) send only the last one.
  if (handoff || (st.engine === 'off' && !st.llm && !st.parked)) V.handT = setTimeout(() => { if (V.view === v) startLoad(v, false); }, HANDOFF_MS);
}
const HANDOFF_MS = 400;
function isSwitchingTo(v) {
  const sw = S.st && S.st.switching; if (!sw || !switching()) return false;
  return sw.engine === VIEW_NEED[v].engine || (v === 'chat' && sw.engine === 'code' && !!S.st.same_model);
}
// What loading this would stop, as far as this page knows.
function stops(v) {
  const st = S.st; if (isSwitchingTo(v)) return false;
  // Leaving Chat stops the answer it is writing (one stray tap used to cut it off).
  if (v === 'code' && onLlm(st) && !(st.same_model && st.code_loaded !== false) && (Chat.streaming || st.answering || st.clip)) return true;
  return !!(st && (st.busy || S.jobs.size + S.tasks.size) && !onLlm(st));
}
// Loads the model Chat or Code needs. Nothing is stopped for it unless force: with the waiting list it takes its turn there, and with
// today's gateway the page asks first. again: this page still waits for the same press.
async function startLoad(v, force, again) {
  if (noChatEngine()) { V.load = null; renderLoad(); return; }
  const n = VIEW_NEED[v], was = again && V.load;
  const L = V.load = { view: v, force, state: (was && was.state) || 'loading', t0: (was && was.t0) || Date.now(), asked: 0, error: null, retryAt: 0, sawSwitch: !!(was && was.sawSwitch) };
  clearInterval(V.loadTimer); V.loadTimer = setInterval(renderLoad, 1000);
  if (!force && !lineOn() && stops(v)) L.state = 'ask';
  renderLoad();
  if (L.state === 'ask') return;
  try {
    // Only a confirmed "Stop it and load" (force) may stop a job. The status above can be seconds old, so the gateway has the last word.
    const r = await api.use(n.engine, n.profile, force, again);
    L.state = 'loading';
    if (r && r.ready) await refreshStatus();
  } catch (e) {
    const busy = e.status === 409 && ['media-busy', 'mesh-job', 'agent-job'].includes(e.data && e.data.error);
    if (e.status === 409 && (/switching/i.test(e.message) || e.data && e.data.error === 'installing')) L.retryAt = Date.now() + 2500;
    else if (busy && lineOn()) { L.state = 'wait'; L.retryAt = Date.now() + 2500; }
    else if (busy) L.state = 'ask';
    else { L.state = 'error'; L.error = e.message; }
  }
  L.asked = Date.now();
  pollStatusSoon(); renderLoad();
}
// Something only the caller knows about would stop (the Code agent at work): ask in the same bar.
function askLoad(v, text, run) { V.load = { view: v, state: 'ask', text, run }; renderLoad(); }
function cancelLoad() { V.load = null; unwish(); Chat.unqueue(); Code.unqueue(); renderLoad(); }
const VIEW_COPY = { studio: { name: 'Studio' }, chat: { name: 'Chat', model: chatModelName }, code: { name: 'Code', model: codeModelName } };
const runName = st => st.engine === 'code' ? 'Code' : st.engine === 'llm' ? 'Chat' : st.engine === 'freefall' ? 'Voice Control' : 'Studio';
// The load bar: one in Chat above the message box, one on Code's Projects page, one over its workspace.
function renderLoad() {
  const st = S.st, v = V.view;
  let L = V.load, text = '', secs = '', go = null, no = null, state = '';
  if (v !== 'studio' && st && S.reachable && (!viewReady(v) || (L && L.state === 'ask'))) {
    const sw = st.switching, model = VIEW_COPY[v].model(), queued = v === 'chat' ? Chat.queued : Code.queued;
    // What was in the way is done by now: go on without another press.
    if (L && L.state === 'ask' && !L.text && !stops(v) && Date.now() - L.t0 > 4000) { startLoad(v, false); return; }
    if (L && (L.state === 'loading' || L.state === 'wait')) {
      if (switching()) L.sawSwitch = true;
      const age = L.asked ? Date.now() - L.asked : 0;
      // The front door hears of a failed load at once, so the page may never have seen it under way: then it is this one's if it is younger.
      if (sw && sw.stage === 'error' && (L.sawSwitch && !lineOn() || lineOn() && age && isFailFor(v, sw) && sw.elapsed * 1000 < Date.now() - L.t0)) { L.state = 'error'; L.error = sw.error; }
      // The desktop was busy with something else: ask again once it is done.
      else if ((L.state === 'wait' || !switching()) && L.retryAt && Date.now() > L.retryAt) { startLoad(v, L.force && !lineOn(), true); return; }
      // It is on its way there. Said again now and then, or it would be forgotten, and the answer says what became of it.
      else if (lineOn() && !L.retryAt && age > (switching() || st.wish ? 20000 : 3000)) { startLoad(v, false, true); return; }
      // Another Code model was picked while the last one was loading: load that one now.
      else if (!switching() && L.sawSwitch && v === 'code' && st.engine === 'code' && st.ready && st.code_loaded === false) { startLoad(v, L.force); return; }
      // Loaded, then taken over by another device: stop saying "loading".
      else if (!lineOn() && !switching() && L.sawSwitch && !L.retryAt && Date.now() - L.t0 > 15000) { V.load = L = null; }
    }
    // A load that failed before this page was opened (or on another device).
    const failed = !L && sw && sw.stage === 'error' && isFailFor(v, sw);
    // The question itself is in line there, and is answered when its turn comes, also with this page closed.
    const inLine = !L && v === 'chat' && Chat.streaming && lineOn();
    state = L ? L.state : isSwitchingTo(v) || inLine ? 'loading' : failed ? 'error' : 'idle';
    if (inLine && !switching()) text = `Your question is in line. ${waitsFor(st)}`;
    else if (state === 'loading') {
      const inst = !switching() && (Install.wait('llm') || (v === 'code' ? Install.wait('code') : ''));   // its engine isn't there yet
      text = (inst || `Loading ${model}…`) + (queued ? ' Your message goes out when it is ready.' : '');
      const s = switching() ? sw.elapsed : L ? Math.round((Date.now() - L.t0) / 1000) : 0; if (s > 1) secs = s + ' s';
      if (queued) no = ["Don't send", cancelLoad];
    } else if (state === 'wait') {
      text = `${waitsFor(st)} ${model} loads after that${queued ? ', and your message goes out then' : ''}.` + (lost() ? ` Loading it now stops ${lost()}.` : '');
      go = ['Load it now', () => startLoad(v, true)]; no = [queued ? "Don't send" : 'Not now', cancelLoad];
    } else if (state === 'ask') {
      text = L.text || (onLlm(st) && st.clip ? `A clip job is still running. Loading ${model} stops it.` : onLlm(st) ? `Chat is still writing an answer. Loading ${model} stops it.` : `Studio is still making something. Loading ${model} stops it.`);
      go = ['Stop it and load', L.run || (() => startLoad(v, true))]; no = ['Not now', cancelLoad];
    } else if (state === 'error') {
      text = `Couldn't load ${model}. ` + (plainError((L ? L.error : sw.error) || '') || 'The model did not load.');
      go = ['Try again', () => startLoad(v, false)]; if (queued) no = ["Don't send", cancelLoad];
    } else if (noChatEngine()) {
      text = v === 'code' ? 'Code needs Chat\'s engine, and it isn\'t added yet.' : 'Chat isn\'t added yet. It runs your model on your computer.';
      go = ['Add it' + Install.size('llm'), () => Install.act('llm', 'add').then(renderLoad)];
      if (queued) { Chat.unqueue(); Code.unqueue(); }   // the message stays in its box
    } else {
      const other = st.engine && st.engine !== 'off' && runName(st) !== VIEW_COPY[v].name && !(onLlm(st) && st.same_model) ? ` and stops ${runName(st)}` : '';
      const inst = Install.wait('llm') || (v === 'code' ? Install.wait('code') : '');
      text = inst ? `${inst} A message you send waits for it.` : `${model} isn't loaded. Sending a message loads it first${other}.`;
      go = ['Load now', () => startLoad(v, false)];
      if (queued) { Chat.unqueue(); Code.unqueue(); }   // nothing loads any more: the message stays in its box
    }
  } else if (L && viewReady(L.view)) V.load = null;
  if (!V.load) clearInterval(V.loadTimer);
  for (const b of $$('.loadbar')) {
    const on = b.dataset.view === v && !!state; b.hidden = !on; if (!on) continue;
    b.dataset.state = state;
    const t = b.querySelector('.lb-text'); if (t.textContent !== text) t.textContent = text;   // read out only when it changes
    b.querySelector('.lb-time').textContent = secs;
    for (const [q, x] of [['.lb-go', go], ['.lb-no', no]]) { const k = b.querySelector(q); k.hidden = !x; if (x) { k.textContent = x[0]; k.onclick = x[1]; } }
  }
}
const isFailFor = (v, sw) => v === 'chat' ? onLlm(sw) : sw.engine === 'code';
// Full screen, only while the desktop can't be reached: nothing in Chat or Code works then.
function showOffline(on) {
  const box = $('#boot'); if (on === V.boot) return;
  V.boot = on; box.classList.toggle('on', on); if (!on) return;
  const [h, t] = offlineWords(); $('#bootTitle').innerHTML = h; $('#bootText').textContent = t;
  $('#bootRetry').onclick = e => tryAgain(e.target);
  $('#bootBack').textContent = V.view === 'studio' ? 'Close' : 'Back to Studio';
  $('#bootBack').onclick = () => { showOffline(false); if (V.view !== 'studio') applyView('studio'); };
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
  $('#chatEyebrow').textContent = chatModelName() + (llmUp() ? ' · running on your computer' : isSwitchingTo('chat') ? ' · loading' : ' · on your computer');   // the same truth as the load bar
  $('#codeEyebrow').textContent = 'OpenCode · ' + chatModelName() + ' · on your computer';
  // Two status checks in a row failed: Chat and Code can't work, so say so instead of showing a box that can't send.
  if (S.reachable) showOffline(false); else if (V.view !== 'studio' && S.downN >= 2 && !Chat.streaming) showOffline(true);
  renderLoad();
  if (V.view === 'chat' && llmUp()) Chat.props();
  Chat.syncSend();
}
for (const b of $$('#views button')) b.onclick = () => { if (b.dataset.view === V.view) return; goView(b.dataset.view, { user: true }); };
for (const m of $$('.mark-link')) m.onclick = e => { e.preventDefault(); goView('studio', { user: true }); };
for (const b of $$('#views button')) b.title = { studio: 'Studio', chat: 'Chat', code: 'Code' }[b.dataset.view];
// Archive: browse saved work without switching the GPU.
$('#railArch').onclick = e => {
  e.preventDefault();
  if (V.view !== 'studio') { showOffline(false); applyView('studio'); }
  requestAnimationFrame(() => $('#archive').scrollIntoView({ behavior: 'smooth' }));
};
window.addEventListener('resize', setTopH);
