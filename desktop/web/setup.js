// Northstar page: welcome screen, shown by itself on the first start (UI.setup) and from Manage > Run setup again.
// Six steps, each can be skipped, and every choice is an ordinary setting that can be changed later.
// Gateway: gw\setup.ps1 (/gw/setup); models go through /gw/models* and fit.js.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
const Setup = (() => {
  // In the new look purple comes first and is what '' (nothing chosen) means, as in frame-look.js and page.rs.
  const box = $('#welcome'), NEW = /[?&](inside|full)=1/.test(location.search), FIRST = NEW ? '#9a6bff' : '', COLORS = [...NEW ? [[FIRST, 'Purple'], ['#ff5d8f', 'Sunset']] : [['', 'Sunset']], ['#3b9dff', 'Ocean'], ['#2fbf83', 'Forest'], ['#e0483e', 'Ember'], ...NEW ? [] : [['#a970ff', 'Violet']]];
  const STEPS = [['Welcome', hello], ['Your computer', pc], ['Chat model', model], ['Your Studio', studio], ['Your way', prefs], ['Ready', ready]];
  let step = 0, drawn = -1, info = null, models = null, name0 = '', poll = null, again = false, feature = '';
  // Features ticked on Your computer. Nothing of them is downloaded until Next there. Chat is ticked at first, the others aren't.
  const ticked = new Set(), PC = 1; let offered = false, passed = false, icons = null;   // passed: gone on from there since the page opened
  const picks = () => info.checks.filter(c => ticked.has(c.key) && !c.ok && !Install.part(c.key));
  const noChat = () => !Install.part('llm') && info.checks.some(c => c.key === 'llm' && !c.ok);
  const GB = b => Math.round(b / 1073741824) + ' GB';
  const size = b => b >= 1073741824 ? (b / 1073741824).toFixed(1) + ' GB' : Math.max(1, Math.round(b / 1048576)) + ' MB';
  const say = e => toast(e.message, 'error', 5200);

  async function open(opts = {}) {
    again = !!opts.again; feature = opts.feature || ''; step = Math.max(!again && store.get('setupAtPc') ? PC : 0, STEPS.findIndex(x => x[1].name === opts.step));   // closed there before Next: there again
    name0 = BRAND.appName; drawn = -1; box.hidden = false; $('.shell').inert = true;
    box.replaceChildren(el('p', 'wc-wait', 'Checking this computer…'));
    try { info = await req('/gw/setup'); models = await req('/gw/models'); if (!offered) { offered = true; if (noChat()) ticked.add('llm'); } icons = null; draw(); sizes(); if (!again) post('/gw/setup', { done: false }).catch(() => {}); }   // begun: it opens by itself until it is finished
    catch (e) {
      const retry = btn('Try again', () => open({ again })), later = btn('Close', hide);
      box.replaceChildren(el('p', 'wc-wait', 'Setup could not start: ' + e.message), retry, later);
    }
  }
  // How much room each part takes: slow to add up, so it is filled in after the screen is there.
  async function sizes() {
    try {
      for (const c of (await req('/gw/setup?sizes=1')).checks) { const mine = info.checks.find(x => x.key === c.key); if (mine && mine.ok) mine.bytes = c.bytes; }
    } catch { return; }
    if (!box.hidden && $('[data-part]', box) && !$('.wc-rm.armed', box)) draw();
  }
  function hide() { clearTimeout(poll); box.hidden = true; $('.shell').inert = false; if (typeof Entrance !== 'undefined') Entrance.come(true); }
  // Finished or skipped: it won't open by itself again. A new app name is in the page's text, so that needs a reload.
  async function close(view) {
    try { await post('/gw/setup', { done: true }); } catch (e) { say(e); return; }
    if (info.appName !== name0) { location.hash = view && view !== 'studio' ? view : ''; location.reload(); return; }
    hide(); if (view) goView(view, { user: true });
  }
  const put = body => post('/gw/setup', body).then(() => { Object.assign(info, body); return true; }, e => { say(e); return false; });
  function btn(text, fn, cls = 'btn') { const b = el('button', cls, text); b.type = 'button'; b.onclick = fn; return b; }
  function field(label, note, control) { const l = el('label', 'wc-field'), t = el('span'); t.append(el('b', null, label)); if (note) t.append(el('small', null, note)); l.append(t, control); return l; }
  function toggle(label, note, on, fn) {
    const l = el('label', 'toggle'), t = el('span'), i = el('input'); i.type = 'checkbox'; i.checked = on;
    i.onchange = async () => { try { await fn(i.checked); } catch (e) { i.checked = !i.checked; say(e); } };
    t.append(el('b', null, label), el('small', null, note)); l.append(t, i, el('span', 'switch')); return l;
  }
  function select(options, value, fn) { const s = el('select', 'text-input'); for (const [v, t] of options) { const o = el('option', null, t); o.value = v; s.append(o); } s.value = value; s.onchange = () => fn(s.value); return s; }
  function number(value, min, fn) { const i = el('input', 'text-input'); i.type = 'number'; i.min = min; i.value = value; i.onchange = () => { if (i.value !== '' && +i.value >= +min) fn(+i.value); }; return i; }

  function draw() {
    clearTimeout(poll);
    const card = el('div', 'wc-card' + (drawn < 0 ? ' come' : '')), head = el('div', 'wc-head'), dots = el('ol', 'wc-steps'), body = el('div', 'wc-body' + (drawn < 0 || step === drawn ? '' : ' come')), foot = el('div', 'wc-foot');   // .come: comes in, not on a redraw of the same step
    drawn = step;
    STEPS.forEach(([label], i) => { const li = el('li', null), b = btn(label, () => go(i), ''); b.setAttribute('aria-label', `Step ${i + 1} of ${STEPS.length}: ${label}`); b.dataset.step = i; if (i === step) b.setAttribute('aria-current', 'step'); li.append(b); dots.append(li); });
    const skip = btn('Skip', () => askIcons() ? lastQuestion() : close(), 'wc-skip'); skip.append(el('span', null, ' setup')); skip.setAttribute('aria-label', 'Skip setup');
    head.append(dots, skip, Install.activity());   // what is being installed and downloaded: there, and nowhere in the middle
    if (step) foot.append(btn('Back', () => { step--; draw(); }));
    card.append(head, body, foot); box.replaceChildren(card);
    STEPS[step][1](body, foot);
    if (step < STEPS.length - 1) { const next = btn(step ? 'Next' : 'Get started', () => go(step + 1), 'btn primary'); next.id = 'wcNext'; foot.append(next); }
    if (step === PC) sum();
    box.scrollTop = 0; const h = $('#wcTitle'); h.tabIndex = -1; h.focus();
  }
  // Next on Your computer starts what is ticked there. A feature that can't be added (no room) keeps you there. While Chat
  // isn't here, a jump ahead stops at that step first.
  async function go(to) {
    if (step < PC && to > PC && !passed && noChat()) to = PC;
    if (step === PC && to > step) {
      const b = $('#wcNext'); if (b) b.disabled = true;
      for (const c of picks()) { if (await Install.act(c.key, 'add')) ticked.delete(c.key); else { draw(); return; } }
      await saveIcons(); passed = true; store.set('setupAtPc', false);
    }
    step = to; draw();
  }
  // How to open Northstar next time: an icon on this computer's Desktop and in its Start menu. Asked here once, with both on,
  // and made on Next. After that the switches say what is there. Only at the computer itself: a phone has no say in it.
  const askIcons = () => !!info && !!info.shortcuts && info.shortcuts.here && !info.shortcuts.asked;
  const NOTE = { desktop: 'An icon on this computer\'s desktop.', start: 'So you can also find it by typing its name.' };
  function iconRows(now, fn) {
    const g = el('div', 'wc-icons');
    for (const [k, label] of [['desktop', 'Desktop'], ['start', 'Start menu']]) g.append(toggle(label, NOTE[k], now[k], on => fn(k, on)));
    if (now.taken) g.append(el('small', 'md-note', 'You already have a "Northstar" icon that opens something else. It stays as it is, and this one is called "Northstar on this computer".'));
    return g;
  }
  function iconChoice() {
    if (!icons) { const s = info.shortcuts; icons = s.asked ? { desktop: s.desktop, start: s.start } : { desktop: true, start: true }; icons.taken = s.taken; }
    return iconRows(icons, (k, on) => { icons[k] = on; });
  }
  async function saveIcons() {
    const s = info.shortcuts; if (!icons || !s.here || (s.asked && s.desktop === icons.desktop && s.start === icons.start)) return;
    try { info.shortcuts = await post('/gw/shortcuts', { desktop: icons.desktop, start: icons.start }); icons = null; } catch (e) { say(e); }
  }
  // Setup skipped before that question: it is asked on its own, or there is no way back in but the address.
  function lastQuestion() {
    const card = el('div', 'wc-card'), body = el('div', 'wc-body come'), foot = el('div', 'wc-foot'), b = btn('Open Northstar', async () => { b.disabled = true; await saveIcons(); await close(); b.disabled = false; }, 'btn primary');
    b.id = 'wcOpen'; title(body, 'How do you want to open Northstar next time?', 'Tick what you want. You can change it later in Settings.'); body.append(iconChoice()); foot.append(b); card.append(body, foot);
    box.replaceChildren(card); b.focus();
  }
  // Under the list and on Next: how much the ticked features download, before anything of them is. Only Next starts them, so
  // the names of the later steps wait for it too.
  function sum() {
    const on = picks(), n = on.length, bytes = on.reduce((t, c) => t + c.get, 0), line = $('#wcSum');
    $('#wcNext').textContent = n ? 'Next · ' + Install.gb(bytes) : 'Next';
    for (const b of $$('.wc-steps button', box)) b.disabled = n > 0 && +b.dataset.step > PC;
    if (line) line.textContent = n ? `${n} ticked: ${Install.gb(bytes)} to download when you press Next, one after the other while you go on. Their models come on top: you pick those next.` : 'Nothing is ticked, so nothing is downloaded. You can add a feature later too, in Settings > Add or remove features.';
  }
  function title(body, text, note) { const h = el('h2', null, text); h.id = 'wcTitle'; body.append(h, el('p', 'wc-note', note)); }

  // Swatches show the gradient each color gives the app (setup.css html[data-accent] mixes --amber and --violet from it).
  const SUNSET = 'linear-gradient(115deg, #ffb46b, #ff5d8f 48%, #8d6bff)';
  const swatch = hex => hex ? `linear-gradient(115deg, color-mix(in oklab, ${hex}, #ffd9a0 45%), ${hex} 48%, color-mix(in oklab, ${hex}, #6a5cff 45%))` : SUNSET;
  // A constellation (drawn, not a picture) that ends at the bright north star. Static markup, no user text.
  const SKY = '<svg class="wc-sky" viewBox="0 0 360 200" aria-hidden="true"><defs><linearGradient id="wcStar" x1="0" y1="0" x2="1" y2="1">'
    + '<stop offset="0" style="stop-color: var(--amber)"/><stop offset=".5" style="stop-color: var(--rose)"/><stop offset="1" style="stop-color: var(--violet)"/></linearGradient></defs>'
    + '<line x1="40" y1="170" x2="100" y2="140"/><line x1="100" y1="140" x2="160" y2="150"/><line x1="160" y1="150" x2="215" y2="115"/><line x1="215" y1="115" x2="245" y2="70"/>'
    + '<line x1="245" y1="70" x2="300" y2="82"/><line x1="215" y1="115" x2="300" y2="82"/><line x1="300" y1="82" x2="318" y2="34"/>'
    + '<circle cx="40" cy="170" r="2.5"/><circle cx="100" cy="140" r="2.5"/><circle cx="160" cy="150" r="2.5"/><circle cx="215" cy="115" r="3"/><circle cx="245" cy="70" r="2.5"/><circle cx="300" cy="82" r="3"/>'
    + '<g class="north" transform="translate(318 34)"><path d="M0 -26 L5 -5 L26 0 L5 5 L0 26 L-5 5 L-26 0 L-5 -5 Z" fill="url(#wcStar)"/><path d="M0 -9 L2 -2 L9 0 L2 2 L0 9 L-2 2 L-9 0 L-2 -2 Z" fill="#fff" opacity=".85"/></g></svg>';
  // The finish: the north star, large, with rays. Static markup, no user text.
  const BURST = '<svg viewBox="-100 -100 200 200" aria-hidden="true"><defs><linearGradient id="wcBurst" x1="0" y1="0" x2="1" y2="1">'
    + '<stop offset="0" style="stop-color: var(--amber)"/><stop offset=".5" style="stop-color: var(--rose)"/><stop offset="1" style="stop-color: var(--violet)"/></linearGradient>'
    + '<radialGradient id="wcGlow"><stop offset="0" style="stop-color: var(--rose); stop-opacity: .55"/><stop offset="1" style="stop-color: var(--rose); stop-opacity: 0"/></radialGradient></defs>'
    + '<circle r="95" fill="url(#wcGlow)"/><g class="rays">' + Array.from({ length: 12 }, (_, i) => `<line x1="0" y1="-46" x2="0" y2="${i % 2 ? -66 : -84}" transform="rotate(${i * 30})"/>`).join('') + '</g>'
    + '<path d="M0 -58 L11 -11 L58 0 L11 11 L0 58 L-11 11 L-58 0 L-11 -11 Z" fill="url(#wcBurst)"/><path d="M0 -20 L4 -4 L20 0 L4 4 L0 20 L-4 4 L-20 0 L-4 -4 Z" fill="#fff" opacity=".9"/></svg>';
  function hello(body) {
    body.classList.add('wc-hello');
    const art = el('div'); art.innerHTML = SKY; body.append(art.firstChild);
    const h = el('h2'); h.id = 'wcTitle'; h.append('Welcome to ', el('em', null, 'Northstar'));
    body.append(h, el('p', 'wc-note', 'Images, voice, music, chat and code, all on your own computer. This takes a few minutes. Skip anything: you can change it all later.'));
    const row = el('div', 'wc-colors'), own = el('label', 'wc-color wc-own'), pickOwn = el('input'), mid = el('span', null, '+');
    const preset = hex => COLORS.some(([h]) => h === hex);
    const mark = () => { for (const b of $$('button', row)) b.setAttribute('aria-pressed', b.dataset.hex === (info.accent || FIRST)); own.classList.toggle('on', !preset(info.accent || FIRST)); pickOwn.value = info.accent || FIRST || '#ff5d8f'; };
    const pick = async hex => { const old = info.accent || FIRST; setAccent(hex); if (!await put({ accent: hex })) setAccent(old); mark(); };
    for (const [hex, label] of COLORS) { const b = btn('', () => pick(hex), 'wc-color'); b.dataset.hex = hex; b.title = label; b.setAttribute('aria-label', label); b.style.background = swatch(hex); row.append(b); }
    pickOwn.type = 'color'; pickOwn.setAttribute('aria-label', 'Choose your own color'); pickOwn.onchange = () => pick(pickOwn.value);
    own.title = 'Choose your own color'; own.append(mid, pickOwn); row.append(own); mark();
    body.append(row, el('small', 'md-note', 'Pick a color, or the rainbow one to choose your own. It tints the whole app, stars included.'));
  }

  // Each part is a feature's engine (a program), not its models: the tag says whether the engine is here, and a line of
  // its own says where the feature's model comes from and whether one is here yet (gw\setup.ps1 Setup-Checks: model,
  // model_ok), so "Engine installed" never reads as "its models are downloaded". An
  // engine that is installed can be removed with two taps: the first turns the button into "Free 6.2 GB?". One that isn't
  // has a tick and says what it downloads; Next starts it (gw\install.ps1), and then its row says how far it is (install.js).
  const MODEL = {
    chat: ok => ok ? 'Model: downloaded.' : 'Model: none yet. You pick it in the next step.',
    studio: (ok, c) => c.key === 'image' ? (ok ? 'Models: some downloaded. Add more in Your Studio.' : 'Models: none yet. You pick them in Your Studio.')
      : ok ? 'Model: downloaded.' : 'Model: none yet. You pick one in Your Studio.',
    clip: ok => ok ? 'Model: Whisper (speech to text), downloaded.' : 'Model: Whisper (speech to text), downloaded when you add Clip.',
    'uses-chat': () => 'Model: none of its own. Your Chat model writes the parts.',
    'uses-code': () => 'Model: none of its own. It uses your Code model.',
  };
  // A part that is still being installed, waits for it, or could not be.
  function partRow(c, p) {
    const r = el('div', 'md-row wc-check'), t = el('div', 'md-t'), head = el('div', 'wc-part-head'), acts = el('div', 'md-acts'), name = el('b'); r.dataset.ok = false; r.dataset.part = c.key; r.dataset.inst = p.state;
    name.append(c.label, el('span', 'wc-tag', { running: 'Installing', waiting: 'Waiting', failed: 'Not installed' }[p.state]));
    head.append(name, acts); t.append(head, el('small', null, c.about));
    if (p.state === 'failed') t.append(el('small', 'wc-how bad', p.error), ...(p.again === 'line' ? [el('small', 'wc-how', 'Paste the install line from the Northstar GitHub page again: this part needs an administrator.')] : []));
    if (p.state === 'failed' && p.again === 'page') acts.append(btn('Try again', () => Install.act(c.key, 'add')));
    if (p.state !== 'running') { const b = btn('Leave out', () => Install.act(c.key, 'skip')); b.setAttribute('aria-label', 'Leave out ' + c.label); acts.append(b); }
    r.append(t); return r;
  }
  // Once per status answer, on the features step: the rows. How far each is, is in Activity. A part that came in, was added or
  // left out changes what this computer has, so that is asked again. Not under someone's finger: a button that has the
  // focus or waits for its second tap is left alone.
  let was = '', stale = false;
  document.addEventListener('northstar-install', async () => {
    if (box.hidden || !info) return;
    const now = JSON.stringify((S.st && S.st.install && S.st.install.parts || []).map(p => [p.key, p.state])), changed = was !== now; was = now;
    if (changed) { try { info = Object.assign(await req('/gw/setup'), { appName: info.appName }); } catch {} }
    stale = stale || changed; if (!stale || STEPS[step][1] !== pc || $('.wc-rm.armed', box) || $('.act.on', box)) return;   // nor while Activity's list is open
    stale = false;
    const at = box.scrollTop; draw(); box.scrollTop = at; sizes();
  });
  function pc(body) {
    title(body, 'Pick your features', 'Each feature runs on its own engine, a program on this computer. Tick what you want. Nothing is downloaded until you press Next, and then it is installed while you go on.'); if (!again) store.set('setupAtPc', true);
    body.append(el('p', 'wc-hw', [info.gpu ? `${info.gpu}${info.vram_gb ? ` (${info.vram_gb} GB)` : ''}` : 'No NVIDIA GPU found', info.ram_gb ? `${info.ram_gb} GB RAM` : '', info.free != null ? `${GB(info.free)} free` : ''].filter(Boolean).join(' · ')));
    if (info.sac) body.append(el('p', 'wc-how wc-sac', 'Smart App Control is on in Windows. It blocks programs that Microsoft doesn\'t know yet, and many engines are made by small teams whose programs aren\'t signed. So a feature may not install or not start here, and Windows then shows a notice of its own. Northstar can\'t let a program through. The setting is in Windows Security > App & browser control.'));
    const list = el('div', 'md-list');
    for (const c of info.checks) {
      const p = Install.part(c.key);
      if (p) { list.append(partRow(c, p)); continue; }
      const r = el('div', 'md-row wc-check'), t = el('div', 'md-t'), head = el('div', 'wc-part-head'), acts = el('div', 'md-acts'), name = el('b'); r.dataset.ok = c.ok; r.dataset.part = c.key;
      name.append(c.label, el('span', 'wc-tag', c.ok ? 'Engine installed' + (c.bytes ? ' · ' + size(c.bytes) : '') : c.off ? 'Switched off' : 'Not installed'));
      head.append(name, acts);   // the button sits on the name's line
      t.append(head, el('small', null, [c.about, c.engine ? `Engine: ${c.engine}.` : ''].filter(Boolean).join(' ')));
      const m = MODEL[c.model];
      if (m) { const line = el('small', 'wc-model', m(c.model_ok, c)); if (c.model_ok != null) line.dataset.ok = c.model_ok; t.append(line); }
      if (c.uninstall_only) t.append(el('small', 'wc-keep', 'Once added, it stays until you uninstall Northstar, because it also sets up its own sign-in user and network settings.'));
      if (c.off) t.append(el('small', 'wc-how', c.off));   // Code without a wall that held: what to do is in the words
      else if (!c.ok) {
        const l = el('label', 'toggle wc-tick'), i = el('input'); i.type = 'checkbox'; i.checked = ticked.has(c.key); i.setAttribute('aria-label', `Add ${c.label}, ${Install.gb(c.get)} to download`);
        i.onchange = () => { if (i.checked) ticked.add(c.key); else ticked.delete(c.key); sum(); };
        l.append(el('span', null, Install.gb(c.get)), i, el('span', 'switch')); acts.append(l);
        if (c.line) t.append(el('small', 'wc-how', 'This part needs an administrator. Tick it, press Next, then paste the install line from the Northstar GitHub page again.'));
      }
      if (c.removable) {
        const rm = btn('Remove', async () => {
          if (!rm.classList.contains('armed')) { rm.classList.add('armed'); rm.textContent = c.bytes ? `Free ${size(c.bytes)}?` : 'Sure?'; return; }
          rm.disabled = true; rm.textContent = 'Removing…';
          try { await post('/gw/setup/remove', { key: c.key }); toast(`${c.label} removed. Tick it to bring it back.`, 'ok', 4200); } catch (e) { say(e); }
          try { info = await req('/gw/setup'); sizes(); } catch {}
          draw();
        }, 'btn wc-rm');
        rm.setAttribute('aria-label', 'Remove ' + c.label); rm.title = 'Deletes its program and downloaded models. What you made, and your saved voices, stay.';
        acts.append(rm);
      }
      r.append(t); list.append(r);
    }
    const ask = info.shortcuts && info.shortcuts.here ? [el('h3', null, 'How do you want to open Northstar next time?'), iconChoice()] : [];
    const sumLine = el('p', 'wc-sum'); sumLine.id = 'wcSum'; sumLine.setAttribute('role', 'status');
    body.append(list, sumLine, el('small', 'md-note', 'Code, Clip and 3D CAD need Chat too. Removing a feature deletes its engine and its downloaded models; what you made with it stays.'),
      btn('Check again', async e => { e.target.disabled = true; try { info = await req('/gw/setup'); sizes(); } catch (x) { say(x); } draw(); }), ...ask);
  }

  // Studio's models, searched live for this computer (picker.js, gw\picker.ps1; Music and Voice: gw\picker-audio.ps1): one section per feature, in Studio's order.
  // Every section starts closed and searches only when you open it; a pick or a skip closes it and opens nothing else.
  // open({feature}) (a Studio "add a model" card asking for that feature) opens that one section.
  const FEATURES = [['image', 'Image', 'makes pictures from words'], ['edit', 'Edit', 'changes a picture you already have'], ['upscale', 'Upscale', 'makes a picture 4 times bigger'], ['video', 'Video', 'makes videos of up to 5 seconds'],
    ['music', 'Music', 'makes songs'], ['voice', 'Voice', 'reads text aloud']];
  function studio(body) {
    title(body, 'Pick your Studio models', 'These are for Studio, not Chat: pictures, video, music and voice each run a model of their own. Each section finds current models that fit this computer when you open it. Pick one, or skip a feature and add it later.');
    const parts = FEATURES.map(([key, name, what]) => {
      const d = el('details', 'wc-more pk-feature'), s = el('summary'), note = el('small', null, what), box = el('div');
      s.append(name, note); d.append(s, box); d.dataset.feature = key;
      d.ontoggle = () => { if (d.open && !box.childElementCount) Picker.mount(box, { feature: key, onStarted: n => next(d, 'Downloading ' + n), onSkip: () => next(d, 'Skipped') }); };
      return d;
    });
    function next(d, said) { d.querySelector(':scope > summary small').textContent = said; d.open = false; }
    body.append(...parts);
    const asked = parts.find(d => d.dataset.feature === feature); feature = ''; if (asked) asked.open = true;
  }
  function model(body) {
    title(body, 'Pick your Chat and Code model', 'This one model answers you in Chat and writes code in Code. Studio\'s pictures, video, music and voice get their own models in the next step. Pick one that fits this computer: it is used as soon as it has downloaded.' + (noChat() ? ' You left Chat out, so a model you pick here waits until you add it.' : ''));
    const have = models.llm.files.filter(f => !f.vision), now = el('div', 'md-list');
    if (have.length) {
      body.append(el('h3', null, 'Already on this computer'), now);
      for (const f of have) {
        const r = el('div', 'md-row'), t = el('div', 'md-t'), acts = el('div', 'md-acts');
        t.append(el('b', null, f.path.replace(/(-00001-of-\d{5})?\.gguf$/i, '')), el('small', null, [GB(f.bytes), f.used.length ? 'In use: ' + f.used.join(', ') : ''].filter(Boolean).join(' · ')));
        for (const [role, label] of [['chat', 'Chat'], ['code', 'Code']]) if (!f.used.includes(label)) acts.append(btn('Use for ' + label, async () => {
          try { const u = await post('/gw/models/use', { role, path: f.path }); toast(`${label} model: ${u.name}.`, 'ok', 2400); models = await req('/gw/models'); draw(); } catch (e) { say(e); }
        }));
        r.append(t, acts); now.append(r);
      }
    }
    const fit = el('div');
    body.append(el('h3', null, 'Suggested for this computer'), fit,
      // Advanced: Manage's Add a model (every model llmfit rates, a download link, an upload), opened at that section.
      btn('More ways to add a model', () => { const s = $('#modelsSheet'); s.addEventListener('close', async () => { try { models = await req('/gw/models'); } catch {} if (!box.hidden && step === 2) draw(); }, { once: true }); Models.open({ add: 'llm' }); }));
    Fit.mount(fit, { use: 'chat,code', simple: true, onStarted: () => { step = 3; draw(); } });
    const more = el('details', 'wc-more'), auto = info.cpu_moe < 0;
    more.append(el('summary', null, 'Memory settings'),
      field('Context', 'Tokens the model can see at once. Bigger remembers more and needs more memory. 32768 is a good start.', number(info.ctx, 1024, v => put({ ctx: v }))),
      toggle('Fit to my GPU automatically', 'llama.cpp decides what goes on the GPU and what stays in RAM. Off lets you set it.', auto, async on => { await post('/gw/setup', { cpu_moe: on ? -1 : 0 }); info.cpu_moe = on ? -1 : 0; layers.hidden = on; }));
    const layers = field('Expert layers kept in RAM', 'For MoE models: raise it if the model does not fit on the GPU.', number(Math.max(0, info.cpu_moe), 0, v => put({ cpu_moe: v }))); layers.hidden = auto;
    more.append(layers); body.append(more);
  }

  async function prefs(body) {
    title(body, 'Make it yours', 'Sensible defaults are already on. Change what you like.');
    body.append(sizePicker());
    body.append(field('Open on', 'The first thing you see.', select([['studio', 'Studio'], ['chat', 'Chat'], ['code', 'Code'], ['', 'Where I left off']], info.startView ?? 'studio', v => put({ startView: v }))));
    const [mem, code, cost, pings, remote] = await Promise.all(['/gw/memory', '/gw/code/settings', '/gw/energy', '/gw/notify', '/gw/remote'].map(u => req(u).catch(() => null)));
    if (!body.isConnected) return;   // moved on while it loaded
    // Saving memories by itself only means something while memory is on, so it hides when memory is off.
    if (mem) {
      const auto = toggle('Save memories automatically', 'The model saves things worth keeping by itself.', mem.auto, on => post('/gw/memory/auto', { on }));
      auto.hidden = !mem.enabled;
      body.append(toggle('Use memory', 'Notes the model is given in every chat. Kept on your computer.', mem.enabled, async on => { await post('/gw/memory/enabled', { on }); auto.hidden = !on; }), auto);
    }
    if (code) body.append(toggle('Code may search the web', 'Search terms leave your computer.', code.websearch, on => post('/gw/code/settings', { websearch: on })),
      toggle('Code may open web pages', 'It reads links you paste and pages it finds.', code.webfetch, on => post('/gw/code/settings', { webfetch: on })));
    // Electricity: one box, so the price and what to count read as part of the cost, not as settings of their own.
    if (cost && cost.rate && (cost.power || {}).available !== false) {   // false: this graphics card doesn't report its power
      const r = cost.rate, app = info.appName, set = body => post('/gw/energy/rate', body).catch(say);
      const group = el('div', 'wc-group'), inner = el('div', 'wc-group-body');
      const price = number(+r.price_c || 0, 0, v => set({ price_c: v })); price.step = 'any';
      inner.append(field('Price per kWh, in cents', "Everything on your bill. Not sure? Your bill's total divided by the kWh you used, times 100: $120 for 500 kWh is 24¢.", price),
        field('Count the cost', `Only while ${app} makes or answers something, or the whole time it is on.`,
          select([['work', 'While it works'], ['all', 'The whole time']], r.count === 'all' ? 'all' : 'work', v => set({ count: v }))));
      group.append(toggle('Electricity cost', `What running ${app} costs you, shown at the top. Off stops measuring.`, r.enabled !== false,
        async on => { await post('/gw/energy/rate', { on }); inner.hidden = !on; refreshStatus(); }), inner);
      inner.hidden = r.enabled === false; body.append(group);
    }
    if (pings) body.append(phone(pings));
    if (remote) body.append(tailnet(remote));
    body.append(el('small', 'md-note', 'More for Code (shell commands, folders, add-ons, your profile): Code > Settings.'));
  }
  // Size: Spacious, Moderate or Tight. Each tap changes the whole app at once (core.js setDensity), and the preview under
  // the buttons is a small copy of Studio's composer drawn with Studio's own classes, so it shows exactly what you get.
  // It sits in a dashed sample window with a "Preview" bar, dimmed and striped, so it can't be taken for Studio itself.
  function sizePicker() {
    const box = el('div', 'wc-size'), seg = el('div', 'seg'), pv = preview();
    seg.setAttribute('role', 'group'); seg.setAttribute('aria-label', 'Size');
    const mark = () => { for (const b of seg.children) b.setAttribute('aria-pressed', b.dataset.key === (info.density || '')); };
    const pick = async d => { const old = info.density || ''; setDensity(d); if (!await put({ density: d })) setDensity(old); mark(); };
    for (const [key, label] of DENSITIES) { const b = btn(label, () => pick(key), ''); b.dataset.key = key; seg.append(b); }
    mark();
    const t = el('div', 'wc-size-t'); t.append(el('b', null, 'Size'), el('small', null, 'How roomy the buttons and boxes are. Tight fits more in a small or half-screen window.'));
    box.append(t, seg, pv);
    return box;
  }
  function preview() {
    const wrap = el('div', 'wc-preview'), comp = el('div', 'composer'), panel = el('div', 'panel on'), go = el('div', 'go-wrap'), g = el('button', 'go');
    wrap.inert = true; wrap.setAttribute('aria-hidden', 'true');
    const bar = el('div', 'wc-pv-bar'); bar.append(el('i', 'wc-pv-dots'), el('span', null, 'Preview of Studio at this size'), el('b', 'wc-pv-tag', 'Sample'));
    const fieldOf = (label, note, child) => { const f = el('div', 'field'), l = el('div', 'label'); l.append(el('span', null, label), el('span', null, note)); f.append(l, child); return f; };
    const models = el('div', 'seg'), names = IMG_MODELS.length >= 2 ? IMG_MODELS.slice(0, 3).map(m => m[1]) : ['Fast', 'Standard', 'Detailed'];
    names.forEach((n, i) => { const b = el('button', null, n); b.type = 'button'; b.setAttribute('aria-pressed', i === 0); models.append(b); });
    const pw = el('div', 'prompt-wrap'), ta = el('textarea', 'text'), tools = el('div', 'prompt-tools');
    ta.readOnly = true; ta.value = 'Street market at dusk, lanterns and spice stalls, 35mm film';
    tools.append(el('span', 'tool', 'Surprise me'), el('span', 'tool right', 'Clear')); pw.append(ta, tools);
    const ratios = el('div', 'ratios');
    for (const [key, a, b] of RATIOS) {
      const r = el('button', 'ratio'), gl = el('span', 'glyph'), s = 22 / Math.max(a, b); r.type = 'button';
      gl.style.width = (a * s) + 'px'; gl.style.height = (b * s) + 'px'; r.append(gl, el('span', null, key)); r.setAttribute('aria-pressed', key === '1:1'); ratios.append(r);
    }
    panel.append(fieldOf('Model', '', models), fieldOf('Prompt', '58', pw), fieldOf('Aspect ratio', '1024 × 1024', ratios));
    g.type = 'button'; g.append(el('span', null, 'Generate')); go.append(g);
    comp.append(panel, go); wrap.append(bar, comp);
    const out = el('div', 'wc-pv-box'); out.append(wrap, el('small', 'wc-pv-note', 'Just a sample, nothing here makes pictures. Studio opens after setup.')); return out;
  }
  // Phone pings: on, then a QR code the phone scans to subscribe in the free ntfy app. Everything else is in the
  // full sheet (More settings). The ntfy:// link subscribes the Android app; the topic is shown too, to type in by hand.
  function phone(n) {
    const group = el('div', 'wc-group'), inner = el('div', 'wc-group-body wc-ping'), qr = el('div', 'wc-qr'), how = el('div', 'wc-qr-t');
    const fill = () => {
      const host = n.server.replace(/^https?:\/\//, '').replace(/\/+$/, ''), plain = /^http:/.test(n.server);
      const link = `ntfy://${host}/${n.topic}?display=${encodeURIComponent(info.appName)}${plain ? '&secure=false' : ''}`, tap = el('a', null, 'tap here');
      qr.replaceChildren(QR.svg(link)); tap.href = link;
      const steps = el('ol'), li1 = el('li'), li2 = el('li', null, 'Scan this code with your phone\'s camera and open it in ntfy. On this phone? '), li3 = el('li');
      li2.append(tap, '.');
      const ios = el('a', null, 'iPhone'), and = el('a', null, 'Android');
      ios.href = 'https://apps.apple.com/app/ntfy/id1625396347'; and.href = 'https://play.google.com/store/apps/details?id=io.heckel.ntfy';
      for (const a of [ios, and]) { a.target = '_blank'; a.rel = 'noopener'; }
      li1.append('Install ntfy: ', ios, ' or ', and, '.');
      li3.append('Or in ntfy, tap + and type the topic ', el('code', null, n.topic), /^https:\/\/ntfy\.sh\/?$/.test(n.server) ? '.' : ` with the server ${n.server}.`);
      steps.append(li1, li2, li3);
      const more = btn('More settings', () => $('#notifyBtn').click()), test = btn('Send a test ping', async () => {
        test.disabled = true; try { await post('/gw/notify/test', {}); toast('Sent. It should be on your phone in a few seconds.', 'ok', 3200); } catch (e) { say(e); } test.disabled = false; });
      const row = el('div', 'wc-qr-acts'); row.append(test, more);
      how.replaceChildren(steps, row);
    };
    group.append(toggle('Phone pings', 'A ping on your phone when something finishes or Code needs you. Through the free ntfy app.', n.on, async on => {
      if (on && !await askOutside('Phone pings', `the ntfy server (${n.server.replace(/^https?:\/\//, '')}), which passes them to your phone`)) throw new Error('Phone pings stay off.');
      n = await post('/gw/notify', { on }); inner.hidden = !on; if (on) fill(); if (typeof Notify !== 'undefined') Notify.load();
    }), inner);
    inner.append(qr, how); inner.hidden = !n.on; if (n.on) fill();
    return group;
  }
  // Phone and laptop access (optional, gw\remote.ps1): on shows the next of three steps on this computer (install Tailscale,
  // sign in, share), each one button; the sign-in and HTTPS consent links come as QR codes so a phone can do them.
  // Once shared: a QR code that opens Northstar on the phone, and the devices on the tailnet. Off stops sharing.
  function tailnet(r) {
    const group = el('div', 'wc-group'), inner = el('div', 'wc-group-body'); let timer = 0;
    const link = (text, href) => { const a = el('a', null, text); a.href = href; a.target = '_blank'; a.rel = 'noopener'; return a; };
    const line = (...bits) => { const p = el('p', 'wc-tn'); p.append(...bits); return p; };
    const acts = (...b) => { const d = el('div', 'wc-qr-acts'); d.append(...b); return d; };
    const qrRow = (url, ...how) => { const row = el('div', 'wc-ping wc-tn-qr'), qr = el('div', 'wc-qr'), t = el('div', 'wc-qr-t'); qr.append(QR.svg(url)); t.append(...how); row.append(qr, t); return row; };
    const ol = (...items) => { const o = el('ol'); for (const bits of items) { const li = el('li'); li.append(...bits); o.append(li); } return o; };
    async function refresh() { clearTimeout(timer); try { r = await req('/gw/remote'); } catch (e) { say(e); } if (group.isConnected && !inner.hidden) fill(); }
    const act = async (url, body) => { try { await post(url, body); } catch (e) { say(e); } refresh(); };
    function fill() {
      const parts = [], again = btn('Check again', refresh);
      if (r.error) parts.push(el('p', 'wc-tn bad', r.error));
      if (r.funnel) parts.push(el('p', 'wc-tn bad', 'Tailscale Funnel is on for this computer, so something on it may be open to the whole internet. Northstar never needs that: run "tailscale funnel reset" on this computer.'));
      if (r.state === 'none') {
        if (r.busy === 'install') parts.push(line('Installing Tailscale. This takes a minute or two…'));
        else if (r.here && r.admin) parts.push(line('Step 1 of 3: install Tailscale on this computer. It is free for personal use.'), acts(btn('Install Tailscale', () => act('/gw/remote/install'), 'btn primary'), again));
        else parts.push(line('Step 1 of 3: install Tailscale on this computer from ', link('tailscale.com/download', 'https://tailscale.com/download'), '. It asks for administrator rights once.'), acts(again));
      } else if (!r.here && !r.shared) parts.push(line('Set this up on the computer that runs Northstar.'), acts(again));
      else if (r.state === 'NeedsLogin' || r.state === 'NoState') {
        if (r.busy === 'signin' && r.authUrl) parts.push(qrRow(r.authUrl, ol(['Scan this code with your phone\'s camera to sign in there, or ', link('open the sign-in page here', r.authUrl), '.'],
          ['Sign in with Google, Apple, Microsoft or GitHub. The first sign-in makes your free personal Tailscale network.']), acts(again)));
        else if (r.busy === 'signin') parts.push(line('Starting the sign-in…'));
        else parts.push(line('Step 2 of 3: sign this computer in to Tailscale.'), acts(btn('Sign in', () => act('/gw/remote/signin'), 'btn primary'), again));
      } else if (r.state === 'NeedsMachineAuth') parts.push(line('Your Tailscale account has to approve this computer first: open ', link('Machines in the Tailscale admin console', 'https://login.tailscale.com/admin/machines'), '.'), acts(again));
      else if (r.state === 'Stopped') parts.push(line('Tailscale is turned off on this computer. Turn it on from its icon by the clock, then check again.'), acts(again));
      else if (r.state !== 'Running') parts.push(line(r.state === 'unknown' ? 'Tailscale could not be read on this computer.' : 'Tailscale is starting…'), acts(again));
      else if (!r.shared) {
        if (r.busy === 'share' && r.consentUrl) parts.push(qrRow(r.consentUrl, ol(['Tailscale needs HTTPS turned on once for your network: ', link('open this page', r.consentUrl), ' and press Enable. Or scan the code to do it on your phone.'],
          ['This step finishes by itself once it is on.'])));
        else if (r.busy === 'share') parts.push(line('Sharing…'));
        else parts.push(line('Step 3 of 3: share Northstar with the devices on your Tailscale account. Nothing is opened to the internet.'),
          el('small', 'md-note', `Its address uses this computer's name${r.name ? ` (${r.name})` : ''}, which Tailscale lists in a public log of web certificates. Rename the computer first if that name is private.`),
          acts(btn('Share with my devices', () => act('/gw/remote/share', { on: true }), 'btn primary'), again));
      } else if (!r.address) parts.push(line('Shared, but this computer\'s tailnet name could not be read yet.'), acts(again));
      else {
        const names = (r.devices || []).map(d => d.name + (d.online ? '' : ' (offline)'));
        parts.push(qrRow(r.address, ol(['On your phone or laptop, install Tailscale: ', link('tailscale.com/download', 'https://tailscale.com/download'), '.'], ['Sign in with the same account.'],
          ['Scan this code, or open ', el('code', null, r.address), ' there. Add it to the Home Screen for an app icon.']), acts(again)),
          el('small', 'md-note', names.length ? 'On your Tailscale network: ' + names.join(', ') + '.' : 'No other device has joined yet.'));
      }
      inner.replaceChildren(...parts);
      if (r.busy) timer = setTimeout(refresh, 2000);
    }
    group.append(toggle('Phone and laptop access', 'Open Northstar on your other devices, privately, through the free Tailscale app. Optional: nothing on this computer needs it.', !!r.shared, async on => {
      if (on && !r.shared && !await askOutside('Phone and laptop access', 'Tailscale (tailscale.com), which signs you in and connects your devices')) throw new Error('Phone and laptop access stays off.');
      if (!on && r.shared) { await post('/gw/remote/share', { on: false }); toast('Northstar is no longer shared with your devices.', 'ok', 3200); }
      clearTimeout(timer); inner.hidden = !on; if (on) refresh();
    }), inner);
    inner.hidden = !r.shared; if (r.shared) fill();
    return group;
  }

  // The end: a big star, one line, and Get started. A first start opens the page picked under Open on (Studio unless
  // changed); run again from Manage, it just closes, so you stay where you were.
  function ready(body, foot) {
    body.classList.add('wc-hello', 'wc-done');
    const art = el('div', 'wc-burst'); art.innerHTML = BURST; body.append(art);
    const h = el('h2'); h.id = 'wcTitle'; h.append('You\'re ', el('em', null, 'ready'));
    body.append(h, el('p', 'wc-note', 'Open this again any time: Settings > Run setup again.'));
    const go = btn('Get started', () => close(again ? null : (info.startView || 'studio')), 'btn wc-go'), note = el('small', 'md-note');
    body.append(go, note); foot.classList.add('wc-foot-back');
    // A model still downloading is worth one line: it switches by itself when done.
    (async function show() {
      try { models = await req('/gw/models'); } catch {}
      if (!note.isConnected || box.hidden) return;
      const run = (models.downloads || []).find(d => d.status === 'running' && (d.use || []).some(u => u === 'chat' || u === 'code'));
      note.textContent = run ? `${run.name} is still downloading (${run.stage}). It switches on by itself when it is done.` : '';
      if (run) poll = setTimeout(show, 2000);
    })();
  }
  // Manage: the same two switches, at once.
  async function manage(at) {
    try { const now = await req('/gw/shortcuts'); at.hidden = !now.here; if (now.here) at.replaceChildren(el('b', 'md-sub', 'Open Northstar from'), iconRows(now, (k, on) => post('/gw/shortcuts', { [k]: on }))); } catch { at.hidden = true; }
  }
  return { open, icons: manage };
})();
