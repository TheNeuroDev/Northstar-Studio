// Northstar page: this page inside the new frame (frame.html). The frame has the top bar, the sections, Status, Activity and the
// messages, so here they are hidden (inside.css), and this file tells the frame what it should show: the title, the tabs, the buttons,
// how many windows are open. Opened by itself (no frame, or as a full page with ?full=1) the page is as before.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
const Inside = (() => {
  const how = new URLSearchParams(location.search), root = document.documentElement;
  let frame = null; try { frame = how.has('inside') && parent !== window ? parent.NorthstarFrame : null; } catch {}   // another site's page around this one is no frame
  if (!frame) { outside(); return null; }
  root.classList.add('inside');
  VoiceControl.show(false, { quiet: true });   // out of sight until it works; it comes back in 1.1

  /* ---------------- what the frame shows for this page ---------------- */
  const D = { talk: '<path d="M4 10v4M8 7v10M12 4v16M16 7v10M20 10v4"/>', pen: '<path d="M4 20l4.5-1 10-10a2.1 2.1 0 00-3-3l-10 10L4 20z"/>', set: '<path d="M4 7h10M18 7h2M4 17h4M12 17h8"/><circle cx="16" cy="7" r="2"/><circle cx="10" cy="17" r="2"/>' };
  const ACTS = [{ k: 'new', l: 'New chat', i: D.pen, on: '#chatNewBtn' }, { k: 'talk', l: 'Voice chat', i: D.talk, on: '#voiceChatBtn' }, { k: 'set', l: 'Chat settings', i: D.set, on: '#chatSetBtn' }];
  const inProject = () => $('#codeView').dataset.state === 'workspace', inCode = () => ['workspace', 'settings'].includes($('#codeView').dataset.state);   // a project, or Code's settings without one
  const tabs = () => V.view === 'studio' ? $('#modes') : V.view === 'code' && inProject() ? $('#wsTabs') : null;
  const keyOf = b => b.dataset.mode || b.dataset.tab;
  const narrow = matchMedia('(max-width: 900px)');   // from here on the list of chats is a drawer (code.css)
  // Everything of this page that lies over it, the last one on top: how to close each.
  function layers() {
    const l = [];
    if (V.view === 'code' && inCode()) l.push(() => $('#wsProjects').click());
    if (V.view === 'chat' && $('#chatRail').classList.contains('open')) l.push(() => $('#railClose').click());
    if (!$('#talkView').hidden) l.push(() => $('#talkClose').click());
    for (const d of $$('dialog[open]')) l.push(() => d === $('#lb') ? closeLb() : d.close());
    return l;
  }
  let gallery = false;
  function tell() {
    const part = $('#modelsSheet').open ? 'manage' : V.view === 'studio' && gallery ? 'gallery' : '', box = part ? null : tabs(), list = box ? $$('button', box).filter(b => !b.hidden) : [], on = list.find(b => b.getAttribute('aria-selected') === 'true');
    frame.tell({
      view: V.view, part, title: part ? '' : V.view === 'chat' ? $('#chatTitle').textContent : V.view === 'code' && inCode() ? $('#wsName').textContent : '',
      menu: V.view === 'chat' && !part && narrow.matches, acts: V.view === 'chat' && !part ? ACTS.map(({ k, l, i }) => ({ k, l, i })) : [],
      tabs: list.map(b => ({ k: keyOf(b), l: [...b.childNodes].filter(n => n.nodeType === 3 || n.tagName === 'SPAN' && !n.className).map(n => n.textContent).join('').trim(), i: (b.querySelector('svg') || {}).innerHTML || '' })), tab: on ? keyOf(on) : '',
      over: layers().length, full: !$('#welcome').hidden || !$('#talkView').hidden || $('#lb').open,
    });
  }
  let due = false; const later = () => { if (!due) { due = true; queueMicrotask(() => { due = false; tell(); }); } };
  const eye = new MutationObserver(later), watch = (e, o) => eye.observe(e, o);
  watch(document.body, { attributes: true, attributeFilter: ['data-view'] });
  for (const d of $$('dialog')) watch(d, { attributes: true, attributeFilter: ['open'] });
  for (const s of ['#talkView', '#welcome', '#chatRail', '#codeView']) watch($(s), { attributes: true, attributeFilter: ['hidden', 'class', 'data-state'] });
  for (const s of ['#modes', '#wsTabs']) watch($(s), { attributes: true, attributeFilter: ['aria-selected', 'hidden'], subtree: true, childList: true });
  for (const s of ['#chatTitle', '#wsName']) watch($(s), { childList: true, characterData: true, subtree: true });
  narrow.addEventListener('change', later);
  // Which of the two you look at in Studio: the workplace or the gallery under it.
  new IntersectionObserver(l => { const is = l.at(-1).isIntersecting; if (is !== gallery) { gallery = is; later(); } }, { rootMargin: '-45% 0px -54% 0px' }).observe($('#archive'));

  /* ---------------- what the frame asks for ---------------- */
  const answers = {
    show(at) {
      for (const d of $$('dialog[open]')) d.close();
      if (at === 'manage') todays();
      else if (at === 'gallery') { if (V.view !== 'studio') applyView('studio'); gallery = true; $('#archive').scrollIntoView({ behavior: 'instant' }); }
      else if (at === 'studio' && V.view === 'studio') scrollTo({ top: 0, behavior: root.dataset.motion === 'full' ? 'smooth' : 'instant' });
      else if (at !== V.view) { goView(at, { user: true }); if (at === 'studio') gallery = false; }
      tell();
    },
    tab(k) { const b = $$('button', tabs() || root).find(b => keyOf(b) === k); if (b) b.click(); },
    act(k) { const a = ACTS.find(a => a.k === k); $(a ? a.on : k === 'cost' ? '#costPill' : '#notifyBtn').click(); },
    menu: () => $('#railBtn').click(),
    back() { const l = layers(); if (l.length) l.at(-1)(); },
    status() { if (!document.hidden) pollNow(); },
    setup: o => Setup.open({ again: true, ...o }),
    look({ text, motion, shades = {} }) { root.dataset.motion = motion; for (const k in shades) root.style.setProperty(k, shades[k]); size(text); },
    color(c) { root.dataset.accent = ''; root.style.setProperty('--accent', c); },
    log: Dbg.log, tell,
  };

  // Manage: a section of the frame's own once it is switched on. What leads there from this page (setup, Studio's tips) goes there.
  const todays = $('#railManage').onclick;
  if (root.dataset.manage) { const was = Models.open; Models.open = o => frame.open('manage', o && o.add ? { at: 'models', add: o.add } : {}) || was(o); $('#railManage').onclick = () => Models.open(); }

  /* ---------------- one status for both ---------------- */
  // The frame hears how things stand as it happens; this page takes that instead of asking for itself.
  const ownStatus = api.status; let at = null;
  api.status = async () => { const st = frame.status(); return st || ownStatus(); };
  function pollNow() { const st = frame.status(); if (st && st !== at) { at = st; tickStatus(); } }

  window.Live = { on: frame.hear };

  /* ---------------- messages go to the frame ---------------- */
  // There they lie over open windows too, cover no button, and one that says what went wrong stays until it is closed.
  toast = (msg, kind = 'ok', ms = 0, action) => {   // eslint-disable-line no-func-assign
    // Something went wrong, or is it only a word about what to do first ("Use a whole number from 1 to 99.")? That one goes by itself.
    const bad = kind === 'error', words = bad ? plainError(msg) : msg, wrong = bad && (words !== String(msg) || /error|fail|could ?n.t|could not|did ?n.t|did not|refused|stopped|HTTP|[:\\]/i.test(msg));
    if (bad) Dbg.log('error shown: ' + errorKind(msg));
    frame.say(words, { kind, details: wrong ? String(msg) : '', action: action ? { label: action.label, run: action.fn } : null, seconds: ms > 5000 ? ms / 1000 : 0 });
  };

  /* ---------------- into the line ---------------- */
  // Generate flies to Activity once your computer has written the job down.
  for (const k of ['submit', 'tts', 'music', 'upscale']) { const was = api[k]; api[k] = async (...a) => { const r = await was(...a); if (lineOn()) { const b = $('#goBtn'); frame.fly(b.offsetParent ? b.getBoundingClientRect() : null, b.textContent.trim().split('\n')[0].slice(0, 24)); } return r; }; }

  /* ---------------- Chat's message box on a phone ---------------- */
  // One slim row until you write. Then, or after a press on its middle button, the row with Think, Search and the model is there too.
  {
    const box = $('.chat-box'), input = $('#chatInput'), slim = matchMedia('(max-width: 640px)');
    const more = el('button', 'icon-btn more-btn'); more.type = 'button'; more.title = 'Think, search and model'; more.setAttribute('aria-label', more.title); more.setAttribute('aria-expanded', 'false');
    more.innerHTML = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true">${D.set}</svg>`;
    $('#micBtn').before(more);
    let open = false, soon = 0;
    const fits = () => slim.matches && !open && !input.value && !$('#attachRow').children.length && $('#editChip').hidden && document.activeElement !== input && $('#modelPop').hidden;
    const set = () => { clearTimeout(soon); box.classList.toggle('slim', fits()); more.setAttribute('aria-expanded', open); };
    const later = () => { clearTimeout(soon); soon = setTimeout(set, 250); };   // not while a finger is still on one of its buttons
    more.onclick = () => { open = true; set(); $('#thinkBtn').focus(); };
    input.addEventListener('focus', set); input.addEventListener('input', set); input.addEventListener('blur', later);
    document.addEventListener('pointerdown', e => { if (open && !box.contains(e.target)) { open = false; later(); } });
    box.addEventListener('keydown', e => { if (e.key === 'Escape' && open && $('#modelPop').hidden) { open = false; set(); if (box.classList.contains('slim')) more.focus(); } });
    new MutationObserver(later).observe($('#attachRow'), { childList: true });
    new MutationObserver(later).observe($('#editChip'), { attributes: true, attributeFilter: ['hidden'] });
    new MutationObserver(later).observe($('#modelPop'), { attributes: true, attributeFilter: ['hidden'] });
    $('#sendBtn').addEventListener('click', later); $('#msgs').addEventListener('click', later); slim.addEventListener('change', set); setTimeout(set); requestAnimationFrame(set);
  }

  /* ---------------- text size ---------------- */
  // This page's sizes are in pixels. Each one in the stylesheets is multiplied, and only text: boxes keep their size.
  let now = 1; const sizes = new Map();
  function size(f) {
    if (f === now) return; now = f;
    const go = rules => { for (const r of rules) { if (r.cssRules) go(r.cssRules); const s = r.style; if (!s) continue; const px = sizes.get(r) || (s.fontSize.endsWith('px') ? parseFloat(s.fontSize) : 0); if (!px) continue; sizes.set(r, px); s.fontSize = Math.round(px * f * 100) / 100 + 'px'; } };
    for (const s of document.styleSheets) { try { go(s.cssRules); } catch {} }
  }
  { const b = el('button', 'btn', 'Theme color, environment, text size and motion'); b.type = 'button'; b.onclick = () => { $('#modelsSheet').close(); frame.settings(); };
    const s = el('section'); s.append(el('h4', null, 'Appearance'), b); $('#modelsSheet .md-body').prepend(s); }
  addEventListener('keydown', e => { if (e.key === 'Escape' && !$('dialog[open]') && !e.defaultPrevented && $('#chatRail').classList.contains('open')) $('#railClose').click(); });
  frame.hello(answers); tell();
  return { ready: () => { tell(); frame.ready(); } };

  // Without the frame: the way into it while it is being tried, and the way back from a page of its own.
  function outside() {
    // The frame's kept page (sw.js) has no place where the old look is chosen. Its helper stays where it brings notifications: there it asks your computer for this page every time.
    if (!how.has('full') && navigator.serviceWorker) navigator.serviceWorker.getRegistrations().then(async l => { for (const r of l) if (!await r.pushManager?.getSubscription().catch(() => null)) r.unregister(); if (l.length) caches.delete('northstar-page'); }).catch(() => {});
    if (!root.dataset.frame) return;
    const b = el('button', 'btn', 'Try the new look on this device'); b.type = 'button';
    b.onclick = async () => { b.disabled = true; try { await post('/api/v1/frame', { use: 'new' }); history.replaceState(null, '', '/#' + V.view); location.reload(); } catch (e) { b.disabled = false; toast(e.message, 'error'); } };
    const s = el('section'); s.append(el('h4', null, 'New look'), b, el('small', 'md-note', 'A compact top bar and more room for the page. It can be reverted in Settings, under Appearance.'));
    if (!how.has('full')) { $('#modelsSheet .md-body').prepend(s); return; }
    // Studio and Code opened as pages of their own: everything else is in the frame.
    $('#views').addEventListener('click', e => { if (e.target.closest('[data-view="chat"]')) { e.stopPropagation(); location.href = '/#chat'; } }, true);
  }
})();
