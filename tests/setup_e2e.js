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
    if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify({ brand: { appName: S.set.appName, accent: S.set.accent }, startView: S.set.startView, setup: S.first && !S.set.done }) + ';' });
    const body = m === 'POST' ? JSON.parse(r.postData() || '{}') : null;
    if (m === 'POST' && p !== '/gw/debug') S.sent.push({ p, body });
    if (p === '/gw/status') return json({ engine: 'off', ready: false, llm: false, code: false, chat_model: 'Local model', code_model: 'Local model', busy: 0, tasks: 0, saved: 0, running: [], parked: true, installed: {} });
    if (p === '/gw/setup/remove') { S.musicGone = body.key === 'music'; return json({ ok: true }); }
    if (p === '/gw/setup') {
      if (m === 'GET') return S.broken ? json({ error: 'test failure' }, 500) : json({ first: S.first, gpu: 'Test GPU', vram_gb: 12, ram_gb: 32, free: 300 * GB, ctx: 32768, cpu_moe: -1, ...S.set,
        checks: [{ key: 'llm', label: 'Chat and Code engine', about: 'Runs your model.', ok: true, need: true, how: '', removable: false },
                 { key: 'voice', label: 'Voice', about: 'Reads aloud.', ok: false, how: 'Run the voice setup.', removable: false },
                 { key: 'music', label: 'Music', about: 'Makes songs.', ok: !S.musicGone, how: 'Run the music setup.', removable: !S.musicGone, bytes: S.musicGone || !/sizes=1/.test(r.url()) ? 0 : 6.2 * GB }] });
      if (body.appName === 'bad<') return json({ error: 'Name: not that.' }, 400);
      Object.assign(S.set, body); return json({ ok: true });
    }
    if (p === '/gw/models') return json({ llm: { dir: '', files: S.files }, image: { dir: '', folders: [], files: [] }, free: 300 * GB, storage: [], engines: [], downloads: S.downloads });
    if (p === '/gw/models/use') { const l = body.role === 'chat' ? 'Chat' : 'Code'; for (const f of S.files) { f.used = f.used.filter(x => x !== l); if (f.path === body.path) f.used.push(l); } return json({ ok: true, name: body.path }); }
    if (p === '/gw/models/fit') return new Promise(res => setTimeout(res, 700)).then(() => json({ installed: true, system: { gpu: 'Test GPU', vram_gb: 12, ram_gb: 32 }, models: [
      { name: 'org/Old-70B', params: '70B', params_b: 70, fit: 'marginal', run: 'cpu_offload', score: 50, tps: 2, date: '2020-01-01', caps: [], repos: ['a/Old-70B-GGUF'], quant: 'Q2_K' },
      { name: 'org/New-35B-A3B-Example', params: '35B', params_b: 35, moe: true, fit: 'good', run: 'moe_offload', score: 70, tps: 8, date: new Date().toISOString().slice(0, 10), caps: [], repos: ['a/New-35B-GGUF'], quant: 'Q4_K_M' },
      { name: 'org/Squeezed-80B', params: '80B', params_b: 80, moe: true, fit: 'good', run: 'moe_offload', score: 60, tps: 24, date: new Date().toISOString().slice(0, 10), caps: [], repos: ['a/Squeezed-80B-GGUF'], quant: 'Q2_K' }] }));
    if (p === '/gw/models/hf') return json({ files: [{ path: 'New-35B-Q4_K_M.gguf', bytes: 20 * GB }] });
    if (p === '/gw/models/download') { S.downloads.push({ id: 'd1', kind: 'llm', name: body.name, status: 'running', stage: 'downloading 1 GB of 20 GB', progress: 5, use: body.use }); return json({ task: 'd1' }, 202); }
    if (p === '/gw/memory' || p.startsWith('/gw/memory/')) return json({ enabled: true, auto: true, items: [] });
    if (p === '/gw/code/settings') return json({ websearch: true, webfetch: true, mcp: [], catalog: [], skills: [], folders: [] });
    if (p === '/gw/energy') return json({ rate: { price_c: 15, enabled: true, count: 'work' } });
    if (p === '/gw/notify') { if (m === 'POST') Object.assign(S.notify, body); return json(S.notify); }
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
    const S = { first: true, sent: [], downloads: [], files: [], set: { appName: 'Northstar', accent: '', startView: 'studio' },
      ts: { here: true, admin: false, state: 'none', name: 'DESKTOP-TEST', host: 'desktop-test.example-tailnet.ts.net', shared: false, funnel: false, address: '', devices: [], busy: '', authUrl: '', consentUrl: '', error: '' },
      notify: { on: false, server: 'https://ntfy.sh', topic: 'northstar-0123456789abcdefabcd', details: true, quiet: { on: false, from: '22:00', to: '07:00' }, types: {}, labels: {}, coming: [] } };
    const ctx = await browser.newContext(opts); await ctx.route('**/*', gateway(S));
    const page = await ctx.newPage(), errs = []; page.setDefaultTimeout(6000); page.on('pageerror', e => errs.push(e.message));
    const load = async () => { await page.goto(ORIGIN + '/'); await page.waitForTimeout(900); };
    const sent = (p, k) => S.sent.filter(x => x.p === p && (!k || k in x.body)).map(x => x.body);
    const next = () => page.click('.wc-foot .btn.primary');
    const shot = async n => {
      const o = await page.evaluate(() => { const w = document.querySelector('#welcome'); return w.scrollWidth - w.clientWidth; });
      ok(o <= 1, `${sz}: ${n}: nothing sticks out sideways (${o}px)`);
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
    ok(await page.isVisible('#welcome > .starfield') && await page.isVisible('.wc-hello .wc-sky') && await page.$eval('.wc-hello', b => getComputedStyle(b).textAlign) === 'center', `${sz}: the welcome step: star field behind, a constellation, text centered`);
    ok(await page.$$eval('.wc-colors .wc-color', bs => bs.slice(0, 5).every(b => /gradient/.test(getComputedStyle(b).backgroundImage))) && (await page.locator('.wc-own').count()) === 1, `${sz}: every color is a gradient, and the last one (a rainbow) picks your own`);
    await page.locator('.wc-own input').evaluate(i => { i.value = '#12ab34'; i.dispatchEvent(new Event('change')); }); await page.waitForTimeout(200);
    ok(S.set.accent === '#12ab34' && await page.$eval('.wc-own', o => o.classList.contains('on')), `${sz}: your own color is saved and marked`);
    ok(await page.$$eval('.wc-colors .wc-color', bs => bs.every(b => { const c = getComputedStyle(b); return c.borderTopWidth === '0px' && c.borderRadius === '50%' && c.width === c.height; })), `${sz}: every color is a true circle, the rainbow too: no border that shows a square edge`);
    await page.click('.wc-color[aria-label="Ocean"]'); await page.waitForTimeout(200);
    await shot('1-welcome'); await next();
    ok(/Test GPU \(12 GB\) · 32 GB RAM · 300 GB free/.test(await page.textContent('.wc-note')), `${sz}: the PC check shows the hardware`);
    const voice = page.locator('[data-part="voice"]');
    ok(/Not installed/.test(await voice.locator('.wc-tag').textContent()) && await voice.locator('button', { hasText: 'Add' }).isVisible() && !(await voice.locator('.wc-rm').count()) && !(await voice.locator('.wc-how').isVisible()), `${sz}: a missing part says Not installed and offers Add, not Remove`);
    await voice.locator('button', { hasText: 'Add' }).click();
    ok(await voice.locator('.wc-how').isVisible() && /Run the voice setup/.test(await voice.locator('.wc-how').textContent()), `${sz}: Add shows how to add it`);
    ok(/Needed for Chat and Code/.test(await page.textContent('[data-part="llm"]')) && !(await page.locator('[data-part="llm"] button').count()), `${sz}: the needed engine says so and can't be removed`);
    ok(/Installed · 6\.2 GB/.test(await page.textContent('[data-part="music"] .wc-tag')) && !(await page.locator('[data-part="music"] .wc-add').count()), `${sz}: an installed optional part says so with its size, and offers Remove, not Add`);
    await shot('2-pc');
    await page.click('[data-part="music"] button:has-text("Remove")'); await page.waitForTimeout(200);
    ok(!sent('/gw/setup/remove').length && /Free 6\.2 GB\?/.test(await page.textContent('[data-part="music"] .wc-rm')), `${sz}: the first tap on Remove only asks, saying what it frees`);
    await shot('2-pc-remove');
    await page.click('[data-part="music"] .wc-rm'); await page.waitForTimeout(400);
    ok(sent('/gw/setup/remove')[0].key === 'music' && /Not installed/.test(await page.textContent('[data-part="music"]')) && !(await page.locator('[data-part="music"] .wc-rm').count()), `${sz}: the second tap removes it and the list updates`); await next(); await page.waitForTimeout(150);
    ok(await page.isVisible('.fit-scan .fit-dial') && /Checking what fits this PC/.test(await page.textContent('.fit-scan')), `${sz}: while it checks, a moving dial and a large line say so`);
    await shot('3-model-checking'); await page.waitForSelector('.fit-row');
    ok((await page.locator('.fit-row').count()) === 1 && /Large · Fast/.test(await page.locator('.fit-row b').first().textContent()) && /New-35B Example/.test(await page.locator('.fit-row').first().textContent()), `${sz}: plain picks: a strong model that runs well, not bigger ones that crawl or are squeezed to Q2`);
    ok(!/tok\/s/.test(await page.textContent('.wc-body')) && !(await page.locator('.wc-body .fit-uses').count()) && !(await page.locator('.wc-body .fit-sort').count()), `${sz}: no guessed speeds, no use filters or sort in setup`);
    ok(await page.locator('.wc-body button', { hasText: 'Find a model on Hugging Face' }).isVisible(), `${sz}: advanced users can find their own model`);
    await page.click('.wc-more summary'); await page.fill('.wc-more input[type=number] >> nth=0', '65536'); await page.press('.wc-more input[type=number] >> nth=0', 'Tab');
    ok(!(await page.locator('.wc-more .wc-field').nth(1).isVisible()), `${sz}: the layer count hides while fitting is automatic`);
    await page.locator('.wc-more .toggle').click(); await page.waitForTimeout(200);
    ok(sent('/gw/setup', 'ctx')[0].ctx === 65536 && sent('/gw/setup', 'cpu_moe')[0].cpu_moe === 0 && await page.locator('.wc-more .wc-field').nth(1).isVisible(), `${sz}: context and GPU fit can be set by hand`);
    await shot('3-model');
    ok(!(await page.locator('.fit-pick').count()), `${sz}: no file, source or name boxes`);
    await page.locator('.fit-row').first().locator('button', { hasText: 'Download' }).click(); await page.waitForTimeout(500);
    const d = sent('/gw/models/download')[0];
    ok(d.name === 'New-35B Example.gguf' && /\/New-35B-Q4_K_M\.gguf$/.test(d.url) && d.use.join() === 'chat,code' && d.count === 1 && d.main === true && !!d.group, `${sz}: one press downloads llmfit's quality under a short name, for Chat and Code`);
    ok(/Make it yours/.test(await page.textContent('#wcTitle')), `${sz}: it moves on while the model downloads`);
    const openOn = page.locator('.wc-field', { hasText: 'Open on' }).locator('select');
    ok(await openOn.inputValue() === 'studio' && (await openOn.locator('option').allTextContents()).join() === 'Studio,Chat,Code,Where I left off', `${sz}: Open on starts on Studio, Where I left off is last`);
    const auto = page.locator('.wc-body .toggle', { hasText: 'Save memories automatically' });
    ok(await auto.isVisible(), `${sz}: with memory on, saving by itself can be set`);
    await page.locator('.wc-body .toggle', { hasText: 'Use memory' }).click(); await page.waitForTimeout(200);
    ok(sent('/gw/memory/enabled')[0].on === false && !(await auto.isVisible()), `${sz}: memory off hides Save memories automatically`);
    await page.locator('.wc-body .toggle', { hasText: 'Use memory' }).click(); await page.waitForTimeout(200);
    ok(await auto.isVisible(), `${sz}: and it comes back with memory on`);
    await openOn.selectOption('chat'); await page.locator('.toggle', { hasText: 'search the web' }).click();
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
    ok(/New-35B Example\.gguf is still downloading/.test(await page.textContent('.wc-body')), `${sz}: one line says a model is still downloading`);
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
    await page.click('.wc-steps button:has-text("Your model")'); await page.waitForTimeout(300);
    ok(/Helper/.test(await page.textContent('.wc-body')) && /In use: Chat, Code/.test(await page.textContent('.wc-body')), `${sz}: models already here are listed`);
    await page.click('.wc-steps button:has-text("Ready")'); await page.waitForTimeout(300); await page.click('.wc-go'); await page.waitForTimeout(600);
    ok(!(await page.isVisible('#welcome')) && await page.getAttribute('body', 'data-view') === 'code', `${sz}: run again, Get started leaves you where you were`);
    await page.click('#railManage'); await page.click('#mdSetup'); await page.waitForSelector('#wcTitle');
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
