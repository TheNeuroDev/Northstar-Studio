// Welcome screen (web/setup.js): first start, each step, what every choice sends, skip, and Run setup again.
// Fake gateway that keeps state, no desktop.   node tests\setup_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)
// Runs at desktop and phone size. SHOTS=<folder> saves a picture of every step.
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path');
const WEB = path.join(__dirname, '..', 'desktop', 'web'), ORIGIN = 'http://northstar.test', GB = 1073741824;

function gateway(S) {
  return async route => {
    const r = route.request(), u = new URL(r.url()), p = u.pathname, m = r.method();
    const json = (o, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(o) });
    const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(js|css|webmanifest)$/.test(p) ? p.slice(1) : null;
    if (file) return route.fulfill({ status: 200, body: fs.readFileSync(path.join(WEB, file)), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : 'text/html' });
    if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify({ brand: { appName: S.set.appName, accent: S.set.accent, density: S.set.density }, startView: S.set.startView, setup: S.first && !S.set.done }) + ';' });
    const body = m === 'POST' ? JSON.parse(r.postData() || '{}') : null;
    if (m === 'POST' && p !== '/gw/debug') S.sent.push({ p, body });
    if (p === '/gw/status') return json({ engine: 'off', ready: false, llm: false, code: false, chat_model: 'Local model', code_model: 'Local model', busy: 0, tasks: 0, saved: 0, running: [], parked: true, install: S.install || null, installed: {} });
    if (p === '/gw/install') { const q = S.install.parts.find(x => x.key === body.key); if (body.do === 'skip') S.install.parts = S.install.parts.filter(x => x !== q); else if (q) Object.assign(q, { state: 'waiting', error: '' }); else S.install.parts.push({ key: body.key, label: 'Voice', state: 'waiting', text: '', done: 0, total: 0, error: '', again: 'page' }); return json({ ok: true, install: S.install }); }
    if (p === '/gw/shortcuts') { if (S.noIcon) return json({ error: 'The icon could not be changed: test' }, 409); if (m === 'POST') Object.assign(S.icons, body, { asked: true }); return json(S.icons); }
    if (p === '/gw/setup/remove') { S.musicGone = body.key === 'music'; return json({ ok: true }); }
    if (p === '/gw/setup') {
      if (m === 'GET') return S.broken ? json({ error: 'test failure' }, 500) : json({ first: S.first, gpu: 'Test GPU', vram_gb: 12, ram_gb: 32, free: 300 * GB, ctx: 32768, cpu_moe: -1, shortcuts: S.icons, sac: !!S.sac, ...S.set,
        checks: [{ key: 'llm', label: 'Chat', engine: 'llama.cpp', about: 'Runs your model. Chat and Code both need it.', ok: !!S.chatIn, get: 0.8e9, removable: false, model: 'chat', model_ok: false },
                 { key: 'code', label: 'Code', engine: 'OpenCode', about: 'Writes code.', ok: !S.wallOff, off: S.wallOff, get: 0.15e9, removable: false, uninstall_only: true, model: 'uses-code', model_ok: null },
                 { key: 'image', label: 'Image and video', engine: 'stable-diffusion.cpp', about: 'Makes, edits and upscales pictures, and makes short videos, in Studio.', ok: true, get: 1e9, removable: true, model: 'studio', model_ok: false },
                 { key: 'voice', label: 'Voice', engine: 'Chatterbox', about: 'Reads aloud.', ok: false, get: 3.7e9, removable: false, model: 'studio', model_ok: false },
                 { key: 'music', label: 'Music', engine: 'ACE-Step', about: 'Makes songs.', ok: !S.musicGone, get: 4.2e9, removable: !S.musicGone, bytes: S.musicGone || !/sizes=1/.test(r.url()) ? 0 : 6.2 * GB, model: 'studio', model_ok: !S.musicGone },
                 { key: 'clip', label: 'Clip', engine: 'autoclip', about: 'Cuts clips.', ok: false, get: 3.4e9, removable: false, model: 'clip', model_ok: false },
                 { key: 'cad', label: '3D CAD', engine: 'CadQuery', about: 'Designs parts.', ok: false, get: 350e6, removable: false, model: 'uses-chat', model_ok: null }] });
      if (body.appName === 'bad<') return json({ error: 'Name: not that.' }, 400);
      Object.assign(S.set, body); return json({ ok: true });
    }
    if (p === '/gw/models') return json({ llm: { dir: '', files: S.files }, image: { dir: '', folders: [], files: [] }, free: 300 * GB, storage: [], engines: [], downloads: S.downloads });
    if (p === '/gw/models/use') { const l = body.role === 'chat' ? 'Chat' : 'Code'; for (const f of S.files) { f.used = f.used.filter(x => x !== l); if (f.path === body.path) f.used.push(l); } return json({ ok: true, name: body.path }); }
    // The first check answers an empty 200 (a cut-off or dropped answer reads as null in the page): it must not crash.
    if (p === '/gw/models/fit' && !S.fitTries++) return new Promise(res => setTimeout(res, 700)).then(() => route.fulfill({ status: 200, contentType: 'application/json', body: '' }));
    if (p === '/gw/models/fit') return new Promise(res => setTimeout(res, 700)).then(() => json({ installed: true, system: { gpu: 'Test GPU', vram_gb: 12, ram_gb: 32 }, models: [
      { name: 'org/Old-70B', params: '70B', params_b: 70, fit: 'marginal', run: 'cpu_offload', score: 50, tps: 2, date: '2020-01-01', caps: [], repos: ['a/Old-70B-GGUF'], quant: 'Q2_K' },
      { name: 'org/New-35B-A3B-Example', params: '35B', params_b: 35, moe: true, fit: 'good', run: 'moe_offload', score: 70, quality: 62, tps: 8, date: new Date().toISOString().slice(0, 10), caps: [], repos: ['a/New-35B-GGUF'], quant: 'Q4_K_M' },
      { name: 'org/Squeezed-80B', params: '80B', params_b: 80, moe: true, fit: 'good', run: 'moe_offload', score: 60, tps: 24, date: new Date().toISOString().slice(0, 10), caps: [], repos: ['a/Squeezed-80B-GGUF'], quant: 'Q2_K' },
      // Bigger isn't better by itself (web/rank.js): a dense 32B that spills into RAM, and a newer 9B that fits on the GPU and scores higher.
      { name: 'other/Dense-32B', params: '32B', params_b: 32, fit: 'good', run: 'cpu_offload', score: 55, quality: 92, tps: 3, date: '2026-03-01', caps: [], repos: ['a/Dense-32B-GGUF'], quant: 'Q4_K_M' },
      { name: 'fresh/Fresh-9B', params: '9B', params_b: 9, fit: 'perfect', run: 'gpu', score: 80, quality: 86, tps: 40, mem: 6.5, date: new Date().toISOString().slice(0, 10), caps: ['vision'], repos: ['a/Fresh-9B-GGUF'], quant: 'Q4_K_M' }] }));
    if (p === '/gw/models/hf') return json({ files: [{ path: 'New-35B-Q4_K_M.gguf', bytes: 20 * GB }] });
    if (p === '/gw/models/download') { S.downloads.push({ id: 'd1', kind: 'llm', name: body.name, status: 'running', stage: 'downloading 1 GB of 20 GB', progress: 5, use: body.use }); return json({ task: 'd1' }, 202); }
    // Studio's live picks (web/picker.js, gw/picker.ps1): 3 official fits, one too big, one community fine-tune.
    const pick = (id, label, quant, need, fit, official, nc) => ({ id, family: 'f', label, quant, bytes: (need - 1.5) * GB, need_gb: need, fit, disk_ok: true, official, nc: !!nc, gated: false, new: id === 'c',
      license: nc ? 'other' : 'apache-2.0', downloads: 1000, updated: '2026-12-01', uploader: 'owner', link: 'https://huggingface.co/owner/' + id, parts: [] });
    if (p === '/gw/picker' && u.searchParams.get('feature') === 'edit') return json({ source: 'huggingface', vram_gb: 12, free: 300 * GB, skipped: [], families: [{ id: 'k', label: 'FLUX.1 Kontext', ok: true }],
      picks: [Object.assign(pick('k1', 'FLUX.1 Kontext', 'Q4_K_M', 11, 'fits', true, true), { feature: 'edit', family: 'k' })] });
    if (p === '/gw/picker' && u.searchParams.get('feature') === 'upscale') return json({ source: 'huggingface', vram_gb: 12, free: 300 * GB, skipped: [], families: [{ id: 'u', label: 'ESRGAN 4x', ok: true }],
      picks: [Object.assign(pick('u1', 'RealESRGAN_x4plus', '', 1.1, 'fits', true), { feature: 'upscale', family: 'u', bytes: 67e6, source: 'github', about: 'For photos and most other pictures.' }), Object.assign(pick('u2', '4xNomos2_hq_mosr', '', 0.7, 'fits', true), { feature: 'upscale', family: 'u', bytes: 17e6, source: 'github' }), Object.assign(pick('u3', '4x-UltraSharp', '', 1.1, 'fits', true, true), { feature: 'upscale', family: 'u', bytes: 67e6 })] });
    // Video's picks (feature=video): one that fits, the big A14B pair that doesn't.
    if (p === '/gw/picker' && !route.__counted) { route.__counted = true; S.searches = (S.searches || 0) + 1; }   // how many Studio searches ran
    if (p === '/gw/picker' && u.searchParams.get('feature') === 'video' && !S.videoFailed) { S.videoFailed = true; return json({ error: 'test failure' }, 500); }   // the first video search fails
    if (p === '/gw/picker' && u.searchParams.get('feature') === 'image' && !S.imageWaited) { S.imageWaited = true; return new Promise(res => setTimeout(res, 2500)).then(() => gateway(S)(route)); }   // the first image search is slow
    if (p === '/gw/picker' && u.searchParams.get('feature') === 'video') return json({ source: 'huggingface', vram_gb: 12, free: 300 * GB, skipped: [], families: [{ id: 'v', label: 'Wan 2.2 TI2V 5B', ok: true }],
      picks: [Object.assign(pick('v1', 'Wan 2.2 TI2V 5B', 'Q8_0', 11, 'fits', true), { feature: 'video' }), Object.assign(pick('v2', 'Wan 2.2 T2V A14B', 'Q4_K_M', 20, 'big', true), { feature: 'video' })] });
    if (p === '/gw/picker' && u.searchParams.get('feature') === 'image') return json({ source: 'huggingface', vram_gb: 12, free: 300 * GB, skipped: [], families: [{ id: 'z-image-turbo', label: 'Z-Image Turbo', ok: true, about: 'Quick, photo-like pictures.' }, { id: 'flux2-klein-4b', label: 'FLUX.2 Klein 4B', ok: true, about: 'A small, quick model.' }, { id: 'sdxl', label: 'SDXL', ok: true, about: 'An older, very popular model.' }, { id: 'g', label: 'Gone Family', ok: false, why: 'No file found that this engine can load.' }],
      picks: [pick('a', 'Z-Image Turbo', 'Q8_0', 10.2, 'fits', true), pick('b', 'Z-Image Turbo', 'Q4_K_M', 6.1, 'fits', true), pick('c', 'FLUX.2 Klein 4B', 'Q4_K_M', 8, 'fits', true), pick('d', 'Huge Model', 'F16', 30, 'big', true), pick('e', 'Fine-tune', 'Q8_0', 9, 'fits', false, true), pick('s', 'SDXL', 'F16', 11, 'fits', true)]
        .map(x => Object.assign(x, { family: { a: 'z-image-turbo', b: 'z-image-turbo', c: 'flux2-klein-4b', s: 'sdxl' }[x.id] || 'f', steps: { c: [2, 12, 4], s: [10, 50, 25] }[x.id] || [4, 20, 9] })) });
    // Music and Voice (gw/picker-audio.ps1): their engine's own models, no Use my own, their own install route.
    const apick = (id, label, quant, need, extra) => Object.assign({ id, family: 'f', label, quant, bytes: (need - 2) * GB, need_gb: need, fit: 'fits', disk_ok: true, official: true, nc: false, gated: false, new: false,
      license: 'mit', downloads: 1000, updated: '2026-12-01', uploader: 'maker', link: 'https://huggingface.co/maker/' + id, parts: [] }, extra);
    if (p === '/gw/picker' && u.searchParams.get('feature') === 'music') return json({ source: 'huggingface', vram_gb: 12, free: 300 * GB, engine: true, own: false, install: '/gw/picker/install-audio',
      note: 'Music runs ACE-Step 1.5, so these are its own models.', families: [{ id: 'ace-step', label: 'ACE-Step 1.5', ok: true }],
      picks: [apick('music|turbo|lm', 'ACE-Step 1.5 Turbo', 'with 0.6B song planner', 9.4, { about: 'Fast songs.' }), apick('music|sft|lm', 'ACE-Step 1.5 SFT', 'with 0.6B song planner', 9.5, { bytes: 0 })] });
    if (p === '/gw/picker' && u.searchParams.get('feature') === 'voice') return json({ source: 'huggingface', vram_gb: 12, free: 300 * GB, engine: !S.noVoiceEngine, own: false, install: '/gw/picker/install-audio',
      note: 'Voice runs Chatterbox, so these are its own models.', families: [{ id: 'chatterbox-turbo', label: 'Chatterbox Turbo', ok: true }],
      picks: [apick('voice|chatterbox-turbo', 'Chatterbox Turbo', '', 2.9), apick('voice|chatterbox-multilingual', 'Chatterbox Multilingual', '', 5, { languages: ['de', 'en', 'fr'] })] });
    if (p === '/gw/picker/install') return json({ group: 'g1', tasks: ['t1', 't2'], label: 'FLUX.2 Klein 4B Q4_K_M' }, 202);
    if (p === '/gw/picker/install-audio') return json({ group: 'g2', tasks: ['t3'], label: 'x' }, 202);
    if (p === '/gw/picker/skip') return json({ ok: true, skipped: [body.feature] });
    if (p === '/gw/memory' || p.startsWith('/gw/memory/')) return json({ enabled: true, auto: true, items: [] });
    if (p === '/gw/code/settings') return json({ websearch: true, webfetch: true, mcp: [], catalog: [], skills: [], folders: [] });
    if (p === '/gw/energy') return json({ rate: { price_c: 15, enabled: true, count: 'work' } });
    if (p === '/gw/notify') { if (m === 'POST') { const q = body.quiet; Object.assign(S.notify, body); if (q) S.notify.quiet = Object.assign(S.quietWas || {}, q); S.quietWas = S.notify.quiet; } return json(S.notify); }
    if (p === '/gw/notify/test') return json(S.notify);
    // Phone and laptop access (gw\remote.ps1): each POST starts a step; the test moves Tailscale on by changing S.ts.
    if (p === '/gw/remote') return json(S.ts);
    if (p === '/gw/remote/install') { S.ts.busy = 'install'; return json({ ok: true }, 202); }
    if (p === '/gw/remote/signin') { Object.assign(S.ts, { busy: 'signin', authUrl: 'https://login.tailscale.com/a/0123456789ab' }); return json({ ok: true }, 202); }
    if (p === '/gw/remote/share') { if (body.on) Object.assign(S.ts, { busy: 'share', consentUrl: 'https://login.tailscale.com/f/serve?node=n0123' }); else Object.assign(S.ts, { shared: false, address: '' }); return json({ ok: true }, 202); }
    if (p === '/gw/gallery') return json({ items: [], count: 0 });
    if (p === '/gw/chats') return json({ chats: [] });
    if (p === '/gw/code/projects') return json({ projects: [] });
    return p.startsWith('/gw/') ? json({}) : route.fulfill({ status: 404, body: '' });
  };
}

(async () => {
  let browser; try { browser = await chromium.launch({ channel: 'msedge' }); } catch { browser = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {}); }
  let fails = 0, runs = 0;
  const ok = (c, name) => { runs++; if (!c) fails++; console.log(`${c ? 'ok  ' : 'FAIL'} ${name}`); };
  for (const [sz, opts] of [['desktop', { viewport: { width: 1400, height: 900 } }], ['phone', devices['iPhone 13']]]) {
    const S = { first: true, fitTries: 0, noVoiceEngine: sz === 'phone', sent: [], icons: Object.assign(require('./mock.js').shortcuts(), { here: sz === 'desktop' }), downloads: [], files: [], set: { appName: 'Northstar', accent: '', density: '', startView: 'studio' },
      ts: { here: true, admin: false, state: 'none', name: 'DESKTOP-TEST', host: 'desktop-test.example-tailnet.ts.net', shared: false, funnel: false, address: '', devices: [], busy: '', authUrl: '', consentUrl: '', error: '' },
      notify: { on: false, server: 'https://ntfy.sh', topic: 'northstar-0123456789abcdefabcd', details: true, quiet: { on: false, from: '22:00', to: '07:00' }, types: {}, labels: {}, coming: [] } };
    const ctx = await browser.newContext(opts); await ctx.route('**/*', gateway(S));
    const page = await require('./arrive')(ctx.newPage()), errs = []; page.setDefaultTimeout(6000); page.on('pageerror', e => errs.push(e.message));
    require('./settle')(page);
    const load = async () => { await page.goto(ORIGIN + '/'); await page.waitForTimeout(400); };
    const sent = (p, k) => S.sent.filter(x => x.p === p && (!k || k in x.body)).map(x => x.body);
    const next = () => page.click('.wc-foot .btn.primary');
    const shot = async n => {
      const o = await page.evaluate(() => { const w = document.querySelector('#welcome'); return w.scrollWidth - w.clientWidth; });
      ok(o <= 1, `${sz}: ${n}: nothing sticks out sideways (${o}px)`);
      const stack = await page.$$eval('.toasts', hs => Math.max(0, ...hs.map(h => h.querySelectorAll(':scope > .toast:not(.out)').length)));
      ok(stack <= 2, `${sz}: ${n}: at most two notices at once (${stack})`);
      const rows = await page.$$eval('.wc-head .wc-steps button, .wc-head .wc-skip', bs => new Set(bs.filter(b => b.offsetParent).map(b => Math.round(b.getBoundingClientRect().top + b.getBoundingClientRect().height / 2))).size);
      ok(rows <= 1, `${sz}: ${n}: the step names and Skip setup sit on one row (${rows})`);
      if (process.env.SHOTS) {
        await page.screenshot({ path: path.join(process.env.SHOTS, `${sz}-${n}.png`) });
        // A long step: also a picture of its end.
        if (await page.evaluate(() => { const w = document.querySelector('#welcome'); if (w.hidden || w.scrollHeight <= w.clientHeight + 4) return false; w.scrollTop = w.scrollHeight; return true; })) {
          await page.waitForTimeout(150); await page.screenshot({ path: path.join(process.env.SHOTS, `${sz}-${n}-end.png`) }); await page.evaluate(() => { document.querySelector('#welcome').scrollTop = 0; });
        }
      }
    };
    await load();
    ok(await page.isVisible('#wcTitle') && /Welcome to Northstar/.test(await page.textContent('#wcTitle')), `${sz}: the first start opens the welcome screen`);
    ok(await page.$eval('.shell', n => n.inert), `${sz}: the page behind it can't be tabbed into`);
    ok(/Welcome to Northstar/.test(await page.textContent('#wcTitle')) && !(await page.locator('.wc-body input.text-input').count()), `${sz}: the name is Northstar, with no box to change it`);
    await page.click('.wc-color[aria-label="Ocean"]'); await page.waitForTimeout(200);
    ok(S.set.accent === '#3b9dff' && await page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--rose').includes('#3b9dff')), `${sz}: a color applies at once and is saved`);
    ok(await page.isVisible('.ambient #sky') && await page.$eval('.shell', n => getComputedStyle(n).visibility) === 'hidden' && await page.isVisible('.wc-hello .wc-sky') && await page.$eval('.wc-hello', b => getComputedStyle(b).textAlign) === 'center', `${sz}: the welcome step: the space behind and nothing of the page, a constellation, text centered`);
    ok(await page.$$eval('.wc-colors .wc-color', bs => bs.slice(0, 5).every(b => /gradient/.test(getComputedStyle(b).backgroundImage))) && (await page.locator('.wc-own').count()) === 1, `${sz}: every color is a gradient, and the last one (a rainbow) picks your own`);
    await page.locator('.wc-own input').evaluate(i => { i.value = '#12ab34'; i.dispatchEvent(new Event('change')); }); await page.waitForTimeout(200);
    ok(S.set.accent === '#12ab34' && await page.$eval('.wc-own', o => o.classList.contains('on')), `${sz}: your own color is saved and marked`);
    ok(await page.$$eval('.wc-colors .wc-color', bs => bs.every(b => { const c = getComputedStyle(b); return c.borderTopWidth === '0px' && c.borderRadius === '50%' && c.width === c.height; })), `${sz}: every color is a true circle, the rainbow too: no border that shows a square edge`);
    await page.click('.wc-color[aria-label="Ocean"]'); await page.waitForTimeout(200);
    await shot('1-welcome');
    await page.click('.wc-steps button[data-step="3"]');
    ok(/Pick your features/.test(await page.textContent('#wcTitle')) && !sent('/gw/install').length, `${sz}: without Chat a jump ahead stops at the features first, and downloads nothing`);
    await page.click('.wc-foot button:has-text("Back")'); await next();
    ok(/Test GPU \(12 GB\) · 32 GB RAM · 300 GB free/.test(await page.textContent('.wc-hw')), `${sz}: the PC check shows the hardware`);
    ok(/Pick your features/.test(await page.textContent('#wcTitle')) && /Tick what you want\. Nothing is downloaded until you press Next/.test(await page.textContent('.wc-note')) && await page.getAttribute('.act-btn', 'data-state') === 'rests', `${sz}: the step reads as features to pick; with nothing being installed Activity rests`);
    const modelLine = k => page.textContent(`[data-part="${k}"] .wc-model`);
    ok(/none yet\. You pick it in the next step/.test(await modelLine('llm')) && /none yet\. You pick them in Your Studio/.test(await modelLine('image')) && /Engine installed/.test(await page.textContent('[data-part="image"] .wc-tag')),
      `${sz}: an installed engine with no model says its model is not here yet, and where it comes from`);
    ok(/Model: downloaded/.test(await modelLine('music')) && /uses your Code model/.test(await modelLine('code')) && /Your Chat model writes the parts/.test(await modelLine('cad')) && /downloaded when you add Clip/.test(await modelLine('clip')),
      `${sz}: a model that is here says so; parts with no model of their own say which they use`);
    ok(/Engine: Chatterbox/.test(await page.textContent('[data-part="voice"]')), `${sz}: each feature names its engine`);
    ok((await page.$$eval('.wc-check', rs => rs.map(r => r.dataset.part).slice(0, 2).join())) === 'llm,code' && /stays until you uninstall Northstar/.test(await page.textContent('[data-part="code"] .wc-keep'))
      && !(await page.locator('[data-part="code"] button').count()), `${sz}: Code comes right after Chat, has no Remove, and says it goes only with Uninstall`);
    const voice = page.locator('[data-part="voice"]');
    ok(/Not installed/.test(await voice.locator('.wc-tag').textContent()) && /^3\.7 GB$/.test((await voice.locator('.wc-tick').innerText()).trim()) && !(await voice.locator('input').isChecked()) && !(await voice.locator('.wc-rm').count()) && !(await voice.locator('.wc-how').isVisible()), `${sz}: a missing part says Not installed, and has a tick with its size, off`);
    // Installed while setup is open (gw\\install.ps1): one part at a time, real numbers only, leave out, a failure and trying again.
    const tick = k => page.locator(`[data-part="${k}"] .wc-tick`).click(), nextSays = () => page.textContent('#wcNext');
    const ticks = () => page.$$eval('.wc-tick input', is => is.filter(i => i.checked).map(i => i.closest('[data-part]').dataset.part).join());
    ok(await ticks() === 'llm' && await nextSays() === 'Next · 800 MB' && /1 ticked: 800 MB to download when you press Next/.test(await page.textContent('#wcSum')), `${sz}: Chat is ticked at first and nothing else, and Next says how much it downloads (${await nextSays()})`);
    ok(await page.$eval('#wcNext', b => b.offsetHeight) === await page.$eval('.wc-foot .btn', b => b.offsetHeight), `${sz}: its words stay on one line`);
    if (process.env.SHOTS) await page.screenshot({ path: path.join(process.env.SHOTS, `${sz}-2-pc-first.png`) });
    await tick('llm');
    ok(/Nothing is ticked, so nothing is downloaded/.test(await page.textContent('#wcSum')) && await nextSays() === 'Next', `${sz}: Chat can be unticked too: then Next downloads nothing, and it says so`);
    await tick('llm'); await tick('voice');
    ok(!(await page.locator('.wc-sac').count()), `${sz}: no word about Smart App Control where it is off`);
    S.sac = true; await load(); ok(/Smart App Control is on in Windows/.test(await page.textContent('.wc-sac')) && !sent('/gw/install').length, `${sz}: where it is on, the features step says what it can block, before anything is downloaded`); await shot('2-pc-sac'); S.sac = false;
    // Closed before Next (the browser, the computer): nothing was downloaded, and setup opens there again.
    await load();
    ok(/Pick your features/.test(await page.textContent('#wcTitle')) && await ticks() === 'llm' && !sent('/gw/install').length, `${sz}: closed before Next: nothing was downloaded, and it starts there again`);
    await tick('voice'); await tick('cad');
    ok(await page.$$eval('.wc-steps button', bs => bs.map(b => +b.disabled).join('')) === '001111', `${sz}: with something ticked only Next goes on, not a step's name`);
    ok(/3 ticked: 4\.[89] GB/.test(await page.textContent('#wcSum')) && /^Next · 4\.[89] GB$/.test(await nextSays()) && !sent('/gw/install').length, `${sz}: ticks add up before anything is downloaded, also on the button (${await page.textContent('#wcNext')})`);
    if (process.env.SHOTS) { await page.locator('#wcSum').scrollIntoViewIfNeeded(); await page.screenshot({ path: path.join(process.env.SHOTS, `${sz}-2-pc-ticked.png`) }); }
    await page.locator('[data-part="cad"] .wc-tick').click(); ok(await nextSays() === 'Next · 4.5 GB', `${sz}: a tick can be taken back`);
    // How to open it next time: asked at the computer itself, both on, and made on Next. A phone isn't asked.
    const icon = l => page.locator('.wc-icons .toggle', { hasText: l }), on = l => icon(l).locator('input').isChecked();
    if (sz === 'phone') ok(!(await page.locator('.wc-icons').count()), `${sz}: a phone isn't asked about icons on that computer`);
    else {
      ok(/How do you want to open Northstar next time\?/.test(await page.textContent('.wc-body')) && await on('Desktop') && await on('Start menu') && !sent('/gw/shortcuts').length, `${sz}: setup asks about an icon on the Desktop and in the Start menu, and makes none before Next`);
      await icon('Start menu').click(); await shot('2-pc-icons'); ok(!(await on('Start menu')) && !sent('/gw/shortcuts').length, `${sz}: each can be turned off`);
    }
    S.install = { ready: 2, parts: [] }; await page.click('#wcNext'); await page.waitForFunction(() => /Chat and Code model/.test(document.querySelector('#wcTitle').textContent));
    ok(JSON.stringify(sent('/gw/shortcuts')) === (sz === 'phone' ? '[]' : '[{"desktop":true,"start":false}]'), `${sz}: Next makes the icons that are on`);
    ok(sent('/gw/install').length === 2, `${sz}: Next starts them, and setup goes on meanwhile`); await page.click('.wc-foot button:has-text("Back")'); S.fitTries = 0;   // the model step's own test comes later
    await page.waitForFunction(() => /Waiting/.test(document.querySelector('[data-part="voice"] .wc-tag').textContent));
    ok(sent('/gw/install').map(b => b.do + ' ' + b.key).join() === 'add llm,add voice', `${sz}: only what was ticked is installed`);
    S.install.parts = S.install.parts.filter(p => p.key !== 'llm'); S.install.parts.unshift({ key: 'llm', label: 'Chat', state: 'running', text: 'llama.cpp b12939', done: 430e6, total: 1000e6, error: '', again: 'page' }, { key: 'code', label: 'Code', state: 'running', text: 'trying to break out, to see that it holds', done: 0, total: 0, error: '', again: 'page' });
    S.install.parts.push({ key: 'clip', label: 'Clip', state: 'failed', text: '', done: 0, total: 0, error: 'The download was cut off.', again: 'page' });
    await page.waitForFunction(() => document.querySelector('[data-part="llm"][data-inst="running"]'));
    // How far it is, is in Activity, at the top right of every step. Nothing moves in the middle of setup.
    const actRow = k => page.locator('.act-row', { hasText: k });
    ok(/Installing/.test(await page.textContent('[data-part="llm"] .wc-tag')) && !(await page.locator('.wc-body .inst-bar, .wc-card > .inst').count()) && !(await page.locator('[data-part="llm"] button').count()), `${sz}: the list only says that it is being installed: no bar in the middle of setup, and Chat can't be left out`);
    ok(await page.$eval('.act-btn', b => { const r = b.getBoundingClientRect(), c = b.closest('.wc-card').getBoundingClientRect(); return b.dataset.state === 'fills' && c.right - r.right < 30 && r.top - c.top < 30; }) && /Chat 43%/.test(await page.getAttribute('.act-btn', 'aria-label')), `${sz}: Activity is at the top right, and its ring says how far it is`);
    ok(!(await page.isVisible('.act-list')), `${sz}: its list doesn't open by itself`); await page.click('.act-btn'); await page.waitForTimeout(350);
    ok(/llama\.cpp b12939 · 0\.4 of 1\.0 GB/.test(await actRow('Chat').textContent()) && await actRow('Chat').locator('.inst-bar').getAttribute('aria-valuenow') === '43', `${sz}: opened, it shows what is downloaded and how far`);
    ok(await actRow('Code').locator('.inst-bar').evaluate(b => b.classList.contains('any') && !b.hasAttribute('aria-valuenow')) && !/%/.test(await actRow('Code').textContent()), `${sz}: no size known: the bar moves and no number is made up`);
    ok(/2 of 6 features ready/.test(await page.textContent('.act-list')) && /Waiting/.test(await actRow('Voice').textContent()) && /cut off/.test(await actRow('Clip').textContent()) && await actRow('Clip').locator('button').count() === 1, `${sz}: with what waits, what failed and a way to try again`);
    await shot('2-pc-activity');
    ok(/The download was cut off/.test(await page.textContent('[data-part="clip"]')), `${sz}: a part that failed says why`);
    await shot('2-pc-installing');
    S.install.parts[0].done = 870e6; await page.waitForFunction(() => document.querySelector('.act-list .inst-bar').getAttribute('aria-valuenow') === '87');
    ok(true, `${sz}: it moves on by itself`); await page.keyboard.press('Escape'); await page.waitForTimeout(350); ok(!(await page.isVisible('.act-list')), `${sz}: Escape closes the list`);
    await page.click('[data-part="clip"] button:has-text("Try again")'); await page.waitForFunction(() => /Waiting/.test(document.querySelector('[data-part="clip"] .wc-tag').textContent));
    ok(sent('/gw/install').some(b => b.key === 'clip' && b.do === 'add'), `${sz}: Try again asks for it again`);
    await page.click('[data-part="voice"] button:has-text("Leave out")'); await page.waitForFunction(() => /Not installed/.test(document.querySelector('[data-part="voice"] .wc-tag').textContent));
    ok(sent('/gw/install').some(b => b.key === 'voice' && b.do === 'skip'), `${sz}: a waiting part can be left out`);
    // The page itself: the strip is there with setup closed, doesn't cover the page's own buttons, and can be hidden.
    await page.evaluate(() => { document.querySelector('#welcome').hidden = true; document.querySelector('.shell').inert = false; }); await page.waitForTimeout(600);
    ok(await page.isVisible('#instBar') && /Installing Chat/.test(await page.textContent('#instBar')) && await page.evaluate(() => { const at = q => document.querySelector(q).getBoundingClientRect(), b = at('#instBar'), t = at('#top'); return b.height > 40 && b.top >= at('#top .top-right').bottom && (at('#modes').bottom <= b.top) && b.bottom <= t.bottom && at('#create .stage').top >= t.bottom - 1 && b.left >= 0 && b.right <= innerWidth + 1; }), `${sz}: the same strip in a row of its own in the top bar, over nothing`);
    if (process.env.SHOTS) for (const v of ['studio', 'chat']) { await page.evaluate(v => goView(v, { passive: true }), v); await page.waitForTimeout(400); await page.screenshot({ path: path.join(process.env.SHOTS, `${sz}-installing-${v}.png`) }); }
    await page.evaluate(() => goView('studio', { passive: true }));
    await page.waitForTimeout(400); await page.click('#instBar .inst-x'); await page.waitForTimeout(700); ok(!(await page.isVisible('#instBar')) && !(await page.evaluate(() => document.querySelector('#top').classList.contains('has-inst'))), `${sz}: it can be hidden`);
    await page.evaluate(() => { document.querySelector('#welcome').hidden = false; document.querySelector('.shell').inert = true; });
    S.install = null; S.chatIn = true; await page.waitForFunction(() => document.querySelector('.act-btn').dataset.state === 'rests' && /Engine installed/.test(document.querySelector('[data-part="llm"] .wc-tag').textContent), null, { timeout: 15000 }).catch(() => {});
    ok(/Engine installed/.test(await page.textContent('[data-part="llm"] .wc-tag')) && /Everything is installed/.test(await page.textContent('.toasts')), `${sz}: all in: Activity rests, and it says so once`);
    ok(/Chat and Code both need it/.test(await page.textContent('[data-part="llm"]')) && !(await page.locator('[data-part="llm"] button').count()), `${sz}: the needed engine says so and can't be removed`);
    ok(/Engine installed · 6\.2 GB/.test(await page.textContent('[data-part="music"] .wc-tag')) && !(await page.locator('[data-part="music"] .wc-tick').count()), `${sz}: an installed optional part says so with its size, and offers Remove, not a tick`);
    await shot('2-pc');
    await page.click('[data-part="music"] button:has-text("Remove")'); await page.waitForTimeout(200);
    ok(!sent('/gw/setup/remove').length && /Free 6\.2 GB\?/.test(await page.textContent('[data-part="music"] .wc-rm')), `${sz}: the first tap on Remove only asks, saying what it frees`);
    await shot('2-pc-remove');
    S.wallOff = 'Code is off because its wall failed its test.';   // the list is read again after a removal
    await page.click('[data-part="music"] .wc-rm'); await page.waitForTimeout(400);
    ok(/Switched off/.test(await page.textContent('[data-part="code"] .wc-tag')) && await page.isVisible('[data-part="code"] .wc-how') && /wall failed its test/.test(await page.textContent('[data-part="code"] .wc-how')) && !(await page.locator('[data-part="code"] button').count()), `${sz}: Code without a wall that held isn't called installed: Switched off, and why`);
    ok(sent('/gw/setup/remove')[0].key === 'music' && /Not installed/.test(await page.textContent('[data-part="music"]')) && !(await page.locator('[data-part="music"] .wc-rm').count()), `${sz}: the second tap removes it and the list updates`); await next(); await page.brief(150);
    ok(/Pick your Chat and Code model/.test(await page.textContent('#wcTitle')) && /Studio's pictures, video, music and voice get their own models in the next step/.test(await page.textContent('.wc-note')), `${sz}: the model step says it is the Chat and Code model, apart from Studio's`);
    ok(await page.isVisible('.fit-scan .fit-dial') && /Checking what fits this computer/.test(await page.textContent('.fit-scan')), `${sz}: while it checks, a moving dial and a large line say so`);
    await shot('3-model-checking'); await page.waitForSelector('.fit-fail');
    const fail = await page.textContent('.fit-fail');
    ok(/Couldn't check what fits this computer/.test(fail) && /empty or cut off/.test(fail) && /More ways to add a model/.test(fail) && !/null|res\.installed/.test(fail) && !errs.length,
      `${sz}: an empty answer says the check didn't finish and how to pick yourself, no crash (${errs.join(' | ') || 'no page errors'})`);
    await shot('3-model-failed');
    await page.click('.fit-fail button:has-text("Try again")'); await page.waitForSelector('.fit-row');
    ok(S.fitTries === 2 && !(await page.locator('.fit-fail').count()), `${sz}: Try again asks again and shows the picks`);
    const fitHeads = await page.locator('.fit-row .md-t > b').allTextContents(), fitRows = await page.locator('.fit-row').allTextContents();
    ok(fitHeads.join('|') === 'Best for this computer · Fresh-9B|Stronger, slower · Dense-32B|Also good · New-35B Example' && /Runs well/.test(fitRows[0]) && /Runs, but slowly/.test(fitRows[1]) && /Try anyway/.test(fitRows[1]) && /Runs well/.test(fitRows[2]) && !/Old-70B|Squeezed/.test(fitRows.join()),
      `${sz}: plain picks: a newer 9B that fits beats bigger ones that spill into RAM or are squeezed to Q2, and the stronger, slower one is still offered (${fitHeads.join('|')})`);
    const why = await page.locator('.fit-row .fit-reason').allTextContents();
    ok(/^Chats, helps with code, and can look at pictures you attach\. Released \w+ \d{4}\.$/.test(why[0]) && /Fits fully on your graphics card \(about 6\.5 of its 12 GB\)\./.test(fitRows[0]) && /runs from regular memory and replies come slowly/.test(fitRows[1]) && why.every(w => !/\bthan\b|best pick|\d+B\b/.test(w)),
      `${sz}: each pick says, on its own, what it's good at and why it suits this computer, naming no other model (${why.join(' | ')})`);
    await page.waitForFunction(() => [...document.querySelectorAll('.wc-body .fit-size')].every(e => /^20 GB download/.test(e.textContent)), null, { timeout: 5000 }).then(() => ok(true, `${sz}: every pick says how big the download is before a press`), () => ok(false, `${sz}: every pick says how big the download is before a press`));
    ok(!/tok\/s|\bFast\b/.test(await page.textContent('.wc-body')) && !(await page.locator('.wc-body .fit-uses').count()) && !(await page.locator('.wc-body .fit-sort').count()), `${sz}: no guessed speeds, no use filters or sort in setup`);
    ok(await page.locator('.wc-body button', { hasText: 'More ways to add a model' }).isVisible(), `${sz}: advanced users can find their own model`);
    await page.click('.wc-body button:has-text("More ways to add a model")'); await page.waitForTimeout(500);
    ok(await page.$eval('#modelsSheet', d => d.open) && await page.$eval('#mdFitBox', d => d.open) && await page.getAttribute('#mdKind button[data-kind="llm"]', 'aria-pressed') === 'true'
      && await page.$eval('#modelsSheet .md-add', s => { const r = s.getBoundingClientRect(), b = s.closest('.sheet-body').getBoundingClientRect(); return r.top >= b.top - 2 && r.top < b.top + 80; }),
      `${sz}: More ways to add a model opens Add a model for Chat & Code, scrolled to it, suggestions open`);
    const addOrder = await page.$$eval('#modelsSheet .md-add > *:not([hidden])', es => es.map(e => e.id || e.className).join('|'));
    ok(/^\|mdKind\|mdDownloads\|mdFitBox\|md-sub\|md-field md-url\|mdHfBrowse\|(mdHfNote\|)?md-field$/.test(addOrder), `${sz}: Add a model reads: what for, downloads, suggestions, a link, then a file (${addOrder})`);
    await page.$eval('#modelsSheet .md-add', s => s.scrollIntoView({ block: 'start' })); await shot('3-model-more-ways');
    await page.click('#modelsSheet [data-close]'); await page.waitForTimeout(300);
    await page.click('.wc-more summary'); await page.fill('.wc-more input[type=number] >> nth=0', '65536'); await page.press('.wc-more input[type=number] >> nth=0', 'Tab');
    ok(!(await page.locator('.wc-more .wc-field').nth(1).isVisible()), `${sz}: the layer count hides while fitting is automatic`);
    await page.locator('.wc-more .toggle').click(); await page.waitForTimeout(200);
    ok(sent('/gw/setup', 'ctx')[0].ctx === 65536 && sent('/gw/setup', 'cpu_moe')[0].cpu_moe === 0 && await page.locator('.wc-more .wc-field').nth(1).isVisible(), `${sz}: context and GPU fit can be set by hand`);
    await shot('3-model');
    ok(!(await page.locator('.fit-pick').count()), `${sz}: no file, source or name boxes`);
    await page.locator('.fit-row').first().locator('button', { hasText: 'Download' }).click(); await page.waitForTimeout(500);
    const d = sent('/gw/models/download')[0];
    ok(d.name === 'Fresh-9B.gguf' && /\/New-35B-Q4_K_M\.gguf$/.test(d.url) && d.use.join() === 'chat,code' && d.count === 1 && d.main === true && !!d.group, `${sz}: one press downloads llmfit's quality under a short name, for Chat and Code`);
    ok(/Pick your Studio models/.test(await page.textContent('#wcTitle')), `${sz}: it moves on to Studio's models while the Chat model downloads`);
    ok(/for Studio, not Chat/.test(await page.textContent('.wc-note')) && !/clip/i.test(await page.textContent('[data-feature="video"] > summary')), `${sz}: Studio's step says its models are not Chat's, and Video's line doesn't say clips`);
    await page.waitForTimeout(600);
    ok((await page.locator('.pk-feature').evaluateAll(ds => ds.map(d => d.dataset.feature + (d.open ? '+' : '')).join())) === 'image,edit,upscale,video,music,voice' && !S.searches
      && await page.evaluate(() => document.activeElement && document.activeElement.id === 'wcTitle'), `${sz}: Your Studio opens with every section closed, no search started, focus on the heading`);
    await shot('3b-studio-closed');
    const openSec = f => page.click(`.pk-feature[data-feature="${f}"] > summary`);
    await openSec('image');
    await page.waitForSelector('.pk-scan');
    ok(await page.isVisible('.pk-scan .pk-orbit .pk-star') && (await page.locator('.pk-scan .pk-trail i').count()) === 14 && /Finding image models that fit your computer/.test(await page.textContent('.pk-scan'))
      && await page.getAttribute('.pk-scan', 'role') === 'status', `${sz}: while a Studio search runs, an orbiting star, a row of twinkling stars and a line say it's working`);
    await page.brief(1300);
    ok(/\d+ s so far/.test(await page.textContent('.pk-secs')), `${sz}: and it counts the seconds`);
    await shot('3b-studio-searching');
    await page.waitForSelector('.pk-row');
    ok(!(await page.locator('.pk-scan').count()), `${sz}: the loader goes once the picks are in`);
    const img = page.locator('.pk-feature[data-feature="image"]');
    ok(await img.evaluate(d => d.open) && (await page.locator('.pk-feature').evaluateAll(ds => ds.map(d => d.dataset.feature + (d.open ? '+' : '')).join())) === 'image+,edit,upscale,video,music,voice', `${sz}: Your Studio has a section per feature; only the one you opened is open`);
    const tops = await img.locator(':scope > div > .pk-row .md-t > b').allTextContents();
    ok(tops.join('|') === 'Best for this computer · Z-Image Turbo Q8_0|Lighter · Z-Image Turbo Q4_K_M|Also good · FLUX.2 Klein 4B Q4_K_M', `${sz}: three picks that fit, ranked by speed and detail (not by GPU memory, so the bigger SDXL isn't first), from the makers' own uploads (${tops.join('|')})`);
    const pkWhy = await img.locator(':scope > div > .pk-row .md-t > small:first-of-type').allTextContents();
    ok(pkWhy[0] === 'Quick, photo-like pictures. This download keeps full detail.' && /Runs wellFits in your graphics card's memory with about 1\.8 GB to spare\./.test(await img.locator('.pk-row').first().textContent()) && /This download is compressed to save space and memory, at a small cost in detail/.test(pkWhy[1]) && !/smaller version/.test(pkWhy.join()) && pkWhy.every(w => !/SDXL|\bthan\b|best pick|scores?/.test(w)),
      `${sz}: each Studio pick says what it's good at and why it fits, naming no model that isn't shown (${pkWhy.join(' | ')})`);
    ok(/Show more \(3\)/.test(await img.locator('.pk-more summary').textContent()) && /Not found this time: Gone Family/.test(await img.textContent()), `${sz}: the rest under Show more, and a family with nothing found says so`);
    await img.locator('.pk-more summary').click();
    const more = await img.locator('.pk-more').textContent();
    ok(/Not recommendedIt needs about 30 GB of graphics memory, and your card has 12 GB\./.test(more) && /Try anyway/.test(more) && /Non-commercial/.test(more) && /Community/.test(more), `${sz}: Show more says what doesn't fit, and tags non-commercial and community models`);
    ok(/New/.test(await page.locator('.pk-row', { hasText: 'FLUX.2 Klein 4B' }).first().textContent()), `${sz}: a model from the last 30 days is tagged New`);
    await shot('3b-studio');
    await img.locator('.pk-row', { hasText: 'Also good' }).locator('button', { hasText: 'Download' }).click(); await page.waitForTimeout(500);
    ok(sent('/gw/picker/install')[0].id === 'c', `${sz}: Download installs that pick by its id`);
    const edit = page.locator('.pk-feature[data-feature="edit"]'), up = page.locator('.pk-feature[data-feature="upscale"]');
    await page.waitForTimeout(300);
    ok(!(await img.evaluate(d => d.open)) && /Downloading FLUX\.2 Klein 4B Q4_K_M/.test(await img.locator(':scope > summary').textContent()) && !(await edit.evaluate(d => d.open)), `${sz}: the image pick downloads, its section says so and closes, and nothing else opens by itself`);
    await openSec('edit'); await edit.locator('.pk-row').first().waitFor();
    ok(/Fits · FLUX\.1 Kontext Q4_K_M/.test(await edit.textContent()) && /Non-commercial/.test(await edit.textContent()), `${sz}: Edit searches edit models, with the license tag`);
    await shot('3c-studio-edit');
    await edit.locator('button', { hasText: 'Skip this feature' }).click(); await page.waitForTimeout(300);
    ok(sent('/gw/picker/skip').some(b => b.feature === 'edit') && /Skipped/.test(await edit.locator(':scope > summary').textContent()) && !(await up.evaluate(d => d.open)), `${sz}: Skip on Edit remembers it and opens nothing else`);
    await openSec('upscale'); await up.locator('.pk-row').first().waitFor();
    ok(/one small file/.test(await up.textContent()) && /RealESRGAN_x4plus/.test(await up.textContent()), `${sz}: Upscale lists upscalers by file name`);
    ok(await up.locator('.pk-row > .md-t > b').evaluateAll(bs => bs.map(b => b.textContent).join('|')) === 'Best for this computer · RealESRGAN_x4plus|Lighter · 4xNomos2_hq_mosr|Also good · 4x-UltraSharp', `${sz}: the best one for this computer first, a lighter one and another good one`);
    ok(/Fits in your graphics card's memory with about 11 GB to spare\.\s*For photos and most other pictures\./.test(await up.locator('.pk-row').first().textContent()) && /64 MB download · License: apache-2\.0/.test(await up.locator('.pk-row').first().textContent()) && /Non-commercial/.test(await up.locator('.pk-row').nth(2).textContent()), `${sz}: each says what it is for, its size and its license`);
    ok(/Use for Upscale/.test(await up.locator('.pk-own').textContent()), `${sz}: and where a file of your own goes`);
    await up.locator('.pk-row').first().locator('button', { hasText: 'Download' }).click(); await page.waitForTimeout(400);
    ok(sent('/gw/picker/install').some(b => b.id === 'u1' && b.feature === 'upscale'), `${sz}: an upscaler installs by its id`);
    const vid = page.locator('.pk-feature[data-feature="video"]');
    await openSec('video'); await vid.locator('.pk-fail').waitFor();
    ok(/The model search didn't finish: test failure/.test(await vid.locator('.pk-fail').textContent()) && !(await vid.locator('.pk-scan').count()), `${sz}: a failed search says so plainly, with no loader left spinning`);
    await shot('3c-studio-failed');
    await vid.locator('button', { hasText: 'Try again' }).click();
    await vid.locator('.pk-row').first().waitFor();
    const vtops = await vid.locator(':scope > div > .pk-row .md-t > b').allTextContents();
    ok(await vid.evaluate(d => d.open) && vtops.join('|') === 'Fits · Wan 2.2 TI2V 5B Q8_0' && /Not recommended/.test(await vid.locator('.pk-more').textContent()), `${sz}: Video: the one that fits on top, the A14B that doesn't under Show more (${vtops.join('|')})`);
    await vid.locator('button', { hasText: 'Skip this feature' }).click(); await page.waitForTimeout(300);
    ok(sent('/gw/picker/skip').some(b => b.feature === 'video') && /Skipped/.test(await vid.locator(':scope > summary').textContent()), `${sz}: Skip on Video skips video`);
    const mus = '.pk-feature[data-feature="music"]', voi = '.pk-feature[data-feature="voice"]';
    // Music: ACE-Step's own models, each with its song planner; no Use my own; one already on the PC says so.
    await openSec('music'); await page.waitForSelector(mus + ' .pk-row');
    ok(/Music runs ACE-Step 1\.5/.test(await page.textContent(mus)) && /Large · ACE-Step 1\.5 SFT with 0\.6B song planner/.test(await page.textContent(mus)) && /already on this computer/.test(await page.textContent(mus)) && /Fast songs/.test(await page.textContent(mus)) && !(await page.locator(mus + ' .pk-own').count()), `${sz}: Music offers ACE-Step's own models with their song planner, and no Use my own`);
    await page.locator(mus + ' .pk-row', { hasText: 'Turbo' }).locator('button', { hasText: 'Download' }).click(); await page.waitForTimeout(400);
    ok(sent('/gw/picker/install-audio')[0].id === 'music|turbo|lm' && !('language' in sent('/gw/picker/install-audio')[0]) && /Downloading/.test(await page.textContent(mus + ' > summary')), `${sz}: a Music pick goes to its own install route`);
    await openSec('voice'); await page.locator(voi + ' .pk-acts').waitFor();
    if (sz === 'phone') {   // Voice's engine not installed here: it says how, and Skip moves on
      ok(/This feature isn't added yet/.test(await page.textContent(voi)) && /Add it/.test(await page.textContent(voi)) && !(await page.locator(voi + ' .pk-row').count()), `${sz}: with no voice engine, Voice offers to add it, and no model yet`);
      await page.locator(voi + ' button', { hasText: 'Skip this feature' }).click(); await page.waitForTimeout(400);
      ok(sent('/gw/picker/skip').some(b => b.feature === 'voice'), `${sz}: Voice can be skipped`);
    } else {
      await page.waitForSelector(voi + ' .pk-lang');
      ok((await page.locator(voi + ' .pk-lang').count()) === 1 && await page.locator(voi + ' .pk-lang').inputValue() === 'en', `${sz}: only Multilingual asks for a language, English to start`);
      await page.selectOption(voi + ' .pk-lang', 'fr'); await shot('3c-studio-audio');
      await page.locator(voi + ' .pk-row', { hasText: 'Multilingual' }).locator('button', { hasText: 'Download' }).click(); await page.waitForTimeout(400);
      const v = sent('/gw/picker/install-audio')[1];
      ok(v.id === 'voice|chatterbox-multilingual' && v.language === 'fr', `${sz}: a Voice pick sends the language chosen`);
    }
    await page.click('.wc-foot .btn.primary'); await page.waitForTimeout(200);
    ok(/Make it yours/.test(await page.textContent('#wcTitle')), `${sz}: Next moves on while the models download`);
    // Size: three buttons and a live preview of Studio's composer that changes as you pick.
    const sizeSeg = page.locator('.wc-size > .seg'), pvH = () => page.$eval('.wc-preview .ratio', r => Math.round(r.getBoundingClientRect().height));
    ok((await sizeSeg.locator('button').allTextContents()).join() === 'Spacious,Moderate,Tight' && await sizeSeg.locator('button[aria-pressed="true"]').textContent() === 'Spacious'
      && await page.isVisible('.wc-preview .go') && (await page.locator('.wc-preview .ratio').count()) === 9, `${sz}: Size offers Spacious, Moderate and Tight (Spacious picked) over a preview of Studio's composer`);
    // Generate sits under the last row of boxes at every size (on phones it once rose by the tab bar's height and covered them).
    const pvGap = () => page.evaluate(() => { const rs = [...document.querySelectorAll('.wc-preview .ratio')].map(r => r.getBoundingClientRect().bottom);
      const g = document.querySelector('.wc-preview .go').getBoundingClientRect(), c = document.querySelector('.wc-preview .composer').getBoundingClientRect();
      return { over: Math.round(Math.max(...rs) - g.top), under: Math.round(c.bottom - g.bottom) }; });
    const h0 = await pvH(), g0 = await pvGap();
    await page.$eval('.wc-pv-box', b => b.scrollIntoView({ block: 'center' })); await shot('4-prefs-size-spacious');
    await sizeSeg.locator('button', { hasText: 'Tight' }).click(); await page.waitForTimeout(250); const h2 = await pvH(), g2 = await pvGap();
    await page.$eval('.wc-pv-box', b => b.scrollIntoView({ block: 'center' })); await shot('4-prefs-size-tight');
    await sizeSeg.locator('button', { hasText: 'Moderate' }).click(); await page.waitForTimeout(250); const g1 = await pvGap();
    await sizeSeg.locator('button', { hasText: 'Tight' }).click(); await page.waitForTimeout(250);
    ok([g0, g1, g2].every(g => g.over <= 0 && g.under <= 24), `${sz}: the preview's Generate sits under the boxes with no empty space below it (Spacious ${JSON.stringify(g0)}, Moderate ${JSON.stringify(g1)}, Tight ${JSON.stringify(g2)})`);
    ok(S.set.density === 'tight' && await page.evaluate(() => document.documentElement.dataset.density) === 'tight' && h2 < h0 - 15, `${sz}: Tight applies at once, the preview shrinks (${h0} -> ${h2} px), and it is saved`);
    await sizeSeg.locator('button', { hasText: 'Moderate' }).click(); await page.waitForTimeout(250); const h1 = await pvH();
    ok(S.set.density === 'moderate' && h1 > h2 && h1 < h0 && await sizeSeg.locator('button[aria-pressed="true"]').textContent() === 'Moderate', `${sz}: Moderate sits between (${h1} px)`);
    ok(/Preview of Studio at this size/.test(await page.textContent('.wc-pv-bar')) && /Sample/.test(await page.textContent('.wc-pv-tag')) && /nothing here makes pictures/.test(await page.textContent('.wc-pv-note'))
      && await page.$eval('.wc-preview', w => w.inert && getComputedStyle(w).borderTopStyle === 'dashed'), `${sz}: the preview is framed as a sample: a Preview bar, a Sample tag, a dashed frame, a note, and nothing can be pressed`);
    await page.$eval('.wc-pv-box', b => b.scrollIntoView({ block: 'center' })); await shot('4-prefs-size');
    await sizeSeg.locator('button', { hasText: 'Spacious' }).click(); await page.waitForTimeout(250);
    ok(S.set.density === '' && !(await page.evaluate(() => 'density' in document.documentElement.dataset)) && await pvH() === h0, `${sz}: Spacious brings the original sizes back`);
    const openOn = page.locator('.wc-field', { hasText: 'Open on' }).locator('select');
    ok(await openOn.inputValue() === 'studio' && (await openOn.locator('option').allTextContents()).join() === 'Studio,Chat,Code,Where I left off', `${sz}: Open on starts on Studio, Where I left off is last`);
    const auto = page.locator('.wc-body .toggle', { hasText: 'Save memories automatically' });
    ok(await auto.isVisible(), `${sz}: with memory on, saving by itself can be set`);
    await page.locator('.wc-body .toggle', { hasText: 'Use memory' }).click(); await page.waitForTimeout(200);
    ok(sent('/gw/memory/enabled')[0].on === false && !(await auto.isVisible()), `${sz}: memory off hides Save memories automatically`);
    await page.locator('.wc-body .toggle', { hasText: 'Use memory' }).click(); await page.waitForTimeout(200);
    ok(await auto.isVisible(), `${sz}: and it comes back with memory on`);
    await openOn.selectOption('chat'); await page.locator('.wc-body .toggle', { hasText: 'search the web' }).click();
    const priceBox = page.locator('.wc-field', { hasText: 'Price per kWh' }), countBox = page.locator('.wc-field', { hasText: 'Count the cost' });
    ok(await priceBox.locator('input').inputValue() === '15' && await countBox.locator('select').inputValue() === 'work', `${sz}: one electricity price box and what to count, from the saved values`);
    ok(await page.locator('.wc-group', { hasText: 'Electricity cost' }).locator('.wc-field').count() === 2, `${sz}: the price and what to count sit inside the Electricity cost box`);
    await priceBox.locator('input').fill('20'); await page.keyboard.press('Tab'); await page.waitForTimeout(200);
    ok(S.set.startView === 'chat' && sent('/gw/code/settings')[0].websearch === false && JSON.stringify(sent('/gw/energy/rate')[0]) === '{"price_c":20}', `${sz}: start page, web search and the one price are saved`);
    await countBox.locator('select').selectOption('all'); await page.waitForTimeout(200);
    ok(JSON.stringify(sent('/gw/energy/rate')[1]) === '{"count":"all"}', `${sz}: counting all the time is saved`);
    await shot('4-prefs');
    await page.locator('.wc-body .toggle', { hasText: 'Electricity cost' }).click(); await page.waitForTimeout(200);
    ok(JSON.stringify(sent('/gw/energy/rate')[2]) === '{"on":false}' && !(await priceBox.isVisible()) && !(await countBox.isVisible()), `${sz}: cost tracking can be switched off, and its boxes hide`);
    await shot('4-prefs-off');
    await page.locator('.wc-body .toggle', { hasText: 'Electricity cost' }).click(); await page.waitForTimeout(200);
    ok(JSON.stringify(sent('/gw/energy/rate')[3]) === '{"on":true}' && await priceBox.isVisible(), `${sz}: and back on`);
    // Phone pings: on (after the usual question about sending outside), then a QR code and More settings.
    const pings = page.locator('.wc-group', { hasText: 'Phone pings' });
    ok(!(await pings.locator('.wc-qr').isVisible()), `${sz}: phone pings start off, with no code`);
    await pings.locator('.toggle').click(); await page.waitForTimeout(300); await page.waitForSelector('#privSheet[open]'); await page.click('#privYes'); await page.waitForTimeout(300);
    ok(S.notify.on === true && await pings.locator('.wc-qr svg path').count() === 1 && /northstar-0123456789abcdefabcd/.test(await pings.textContent()), `${sz}: turned on, it shows a QR code and the topic to type by hand`);
    await shot('4-prefs');
    await pings.locator('button', { hasText: 'More settings' }).click(); await page.waitForTimeout(300);
    ok(await page.$eval('#notifySheet', d => d.open), `${sz}: More settings opens all the phone ping settings`);
    const times = page.locator('#ntQuietTimes');
    ok(!(await page.$eval('#ntQuiet', i => i.checked)) && !(await times.isVisible()), `${sz}: with Quiet hours off, no From and To boxes`);
    await page.$eval('#ntQuiet', i => i.closest('.field').scrollIntoView({ block: 'center' })); await shot('4-pings-quiet-off');
    await page.locator('#notifySheet .toggle', { hasText: 'Quiet hours' }).click(); await times.waitFor({ state: 'visible' }).catch(() => {}); await page.waitForTimeout(300);
    await shot('4-pings-quiet-on');
    ok(S.notify.quiet.on === true && await times.isVisible() && await page.inputValue('#ntFrom') === '22:00' && await page.inputValue('#ntTo') === '07:00', `${sz}: Quiet hours on shows From and To, with the saved hours`);
    await page.fill('#ntFrom', '21:30'); await page.locator('#ntFrom').dispatchEvent('change'); await page.waitForTimeout(300);
    await page.locator('#notifySheet .toggle', { hasText: 'Quiet hours' }).click(); await times.waitFor({ state: 'hidden' }).catch(() => {}); await page.waitForTimeout(300);
    ok(S.notify.quiet.on === false && !(await times.isVisible()), `${sz}: off again hides them`);
    await page.locator('#notifySheet .toggle', { hasText: 'Quiet hours' }).click(); await times.waitFor({ state: 'visible' }).catch(() => {}); await page.waitForTimeout(300);
    ok(await times.isVisible() && await page.inputValue('#ntFrom') === '21:30', `${sz}: and on again brings back the hours you set`);
    await page.locator('#notifySheet .toggle', { hasText: 'Quiet hours' }).click(); await times.waitFor({ state: 'hidden' }).catch(() => {}); await page.waitForTimeout(300);
    const shown = await page.$$eval('#notifySheet [hidden], #welcome [hidden]', es => es.filter(e => getComputedStyle(e).display !== 'none').map(e => e.id || e.className));
    ok(!shown.length, `${sz}: nothing marked hidden shows anyway, in phone pings or setup (${shown.join(', ') || 'none'})`);
    await shot('4-pings-sheet'); await page.click('#notifySheet [data-close]'); await page.waitForTimeout(200);
    // Phone and laptop access: off until asked for, then one step at a time, the sign-in and HTTPS links as QR codes.
    const tn = page.locator('.wc-group', { hasText: 'Phone and laptop access' }), tnBody = tn.locator('.wc-group-body');
    ok(await tn.isVisible() && !(await tnBody.isVisible()) && !sent('/gw/remote/install').length, `${sz}: phone and laptop access is there, off, and asks nothing until turned on`);
    await tn.locator('.toggle').click(); await page.waitForSelector('#privSheet[open]'); await page.click('#privYes'); await page.waitForTimeout(400);
    ok(await tn.locator('a[href="https://tailscale.com/download"]').isVisible() && !(await tn.locator('button', { hasText: 'Install Tailscale' }).count()), `${sz}: without admin rights it links Tailscale's download page instead of installing`);
    S.ts.admin = true; await tn.locator('button', { hasText: 'Check again' }).click(); await page.waitForTimeout(300);
    await tn.locator('button', { hasText: 'Install Tailscale' }).click(); await page.waitForTimeout(300);
    ok(sent('/gw/remote/install').length === 1 && /Installing Tailscale/.test(await tn.textContent()), `${sz}: Install Tailscale starts the install and says so`);
    Object.assign(S.ts, { busy: '', state: 'NeedsLogin' }); await page.waitForTimeout(2400);
    ok(await tn.locator('button', { hasText: 'Sign in' }).isVisible() && /Step 2 of 3/.test(await tn.textContent()), `${sz}: when it is installed, the next step is Sign in, by itself`);
    await tn.locator('button', { hasText: 'Sign in' }).click(); await page.waitForTimeout(300);
    ok(await tn.locator('.wc-qr svg path').count() === 1 && await tn.locator('a', { hasText: 'open the sign-in page here' }).getAttribute('href') === S.ts.authUrl, `${sz}: the sign-in link shows as a QR code and a link`);
    await shot('4-tailscale-signin');
    Object.assign(S.ts, { busy: '', authUrl: '', state: 'Running' }); await page.waitForTimeout(2400);
    ok(await tn.locator('button', { hasText: 'Share with my devices' }).isVisible() && /DESKTOP-TEST/.test(await tn.textContent()) && /public log/.test(await tn.textContent()), `${sz}: signed in, Share names the PC and says its name is public`);
    await tn.locator('button', { hasText: 'Share with my devices' }).click(); await page.waitForTimeout(300);
    ok(sent('/gw/remote/share')[0].on === true && await tn.locator('a', { hasText: 'open this page' }).getAttribute('href') === S.ts.consentUrl && await tn.locator('.wc-qr svg path').count() === 1, `${sz}: HTTPS consent shows as a link and a QR code`);
    Object.assign(S.ts, { busy: '', consentUrl: '', shared: true, address: 'https://' + S.ts.host + '/', devices: [{ name: 'phone-1', os: 'iOS', online: true }, { name: 'laptop-1', os: 'windows', online: false }] }); await page.waitForTimeout(2400);
    ok(await tn.locator('.wc-qr svg path').count() === 1 && (await tn.locator('code').textContent()) === S.ts.address && /phone-1, laptop-1 \(offline\)/.test(await tn.textContent()), `${sz}: shared: a QR code that opens Northstar on the phone, and the devices on the tailnet`);
    await shot('4-tailscale-shared');
    await tn.locator('.toggle').click(); await page.waitForTimeout(300);
    ok(sent('/gw/remote/share')[1].on === false && !(await tnBody.isVisible()), `${sz}: off stops sharing`);
    await next(); await page.waitForTimeout(300);
    ok(/You're ready/.test(await page.textContent('#wcTitle')) && /Run setup again/.test(await page.textContent('.wc-body')) && !/Chat model/.test(await page.textContent('.wc-body')), `${sz}: the last step: You're ready, how to open it again, no model list`);
    ok(/Fresh-9B\.gguf is still downloading/.test(await page.textContent('.wc-body')), `${sz}: one line says a model is still downloading`);
    await page.click('.act-btn'); await page.waitForTimeout(350); ok(/Fresh-9B/.test(await page.textContent('.act-list')) && /1 GB of 20 GB/.test(await page.textContent('.act-list')) && await page.getAttribute('.act-btn', 'data-state') === 'fills', `${sz}: a model being downloaded is in Activity too`); await page.click('#wcTitle'); await page.waitForTimeout(300); ok(!(await page.isVisible('.act-list')), `${sz}: a press beside the list closes it`);
    S.downloads = []; S.files = [{ path: 'Helper.gguf', bytes: 20 * GB, vision: false, used: ['Chat', 'Code'] }]; await page.waitForTimeout(2400);
    ok(!/downloading/.test(await page.textContent('.wc-body')), `${sz}: and it goes once the model is in`);
    await shot('5-ready'); await page.click('.wc-go'); await page.waitForTimeout(1200);
    ok(S.set.done === true && !(await page.isVisible('#welcome')) && await page.getAttribute('body', 'data-view') === 'chat', `${sz}: Get started finishes setup and opens the page picked under Open on`);
    await page.evaluate(() => { history.replaceState(null, '', '/'); localStorage.setItem('northstar.view', '"studio"'); }); await load();
    ok(!(await page.isVisible('#welcome')) && await page.getAttribute('body', 'data-view') === 'chat', `${sz}: it does not come back, and the start page choice holds`);

    // Again from Manage (from Code, to see that it leaves you there); skip at any step.
    await page.evaluate(() => goView('code', { user: true })); await page.waitForTimeout(300);
    await page.click('#railManage'); await page.click('#mdSetup'); await page.waitForSelector('#wcTitle');
    ok(!(await page.$eval('#modelsSheet', x => x.open)), `${sz}: Run setup again opens it`);
    await page.click('.wc-steps button:has-text("Chat model")'); await page.waitForTimeout(300);
    ok(/Helper/.test(await page.textContent('.wc-body')) && /In use: Chat, Code/.test(await page.textContent('.wc-body')), `${sz}: models already here are listed`);
    await page.click('.wc-steps button:has-text("Ready")'); await page.waitForTimeout(300); await page.click('.wc-go'); await page.waitForTimeout(600);
    ok(!(await page.isVisible('#welcome')) && await page.getAttribute('body', 'data-view') === 'code', `${sz}: run again, Get started leaves you where you were`);
    await page.click('#railManage'); await page.click('#mdSetup'); await page.waitForSelector('#wcTitle');
    if (sz === 'desktop') {   // never asked (set up before this question existed): it is asked on its own, before setup goes
      await page.click('.wc-skip'); await page.waitForTimeout(300); ok(!(await page.isVisible('#welcome')), `${sz}: asked before, Skip setup asks nothing`);
      await page.click('#railManage'); await page.waitForSelector('#mdIcons .toggle'); const sw = page.locator('#mdIcons .toggle');
      ok(await sw.nth(0).locator('input').isChecked() && !(await sw.nth(1).locator('input').isChecked()), `${sz}: Manage says which icons are there`);
      await sw.nth(1).click(); await page.waitForTimeout(200); ok(JSON.stringify(sent('/gw/shortcuts').pop()) === '{"start":true}' && S.icons.desktop, `${sz}: and changes one at once`);
      S.noIcon = true; await sw.nth(0).click(); await page.waitForTimeout(300); ok(await sw.nth(0).locator('input').isChecked() && /could not be changed/.test(await page.textContent('.toasts')), `${sz}: one that can't be changed says why and stays on`); S.noIcon = false;
      if (process.env.SHOTS) { await sw.nth(0).scrollIntoViewIfNeeded(); await page.screenshot({ path: path.join(process.env.SHOTS, `${sz}-manage-icons.png`) }); }
      Object.assign(S.icons, { asked: false, desktop: false, start: false, taken: true }); await page.click('#mdSetup'); await page.waitForSelector('#wcTitle'); const was = sent('/gw/shortcuts').length;
      await page.click('.wc-skip'); await page.waitForSelector('#wcOpen');
      ok(/How do you want to open/.test(await page.textContent('#wcTitle')) && /Northstar on this computer/.test(await page.textContent('#welcome')) && sent('/gw/shortcuts').length === was, `${sz}: skipped before the question, it is asked on its own, and says when the name is taken`);
      await page.waitForTimeout(400); await shot('6-skip'); await page.click('#wcOpen'); await page.waitForTimeout(500); ok(!(await page.isVisible('#welcome')) && S.icons.desktop && S.icons.start, `${sz}: then Northstar opens, with both icons made`);
      await page.click('#railManage'); await page.click('#mdSetup'); await page.waitForSelector('#wcTitle');
    } else { await page.click('.wc-skip'); await page.waitForTimeout(300); await page.click('#railManage'); await page.waitForTimeout(300); ok(!(await page.isVisible('#mdIcons')), `${sz}: and Manage shows no icon switches on a phone`); await page.click('#mdSetup'); await page.waitForSelector('#wcTitle'); }
    await page.click('.wc-skip'); await page.waitForTimeout(300); ok(!(await page.isVisible('#welcome')) && !(await page.$eval('.shell', n => n.inert)), `${sz}: Skip setup closes it`);
    S.broken = true; await page.evaluate(() => Setup.open()); await page.waitForTimeout(300);
    ok(/could not start: test failure/.test(await page.textContent('#welcome')), `${sz}: a failed check says so`);
    await page.click('#welcome button:has-text("Close")'); ok(!(await page.isVisible('#welcome')), `${sz}: and can be closed`);
    // A PC that is already set up never sees it.
    S.broken = false; S.first = false; S.set.done = false; await load(); ok(!(await page.isVisible('#welcome')), `${sz}: a configured install starts as before`);
    ok(!errs.length, `${sz}: no script errors${errs.length ? ': ' + errs.join(' | ') : ''}`);
    await ctx.close();
  }
  await browser.close(); console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`); process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
