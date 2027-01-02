// What each Studio mode shows for the models you have (desktop/web/modelstates.js), in a bare page with stand-ins for
// the page's other scripts. No desktop, no gateway.
//   node tests\model_states_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)
// Checks: one image model hides the switch, two show it, four make a dropdown; no model shows an Add a model card (with
// a Reload card after a download, a "downloading" card while one runs); Skip hides the tab and opens the next mode; a
// skipped mode with a model keeps its tab; Clip and 3D name a missing Chat model; 3D's CAD code / Mesh switch shows only
// when both can run. Voice and Music: no engine sends you to Your PC, an engine with no model picked to Your Studio.
// when both can run. Edit: no edit model points at the edit picker; two make a switch of their names.
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium } = pw;
const fs = require('fs'), path = require('path');
const SRC = fs.readFileSync(path.join(__dirname, '..', 'desktop', 'web', 'modelstates.js'), 'utf8');
const MODES = ['image', 'edit', 'video', 'voice', 'music', 'clip', 'cad'];
const HTML = `<div id="modes">${MODES.map(m => `<button data-mode="${m}"></button>`).join('')}</div>
<aside class="composer">${MODES.map(m => `<div class="panel" data-panel="${m}">${m === 'edit' ? '<div class="panel-head"><h2>Edit</h2><span class="model" data-label="edit">Edit model</span></div>' : ''}${m === 'image' ? '<div class="field"><div class="label"><span>Model</span><span id="imgModelNote"></span></div><div class="seg" id="imgModel"><button></button></div></div>' : ''}${m === 'cad' ? '<div class="field" id="kf"><div class="seg" id="cadKind"></div></div>' : ''}<div class="field"><p>form</p></div></div>`).join('')}
<div class="go-wrap"></div></aside>`;
let fails = 0; const check = (ok, n) => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${n}`); if (!ok) fails++; };
(async () => {
  let browser; try { browser = await chromium.launch({ channel: process.env.PW_CHANNEL || 'msedge' }); } catch { browser = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {}); }
  const page = await require('./arrive')(browser.newPage());
  const errs = []; page.on('pageerror', e => errs.push(String(e)));
  async function open(picker, installed, extra = {}) {
    await page.setContent(HTML);
    await page.addScriptTag({ content: `var calls = []; var UI = ${JSON.stringify(Object.assign({ picker }, extra.ui || {}))}; var IMG_MODELS = UI.picker;
      var S = { st: ${JSON.stringify(Object.assign({ installed, chat_model: 'Chat model', downloads: 0 }, extra.st || {}))} };
      var cfg = { mode: 'image', image: { model: (UI.picker[0] || [''])[0] }, cad: { kind: 'code' }, edit: { model: '', steps: 40 } };
      var EDIT_MODELS = UI.editModels || []; var EDIT_PROFILE = UI.editProfile || ''; var PROFILE_LABEL = {};
      var useEditModel = k => { const m = EDIT_MODELS.find(x => x[0] === k); if (!m) return false; EDIT_PROFILE = k; PROFILE_LABEL.edit = m[1]; return true; };
      var stepRange = k => ({ kontext: [10, 40, 24], klein: [2, 12, 4] })[k] || [4, 60, 20];
      var MODES = ${JSON.stringify(MODES.map(k => ({ key: k })))}; var BRAND = { appName: 'Northstar' };
      var Install = { part: k => (S.st.install || []).find(p => p.key === k) || null, size: k => k === 'code' ? '' : ' · 3.7 GB', act: (k, d) => calls.push('install ' + k + ' ' + d) };   // web/install.js
      var engProfile = m => m; var $ = s => document.querySelector(s); var $$ = s => [...document.querySelectorAll(s)];
      function el(t, c, x) { const n = document.createElement(t); if (c) n.className = c; if (x != null) n.textContent = x; return n; }
      var post = async (u, b) => { calls.push(u + ' ' + JSON.stringify(b)); return { skipped: [b.feature] }; };
      var toast = () => {}; var save = () => {}; var syncComposer = () => calls.push('compose');
      var setMode = m => { cfg.mode = m; calls.push('mode ' + m); ModelStates.sync(); };
      var Setup = { open: o => calls.push('setup ' + o.step + (o.feature ? ' ' + o.feature : '')) }; var Models = { open: () => calls.push('manage') };
      var cadLoadMesh = () => calls.push('mesh');\n` + SRC.replace(/^const ModelStates/m, 'var ModelStates') + '\nModelStates.sync();' });
  }
  const q = (sel, fn) => page.evaluate(([s, f]) => { const e = document.querySelector(s); return e ? new Function('e', 'return ' + f)(e) : null; }, [sel, fn]);
  const card = m => `[data-panel="${m}"] > .add-model`;
  const all = { qwen: true, edit: true, video: true, voice: true, music: true, clip: true, cad: true, mesh: false };
  const parts = Object.assign({}, all); delete parts.qwen;   // the parts, and no image profile
  await open([['qwen', 'Qwen Turbo', 'Qwen-Image Turbo, about 10 s']], all);
  check(await q('#imgModel', 'e.hidden') && !(await q(card('image'), '1')), 'one image model: no switch, no Add card');
  check(await q('#kf', 'e.hidden'), '3D with only CAD code: no CAD code / Mesh switch');
  await open([['a', 'A'], ['b', 'B']], Object.assign({}, all, { a: true, b: true }));
  check(!(await q('#imgModel', 'e.hidden')), 'two image models: the switch shows');
  await open([['a', 'A'], ['b', 'B'], ['c', 'C'], ['d', 'D']], Object.assign({}, all, { a: true, b: true, c: true, d: true }));
  check(await q('#imgModel', 'e.tagName + e.options.length') === 'SELECT4', 'four image models: a dropdown of their names');
  await open([], parts);
  check(/No image model yet/.test(await q(card('image'), 'e.textContent')) && await q('.composer', "e.classList.contains('no-model')"), 'no image model: an Add a model card, and no Generate button');
  await page.click(card('image') + ' button.primary');
  check((await page.evaluate('calls')).includes('setup studio'), 'Find an image model opens setup at Your Studio');
  await page.click(card('image') + ' .add-model-acts button:last-child'); await page.waitForTimeout(50);
  const c = await page.evaluate('calls');
  check(await q('[data-mode="image"]', 'e.hidden') && c.some(x => /picker\/skip.*"image"/.test(x)) && c.includes('mode edit'), 'Skip hides the Image tab and opens the next mode');
  await open([], Object.assign({}, parts, { zimage: true }));
  check(/ready/.test(await q(card('image'), 'e.textContent')), 'a model that finished before a reload: a Reload card');
  await open([], parts, { st: { downloads: 1 } });
  check(/downloading/.test(await q(card('image'), 'e.textContent')) && !(await q(card('image') + ' button', '1')), 'a download running: says so, no buttons');
  await open([['qwen', 'Q', '']], Object.assign({}, all, { video: false, voice: false }));
  check(/No video model/.test(await q(card('video'), 'e.textContent')) && /Voice isn/.test(await q(card('voice'), 'e.textContent')) && !(await q(card('music'), '1')), 'no video model and no voice: a card for each');
  await page.click(card('video') + ' button.primary');
  check((await page.evaluate('calls')).includes('setup studio video'), 'Find a video model opens setup at Your Studio, on Video');
  await open([['qwen', 'Q', '']], all, { ui: { labels: { qwen: 'Q' } } });
  check(/ready/.test(await q(card('video'), 'e.textContent')), 'a video model that finished before a reload: a Reload card');
  await open([['qwen', 'Q', '']], all, { ui: { labels: { qwen: 'Q', video: 'Wan 2.2 TI2V 5B Q8_0' } } });
  check(!(await q(card('video'), '1')), 'a video model the page knows: no card');
  await open([['qwen', 'Q', '']], Object.assign({}, all, { voice_model: false, music_model: false }));
  check(/No voice model yet/.test(await q(card('voice'), 'e.textContent')) && /No music model yet/.test(await q(card('music'), 'e.textContent')) && /ACE-Step 1\.5/.test(await q(card('music'), 'e.textContent')), 'engine there but no model picked: Voice and Music each say so, with their engine');
  await page.evaluate('calls.length = 0'); await page.click(card('music') + ' button.primary');
  check((await page.evaluate('calls')).includes('setup studio music') && /Find a music model/.test(await q(card('music') + ' button.primary', 'e.textContent')), 'Find a music model opens setup at Your Studio, on Music');
  await open([['qwen', 'Q', '']], Object.assign({}, all, { voice_model: false }), { st: { downloads: 1 } });
  check(/voice model is downloading/.test(await q(card('voice'), 'e.textContent')), 'a voice model downloading: says so');
  await open([['qwen', 'Q', '']], all, { ui: { skipped: ['music'] } });
  check(!(await q('[data-mode="music"]', 'e.hidden')), 'a skipped mode that has a model keeps its tab');
  await open([['qwen', 'Q', '']], Object.assign({}, all, { music: false }), { ui: { skipped: ['music'] } });
  check(await q('[data-mode="music"]', 'e.hidden'), 'a skipped mode with no model hides its tab');
  await open([['qwen', 'Q', '']], all, { st: { chat_model: '' } });
  check(/Chat model/.test(await q(card('clip'), 'e.textContent')) && /Chat model/.test(await q(card('cad'), 'e.textContent')), 'no Chat model: Clip and 3D say so');
  await open([['qwen', 'Q', '']], Object.assign({}, all, { mesh: true }), { st: { chat_model: '' } });
  check(!(await q(card('cad'), '1')) && await page.evaluate('cfg.cad.kind') === 'mesh' && await q('#kf', 'e.hidden'), 'only a mesh model: 3D uses it, no switch');
  await open([['qwen', 'Q', '']], Object.assign({}, all, { mesh: true }));
  check(!(await q('#kf', 'e.hidden')), 'CAD code and a mesh model: the switch shows');
  await open([['qwen', 'Q', '']], Object.assign({}, all, { edit: false }));
  check(/No edit model yet/.test(await q(card('edit'), 'e.textContent')), 'no edit model: an Add a model card');
  await page.click(card('edit') + ' button.primary');
  check((await page.evaluate('calls')).includes('setup studio edit'), 'Find an edit model opens setup at Your Studio, on Edit');
  await open([['qwen', 'Q', '']], Object.assign({}, all, { edit: false }), { st: { downloads: 1 } });
  check(/downloading/.test(await q(card('edit'), 'e.textContent')), 'an edit model downloading: says so');
  await open([['qwen', 'Q', '']], all, { ui: { editModels: [['kontext', 'FLUX.1 Kontext Q4_K_M']], editProfile: 'kontext' } });
  check(!(await q('#editModel', '1')) && await q('[data-panel="edit"] .model', 'e.textContent') === 'Edit model', 'one edit model: its name, no switch');
  await open([['qwen', 'Q', '']], all, { ui: { editModels: [['kontext', 'FLUX.1 Kontext Q4_K_M'], ['klein', 'FLUX.2 Klein 4B']], editProfile: 'klein' } });
  check(await q('#editModel', 'e.tagName + e.options.length + e.value') === 'SELECT2klein' && !(await q('[data-panel="edit"] .model', '1')), 'two edit models: a switch of their names, on the one in use');
  await page.selectOption('#editModel', 'kontext');
  check(await page.evaluate('EDIT_PROFILE + cfg.edit.model + cfg.edit.steps + PROFILE_LABEL.edit') === 'kontextkontext24FLUX.1 Kontext Q4_K_M', 'switching edit model: Edit runs it, with its own step default');
  check(!errs.length, 'no script errors' + (errs.length ? ': ' + errs.join(' | ') : ''));
  // Still being installed (web/install.js): says so, offers nothing to install; a failure leads to setup.
  await open([['qwen', 'Qwen']], { ...all, voice: false, voice_model: false }, { st: { install: [{ key: 'voice', label: 'Voice', state: 'running' }] } });
  check(/Voice is being installed/.test(await q(card('voice'), 'e.textContent')) && !(await q(card('voice'), 'e.querySelectorAll("button").length')), 'a part that is being installed says so, with no button');
  await open([['qwen', 'Qwen']], { ...all, voice: false, voice_model: false }, { st: { install: [{ key: 'voice', label: 'Voice', state: 'failed' }] } });
  check(/Voice could not be installed/.test(await q(card('voice'), 'e.textContent')) && /Open setup/.test(await q(card('voice'), 'e.textContent')), 'one that failed leads to setup');
  // Not added: one press adds it, and the button says what it downloads. Pictures, Edit and Video share an engine.
  await open([], { ...parts, voice: false, voice_model: false, image_engine: false, edit: false, video: false });
  await page.click(card('voice') + ' button.primary');
  check(/^Add it · 3\.7 GB$/.test(await q(card('voice') + ' button.primary', 'e.textContent')) && (await page.evaluate('calls')).includes('install voice add'), 'a part that isn\'t added: a button that adds it, with its size');
  check((await Promise.all(['image', 'edit', 'video'].map(m => q(card(m), 'e.textContent')))).every(t => /aren't added yet/.test(t) && /Add it/.test(t)), 'pictures, Edit and Video: their one engine first');
  await page.click(card('video') + ' button.primary'); check((await page.evaluate('calls')).includes('install image add'), 'and that adds the engine they share');
  // Chat left out: Clip and 3D Models offer Chat first, with its size, not a model for it.
  await open([], { ...parts, llm: false, clip: true, cad: true });
  check((await Promise.all(['clip', 'cad'].map(m => q(card(m), 'e.textContent')))).every(t => /Add Chat · 3\.7 GB/.test(t) && !/Pick a Chat model/.test(t)), 'Chat left out: Clip and 3D Models offer to add it');
  await page.click(card('clip') + ' button.primary'); check((await page.evaluate('calls')).includes('install llm add'), 'and one press adds it');
  await browser.close();
  console.log(fails ? `${fails} check(s) failed` : 'all ok'); process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
