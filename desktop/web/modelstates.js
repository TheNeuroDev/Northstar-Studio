// Northstar page: what each Studio mode shows for the models you have (no fixed set of choices). None: an "Add a model"
// card in place of the composer, and a mode you skipped hides its tab. One: no switch, the model's name shows. Two or
// more: a switch of names, a dropdown from four. ModelStates.sync() runs with syncGo() and redraws only on a change.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
const ModelStates = (() => {
  // Keys of /gw/status installed that are parts, not image profiles (an image profile's key is its models.json name).
  const PARTS = new Set(['llm', 'image_engine', 'edit', 'upscale', 'voice', 'speech', 'music', 'voice_model', 'music_model', 'code', 'clip', 'cad', 'mesh', 'video']);
  const NAMES = { image: 'Image', edit: 'Edit', video: 'Video', voice: 'Voice', music: 'Music', clip: 'Clip', cad: '3D Models' };
  let sig = '';
  const skipped = () => [].concat(UI.skipped || []);
  const inst = () => (S.st && S.st.installed) || null;
  const noChat = i => i.llm === false && !Install.part('llm');
  const chatModel = () => !!(S.st && S.st.chat_model) && !noChat(inst() || {});
  // Clip and 3D Models run on Chat: its engine first, then a model for it.
  const needChat = i => noChat(i) ? ['Add Chat' + Install.size('llm'), () => Install.act('llm', 'add')] : ['Pick a Chat model', toSetup('model')];
  const imgReady = i => IMG_MODELS.filter(m => m[0] === UI.preloadProfile || i[engProfile(m[0])] !== false);
  const cadKinds = i => [i.cad !== false && chatModel() ? 'code' : '', i.mesh === true ? 'mesh' : ''].filter(Boolean);
  const toSetup = (step, feature) => () => Setup.open({ again: true, step, feature });

  // What a mode is missing: null when it has a model, else { title, text, acts: [[label, fn]] }.
  function missing(mode, i) {
    const key = ['image', 'edit', 'video'].includes(mode) ? 'image' : mode, dl = S.st && S.st.downloads, ip = Install.part(key);
    if (ip && !(mode === 'cad' && cadKinds(i).length)) return ip.state === 'failed'
      ? { title: `${ip.label} could not be installed`, text: 'Setup\'s Your computer step says why, and tries again.', acts: [['Open setup', toSetup('pc')]] }
      : { title: `${ip.label} is being installed`, text: `${Inside ? 'Progress is shown in Activity.' : 'The star at the top shows how far it is.'} You can use it as soon as it is in.`, acts: [] };
    const wait = (what) => ({ title: `Your ${what} is downloading`, text: 'Studio can use it once it finishes. The download keeps going if you close this page.', acts: [] });
    const add = [`Add it${Install.size(key)}`, () => Install.act(key, 'add')];
    if (key === 'image' && i.image_engine === false) return { title: 'Pictures and video aren\'t added yet', text: 'They run stable-diffusion.cpp on your computer, with a model you pick after it.', acts: [add] };
    if (mode === 'image') {
      if (imgReady(i).length) return null;
      if (dl) return wait('image model');
      if (!IMG_MODELS.length && Object.keys(i).some(k => i[k] === true && !PARTS.has(k) && k !== UI.editProfile))
        return { title: 'Your image model is ready', text: 'Reload the page to start using it.', acts: [['Reload', () => location.reload()]] };
      return { title: 'No image model yet', text: 'Pick one that fits your computer. ' + BRAND.appName + ' searches for current models and downloads the one you choose.', acts: [['Find an image model', toSetup('studio')]] };
    }
    if (mode === 'video') {   // searched live like Image (setup's Your Studio step, picker.js)
      if (i.video !== false) return UI.labels && !UI.labels.video ? { title: 'Your video model is ready', text: 'Reload the page to start using it.', acts: [['Reload', () => location.reload()]] } : null;
      if (dl) return wait('video model');
      return { title: 'No video model yet', text: 'Pick one that fits your computer. ' + BRAND.appName + ' searches for current models and downloads the one you choose.', acts: [['Find a video model', toSetup('studio', 'video')]] };
    }
    if (mode === 'edit') {
      if (i[mode] !== false) return null;
      if (dl) return wait(mode + ' model');
      return { title: 'No edit model yet', text: 'Pick one that fits your computer. ' + BRAND.appName + ' searches for current editing models and downloads the one you choose.', acts: [['Find an edit model', toSetup('studio', 'edit')]] };
    }
    if (mode === 'voice' || mode === 'music') {   // the engine (setup's Your computer step), then one of its models (Your Studio)
      const eng = mode === 'voice' ? 'Chatterbox' : 'ACE-Step 1.5';
      if (i[mode] === false) return { title: `${NAMES[mode]} isn't added yet`, text: `${NAMES[mode]} runs ${eng} on your computer, with a model you pick after it.`, acts: [add] };
      if (i[mode + '_model'] !== false) return null;
      if (dl) return wait(mode + ' model');
      return { title: `No ${mode} model yet`, text: `Pick one of ${eng}'s models that fits your computer. ` + BRAND.appName + ' looks up the current ones and downloads the one you choose.', acts: [[`Find a ${mode} model`, toSetup('studio', mode)]] };
    }
    if (mode === 'clip') {
      const eng = i.clip !== false, chat = chatModel();
      if (eng && chat) return null;
      const acts = []; if (!eng) acts.push(add); if (!chat) acts.push(needChat(i));
      return { title: 'Clip needs ' + (!eng && !chat ? 'two things' : 'one more thing'),
        text: !eng && !chat ? 'Clip needs its engine to find the words and a Chat model to pick the best moments.' : !eng ? 'Clip needs its engine to find the words in a video.' : noChat(i) ? 'Clip needs Chat to pick the best moments.' : 'Clip needs a Chat model to pick the best moments.', acts };
    }
    if (mode === 'cad') {
      if (cadKinds(i).length) return null;
      const acts = chatModel() ? [add] : [needChat(i)];
      return { title: 'Nothing to make 3D models with yet',
        text: (chatModel() ? 'CAD code needs CadQuery.' : noChat(i) ? 'CAD code uses Chat, which isn\'t added yet.' : 'CAD code uses your Chat model, and none is picked yet.') + ' You can also add your own mesh model (docs/INSTALL.md, step 6d).', acts };
    }
    return null;
  }

  function card(mode, miss) {
    const box = el('div', 'add-model'); box.setAttribute('role', 'status');
    box.append(el('h3', null, miss.title), el('p', null, miss.text));
    const row = el('div', 'add-model-acts');
    miss.acts.forEach(([label, fn], k) => { const b = el('button', 'btn' + (k ? '' : ' primary inline'), label); b.type = 'button'; b.onclick = fn; row.append(b); });
    if (miss.acts.length) {
      const s = el('button', 'btn', 'Skip ' + NAMES[mode]); s.type = 'button';
      s.title = 'Hide ' + NAMES[mode] + ' from Studio until you add a model';
      s.onclick = async () => {
        try { const r = await post('/gw/picker/skip', { feature: mode, skip: true }); UI.skipped = r.skipped; toast(NAMES[mode] + ' is hidden until you add a model.', 'info', 3600); sync(true); }
        catch (e) { toast(e.message, 'error', 5200); }
      };
      row.append(s);
    }
    box.append(row); return box;
  }

  // Image's switch: hidden with one model (its name shows beside Model), buttons up to three, a dropdown from four.
  function imageSwitch() {
    const seg = $('#imgModel'), n = IMG_MODELS.length;
    seg.hidden = n < 2;
    // With one model and no name beside Model (the name sits in the card title), hide the whole field, not just the switch.
    const fld = seg.closest('.field'); if (fld && !fld.contains($('#imgModelNote'))) fld.hidden = n < 2;
    if (n === 1 && !$('#imgModelNote').textContent) $('#imgModelNote').textContent = IMG_MODELS[0][1];
    if (n >= 4 && !seg._select) {
      const sel = el('select', 'cad-select'); sel.setAttribute('aria-label', 'Image model');
      for (const [key, label] of IMG_MODELS) sel.append(new Option(label, key));
      sel.onchange = () => { cfg.image.model = sel.value; save(); syncComposer(); };
      seg.replaceWith(sel); sel.id = 'imgModel'; sel._select = true;
    }
    const s = $('#imgModel'); if (s._select && s.value !== cfg.image.model) s.value = cfg.image.model;
  }
  // Edit's switch: from two edit models (setup's edit picks), names in a dropdown in place of the model's name.
  function editSwitch() {
    if (EDIT_MODELS.length < 2 || $('#editModel')) return;
    const name = $('.panel[data-panel="edit"] .panel-head .model'); if (!name) return;
    const sel = el('select', 'cad-select'); sel.id = 'editModel'; sel.setAttribute('aria-label', 'Edit model');
    for (const [key, label] of EDIT_MODELS) sel.append(new Option(label, key));
    sel.value = EDIT_PROFILE;
    sel.onchange = () => {
      if (!useEditModel(sel.value)) return;
      cfg.edit.model = sel.value; cfg.edit.steps = stepRange(EDIT_PROFILE)[2]; save(); syncComposer();
    };
    name.replaceWith(sel);
  }
  // 3D: the CAD code / Mesh switch only when both can run; with one, that one is used.
  function cadSwitch(i) {
    const kinds = cadKinds(i), f = $('#cadKind').closest('.field');
    f.hidden = kinds.length < 2;
    if (kinds.length === 1 && cfg.cad.kind !== kinds[0]) { cfg.cad.kind = kinds[0]; save(); if (kinds[0] === 'mesh' && typeof cadLoadMesh === 'function') cadLoadMesh(); return true; }
    return false;
  }

  function sync(force) {
    const i = inst(); if (!i) return;
    imageSwitch(); editSwitch();
    const sk = skipped(), state = {};
    for (const m of MODES) state[m.key] = missing(m.key, i);
    const s = JSON.stringify([state, sk, cadKinds(i), IMG_MODELS.length, cfg.mode]);
    if (s === sig && !force) return; sig = s;
    for (const m of MODES) {
      const miss = state[m.key], p = $(`.panel[data-panel="${m.key}"]`); if (!p) continue;
      const old = p.querySelector(':scope > .add-model'); if (old) old.remove();
      p.classList.toggle('no-model', !!miss);
      if (miss) p.prepend(card(m.key, miss));
      const tab = $(`#modes [data-mode="${m.key}"]`); if (tab) tab.hidden = !!miss && sk.includes(m.key);
    }
    const changed = cadSwitch(i);
    const shown = MODES.filter(m => { const t = $(`#modes [data-mode="${m.key}"]`); return !t || !t.hidden; });
    if (shown.length && !shown.some(m => m.key === cfg.mode)) setMode(shown[0].key, false);
    else if (changed) syncComposer();
    $('.composer').classList.toggle('no-model', !!state[cfg.mode]);   // no Generate button under an Add a model card
  }
  return { sync, missing };
})();
