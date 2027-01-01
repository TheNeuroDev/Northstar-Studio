// Small things on the page that were broken for some people, each one held here: Windows high contrast, letting go of the mouse
// outside a sheet, buttons that can't be pressed, Phone pings on a bad connection, a status check that hangs, the notice about the
// graphics card, no connection, the arrow keys, and what the installed app says it is. In brackets: the number in the full review.
// Fake gateway, no desktop:   node tests\page_repairs_e2e.js   CHROMIUM=<file> for another browser   SHOTS=1 -> tests\shots\repairs-*.png
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), path = require('path');
const ROOT = path.join(__dirname, '..'), WEB = path.join(ROOT, 'desktop', 'web'), SHOTS = process.env.SHOTS ? path.join(__dirname, 'shots') : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const FAR = 'https://northstar.test', HERE = 'http://127.0.0.1:1240', CODE = FAR + ':8443';
const UI = { labels: { fast: 'Test Fast' }, picker: [['fast', 'Fast', 'test model']], steps: { fast: [4, 12, 8, ''] }, engines: { voice: 'Test Voice', music: 'Test Music' },
  defaultModel: 'fast', editProfile: 'fast', fallbackProfile: 'fast', preloadProfile: 'fast' };
const pings = () => ({ on: true, server: 'https://ntfy.sh', topic: 'made-up-topic', details: false, quiet: { on: true, from: '22:00', to: '07:00' }, types: { done: true, ask: false }, labels: { done: 'Something finishes', ask: 'Code needs you' }, coming: [], error: '' });

// G.st: laid over the status. G.down: no answer at all. G.hang: the status never answers. G.ping: how /gw/notify answers. G.sent: what was posted.
function gateway(G) {
  return async route => {
    const r = route.request(), u = new URL(r.url()), p = u.pathname, m = r.method();
    const cors = { 'access-control-allow-origin': FAR, 'access-control-allow-credentials': 'true' };
    if (u.origin === CODE) return p === '/__northstar/check' ? route.fulfill({ status: 204, headers: cors }) : p.startsWith('/api/') ? route.fulfill({ status: 200, headers: cors, contentType: 'application/json', body: '{"data":{}}' }) : route.fulfill({ status: 200, contentType: 'text/html', body: '<!doctype html><title>OpenCode</title>' });
    const json = (o, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(o) });
    const file = p === '/' ? 'index.html' : /^\/[\w-]+\.(html|js|css|webmanifest)$/.test(p) ? p.slice(1) : null;
    if (file && fs.existsSync(path.join(WEB, file))) return route.fulfill({ status: 200, body: fs.readFileSync(path.join(WEB, file)), contentType: file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.html') ? 'text/html' : 'application/json' });
    if (p === '/gw/ui.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: 'window.NORTHSTAR_UI = ' + JSON.stringify(UI) + ';' });
    if (G.down) return route.abort();
    if (m === 'POST') G.sent.push({ p, b: JSON.parse(r.postData() || '{}') });
    if (p === '/gw/status') { if (G.hang) return; return json({ engine: 'llm', ready: true, profile: null, image: 'off', llm: true, ws: true, code: true, chat_model: 'Test Chat', code_model: 'Test Chat', same_model: true, busy: 0, pending: 0, tasks: 0, saved: 0, switching: null, parked: false,
      answering: 0, clip: null, running: [], installed: { music: true, edit: true, image: true, video: true, voice: true, fast: true, chat: true, clip: true, code: true, cad: true }, ...G.st }); }
    if (p === '/gw/use') return json({ error: 'llm-busy' }, 409);   // what today's gateway says whenever Chat's or Code's model is loaded
    if (p === '/gw/notify') { if (G.ping === 'lost') return route.abort(); if (G.ping === 'none') return json({ error: 'not found' }, 404); G.asked++; return json(G.N); }
    if (p === '/gw/gallery') return json({ items: [], count: 0 });
    if (p === '/gw/chats') return json({ chats: [] });
    if (p === '/gw/voice/voices') return json({ voices: [{ name: 'Test voice' }] });
    if (p === '/gw/code/models') return json({ models: ['a', 'b', 'c'].map(n => ({ file: n + '.gguf', id: n, name: 'Model ' + n, bytes: 1e10, complete: n !== 'b' })), current: 'a.gguf', chat: 'c.gguf', chat_name: 'Model c' });
    if (p === '/gw/code/projects') return json({ root: 'C:\\Code', port: 8443, publicHost: 'northstar.test', projects: [{ name: 'demo', path: 'C:\\Code\\demo', git: false, modified: 1765000000000 }] });
    if (p === '/gw/code/tree') return json({ files: [] });
    if (p === '/gw/code/chats') return json({ chats: [1, 2].map(n => ({ id: 'ses_demo' + n, title: 'Demo chat ' + n, updated: 1765000000000 })) });
    if (p.startsWith('/gw/') || p.startsWith('/llm/')) return m === 'GET' ? json({}) : json({ ok: true });
    return route.fulfill({ status: 404, body: '' });
  };
}

(async () => {
  let browser; try { browser = await chromium.launch({ channel: 'msedge' }); } catch { browser = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {}); }
  let fails = 0, runs = 0;
  const say = (name, c, got) => { runs++; if (!c) fails++; console.log(`${c ? 'ok  ' : 'FAIL'} ${name}${c || got === undefined ? '' : ' -> ' + JSON.stringify(got)}`); };

  // The files themselves (211, 322).
  const man = JSON.parse(fs.readFileSync(path.join(WEB, 'manifest.webmanifest'), 'utf8')), meta = /<meta name="description" content="([^"]*)"/.exec(fs.readFileSync(path.join(WEB, 'index.html'), 'utf8'))[1];
  say('the installed app says what Northstar is, like the page (211)', /chat/i.test(man.description) && /code/i.test(man.description) && man.description === meta, [man.description, meta]);
  const icons = [path.join(ROOT, 'northstar-icon.svg'), path.join(WEB, 'icon.svg')].map(f => fs.readFileSync(f, 'utf8'));
  say('the icon carries no hidden data, and both copies are the same (322)', icons[0] === icons[1] && !/<metadata|c2pa/.test(icons[0]) && icons[0].length < 18000, icons.map(s => s.length));

  const sizes = [['phone', { ...devices['iPhone 13'], viewport: { width: 393, height: 852 }, deviceScaleFactor: SHOTS ? 3 : 1 }], ['half', { viewport: { width: 900, height: 800 } }], ['desktop', { viewport: { width: 1440, height: 900 } }]];
  const one = async ([sz, dev]) => {
    const ok = (name, c, got) => say(`${sz}: ${name}`, c, got);
    // Each part gets its own page: what one leaves behind doesn't leak into the next.
    const part = async (o, fn, at = FAR) => {
      const { ctxo, ...g } = o, G = { st: {}, N: pings(), sent: [], asked: 0, ...g };
      const ctx = await browser.newContext({ ...dev, colorScheme: 'dark', reducedMotion: 'reduce', ignoreHTTPSErrors: true, ...ctxo }); await ctx.route('**/*', gateway(G));
      const page = await ctx.newPage(), errs = []; page.on('pageerror', e => errs.push(String(e).slice(0, 200))); page.setDefaultTimeout(20000);
      await page.goto(at + '/#studio', { waitUntil: 'domcontentloaded' }); await page.waitForFunction(() => document.querySelector('#splash').classList.contains('done')); await page.waitForTimeout(400);
      if (!SHOTS) await page.addStyleTag({ content: '*, ::backdrop { backdrop-filter: none !important; } .ambient { display: none; }' });   // slow to draw without a graphics card, and not what is checked here
      const until = (f, a, timeout = 6000) => page.waitForFunction(f, a, { timeout }).then(() => true, () => false);
      const shot = n => SHOTS && page.screenshot({ path: path.join(SHOTS, `repairs-${sz}-${n}.png`), timeout: 60000 });
      const has = () => page.evaluate(() => { const a = document.activeElement; return a.id || a.dataset.mode || a.dataset.view || a.dataset.tab || a.textContent.trim(); });
      try { await fn({ G, page, until, shot, has }); } catch (e) { ok('ran to its end', false, String(e.stack || e).split("\n").filter(l => !/node_modules/.test(l)).slice(0, 6).join(" ")); }
      ok('no script errors', !errs.length, errs); await ctx.close();
    };

    // Windows high contrast (31): the same button, on and off, has to look different.
    await part({ ctxo: { forcedColors: 'active' } }, async ({ page, shot, until }) => {
      const differs = async (sel, flip) => {
        const b = page.locator(sel).locator('visible=true').first(); await b.evaluate(e => e.scrollIntoView({ block: 'center' })); await page.mouse.move(0, 0); const was = await b.screenshot();
        await b.evaluate(flip); const now = await b.screenshot(); await b.evaluate(flip); return !was.equals(now);
      };
      const pressed = e => e.setAttribute('aria-pressed', e.getAttribute('aria-pressed') !== 'true'), chosen = e => e.setAttribute('aria-selected', e.getAttribute('aria-selected') !== 'true');
      const framed = sel => page.locator(sel).locator('visible=true').first().evaluate(e => parseFloat(getComputedStyle(e).borderTopWidth) > 0 && getComputedStyle(e).borderTopStyle === 'solid');
      const bad = [];
      for (const [sel, flip] of [['#modes button[data-mode="edit"]', chosen], ['#views button[data-view="chat"]', chosen], ['.panel.on .seg button', pressed], ['#ratios .ratio', pressed], ['.seed .lock', pressed], ['#filters button', pressed]]) if (!await differs(sel, flip)) bad.push(sel);
      ok('high contrast: tabs, choices and the seed lock show what is on (31)', !bad.length, bad);
      ok('high contrast: Generate has a frame (31)', await framed('#goBtn')); await page.evaluate(() => scrollTo(0, 0)); await shot('contrast-studio');
      await page.click('#notifyBtn'); await page.evaluate(() => Notify.load());
      const sw = () => differs('#notifySheet .toggle:has(#ntDetails) .switch', e => { e.previousElementSibling.checked = !e.previousElementSibling.checked; });
      ok('high contrast: a switch is there, and on differs from off (31)', await framed('#ntOn + .switch') && (await sw() || await sw()));   // twice: the sheet looks at the settings every 5 s and may put it back in between
      await page.locator('#ntOn').evaluate(e => e.closest('.sheet-body').scrollTo(0, 0)); await shot('contrast-pings'); await page.click('#notifySheet [data-close]');
      await page.click('#views button[data-view="chat"]'); await page.waitForTimeout(300);
      ok('high contrast: Send has a frame, Think shows its state (31)', await framed('#sendBtn') && await differs('#thinkBtn', pressed)); await shot('contrast-chat');
      await page.click('#modelBtn'); await until(() => document.querySelectorAll('.model-item').length === 3);
      ok('high contrast: the model in use stands out (31)', await differs('.model-item:has-text("Model c")', e => { e.classList.toggle('cur'); e.setAttribute('aria-selected', e.classList.contains('cur')); }));
      await page.keyboard.press('Escape'); await page.click('#views button[data-view="code"]'); await page.waitForTimeout(400);
      ok('high contrast: New project has a frame (31)', await framed('.code-cta .go, .code-cta .btn.primary')); await shot('contrast-code');
    });

    if (sz !== 'half') await part({}, async ({ G, page, until, shot, has }) => {
      // Letting go of the mouse outside (36). A finger can't do that: on a phone only the tap outside is checked.
      await page.evaluate(() => document.querySelector('#chatSheet').showModal());
      const box = await page.locator('#chatSheet').boundingBox(), out = [Math.max(4, box.x - 12), Math.max(4, box.y - 12)], open = id => page.$eval(id, d => d.open);
      const drag = async (a, b) => { await page.mouse.move(...a); await page.mouse.down(); await page.mouse.move(...b, { steps: 4 }); await page.mouse.up(); await page.waitForTimeout(60); };
      const mid = [box.x + box.width / 2, box.y + box.height / 2];
      await drag(mid, out); ok('a drag that ends outside keeps the sheet open (36)', await open('#chatSheet'));
      if (!await open('#chatSheet')) await page.evaluate(() => document.querySelector('#chatSheet').showModal());
      await drag(out, mid); ok('and one that only starts there too (36)', await open('#chatSheet'));
      if (!await open('#chatSheet')) await page.evaluate(() => document.querySelector('#chatSheet').showModal());
      await page.mouse.click(...out); ok('a click outside still closes it (36)', !await open('#chatSheet'));
      await page.evaluate(() => { S.lbList = S.gallery = [{ id: '1', kind: 'image', file: 'a.png', prompt: 'a made up hill', width: 512, height: 512 }]; openLb(S.lbList, 0); });
      const say = await page.locator('#lbPrompt').boundingBox(), v = await page.locator('#lbView').boundingBox();
      await drag([say.x + 5, say.y + 5], [v.x + 6, v.y + 6]); ok('marking the words in the viewer keeps it open (36)', await open('#lb'));
      if (await open('#lb')) await page.mouse.click(v.x + 6, v.y + 6); ok('a click beside the picture closes it (36)', !await open('#lb'));

      // Buttons that can't be pressed (129).
      const dull = await page.evaluate(() => { const look = b => { const c = getComputedStyle(b); return c.opacity + c.filter + c.cursor; }, bad = [];
        for (const cls of ['btn', 'btn primary', 'btn solid', 'btn danger solid', 'icon-btn', 'go', 'send', 'tool', 'occ-new']) { const b = el('button', cls, 'x'), n = el('button', cls, 'x'); n.disabled = true; document.body.append(b, n); const c = getComputedStyle(n); if (look(b) === look(n) || c.cursor !== 'not-allowed') bad.push(cls); b.remove(); n.remove(); } return bad; });
      ok('a button that can\'t be pressed looks it (129)', !dull.length, dull);
      if (SHOTS) { await page.evaluate(() => { openVoiceSheet(); }); await page.waitForTimeout(200); await shot('disabled'); await page.evaluate(() => document.querySelector('#voiceSheet').close()); }

      // Phone pings (92, 244).
      const bell = () => page.$eval('#notifyBtn', b => !b.hidden);
      G.ping = 'lost'; await page.evaluate(() => Notify.load()); ok('the bell stays when one request is lost (92)', await bell());
      await page.evaluate(() => { document.querySelector('#notifyBtn').hidden = false; }); await page.click('#notifyBtn');
      ok('and its sheet says so (92)', await until(() => /reach/i.test(document.querySelector('#notifySheet').innerText)));
      G.ping = ''; await page.evaluate(() => Notify.load()); ok('until it is back (92)', !await page.evaluate(() => /can't reach/i.test(document.querySelector('#notifySheet').innerText)));
      await page.evaluate(() => { window.kept = document.querySelector('#ntTypes input'); window.kept.focus(); });
      await page.evaluate(() => Notify.load()); ok('looking again keeps the keyboard where it is (244)', await page.evaluate(() => window.kept.isConnected && document.activeElement === window.kept));
      G.N.types.done = false; await page.evaluate(() => Notify.load()); ok('and still shows what changed elsewhere (244)', !await page.$eval('#ntTypes input', i => i.checked));
      await page.focus('#ntFrom'); await page.fill('#ntFrom', '21:15'); G.N = pings(); await page.evaluate(() => Notify.load()); ok('a time being typed stays (244)', await page.inputValue('#ntFrom') === '21:15', await page.inputValue('#ntFrom'));
      await shot('pings'); await page.click('#notifySheet [data-close]');
      G.ping = 'none'; await page.evaluate(() => Notify.load()); ok('a gateway without pings shows no bell (92)', !await bell()); G.ping = '';

      // Arrow keys (319).
      await page.focus('#modes [aria-selected="true"]'); await page.keyboard.press('ArrowRight'); const a1 = await has(); await page.keyboard.press('End'); const a2 = await has(); await page.keyboard.press('ArrowRight'); const a3 = await has();
      ok('arrow keys and End move through Studio\'s tabs (319)', a1 === 'edit' && a2 === 'cad' && a3 === 'image', [a1, a2, a3]);
      ok('nothing opens until Enter, and only the open tab is a stop for Tab (319)', await page.evaluate(() => cfg.mode === 'image' && [...document.querySelectorAll('#modes button')].filter(b => b.tabIndex === 0).length === 1));
      await page.keyboard.press('ArrowRight'); await page.keyboard.press('Enter'); ok('Enter opens it (319)', await page.evaluate(() => cfg.mode === 'edit' && document.activeElement.tabIndex === 0));
      await page.focus('#views [aria-selected="true"]'); await page.keyboard.press(sz === 'phone' ? 'ArrowRight' : 'ArrowDown'); ok('the rail too, up and down where it stands upright (319)', await has() === 'chat', await has());
      await page.keyboard.press('Enter'); await page.waitForTimeout(300);
      await page.focus('#modelBtn'); await page.keyboard.press('ArrowDown'); await until(() => /Model c/.test(document.activeElement.textContent)); const m1 = await has(); await page.keyboard.press('Home'); const m2 = await has(); await page.keyboard.press('ArrowDown'); const m3 = await has();
      ok('the pick list opens on the model in use, and skips what can\'t be picked (319)', /Model c/.test(m1) && /Model a/.test(m2) && /Model c/.test(m3), [m1, m2, m3]); await shot('models');
      await page.keyboard.press('Escape'); ok('Esc closes it and goes back to its button (319)', await page.isHidden('#modelPop') && await has() === 'modelBtn', await has());
      await page.click('#views button[data-view="code"]'); await page.click('.proj:not(.new)'); await page.waitForSelector('#wsTabs button'); await page.waitForTimeout(500);
      await page.focus('#wsTabs [aria-selected="true"]'); await page.keyboard.press('ArrowRight'); const w1 = await has(); await page.keyboard.press('ArrowLeft'); await page.keyboard.press('ArrowLeft'); const w2 = await has(); ok('Code\'s tabs (319)', w1 === 'art' && w2 === 'set', [w1, w2]);
      await page.focus('#wsUpload'); await page.keyboard.press('Enter'); await page.waitForTimeout(100); const u1 = await has(); await page.keyboard.press('Escape'); ok('the upload menu: in with Enter, out with Esc (319)', u1 === 'Files…' && await page.isHidden('#wsUpMenu') && await has() === 'wsUpload', [u1, await has()]);
      await page.focus('#wsChats'); await page.keyboard.press('ArrowDown'); await until(() => document.querySelectorAll('#wsChatMenu .occ-row').length === 2); await page.waitForTimeout(100);
      const c0 = await has(); await page.keyboard.press('ArrowDown'); const c1 = await has(); await page.keyboard.press('ArrowDown'); const c2 = await has(); await page.keyboard.press('ArrowRight'); const c3 = await page.evaluate(() => document.activeElement.title);
      ok('Code\'s chats: up and down from chat to chat, right to Rename (319)', c0 === 'New chat' && /Demo chat 1/.test(c1) && /Demo chat 2/.test(c2) && c3 === 'Rename', [c0, c1, c2, c3]); await shot('chats');
      await page.keyboard.press('Enter'); await until(() => document.activeElement.matches('#wsChatMenu input')); const inBox = await page.evaluate(() => document.activeElement.tagName), nb = await page.evaluate(() => document.querySelector('#wsChatMenu input').getBoundingClientRect().toJSON());
      await drag([nb.x + 8, nb.y + 8], [nb.x + 8, nb.y + 300]); ok('a drag out of that box keeps it too (36)', await page.isVisible('#wsChatMenu input')); await page.focus('#wsChatMenu input').catch(() => {}); await page.keyboard.press('Escape');
      ok('Esc in a name being changed leaves the menu open (319)', inBox === 'INPUT' && await page.isVisible('#wsChatMenu') && await page.evaluate(() => document.querySelector('#wsChatMenu').contains(document.activeElement)));
      await page.keyboard.press('Escape'); ok('and once more closes it (319)', await page.isHidden('#wsChatMenu') && await has() === 'wsChats', await has());
    });

    // The notice about the graphics card (184, 278).
    await part({}, async ({ G, page, until, shot }) => {
      const card = () => page.evaluate(() => document.querySelector('#sleep').classList.contains('on') ? document.querySelector('.sleep-card').innerText.replace(/\s+/g, ' ') : '');
      const fits = () => page.evaluate(() => { const bad = []; for (const b of document.querySelectorAll('#sleepRow button')) { if (!b.offsetParent) continue; b.scrollIntoView({ block: 'center' }); const r = b.getBoundingClientRect(), t = document.createRange(); t.selectNodeContents(b); const q = t.getBoundingClientRect(); if (q.top < r.top + 2 || q.bottom > r.bottom - 2 || q.left < r.left + 8 || q.right > r.right - 8 || r.height < 44) bad.push([b.textContent.trim(), Math.round(r.width) + 'x' + Math.round(r.height), Math.round(q.width) + 'x' + Math.round(q.height)]); } return bad; });
      const see = async st => { G.st = st; await page.evaluate(() => refreshStatus()); await page.waitForTimeout(80); return card(); };
      await page.fill('#imgPrompt', 'a made up hill'); await page.click('#goBtn'); await until(() => S.pending && S.pending.llm);
      let c = await see({}); ok('Chat only loaded: the notice doesn\'t call it busy (184)', /Chat/.test(c) && !/busy|stops/i.test(c) && /loaded/i.test(c), c); await shot('gpu-idle'); let bad = await fits();
      c = await see({ answering: 1 }); ok('an answer being written: it says so (184)', /answer/.test(c) && /Stop Chat and switch/.test(c), c); await shot('gpu-answering'); bad = bad.concat(await fits());
      c = await see({ running: [{ id: 'c1', kind: 'cad', title: 'a part' }] }); ok('a 3D model being made: it names that (184)', /3D model/.test(c), c);
      c = await see({ engine: 'code' }); ok('Code loaded: it names Code, and its agent (184)', /Code/.test(c) && /agent/.test(c), c);
      await page.evaluate(() => { S.pending.llm = false; }); c = await see({ agent_job: { stage: 'running', mode: 'image' } }); ok('the agent\'s own job has its notice', /Stop it and use the GPU/.test(c), c); await shot('gpu-agent'); bad = bad.concat(await fits());
      ok('every label fits its button (278)', !bad.length, bad);
      if (sz === 'half') for (const width of [680, 641]) { await page.setViewportSize({ width, height: 800 }); await page.waitForTimeout(200); await see({ agent_job: { stage: 'running', mode: 'image' } }); bad = await fits(); const cut = await page.evaluate(() => { const a = document.querySelector('.sleep-card').getBoundingClientRect(), b = document.querySelector('#canvas').getBoundingClientRect(); return a.top < b.top || a.bottom > b.bottom; }); if (cut) bad.push('the card is cut off'); await shot('gpu-agent-' + width); c = await see({ answering: 1 }); ok(`and in a window ${width} wide (278)`, !bad.length, bad); }
      G.st = { queue: true }; await page.evaluate(async () => { S.pending = null; await refreshStatus(); }); await page.click('#goBtn'); await page.waitForTimeout(400);
      ok('with the waiting list there is no such question (184)', !await card() && G.sent.some(s => s.p === '/sdcpp/v1/img_gen'), await card());
    });

    // No connection (266, 281), over the tailnet and at the PC itself.
    if (sz !== 'half') for (const [where, at] of [['away', FAR], ['at the PC', HERE]].slice(0, sz === 'phone' ? 1 : 2)) await part({}, async ({ G, page, until, shot }) => {
      const right = t => where === 'away' ? /Tailscale/.test(t) && !/shortcut/.test(t) : /isn't running/.test(t) && /shortcut/.test(t) && !/Tailscale/.test(t);
      if (where === 'away' && sz === 'desktop') {
        G.hang = true; await page.evaluate(() => { window.t0 = Date.now(); tickStatus(); });
        ok('a status check that hangs counts as no connection after 8 seconds (266)', await until(() => !S.reachable, 0, 11000) && await page.evaluate(() => Date.now() - window.t0 > 6000));
        G.hang = false;
      }
      G.down = true; await page.evaluate(() => refreshStatus()); let t = await page.innerText('.sleep-card'); ok(`${where}: Studio says what to do (281)`, right(t), t); await page.evaluate(() => document.querySelector('#canvas').scrollIntoView()); await shot('offline-studio-' + (at === FAR ? 'away' : 'pc'));
      await page.click('#views button[data-view="chat"]'); await page.evaluate(() => refreshStatus()); await page.waitForTimeout(150);
      t = await page.innerText('#boot'); ok(`${where}: Chat says the same (281)`, right(t), t); await shot('offline-chat-' + (at === FAR ? 'away' : 'pc'));
      await page.evaluate(() => { clearTimeout(statusTimer); }); G.down = false; await page.click('#boot button:has-text("Try again")').catch(() => {}); ok(`${where}: Try again brings Chat back (281)`, await until(() => S.reachable && !document.querySelector('#boot').classList.contains('on'), 0, 3500));
      G.down = true; await page.click('#views button[data-view="studio"]'); await page.evaluate(async () => { await refreshStatus(); clearTimeout(statusTimer); }); G.down = false;
      await page.click('.sleep-card button:has-text("Try again")').catch(() => {}); ok(`${where}: and Studio (281)`, await until(() => S.reachable && !document.querySelector('#sleep').classList.contains('on'), 0, 3500));
    }, at);
  };
  await Promise.all(sizes.map(one));   // the window half as wide has the desktop's layout: only what looks different there
  await browser.close(); console.log(fails ? `${fails} of ${runs} failed` : `all ${runs} ok`); process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
