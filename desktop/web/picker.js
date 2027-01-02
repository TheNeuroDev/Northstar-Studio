// Northstar page: model picks for a Studio feature (image, edit, upscale), searched live (gw\picker.ps1 /gw/picker).
// Used by setup's "Your Studio" step. Picker.mount(box, {feature, onStarted, onSkip}) draws into any box.
// Three picks that run well on this computer (from the model makers' own uploads; when none does, the one that comes
// closest, labelled as it is), Show more (everything the search found, community fine-tunes included, with how well each
// runs), Use my own (a pasted model page link), and Skip. The label, the size, the Censored / Uncensored switch and the
// Download button are Suggest's (fit.js), the same as for chat models. Non-commercial licenses are shown with a tag, not hidden. Music and Voice (gw\picker-audio.ps1) answer in the
// same shape with a few more fields: note, engine (false: not installed yet), own (false: no Use my own), install (the
// route that downloads a pick), and per pick about and languages (a language to choose, for a multilingual voice).
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
const Picker = (() => {
  const SOURCE = { huggingface: 'Hugging Face', modelscope: 'ModelScope', github: 'GitHub' };
  const NOUN = { image: 'image', edit: 'picture editing', upscale: 'upscaling', video: 'video', music: 'music', voice: 'voice' };
  const when = s => { const d = new Date(s); return isNaN(d) ? '' : d.toLocaleDateString(undefined, { month: 'short', year: 'numeric' }); };
  // Large, Medium, Small: the biggest, middle and smallest picks that run well, among the model makers' own uploads. When none
  // does, those that run slowly; when none does either, the one that asks the least. Never nothing.
  function three(picks, families) {
    const fam = new Map((families || []).map(f => [f.id, f])), own = Rank.tagged(picks, p => p.about || (fam.get(p.family) || {}).about);
    if (own) return own.map(r => ({ size: r.label, p: r.m, about: r.reason }));
    const like = (...states) => { const l = picks.filter(p => p.disk_ok !== false && states.includes(Rank.runs(p))), own = l.filter(p => p.official); return own.length < 3 ? l : own; };
    let ok = like('well'); if (!ok.length) ok = like('slowly', '');
    if (!ok.length && picks.length) return [{ size: 'Closest fit', p: picks.slice().sort((a, b) => (a.disk_ok === false) - (b.disk_ok === false) || (a.need_gb || a.bytes || 0) - (b.need_gb || b.bytes || 0))[0] }];
    // Image, Edit and Upscale (web\rank.js) instead: the best for this computer, a lighter one and another good one, by speed and
    // detail, with a plain line on what it's good at in place of the about line. Music, Voice and Video keep size order.
    const ranked = Rank.studio(ok, families);
    if (ranked) return ranked.map(r => ({ size: ranked.length === 1 && Rank.runs(r.m) !== 'well' ? 'Closest fit' : r.label, p: r.m, about: r.reason }));
    ok = ok.slice().sort((a, b) => b.need_gb - a.need_gb);
    if (!ok.length) return [];
    const idx = [...new Set([0, Math.floor((ok.length - 1) / 2), ok.length - 1])];
    const names = idx.length === 3 ? ['Large', 'Medium', 'Small'] : idx.length === 2 ? ['Large', 'Small'] : ['Fits'];
    if (idx.length === 1 && Rank.runs(ok[0]) !== 'well') names[0] = 'Closest fit';
    return idx.map((i, n) => ({ size: names[n], p: ok[i] }));
  }
  // What still has to be fetched: a text encoder that another model brought is here already.
  const come = p => typeof p.left === 'number' ? p.left : p.bytes;
  function tags(p, picture, own) {
    const t = [];
    if (own && p.open === true) t.push(['Uncensored', '']);
    if (p.new) t.push(['New', 'pk-new']);
    if (p.nc) t.push(['Non-commercial', 'pk-warn']);
    if (p.gated) t.push(['Needs a Hugging Face token', 'pk-warn']);
    if (!p.official) t.push(['Community', '']);
    if (picture && Suggest.openTag(p)) t.push([Suggest.openTag(p), '']);
    return t.map(([s, c]) => el('span', 'pk-tag ' + c, s));
  }
  function mount(box, opts = {}) {
    const feature = opts.feature || 'image', key = ['voice', 'music'].includes(feature) ? feature : 'image';   // key: the part it runs on
    let res = null, more = false;
    // Censored or not means something only for what makes pictures and videos.
    const picture = /^(image|edit|video)$/.test(feature), sw = Suggest.openSwitch(() => { if (res) draw(); });
    box.replaceChildren(sw.node);
    const fill = (...nodes) => { while (box.lastChild !== sw.node) box.lastChild.remove(); box.append(...nodes); };   // the switch stays, with the focus on it
    async function load(refresh) {
      // Pictures and video: a model can download before their engine is in, but not when nobody asked for the engine.
      if (key === 'image' && !Install.part(key) && S.st && S.st.installed && S.st.installed.image_engine === false) { res = { engine: false, picks: [] }; draw(); return; }
      const asked = sw.ask(); res = null; fill(searching());
      try { const r = await req('/gw/picker?feature=' + feature + (refresh ? '&refresh=1' : '')); sw.hear(r, asked, picture && r.source !== 'none' && !r.error); res = r; draw(); }
      catch (e) { res = null; fill(el('div', 'ag-empty pk-fail', `The model search didn't finish: ${e.message}`), btnEl('Try again', () => load(true))); }
    }
    // While it searches: a small star with a planet in orbit, a row of stars lighting up one after another, and the
    // seconds so far, so a slow first search reads as working, not stuck. Reduced motion: the star only pulses.
    function searching() {
      const w = el('div', 'pk-scan'), orbit = el('div', 'pk-orbit'), t = el('div', 'pk-scan-t'), trail = el('div', 'pk-trail'), secs = el('span', 'pk-secs');
      w.setAttribute('role', 'status'); orbit.setAttribute('aria-hidden', 'true'); trail.setAttribute('aria-hidden', 'true');
      orbit.append(el('i', 'pk-ring'), el('b', 'pk-star'), el('i', 'pk-moon'));
      for (let i = 0; i < 14; i++) { const s = el('i'); s.style.animationDelay = (i * 0.12).toFixed(2) + 's'; s.style.backgroundPosition = Math.round(i / 13 * 100) + '% 0'; trail.append(s); }
      const hint = el('small', null, 'It searches the model sites and checks each file against your GPU memory and free space. About half a minute the first time. ');
      hint.append(secs); t.append(el('b', null, `Finding ${NOUN[feature] || ''} models that fit your computer`.replace('  ', ' ')), hint, trail);
      w.append(orbit, t);
      const t0 = Date.now(), tick = setInterval(() => { if (!w.isConnected) { clearInterval(tick); return; } secs.textContent = Math.round((Date.now() - t0) / 1000) + ' s so far'; }, 1000);
      return w;
    }
    function btnEl(text, fn, cls = 'btn') { const b = el('button', cls, text); b.type = 'button'; b.onclick = fn; return b; }
    function row(p, size, about, own) {
      const r = el('div', 'md-row fit-row pk-row'), t = el('div', 'md-t'), name = p.label + (p.quant ? ' ' + p.quant : ''), state = Rank.runs(p);
      const lang = p.languages && p.languages.length ? langSelect(p.languages) : null;
      const b = Suggest.button(p.id, Suggest.verb(state), name, () => install(p, name, lang && lang.value), !!size);
      const bits = [p.license ? 'License: ' + p.license : 'No license listed', p.uploader ? 'by ' + p.uploader : '', p.updated ? 'updated ' + when(p.updated) : ''];
      const link = el('a', 'pk-link', 'Model page'); link.href = p.link; link.target = '_blank'; link.rel = 'noopener noreferrer';
      const head = el('b', null, (size ? size + ' · ' : '') + name), takes = Suggest.icons(p); if (takes) head.append(takes);
      t.append(head, Suggest.label(state, Rank.studioWhy(p, res && res.vram_gb)).box);
      if (about || p.about) t.append(el('small', 'fit-reason', about || p.about));
      if (come(p) && come(p) < p.bytes) bits.unshift('the rest is here already');
      t.append(Suggest.sizeLine(el('small', 'fit-size'), come(p), bits)); const tg = tags(p, picture, own); if (tg.length) { const w = el('div', 'pk-tags'); w.append(...tg); t.append(w); }
      if (p.disk_ok === false) { t.append(el('small', 'pk-why', 'There is not enough free space on the computer for this one.')); b.dataset.off = 1; b.disabled = true; }
      t.append(link); if (lang) t.append(lang);
      r.append(t, b); return r;
    }
    function langSelect(codes) {
      const s = el('select', 'text-input pk-lang'), names = typeof Intl !== 'undefined' && Intl.DisplayNames ? new Intl.DisplayNames([navigator.language || 'en'], { type: 'language' }) : null;
      for (const c of codes) { const o = el('option', null, names ? (names.of(c) || c) : c); o.value = c; s.append(o); }
      s.value = codes.includes('en') ? 'en' : codes[0]; s.setAttribute('aria-label', 'Language it speaks'); return s;
    }
    async function install(p, name, language) {
      let r = null;
      if (!await Suggest.press(p.id, async () => { r = await post(res.install || '/gw/picker/install', language ? { id: p.id, feature, language } : { id: p.id, feature }) || {}; return r.id || ((r.tasks || []).length ? '' : null); })) return;
      UI.skipped = [].concat(UI.skipped || []).filter(x => x !== feature);
      const repl = feature === 'video' && UI.labels && UI.labels.video ? ` It replaces ${UI.labels.video} as the video model; those files stay on the computer.` : '';   // one video profile (gw\picker.ps1)
      toast((r.id || (r.tasks || []).length ? `Downloading ${name}${come(p) ? ` (${Suggest.sz(come(p))})` : ''}. Studio can use it once it's done; it keeps going if you close this.` : `${name} is ready. Reload the page to use it.`) + repl, 'ok', 5200);
      if (opts.onStarted) opts.onStarted(name);
    }
    function draw() {
      const out = [], src = SOURCE[res.source];
      if (res.source === 'none' || res.error) {
        out.push(el('div', 'ag-empty', res.error || 'The search found nothing.'), btnEl('Try again', () => load(true)));
        if (res.families && res.families.length) out.push(el('small', 'md-note', 'Model families Northstar can set up: ' + res.families.map(f => f.label).join(', ') + '.'));
        fill(...out); return;
      }
      const acts = el('div', 'pk-acts');
      if (res.engine === false) {   // the engine itself isn't installed: nothing to download a model for yet
        const p = Install.part(key);
        out.push(el('div', 'ag-empty', p ? Install.wait(p.key) + (p.state === 'failed' ? ' Setup\'s Your computer step says why.' : ' Its models show up here by themselves when it is in.')
          : 'This feature isn\'t added yet. Its models show up here once it is in.'));
        const come = e => { if (!box.isConnected) document.removeEventListener('northstar-install', come); else if (e.detail.came.includes(key)) { document.removeEventListener('northstar-install', come); load(true); } };
        document.addEventListener('northstar-install', come);
        const again = btnEl('Check again', () => load(true));
        acts.append(p ? again : btnEl('Add it' + Install.size(key), async e => { e.target.disabled = true; if (await Install.act(key, 'add')) { draw(); if (key === 'image') load(); } else e.target.disabled = false; }, 'btn primary'), btnEl('Skip this feature', skip, 'btn')); out.push(acts);
        fill(...out); return;
      }
      const picks = Suggest.half(res.picks || [], sw), top = three(picks, res.families);
      out.push(el('small', 'md-note', `Found on ${src} for ${res.vram_gb ? `a graphics card with ${res.vram_gb} GB` : 'this computer'}. ` + (res.note || (feature === 'upscale' ? 'Each upscaler is one small file, from its maker\'s own page where there is one.' : 'Sizes count everything that the model needs.'))));
      if (top.length) for (const { size, p, about } of top) out.push(row(p, size, about));
      else out.push((res.picks || []).length ? Suggest.noneHere(`${NOUN[feature] || ''} model`, sw) : el('div', 'ag-empty', 'The search found no model this time.'));
      const place = p => ['well', 'slowly', '', 'no'].indexOf(Rank.runs(p));
      const shown = new Set(top.map(x => x.p.id)), rest = picks.filter(p => !shown.has(p.id)).sort((a, b) => place(a) - place(b) || (b.downloads || 0) - (a.downloads || 0));
      if (rest.length) {
        const d = el('details', 'wc-more pk-more'), s = el('summary', null, `Show more (${rest.length})`); d.open = more; d.ontoggle = () => { more = d.open; };
        d.append(s); for (const p of rest) d.append(row(p)); out.push(d);
      }
      const bad = (res.families || []).filter(f => !f.ok);
      if (bad.length) out.push(el('small', 'md-note', 'Not found this time: ' + bad.map(f => `${f.label} (${f.why})`).join('; ')));
      acts.append(btnEl('Search again', () => load(true)), btnEl('Skip this feature', skip, 'btn'));
      if (res.own !== false) out.push(own());   // Music and Voice: their engine loads only its own models
      out.push(acts);
      fill(...out);
    }
    // Use my own: a model page link, checked against one family's rules (which files its engine can load).
    function own() {
      const d = el('details', 'wc-more pk-own'), s = el('summary', null, 'Use my own'), fam = el('select', 'text-input'), url = el('input', 'text-input'), go = btnEl('Check it', check), list = el('div');
      for (const f of res.families || []) { const o = el('option', null, f.label); o.value = f.id; fam.append(o); }
      fam.setAttribute('aria-label', 'Kind of model'); url.placeholder = 'https://huggingface.co/owner/model'; url.setAttribute('aria-label', 'Model page link'); url.spellcheck = false; url.autocomplete = 'off';
      d.append(s, el('small', 'md-note', 'Paste the page of a model of one of these kinds (a fine-tune or another quantization). Northstar checks that its engine can load the files.' + (feature === 'upscale' ? ' An upscaler file you already have goes in through Settings > Add a model (Image & video, folder upscale_models), then Use for Upscale.' : '')), fam, url, go, list);
      async function check() {
        go.disabled = true; list.replaceChildren(el('div', 'ag-empty', 'Checking…'));
        try {
          const r = await req(`/gw/picker?feature=${feature}&family=${encodeURIComponent(fam.value)}&repo=${encodeURIComponent(url.value.trim())}`);
          list.replaceChildren(...(r.picks && r.picks.length ? r.picks.map(p => row(p, '', '', true)) : [el('div', 'ag-empty', r.error || 'No file there that this kind of model can load.')]));
        } catch (e) { list.replaceChildren(el('div', 'ag-empty', e.message)); }
        go.disabled = false;
      }
      return d;
    }
    async function skip() {
      try { const r = await post('/gw/picker/skip', { feature, skip: true }); UI.skipped = r.skipped; toast('Skipped. You can add a model later in Settings.', 'info', 3200); if (opts.onSkip) opts.onSkip(); }
      catch (e) { toast(e.message, 'error', 5200); }
    }
    load(false);
  }
  return { mount, three };
})();
