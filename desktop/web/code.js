// Northstar page: Code: the Code view (projects, OpenCode workspace, files, settings).
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
/* ---------------- code ---------------- */
// Starfield behind the workspace loading screen: stars stream out from the centre, faster the further loading gets.
// Code > Settings > Look > Loading animation turns it off on this device (default: on, unless the system asks for less motion).
const Sky = (() => {
  const cv = $('#wsLoadSky'), cx = cv.getContext('2d');
  const TINTS = ['255,180,107', '255,93,143', '141,107,255', '244,241,236', '244,241,236', '244,241,236'];
  let stars = [], raf = 0, w = 0, h = 0, v = .3, want = .3, last = 0;
  const on = () => store.get('code.loadAnim', !matchMedia('(prefers-reduced-motion: reduce)').matches);
  const seed = (s, far) => Object.assign(s, { x: Math.random() * 2 - 1, y: Math.random() * 2 - 1, z: far ? 1 : .08 + Math.random() * .92, c: TINTS[Math.random() * TINTS.length | 0] });
  function fit() {
    const r = cv.getBoundingClientRect(), d = Math.min(devicePixelRatio || 1, 2);
    w = r.width; h = r.height; cv.width = Math.round(w * d); cv.height = Math.round(h * d); cx.setTransform(d, 0, 0, d, 0, 0);
    const n = Math.round(Math.min(240, Math.max(90, w * h / 2600)));
    while (stars.length < n) stars.push(seed({}, false)); stars.length = n;
  }
  function draw(t) {
    raf = requestAnimationFrame(draw);
    const dt = Math.min(.05, (t - (last || t)) / 1000); last = t;
    v += (want - v) * Math.min(1, dt * 1.5);
    cx.clearRect(0, 0, w, h);
    const ox = w / 2, oy = h / 2, f = Math.max(w, h) * .42;
    for (const s of stars) {
      const pz = s.z; s.z -= dt * v;
      if (s.z <= .02) { seed(s, true); continue; }
      const x = ox + s.x / s.z * f, y = oy + s.y / s.z * f;
      if (x < -20 || x > w + 20 || y < -20 || y > h + 20) { seed(s, true); continue; }
      const a = Math.min(1, (1 - s.z) * 1.3);
      cx.strokeStyle = `rgba(${s.c},${a.toFixed(2)})`; cx.lineWidth = .4 + (1 - s.z) * 1.9;
      cx.beginPath(); cx.moveTo(ox + s.x / pz * f, oy + s.y / pz * f); cx.lineTo(x, y); cx.stroke();
    }
  }
  function start() {
    cv.hidden = !on(); $('#wsLoad').classList.toggle('still', cv.hidden);
    if (cv.hidden || raf) return;
    fit(); last = 0; v = want = .3; raf = requestAnimationFrame(draw);
  }
  function stop() { cancelAnimationFrame(raf); raf = 0; }
  addEventListener('resize', () => { if (raf) fit(); });
  $('#setLoadAnim').checked = on();
  $('#setLoadAnim').onchange = e => store.set('code.loadAnim', e.target.checked);
  return { start, stop, speed: pct => { want = .3 + pct / 100 * 1.5; } };
})();

// Anything that sends data off this PC asks first, in plain words (Northstar is private by default).
function askOutside(what, who) {
  const d = $('#privSheet');
  $('#privWhat').textContent = `${what} sends requests to ${who}.`;
  return new Promise(res => {
    let ok = false;
    $('#privYes').onclick = () => { ok = true; d.close(); };
    $('#privNo').onclick = () => d.close();
    d.addEventListener('close', () => res(ok), { once: true });
    d.showModal(); $('#privNo').focus();
  });
}
const Code = (() => {
  // The address every device opens (the launcher too): https://<publicHost>/ from C:\Northstar\Engine\config\northstar.json.
  const tailnet = () => (data && data.publicHost) ? `https://${data.publicHost}/` : '';
  let data = null;
  // The workspace's address: at this PC (http://127.0.0.1:1240) the sign-in gate itself, http://127.0.0.1:4097, so Code
  // needs no Tailscale there; on the tailnet https://<publicHost>:8443 (tailscale serve -> the same gate).
  const wsUrl = () => AT_PC ? (location.protocol === 'http:' ? `http://${location.hostname}:${(data && data.localPort) || 4097}/` : null)
    : location.protocol === 'https:' ? `https://${location.hostname}:${(data && data.port) || 8443}/` : null;
  function b64url(s) { return btoa(unescape(encodeURIComponent(s))).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, ''); }
  // OpenCode 2's web app opens a chat at /server/<base64url(server address)>/session/<id>; the chat carries its folder.
  // A project has no address of its own, so its link is the chat Northstar last opened in it.
  const projUrl = p => chatUrl(store.get('code.chat.' + b64url(p.path), null));
  // Three states: 'workspace' = OpenCode in an iframe under the Northstar header; 'launcher' = hero + projects;
  // 'settings' = the Settings tab alone, opened from the launcher: no project, no iframe, OpenCode may be off.
  // The iframe is made the first time it's needed and then only hidden, so a session survives view switches.
  let state = null, frame = null, frameUrl = null, probeN = 0, authed = false;
  const isInstalled = () => !(S.st && S.st.installed && S.st.installed.code === false);
  const canEmbed = () => !!wsUrl() && isInstalled();
  // code.ws = the open chat's address, code.ws.dir = its project folder (the address no longer names the folder).
  // A v1 address (/<folder>/session) left in storage fails the test and counts as no project open.
  const wsDir = () => { const d = store.get('code.ws.dir', null); return typeof d === 'string' && d ? d : null; };
  const current = () => { const base = wsUrl(), u = store.get('code.ws', null); return base && wsDir() && typeof u === 'string' && u.startsWith(base + 'server/') && chatOf(u) ? u : base; };
  const nameOf = () => { const p = wsDir() || ''; return p.split(/[\\/]/).filter(Boolean).pop() || 'Workspace'; };
  function setState(s) {
    if (s === 'workspace' && !canEmbed()) s = 'launcher';
    if (s === 'workspace') VoiceControl.show(false, { keep: true });   // an opened project needs the whole view
    if (state === 'settings' && s !== 'settings' && tab === 'set') setTab('ws');   // a project opens on its workspace
    state = s; $('#codeView').dataset.state = s;
    if (s !== 'launcher') window.scrollTo({ top: 0 });
    if (s === 'settings') { $('#wsName').textContent = 'Settings'; setTab('set'); }
    if (s === 'workspace') ensureFrame(); else render();
  }
  // Closes OpenCode's page at once, so it can't load the project again; ensureFrame opens it anew.
  function letGo() { if (frame) frame.remove(); frame = frameUrl = null; wsLoadHide(); }
  function ensureFrame() {
    if (state !== 'workspace' || V.view !== 'code' || !S.st || !S.reachable) return;
    if (!wsUp()) { if (!switching()) startWs().then(ok => { if (ok) ensureFrame(); }); return; }
    const u = current();
    // Never open OpenCode without a project: a session at the top would not be fenced to one folder.
    if (u === wsUrl()) { if (frame) { frame.src = 'about:blank'; frameUrl = u; } wsLoadHide(); $('#wsName').textContent = 'No project open'; $('#wsRename').hidden = true; if (tab === 'ws') setTab('art'); return; }
    if (!frame) {
      frame = document.createElement('iframe');
      frame.title = 'OpenCode workspace'; frame.allow = 'clipboard-read; clipboard-write';
      frame.addEventListener('load', frameLoaded);
      $('#wsStage').prepend(frame);
    }
    $('#wsName').textContent = nameOf(); $('#wsNewTab').href = u; $('#wsRename').hidden = !wsProject(); renderChats();
    if (frameUrl === u) return;
    // The workspace sits behind Northstar's sign-in gate: load it only once signed in.
    if (!authed) return checkAuth();
    frameUrl = u; frame.src = u; wsLoadShow();
  }
  // OpenCode is off (after a reboot): start it, without a model. One at a time; true once it answers.
  let wsStarting = null;
  function startWs() {
    return wsStarting || (wsStarting = (async () => {
      toast('Starting the workspace on your computer…', 'info', 3200);
      try {
        await post('/gw/code/settings/start', {});
        for (let i = 0; i < 40 && !wsUp(); i++) { await sleep(1000); await refreshStatus(); }
        if (!wsUp()) toast('The workspace did not start. Try Load now, or restart it in Settings.', 'error');
      } catch (e) { toast(e.message, 'error'); }
      // Not again right away when it failed: every status check would ask.
      setTimeout(() => { wsStarting = null; }, wsUp() ? 0 : 30000);
      return wsUp();
    })());
  }
  // ---- OpenCode's own model chooser (tools\code-gate.js frameModels): it lists every downloaded model, the desktop runs one ----
  // The frame says which model was picked, or which one a message about to go out needs; this loads it and tells the
  // frame what runs, so it can show that at the chooser and let the message go.
  let want = null, models = [];   // want: { id, held } the model asked for last, until it runs
  function tellFrame(o) { if (frame && frameUrl && frameUrl !== wsUrl()) try { frame.contentWindow.postMessage(Object.assign({ northstar: 'model' }, o), wsUrl()); } catch {} }
  function tellModel() {
    if (!S.st) return;
    const up = codeUp(); if (want && up && (!want.id || want.id === S.st.code_id)) want = null;
    tellFrame({ id: S.st.code_id || '', name: codeModelName(), state: up ? 'ready' : V.load && V.load.view === 'code' && V.load.state === 'loading' || isSwitchingTo('code') ? 'loading' : 'idle' });
  }
  function unqueue() { if (!want) return; want = null; tellFrame({ cancel: true }); }
  async function wantModel(d) {
    const id = String(d.id || ''), mine = want = { id, held: !!d.held || !!(want && want.held) };
    if (codeUp() && (!id || id === S.st.code_id)) return tellModel();
    const load = async () => {
      if (want !== mine) return;
      V.load = null;
      try {
        if (id && id !== S.st.code_id) {
          if (!models.some(m => m.id === id)) await loadModels();
          const m = models.find(x => x.id === id);
          if (!m) throw new Error('That model is not on your computer any more. Pick another one.');
          await post('/gw/code/model', { gguf: m.file }); loadModels(); await refreshStatus();
        }
      } catch (e) { unqueue(); renderLoad(); return toast(e.message, 'error'); }
      if (want === mine && !codeUp()) await startLoad('code', false);
      tellModel();
    };
    if (d.busy && codeUp()) askLoad('code', 'The agent is still working. Switching the model stops it.', load); else await load();
  }
  function openWs(u, dir) {
    if (!u || !canEmbed()) return;
    if (dir) store.set('code.ws.dir', dir);
    store.set('code.ws', u); setState('workspace');
  }
  // ---- chats: a project can hold many OpenCode chats; they all share the project's folder ----
  // Northstar remembers the open chat per project (code.chat.<base64url(folder)>) and reopens it.
  const segOf = () => { const d = wsDir(); return d ? b64url(d) : ''; };
  const chatOf = u => { const m = /\/session\/(ses_?[A-Za-z0-9]+)/.exec(u || ''); return m ? m[1] : null; };
  const chatUrl = id => { const base = wsUrl(); return base && id ? base + 'server/' + b64url(base.replace(/\/$/, '')) + '/session/' + id : null; };
  const chatTitle = c => c.title && !/^(New session|Child session) - \d{4}-/.test(c.title) ? c.title : 'New chat';
  let chats = null, chatEdit = null, chatDel = null, chatBusy = false;   // chats: the open project's, newest first
  const fetchChats = proj => req('/gw/code/chats?project=' + encodeURIComponent(proj)).then(d => d.chats || []);
  async function openProject(p) {
    if (!p || !canEmbed()) return;
    const seg = b64url(p.path); let id = store.get('code.chat.' + seg, null);
    if (!wsUp() && !await startWs()) return;
    try {
      const list = await fetchChats(p.name);
      if (!list.some(c => c.id === id)) id = list.length ? list[0].id : (await post('/gw/code/chats/new', { project: p.name })).id;
    } catch { /* workspace not up yet: the remembered chat, if any */ }
    // Never open OpenCode without a chat in this folder: its own new-chat page isn't tied to a project.
    if (!id) return toast('Code is still starting. Try again in a moment.', 'error');
    store.set('code.chat.' + seg, id);
    chats = null; openWs(chatUrl(id), p.path); refreshChats();
  }
  async function refreshChats() {
    const proj = wsProject();
    if (proj) { try { const l = await fetchChats(proj); if (wsProject() === proj) chats = l; } catch {} } else chats = null;
    renderChats();
  }
  function switchChat(id) {
    const seg = segOf(); if (!seg || !id) return;
    store.set('code.chat.' + seg, id); chatEdit = chatDel = null; closeChats();
    if (tab !== 'ws') setTab('ws');
    openWs(chatUrl(id)); renderChats();
  }
  // ---- loading screen over the workspace while OpenCode's page loads ----
  // Real progress only, from frame.js: connecting 0-6 %, OpenCode's files 6-88 % by bytes (sizes from the gate),
  // its start 88-96 % (each file the chat view fetches moves it a little), and 100 % once the message box is on screen.
  const LD = { on: false, pct: 0, heard: false, hideT: 0, slowT: 0, stuckT: 0 };
  const mb = b => (b / 1048576).toFixed(b < 10485760 ? 1 : 0);
  function wsLoadSet(pct, text) {
    LD.pct = Math.max(LD.pct, Math.min(100, pct));
    $('#wsLoadBar i').style.width = LD.pct.toFixed(1) + '%'; $('#wsLoadBar').setAttribute('aria-valuenow', Math.round(LD.pct));
    if (text) $('#wsLoadText').textContent = text;
    Sky.speed(LD.pct);
  }
  function wsLoadShow() {
    for (const t of ['hideT', 'slowT', 'stuckT']) clearTimeout(LD[t]);
    Object.assign(LD, { on: true, pct: 0, heard: false });
    const box = $('#wsLoad'); box.hidden = false; box.classList.remove('out');
    $('#wsLoadTitle').textContent = 'Opening ' + nameOf();
    wsLoadSet(2, 'Connecting to your computer'); Sky.start();
    LD.slowT = setTimeout(() => { if (LD.on && !LD.heard) $('#wsLoadText').textContent = 'Still connecting. Your computer is slow to answer.'; }, 20000);
  }
  function wsLoadHide() {
    if (!LD.on) return;
    LD.on = false; for (const t of ['slowT', 'stuckT']) clearTimeout(LD[t]);
    $('#wsLoad').classList.add('out');
    LD.hideT = setTimeout(() => { $('#wsLoad').hidden = true; $('#wsLoad').classList.remove('out'); Sky.stop(); }, 400);
  }
  function wsLoadMsg(d) {
    if (!LD.on) return;
    LD.heard = true;
    if (d.phase === 'ready') { wsLoadSet(100, 'Ready'); setTimeout(wsLoadHide, 250); return; }
    if (d.phase === 'start') return wsLoadSet(88 + 8 * (1 - Math.pow(.75, +d.more || 0)), 'Starting OpenCode');
    const t = +d.total || 0, g = Math.min(+d.got || 0, t);
    wsLoadSet(6 + (t ? 82 * g / t : 0), t ? `Downloading the workspace · ${mb(g)} of ${mb(t)} MB` : 'Downloading the workspace');
  }
  // OpenCode (through the gate's frame.js) says where it is; a chat opened or made inside it becomes the remembered one.
  addEventListener('message', e => {
    const d = e.data;
    if (frame && e.source === frame.contentWindow && e.origin + '/' === wsUrl() && d && d.northstar === 'oc-load') return wsLoadMsg(d);
    if (frame && e.source === frame.contentWindow && e.origin + '/' === wsUrl() && d && d.northstar === 'oc-model') return d.hello ? tellModel() : wantModel(d);
    if (!frame || e.source !== frame.contentWindow || e.origin + '/' !== wsUrl() || !d || d.northstar !== 'oc-loc' || typeof d.path !== 'string') return;
    const id = chatOf(d.path), seg = segOf();
    if (!id || !seg || current() === wsUrl() || chatOf(current()) === id) return;
    store.set('code.chat.' + seg, id);
    const u = chatUrl(id); store.set('code.ws', u); frameUrl = u; $('#wsNewTab').href = u;   // frameUrl too, so it isn't reloaded
    refreshChats();
  });
  const chatMenu = $('#wsChatMenu'), chatBtn = $('#wsChats');
  const closeChats = () => { popUp(chatBtn, chatMenu, false); chatEdit = chatDel = null; };
  function renderChats() {
    const proj = wsProject(), cur = chatOf(current()), c = chats && chats.find(x => x.id === cur);
    chatBtn.hidden = !proj;
    $('#wsChatName').textContent = c ? chatTitle(c) : 'Chats';
    chatBtn.title = c ? `Chat: ${chatTitle(c)} (switch, start, rename or delete chats)` : 'Chats in this project';
    if (chatMenu.hidden || !proj) return;
    const head = el('div', 'ws-menu-head'); head.innerHTML = `Chats in <b>${esc(proj)}</b> · they share its files`;
    const nb = el('button', 'occ-new'); nb.type = 'button'; nb.setAttribute('role', 'menuitem'); nb.innerHTML = IC.plus + '<span>New chat</span>'; nb.disabled = chatBusy;
    nb.onclick = newChat;
    const list = el('div', 'occ-list');
    // A background refresh (every 20 s, or when OpenCode moves) rebuilds the menu: keep what is being typed in a rename box.
    const was = chatMenu.querySelector('.occ-row form input[data-id]');
    const kept = was ? { id: was.dataset.id, v: was.value, a: was.selectionStart, b: was.selectionEnd, f: document.activeElement === was } : null;
    let refocus = null; const at = chatMenu.contains(document.activeElement) ? listItems(chatMenu).indexOf(document.activeElement) : null;   // the keyboard's place in it
    if (!chats) list.innerHTML = '<div class="occ-empty">Loading…</div>';
    else if (!chats.length) list.innerHTML = '<div class="occ-empty">No chats yet. New chat starts one.</div>';
    for (const x of chats || []) {
      const r = el('div', 'occ-row' + (x.id === cur ? ' cur' : '')), t = chatTitle(x);
      if (chatEdit === x.id) {
        r.innerHTML = '<form><input type="text" maxlength="100" autocomplete="off" spellcheck="false" aria-label="Chat name"><button class="btn solid" type="submit">Save</button></form>';
        const f = r.querySelector('form'), inp = f.querySelector('input');
        inp.dataset.id = x.id; inp.placeholder = 'Name this chat';
        if (kept && kept.id === x.id) { inp.value = kept.v; if (kept.f) refocus = () => { inp.focus(); inp.setSelectionRange(kept.a, kept.b); }; }
        else { inp.value = t === 'New chat' ? '' : t; refocus = () => { inp.focus(); inp.select(); }; }
        inp.onkeydown = e => { if (e.key === 'Escape') { e.preventDefault(); chatEdit = null; renderChats(); } };
        f.onsubmit = e => { e.preventDefault(); renameChat(x.id, inp.value); };
      } else if (chatDel === x.id) {
        r.innerHTML = `<div class="occ-confirm" role="alert"><span>Delete “${esc(t)}” for good? The project's files stay.</span><button class="btn danger solid" type="button" data-y>Delete chat</button><button class="btn" type="button" data-n>Cancel</button></div>`;
        r.querySelector('[data-y]').onclick = () => deleteChat(x.id);
        r.querySelector('[data-n]').onclick = () => { chatDel = null; renderChats(); };
        refocus = () => r.querySelector('[data-n]').focus();
      } else {
        r.innerHTML = `<button class="occ-open" type="button" role="menuitem"><b></b><small>${esc(x.id === cur ? 'open now · ' : '')}${esc(ago(x.updated || x.created))}</small></button><button class="icon-btn ren" type="button" role="menuitem">${IC.edit}</button><button class="icon-btn del" type="button" role="menuitem">${IC.trash}</button>`;
        r.querySelector('b').textContent = t;
        const ren = r.querySelector('.ren'), del = r.querySelector('.del');
        ren.title = 'Rename'; ren.setAttribute('aria-label', 'Rename ' + t); del.title = 'Delete'; del.setAttribute('aria-label', 'Delete ' + t);
        r.querySelector('.occ-open').onclick = () => x.id === cur ? closeChats() : switchChat(x.id);
        ren.onclick = () => { chatEdit = x.id; chatDel = null; renderChats(); };
        del.onclick = () => { chatDel = x.id; chatEdit = null; renderChats(); };
      }
      list.append(r);
    }
    chatMenu.replaceChildren(head, nb, list);
    if (refocus) refocus(); else if (at !== null) (listItems(chatMenu)[at] || nb).focus();
  }
  async function newChat() {
    const proj = wsProject(); if (!proj || chatBusy) return;
    chatBusy = true; renderChats();
    try { const r = await post('/gw/code/chats/new', { project: proj }); chats = null; switchChat(r.id); refreshChats(); }
    catch (e) { toast(e.message, 'error'); }
    finally { chatBusy = false; renderChats(); }
  }
  async function renameChat(id, title) {
    const proj = wsProject(); title = title.trim(); if (!proj) return;
    if (!title) { chatEdit = null; renderChats(); return; }
    try { await post('/gw/code/chats/rename', { project: proj, id, title }); chatEdit = null; const c = chats && chats.find(x => x.id === id); if (c) c.title = title; renderChats(); refreshChats(); }
    catch (e) { toast(e.message, 'error'); }
  }
  async function deleteChat(id) {
    const proj = wsProject(); if (!proj) return;
    const wasCur = chatOf(current()) === id;
    try {
      await post('/gw/code/chats/delete', { project: proj, id });
      chatDel = null; chats = (chats || []).filter(x => x.id !== id);
      toast('Chat deleted. The files are still in the project.', 'ok', 2600);
      if (wasCur) {
        // Pick the next chat from the desktop's own list: the menu's copy can be a moment old or still loading,
        // and an empty copy used to start a needless new chat (seen in code_chats_e2e, 1 run in 10).
        let left = chats;
        try { left = (await fetchChats(proj)).filter(x => x.id !== id); if (wsProject() === proj) chats = left; } catch {}
        if (wsProject() !== proj) return;
        if (left.length) switchChat(left[0].id); else await newChat();
      }
      refreshChats();
    } catch (e) { toast(e.message, 'error', 5000); }
  }
  chatBtn.onclick = e => {
    e.stopPropagation();
    if (!chatMenu.hidden) { closeChats(); return; }
    closeMenu(); popUp(chatBtn, chatMenu, true); renderChats(); refreshChats(); if (!e.detail) enterList(chatMenu);   // no detail: with the keyboard
  };
  chatMenu.addEventListener('click', e => e.stopPropagation());   // rows re-render under the click; keep the menu open
  document.addEventListener('click', () => { if (!chatMenu.hidden && !press.path.includes(chatMenu)) closeChats(); });
  addEventListener('blur', () => { if (!chatMenu.hidden && !chatEdit && !chatDel) closeChats(); });   // a click into OpenCode's frame
  // Titles change once the agent names a new chat; keep the bar's label fresh while the workspace is in view.
  setInterval(() => { if (state === 'workspace' && V.view === 'code' && !document.hidden && wsProject()) refreshChats(); }, 20000);
  // The gate in front of OpenCode answers these itself, never with a browser password prompt.
  const gate = (p, opts = {}) => fetch(wsUrl() + '__northstar/' + p, { credentials: 'include', cache: 'no-store', ...opts });
  async function probe(cb) {
    if (!wsUrl()) return;
    const n = ++probeN; let ok = false;
    try { ok = (await gate('check')).status === 204; } catch {}
    if (n !== probeN) return;
    authed = ok; cb(ok);
  }
  function showAuth(on, err) {
    const card = $('#wsAuth'), was = !card.hidden;
    card.hidden = !on;
    if (err !== undefined || !was) { $('#wsAuthErr').hidden = !err; $('#wsAuthErr').textContent = err || ''; }   // a background re-check keeps the last error
    if (on && !was && !matchMedia('(pointer: coarse)').matches) setTimeout(() => ($('#wsUser').value ? $('#wsPass') : $('#wsUser')).focus(), 50);
  }
  function checkAuth() { probe(ok => { if (ok) { showAuth(false); ensureFrame(); } else showAuth(true); }); }
  // A load that ends on the gate's locked page (sign-in ran out) brings the card back.
  // The loading screen leaves when frame.js says ready; a page without it (the locked page, an error) ends it here
  // (after a moment: on a busy PC the frame's load can arrive before frame.js's first message),
  // and so does a page that never says ready.
  function frameLoaded() {
    if (!frameUrl || frameUrl === wsUrl()) return;
    if (!LD.heard) LD.stuckT = setTimeout(() => { if (!LD.heard) wsLoadHide(); }, 1500); else LD.stuckT = setTimeout(wsLoadHide, 12000);
    probe(ok => { if (!ok && frame) { frameUrl = null; frame.src = 'about:blank'; wsLoadHide(); showAuth(true); } });
  }
  async function signIn(e) {
    e.preventDefault();
    const btn = $('#wsSignIn'); if (btn.disabled) return;
    btn.disabled = true; btn.textContent = 'Signing in…';
    let err = null;
    try {
      const r = await gate('signin', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ username: $('#wsUser').value.trim(), password: $('#wsPass').value }) });
      if (r.status !== 204) { const d = await r.json().catch(() => ({})); err = d.error || "Couldn't sign in."; }
    } catch { err = "Couldn't reach the workspace."; }
    btn.disabled = false; btn.textContent = 'Sign in';
    if (err) { showAuth(true, err); $('#wsPass').select(); return; }
    probeN++;   // a sign-in check sent before this sign-in must not answer "signed out" after it
    authed = true; $('#wsPass').value = ''; showAuth(false); ensureFrame();
  }
  function reload() { if (!frame) return ensureFrame(); if (!authed) return checkAuth(); showAuth(false); frameUrl = current(); frame.src = frameUrl; wsLoadShow(); }
  // Why Code can't be used here: '' = it can, its wall isn't complete (the gateway's words), or it isn't installed.
  const whyOff = () => Install.wait('code') || (S.st && S.st.code_wall) || (isInstalled() ? '' : NOT_ADDED);
  const NOT_ADDED = 'Code isn\'t added yet. It lets your model write and run code in projects.';
  let offShown = '';
  function sync() { if (state === 'workspace') { if (!canEmbed()) setState('launcher'); else ensureFrame(); } else if (state && whyOff() !== offShown) render(); tellModel(); }
  async function load() {
    if (!state) setState('launcher');   // Code always opens on the Projects page
    try { data = await req('/gw/code/projects'); } catch { data = data || { root: 'C:\\Northstar\\Code', port: 8443, localPort: 4097, projects: [] }; }
    render(); sync(); loadModels();
  }
  function render() {
    const u = wsUrl(), note = $('#codeNote');
    note.hidden = true;
    if ((offShown = whyOff())) { note.hidden = false; note.innerHTML = IC.info + `<span>${esc(offShown)}</span>`;
      if (offShown === NOT_ADDED) { const b = el('button', 'btn', 'Add it' + Install.size('code')); b.type = 'button'; b.onclick = async () => { b.disabled = true; await Install.act('code', 'add'); render(); }; note.append(b); } }
    else if (!u) { note.hidden = false; note.innerHTML = IC.info + `<span>The workspace opens at this computer (http://127.0.0.1:1240) or from ${esc(BRAND.appName)}'s tailnet address.${tailnet() ? ` <a href="${esc(tailnet())}">Open ${esc(tailnet().replace(/^https:\/\/|\/$/g, ''))}</a>` : ''}</span>`; }
    const root = (data && data.root) || 'C:\\Northstar\\Code';
    for (const k of ['#codeRoot', '#tipRoot']) { const e = $(k); e.textContent = ''; root.split('\\').forEach((p, i, a) => { e.append(p + (i < a.length - 1 ? '\\' : '')); if (i < a.length - 1) e.append(document.createElement('wbr')); }); }
    const grid = $('#projGrid'); grid.innerHTML = '';
    if (data && !(data.projects || []).length) grid.innerHTML = '<div class="pane-empty"><b>No projects yet</b>New project makes the first one.</div>';
    for (const p of (data && data.projects) || []) {
      const a = el('a', 'proj'); const pu = projUrl(p); if (pu) { a.href = pu; a.target = '_blank'; a.rel = 'noopener'; }
      // A plain click opens it in the embedded workspace; Ctrl/middle-click still gets a new tab.
      if (canEmbed()) a.onclick = e => { if (pu && (e.ctrlKey || e.metaKey || e.shiftKey || e.button)) return; e.preventDefault(); openProject(p); };
      else a.onclick = e => { e.preventDefault(); if (offShown) toast(offShown, 'error'); else copyText(p.path); };
      a.innerHTML = `<span class="ic">${IC.folder}</span><div><b>${esc(p.name)}</b><small>${p.git ? '<span>git</span>·' : ''}<span>${esc(fmtDate(p.modified))}</span></small></div>`;
      a.title = p.path;
      grid.append(a);
    }
  }
  // ---- new project: empty, from files/folder, or from GitHub ----
  const ROOT0 = 'C:\\Northstar\\Code';
  let pickFor = null, picked = [];   // pickFor: 'sheet' | 'ws'
  const canDir = 'webkitdirectory' in document.createElement('input');
  if (!canDir) document.body.classList.add('no-dir');
  function newProject() {
    const root = (data && data.root) || ROOT0;
    const inp = $('#projName'), go = $('#projCreate'), gh = $('#projGh'), err = $('#projErr');
    let kind = 'empty'; picked = [];
    inp.value = ''; gh.value = ''; err.hidden = true; $('#projFilesInfo').textContent = 'nothing chosen';
    const sync = () => {
      for (const b of $$('#projKind button')) b.setAttribute('aria-pressed', b.dataset.kind === kind);
      $('#projGhField').hidden = kind !== 'github'; $('#projFilesField').hidden = kind !== 'files';
      inp.placeholder = kind === 'github' ? 'defaults to the repo name' : 'my-app';
      $('#projPath').textContent = root + '\\' + (inp.value.trim() || (kind === 'github' ? repoOf(gh.value) : ''));
      go.textContent = kind === 'github' ? 'Import repository' : kind === 'files' ? 'Create and upload' : 'Create project';
      go.disabled = kind === 'github' ? !repoOf(gh.value) : kind === 'files' ? !(inp.value.trim() && picked.length) : !inp.value.trim();
    };
    for (const b of $$('#projKind button')) b.onclick = () => { kind = b.dataset.kind; err.hidden = true; sync(); (kind === 'github' ? gh : inp).focus(); };
    for (const b of $$('#projFilesField [data-pick]')) b.onclick = () => pick('sheet', b.dataset.pick);
    inp.oninput = sync; gh.oninput = sync;
    const enter = e => { if (e.key === 'Enter' && !go.disabled) go.click(); };
    inp.onkeydown = enter; gh.onkeydown = enter;
    newProject.picked = list => {   // files chosen in the sheet
      picked = list; const n = list.length, bytes = list.reduce((s, x) => s + x.file.size, 0);
      $('#projFilesInfo').textContent = n ? `${n} file${n === 1 ? '' : 's'} · ${fmtBytes(bytes)}` : 'nothing chosen';
      if (!inp.value.trim() && list.top) inp.value = list.top;
      sync();
    };
    go.onclick = async () => {
      go.disabled = true; err.hidden = true;
      const label = go.textContent;
      try {
        if (kind === 'github') {
          const r = await post('/gw/code/import', { url: gh.value, name: inp.value });
          const done = await waitTask(r.task, s => { go.textContent = 'Importing: ' + s + '…'; });
          $('#projSheet').close(); toast(`Imported ${done.repo} into ${done.name}`, 'ok', 3200);
          await load(); openProject(done);
          return;
        }
        const r = await post('/gw/code/new', { name: inp.value });
        if (kind === 'files') {
          await uploadAll(r.name, picked, (pct, i, n) => { go.textContent = `Uploading ${i} of ${n} · ${pct}%`; });
        }
        $('#projSheet').close(); toast(kind === 'files' ? `Created ${r.name} with ${picked.length} file${picked.length === 1 ? '' : 's'}` : `Created ${r.path}`, 'ok', 2600);
        await load(); openProject(r);
      } catch (e) { err.hidden = false; err.innerHTML = IC.info + `<span>${esc(e.message)}</span>`; go.disabled = false; }
      finally { if (go.textContent !== label && err.hidden === false) go.textContent = label; }
    };
    sync();
    $('#projSheet').showModal(); setTimeout(() => inp.focus(), 50);
  }
  // owner/repo from what was typed (the gateway does the real parsing)
  function repoOf(s) {
    const m = String(s || '').trim().replace(/[?#].*$/, '').replace(/^(https?:\/\/)?(www\.)?github\.com\//i, '').match(/^([\w-]+)\/([\w.-]+?)(?:\.git)?(?:\/tree\/.+)?\/?$/);
    return m ? m[2] : '';
  }
  const fmtBytes = n => n < 1024 ? n + ' B' : n < 1048576 ? (n / 1024).toFixed(0) + ' KB' : n < 1073741824 ? (n / 1048576).toFixed(1) + ' MB' : (n / 1073741824).toFixed(2) + ' GB';
  async function waitTask(id, onStage) {
    for (;;) {
      await new Promise(r => setTimeout(r, 900));
      const t = await req('/gw/task/' + encodeURIComponent(id));
      if (t.status === 'done') return t.entry;
      if (t.status === 'failed') throw new Error(t.error || 'The import failed.');
      if (onStage && t.stage) onStage(t.stage);
    }
  }

  // ---- uploads ----
  const UP_MAX = 2 * 1073741824;
  const SKIP = /(^|\/)(node_modules|\.DS_Store|Thumbs\.db|desktop\.ini)(\/|$)/i;
  // Picked or dropped files -> [{file, path}] (path relative, '/' separated). Folder picks keep the folder name;
  // list.top is that folder's name (used as the new project's name).
  function fromInput(files, stripTop) {
    const list = [];
    for (const f of files) {
      let p = f.webkitRelativePath || f.name;
      if (SKIP.test(p)) continue;
      list.push({ file: f, path: p });
    }
    const top = list.length && list[0].path.includes('/') ? list[0].path.split('/')[0] : '';
    if (top && list.every(x => x.path.startsWith(top + '/'))) { list.top = top; if (stripTop) for (const x of list) x.path = x.path.slice(top.length + 1); }
    return list;
  }
  async function fromDrop(dt) {
    const out = [], entries = [...(dt.items || [])].map(i => i.webkitGetAsEntry && i.webkitGetAsEntry()).filter(Boolean);
    if (!entries.length) { for (const f of dt.files || []) out.push({ file: f, path: f.name }); return out; }
    const walk = async (e, pre) => {
      const p = pre + e.name;
      if (SKIP.test(p)) return;
      if (e.isFile) { out.push({ file: await new Promise((res, rej) => e.file(res, rej)), path: p }); return; }
      const rd = e.createReader();
      for (;;) { const batch = await new Promise((res, rej) => rd.readEntries(res, rej)); if (!batch.length) break; for (const c of batch) await walk(c, p + '/'); }
    };
    for (const e of entries) await walk(e, '');
    return out;
  }
  function putFile(project, item, onProgress) {
    return new Promise((resolve, reject) => {
      const x = new XMLHttpRequest();
      x.open('POST', `/gw/code/upload?project=${encodeURIComponent(project)}&path=${encodeURIComponent(item.path)}`);
      x.upload.onprogress = e => onProgress(e.loaded);
      x.onload = () => { let d = null; try { d = JSON.parse(x.responseText); } catch {} if (x.status >= 200 && x.status < 300) resolve(d); else reject(new Error((d && d.error) || `Upload failed (HTTP ${x.status})`)); };
      x.onerror = () => reject(new Error('Upload failed: the connection dropped.'));
      x.send(item.file);
    });
  }
  // Three files at a time; progress is by bytes.
  async function uploadAll(project, list, onProgress) {
    const big = list.find(x => x.file.size > UP_MAX);
    if (big) throw new Error(`${big.path} is over 2 GB.`);
    const total = list.reduce((s, x) => s + x.file.size, 0) || 1;
    const sent = new Array(list.length).fill(0);
    let next = 0, done = 0;
    const tell = () => onProgress(Math.min(100, Math.round(sent.reduce((a, b) => a + b, 0) / total * 100)), done, list.length);
    const worker = async () => {
      while (next < list.length) {
        const i = next++;
        await putFile(project, list[i], n => { sent[i] = n; tell(); });
        sent[i] = list[i].file.size; done++; tell();
      }
    };
    tell();
    await Promise.all([worker(), worker(), worker()].slice(0, Math.max(1, Math.min(3, list.length))));
  }
  // The project open in the workspace, when it's one of the project folders under the Code folder.
  function wsProject() {
    const p = current() !== wsUrl() && wsDir(); if (!p) return null;
    const root = ((data && data.root) || ROOT0).toLowerCase() + '\\';
    if (!p.toLowerCase().startsWith(root)) return null;
    const rest = p.slice(root.length).replace(/[\\/]+$/, '');
    return rest && !/[\\/]/.test(rest) ? rest : null;
  }
  let upBusy = false;
  async function uploadToWs(list) {
    const proj = wsProject();
    if (!proj) { toast('Open one of your projects first (Projects), then upload into it.', 'info', 3600); return; }
    if (!list.length) return;
    if (upBusy) { toast('An upload is already running.', 'info'); return; }
    upBusy = true;
    const txt = $('#wsUpText'), bar = $('#wsProgress');
    txt.hidden = false; bar.hidden = false;
    try {
      await uploadAll(proj, list, (pct, i, n) => { txt.textContent = `${i}/${n} · ${pct}%`; bar.firstElementChild.style.width = pct + '%'; });
      toast(`Uploaded ${list.length} file${list.length === 1 ? '' : 's'} into ${proj}`, 'ok', 2800);
    } catch (e) { toast(e.message, 'error', 5000); }
    finally { upBusy = false; txt.hidden = true; bar.hidden = true; bar.firstElementChild.style.width = '0'; }
  }
  function pick(who, what) {
    pickFor = who;
    const inp = what === 'dir' ? $('#upDir') : $('#upFiles');
    inp.value = ''; inp.click();
  }
  for (const id of ['#upFiles', '#upDir']) {
    $(id).addEventListener('change', e => {
      const list = fromInput(e.target.files, pickFor === 'sheet');
      if (pickFor === 'sheet') newProject.picked && newProject.picked(list);
      else uploadToWs(list);
    });
  }
  const menu = $('#wsUpMenu'), upBtn = $('#wsUpload');
  const closeMenu = () => popUp(upBtn, menu, false);
  upBtn.onclick = e => {
    e.stopPropagation();
    if (!menu.hidden) { closeMenu(); return; }
    closeChats();
    const proj = wsProject();
    $('#wsUpInto').textContent = proj ? 'Into ' + proj : 'Open a project first';
    for (const b of menu.querySelectorAll('button')) b.disabled = !proj;
    popUp(upBtn, menu, true); if (!e.detail) enterList(menu);
  };
  for (const b of menu.querySelectorAll('[data-pick]')) b.onclick = () => { closeMenu(); pick('ws', b.dataset.pick); };
  document.addEventListener('click', e => { if (!menu.hidden && !e.target.closest('.ws-menu-wrap')) closeMenu(); });
  // Drag files or folders onto the workspace bar.
  const bar = $('.ws-bar'), drop = $('#wsDrop');
  let dragN = 0;
  const hasFiles = e => [...(e.dataTransfer && e.dataTransfer.types || [])].includes('Files');
  bar.addEventListener('dragenter', e => { if (!hasFiles(e)) return; e.preventDefault(); dragN++; $('#wsDropInto').textContent = wsProject() || 'a project (open one first)'; drop.hidden = false; });
  bar.addEventListener('dragover', e => { if (hasFiles(e)) { e.preventDefault(); e.dataTransfer.dropEffect = 'copy'; } });
  bar.addEventListener('dragleave', () => { if (--dragN <= 0) { dragN = 0; drop.hidden = true; } });
  bar.addEventListener('drop', async e => {
    if (!hasFiles(e)) return;
    e.preventDefault(); dragN = 0; drop.hidden = true;
    try { uploadToWs(await fromDrop(e.dataTransfer)); } catch (er) { toast('Could not read the dropped files: ' + er.message, 'error'); }
  });

  // ---- coding model ----
  async function loadModels() {
    const row = $('#codeModelRow'), sel = $('#codeModel');
    let d; try { d = await req('/gw/code/models'); } catch { row.hidden = true; return; }
    models = d.models || []; sel.innerHTML = '';
    for (const m of models) {
      const o = el('option'); o.value = m.file;
      o.textContent = `${m.file === d.chat ? d.chat_name : m.name} · ${(m.bytes / 1073741824).toFixed(1)} GB${m.file === d.chat ? ' · same as Chat' : ''}`;
      o.selected = m.file === d.current; sel.append(o);
    }
    row.hidden = !sel.options.length;
  }
  $('#codeModel').addEventListener('change', async e => {
    try { const r = await post('/gw/code/model', { gguf: e.target.value }); toast(`Coding model: ${r.current_name}. Takes effect next time Code loads.`, 'ok', 3600); }
    catch (er) { toast(er.message, 'error'); }
    loadModels(); pollStatusSoon();
  });

  // ---- Workspace · Artifacts · Preview · Settings ----
  // The agent writes into the open project's folder on the desktop; these tabs show, preview and fetch those
  // files from any device, and Settings manages every project folder. Files are served by /gw/code/raw with a
  // sandbox CSP, so a page the model wrote can't reach Northstar or its API.
  const ICF = {
    file: svg('<path d="M14 3.5H7a2 2 0 00-2 2v13a2 2 0 002 2h10a2 2 0 002-2V8.5z"/><path d="M14 3.5v5h5"/>'),
    html: svg('<path d="M8 8l-4 4 4 4M16 8l4 4-4 4M13.5 5l-3 14"/>'),
    img: IC.image, media: IC.video, audio: IC.music,
    chev: svg('<path d="M6 9l6 6 6-6"/>')
  };
  const ext = p => (p.match(/\.([^./]+)$/) || [, ''])[1].toLowerCase();
  const KINDS = {
    html: ['html', 'htm', 'svg'], img: ['png', 'jpg', 'jpeg', 'gif', 'webp', 'avif', 'bmp', 'ico'], video: ['mp4', 'webm', 'mov'],
    audio: ['mp3', 'wav', 'ogg', 'opus', 'flac', 'm4a'], pdf: ['pdf'], md: ['md', 'markdown'],
    text: ['txt', 'log', 'csv', 'tsv', 'json', 'js', 'mjs', 'ts', 'tsx', 'jsx', 'css', 'py', 'ps1', 'sh', 'bat', 'c', 'h', 'cpp', 'cs', 'java', 'go', 'rs', 'rb', 'php', 'sql', 'xml', 'yml', 'yaml', 'toml', 'ini', 'env', 'gitignore']
  };
  const kindOf = p => { const e = ext(p) || p.split('/').pop().toLowerCase(); for (const k in KINDS) if (KINDS[k].includes(e)) return k; return null; };
  const rawUrl = (proj, p, dl) => `/gw/code/raw/${window.NorthstarSignIn ? window.NorthstarSignIn.raw() : ''}${encodeURIComponent(proj)}/${p.split('/').map(encodeURIComponent).join('/')}${dl ? '?download=1' : ''}`;
  const zipUrl = names => '/gw/code/zip?projects=' + encodeURIComponent(names.join('|'));
  const ago = ms => { const s = (Date.now() - ms) / 1000; return s < 60 ? 'just now' : s < 3600 ? Math.floor(s / 60) + ' min ago' : s < 86400 ? Math.floor(s / 3600) + ' h ago' : fmtDate(ms); };

  let tab = 'ws', art = null, artTimer = null, seen = {}, shut = new Set(), prevPath = null;
  function setTab(t) {
    tab = t; $('#codeWs').dataset.tab = t;
    pickTab('#wsTabs', b => b.dataset.tab === t);
    $('#wsArt').hidden = t !== 'art'; $('#wsPrev').hidden = t !== 'prev'; $('#wsSet').hidden = t !== 'set';
    clearInterval(artTimer); artTimer = null;
    if (t === 'art' || t === 'prev') { loadArt(); artTimer = setInterval(() => { if (!document.hidden && V.view === 'code' && state === 'workspace') loadArt(true); }, 4000); }
    if (t === 'set') loadSet();
  }
  for (const b of $$('#wsTabs button')) b.onclick = () => setTab(b.dataset.tab);

  // Artifacts: the open project's files, as a tree (folders first), newest files marked.
  async function loadArt(quiet) {
    const proj = wsProject();
    if (!proj) { art = null; renderArt(); renderPrevList(); return; }
    let d; try { d = await req('/gw/code/tree?project=' + encodeURIComponent(proj)); } catch (e) { if (!quiet) toast(e.message, 'error'); return; }
    if (wsProject() !== proj) return;
    const sig = d.files.map(f => f.p + f.m).join('|');
    if (quiet && art && art.sig === sig) return;
    d.sig = sig; art = d;
    if (!seen[proj]) seen[proj] = Date.now();
    renderArt(); renderPrevList();
    if (tab === 'prev' && !prevPath) pickDefault();
  }
  function renderArt() {
    const list = $('#artList'), proj = wsProject();
    $('#wsArtCount').textContent = art && art.count ? art.count : '';
    $('#artZip').disabled = !art || !art.count;
    if (!proj) { $('#artTitle').textContent = 'Artifacts'; $('#artMeta').textContent = ''; list.innerHTML = `<div class="pane-empty"><b>No project open</b>Open a project from the Projects list, or start one with New project. Files the agent makes there show up here.</div>`; return; }
    $('#artTitle').textContent = proj;
    if (!art) { list.innerHTML = ''; return; }
    $('#artMeta').textContent = `${art.count} file${art.count === 1 ? '' : 's'} · ${fmtBytes(art.bytes)}${art.last ? ' · changed ' + ago(art.last) : ''}`;
    if (!art.count) { list.innerHTML = `<div class="pane-empty"><b>Nothing here yet</b>Ask the agent to build something. Every file it writes in <code>${esc(proj)}</code> appears here as it lands.</div>`; return; }
    // Build a tree from the paths.
    const root = { dirs: {}, files: [] };
    for (const f of art.files) {
      const parts = f.p.split('/'); let n = root;
      for (let i = 0; i < parts.length - 1; i++) { n = n.dirs[parts[i]] || (n.dirs[parts[i]] = { dirs: {}, files: [], path: parts.slice(0, i + 1).join('/') }); }
      n.files.push(f);
    }
    const frag = document.createDocumentFragment(), fresh = seen[proj] || 0;
    const walk = (n, depth) => {
      for (const name of Object.keys(n.dirs).sort((a, b) => a.localeCompare(b))) {
        const d = n.dirs[name], r = el('div', 'art-row dir' + (shut.has(proj + '/' + d.path) ? ' shut' : ''));
        r.style.setProperty('--d', depth);
        r.innerHTML = `<span class="ic">${ICF.chev}</span><span class="nm">${esc(name)}</span>`;
        r.onclick = () => { const k = proj + '/' + d.path; shut.has(k) ? shut.delete(k) : shut.add(k); renderArt(); };
        frag.append(r);
        if (!shut.has(proj + '/' + d.path)) walk(d, depth + 1);
      }
      for (const f of n.files.sort((a, b) => a.p.localeCompare(b.p))) {
        const k = kindOf(f.p), r = el('div', 'art-row' + (f.p === prevPath ? ' sel' : ''));
        r.style.setProperty('--d', depth);
        const ic = k === 'html' ? ICF.html : k === 'img' ? ICF.img : k === 'video' ? ICF.media : k === 'audio' ? ICF.audio : ICF.file;
        r.innerHTML = `<span class="ic">${ic}</span><span class="nm"></span>${f.m > fresh ? '<span class="new">new</span>' : ''}<span class="mt">${esc(fmtBytes(f.s))} · ${esc(ago(f.m))}</span><a class="dl" title="Download" aria-label="Download ${esc(f.p)}">${IC.download}</a>`;
        r.querySelector('.nm').textContent = f.p.split('/').pop(); r.title = f.p;
        const a = r.querySelector('.dl'); a.href = rawUrl(proj, f.p, true); a.onclick = e => e.stopPropagation();
        r.onclick = () => { if (!leaveEdit()) return setTab('prev'); prevPath = f.p; setTab('prev'); showPrev(); };
        frag.append(r);
      }
    };
    walk(root, 0);
    if (art.truncated) { const m = el('div', 'art-more', `Showing the newest ${art.files.length} of ${art.count} files. Download all to get everything.`); frag.append(m); }
    list.replaceChildren(frag);
  }
  $('#artRefresh').onclick = () => loadArt();
  $('#artZip').onclick = () => { const p = wsProject(); if (p) location.href = zipUrl([p]); };

  // Preview: viewable files in a picker; HTML runs in a locked iframe.
  function previewable() { return art ? art.files.filter(f => kindOf(f.p)).map(f => f.p).sort((a, b) => a.localeCompare(b)) : []; }
  function pickDefault() {
    const list = previewable(); if (!list.length) return showPrev();
    prevPath = list.find(p => /(^|\/)index\.html?$/i.test(p)) || list.find(p => kindOf(p) === 'html') || art.files.find(f => kindOf(f.p)).p;
    renderPrevList(); showPrev();
  }
  function renderPrevList() {
    const sel = $('#prevFile'), list = previewable();
    sel.innerHTML = '';
    if (!list.length) { const o = el('option', null, art ? 'No previewable files yet' : 'Open a project first'); sel.append(o); sel.disabled = true; }
    else {
      sel.disabled = false;
      for (const p of list) { const o = el('option', null, p); o.value = p; o.selected = p === prevPath; sel.append(o); }
      if (prevPath && !list.includes(prevPath)) { const o = el('option', null, prevPath + ' (gone)'); o.value = prevPath; o.selected = true; sel.prepend(o); }
    }
    if (tab === 'prev' && !$('#prevBody').firstChild) showPrev();
  }
  $('#prevFile').onchange = e => { if (!leaveEdit()) { e.target.value = prevPath; return; } prevPath = e.target.value; showPrev(); };
  $('#prevReload').onclick = () => { if (tab === 'prev' && leaveEdit()) { loadArt(true); showPrev(true); } };
  // Edit: any Markdown or text file, in place (POST /gw/code/save). The save is refused if the file changed since it
  // was opened here (the agent may be writing it), so neither side silently loses work.
  let editing = null;   // { key, box, saved }
  const editDirty = () => !!editing && editing.box.value !== editing.saved;
  function leaveEdit() {
    if (editDirty()) { toast('Save or cancel your edit first.', 'error'); return false; }
    if (editing) { editing = null; prevShown = null; }   // shows the file again on the next showPrev
    return true;
  }
  $('#prevEdit').onclick = async () => {
    const proj = wsProject(), p = prevPath, key = proj + '/' + p;
    if (!proj || !p || editing) return;
    await loadArt(true);
    const f = art && art.files.find(x => x.p === p);
    if (!f) { toast('That file is gone. Refresh Artifacts.', 'error'); return; }
    let t; try { const r = await fetch(rawUrl(proj, p) + '?t=' + Date.now(), { cache: 'no-store' }); if (!r.ok) throw new Error('HTTP ' + r.status); t = await r.text(); }
    catch (e) { toast("Couldn't open it: " + e.message, 'error'); return; }
    if (wsProject() !== proj || prevPath !== p) return;
    const wrap = el('div', 'prev-editor'), box = el('textarea', 'prev-edit'), bar = el('div', 'prev-edit-bar');
    box.value = t; box.spellcheck = false; box.setAttribute('aria-label', 'Edit ' + p);
    const note = el('small', null, 'Editing ' + p), cancel = el('button', 'btn', 'Cancel'), save = el('button', 'btn primary', 'Save');
    cancel.type = save.type = 'button'; save.disabled = true;
    bar.append(note, cancel, save); wrap.append(box, bar);
    editing = { key, box, saved: t, m: f.m };
    box.oninput = () => { save.disabled = !editDirty(); };
    cancel.onclick = () => { editing = null; showPrev(true); };
    save.onclick = async () => {
      save.disabled = true;
      try {
        const r = await post('/gw/code/save', { project: proj, path: p, text: box.value, m: editing.m });
        editing.saved = box.value; editing.m = r.m; note.textContent = 'Saved.';
        loadArt(true);
      } catch (e) { toast(e.message, 'error'); save.disabled = !editDirty(); }
    };
    $('#prevBody').replaceChildren(wrap); box.focus();
  };
  let prevShown = null;
  async function showPrev(force) {
    const body = $('#prevBody'), proj = wsProject(), p = prevPath;
    const open = $('#prevOpen'), dl = $('#prevDl');
    const off = !proj || !p;
    if (editing && editing.key === proj + '/' + p && !force) return;   // keep the editor open while Artifacts refreshes
    editing = null;
    $('#prevEdit').hidden = off || !['md', 'text'].includes(kindOf(p));
    for (const a of [open, dl]) a.toggleAttribute('aria-disabled', off);
    if (off) { prevShown = null; body.innerHTML = `<div class="pane-empty"><b>Nothing to preview</b>${proj ? 'When the agent makes an HTML page, an image, a PDF or a text file, pick it here or click it in Artifacts.' : 'Open a project first.'}</div>`; return; }
    const url = rawUrl(proj, p), key = proj + '/' + p;
    open.href = url; dl.href = rawUrl(proj, p, true);
    if (!force && prevShown === key) return;
    prevShown = key;
    const bust = url + (url.includes('?') ? '&' : '?') + 't=' + Date.now();
    const k = kindOf(p);
    if (k === 'html' || k === 'pdf') {
      const f = document.createElement('iframe');
      f.title = 'Preview of ' + p;
      if (k === 'html') f.setAttribute('sandbox', 'allow-scripts allow-forms allow-modals allow-popups allow-downloads'); else f.className = 'pdf';
      f.src = bust; body.replaceChildren(f); return;
    }
    if (k === 'img' || k === 'video' || k === 'audio') {
      const w = el('div', 'prev-media'), m = document.createElement(k === 'img' ? 'img' : k);
      m.src = bust; if (k !== 'img') { m.controls = true; m.preload = 'metadata'; m.playsInline = true; } else m.alt = p;
      w.append(m); body.replaceChildren(w); return;
    }
    if (k === 'md' || k === 'text') {
      try {
        const r = await fetch(bust, { cache: 'no-store' });
        if (!r.ok) throw new Error('HTTP ' + r.status);
        const len = +r.headers.get('content-length') || 0;
        if (len > 2 * 1048576) { body.innerHTML = `<div class="pane-empty"><b>Too big to show here</b>${esc(fmtBytes(len))}. Download it instead.</div>`; return; }
        const t = await r.text();
        if (prevShown !== key) return;
        if (k === 'md') { const d = el('div', 'prev-md md'); d.innerHTML = md(t); body.replaceChildren(d); }
        else { const pre = el('pre', 'prev-text'); pre.textContent = t; body.replaceChildren(pre); }
      } catch (e) { body.innerHTML = `<div class="pane-empty"><b>Couldn't load it</b>${esc(e.message)}</div>`; }
      return;
    }
    body.innerHTML = `<div class="pane-empty"><b>No preview for this type</b>Download it to open it on this device.</div>`;
  }

  // Settings: every project folder, with sessions; download or delete several at once.
  let all = null; const picked2 = new Set();
  // ---- what the agent may do (/gw/code/settings): saved on the desktop, used from OpenCode's next start ----
  let ag = null, agDirty = false;
  function renderAgent() {
    if (!ag) return;
    $('#agWebsearch').checked = ag.websearch; $('#agWebfetch').checked = ag.webfetch; $('#agFetchFree').checked = ag.webfetch_ask === false; $('#agFetchFreeRow').hidden = !ag.webfetch; $('#agBash').checked = ag.bash === 'allow'; $('#agExplain').checked = ag.explain !== false; $('#agNoFence').checked = ag.fence === false;
    $('#agHabits').checked = ag.habits !== false; $('#agBigJobs').checked = ag.bigjobs !== false; $('#agLoop').checked = ag.loopguard !== false; $('#agFresh').checked = ag.freshsummary !== false;
    $('#agLoopReads').value = ag.loop_reads || 3; $('#agLoopCompactions').value = ag.loop_compactions || 3; $('#agLoopLimits').hidden = ag.loopguard === false;
    $('#agMcpShare').value = ag.mcp_share ?? 5;
    $('#agAboutPc').checked = ag.aboutpc !== false; $('#agPastChats').checked = ag.pastchats !== false; $('#agStudio').checked = ag.studio !== false;
    // The wall: with the agent user set up (tools\setup-agent-user.ps1) Windows keeps the agent in the Code folder.
    const wall = !!ag.sandbox, open = ag.fence === false;
    $('#agNoFenceTitle').textContent = wall ? 'Let the agent work outside the Code folder' : 'Let file tools work outside the project';
    $('#agNoFenceNote').textContent = wall
      ? 'Dangerous. The agent runs as you instead of its own walled-off Windows user, so it can read, change or delete anything you can.'
      : "Dangerous. The agent's file tools can read and edit files anywhere on this computer. Off keeps the file tools in the project folder, but a shell command you approve can still reach other folders: read each one first.";
    $('#agAdminRow').hidden = !wall; $('#agAdmin').checked = !!ag.admin; $('#agAdmin').disabled = !open;
    // Northstar itself without admin rights (the default install, tools\setup-no-admin.ps1): it has none to hand on.
    $('#agAdminNote').textContent = ag.gwadmin === false ? 'Northstar itself runs without administrator rights, so this switch gives the agent none. To change that, run Install.cmd -GatewayAsAdmin.'
      : open ? 'Most dangerous. The agent runs with your administrator rights: it can change Windows settings, install programs and edit system folders.'
      : 'Turn on the switch above first. Then this gives the agent your administrator rights too.';
    $('#agWall').textContent = !wall ? 'Not walled off yet: Windows does not stop shell commands. To wall the agent in, run tools\\setup-agent-user.ps1 on your computer as administrator.'
      : open ? (ag.admin && ag.gwadmin !== false ? 'Wall off: the agent runs as you, with administrator rights.' : 'Wall off: the agent runs as you.')
      : 'Walled off: the agent runs as its own Windows user (NorthstarAgent) and Windows blocks everything outside the Code folder and the extra folders below.';
    const gaps = wall && !open && ag.wall_open || [];   // a memory card, say: no Windows permissions to keep anyone out
    if (gaps.length) $('#agWall').textContent += ` It can't cover ${gaps.join(', ')}: the agent can read and change what is there. Take a card or stick out or format it as NTFS, then paste the install line again.`;
    $('#agFoldersBox').hidden = !wall;
    const fl = $('#agFolders'); fl.innerHTML = '';
    const folders = ag.folders || [];
    if (!folders.length) fl.append(el('div', 'ag-empty', 'None. The agent can only use the Code folder.'));
    folders.forEach((f, i) => {
      const row = el('div', 'ag-row'), l = el('label', 'toggle'), sp = el('span');
      sp.append(el('b', null, f.path), el('small', null, (f.exists ? '' : 'Not found on your computer · ') + (f.write ? 'Can change files here' : 'Read only (switch on to let it change files)')));
      const w = el('input'); w.type = 'checkbox'; w.checked = !!f.write;
      w.onchange = () => agSave({ folders: folders.map((x, j) => ({ path: x.path, write: j === i ? w.checked : x.write })) });
      const rm = el('button', 'icon-btn ag-rm'); rm.type = 'button'; rm.setAttribute('aria-label', 'Remove ' + f.path); rm.innerHTML = IC.x;
      rm.onclick = () => { if (rm.classList.contains('armed')) agSave({ folders: folders.filter((_, j) => j !== i) }); else { rm.classList.add('armed'); rm.title = 'Tap again to remove'; setTimeout(() => rm.classList.remove('armed'), 2600); } };
      l.append(sp, w, el('span', 'switch')); row.append(l, rm); fl.append(row);
    });
    // What an add-on's tools take of the model's context, as Code last measured it (tools\northstar-tools.js).
    const toolSize = t => !t ? '' : `${t.tools} tool${t.tools === 1 ? '' : 's'}, about ${(+(+t.tokens).toPrecision(t.tokens < 1000 ? 2 : 3)).toLocaleString('en-US')} tokens` + (t.shown ? ' in every message' : ': over your limit, so the model searches for them');
    const gh = $('#agGithub'); gh.checked = ag.github && ag.github_token;
    $('#agGithubNote').textContent = ag.github_token ? 'Read repos, files, issues and PRs without cloning. Read-only. · token set' + (ag.github && ag.github_tools ? ' · ' + toolSize(ag.github_tools) : '')
      : 'Read repos, files, issues and PRs without cloning. Read-only. Needs a GitHub token: switching it on asks for one.';
    $('#agGithubKey').hidden = !ag.github_token;
    const box = $('#agMcp'); box.innerHTML = '';
    if (!(ag.mcp || []).length) box.append(el('div', 'ag-empty', 'None yet. Add one to give the agent library docs, code search and more.'));
    for (const x of ag.mcp || []) {
      const row = el('div', 'ag-row'), l = el('label', 'toggle'), s = el('span');
      const where = x.kind === 'local' ? 'Program on this computer: ' + (x.command || '') : (x.host || 'remote');
      s.append(el('b', null, x.title || x.name), el('small', null, [where, x.asks ? 'asks before each use' : '', x.token ? 'key set' : '', x.enabled ? toolSize(x.tools) : ''].filter(Boolean).join(' · ')));
      const i = el('input'); i.type = 'checkbox'; i.checked = x.enabled;
      i.onchange = async () => { if (i.checked && !await askOutside(x.title || x.name, x.host || 'a program on this computer')) { i.checked = false; return; } agSave({ mcp: { [x.name]: i.checked } }); };
      const rm = el('button', 'icon-btn ag-rm'); rm.type = 'button'; rm.setAttribute('aria-label', 'Remove ' + (x.title || x.name)); rm.innerHTML = IC.x;
      rm.onclick = () => { if (rm.classList.contains('armed')) agSave({ mcp_remove: x.name }); else { rm.classList.add('armed'); rm.title = 'Tap again to remove'; setTimeout(() => rm.classList.remove('armed'), 2600); } };
      const kb = el('button', 'icon-btn ag-rm ag-key'); kb.type = 'button'; kb.innerHTML = IC.key; kb.title = x.token ? 'Change or remove its key' : 'Add a key';
      kb.setAttribute('aria-label', (x.token ? 'Change the key for ' : 'Add a key for ') + (x.title || x.name)); kb.hidden = x.builtin;
      kb.onclick = () => askKey(x.name, x.title || x.name, x.token, x.kind === 'local' && !x.key_env ? 'This program has no key variable set, so a key would not reach it. Remove the add-on and add it again with its key variable.' : '');
      l.append(s, i, el('span', 'switch')); row.append(l, kb, rm); box.append(row);
    }
    const skBox = $('#agSkills'); skBox.innerHTML = '';
    const skills = ag.skills || [];
    if (!skills.length) skBox.append(el('div', 'ag-empty', 'None yet. Make one to give the agent standing instructions for a kind of task.'));
    for (const s of skills) {
      const row = el('div', 'ag-row'), info = el('div', 'skill-info');
      info.append(el('b', null, s.name), el('small', null, s.description || (s.source === 'northstar' ? 'Built-in skill.' : 'No description.')));
      const src = el('span', 'skill-src', s.source === 'northstar' ? 'built-in' : (s.overrides ? 'yours · overrides built-in' : 'yours'));
      row.append(info, src);
      if (s.editable) {
        const ed = el('button', 'icon-btn ag-rm'); ed.type = 'button'; ed.innerHTML = IC.edit; ed.title = 'Edit'; ed.setAttribute('aria-label', 'Edit skill ' + s.name);
        ed.onclick = () => openSkillEdit(s.name);
        const rm = el('button', 'icon-btn ag-rm'); rm.type = 'button'; rm.innerHTML = IC.x; rm.title = 'Delete'; rm.setAttribute('aria-label', 'Delete skill ' + s.name);
        rm.onclick = () => { if (rm.classList.contains('armed')) agSave({ skill_delete: s.name }); else { rm.classList.add('armed'); rm.title = 'Tap again to delete'; setTimeout(() => rm.classList.remove('armed'), 2600); } };
        row.append(ed, rm);
      }
      skBox.append(row);
    }
    $('#agApplyRow').hidden = !agDirty;
  }
  function openAddons() {
    const cat = $('#mcpCat'); cat.innerHTML = '';
    for (const c of ag.catalog || []) {
      const card = el('div', 'mcp-card'), t = el('div');
      t.append(el('b', null, c.title), el('p', null, c.about), el('small', null, c.sends));
      const b = el('button', 'btn' + (c.added ? '' : ' primary inline'), c.added ? 'Added' : 'Add'); b.type = 'button'; b.disabled = c.added;
      b.onclick = () => addAddon({ catalog: c.id }, c.title, c.who);
      card.append(t, b); cat.append(card);
    }
    // Your own add-on: a server address, or a program on this PC (it runs with the agent's rights, so it asks in red).
    const n = $('#mcpName'), u = $('#mcpUrl'), c = $('#mcpCmd'), ke = $('#mcpKeyEnv'), k = $('#mcpKey'), go = $('#mcpAddOwn');
    let kind = 'remote';
    const sync = () => {
      for (const b of $$('#mcpKind button')) b.setAttribute('aria-pressed', b.dataset.kind === kind);
      u.hidden = kind !== 'remote'; c.hidden = ke.hidden = kind !== 'local';
      go.disabled = !n.value.trim() || !(kind === 'remote' ? u.value : c.value).trim();
    };
    for (const b of $$('#mcpKind button')) b.onclick = () => { kind = b.dataset.kind; $('#mcpErr').hidden = true; sync(); };
    n.value = u.value = c.value = ke.value = k.value = ''; $('#mcpErr').hidden = true;
    n.oninput = u.oninput = c.oninput = sync; sync();
    go.onclick = () => {
      const name = n.value.trim(), key = k.value.trim();
      if (kind === 'local') return addAddon({ name, command: c.value.trim(), key_env: ke.value.trim(), key }, name, null);
      let h = u.value.trim(); try { h = new URL(h).host; } catch { }
      addAddon({ name, url: u.value.trim(), key }, name, h);
    };
    $('#mcpSheet').showModal();
  }
  async function addAddon(add, what, who) {
    const d = $('#mcpSheet'), err = $('#mcpErr'); err.hidden = true;
    d.close();   // one dialog at a time (the privacy question)
    const ok = add.command
      ? await askDanger('Run a program for the agent?', `"${what}" will run on this computer as: ${add.command}`,
        ["It runs with the agent's rights: outside the project folder, and with internet access if the program uses it.", 'Only add programs you trust. Its tools still ask you before each use.'])
      : await askOutside(what, who);
    if (!ok) { d.showModal(); return; }
    try { ag = await post('/gw/code/settings', { mcp_add: add }); agDirty = ag.workspace; $('#agApplyText').textContent = 'Saved. Restart the workspace to use it now (a reply in progress stops).'; renderAgent(); toast(what + ' added.', 'ok', 2400); }
    catch (e) { err.hidden = false; err.innerHTML = IC.info + `<span>${esc(e.message)}</span>`; d.showModal(); }
  }
  $('#agAdd').onclick = () => { if (ag) openAddons(); };
  // An add-on's key, or the GitHub token: sent once to the desktop (secrets folder), never read back.
  const GH_HOW = 'On github.com: Settings > Developer settings > Fine-grained tokens > Generate new token. For public repos choose "Public repositories (read-only)"; for your own, pick them and give Contents, Issues and Pull requests read-only access.';
  function askKey(name, title, has, warn) {
    const d = $('#keySheet'), v = $('#keyVal'), save = $('#keySave'), rmv = $('#keyRemove'), err = $('#keyErr');
    $('#keyTitle').innerHTML = (has ? 'Change <em>' : 'Add <em>') + esc(name === 'github' ? 'GitHub token' : title + ' key') + '</em>';
    $('#keyHow').textContent = warn || (name === 'github' ? GH_HOW : `The key or token ${title}'s server gave you. It is sent as "Authorization: Bearer <key>" (or in the program's key variable).`);
    v.value = ''; err.hidden = true; rmv.hidden = !has; save.disabled = true;
    v.oninput = () => { save.disabled = !v.value.trim(); };
    return new Promise(res => {
      let done = false;
      const send = async value => {
        try { ag = await post('/gw/code/settings', { key: { name, value } }); agDirty = ag.workspace; $('#agApplyText').textContent = 'Saved. Restart the workspace to use it now (a reply in progress stops).'; done = true; d.close(); renderAgent(); toast(value ? 'Key saved.' : 'Key removed.', 'ok', 2400); }
        catch (e) { err.hidden = false; err.innerHTML = IC.info + `<span>${esc(e.message)}</span>`; }
      };
      save.onclick = () => send(v.value.trim());
      rmv.onclick = () => send('');
      d.addEventListener('close', () => { v.value = ''; res(done); }, { once: true });
      d.showModal(); v.focus();
    });
  }
  $('#agGithubKey').onclick = () => ag && askKey('github', 'GitHub', ag.github_token);
  async function loadAgent() { try { ag = await req('/gw/code/settings'); renderAgent(); } catch { $('#setAgent').hidden = true; } loadProfile(); loadMem(); PrivateSearch.load(); }   // older gateway
  // Memory shared with Chat (/gw/memory): the two switches here; the notes are listed in Chat's settings.
  // Memory off: Save memories automatically hides, and the note no longer counts notes (none are used).
  const renderMem = r => { const on = r.enabled !== false; $('#agMem').checked = on; $('#agMemAuto').checked = r.auto !== false; $('#agMemAuto').closest('.toggle').hidden = !on;
    const n = (r.items || []).length; $('#agMemNote').textContent = !on ? 'Off: no notes are given to Chat or Code. Shared with Chat.'
      : (n ? n + (n === 1 ? ' note' : ' notes') + ' saved. ' : 'Nothing saved yet. ') + 'Shared with Chat: Open memory to see, edit or sort them.'; };
  async function loadMem() { try { renderMem(await req('/gw/memory')); } catch { $('#agMemBox').hidden = true; } }
  const memSet = (k, on) => post('/gw/memory/' + k, { on }).then(renderMem, e => { toast(e.message, 'error'); loadMem(); });
  $('#agMem').onchange = e => memSet('enabled', e.target.checked);
  $('#agMemOpen').onclick = () => Chat.openMemory();
  $('#memSheet').addEventListener('close', loadMem);   // switches or notes changed there: show them here too
  $('#agMemAuto').onchange = e => memSet('auto', e.target.checked);
  // Your profile (/gw/code/profile): the user's own words, added to the agent's rules; OpenCode reads them on its next message.
  let profSaved = null;
  const profBox = $('#agProfile'), profBtn = $('#agProfileSave');
  const profState = () => { profBtn.disabled = profSaved === null || profBox.value.trim() === profSaved; };
  async function loadProfile() {
    if (profSaved !== null && profBox.value.trim() !== profSaved) return;   // don't wipe unsaved typing
    try { profSaved = (await req('/gw/code/profile')).text || ''; profBox.value = profSaved; $('#agProfileNote').textContent = ''; } catch { profSaved = null; }
    profState();
  }
  profBox.oninput = profState;
  profBtn.onclick = async () => {
    profBtn.disabled = true;
    try { profSaved = (await post('/gw/code/profile', { text: profBox.value })).text || ''; profBox.value = profSaved; $('#agProfileNote').textContent = 'Saved. The agent uses it from its next message.'; }
    catch (e) { toast(e.message, 'error'); }
    profState();
  };
  async function agSave(patch) {
    try { ag = await post('/gw/code/settings', patch); agDirty = ag.workspace; $('#agApplyText').textContent = 'Saved. Restart the workspace to use it now (a reply in progress stops).'; }
    catch (e) { toast(e.message, 'error'); }
    renderAgent();
  }
  // Skills (config\skills\<name>\SKILL.md): your own instructions for the agent. Built-ins come with Northstar and are
  // read-only here; a skill with a built-in's name overrides it. Saved to disk, so the workspace restart applies them.
  function openSkillEdit(name) {
    const ed = $('#agSkillEdit'), nm = $('#agSkillName'), tx = $('#agSkillText'), note = $('#agSkillNote'), save = $('#agSkillSave');
    ed.hidden = false; note.textContent = '';
    const sync = () => { save.disabled = !(nm.value.trim() && tx.value.trim()); };
    nm.oninput = tx.oninput = sync;
    if (name) {
      nm.value = name; nm.disabled = true; tx.value = '';
      req('/gw/code/skill?name=' + encodeURIComponent(name)).then(r => { tx.value = r.text; sync(); }).catch(e => { note.textContent = e.message; });
    } else { nm.value = ''; nm.disabled = false; tx.value = ''; }
    sync(); tx.focus();
  }
  const closeSkillEdit = () => { $('#agSkillEdit').hidden = true; };
  $('#agSkillNew').onclick = () => openSkillEdit('');
  $('#agSkillCancel').onclick = closeSkillEdit;
  $('#agSkillSave').onclick = async () => {
    const nm = $('#agSkillName').value.trim(), tx = $('#agSkillText').value, save = $('#agSkillSave');
    save.disabled = true;
    try { ag = await post('/gw/code/settings', { skill_save: { name: nm, text: tx } }); agDirty = ag.workspace; $('#agApplyText').textContent = 'Saved. Restart the workspace to use it now (a reply in progress stops).'; closeSkillEdit(); renderAgent(); toast('Skill saved.', 'ok', 2400); }
    catch (e) { $('#agSkillNote').textContent = e.message; save.disabled = false; }
  };
  // Turning on a feature that reaches the internet asks first; turning it off never does.
  const outside = (key, what, who) => async e => {
    const on = e.target.checked;
    if (on && !await askOutside(what, who)) { e.target.checked = false; return; }
    agSave({ [key]: on });
  };
  // With Private web search on (search.js) both go through SearXNG and Tor instead.
  $('#agWebsearch').onchange = e => outside('websearch', 'Web search', PrivateSearch.on() ? 'search engines, through your private search (Tor or the route you picked)' : "OpenCode's search service (Exa)")(e);
  $('#agWebfetch').onchange = e => outside('webfetch', 'Read web pages', PrivateSearch.on() ? 'the websites the agent opens, through your private search' : 'the websites the agent opens')(e);
  $('#agExplain').onchange = e => agSave({ explain: e.target.checked });
  $('#agHabits').onchange = e => agSave({ habits: e.target.checked });
  $('#agBigJobs').onchange = e => agSave({ bigjobs: e.target.checked });
  $('#agLoop').onchange = e => agSave({ loopguard: e.target.checked });
  $('#agFresh').onchange = e => agSave({ freshsummary: e.target.checked });
  for (const [id, key] of [['#agLoopReads', 'loop_reads'], ['#agLoopCompactions', 'loop_compactions']]) {
    $(id).onchange = e => { const n = Number(e.target.value); if (Number.isInteger(n) && n >= 1 && n <= 99) agSave({ [key]: n }); else { toast('Use a whole number from 1 to 99.', 'error'); renderAgent(); } };
  }
  $('#agMcpShare').onchange = e => { const n = Number(e.target.value); if (e.target.value !== '' && Number.isInteger(n) && n >= 0 && n <= 100) agSave({ mcp_share: n }); else { toast('Use a whole number from 0 to 100.', 'error'); renderAgent(); } };
  $('#agAboutPc').onchange = e => agSave({ aboutpc: e.target.checked });
  $('#agPastChats').onchange = e => agSave({ pastchats: e.target.checked });
  // The gateway reads this switch on every job, so it needs no workspace restart.
  $('#agStudio').onchange = async e => { try { ag = await post('/gw/code/settings', { studio: e.target.checked }); } catch (x) { toast(x.message, 'error'); } renderAgent(); };
  // The red switches ask first, in plain words; turning one off never asks. Every safety guard is the user's choice.
  function askDanger(title, lead, items) {
    const d = $('#dangerSheet');
    $('#dangerTitle').textContent = title; $('#dangerLead').textContent = lead;
    $('#dangerList').replaceChildren(...[...items, 'You can turn this off again here at any time.'].map(t => el('li', null, t)));
    return new Promise(res => {
      let ok = false;
      $('#dangerYes').onclick = () => { ok = true; d.close(); }; $('#dangerNo').onclick = () => d.close();
      d.addEventListener('close', () => res(ok), { once: true }); d.showModal(); $('#dangerNo').focus();
    });
  }
  // Read the switch before asking: a settings refresh while the sheet is open redraws it from the saved value.
  const danger = (save, title, lead, items) => async e => {
    const on = e.target.checked;
    if (on && !await askDanger(title, lead, items)) { e.target.checked = false; return; }
    agSave(save(on));
  };
  $('#agFetchFree').onchange = danger(on => ({ webfetch_ask: !on }), 'Open web pages without asking?', 'The agent will open pages and links without waiting for you.',
    ['A web page can carry hidden instructions that try to trick the agent.', 'The address of a page can carry what the agent read (your code, files or notes) to that site, and nobody will see it first.']);
  $('#agBash').onchange = danger(on => ({ bash: on ? 'allow' : 'ask' }), 'Approve every shell command?', 'The agent will run shell commands without waiting for you.',
    ["The project-folder fence only covers the agent's file tools. A shell command can read, change or delete files anywhere on this computer, including your settings and keys.",
     'A web page, file or add-on can try to trick the agent into running a harmful command, and nobody will stop it.']);
  $('#agNoFence').onchange = async e => {
    const wall = ag && ag.sandbox, on = e.target.checked;
    if (on && !await askDanger(wall ? 'Take down the wall?' : 'Let file tools leave the project?',
      wall ? 'The agent will run as you instead of its own walled-off Windows user.' : 'The agent will be able to read and edit files anywhere on this computer.',
      ['It can then read, change or delete anything you can: other projects, your documents, your Northstar settings and your keys.', 'A web page, file or add-on can try to trick the agent into reading or changing them.'])) { e.target.checked = false; return; }
    agSave({ fence: !on });
  };
  // GitHub: asks for the token first when there is none (saving it turns the add-on on).
  $('#agGithub').onchange = async e => {
    if (!e.target.checked || (ag && ag.github_token)) return outside('github', 'The GitHub add-on', 'GitHub')(e);
    e.target.checked = false;
    if (await askOutside('The GitHub add-on', 'GitHub')) await askKey('github', 'GitHub', false);
  };
  $('#agAdmin').onchange = danger(on => ({ admin: on }), 'Give the agent administrator rights?', 'The agent will run with your administrator rights.',
    ['It can change Windows settings, install or remove programs, and edit system folders.', 'One harmful command, from a mistake or a trick hidden in a web page or file, can damage Windows itself.']);
  $('#agFolderAdd').onclick = () => {
    const v = $('#agFolderNew').value.trim(); if (!v || !ag) return;
    agSave({ folders: [...(ag.folders || []).map(x => ({ path: x.path, write: x.write })), { path: v, write: false }] }).then(() => { $('#agFolderNew').value = ''; });
  };
  async function restart() {
    const b = $('#agApply'); b.disabled = true; $('#agApplyText').textContent = 'Restarting the workspace…';
    try {
      await post('/gw/code/settings/apply', {});
      for (let k = 0; k < 40; k++) { await sleep(1500); try { const s = await req('/gw/code/settings'); if (!s.applying && s.workspace) { ag = s; break; } } catch { } }
      agDirty = false; renderAgent(); toast('Workspace restarted with the new settings.', 'info', 2400); if (state === 'workspace') reload(); else letGo();
    } catch (e) { $('#agApplyText').textContent = 'Saved. Restart the workspace to use it now (a reply in progress stops).'; toast(e.message, 'error'); }
    b.disabled = false; PrivateSearch.load();   // where Code searches now
  }
  $('#agApply').onclick = restart;
  async function loadSet() {
    loadAgent();
    $('#setList').innerHTML = '<div class="pane-empty">Loading…</div>';
    try { all = await req('/gw/code/all'); } catch (e) { $('#setList').innerHTML = `<div class="pane-empty"><b>Couldn't list projects</b>${esc(e.message)}</div>`; return; }
    for (const n of [...picked2]) if (!all.projects.some(p => p.name === n)) picked2.delete(n);
    renderSet();
  }
  function renderSet() {
    const list = $('#setList');
    if (!all) return;
    const ps = all.projects.slice().sort((a, b) => b.modified - a.modified);
    $('#setMeta').textContent = `${ps.length} project${ps.length === 1 ? '' : 's'} · ${fmtBytes(all.bytes)} used${all.free != null ? ' · ' + fmtBytes(all.free) + ' free on your computer' : ''}`;
    if (!ps.length) list.innerHTML = '<div class="pane-empty"><b>No projects yet</b>New project makes the first one.</div>';
    else {
      const frag = document.createDocumentFragment();
      for (const p of ps) {
        const r = el(renaming === p.name ? 'div' : 'label', 'set-row');   // a label would tick the box on clicks in the name field
        const ses = p.sessions || [];
        const sesTxt = ses.length ? ses.slice().sort((a, b) => b.updated - a.updated).map(s => s.title || 'Untitled session').slice(0, 2).join(' · ') + (ses.length > 2 ? ` · +${ses.length - 2} more` : '') : (all.sessions_known ? 'no sessions' : 'sessions show while Code is running');
        r.innerHTML = `<input type="checkbox"><div class="nm"><a href="#"></a><small></small></div><div class="st">${esc(fmtBytes(p.bytes))}<small>${p.files} file${p.files === 1 ? '' : 's'} · ${esc(ago(p.modified))}</small></div><button class="icon-btn ren" type="button">${IC.edit}</button>`;
        const cb = r.querySelector('input'); cb.checked = picked2.has(p.name);
        cb.onchange = () => { cb.checked ? picked2.add(p.name) : picked2.delete(p.name); syncSel(); };
        const a = r.querySelector('a'); a.textContent = p.name; a.title = p.path;
        a.onclick = e => { e.preventDefault(); if (canEmbed()) openProject(p).then(() => { if (state === 'workspace') setTab('art'); }); };
        r.querySelector('small').textContent = sesTxt;
        const rb = r.querySelector('.ren'); rb.title = 'Rename'; rb.setAttribute('aria-label', 'Rename ' + p.name);
        rb.onclick = e => { e.preventDefault(); renaming = p.name; renderSet(); };
        if (renaming === p.name) renameRow(r, p);
        frag.append(r);
      }
      list.replaceChildren(frag);
    }
    syncSel();
  }
  // Rename: the row's name turns into a field. Same rules as the gateway (letters, numbers, spaces, dots, dashes;
  // up to 60; no clash). The project's OpenCode chats move with the folder (gateway: Rename-CodeProject).
  let renaming = null;
  const NAME_OK = /^[\p{L}\p{N}_ .\-]+$/u;
  function nameProblem(v, from) {
    const t = v.trim();
    if (!t) return 'Type a name.';
    if (t.length > 60) return 'Up to 60 characters.';
    if (!NAME_OK.test(t)) return 'Only letters, numbers, spaces, dots and dashes.';
    if (/^[. ]|[. ]$/.test(t)) return "Names can't start or end with a dot.";
    if (/^(con|prn|aux|nul|com\d|lpt\d)(\.|$)/i.test(t)) return "Windows doesn't allow that name.";
    if (t !== from && all && all.projects.some(p => p.name !== from && p.name.toLowerCase() === t.toLowerCase())) return 'There\'s already a project with that name.';
    return null;
  }
  function renameRow(r, p) {
    r.classList.add('renaming');
    const nm = r.querySelector('.nm');
    nm.innerHTML = `<form class="ren-form"><input class="ren-in" type="text" maxlength="60" autocomplete="off" spellcheck="false" aria-label="New name for ${esc(p.name)}"><button class="btn solid" type="submit">Save</button><button class="btn" type="button" data-x>Cancel</button></form><small class="ren-err" role="alert"></small>`;
    const f = nm.querySelector('form'), inp = f.querySelector('input'), save = f.querySelector('[type=submit]'), msg = nm.querySelector('.ren-err');
    inp.value = p.name;
    const check = () => { const e = nameProblem(inp.value, p.name); msg.textContent = inp.value.trim() === p.name ? '' : (e || ''); msg.classList.toggle('bad', !!e); save.disabled = !!e || inp.value.trim() === p.name; };
    inp.oninput = check;
    inp.onkeydown = e => { if (e.key === 'Escape') { e.preventDefault(); renaming = null; renderSet(); } };
    f.querySelector('[data-x]').onclick = () => { renaming = null; renderSet(); };
    f.onsubmit = async e => {
      e.preventDefault(); if (save.disabled) return;
      const to = inp.value.trim(), wasOpen = wsProject() === p.name;
      save.disabled = true; inp.disabled = true; save.textContent = 'Renaming…'; msg.classList.remove('bad'); msg.textContent = '';
      // Let go of the open workspace first, so OpenCode isn't holding the folder while it moves.
      if (wasOpen) letGo();
      try {
        const res = await post('/gw/code/rename', { from: p.name, to });
        renaming = null;
        if (picked2.delete(p.name)) picked2.add(res.name);
        // Chats keep their ids when they move, so only the remembered folder changes.
        const oldKey = 'code.chat.' + b64url(p.path), keep = store.get(oldKey, null);
        if (keep) store.set('code.chat.' + b64url(res.path), keep);
        if (wasOpen) {   // keep the workspace on this project (same chat) under its new folder
          store.set('code.ws.dir', res.path);
          lastProj = res.name; art = null; ensureFrame();
        }
        toast(`Renamed to ${res.name}${res.sessions ? ` · ${res.sessions} chat${res.sessions === 1 ? '' : 's'} moved with it` : ''}`, 'ok', 3200);
        if (res.warning) toast(res.warning, 'error', 8000);
        await loadSet(); load();
        if (wasOpen) { renderArt(); loadArt(true); }
      } catch (er) {
        if (wasOpen) ensureFrame();
        inp.disabled = false; save.textContent = 'Save'; check(); msg.classList.add('bad'); msg.textContent = er.message; inp.focus();
      }
    };
    check();
    setTimeout(() => { inp.focus(); inp.select(); }, 30);
  }
  function syncSel() {
    const n = picked2.size, total = all ? all.projects.length : 0;
    const bytes = all ? all.projects.filter(p => picked2.has(p.name)).reduce((s, p) => s + p.bytes, 0) : 0;
    $('#setSel').textContent = n ? `${n} selected · ${fmtBytes(bytes)}` : 'None selected';
    const all1 = $('#setAll'); all1.checked = n > 0 && n === total; all1.indeterminate = n > 0 && n < total;
    const z = $('#setZip'); z.href = n ? zipUrl([...picked2]) : '#'; z.setAttribute('aria-disabled', n ? 'false' : 'true');
    $('#setDel').disabled = !n; $('#setConfirm').hidden = true;
  }
  $('#setAll').onchange = e => { picked2.clear(); if (e.target.checked && all) for (const p of all.projects) picked2.add(p.name); renderSet(); };
  $('#setRefresh').onclick = loadSet;
  $('#setZip').onclick = e => { if (!picked2.size) e.preventDefault(); };
  $('#setDel').onclick = () => {
    const n = picked2.size; if (!n) return;
    const names = [...picked2];
    const list = n === 1 ? names[0] : n <= 4 ? `${n} projects (${names.join(', ')})` : `${n} projects (${names.slice(0, 3).join(', ')} and ${n - 3} more)`;
    $('#setConfirmText').textContent = `Delete ${list} from your computer for good? There's no trash, so download first if you want a copy.`;
    $('#setConfirm').hidden = false; $('#setYes').focus();
  };
  $('#setNo').onclick = () => { $('#setConfirm').hidden = true; };
  $('#setYes').onclick = async () => {
    const names = [...picked2], open = wsProject();
    $('#setYes').disabled = true;
    if (names.includes(open)) letGo();   // so OpenCode's page doesn't load the project again while it goes
    try {
      const r = await post('/gw/code/delete', { names });
      for (const n of r.deleted || []) picked2.delete(n);
      if ((r.failed || []).length) toast(`Couldn't delete ${r.failed.map(f => f.name).join(', ')}: ${r.failed[0].error}`, 'error', 12000, r.failed.some(f => f.restart) ? { label: 'Restart workspace', fn: restart } : null);
      else toast(`Deleted ${r.deleted.length} project${r.deleted.length === 1 ? '' : 's'}`, 'ok', 2600);
      if (open && (r.deleted || []).includes(open)) { art = null; prevPath = null; store.set('code.chat.' + segOf(), null); store.set('code.ws', null); store.set('code.ws.dir', null); }
    } catch (e) { toast(e.message, 'error'); }
    finally { $('#setYes').disabled = false; $('#setConfirm').hidden = true; }
    await loadSet(); load();
  };
  $('#codeSettings').onclick = () => setState('settings');
  // A different project opened in the workspace: start its tabs fresh.
  let lastProj = null;
  function projChanged() { const p = wsProject(); if (p === lastProj || editDirty()) return;   // unsaved typing in Preview > Edit waits for Save or Cancel
    if (editing && editing.key.startsWith(p + '/')) { lastProj = p; return; }   // the open editor is this project's
    lastProj = p; chats = null; refreshChats(); art = null; prevPath = null; prevShown = null; editing = null; $('#prevBody').replaceChildren(); if (tab === 'art' || tab === 'prev') loadArt(); else { renderArt(); loadArt(true); } }
  setInterval(() => { if (state === 'workspace') projChanged(); }, 1500);
  setTab('ws');

  $('#codeNew').onclick = newProject;
  $('#wsProjects').onclick = () => setState('launcher');
  $('#wsRename').onclick = () => { const p = wsProject(); if (!p) return; renaming = p; setTab('set'); };
  $('#wsReload').onclick = reload;
  $('#wsAuthForm').addEventListener('submit', signIn);
  // Private web search changed (search.js): Code's tools change at the workspace's next start.
  function markDirty() { if (!ag) return; agDirty = ag.workspace; $('#agApplyText').textContent = 'Saved. Restart the workspace to use it now (a reply in progress stops).'; renderAgent(); }
  return { load, sync, unqueue, markDirty, restart, home: () => setState('launcher'), get queued() { return !!(want && want.held); } };
})();
