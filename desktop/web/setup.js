// Northstar page: welcome screen, shown by itself on the first start (UI.setup) and from Manage > Run setup again.
// Five steps, each can be skipped, and every choice is an ordinary setting that can be changed later.
// Gateway: gw\setup.ps1 (/gw/setup); models go through /gw/models* and fit.js.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
const Setup = (() => {
  const box = $('#welcome'), COLORS = [['', 'Sunset'], ['#3b9dff', 'Ocean'], ['#2fbf83', 'Forest'], ['#e0483e', 'Ember'], ['#a970ff', 'Violet']];
  const STEPS = [['Welcome', hello], ['Your PC', pc], ['Your model', model], ['Your way', prefs], ['Ready', ready]];
  let step = 0, info = null, models = null, name0 = '', poll = null;
  const GB = b => Math.round(b / 1073741824) + ' GB';
  const size = b => b >= 1073741824 ? (b / 1073741824).toFixed(1) + ' GB' : Math.max(1, Math.round(b / 1048576)) + ' MB';
  const say = e => toast(e.message, 'error', 5200);

  async function open() {
    step = 0; name0 = BRAND.appName; box.hidden = false; $('.shell').inert = true;
    box.replaceChildren(el('p', 'wc-wait', 'Checking this PC…'));
    try { info = await req('/gw/setup'); models = await req('/gw/models'); draw(); sizes(); }
    catch (e) {
      const again = btn('Try again', open), later = btn('Close', hide);
      box.replaceChildren(el('p', 'wc-wait', 'Setup could not start: ' + e.message), again, later);
    }
  }
  // How much room each part takes: slow to add up, so it is filled in after the screen is there.
  async function sizes() {
    try {
      for (const c of (await req('/gw/setup?sizes=1')).checks) { const mine = info.checks.find(x => x.key === c.key); if (mine && mine.ok) mine.bytes = c.bytes; }
    } catch { return; }
    if (!box.hidden && $('[data-part]', box) && !$('.wc-rm.armed', box)) draw();
  }
  function hide() { clearTimeout(poll); box.hidden = true; $('.shell').inert = false; }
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
    const card = el('div', 'wc-card'), head = el('div', 'wc-head'), dots = el('ol', 'wc-steps'), body = el('div', 'wc-body'), foot = el('div', 'wc-foot');
    STEPS.forEach(([label], i) => { const li = el('li', null), b = btn(label, () => { step = i; draw(); }, ''); if (i === step) b.setAttribute('aria-current', 'step'); li.append(b); dots.append(li); });
    head.append(dots, btn('Skip setup', () => close(), 'wc-skip'));
    if (step) foot.append(btn('Back', () => { step--; draw(); }));
    const sky = el('div', 'starfield'); sky.append(el('i'));
    card.append(head, body, foot); box.replaceChildren(sky, card);
    STEPS[step][1](body, foot);
    if (step < STEPS.length - 1) foot.append(btn(step ? 'Next' : 'Get started', () => { step++; draw(); }, 'btn primary'));
    box.scrollTop = 0; const h = $('#wcTitle'); h.tabIndex = -1; h.focus();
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
  function hello(body) {
    body.classList.add('wc-hello');
    const art = el('div'); art.innerHTML = SKY; body.append(art.firstChild);
    const h = el('h2'); h.id = 'wcTitle'; h.append('Welcome to ', el('em', null, 'Northstar'));
    body.append(h, el('p', 'wc-note', 'Images, voice, music, chat and code, all on your own PC. This takes a few minutes. Skip anything: you can change it all later.'));
    const row = el('div', 'wc-colors'), own = el('label', 'wc-color wc-own'), pickOwn = el('input'), mid = el('span', null, '+');
    const preset = hex => COLORS.some(([h]) => h === hex);
    const mark = () => { for (const b of $$('button', row)) b.setAttribute('aria-pressed', b.dataset.hex === info.accent); own.classList.toggle('on', !preset(info.accent)); pickOwn.value = info.accent || '#ff5d8f'; };
    const pick = async hex => { const old = info.accent; setAccent(hex); if (!await put({ accent: hex })) setAccent(old); mark(); };
    for (const [hex, label] of COLORS) { const b = btn('', () => pick(hex), 'wc-color'); b.dataset.hex = hex; b.title = label; b.setAttribute('aria-label', label); b.style.background = swatch(hex); row.append(b); }
    pickOwn.type = 'color'; pickOwn.setAttribute('aria-label', 'Choose your own color'); pickOwn.onchange = () => pick(pickOwn.value);
    own.title = 'Choose your own color'; own.append(mid, pickOwn); row.append(own); mark();
    body.append(row, el('small', 'md-note', 'Pick a color, or the rainbow one to choose your own. It tints the whole app, stars included.'));
  }

  // Each part: what it does and whether it is here. The Chat and Code engine is needed. An optional part that is installed
  // can be removed with two taps: the first turns the button into "Free 6.2 GB?". One that isn't shows how to add it, folded away.
  function pc(body) {
    title(body, 'Your PC', [info.gpu ? `${info.gpu}${info.vram_gb ? ` (${info.vram_gb} GB)` : ''}` : 'No NVIDIA GPU found', info.ram_gb ? `${info.ram_gb} GB RAM` : '', info.free != null ? `${GB(info.free)} free` : ''].filter(Boolean).join(' · '));
    const list = el('div', 'md-list');
    for (const c of info.checks) {
      const r = el('div', 'md-row wc-check'), t = el('div', 'md-t'), acts = el('div', 'md-acts'); r.dataset.ok = c.ok; r.dataset.part = c.key;
      const state = c.need ? (c.ok ? 'Installed. Needed for Chat and Code.' : 'Not installed. Needed for Chat and Code.') : c.ok ? `Installed${c.bytes ? ', ' + size(c.bytes) : ''}.` : 'Not installed.';
      t.append(el('b', null, c.label), el('small', null, [c.about, state].filter(Boolean).join(' ')));
      if (!c.ok) { const how = el('details', 'wc-how'); how.append(el('summary', null, 'How to add it'), el('small', null, c.how)); t.append(how); }
      if (c.removable) {
        const rm = btn('Remove', async () => {
          if (!rm.classList.contains('armed')) { rm.classList.add('armed'); rm.textContent = c.bytes ? `Free ${size(c.bytes)}?` : 'Sure?'; return; }
          rm.disabled = true; rm.textContent = 'Removing…';
          try { await post('/gw/setup/remove', { key: c.key }); toast(`${c.label} removed. Run Install.cmd again to add it back.`, 'ok', 4200); } catch (e) { say(e); }
          try { info = await req('/gw/setup'); sizes(); } catch {}
          draw();
        }, 'btn wc-rm');
        rm.setAttribute('aria-label', 'Remove ' + c.label); rm.title = 'Deletes its program and downloaded models. What you made, and your saved voices, stay.';
        acts.append(rm);
      }
      r.append(t, acts); list.append(r);
    }
    body.append(list, el('small', 'md-note', 'Chat only needs the first part. Remove the ones you won\'t use to free space; what you made with them stays. Run Install.cmd again to add one back.'),
      btn('Check again', async e => { e.target.disabled = true; try { info = await req('/gw/setup'); sizes(); } catch (x) { say(x); } draw(); }));
  }

  function model(body) {
    title(body, 'Pick your model', 'The model answers in Chat and writes code in Code. Pick one of these, made to fit this PC. It is used as soon as it has downloaded.');
    const have = models.llm.files.filter(f => !f.vision), now = el('div', 'md-list');
    if (have.length) {
      body.append(el('h3', null, 'Already on this PC'), now);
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
    body.append(el('h3', null, 'Suggested for this PC'), fit,
      // Advanced: Manage's Add a model, with every model llmfit rates, a file picker, a download link and upload.
      btn('Find a model on Hugging Face', () => { const s = $('#modelsSheet'); s.addEventListener('close', async () => { try { models = await req('/gw/models'); } catch {} if (!box.hidden && step === 2) draw(); }, { once: true }); Models.open(); const f = $('#mdFitBox'); if (f && !f.open) f.open = true; }));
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
    body.append(field('Open on', 'The first thing you see.', select([['studio', 'Studio'], ['chat', 'Chat'], ['code', 'Code'], ['', 'Where I left off']], info.startView ?? 'studio', v => put({ startView: v }))));
    const [mem, code, cost] = await Promise.all(['/gw/memory', '/gw/code/settings', '/gw/energy'].map(u => req(u).catch(() => null)));
    if (!body.isConnected) return;   // moved on while it loaded
    // Saving memories by itself only means something while memory is on, so it hides when memory is off.
    if (mem) {
      const auto = toggle('Save memories automatically', 'The model saves things worth keeping by itself.', mem.auto, on => post('/gw/memory/auto', { on }));
      auto.hidden = !mem.enabled;
      body.append(toggle('Use memory', 'Notes the model is given in every chat. Kept on your PC.', mem.enabled, async on => { await post('/gw/memory/enabled', { on }); auto.hidden = !on; }), auto);
    }
    if (code) body.append(toggle('Code may search the web', 'Search terms leave your PC.', code.websearch, on => post('/gw/code/settings', { websearch: on })),
      toggle('Code may open web pages', 'It reads links you paste and pages it finds.', code.webfetch, on => post('/gw/code/settings', { webfetch: on })));
    if (cost && cost.rate) {
      const r = cost.rate, app = info.appName, set = body => post('/gw/energy/rate', body).catch(say);
      const price = number(+r.price_c || 0, 0, v => set({ price_c: v })); price.step = 'any';
      const pf = field('Electricity price', "Cents per kWh, everything on your bill. Not sure? Your bill's total divided by the kWh you used, times 100: $120 for 500 kWh is 24¢.", price);
      const cf = field('What to count', `Work: what ${app} makes and answers. All the time: also while it waits, whenever it is running.`,
        select([['work', 'Work only'], ['all', 'All the time']], r.count === 'all' ? 'all' : 'work', v => set({ count: v })));
      const show = on => { pf.hidden = cf.hidden = !on; };
      body.append(toggle('Track electricity cost', `What running ${app} costs you, shown at the top. Off stops measuring.`, r.enabled !== false,
        async on => { await post('/gw/energy/rate', { on }); show(on); refreshStatus(); }), pf, cf);
      show(r.enabled !== false);
    }
    body.append(btn('Set up phone pings', () => $('#notifyBtn').click()), el('small', 'md-note', 'More for Code (shell commands, folders, add-ons, your profile): Code > Settings.'));
  }

  function ready(body, foot) {
    title(body, 'You\'re ready', 'Open this again any time: Manage > Run setup again.');
    const list = el('div', 'md-list'); body.append(list);
    foot.append(btn('Open Studio', () => close('studio')), btn('Open Chat', () => close('chat'), 'btn primary'));
    const line = (a, b) => { const r = el('div', 'md-row'), t = el('div', 'md-t'); t.append(el('b', null, a), el('small', null, b)); r.append(t); list.append(r); };
    (async function show() {
      try { models = await req('/gw/models'); } catch {}
      if (!list.isConnected || box.hidden) return;
      list.replaceChildren();
      for (const label of ['Chat', 'Code']) {
        const f = models.llm.files.find(x => x.used.includes(label)), dl = models.downloads.filter(d => (d.use || []).includes(label.toLowerCase()));
        const run = dl.find(d => d.status === 'running'), bad = dl.find(d => d.status === 'failed');
        line(label + ' model', run ? `${run.name}: ${run.stage}. You can close this; it switches by itself when it is done.` : bad && !f ? `The download failed: ${bad.error}` : f ? f.path.replace(/(-00001-of-\d{5})?\.gguf$/i, '') : 'None yet. Go back to Your model to pick one.');
      }
      const miss = info.checks.filter(c => !c.ok).map(c => c.label);
      if (miss.length) line('Not installed', miss.join(', '));
      if (models.downloads.some(d => d.status === 'running')) poll = setTimeout(show, 2000);
    })();
  }
  return { open };
})();
