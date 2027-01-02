// Northstar page: Code > Voice Control: Freefall on your computer, thinking with the desktop's model. Phase 1: is everything
// ready, and how to set it up; runs come later. Gateway: gw\voicecontrol.ps1. The computer's side: laptop\voice_bridge.py.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
const VoiceControl = (() => {
  const root = $('#codeView'), RUN = 'python laptop\\voice_bridge.py';
  let on = false, data = null, err = '', timer = null, open = null, seen = { key: '', vision: null }, newKey = '';
  // A phone or tablet: touch and no mouse or trackpad anywhere. Not the window's width, so a narrow window and a laptop with a
  // touch screen are computers. The check is a setting (the tab's gear).
  const isPhone = () => matchMedia('(any-pointer: coarse)').matches && !matchMedia('(any-pointer: fine)').matches;
  // Its model is up: its own one (GPU mode 'freefall') if one is picked, else whatever runs Chat or Code.
  const up = st => st.ready && !switching() && (data && data.model ? st.engine === 'freefall' && data.loaded : onLlm(st));
  const blocked = () => isPhone() && !(data && data.phoneCheck === false);

  async function load() {
    try { data = await req('/gw/voice-control'); err = ''; } catch (e) { err = e.message; }
    // Can the loaded model see images? Asked once per model.
    const st = S.st, key = st && S.reachable && up(st) ? `${st.engine}|${data && data.model}|${st.chat_model}|${st.code_id || st.code_model}` : '';
    if (key !== seen.key) seen = { key, vision: null };
    if (key && seen.vision === null) try { const p = await req('/llm/props'); if (seen.key === key) seen.vision = p.modalities ? !!p.modalities.vision : null; } catch {}
  }
  async function show(v, opts = {}) {
    if (v && isPhone()) {
      await load();
      if (blocked()) { show(false, opts); const d = $('#vcPhone'); if (!opts.quiet && !d.open) d.showModal(); return; }
    }
    on = !!v; root.dataset.pane = on ? 'voice' : 'projects';
    if (!opts.keep) store.set('code.pane', root.dataset.pane);
    for (const b of $$('#codePane button')) b.setAttribute('aria-pressed', String(b.dataset.pane === root.dataset.pane));
    if (V.view === 'code') history.replaceState(null, '', location.pathname + location.search + hash());
    clearInterval(timer); timer = null;
    if (!on) return;
    if (root.dataset.state && root.dataset.state !== 'launcher') Code.home();
    render(); tick();
    timer = setInterval(tick, 4000);
  }
  async function tick() { if (!on || document.hidden || V.view !== 'code') return; await load(); render(); }
  const hash = () => on ? '#code/voice' : '#code';

  // Each chip: [state, words, the one thing to do about it]
  function laptop() {
    if (err) return ['bad', 'Not known', `The host computer didn't answer: ${err}`];
    if (!data) return ['wait', 'Checking', ''];
    if (!data.key) return ['bad', 'Not connected', 'Make a key in step 2 below and paste it on the computer Freefall should use.'];
    const c = data.computers.find(x => x.online) || data.computers[0];
    if (!c) return ['bad', 'Laptop offline', `Turn it on and open ${BRAND.appName} from its shortcut there. Not connected yet? Do steps 2 and 3 below on it.`];   // none since the gateway started
    if (!c.online) return ['bad', `${c.name} is offline`, `Turn it on and open ${BRAND.appName} from its shortcut there. The bridge starts with it.`];
    if (!c.freefall) return ['bad', `Freefall is not set up on ${c.name}`, 'Install Freefall there (step 1 below). If it is installed, set voiceControl.freefallDir in northstar.config.json.'];
    if (c.locked) return ['warn', `${c.name} is locked`, 'Unlock it. Freefall never runs on a locked screen.'];
    return ['ok', `Freefall ready on ${c.name}`, `Freefall ${c.version || '(version unknown)'} is installed and the screen is unlocked.`];
  }
  function brain() {
    const st = S.st;
    if (!st || !S.reachable) return ['bad', 'Host computer offline', 'Check that the host computer is on and reachable.'];
    if (switching()) return ['warn', 'Loading a model', 'This takes up to a few minutes.'];
    if (up(st)) {
      if (seen.vision === true) return ['ok', 'Model loaded and can see images', `${data && data.model || (st.engine === 'code' ? codeModelName() : chatModelName())} is ready.`];
      if (seen.vision === false) return ['bad', 'This model can\'t see images', 'Freefall works from screenshots. In Settings > Models & files, pick a model marked (vision), or add its vision file.'];
      return ['wait', 'Checking if the model can see images', ''];
    }
    if (st.busy) return ['warn', `Host computer is busy: ${ENGINE_LABEL[st.engine] || 'Studio'}`, 'Wait for it to finish, then load the model.'];
    if (data && data.model) return ['warn', `${data.model} isn't loaded`, 'Press Load now below. Chat and Code load their own model again when you go back to them.'];
    return ['warn', 'No model loaded', 'Press Load now below.'];
  }
  const mode = () => ['ok', 'Dry-run', 'Dry-run only shows a plan; it never clicks or types. Starting runs from this tab comes in a later update.'];

  function chip(id, name, [state, text, fix]) {
    const b = el('button', 'vc-chip'); b.type = 'button'; b.dataset.chip = id; b.dataset.state = state; b.setAttribute('aria-expanded', String(open === id));
    const w = el('span'); w.append(el('b', null, name), el('span', null, text));
    b.append(el('i'), w);
    b.onclick = () => { open = open === id ? null : id; sig = ''; render(); const n = $(`#vcChips [data-chip="${id}"]`); if (n) n.focus(); };
    return [b, fix];
  }
  function cmd(text) {
    const r = el('div', 'vc-cmd'), c = el('code', null, text), b = el('button', 'icon-btn'); b.type = 'button'; b.innerHTML = IC.copy; b.title = 'Copy'; b.setAttribute('aria-label', 'Copy');
    b.onclick = () => copyText(text); r.append(c, b); return r;
  }
  function step(n, done, title, ...body) {
    const li = el('li', done ? 'done' : ''), num = el('span', 'n'); if (done) num.innerHTML = IC.check; else num.textContent = n;
    const d = el('div'); d.append(el('b', null, title), ...body); li.append(num, d); return li;
  }
  let sig = '', unready = false;
  function render() {
    const L = laptop(), B = brain(), M = mode(), now = JSON.stringify([L, B, M, open, newKey, S.reachable, switching(), S.st && up(S.st), data && [data.key, data.phoneCheck, data.thinking, data.model, data.computers.map(c => [c.name, c.online, c.freefall])]]);
    if (now === sig) return; sig = now;   // redrawn only when something changed, so focus and selected text stay put
    const chips = [chip('laptop', 'Laptop', L), chip('brain', 'Brain', B), chip('mode', 'Mode', M)];
    $('#vcChips').replaceChildren(...chips.map(c => c[0]));
    const fix = open && chips[['laptop', 'brain', 'mode'].indexOf(open)][1];
    $('#vcFix').hidden = !fix; $('#vcFix').textContent = fix || '';
    const st = S.st; $('#vcLoad').hidden = !(st && S.reachable && data && !up(st) && !switching());
    if ($('#vcLoad').hidden) { delete $('#vcLoad').dataset.force; $('#vcLoad').textContent = 'Load now'; }
    const cs = (data && data.computers) || [], linked = !!cs.length, has = cs.some(c => c.freefall);
    const a = el('a', null, 'Freefall\'s releases page'); a.href = 'https://github.com/walidboulanouar/freefall/releases'; a.target = '_blank'; a.rel = 'noopener';
    const p1 = el('p'); p1.append('Get the Windows installer from ', a, ', on the computer it should use. It isn\'t signed, so check its checksum first (docs/VOICE-CONTROL.md shows how).');
    const s2 = [el('p', null, newKey ? 'Copy this key now: it is shown only once. Then run the command in the Northstar folder on that computer and paste the key when it asks.'
      : data && data.key ? 'A key is set. If you lost it, make a new one; the old one stops working.' : 'Make a key. It lets that computer use this desktop\'s model and nothing else.')];
    if (newKey) s2.push(cmd(newKey), cmd(RUN + ' setup'));
    else { const b = el('button', 'btn sm', data && data.key ? 'Make a new key' : 'Make a key'); b.type = 'button'; b.id = 'vcMakeKey'; b.onclick = () => makeKey(b); s2.push(b); }
    const s3 = [el('p', null, `Open ${BRAND.appName} from its shortcut there: the bridge starts and stops with it. Without the shortcut, run:`), cmd(RUN)];
    $('#vcSteps').replaceChildren(step(1, has, 'Install Freefall', p1), step(2, linked, 'Connect the computer', ...s2), step(3, cs.some(c => c.online), 'Start the bridge', ...s3));
    const need = data ? !data.key || (linked && !has) : unready;   // opened once when something is missing; after that it's the user's
    if (need && !unready) $('#vcSetup').open = true;
    unready = need;
    $('#vcPhoneCheck').checked = !(data && data.phoneCheck === false);
    $('#vcThink').checked = !!(data && data.thinking);
    $('#vcKeyOff').hidden = !(data && data.key);
  }
  async function makeKey(b) {
    if (data && data.key && !b.dataset.sure) { b.dataset.sure = '1'; b.textContent = 'Replace the old key?'; return; }
    b.disabled = true;
    try { data = await post('/gw/voice-control/key', {}); newKey = data.new; delete data.new; } catch (e) { toast(e.message, 'error'); b.disabled = false; return; }
    render();
  }
  for (const b of $$('#codePane button')) b.onclick = () => show(b.dataset.pane === 'voice');
  $('#vcPhone').addEventListener('click', e => { if (e.target.closest('#vcPhoneOk')) $('#vcPhone').close(); });
  $('#vcGear').onclick = () => { const s = $('#vcSettings'); s.hidden = !s.hidden; $('#vcGear').setAttribute('aria-expanded', String(!s.hidden)); if (!s.hidden) models(); };
  async function models() {
    try {
      const r = await req('/gw/voice-control/models'), sel = $('#vcModel');
      sel.replaceChildren(new Option('Same as Chat', ''), ...r.models.map(m => new Option(`${m.name.replace(/(-00001-of-\d{5})?\.gguf$/, '')} (${(m.bytes / 1e9).toFixed(1)} GB)`, m.path, m.now, m.now)));
    } catch (e) { toast(e.message, 'error'); }
  }
  const setting = (id, key, val) => { $(id).onchange = async e => {
    try { data = await post('/gw/voice-control/settings', { [key]: val(e.target) }); } catch (x) { toast(x.message, 'error'); if (key === 'model') models(); }
    sig = ''; render();
  }; };
  setting('#vcPhoneCheck', 'phoneCheck', t => t.checked); setting('#vcThink', 'thinking', t => t.checked); setting('#vcModel', 'model', t => t.value);
  $('#vcLoad').onclick = async () => {
    const b = $('#vcLoad'), st = S.st || {}, force = !!b.dataset.force;
    const ask = () => { b.dataset.force = '1'; b.textContent = 'Something is still running. Stop it and load?'; };
    if (st.answering && !force) { ask(); return; }
    b.disabled = true;
    try { await post('/gw/use', { engine: data.model ? 'freefall' : 'llm', force }); delete b.dataset.force; b.textContent = 'Load now'; tickStatus(); }
    catch (e) { if (e.status === 409 && /busy|job/.test(e.message) && !force) ask(); else toast(e.message, 'error'); }
    b.disabled = false;
  };
  $('#vcKeyOff').onclick = async () => {
    try { data = await post('/gw/voice-control/key', { remove: true }); newKey = ''; toast('Key removed. No computer can connect until you make a new one.', 'ok'); render(); } catch (e) { toast(e.message, 'error'); }
  };
  document.addEventListener('visibilitychange', tick);
  return { show, hash, tick, get on() { return on; } };
})();
