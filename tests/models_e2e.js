// Manage sheet (rail > Manage, web/models.js): your files, and models: use, rename, delete, download, upload.
// Fake gateway that keeps state, no desktop.   node tests\models_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)
// Runs at desktop and phone size. Checks what each tap sends and what the sheet shows after it.
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
const ORIGIN = 'http://northstar.test';
const UI = { labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model']], steps: { fast: [4, 12, 8, ''] }, engines: {},
  defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast', preloadProfile: 'fast' };
const STATUS = { engine: 'llm', ready: true, image: 'off', llm: true, code: true, chat_model: 'Test Chat', code_model: 'Test Chat', busy: 0,
  pending: 0, tasks: 0, saved: 0, running: [], installed: { fast: true, code: true } };
const GB = 1073741824;

function state() {
  return { sent: [], downloads: [],
    llm: [{ path: 'chat-model.gguf', bytes: 20 * GB, parts: 1, vision: false, complete: true, used: ['Chat', 'Code'] },
          { path: 'example-35B-A3B-instruct-UD-IQ4_XS-quantized-spare-model.gguf', bytes: 9 * GB, parts: 2, vision: false, complete: true, used: [] },
          { path: 'mmproj-chat.gguf', bytes: GB / 2, parts: 1, vision: true, complete: true, used: ['Chat (vision)'] }],
    image: [{ path: 'diffusion_models/fast.safetensors', bytes: 12 * GB, parts: 1, vision: false, complete: true, used: ['Image: Test Fast'] },
            { path: 'vae/old-vae.safetensors', bytes: GB / 4, parts: 1, vision: false, complete: false, used: [] }] };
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
    if (p.startsWith('/gw/models')) {
      const body = m === 'POST' && !p.endsWith('/upload') ? JSON.parse(r.postData() || '{}') : null;
      if (m === 'POST') S.sent.push({ p, body, q: Object.fromEntries(u.searchParams) });
      const list = k => (k === 'image' ? S.image : S.llm);
      if (p === '/gw/models') return json({ llm: { dir: 'C:\\E\\models', files: S.llm }, image: { dir: 'C:\\E\\image-models', folders: ['diffusion_models', 'vae'], files: S.image },
        free: 300 * GB, hf_token: false, downloads: S.downloads,
        storage: [{ key: 'studio', label: 'Studio creations', path: 'C:\\N\\Studio', bytes: 5 * GB, files: 120 }, { key: 'chats', label: 'Chats', path: 'C:\\N\\Chats', bytes: 2e6, files: 9 },
                  { key: 'code', label: 'Code projects', path: 'C:\\N\\Code', bytes: 4e8, files: 300 }, { key: 'models', label: 'Chat and Code models', path: 'C:\\E\\models', bytes: 30 * GB, files: 4 }] });
      if (p === '/gw/models/use') { for (const f of S.llm) { f.used = f.used.filter(x => x !== (body.role === 'chat' ? 'Chat' : 'Code')); if (f.path === body.path) f.used.push(body.role === 'chat' ? 'Chat' : 'Code'); } return json({ ok: true, name: body.path }); }
      if (p === '/gw/models/rename') { const f = list(body.kind).find(x => x.path === body.path); f.path = f.path.replace(/[^/]+$/, body.to); return json({ ok: true, path: f.path }); }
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
    const page = await ctx.newPage(), errs = [];
    page.on('pageerror', e => errs.push(e.message));
    await page.goto(ORIGIN + '/', { waitUntil: 'domcontentloaded' }); await page.waitForTimeout(1500);
    const last = () => S.sent[S.sent.length - 1] || {};
    const row = t => page.locator('#mdLlm .md-row, #mdImage .md-row').filter({ hasText: t });
    ok(await page.locator('#railManage').isVisible(), `${sz}: Manage is in the rail`);
    await page.click('#railManage'); await page.waitForSelector('#mdLlm .md-row');
    ok(await page.locator('#modelsSheet').evaluate(d => d.open), `${sz}: Manage opens Models & files`);
    ok((await page.locator('#mdStorage .md-row').count()) === 4 && /300 GB free/.test(await page.textContent('#mdStorage')), `${sz}: your files and free space are listed`);
    ok(/Open Archive/.test(await page.textContent('#mdStorage')), `${sz}: Studio creations link to the Archive`);
    ok((await row('chat-model.gguf').locator('.md-used span').allTextContents()).join() === 'Chat,Code', `${sz}: in-use badges show`);
    ok(/not marked complete/.test(await row('old-vae').textContent()), `${sz}: an unfinished file says so`);
    ok((await row('mmproj-chat').locator('button', { hasText: 'Use for' }).count()) === 0, `${sz}: a vision projector has no Use buttons`);
    const over = await page.evaluate(() => { const s = document.querySelector('#modelsSheet'); return s.scrollWidth - s.clientWidth; });
    ok(over <= 1, `${sz}: nothing sticks out sideways (${over}px)`);
    const squeezed = await page.$$eval('#modelsSheet .md-t', ts => ts.filter(t => t.offsetParent && t.getBoundingClientRect().width < 180).length);
    ok(!squeezed, `${sz}: every file name gets room to read (${squeezed} squeezed)`);

    await row('spare-model').locator('button', { hasText: 'Use for Code' }).click(); await page.waitForTimeout(400);
    ok(last().p === '/gw/models/use' && last().body.role === 'code' && last().body.path.endsWith('spare-model.gguf'), `${sz}: Use for Code sends role and file`);
    ok((await row('spare-model').locator('.md-used span').allTextContents()).join() === 'Code', `${sz}: the list shows the new Code model`);

    await row('spare-model').locator('.icon-btn[title="Rename"]').click();
    await page.fill('.md-ren', 'renamed.gguf'); await page.press('.md-ren', 'Enter'); await page.waitForTimeout(400);
    ok(last().p === '/gw/models/rename' && last().body.to === 'renamed.gguf', `${sz}: Rename sends the new name`);
    ok((await row('renamed.gguf').count()) === 1, `${sz}: the renamed file is listed`);

    const del = row('renamed.gguf').locator('.ag-rm');
    await del.click(); ok(S.sent.length && last().p !== '/gw/models/delete', `${sz}: one tap on delete sends nothing`);
    await del.click(); await page.waitForTimeout(400);
    ok(last().p === '/gw/models/delete' && !last().body.force && (await row('renamed.gguf').count()) === 1, `${sz}: a file in use is kept on the 2nd tap`);
    ok(/Code uses this/.test(await page.textContent('.toasts')), `${sz}: it says what uses it`);
    await del.click(); await page.waitForTimeout(400);
    ok(last().body.force === true && (await row('renamed.gguf').count()) === 0, `${sz}: a 3rd tap deletes it anyway`);
    const vae = row('old-vae').locator('.ag-rm'); await vae.click(); await vae.click(); await page.waitForTimeout(400);
    ok((await row('old-vae').count()) === 0 && last().body.kind === 'image', `${sz}: an unused image file goes on the 2nd tap`);

    ok(await page.locator('#mdGo').isDisabled(), `${sz}: Download waits for a link`);
    await page.click('#mdKind button[data-kind="image"]');
    ok(await page.locator('#mdFolder').isVisible(), `${sz}: Image shows the folder picker`);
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
    ok((await row('tiny.gguf').count()) === 1 && await page.locator('#mdUpRow').isHidden(), `${sz}: the uploaded file is listed`);

    await page.click('#mdStorage button:has-text("Open Archive")'); await page.waitForTimeout(500);
    ok(!(await page.locator('#modelsSheet').evaluate(d => d.open)), `${sz}: Open Archive closes the sheet`);
    ok(!errs.length, `${sz}: no script errors${errs.length ? ': ' + errs.join(' | ') : ''}`);
    await ctx.close();
  }
  await browser.close();
  console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`);
  process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
