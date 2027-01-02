// Manage sheet (rail > Manage, web/models.js): your files, and models: use, rename, delete, download, upload.
// Fake gateway that keeps state, no desktop.   node tests\models_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)
// Runs at desktop and phone size. Checks what each tap sends and what the sheet shows after it.
// Also Manage > Uninstall Northstar: the plan first, REMOVE to confirm, and only the command when not on the PC itself.
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const ORIGIN = 'http://northstar.test';
const UI = { version: 'v1.0.0 (abc1234)', labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model']], steps: { fast: [4, 12, 8, ''] }, engines: {},
  defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast', preloadProfile: 'fast' };
const STATUS = { engine: 'llm', ready: true, image: 'off', llm: true, code: true, chat_model: 'Test Chat', code_model: 'Test Chat', busy: 0,
  pending: 0, tasks: 0, saved: 0, running: [], installed: { fast: true, code: true } };
const GB = 1073741824;

function state() {
  return { sent: [], downloads: [], fit: false, un: { here: true, admin: true }, engine: { engine: 'llama', magnitude: { exe: '', found: 'C:\\U\\Magnitude CLI\\magnitude.exe', chat: '', code: '', port: 10100, quitForGpu: true, loadTimeoutSec: 900 } }, musicParts: [{ dir: 'turbo', name: 'music-turbo', bytes: 4 * GB }, { dir: 'lm-small', name: 'lm-small', bytes: GB }],
    llm: [{ path: 'chat-model-Q4_K_M.gguf', bytes: 20 * GB, parts: 1, vision: false, complete: true, used: ['Chat', 'Code'] },
          { path: 'example-35B-A3B-instruct-UD-IQ4_XS-quantized-spare-model.gguf', bytes: 9 * GB, parts: 2, vision: false, complete: true, used: [] },
          { path: 'Renamed Vision.gguf', bytes: GB / 2, parts: 1, vision: true, complete: true, used: ['Chat (vision)'] }],
    image: [{ path: 'diffusion_models/fast.safetensors', bytes: 12 * GB, parts: 1, vision: false, complete: true, used: ['Image: Test Fast (Fast, Edit)'] },
            { path: 'vae/fast-vae.safetensors', bytes: GB / 4, parts: 1, vision: false, complete: true, used: ['Image: Test Fast (Fast, Edit)'] },
            { path: 'vae/old-vae.safetensors', bytes: GB / 4, parts: 1, vision: false, complete: false, used: [] },
            { path: 'diffusion_models/vid-high-Q4_K_M.gguf', bytes: 9 * GB, parts: 1, vision: false, complete: true, used: [] },
            { path: 'diffusion_models/vid-low-Q4_K_M.gguf', bytes: 9 * GB, parts: 1, vision: false, complete: true, used: [] },
            { path: 'upscale_models/picked-4x.pth', bytes: GB / 16, parts: 1, vision: false, complete: true, used: ['Upscale'] },
            { path: 'upscale_models/my-own.pth', bytes: GB / 16, parts: 1, vision: false, complete: true, used: [] }] };
}
function gateway(S) {
  return async route => {
    const r = route.request(), u = new URL(r.url()), p = u.pathname, m = r.method();
    const json = (o, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(o) });
    const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;
    if (file) {
      const f = path.join(WEB, file);
      if (!fs.existsSync(f)) return route.fulfill({ status: 404, body: '' });
      return route.fulfill({ status: 200, body: fs.readFileSync(f), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : 'text/html' });
    }
    if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify(UI) + ';' });
    if (p === '/gw/status') return json(STATUS);
    if (p === '/gw/gallery') return json({ items: [], count: 0 });
    // llmfit picks (gw\fit.ps1): not installed until "Get llmfit" is pressed.
    if (p === '/gw/models/fit') return json(!S.fit ? { installed: false, models: [] } : { installed: true, weekly: S.weekly !== false, system: { gpu: 'Test GPU', vram_gb: 12, ram_gb: 32 },
      models: [{ name: 'org/Small-4B', params: '4B', params_b: 4, moe: false, category: 'Chat', fit: 'perfect', run: 'gpu', score: 90, tps: 50, mem: 5, quant: 'Q8_0', ctx: 32768, date: '2026-01-01', license: 'mit', caps: [], repos: ['a/Small-4B-GGUF'] },
               { name: 'org/Big-35B-A3B', params: '35B', params_b: 35, moe: true, category: 'Multimodal', fit: 'good', run: 'moe_offload', score: 80, tps: 38, mem: 9, quant: 'Q6_K', ctx: 262144, date: '2026-06-01', license: 'apache-2.0', caps: ['vision', 'tool_use'], repos: ['b/Big-35B-A3B-GGUF', 'c/Big-35B-A3B-GGUF'] }] });
    if (p === '/gw/models/fit/catalog') { S.sent.push({ p }); return json({ ok: true, models: 24702 }); }
    if (p === '/gw/models/fit/weekly') { const body = JSON.parse(r.postData() || '{}'); S.sent.push({ p, body }); S.weekly = body.on; return json({ ok: true, weekly: body.on }); }
    if (p === '/gw/models/fit/install') { S.sent.push({ p }); S.fit = true; return json({ ok: true, version: 'v1.1.26' }); }
    if (p === '/gw/models/hf') { S.sent.push({ p, q: Object.fromEntries(u.searchParams) }); return json({ repo: u.searchParams.get('repo'), files: [
      { path: 'Big-35B-A3B-Q4_K_M.gguf', bytes: 20 * GB }, { path: 'Q6_K/Big-35B-A3B-Q6_K-00001-of-00002.gguf', bytes: 15 * GB }, { path: 'Q6_K/Big-35B-A3B-Q6_K-00002-of-00002.gguf', bytes: 13 * GB },
      { path: 'Big-35B-A3B-Q6_K_L.gguf', bytes: 29 * GB }, { path: 'mmproj-BF16.gguf', bytes: GB }, { path: 'mmproj-F16.gguf', bytes: GB }] }); }
    if (p === '/gw/use') { S.sent.push({ p, body: JSON.parse(r.postData() || '{}') }); return json({ ok: true, switching: true }, 202); }
    if (p === '/gw/uninstall') {
      const cmd = 'powershell -ExecutionPolicy Bypass -File "C:\\E\\tools\\uninstall.ps1"';
      if (m === 'GET') return json({ here: S.un.here, admin: S.un.admin, command: cmd, plan: 'Northstar uninstall: plan\n  scheduled tasks   Northstar Gateway\nNothing changed (plan only).' });
      const body = JSON.parse(r.postData() || '{}'); S.sent.push({ p, body });
      if (body.confirm !== 'REMOVE') return json({ error: 'Type REMOVE to confirm.' }, 400);
      if (!S.un.here) return json({ error: 'Northstar can only be removed on the PC that runs it.', command: cmd }, 403);
      return json({ ok: true }, 202);
    }
    if (p === '/gw/code/settings/apply') { S.applied = (S.applied || 0) + 1; return json({ ok: true, applying: true }, 202); }
    if (p.startsWith('/gw/models')) {
      const body = m === 'POST' && !p.endsWith('/upload') ? JSON.parse(r.postData() || '{}') : null;
      if (m === 'POST') S.sent.push({ p, body, q: Object.fromEntries(u.searchParams) });
      const list = k => (k === 'image' ? S.image : S.llm);
      if (p === '/gw/models/magnitude') { S.magReads = (S.magReads || 0) + 1; return json({ models: [{ id: 'hf:o/r/M-Q4_K_M.gguf', name: 'Big Model (Q4)', ctx: 131072 }, { id: 'local:small:1', name: 'Small Model', ctx: 32768 }] }); }
      if (p === '/gw/models/engine') {   // Chat & Code engine (gw\models.ps1 Handle-LlmEngine)
        if (m !== 'POST') return json(S.engine);
        if (body.engine === 'magnitude' && !(body.magnitude && body.magnitude.chat)) return json({ error: 'Pick a Magnitude model for Chat first.' }, 400);
        S.engine = { engine: body.engine, magnitude: Object.assign({}, S.engine.magnitude, body.magnitude || {}) };
        return json(Object.assign({ loaded: true }, S.engine));
      }
      if (p === '/gw/models') return json({ llm: { dir: 'C:\\E\\models', files: S.llm }, image: { dir: 'C:\\E\\image-models', folders: ['diffusion_models', 'vae'], files: S.image },
        free: 300 * GB, hf_token: false, downloads: S.downloads,
        engines: [{ key: 'music', label: 'Music engine models', path: 'C:\\E\\audio\\ace-step\\checkpoints', bytes: 10 * GB, used: 'Music', parts: S.musicParts },
                  { key: 'voice', label: 'Voice engine models (Hugging Face download cache)', path: 'C:\\U\\.cache\\huggingface\\hub', bytes: 4 * GB, used: 'Voice', parts: [{ dir: 'models--Org--voice-model', name: 'Org/voice-model', bytes: 4 * GB }] }],
        storage: [{ key: 'studio', label: 'Studio creations', path: 'C:\\N\\Studio', bytes: 5 * GB, files: 120 }, { key: 'chats', label: 'Chats', path: 'C:\\N\\Chats', bytes: 2e6, files: 9 },
                  { key: 'code', label: 'Code projects', path: 'C:\\N\\Code', bytes: 4e8, files: 300 }, { key: 'models', label: 'Chat and Code models', path: 'C:\\E\\models', bytes: 30 * GB, files: 4 }] });
      if (p === '/gw/models/use' && body.role === 'upscale') { for (const f of S.image) f.used = f.used.filter(x => x !== 'Upscale').concat(f.path === body.path ? 'Upscale' : []); return json({ ok: true, role: 'upscale', name: 'my-own' }); }
      if (p === '/gw/models/use') { for (const f of S.llm) { f.used = f.used.filter(x => x !== (body.role === 'chat' ? 'Chat' : 'Code')); if (f.path === body.path) f.used.push(body.role === 'chat' ? 'Chat' : 'Code'); } return json({ ok: true, name: body.path }); }
      if (p === '/gw/models/rename') { const f = list(body.kind).find(x => x.path === body.path); f.path = f.path.replace(/[^/]+$/, body.to); return json({ ok: true, path: f.path, code: f.used.includes('Code') }); }
      if (p === '/gw/models/engine-delete') { if (body.key === 'music' && !body.force && body.dir === 'turbo') return json({ error: 'in-use', used: [{ path: body.dir, used: ['Music'] }] }, 409); S.musicParts = S.musicParts.filter(x => x.dir !== body.dir); return json({ ok: true, deleted: [body.dir], failed: [] }); }
      if (p === '/gw/models/delete') {
        const L = list(body.kind), used = body.paths.map(x => L.find(f => f.path === x)).filter(f => f && f.used.length);
        if (used.length && !body.force) return json({ error: 'in-use', used: used.map(f => ({ path: f.path, used: f.used })) }, 409);
        for (const x of body.paths) L.splice(L.findIndex(f => f.path === x), 1);
        return json({ ok: true, deleted: body.paths, failed: [] });
      }
      if (p === '/gw/models/download') { S.downloads.push({ id: 'dl1', kind: body.kind, name: body.url.split('/').pop(), status: 'running', stage: 'downloading 1 GB of 4 GB', progress: 25 }); return json({ ok: true, task: 'dl1' }); }
      if (p === '/gw/models/cancel') { S.downloads[0].status = 'cancelled'; return json({ ok: true }); }
      if (p === '/gw/models/upload') { list(u.searchParams.get('kind')).push({ path: u.searchParams.get('name'), bytes: (r.postDataBuffer() || []).length, parts: 1, vision: false, complete: true, used: [] }); return json({ ok: true }); }
    }
    if (p === '/gw/chats') return json({ chats: [] });
    if (p === '/gw/memory') return json({ enabled: true, items: [] });
    if (p === '/gw/code/projects') return json({ projects: [], publicHost: 'northstar.test' });
    if (p.startsWith('/gw/') || p.startsWith('/llm/') || p.startsWith('/sdcpp/')) return m === 'GET' ? json({}) : json({ ok: true });
    return route.fulfill({ status: 404, body: '' });
  };
}

(async () => {
  const opts = { headless: true };
  let browser; try { browser = await chromium.launch({ ...opts, channel: 'msedge' }); } catch { browser = await chromium.launch(opts); }
  let fails = 0, runs = 0;
  const ok = (cond, name) => { runs++; if (!cond) fails++; console.log(`${cond ? 'ok  ' : 'FAIL'} ${name}`); };
  for (const [sz, ctxOpts] of [['desktop', { viewport: { width: 1400, height: 900 } }], ['phone', devices['iPhone 13']]]) {
    const S = state(), ctx = await browser.newContext(ctxOpts);
    await ctx.route('**/*', gateway(S));
    const page = await require('./arrive')(ctx.newPage()), errs = [];
    require('./settle')(page);
    page.on('pageerror', e => errs.push(e.message));
    await page.goto(ORIGIN + '/', { waitUntil: 'domcontentloaded' }); await page.waitForTimeout(1500);
    const last = () => S.sent[S.sent.length - 1] || {};
    const row = t => page.locator('#mdLlm .md-row, #mdImage .md-row').filter({ hasText: t });
    const grp = t => page.locator('#modelsSheet details.md-group').filter({ has: page.locator('summary b', { hasText: t }) });
    const openAll = async () => { await page.$$eval('#modelsSheet details.md-group', ds => ds.forEach(d => { d.open = true; })); await page.waitForTimeout(100); };
    ok(await page.locator('#railManage').isVisible(), `${sz}: Manage is in the rail`);
    await page.click('#railManage'); await page.waitForSelector('#mdLlm .md-group');
    ok(await page.locator('#modelsSheet').evaluate(d => d.open), `${sz}: Manage opens Models & files`);
    ok((await page.locator('#mdStorage .md-row').count()) === 4 && /300 GB free/.test(await page.textContent('#mdStorage')), `${sz}: your files and free space are listed`);
    ok(/Open Gallery/.test(await page.textContent('#mdStorage')), `${sz}: Studio creations link to the Gallery`);
    // Chat & Code engine: llama.cpp or Magnitude, with their pros and cons.
    await page.waitForSelector('#mdLlmEngine .seg button');
    ok(/llama\.cpp · in use/.test(await page.textContent('#mdLlmEngine .seg')) && /Loads fast/.test(await page.textContent('#mdLlmEngine')) && await page.locator('#mdEngSave').isDisabled(), `${sz}: the engine block shows llama.cpp in use, its pros and cons, nothing to save`);
    await page.click('#mdLlmEngine .seg button[data-eng="magnitude"]');
    ok(/twice as fast/.test(await page.textContent('#mdLlmEngine')) && !(await page.locator('#mdMagChat').count()) && await page.locator('#mdEngSave').isDisabled(), `${sz}: Magnitude shows its pros and cons, with no box to paste an ID in`);
    await page.waitForSelector('#mdLlm .md-row');
    ok((await page.locator('#mdLlm .md-row').count()) === 2 && !(await page.locator('#mdLlm .md-group').count()) && !(await page.locator('#mdLlm .md-inuse').count()), `${sz}: the model list shows Magnitude's models instead of the files, none in use yet`);
    await page.locator('#mdLlm .md-row', { hasText: 'Big Model' }).getByText('Use for Chat').click(); await page.waitForTimeout(400);
    ok(last().p === '/gw/models/engine' && last().body.engine === 'magnitude' && last().body.magnitude.chat === 'hf:o/r/M-Q4_K_M.gguf' && /Magnitude · in use/.test(await page.textContent('#mdLlmEngine .seg')), `${sz}: Use for Chat picks the model and the engine in one tap`);
    ok(await page.locator('#mdLlm .md-row', { hasText: 'Big Model' }).locator('.md-inuse').textContent() === 'In use · Chat, Code', `${sz}: the picked model is tagged In use for both`);
    await page.click('.toasts .t-act:has-text("Reload now")'); await page.waitForTimeout(300);
    ok(last().p === '/gw/use' && last().body.engine === 'llm', `${sz}: Reload now loads the model again with the new engine`);
    await page.locator('#mdLlm .md-row', { hasText: 'Small Model' }).getByText('Use for Code').click(); await page.waitForTimeout(400);
    ok(last().body.magnitude.chat === 'hf:o/r/M-Q4_K_M.gguf' && last().body.magnitude.code === 'local:small:1' && await page.locator('#mdLlm .md-row', { hasText: 'Small Model' }).locator('.md-inuse').textContent() === 'In use · Code', `${sz}: Code can use another Magnitude model`);
    await page.click('#mdLlmEngine .seg button[data-eng="llama"]'); await page.waitForSelector('#mdLlm .md-group');
    ok(await page.locator('#mdEngSave').isEnabled() && (await page.textContent('#mdEngSave')) === 'Use llama.cpp', `${sz}: tapping llama.cpp shows the files again and offers to switch back (Use llama.cpp, not Save)`);
    // Files sit under the model they belong to, models in use first with a green tag, the rest under "Not currently used".
    ok(!(await page.$$eval('#modelsSheet details.md-group', ds => ds.some(d => d.open))), `${sz}: models start folded`);
    ok(await grp('chat-model').locator('summary .md-inuse').textContent() === 'For llama.cpp · Chat, Code' && (await grp('chat-model').locator('.md-row').count()) === 2, `${sz}: a model and its vision file (even renamed) are one model; with Magnitude in use it's tagged For llama.cpp, not In use`);
    ok(await grp('chat-model').locator('summary .md-vision').textContent() === 'can see images', `${sz}: a model with a vision file is tagged "can see images"`);
    ok(!(await grp('example-35B-A3B-instruct-quantized-spare-model').locator('summary .md-vision').count()), `${sz}: a model without a vision file has no such tag`);
    const llmOrder = await page.$$eval('#mdLlm > *', ns => ns.map(n => n.classList.contains('md-sub') ? 'SUB' : n.dataset.name));
    ok(llmOrder.join('|') === 'chat-model|SUB|example-35B-A3B-instruct-quantized-spare-model', `${sz}: unused models come under Not currently used (${llmOrder.join('|')})`);
    ok(await grp('Test Fast').locator('summary .md-inuse').textContent() === 'In use · Fast, Edit' && (await grp('Test Fast').locator('.md-row').count()) === 2, `${sz}: an image model's files sit under the image setting that uses them`);
    ok(/Not currently used · 3 models · 18 GB/.test(await page.textContent('#mdImage .md-sub')) && (await grp('vid').locator('.md-row').count()) === 2, `${sz}: high/low parts of an unused model are grouped (${await page.textContent('#mdImage .md-sub')})`);
    ok(/Music engine models/.test(await page.textContent('#mdEngines')) && await page.locator('#mdEngines details').count() === 2 && (await grp('Voice engine').locator('summary .md-inuse').textContent()) === 'In use · Voice', `${sz}: voice and music engine models are listed with their tag`);
    const mine = grp('my-own'), picked = grp('picked-4x'); await mine.evaluate(d => { d.open = true; }); await picked.evaluate(d => { d.open = true; });
    ok(await mine.getByText('Use for Upscale').count() === 1 && !(await picked.getByText('Use for Upscale').count()) && !(await grp('vid').getByText('Use for Upscale').count()), `${sz}: your own upscaler has Use for Upscale; the one in use and other models don't`);
    await mine.getByText('Use for Upscale').click(); await page.waitForTimeout(400);
    ok(last().p === '/gw/models/use' && last().body.role === 'upscale' && last().body.path === 'upscale_models/my-own.pth' && await grp('my-own').locator('summary .md-inuse').textContent() === 'In use · Upscale', `${sz}: and then Upscale runs on it`);
    await page.locator('#mdEngines details').first().evaluate(d => { d.open = true; });
    const edel = page.locator('#mdEngines .md-row', { hasText: 'lm-small' }).locator('.ag-rm'); await edel.click(); await edel.click(); await page.waitForTimeout(400);
    ok(last().p === '/gw/models/engine-delete' && last().body.key === 'music' && last().body.dir === 'lm-small' && !(await page.locator('#mdEngines .md-row', { hasText: 'lm-small' }).count()), `${sz}: an engine model part can be deleted (2 taps)`);
    const tdel = page.locator('#mdEngines .md-row', { hasText: 'music-turbo' }).locator('.ag-rm'); await tdel.click(); await tdel.click(); await page.waitForTimeout(400);
    ok(!last().body.force && (await page.locator('#mdEngines .md-row', { hasText: 'music-turbo' }).count()) === 1 && /Music uses this/.test(await page.textContent('.toasts')), `${sz}: a running engine's part is kept and says why`);
    await tdel.click(); await page.waitForTimeout(400);
    ok(last().body.force === true && !(await page.locator('#mdEngines .md-row', { hasText: 'music-turbo' }).count()), `${sz}: a 3rd tap deletes it anyway`);
    await openAll();
    ok((await row('chat-model-Q4_K_M').locator('.md-used span').allTextContents()).join() === 'Chat,Code', `${sz}: in-use badges show`);
    ok(/not marked complete/.test(await row('old-vae').textContent()), `${sz}: an unfinished file says so`);
    ok((await row('Renamed Vision').locator('button', { hasText: 'Use for' }).count()) === 0, `${sz}: a vision projector has no Use buttons`);
    const over = await page.evaluate(() => { const s = document.querySelector('#modelsSheet'); return s.scrollWidth - s.clientWidth; });
    ok(over <= 1, `${sz}: nothing sticks out sideways (${over}px)`);
    const squeezed = await page.$$eval('#modelsSheet .md-t', ts => ts.filter(t => t.offsetParent && t.getBoundingClientRect().width < 180).length);
    ok(!squeezed, `${sz}: every file name gets room to read (${squeezed} squeezed)`);

    await row('spare-model').locator('button', { hasText: 'Use for Code' }).click();
    await row('spare-model').locator('.md-used span', { hasText: 'Code' }).first().waitFor({ timeout: 5000 }).catch(() => {});
    ok(last().p === '/gw/models/use' && last().body.role === 'code' && last().body.path.endsWith('spare-model.gguf'), `${sz}: Use for Code sends role and file`);
    ok((await row('spare-model').locator('.md-used span').allTextContents()).join() === 'Code', `${sz}: the list shows the new Code model`);
    ok(await row('spare-model').isVisible(), `${sz}: an open model stays open when the list redraws`);

    await row('spare-model').locator('.icon-btn[title="Rename"]').click();
    await page.fill('.md-ren', 'renamed.gguf'); await page.press('.md-ren', 'Enter'); await page.waitForTimeout(400);
    ok(last().p === '/gw/models/rename' && last().body.to === 'renamed.gguf', `${sz}: Rename sends the new name`);
    await openAll(); ok((await row('renamed.gguf').count()) === 1, `${sz}: the renamed file is listed`);
    await openAll(); await row('chat-model-Q4_K_M').locator('.icon-btn[title="Rename"]').click();
    await page.fill('.md-ren', 'code-model-new.gguf'); await page.press('.md-ren', 'Enter'); await page.waitForTimeout(400);
    ok(last().body.to === 'code-model-new.gguf' && !S.applied, `${sz}: renaming Code's model needs no restart`);

    const del = row('renamed.gguf').locator('.ag-rm');
    await del.click(); ok(S.sent.length && last().p !== '/gw/models/delete', `${sz}: one tap on delete sends nothing`);
    await del.click(); await page.waitForTimeout(400);
    ok(last().p === '/gw/models/delete' && !last().body.force && (await row('renamed.gguf').count()) === 1, `${sz}: a file in use is kept on the 2nd tap`);
    ok(/Code uses this/.test(await page.textContent('.toasts')), `${sz}: it says what uses it`);
    await del.click(); await page.waitForTimeout(400);
    ok(last().body.force === true && (await row('renamed.gguf').count()) === 0, `${sz}: a 3rd tap deletes it anyway`);
    const vae = row('old-vae').locator('.ag-rm'); await vae.click(); await vae.click(); await page.waitForTimeout(400);
    ok((await row('old-vae').count()) === 0 && last().body.kind === 'image', `${sz}: an unused image file goes on the 2nd tap`);
    const odel = grp('picked-4x').locator('summary .ag-rm'); await odel.click(); await odel.click(); await page.waitForTimeout(400);   // the upscaler from before
    const gdel = grp('vid').locator('summary .ag-rm'); await gdel.click(); await gdel.click(); await page.waitForTimeout(400);
    ok(last().p === '/gw/models/delete' && last().body.paths.join() === 'diffusion_models/vid-high-Q4_K_M.gguf,diffusion_models/vid-low-Q4_K_M.gguf' && (await grp('vid').count()) === 0, `${sz}: deleting a model deletes all its files`);
    ok(!(await page.locator('#mdImage .md-sub').count()), `${sz}: Not currently used goes away when nothing is unused`);

    ok(await page.locator('#mdGo').isDisabled(), `${sz}: Download waits for a link`);
    await page.click('#mdKind button[data-kind="image"]');
    ok(await page.locator('#mdFolder').isVisible() && await page.locator('#mdFitBox').isHidden(), `${sz}: Image shows the folder picker, no llmfit picks`);
    await page.selectOption('#mdFolder', 'vae');
    await page.fill('#mdUrl', 'https://huggingface.co/x/y/resolve/main/new.safetensors'); await page.click('#mdGo'); await page.waitForTimeout(500);
    ok(last().p === '/gw/models/download' && last().body.kind === 'image' && last().body.folder === 'vae', `${sz}: Download sends link, kind and folder`);
    ok(/new\.safetensors/.test(await page.textContent('#mdDownloads')) && (await page.locator('#mdDownloads .md-bar i').getAttribute('style')).includes('25%'), `${sz}: the download shows with progress`);
    await page.click('#mdDownloads button:has-text("Cancel")'); await page.waitForTimeout(400);
    ok(last().p === '/gw/models/cancel' && last().body.task === 'dl1', `${sz}: Cancel stops that download`);

    await page.click('#mdKind button[data-kind="llm"]');
    const [fc] = await Promise.all([page.waitForEvent('filechooser'), page.click('#mdUpload')]);
    await fc.setFiles({ name: 'tiny.gguf', mimeType: 'application/octet-stream', buffer: Buffer.alloc(4096, 1) }); await page.waitForTimeout(800);
    ok(last().p === '/gw/models/upload' && last().q.kind === 'llm' && last().q.name === 'tiny.gguf', `${sz}: Upload sends the file with its kind and name`);
    await openAll(); ok((await row('tiny.gguf').count()) === 1 && await page.locator('#mdUpRow').isHidden(), `${sz}: the uploaded file is listed`);

    // Suggested for this PC (llmfit, web/fit.js).
    await page.click('#mdFitBox summary'); await page.waitForSelector('#mdFit button:has-text("Get llmfit")');
    ok(!S.sent.some(x => x.p === '/gw/models/fit/install'), `${sz}: llmfit is only installed when asked`);
    await page.click('#mdFit button:has-text("Get llmfit")'); await page.waitForSelector('#mdFit .fit-row');
    ok(last().p === '/gw/models/fit/install' && (await page.locator('#mdFit .fit-row').count()) === 2, `${sz}: Get llmfit installs it and shows picks`);
    ok(/Test GPU \(12 GB\), 32 GB RAM/.test(await page.textContent('#mdFit')) && /35B MoE · GPU \+ RAM \(MoE\) · fast replies · good fit · Q6_K · sees images/.test(await page.textContent('#mdFit')), `${sz}: picks say what they were rated for, speed in words and fit`);
    await page.click('#mdFit button:has-text("Get the newest model list")'); await page.waitForTimeout(300); ok(last().p === '/gw/models/fit/catalog' && (await page.locator('#mdFit .fit-row').count()) === 2, `${sz}: the newest model list can be fetched`);
    const wk = page.locator('#mdFit .fit-weekly');
    ok(await wk.isVisible() && /Update the model list every week/.test(await wk.textContent()) && await wk.locator('input').isChecked(), `${sz}: the weekly model list update is a switch, on by default`);
    await wk.locator('.switch').click(); await page.waitForTimeout(300);
    ok(last().p === '/gw/models/fit/weekly' && last().body.on === false && !(await wk.locator('input').isChecked()), `${sz}: turning it off is saved`);
    await page.click('#mdFit button:has-text("Get the newest model list")'); await page.waitForTimeout(300); ok(last().p === '/gw/models/fit/catalog' && !(await page.locator('#mdFit .fit-weekly input').isChecked()), `${sz}: with it off, the button still gets the newest list, and the switch stays off`);
    await page.locator('#mdFit .fit-weekly .switch').click(); await page.waitForTimeout(300); ok(last().p === '/gw/models/fit/weekly' && last().body.on === true, `${sz}: and it can be turned back on`);
    ok(/Big-35B/.test(await page.locator('#mdFit .fit-row b').first().textContent()), `${sz}: the strongest model this PC runs well comes first, not llmfit's small favorite`);
    const names = async use => { await page.click(`#mdFit [data-use="${use}"]`); return (await page.locator('#mdFit .fit-row b').allTextContents()).join(); };
    ok(await names('coding') === 'org/Big-35B-A3B' && await names('multimodal') === 'org/Big-35B-A3B' && (await names('chat')).includes('Small-4B') && (await names('chat')).includes('Big-35B') && (await names('')).includes('Small-4B'), `${sz}: an all-rounder shows under Chat, Coding and Vision; a chat model only under Chat`);
    await page.fill('#mdFit .fit-find', 'small'); ok((await page.locator('#mdFit .fit-row').count()) === 1, `${sz}: search narrows the picks`); await page.fill('#mdFit .fit-find', '');
    await page.selectOption('#mdFit .fit-sort', 'params');
    ok(/Big-35B/.test(await page.locator('#mdFit .fit-row b').first().textContent()), `${sz}: Biggest sorts the picks`);
    await page.locator('#mdFit .fit-row').filter({ hasText: 'Big-35B' }).locator('button', { hasText: 'Get' }).click();
    await page.waitForSelector('#mdFit .fit-pick option[value*="Q6_K"]', { state: 'attached' });
    ok(last().p === '/gw/models/hf' && last().q.repo === 'b/Big-35B-A3B-GGUF', `${sz}: Get lists the files of the first source`);
    const pickSel = page.locator('#mdFit .fit-pick select').nth(1);
    ok(await pickSel.inputValue() === 'Q6_K/Big-35B-A3B-Q6_K-00001-of-00002.gguf' && (await pickSel.locator('option').count()) === 3, `${sz}: llmfit's quality is picked, split parts are one choice (${await pickSel.inputValue()})`);
    ok(/Big-35B-A3B-Q6_K\.gguf · 28\.0 GB/.test(await pickSel.locator('option:checked').textContent()), `${sz}: a split file shows its full size`);
    ok(await page.locator('#mdFit .fit-vis input').isChecked(), `${sz}: a model that sees images gets its vision file`);
    ok(await page.inputValue('#mdFit .fit-pick input[aria-label="Name to show"]') === 'Big-35B', `${sz}: a short name is suggested`);
    await page.fill('#mdFit .fit-pick input[aria-label="Name to show"]', 'Test Big');
    const before = S.sent.length;
    await page.click('#mdFit .fit-pick button:has-text("Download")'); await page.waitForTimeout(600);
    const dls = S.sent.slice(before).filter(x => x.p === '/gw/models/download').map(x => x.body);
    ok(dls.length === 3 && dls.every(b => b.kind === 'llm') && dls[0].url === 'https://huggingface.co/b/Big-35B-A3B-GGUF/resolve/main/Q6_K/Big-35B-A3B-Q6_K-00001-of-00002.gguf'
      && dls[1].url.endsWith('-00002-of-00002.gguf') && dls[2].url.endsWith('/mmproj-F16.gguf') && dls[2].name === 'Test Big-mmproj.gguf' && dls[0].name === 'Test Big-00001-of-00002.gguf' && dls[1].name === 'Test Big-00002-of-00002.gguf' && !dls[0].use, `${sz}: Download fetches every part and the vision file under the chosen name; Manage only downloads unless told otherwise`);
    ok(!(await page.locator('#mdFit .fit-pick').count()), `${sz}: the picker closes once it starts`);
    const small = page.locator('#mdFit .fit-row').filter({ hasText: 'Small-4B' });
    await small.locator('button', { hasText: 'Get' }).click(); await page.waitForTimeout(300);
    ok(await small.locator('> .btn').isHidden() && !(await small.locator('.fit-vis input').isChecked()), `${sz}: while picking, Get hides; a text-only model doesn't tick the vision file`);
    await small.locator('button', { hasText: 'Cancel' }).click();
    ok(!(await small.locator('.fit-pick').count()) && await small.locator('> .btn').isVisible(), `${sz}: Cancel closes the picker`);

    await page.click('#mdStorage button:has-text("Open Gallery")'); await page.waitForTimeout(500);
    ok(!(await page.locator('#modelsSheet').evaluate(d => d.open)), `${sz}: Open Gallery closes the sheet`);

    // Uninstall Northstar: last in the Manage sheet, shows the plan, needs REMOVE typed, keeps files unless switched.
    await page.click('#railManage'); await page.waitForSelector('#mdUninstall');
    ok(await page.$eval('#modelsSheet .md-body', b => b.lastElementChild.classList.contains('md-uninstall')), `${sz}: Uninstall Northstar is at the bottom of Manage`);
    const order = await page.$$eval('#modelsSheet .md-body > section:not([hidden]) > h4', hs => hs.map(h => h.textContent).filter(t => !/^Voice/.test(t)));   // Voice, music & Clip shows only when those engines have models
    ok(order.join('|') === 'Chat & Code|Image & video models|Add a model|Your files|Setup & uninstall', `${sz}: Manage reads models in use first, rare and risky things last (${order.join(', ')})`);
    ok(await page.$eval('#mdSetup', b => b.getBoundingClientRect().width < b.closest('section').getBoundingClientRect().width * .6) && await page.$eval('#mdSetup', b => !!b.closest('.md-uninstall')),
      `${sz}: Run setup again is a normal-size button beside Uninstall, not a bar across the sheet`);
    ok(await page.textContent('#mdVersion') === 'Version v1.0.0 (abc1234)', `${sz}: the version is at the bottom of Manage`);
    ok(await page.$eval('#mdLlmEngine', e => !!e.querySelector('.md-eng-card .seg') && !!e.querySelector('.md-eng-card .md-eng-about') && !!e.querySelector('.md-eng-card #mdEngSave')),
      `${sz}: the engine's description and Save sit inside the engine choice's card`);
    await page.click('#mdUninstall'); await page.waitForSelector('#unPlan:not([hidden])');
    ok(!(await page.locator('#modelsSheet').evaluate(d => d.open)) && await page.locator('#uninstallSheet').evaluate(d => d.open), `${sz}: the button opens the uninstall sheet`);
    const over2 = await page.evaluate(() => { const s = document.querySelector('#uninstallSheet'); return s.scrollWidth - s.clientWidth; });
    ok(over2 <= 1, `${sz}: the uninstall sheet doesn't stick out sideways (${over2}px)`);
    ok(/Northstar Gateway/.test(await page.textContent('#unPlan')) && await page.isDisabled('#unYes') && !(await page.isChecked('#unDelete')), `${sz}: it shows the plan first; Uninstall is off and files are kept by default`);
    await page.fill('#unConfirm', 'remove');
    ok(await page.isDisabled('#unYes'), `${sz}: lower-case remove doesn't arm it`);
    await page.fill('#unConfirm', 'REMOVE');
    ok(!(await page.isDisabled('#unYes')), `${sz}: REMOVE arms it`);
    await page.click('#unYes'); await page.waitForTimeout(400);
    ok(last().p === '/gw/uninstall' && last().body.confirm === 'REMOVE' && last().body.deleteMyFiles === false && /being removed/.test(await page.textContent('#unLead')) && await page.locator('#unDo').isHidden(), `${sz}: it sends REMOVE and keep-my-files, then says it's being removed`);
    await page.click('#uninstallSheet [data-close]');
    S.un.here = false; S.sent.length = 0;
    await page.click('#railManage'); await page.click('#mdUninstall'); await page.waitForSelector('#unCmdRow:not([hidden])');
    ok(await page.locator('#unDo').isHidden() && /computer that runs it/.test(await page.textContent('#unLead')) && /uninstall\.ps1/.test(await page.textContent('#unCmd')) && !S.sent.length, `${sz}: away from the PC it shows only the command, and sends nothing`);
    await page.click('#uninstallSheet [data-close]');
    S.un.here = true; S.un.admin = false;
    await page.click('#railManage'); await page.click('#mdUninstall'); await page.waitForSelector('#unCmdRow:not([hidden])');
    ok(await page.locator('#unDo').isHidden() && /administrator/.test(await page.textContent('#unLead')), `${sz}: without admin rights it shows the command instead`);
    await page.click('#uninstallSheet [data-close]');
    ok(!errs.length, `${sz}: no script errors${errs.length ? ': ' + errs.join(' | ') : ''}`);
    await ctx.close();
  }
  await browser.close();
  console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`);
  process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
