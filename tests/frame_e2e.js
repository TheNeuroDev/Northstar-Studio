// The new frame (desktop\web\frame.html): its bar, its sections, Back, the news from the computer, Activity, messages, look, keyboard
// and sizes. A made-up Northstar over a real connection (frame_fake.js), so a cut line is a cut line.
//   node tests\frame_e2e.js [part ...] [--shots]     parts: open keep trouble go back live entrance yours motion activity say look keys sizes phone
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw; const fs = require('fs'), path = require('path'), fake = require('./frame_fake');
const args = process.argv.slice(2), SHOTS = args.includes('--shots') ? path.join(__dirname, 'shots') : null, only = args.filter(a => !a.startsWith('--'));
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const wait = ms => new Promise(r => setTimeout(r, ms));
const PHONE = { ...devices['iPhone 13'], viewport: { width: 393, height: 852 }, screen: { width: 393, height: 852 }, deviceScaleFactor: SHOTS ? 2 : 1 }, WIDE = { viewport: { width: 1440, height: 900 } }, HALF = { viewport: { width: 760, height: 900 } };
let browser, runs = 0, fails = 0;
const say = (name, c, got) => { runs++; if (!c) fails++; console.log(`${c ? 'ok  ' : 'FAIL'} ${name}${c || got === undefined ? '' : ' -> ' + JSON.stringify(got)}`); return c; };

// One page with a Northstar of its own. o.set changes that Northstar before the page opens.
async function part(name, dev, fn, { at = '#chat', set, look, was, broken, slow, ...ctxo } = {}) {
  const f = await fake.start(); if (set) set(f.G);
  const ctx = await browser.newContext({ ...dev, colorScheme: 'dark', ...ctxo }), p = await ctx.newPage(), errors = []; p.setDefaultTimeout(40000); p.setDefaultNavigationTimeout(40000);
  p.on('pageerror', e => errors.push(String(e.stack || e).slice(0, 300))); require('./csp').watch(p, errors);
  if (!slow) await ctx.addInitScript(() => { const t = top === window && setInterval(() => { if (typeof Entrance !== 'undefined') { clearInterval(t); Entrance.sky?.skip(); } }, 30); });   // the way in, pressed away as a person can. `entrance` looks at it
  if (look) await ctx.addInitScript(l => { if (!localStorage.getItem('northstar.look')) localStorage.setItem('northstar.look', JSON.stringify(l)); }, look);
  if (was) await ctx.addInitScript(w => { for (const k in w) if (localStorage.getItem(k) === null) localStorage.setItem(k, w[k]); }, was);
  // The last presses, for a check that failed: where each one fell, and on what.
  await ctx.addInitScript(() => { const l = window.__press = []; for (const k of ['pointerdown', 'pointerup', 'pointercancel', 'click']) addEventListener(k, e => { const b = e.target.closest && e.target.closest('button, a, input, select') || e.target, r = b.getBoundingClientRect ? b.getBoundingClientRect() : {}; l.push(`${Math.round(performance.now())} ${k} ${Math.round(e.clientX)},${Math.round(e.clientY)} on ${(b.innerText || b.tagName || '').trim().slice(0, 24)} @${Math.round(r.y)}+${Math.round(r.height)}`); if (l.length > 9) l.shift(); }, true); });
  if (process.env.SLOW) await (await ctx.newCDPSession(p)).send('Emulation.setCPUThrottlingRate', { rate: +process.env.SLOW });   // SLOW=5: as on a computer that is five times slower. It finds the test, or the page, that only works when nothing takes time
  if (dev.isMobile) { const s = await ctx.newCDPSession(p); await s.send('Emulation.setSafeAreaInsetsOverride', { insets: { top: 59, bottom: 34 } }).catch(() => {}); }
  const ok = (n, c, got) => say(`${name}: ${n}`, c, got), t = {
    f, G: f.G, p, ctx, ok, old: () => p.frame({ name: 'northstar-inside' }),
    open: async (hash = at) => { await p.goto(f.url + '/' + hash); await t.in(); },
    in: async () => { await p.waitForSelector('#splash.done', { state: 'attached', timeout: 25000 }); await t.stands('.own > *'); },   // it is open, and a section of the frame's own has come in
    until: async (n, c, ms = process.env.GITHUB_ACTIONS || process.env.SLOW ? 20000 : 6000) =>   // (GitHub's machines draw without a graphics card, two pages at once)
      { let v; for (const end = Date.now() + ms; ;) { try { v = await c(); } catch (e) { v = null; } if (v) return ok(n, true); if (Date.now() > end) return ok(n, false, await t.where()); await wait(60); } },
    where: () => p.evaluate(() => ({ hash: location.hash, state: history.state, at: document.body.dataset.at, open: [...document.querySelectorAll('dialog[open]')].map(d => d.id), len: history.length, presses: window.__press })).catch(e => String(e)),
    stands: s => p.evaluate(s => Promise.all([...document.querySelectorAll(s)].flatMap(e => e.getAnimations()).map(a => a.finished.catch(() => {}))).then(() => {}), s),   // a window comes from its button: only then can it be measured
    at: () => p.evaluate(() => document.body.dataset.at), text: s => p.locator(s).innerText(), shot: async n => { if (SHOTS) { await wait(250); await p.screenshot({ path: path.join(SHOTS, `frame-${n}.png`) }).catch(e => console.log('no picture', n, String(e).slice(0, 80))); } },
    job: (id, kind, state, more = {}) => ({ id, kind, state, title: 'a made-up ' + kind, asked: Date.now(), changed: Date.now(), ...more }),
  };
  try { await t.open(); await fn(t); } catch (e) { ok('ran to its end', false, String(e.stack || e).slice(0, 500)); }
  if (!broken) ok('no script errors', !errors.length, errors); await ctx.close(); await f.stop();
}
const go = (p, where) => p.click(`#sections [data-go="${where}"]`);

// A sentence, and what of it must not be in a public report.
const LEAKS = [['at C:\\Users\\Ann B\\a trip.png', 'Ann'], ['at C:/Users/Ann/x.png', 'Ann'], ['"C:\\Users\\Ann B\\My trip to Rome.png"', 'Rome'], ['\\\\NAS-ANN\\models\\a.gguf', 'ANN'], ['file:///C:/Users/Ann/a.png', 'Ann'], ['D:\\Code\\secret-plan: failed', 'secret'], ['No project "secret plan" here', 'secret'],
  ['prompt: my daughter Ann', 'Ann'], ["{'prompt': 'my daughter Ann'}", 'Ann'], ['{"negative_prompt":"Ann"}', 'Ann'], ['http://100.100.0.0:1240', '100.100'], ['[fd7a:115c:a1e0::1234]:1240', 'a1e0'], ['ann-pc.example.ts.net', 'example'], ['host ANN-PC gone', 'ANN'], ['http://localhost:1240/gw/file/2026/Ann.png', 'Ann'], ['to ann@example.test', 'example'], ['see https://private.test/ann/page now', 'private.test']];
const PARTS = {
  // The switch per computer and per device, and the way out.
  async open() {
    await part('open', WIDE, async ({ p, G, f, ok, ctx, open }) => {
      ok('the new frame shows, with today\'s page inside it once', await p.locator('#bar').isVisible() && await p.locator('iframe').count() === 1);
      ok('Voice Control is out of sight until it works', await p.frame({ name: 'northstar-inside' }).evaluate(() => { applyView('code'); const is = [...document.querySelectorAll('button, h1, h2, h3')].filter(e => /voice control/i.test(e.textContent + (e.getAttribute('aria-label') || '')) && e.checkVisibility()).map(e => e.outerHTML.slice(0, 80)); applyView('chat'); return is.length; }) === 0);
      ok('its own bars are gone inside', await p.frameLocator('#old').locator('#top, #siderail').evaluateAll(l => l.every(e => !e.offsetParent)));
      ok('it says when it was ready (tests\\measure.js)', await p.evaluate(() => performance.getEntriesByName('northstar-ready').length) === 1);
      G.frame = 'old'; await p.goto(f.url + '/'); await p.waitForSelector('#top', { state: 'visible' }); ok('switched off: today\'s page, and nothing of the new one', await p.locator('#top').isVisible() && !(await p.locator('#sections').count()) && !(await p.locator('text=Try the new look').count()));
      G.frame = 'try'; await p.goto(f.url + '/'); await p.waitForSelector('#top', { state: 'visible' }); ok('try: today\'s page until this device says otherwise', await p.locator('#top').isVisible());
      await p.locator('#railManage').click(); await p.locator('text=Try the new look on this device').click(); await p.waitForSelector('#sections'); await p.waitForSelector('#splash.done', { state: 'attached', timeout: 25000 });
      ok('one press in Settings turns it on for this device', await p.locator('#bar').isVisible() && (await ctx.cookies()).find(c => c.name === 'northstar-frame')?.value === 'new');
      await go(p, 'manage'); await p.frameLocator('#old').locator('text=Text size, motion and hints').click(); await p.click('button:visible:has-text("Back to the old look on this device")'); await p.waitForSelector('#top');
      ok('and one press takes it back', !(await p.locator('#sections').count()));
    });
    await part('Voice Control was open last', WIDE, async ({ p, ok, old, at, until }) => {
      await go(p, 'code'); await until('Code', async () => await at() === 'code'); await wait(600); ok('and it stays out of sight', !(await old().locator('.vc-head').evaluateAll(l => l.filter(e => e.checkVisibility()).length)));
    }, { was: { 'northstar.code.pane': '"voice"' } });
    await part('full pages', PHONE, async ({ p, ok, f }) => {
      await go(p, 'studio'); await p.waitForSelector('#top'); ok('Studio opens as a page of its own when chosen', p.url().startsWith(f.url + '/?full=1') && await p.locator('#goBtn').isVisible(), p.url());
      await p.locator('[data-view="chat"]:visible').first().click(); await p.waitForSelector('#sections'); ok('Chat there leads back into the frame', p.url().endsWith('/#chat'), p.url());
    }, { look: { full: true } });
    const old = async p => { await p.waitForSelector('#top', { state: 'visible', timeout: 15000 }); return !(await p.locator('#sections').count()); };
    await part('the page inside doesn\'t come', PHONE, async ({ p, G, ok, until, shot }) => {
      await until('it says so', () => p.locator('.away').count(), 15000); await shot('phone-stuck'); await go(p, 'studio'); await p.click('button:visible:has-text("Back to the old look on this device")'); ok('and the way back is right there', await old(p));
    }, { set: G => { G.noInside = true; } });
    const stuck = async (p, G) => { G.broken = true; G.v = 2; await p.reload(); await p.waitForSelector('#splash.failed button:visible', { timeout: 20000 }); G.broken = false; };
    await Promise.all([part('its own scripts don\'t start', PHONE, async ({ p, ok, G, shot }) => {
      await stuck(p, G); await shot('phone-not-open'); await p.click('button:visible:has-text("Back to the old look on this device")'); ok('the star gives way to the way back', await old(p));
    }, { broken: true }), part('its own scripts didn\'t start', PHONE, async ({ p, G, until }) => {
      await stuck(p, G); await p.click('#splashAgain'); await until('Try again opens it', () => p.locator('#sections').isVisible(), 15000);
    }, { broken: true }), part('its own scripts are slow', PHONE, async ({ p, G, at, until }) => {
      G.late = 13500; G.v = 2; await p.reload({ waitUntil: 'commit' }); await until('it says so, with a way back', async () => await p.locator('#splash.failed button:visible').count() === 2 && /hasn't opened yet/.test(await p.innerText('#splash')), 13400); await until('and that is gone once they are there', async () => !(await p.locator('#splash').isVisible()) && await p.locator('#sections').isVisible(), 20000);
      await go(p, 'studio'); await until('every section can be reached', async () => await at() === 'studio');
    })]);
    await part('back at today\'s gateway', WIDE, async ({ p, G, ok }) => {
      await go(p, 'manage'); await p.frameLocator('#old').locator('text=Text size, motion and hints').click(); G.frame = 'old'; await p.click('button:visible:has-text("Back to the old look on this device")'); ok('the way back works there too', await old(p));
    });
    await part('first start', WIDE, async ({ p, ok }) => {
      await p.waitForTimeout(500); ok('behind setup stands only space, not the page', !(await p.frameLocator('#old').locator('.shell').isVisible()) && await p.frameLocator('#old').locator('.shell').evaluate(e => getComputedStyle(e).opacity) === '0');
      ok('the welcome has the whole window', await p.frameLocator('#old').locator('#welcome').isVisible() && !(await p.locator('#bar').isVisible()));
    }, { at: '', set: G => { G.ui = { setup: true }; } });
  },
  // The page is kept on the device: it opens at once, and never as an old version.
  async keep() {
    await part('kept page', PHONE, async ({ p, G, f, ok, until }) => {
      const done = () => p.waitForSelector('#splash.done', { state: 'attached', timeout: 15000 }), kept = () => p.evaluate(async () => (await (await caches.open('northstar-page')).keys()).map(k => new URL(k.url).pathname + new URL(k.url).search)), mark = m => p.locator(`meta[name="${m}"]`).count();
      await until('it takes the page over at the first visit', () => p.evaluate(() => !!navigator.serviceWorker.controller)); await p.reload(); await done(); await until('and keeps it with its scripts', async () => { const l = await kept(); return l.includes('/') && l.includes('/?inside=1') && l.some(k => /^\/frame\.js\?v=/.test(k)); });
      ok('nothing of yours is kept', !(await kept()).some(k => /gw|api|sdcpp/.test(k)), await kept());
      G.slow = 5000; let t = Date.now(); await p.reload({ waitUntil: 'commit' }); await p.waitForSelector('#splash', { state: 'attached' }); const star = Date.now() - t; await done(); G.slow = 0; ok(`the star is there in ${star} ms although the computer takes 5000`, star < 3500, star);
      // A late answer can say "there is a new one" to a page that is open already. That is a message, no second try: the next opening still takes the new version.
      await wait(Math.max(0, 6000 - (Date.now() - t))); await p.evaluate(() => navigator.serviceWorker.dispatchEvent(new MessageEvent('message', { data: { page: 'new' } }))); await until('open already: it says that there is a new version', () => p.locator('.say', { hasText: 'Northstar was updated' }).isVisible());
      G.mark = '<meta name="second">'; await p.reload(); await done();
      // (Where the answer comes after the page had to open, a message offers the new version instead: a press, and it is there.)
      await until('after an update the new version is what opens', async () => { const b = p.locator('.say button', { hasText: 'Open the new version' }); if (await b.count()) await b.click({ timeout: 2000 }).catch(() => {}); return mark('second'); }); await until('and in the page inside too', async () => await p.frameLocator('#old').locator('meta[name="second"]').count() === 1);
      // And another one within 20 seconds: it doesn't open by itself a second time, but says so, and the button opens it.
      G.mark = '<meta name="soon">'; await p.evaluate(() => localStorage.setItem('northstar.renewed', Date.now())); await p.reload(); await done(); await until('two updates in a row: the second is said, not kept quiet', () => p.locator('.say', { hasText: 'Northstar was updated' }).isVisible()); await p.locator('.say button', { hasText: 'Open the new version' }).click(); await until('and its button opens it', () => mark('soon')); await done();
      // On a slow device the page inside comes after the time that a slow connection gets: the question is still waited for.
      await p.evaluate(() => localStorage.removeItem('northstar.renewed')); await p.route('**/gw/ui.js', async r => { await wait(3200); await r.continue(); }); G.slow = 1500; G.mark = '<meta name="third">'; await p.reload(); await done(); await wait(300); G.slow = 0; ok('also when opening takes longer than that', await mark('third') === 1 && await p.frameLocator('#old').locator('meta[name="third"]').count() === 1 && !(await p.locator('.say').count())); await p.unroute('**/gw/ui.js');
      // The update comes between the two questions: the frame is still the right one, the page inside is not. The next opening has both.
      await p.evaluate(() => localStorage.removeItem('northstar.renewed')); G.insideLate = 7000; await p.reload(); await until('the page inside is still asked for', () => !G.insideLate); G.mark = '<meta name="fourth">';
      await until('an update between the two questions: a press on the message opens both pages anew', async () => { const b = p.locator('.say button', { hasText: 'Open the new version' }); if (await b.count()) await b.click({ timeout: 2000 }).catch(() => {}); return await mark('fourth') === 1 && await p.frameLocator('#old').locator('meta[name="fourth"]').count() === 1; }, 30000); await done();
      const n = (await kept()).length; await p.reload(); await done(); ok('nothing piles up', (await kept()).length === n, [n, (await kept()).length]);
      G.v = 2; await p.evaluate(() => localStorage.removeItem('northstar.renewed')); await p.reload(); await done(); await wait(600); await p.reload(); await done(); await wait(300); const l = await kept(); ok('of the version before nothing is left', l.length === n && l.filter(k => k.startsWith('/frame.js')).length === 1, l);
      let opened = 0; const count = q => { if (q.isNavigationRequest() && q.frame() === p.mainFrame()) opened++; }; p.on('request', count); G.each = true; await p.evaluate(() => localStorage.removeItem('northstar.renewed')); await p.reload(); await done(); await wait(2500); ok('a page that is another one every time opens twice at most, not for ever', opened <= 2, opened); G.each = false; p.off('request', count);
      await p.reload(); await done(); await wait(500); G.slow = 7000; t = Date.now(); await p.reload({ waitUntil: 'commit' }); await done(); ok(`a computer that takes 7 seconds doesn't hold the star (${Date.now() - t} ms)`, Date.now() - t < 6900, Date.now() - t); G.slow = 0; await wait(300);
      await wait(200); G.gone = G.away = true; f.drop(); await p.reload(); await until('with the computer off it opens too, and says so', () => p.locator('.away').isVisible(), 20000); G.gone = G.away = false;
      await p.click('.away button', { timeout: 3000 }).catch(() => {});   // it may have gone on by itself before the press
      await until('and goes on when it is back', async () => !(await p.locator('.away').count()));
      G.frame = 'old'; await p.evaluate(() => localStorage.removeItem('northstar.renewed')); await p.reload(); await until('switched off on the computer: the old look, right away', () => p.locator('#top').isVisible(), 15000);
      await p.reload(); await until('and nothing is kept any more', async () => await p.evaluate(async () => (await caches.keys()).length + (await navigator.serviceWorker.getRegistrations()).length) === 0);
    });
  },
  // A device or a computer in trouble never costs the page, and never leaves an old version standing.
  async trouble() {
    const done = p => p.waitForSelector('#splash.done', { state: 'attached', timeout: 20000 }), mark = (p, m) => p.locator(`meta[name="${m}"]`).count(), fresh = p => p.evaluate(() => localStorage.removeItem('northstar.renewed'));
    const kept = async (p, until) => { await until('it is kept', async () => await p.evaluate(async () => !!navigator.serviceWorker.controller)); await p.reload(); await done(p); await until('with both pages', () => p.evaluate(async () => { const b = await caches.open('northstar-page'); return await b.match('/') && await b.match('/?inside=1'); })); };
    await part('Northstar is off, the computer is on', PHONE, async ({ p, G, f, ok, until }) => {
      await kept(p, until); G.code = 502; f.drop(); await fresh(p); await p.reload(); await until('the page opens, and says that it can\'t reach the computer', async () => await p.locator('.away').isVisible() && await p.locator('#sections').count(), 20000);
      await p.reload(); await until('and the next time too', async () => await p.locator('.away').isVisible() && await p.locator('#sections').count(), 20000);
      G.code = 0; await until('it goes on by itself', async () => !(await p.locator('.away').count()), 12000); await p.reload(); await done(p); ok('and is still kept', await p.evaluate(async () => !!(await (await caches.open('northstar-page')).match('/'))));
    });
    const full = 'Cache.prototype.put = () => Promise.reject(new DOMException("full", "QuotaExceededError"));\n', none = 'CacheStorage.prototype.open = () => Promise.reject(new DOMException("broken", "UnknownError"));\n';
    for (const [name, first] of [['no room left on the device', full], ['its store is broken', none]]) await part(name, PHONE, async ({ p, G, ok, until }) => {
      await until('the frame has its helper', () => p.evaluate(() => !!navigator.serviceWorker.controller)); for (const i of [1, 2]) { await p.reload(); await done(p); ok(`opening ${i} after that shows the page`, await p.locator('#sections').count() === 1); }
      G.mark = '<meta name="second">'; await fresh(p); await p.reload(); await done(p); ok('an update is there', await mark(p, 'second') === 1);
      G.frame = 'old'; await fresh(p); await p.reload(); await until('and frame-old works', async () => await p.locator('#top').isVisible() && !(await p.locator('#sections').count()), 15000);
    }, { set: G => { G.swFirst = first; } });
    await part('kept, then no room for the update', PHONE, async ({ p, G, ok, until }) => {
      await kept(p, until); G.swFirst = full; await p.evaluate(async () => { const r = await navigator.serviceWorker.getRegistration(); await r.update(); }); await wait(600); G.mark = '<meta name="second">';
      for (const i of [1, 2, 3]) { await fresh(p); await p.reload(); await done(p); await until(`opening ${i} is the new version, not the kept one`, () => mark(p, 'second')); }
    });
    await part('an update that is taken back', PHONE, async ({ p, G, ok, until }) => {
      await kept(p, until); const at = await p.evaluate(async () => (await (await caches.open('northstar-page')).keys()).map(k => k.url).find(u => u.includes('/core.js')));
      G.v = 2; await p.evaluate(async at => { await (await caches.open('northstar-page')).delete(at); await (await fetch(at, { cache: 'reload' })).text(); }, at);
      ok('today\'s content is never kept under an old name', await p.evaluate(async at => !(await (await caches.open('northstar-page')).match(at)), at));
    });
  },
  async go() {
    for (const [name, dev] of [['wide', WIDE], ['phone', PHONE]]) await part('sections, ' + name, dev, async ({ p, ok, at, until, old, shot, text }) => {
      for (const [k, title] of [['studio', 'Studio'], ['gallery', 'Gallery'], ['code', 'Code'], ['chat', 'Chat'], ['manage', 'Settings']]) {
        await go(p, k); await until(`${k} opens`, async () => await at() === k && await p.locator(`#sections [data-go="${k}"]`).getAttribute('aria-current') === 'page'); await shot(`${name}-${k}`);
        if (k === 'gallery' || k === 'manage' || k === 'code') ok(`${k} has its name in the bar`, await text('#where') === title, await text('#where'));
      }
      await go(p, 'gallery'); await until('the gallery again', async () => await at() === 'gallery'); await wait(200); await p.reload(); await p.waitForSelector('#splash.done', { state: 'attached', timeout: 25000 }); await until('a reload stays in the gallery', async () => await at() === 'gallery'); await go(p, 'studio'); await until('Studio is not the gallery', async () => await at() === 'studio'); await p.reload(); await p.waitForSelector('#splash.done', { state: 'attached', timeout: 25000 }); await wait(500); ok('a reload stays in Studio', await at() === 'studio', await at()); await go(p, 'manage'); await until('Settings', async () => await at() === 'manage');
      ok('the window title says where you are', (await p.title()).startsWith('Settings') || await p.title() === 'Northstar');
      await go(p, 'studio'); await until('Studio again, Settings closed', async () => await at() === 'studio' && !(await old().locator('dialog[open]').count()));
      await p.click('#tabs [data-k="music"]'); await until('Studio\'s tabs are in the bar and work', () => old().locator('#modes [data-mode="music"][aria-selected="true"]').count());
      await go(p, 'code'); await old().locator('#codeView >> text=demo').first().click(); await until('a project\'s views are in the bar', () => p.locator('#tabs button').count().then(n => n > 1)); await shot(name + '-project');
      await old().evaluate(() => { document.querySelector('#codeFrame, .code-frame iframe, iframe').dataset.mine = 'yes'; });
      await go(p, 'chat'); await until('away from Code', async () => await at() === 'chat'); await go(p, 'code'); await until('back in Code', async () => await at() === 'code');
      ok('the project is as it was left', await old().evaluate(() => !!document.querySelector('iframe[data-mine]')));
    });
  },
  async back() {
    await part('Back, phone', PHONE, async ({ p, ok, at, until, old, where }) => {
      const open = () => p.locator('dialog[open]').count(), inside = s => old().locator(s).count();
      await go(p, 'studio'); await until('Studio', async () => await at() === 'studio'); await wait(150); await go(p, 'code'); await until('Code', async () => await at() === 'code'); await wait(150);
      await p.goBack(); await until('one step back is Studio', async () => await at() === 'studio'); await p.goBack(); await until('and then Chat', async () => await at() === 'chat'); await wait(150);
      await p.goForward(); await until('forward works too', async () => await at() === 'studio'); await wait(150); await p.goBack(); await until('Chat', async () => await at() === 'chat'); await wait(150);
      for (const [n, s] of [['Status', '#statusBtn'], ['Activity', '#actBtn'], ['the title\'s menu', '#whereBtn']]) { await p.click(s); await until(n + ' opens', open); await wait(150); await p.goBack(); await until(`Back closes ${n}`, async () => !(await open()) && await at() === 'chat'); await wait(150); }
      await p.click('#menuBtn'); await until('the list of chats opens', () => inside('#chatRail.open')); await wait(150); await p.goBack(); await until('Back closes it', async () => !(await inside('#chatRail.open')) && await at() === 'chat'); await wait(150);
      await go(p, 'manage'); await until('Settings opens', () => inside('#modelsSheet[open]')); await wait(150); await p.goBack(); await until('Back closes Settings', async () => !(await inside('#modelsSheet[open]')) && await at() === 'chat'); await wait(150);
      const before = (await where()).state; await p.click('#statusBtn'); await until('Status', open); await wait(150); await p.click('#status .sheet-head .ib'); await until('closed by its cross', async () => !(await open())); await wait(200);
      ok('closed by hand leaves no empty step', JSON.stringify((await where()).state) === JSON.stringify(before), [before, await where()]);
      // On a slow phone the next press comes while the step of what was just closed is still being taken back. (took: that step is gone. Before, the state of the closed window looks the same.)
      const during = async sel => { await p.click('#statusBtn'); await until('Status again', open); await wait(200); await p.evaluate(sel => { window.took = false; addEventListener('popstate', () => { window.took = true; }, { once: true }); const real = history.back; history.back = function () { delete history.back; real.call(history); document.querySelector(sel).click(); }; }, sel); await p.keyboard.press('Escape'); await until('the closed one is off the list of steps', () => p.evaluate(sel => { const s = history.state; if (!window.took) return false; return sel === '#actBtn' ? s.n === 1 && document.querySelector('#activity').open : s.at === 'studio' && s.n === 0; }, sel)); };
      await during('#actBtn'); ok('Activity, opened at that moment, stays open', await p.locator('#activity[open]').count() === 1); await p.goBack(); await until('and Back closes it', async () => !(await open()) && await at() === 'chat'); await wait(200);
      await during('[data-go="studio"]'); ok('and Studio, chosen at that moment, stays', await at() === 'studio', await where()); await p.goBack(); await until('and Back is Chat', async () => await at() === 'chat'); await wait(200);
      await go(p, 'studio'); for (let i = 0; i < 3; i++) { await wait(150); await go(p, 'studio'); } await wait(200); await p.goBack(); await until('the same section pressed again adds no step', async () => await at() === 'chat'); await wait(200);
      // A step back that a project in Code swallowed: nothing is heard of it here.
      await p.click('#statusBtn'); await until('Status', open); await wait(200); await p.evaluate(() => { history.back = function () { delete history.back; }; }); await p.keyboard.press('Escape'); await wait(1400);
      await p.click('#actBtn'); await until('Activity after a lost step', open); await wait(200); await p.goBack(); await until('Back closes it', async () => !(await open()) && await at() === 'chat'); await wait(200);
      await go(p, 'studio'); await until('Studio', async () => await at() === 'studio'); await wait(200); await p.goBack(); await until('and Back leaves Studio', async () => await at() === 'chat'); await wait(200);
      await go(p, 'gallery'); await until('Gallery', async () => await at() === 'gallery'); await wait(200);
      await old().locator('#archive img').first().click(); await until('a picture opens over all', async () => await inside('#lb[open]') && !(await p.locator('#bar').isVisible())); await wait(150); await p.goBack(); await until('Back closes the picture', async () => !(await inside('#lb[open]')) && await p.locator('#bar').isVisible() && ['gallery', 'studio'].includes(await at())); await wait(150);
      await go(p, 'code'); await until('Code', async () => await at() === 'code'); await old().locator('#codeView >> text=demo').first().click(); await until('a project', () => inside('#codeView[data-state="workspace"]')); await wait(200); await p.goBack(); await until('Back leaves the project, not Code', async () => await inside('#codeView:not([data-state="workspace"])') && await at() === 'code');
      await p.reload(); await p.waitForSelector('#splash.done', { state: 'attached', timeout: 25000 }); ok('a reload stays in the section', await at() === 'code', await where());
      await wait(200); await p.goBack(); await until('and Back still works after it', async () => await at() !== 'code');
    });
    // A project in Code writes steps into the same history when you open chats in it. OpenCode is played by a page that does that.
    await part('Back after a project', PHONE, async ({ p, ctx, old, at, until, ok, where }) => {
      const open = () => p.locator('dialog[open]').count(), inside = () => old().locator('#codeView[data-state="workspace"]').count();
      await ctx.route(u => u.searchParams.has('directory') || /\/(server|[\w-]+\/session)/.test(u.pathname), r => r.fulfill({ contentType: 'text/html', body: '<title>OpenCode</title><button onclick="history.pushState({}, \'\')">next chat</button>' }));
      await go(p, 'code'); await old().locator('#codeView >> text=demo').first().click(); await until('the project', inside); await until('and OpenCode in it', () => p.frames().at(-1).locator('text=next chat').count()); await wait(300);
      for (let i = 0; i < 3; i++) { await p.frames().at(-1).locator('text=next chat').click(); await wait(80); }
      await old().locator('#wsProjects').click(); await until('Projects leaves it', async () => !(await inside())); await wait(300); await p.click('#statusBtn'); await until('Status', open); await wait(200); await p.goBack().catch(() => {}); await until('one Back closes Status', async () => !(await open())); await wait(200);
      await go(p, 'chat'); await until('Chat', async () => await at() === 'chat'); await wait(200); await p.goBack().catch(() => {}); await until('and Back from Chat is Code', async () => await at() === 'code');
    });
    // Code's settings, opened from its start page: no project, and Back leads to the start page again.
    for (const [name, dev] of [['phone', PHONE], ['wide', WIDE]]) await part('Code\'s settings, ' + name, dev, async ({ p, old, at, until, ok, text, shot }) => {
      const state = s => old().locator(`#codeView[data-state="${s}"]`).count(); await go(p, 'code'); await old().click('#codeSettings'); await until('they open', () => state('settings')); await until('with their name in the bar and no tabs', async () => await text('#where') === 'Settings' && !(await p.locator('#tabs button').count())); await shot(name + '-code-settings');
      await wait(200); await p.goBack(); await until('Back leads to the start page', async () => await state('launcher') && await at() === 'code'); await until('which has its name again', async () => await text('#where') === 'Code'); await wait(200);
      await old().click('#codeSettings'); await until('open again', () => state('settings')); await wait(200); await old().click('#wsProjects'); await until('its own way back works too', () => state('launcher')); await wait(300);
      await go(p, 'chat'); await until('Chat', async () => await at() === 'chat'); await wait(200); await p.goBack(); await until('and Back from Chat is Code', async () => await at() === 'code'); ok('at its start', await state('launcher') === 1);
    });
    // Forty presses without waiting, windows and sections and Back in between. When all is quiet, the history says what is shown.
    await Promise.all([1, 2, 3].map(seed => part('quick presses ' + seed, PHONE, async ({ p, ok, where }) => {
      // (out: steps back that are asked for and not taken yet. On a busy machine the history still shows the old step then, and four at once left the page.)
      const log = await p.evaluate(async seed => {
        let out = 0; addEventListener('popstate', () => { out = Math.max(0, out - 1); }); const may = () => history.state && history.state.i - out > 2, back = () => { out++; history.back(); log.push('back'); };
        const rnd = n => (seed = (seed * 1103515245 + 12345) % 2147483648) % n, log = [], press = s => { const e = document.querySelector(s); if (e) e.click(); log.push(s); };
        for (let i = 0; i < 40; i++) {
          const d = document.querySelector('dialog[open]'), r = rnd(10);
          if (d) { if (r < 4) press('dialog[open] .sheet-head .ib'); else if (r < 8 && may()) back(); }
          else if (r < 2) press('#statusBtn'); else if (r < 4) press('#actBtn'); else if (r < 8) press(`[data-go="${['chat', 'studio', 'code', 'manage', 'gallery'][rnd(5)]}"]`); else if (may()) back();
          await new Promise(r => setTimeout(r, [5, 20, 40, 70, 130, 200][rnd(6)]));
        }
        await new Promise(r => setTimeout(r, 2500)); return log;
      }, seed * 77);
      const w = await where(), n = w.open.length + (w.at === 'manage' ? 1 : 0); ok('the history says what is shown', w.state && w.state.n === n && (w.state.at === w.at || w.at === 'manage' || w.at === 'gallery' && w.state.at === 'studio'), [w, log.slice(-8)]);
    }, { look: { motion: 'off', hints: false } })));
  },
  // How things stand comes as news over one line. Cut it as often as you like: nothing is missed.
  async live() {
    // Long enough that the pauses between two tries would have grown past what anybody waits for.
    const long = part('away for three quarters of a minute', PHONE, async ({ p, f, G, until }) => {
      await until('connected', () => f.streams.size === 1); G.away = true; f.drop(); await wait(45000); G.away = false; await until('it comes back by itself within twelve seconds', async () => f.streams.size === 1 && !(await p.locator('.away').count()), 12000);
    });
    await part('news', WIDE, async ({ p, f, G, ok, until, old, text, job }) => {
      await until('connected, over one line', () => f.streams.size === 1); await until('nothing loaded: Idle', async () => await text('#statusText') === 'Idle');
      const asks = G.asks; G.st = { engine: 'llm', ready: true }; f.say('status'); await until('a loaded model shows at once', async () => await text('#statusText') === 'Ready', 1500);
      await until('the page inside hears it too', () => old().evaluate(() => S.engine === 'llm' || (S.st || {}).engine === 'llm'));
      await wait(4500); ok('nobody asks every second any more', G.asks - asks < 3, G.asks - asks);
      await go(p, 'manage'); await old().waitForSelector('#modelsSheet[open]'); G.down = [{ id: 'd1', name: 'Made-up model', state: 'getting', bytes: 6e9, have: 2e9, can: ['pause', 'stop'] }]; f.say('downloads');
      await until('Settings hears of a download over the same line', () => old().locator('#modelsSheet').getByText('Made-up model').count()); ok('still one line', f.streams.size === 1, f.streams.size);
      await go(p, 'chat'); G.down = []; f.say('downloads');
      // Fifty cuts, and something changes during every one of them.
      let missed = 0; const began = Date.now(); for (let i = 1; i <= 50; i++) {
        f.drop(); G.line = [job('j_' + i, 'img_gen', 'waiting', { title: 'number ' + i })]; G.st = i % 2 ? { engine: 'llm', ready: true } : { engine: 'off' };
        await p.evaluate(() => dispatchEvent(new Event('online')));
        const right = () => p.evaluate(async ([title, word]) => { const { live } = await import('live'); return live.jobs.jobs[0]?.title === title && document.querySelector('#actBtn').getAttribute('aria-label') === 'Activity: 1 waiting' && document.querySelector('#statusText').textContent === word; }, ['number ' + i, i % 2 ? 'Ready' : 'Idle']);
        let is = false; for (const end = Date.now() + 10000; !is && Date.now() < end;) { is = await right(); if (!is) await wait(25); } if (!is) missed++;
      }
      ok('fifty cut lines, nothing missed', missed === 0, missed); console.log('     ' + (Date.now() - began) + ' ms for fifty');
    }, { look: { motion: 'off' } });
    await part('no connection', PHONE, async ({ p, f, G, until, ok, shot, text }) => {
      await until('connected', () => f.streams.size === 1); await p.evaluate(() => { const t = performance.now.bind(performance); let plus = 0; performance.now = () => t() + plus; window.later = ms => { plus += ms; }; });
      G.away = true; f.drop(); await until('the dot says Offline', async () => await p.locator('#statusBtn').getAttribute('data-state') === 'offline'); ok('a short gap covers nothing', !(await p.locator('.away').count()));
      await p.evaluate(() => window.later(8000)); await until('after some seconds it says so over the page', () => p.locator('.away').count(), 12000); await shot('phone-away');
      ok('and what to do', /Is it on/.test(await text('.away')) || /shortcut/.test(await text('.away'))); G.away = false; await p.click('.away button'); await until('and it goes by itself', async () => !(await p.locator('.away').count()));
    });
    await part('the connection goes quiet', PHONE, async ({ p, f, G, until, ok, shot }) => {
      await until('connected', () => f.streams.size === 1); await wait(1200); G.hang = true; const t = Date.now(); await until('it says so', () => p.locator('.away').isVisible(), 25000); ok(`after about ten seconds, not a minute (${Date.now() - t} ms)`, Date.now() - t < 20000);
      G.hang = false; await until('and goes on by itself', async () => !(await p.locator('.away').count()), 14000);
    });
    await part('nobody looks', WIDE, async ({ p, f, G, until, text }) => {
      await until('connected', () => f.streams.size === 1); const hide = is => p.evaluate(is => { Object.defineProperty(document, 'hidden', { configurable: true, get: () => is }); document.dispatchEvent(new Event('visibilitychange')); }, is);
      await hide(true); await until('a hidden page lets go of the line', () => f.streams.size === 0); G.st = { engine: 'llm', ready: true }; await hide(false); await until('and has what changed when it is back', async () => f.streams.size === 1 && await text('#statusText') === 'Ready');
    });
    await part('airplane mode', PHONE, async ({ p, f, ctx, until }) => {
      await until('connected', () => f.streams.size === 1); await ctx.setOffline(true); await until('the dot says it at once', async () => await p.locator('#statusBtn').getAttribute('data-state') === 'offline', 3000);
      await until('and the page after some seconds', () => p.locator('.away').isVisible(), 11000); await ctx.setOffline(false); await until('and it goes on when it is over', async () => !(await p.locator('.away').count()), 9000);
    });
    await part('the way back to today\'s gateway, with a page open', WIDE, async ({ p, G, f, ok, until, text }) => {
      await until('connected', () => f.streams.size === 1); G.live = false; f.drop(); await wait(9000); ok('it is not called away', !(await p.locator('.away').count()) && await text('#statusText') === 'Idle', await text('#statusText'));
      G.st = { engine: 'image', ready: true }; await until('and still shows what changes', async () => await text('#statusText') === 'Ready');
    });
    await part('an older engine room', WIDE, async ({ p, G, until, text }) => {
      await until('without that line it asks, as before', async () => await text('#statusText') === 'Idle'); G.st = { engine: 'image', ready: true }; await until('and still shows what changes', async () => await text('#statusText') === 'Ready');
    }, { set: G => { G.live = false; } });
    await long;
  },
  // The way in belongs to both pages: one space, one star, and every part comes from it (space.js). Nothing is suddenly there.
  async entrance() {
    const look = () => {   // in the page, on every frame from the first: what of both pages can be seen
      if (top !== window) return; const T = window.__in = { f: [], pop: null, late: '' }; let first = true;
      const seen = (d, off) => [...d.querySelectorAll('.frame *, .shell *')].filter(e => { if (e.closest('svg') && e.tagName !== 'svg') return false; const k = d.defaultView.getComputedStyle(e), own = k.backgroundImage !== 'none' || !/^(rgba\(0, 0, 0, 0\)|transparent)$/.test(k.backgroundColor); if (e.tagName === 'IFRAME' || (e.childElementCount || e.matches('.own')) && !own) return false;   // (a section that is still empty shows nothing)
        const r = e.getBoundingClientRect(); if (!r.width || !r.height || k.visibility !== 'visible' || r.bottom <= 0 || r.top + off >= innerHeight || r.right <= 0 || r.left >= innerWidth) return false; let a = 1; for (let q = e; q; q = q.parentElement) a *= +d.defaultView.getComputedStyle(q).opacity; return a > .3; }).map(e => e.id || e.className || e.tagName);
      const go = () => {
        const s = document.getElementById('splash'), fr = document.getElementById('frame'), old = document.getElementById('old');
        if (s && fr) { const c = getComputedStyle(fr), up = c.visibility === 'hidden' && c.opacity === '0', sky = typeof Entrance !== 'undefined' && Entrance && Entrance.sky; if (first) { first = false; T.motion = document.documentElement.dataset.motion; }
          T.f.push({ up, r: sky ? sky.star.r : 0, ray: sky ? sky.star.ray : 0 }); if (!up && !T.pop) { T.pop = [...seen(document, 0), ...(old && old.contentDocument ? seen(old.contentDocument, old.getBoundingClientRect().top) : [])]; T.own = !!old && !old.contentDocument.querySelector('#splash.drawn') && old.contentWindow.eval('Entrance') !== null; }
          // Manage is there by the time the space opens, or (a slow computer) it fades in once it is.
          const mg = document.querySelector('.mg'); if (mg && T.mg === undefined) T.mg = up || +getComputedStyle(mg).opacity < .6;
          const rail = old && old.contentDocument && old.contentDocument.querySelector('.chat-rail:not(.open)'); if (!up && innerWidth < 700 && rail && rail.getBoundingClientRect().right > 20) T.late = 'the list of chats flew through the picture'; }
        requestAnimationFrame(go); }; requestAnimationFrame(go);
    };
    for (const [name, dev, more] of [['wide', WIDE], ['phone', PHONE], ['into Settings', WIDE, { at: '#settings', set: G => { G.manage = 'new'; } }]]) await part('the way in, ' + name, dev, async ({ p, ok, old, until }) => {
      await p.addInitScript(look); await p.reload(); await p.waitForFunction(() => performance.getEntriesByName('northstar-open').length, null, { timeout: 30000 }); await wait(1500);
      const t = await p.evaluate(() => window.__in), top = Math.max(...t.f.map(x => x.r)), at = t.f.findIndex(x => !x.up);
      ok('until both pages are there only the space shows', at > 3 && t.f.slice(0, at).every(x => x.up), at);
      ok('the star comes near and flashes once, at most 125%', top > 30 && top < 35.1 && t.f.some(x => x.ray > .5), top);
      ok('nothing is suddenly there, in neither page', t.pop && !t.pop.length, t.pop && t.pop.slice(0, 12)); if (more) await until('and that is true of Settings too', () => p.evaluate(() => window.__in.mg)); ok('and the page inside has no star of its own', t.own);
      ok('what is out of sight stays there', !t.late, t.late); await until('at the end all of it stands still in its place', async () => await p.evaluate(() => !document.querySelector('#bar').style.transformOrigin && getComputedStyle(document.querySelector('#frame')).opacity === '1') && await old().evaluate(() => [...document.querySelectorAll('.chat-main, .chat-compose')].every(e => getComputedStyle(e).transform === 'none' && !e.style.transformOrigin)));
      const ms = await p.evaluate(() => Math.round(performance.getEntriesByName('northstar-open')[0].startTime - performance.getEntriesByName('northstar-ready')[0].startTime)); ok(`it can be used ${ms} ms after everything was in`, ms > 1000 && ms < 7000, ms);
    }, { slow: true, ...more });
    await part('the way in, as this device was set', PHONE, async ({ p, ok }) => {
      await p.addInitScript(look); await p.reload(); await p.waitForFunction(() => performance.getEntriesByName('northstar-open').length, null, { timeout: 30000 }); const t = await p.evaluate(() => window.__in);
      ok('"calm" counts from the first picture on', t.motion === 'calm', t.motion); ok('and nothing flies or flashes', t.f.every(x => x.r <= 28.01 && !x.ray));
    }, { slow: true, look: { motion: 'calm' } });
    await part('the way in while something is installed', PHONE, async ({ p, ok }) => {
      await p.addInitScript(() => { window.__said = []; const t = setInterval(() => { const e = document.getElementById('splashText'); if (e && e.textContent && window.__said.at(-1) !== e.textContent) window.__said.push(e.textContent); }, 20); });
      await p.reload(); await p.waitForSelector('#splash.done', { state: 'attached', timeout: 25000 }); const l = await p.evaluate(() => window.__said); ok('the line says what is being installed', l.at(-1) === 'Installing Chat, 2 of 5', l);
    }, { slow: true, set: G => { G.ui = { installing: 'Installing Chat, 2 of 5' }; } });
    await part('the space can\'t be drawn', PHONE, async ({ p, ok }) => { ok('the page opens without it', await p.locator('#sections').isVisible()); }, { set: G => { G.no = '/space.js'; } });
  },
  // Your settings and the names of your models never stand in what the device keeps, and no other site gets them as a script.
  async yours() {
    await part('your settings', PHONE, async ({ p, G, f, ok, old, until }) => {
      ok('the page inside has them', await old().evaluate(() => UI.labels.fast + UI.brand.appName) === 'My Secret ModelMy Studio');
      await until('the page is kept', () => p.evaluate(() => !!navigator.serviceWorker.controller)); await p.reload(); await p.waitForSelector('#splash.done', { state: 'attached', timeout: 25000 }); await until('both of them', () => p.evaluate(async () => { const b = await caches.open('northstar-page'); return await b.match('/') && await b.match('/?inside=1'); }));
      const l = await p.evaluate(async () => { const b = await caches.open('northstar-page'); return Promise.all((await b.keys()).map(async q => [q.url, await (await b.match(q)).text()])); }); ok('and nothing of them in what is kept', l.length > 10 && !l.some(([, t]) => /My Secret|My Studio/.test(t)), l.filter(([, t]) => /My Secret|My Studio/.test(t)).map(x => x[0]));
      const r = await p.evaluate(async () => { const r = await fetch('/gw/ui.js'); return [r.headers.get('content-type'), typeof await r.json()]; }); ok('they come as data, not as a script', r[0] === 'application/json' && r[1] === 'object', r);
      G.ui = { labels: { fast: 'Another Model' } }; await old().evaluate(() => { location.reload(); }); await until('a page inside that loads again has today\'s', () => old().evaluate(() => typeof UI !== 'undefined' && UI.labels.fast === 'Another Model'));
      G.noUi = true; setTimeout(() => { G.noUi = false; }, 2500); await p.reload(); await until('a computer that is still starting: it waits for them, and opens', () => old().evaluate(() => UI.labels.fast === 'Another Model'), 15000);
      G.frame = 'old'; G.waits = true; await p.goto(f.url + '/'); await p.waitForSelector('#top', { state: 'visible' }); ok('today\'s page, sent before they were known, waits for them too', await p.evaluate(() => UI.labels.fast) === 'Another Model');
    }, { set: G => { G.ui = { labels: { fast: 'My Secret Model' }, brand: { appName: 'My Studio' } }; } });
  },
  // No sudden pop-ups: what is opened starts small and see-through at the button, what is closed is still on its way when it no longer counts.
  async motion() {
    const now = s => { const e = document.querySelector(s); if (!e) return null; const c = getComputedStyle(e), m = new DOMMatrix(c.transform); return { a: +c.opacity, k: m.a, shown: c.display !== 'none' && c.visibility === 'visible', open: !!e.open, inert: e.inert }; };
    const press = (p, s, look) => p.evaluate(`(() => { const now = ${now}; document.querySelector(${JSON.stringify(s)}).click(); return now(${JSON.stringify(look)}); })()`), at = (p, s) => p.evaluate(`(${now})(${JSON.stringify(s)})`);
    await part('windows and messages', PHONE, async ({ p, ok, until, old }) => {
      for (const [n, b, w] of [['Status', '#statusBtn', '#status'], ['Activity', '#actBtn', '#activity'], ['the title\'s menu', '#whereBtn', '#where-menu']]) {
        const a = await press(p, b, w); ok(`${n} comes from its button`, a.open && a.shown && a.a < .3 && a.k < .95, a); await until('and arrives', async () => { const x = await at(p, w); return x.a === 1 && x.k === 1; });
        const o = await press(p, `${w} .sheet-head .ib`, w); ok('closed, it is out of the way at once and its picture goes back', !o.open && o.inert && o.shown && o.a > .7, o); await until('until it is gone', async () => !(await at(p, w)).shown);
      }
      await press(p, '#statusBtn', '#status'); await until('open', async () => (await at(p, '#status')).a === 1); 
      // In one go in the page, with the picture put halfway: on a slow computer it is gone before the second press could come from here.
      const [half, b] = await p.evaluate(`(() => { const now = ${now}, d = document.querySelector('#status'); d.querySelector('.sheet-head .ib').click(); const a = d.getAnimations()[0]; a.currentTime = a.effect.getTiming().duration * .3; const h = now('#status'); document.querySelector('#statusBtn').click(); return [h, now('#status')]; })()`);
      ok('pressed again halfway it turns around where it is', half.shown && half.a > .1 && half.a < .97 && b.open && !b.inert && b.shown && Math.abs(b.a - half.a) < .05, [half, b]); await until('and stays', async () => { const x = await at(p, '#status'); return x.open && x.a === 1; });
      await p.keyboard.press('Escape'); const e = await at(p, '#status'); ok('Esc is no different', !e.open && (e.shown || true)); await until('gone', async () => !(await at(p, '#status')).shown);
      const m = await p.evaluate(`(async () => { const now = ${now}; const { say } = await import('say'); window.__end = say('One thing'); say('Another thing'); return now('.say'); })()`); ok('a message comes from behind', m.a < .3 && m.k < .9, m);
      await until('and arrives', async () => (await at(p, '.say')).a === 1); const g = await p.evaluate(`(() => { const now = ${now}; window.__end(); return now('.say'); })()`); ok('it goes the same way', g.inert && g.a > .7, g); await until('the other one is left', async () => await p.locator('.say').count() === 1 && /Another/.test(await p.innerText('.say')));
      const t = await p.evaluate(`(async () => { const now = ${now}; const { say } = await import('say'); say('Another thing'); return [document.querySelectorAll('.say').length, now('.say').a]; })()`); ok('said twice it is one message, and doesn\'t jump', t[0] === 1 && t[1] === 1, t);
      const c = await p.evaluate(`(async () => { const now = ${now}; const { offline } = await import('say'); offline(true); const a = now('.away'); offline(false); const b = now('.away'); return [a, b]; })()`); ok('"Can\'t reach your computer" comes and goes softly', c[0].a < .3 && c[1].inert && c[1].shown, c); await until('gone', async () => !(await p.locator('.away').count()));
      const s = await p.evaluate(`(() => { const now = ${now}; document.querySelector('[data-go="studio"]').click(); return [now('#old'), document.body.dataset.at]; })()`); ok('a section comes from its side', s[1] === 'studio' && s[0].a < .3, s); await until('and stands', async () => (await at(p, '#old')).a === 1);
    }, { look: { hints: false } });
    await part('the lists', WIDE, async ({ p, G, f, ok, until, job }) => {
      G.line = [job('j_1', 'img_gen', 'running'), job('j_2', 'vid_gen', 'waiting')]; f.say(); await p.click('#actBtn'); await until('two rows', async () => await p.locator('#activity .job').count() === 2); await wait(500);
      await p.evaluate(() => { window.__rows = []; new MutationObserver(l => { for (const e of document.querySelectorAll('#activity .job')) window.__rows.push([e.textContent.includes('music') ? 'new' : e.classList.contains('gone') ? 'gone' : 'stays', +getComputedStyle(e).opacity, e.getAnimations().length]); }).observe(document.querySelector('#activity .sheet-body'), { childList: true }); });
      G.line = [job('j_1', 'img_gen', 'running'), job('j_3', 'music', 'waiting')]; f.say(); await until('another one waits now', async () => await p.locator('#activity .job:not(.gone)', { hasText: 'music' }).count()); const r = await p.evaluate(() => window.__rows);
      ok('the new row comes, it isn\'t suddenly there', r.some(x => x[0] === 'new' && x[1] < .3), r); ok('the one that is gone leaves', r.some(x => x[0] === 'gone' && x[1] > .5), r); await until('and is gone', async () => !(await p.locator('#activity .gone').count()));
      await p.keyboard.press('Escape'); const k = await p.evaluate(() => { const b = document.querySelector('#actCount'); return b.hidden; }); ok('the number is there', !k); G.line = []; f.say(); await until('and leaves when nothing waits', () => p.locator('#actCount').evaluate(e => e.hidden));
    }, { look: { hints: false } });
    await part('no motion', PHONE, async ({ p, ok }) => {
      const a = await press(p, '#statusBtn', '#status'); ok('a window is simply there', a.a === 1 && a.k === 1, a); const o = await press(p, '#status .sheet-head .ib', '#status'); ok('and simply gone', !o.shown && !o.open, o);
    }, { look: { motion: 'off', hints: false } });
    await part('less motion', PHONE, async ({ p, ok }) => { const a = await press(p, '#statusBtn', '#status'); ok('a window only fades', a.a < .3 && a.k === 1, a); }, { look: { motion: 'calm', hints: false } });
  },
  async activity() {
    await part('Activity', WIDE, async ({ p, f, G, ok, until, old, text, job, shot }) => {
      const b = p.locator('#actBtn'), label = () => b.getAttribute('aria-label'), dlg = p.locator('#activity');
      await until('at rest it only has its name', async () => await label() === 'Activity' && await b.getAttribute('data-state') === 'rests');
      const stands = () => p.locator('#statusBtn').getAttribute('aria-label'), d = (state, name) => ({ id: 'd_' + name, name, state, have: 1e9, bytes: 4e9 });
      G.down = [d('getting', 'Test Model 9B'), d('waiting', 'Another')]; f.say(); await until('Status says what is being downloaded', async () => await stands() === 'Status: Downloading Test Model 9B and 1 more' && await text('#statusText') === 'Downloading');
      G.st = { engine: 'llm', ready: true }; f.say(); await until('but what is loaded and ready counts more', async () => /Chat is loaded and ready/.test(await stands())); G.st = { engine: 'off', ready: false }; G.down = [d('paused', 'Test Model 9B')]; f.say(); await until('and a paused download is no work', async () => /Nothing is loaded/.test(await stands())); G.down = []; f.say();
      G.line = [job('j_1', 'img_gen', 'running', { progress: { progress: { stage: 'sampling', completed: 6, total: 12 } } }), job('j_2', 'vid_gen', 'waiting'), job('j_3', 'music', 'waiting')]; f.say();
      await until('the ring fills with the job, the number says how many wait', async () => /Picture under way, 4\d percent, 2 waiting/.test(await label()) && await text('#actCount') === '2');
      G.ended = [job('j_0', 'voice', 'failed', { why: 'The voice engine stopped.' })]; f.say('jobs'); await until('a job that failed is told without opening anything', async () => /1 didn't work/.test(await label()) && await text('#actCount') === '!');
      await b.click(); await until('the list: now, next, what failed and why', async () => /Now[\s\S]*Next, 2 waiting[\s\S]*Didn't work[\s\S]*The voice engine stopped/.test(await dlg.innerText())); await shot('wide-activity');
      await dlg.locator('.job:not(.gone)', { hasText: 'Song' }).getByText('Run now').click(); await until('Run now puts it first', () => G.did.some(d => d[0] === '/api/v1/jobs/j_3/now'));
      await dlg.locator('.job:not(.gone)', { hasText: 'Video' }).getByRole('button', { name: 'Take it off the list' }).click(); await until('the cross takes one off the list', async () => !/Video/.test(await dlg.innerText()));
      await dlg.getByRole('button', { name: 'Clear', exact: true }).click(); await until('Clear puts away what failed', async () => !/Didn't work/.test(await dlg.innerText()));
      G.stopped = true; G.line = [job('j_9', 'img_gen', 'waiting')]; f.say('jobs'); await until('a list that waits for you has Go on', () => dlg.getByText('Go on').count()); await dlg.getByText('Go on').click(); await until('and it goes on', () => G.did.some(d => d[0] === '/api/v1/jobs/go-on'));
      G.stopped = false; G.down = [{ id: 'd1', name: 'Model A', state: 'getting', bytes: 6e9, have: 3e9, speed: 3e7, left: 100, can: ['pause', 'stop'] }]; G.line = []; f.say(); await until('downloads: size, speed, time left', async () => /2\.8 of 5\.6 GB, 28\.6 MB a second, about 2 minutes left/.test(await dlg.innerText()));
      await dlg.getByRole('button', { name: 'Pause' }).click(); await until('Pause', () => G.did.some(d => d[0] === '/api/v1/downloads/d1/pause')); await p.keyboard.press('Escape'); await until('Esc closes it', async () => !(await p.locator('dialog[open]').count()));
      ok('and the focus is on its button again', await p.evaluate(() => document.activeElement.id) === 'actBtn');
      // Ready, by a clock that is an hour behind this device's
      G.ended = [job('j_5', 'img_gen', 'done', { changed: Date.now() - 36e5 }), job('j_6', 'img_gen', 'failed', { why: 'Made-up trouble.' })]; G.down = []; f.say(); await until('what is ready is told, whatever the clocks say', async () => /1 ready/.test(await label()));
      await b.click(); await dlg.getByRole('button', { name: 'Try again' }).click(); await until('Try again puts a failed one back into the line', async () => G.did.some(d => d[0] === '/api/v1/jobs/j_6/again') && /Next/.test(await dlg.innerText()));
      await dlg.getByRole('button', { name: 'Show' }).click(); const alive = await Promise.race([p.evaluate(() => true), wait(5000).then(() => false)]); ok('Show doesn\'t freeze the page', alive); if (!alive) throw new Error('the page hangs');
      await until('and opens the gallery', async () => await p.evaluate(() => document.body.dataset.at) === 'gallery' && !(await p.locator('dialog[open]').count())); G.line = []; G.ended = [];
      // Clips can't wait in the line: whoever ends them is asked first.
      const q = p.locator('#question[open]'), clip = { id: 'clip-1', kind: 'clip', state: 'running', title: 'made-up clips' }; G.line = [job('j_7', 'img_gen', 'waiting')]; G.st = { engine: 'image', ready: true, holds: ['clip'], running: [clip, { ...G.line[0] }] }; f.say();
      await b.click(); await dlg.locator('.job:not(.gone)', { hasText: 'Picture' }).getByText('Run now').click(); await until('Run now asks before it ends the clips', async () => /clips being made for good/.test(await q.innerText())); await q.getByText('Leave it').click(); await wait(200); ok('no: nothing is sent', !G.did.some(d => d[0].endsWith('/j_7/now')));
      await dlg.locator('.job:not(.gone)', { hasText: 'Picture' }).getByText('Run now').click(); await q.getByText('Run now').click(); await until('yes: it is', () => G.did.some(d => d[0].endsWith('/j_7/now')));
      await dlg.locator('.job:not(.gone)', { hasText: 'Clips' }).getByRole('button', { name: 'Stop' }).click(); await until('the cross asks too', async () => /lost/.test(await q.innerText())); await q.getByText('Let it run').click(); await wait(150); ok('no: it runs on', !G.did.some(d => d[0] === '/gw/clip/cancel'));
      await dlg.locator('.job:not(.gone)', { hasText: 'Clips' }).getByRole('button', { name: 'Stop' }).click(); await q.getByText('Stop it', { exact: true }).click(); await until('yes: the clips are stopped', () => G.did.some(d => d[0] === '/gw/clip/cancel'));
      ok('each button says whose it is', await dlg.locator('.job button').evaluateAll(l => l.length > 1 && l.every(b => /: \w/.test(b.getAttribute('aria-label'))))); await p.keyboard.press('Escape');
      G.inUse = true; await p.click('#statusBtn'); await p.click('text=Free the graphics card'); await until('Free says what it ends', async () => /clips being made for good/.test(await q.innerText())); await q.getByText('Leave it').click();
      G.st = { ...G.st, queue: false, holds: [] }; f.say(); await wait(300); await p.click('text=Free the graphics card'); await until('and without the line it promises none', async () => /for good/.test(await q.innerText()) && !/back into the line/.test(await q.innerText())); await q.getByText('Leave it').click(); await p.keyboard.press('Escape');
      G.inUse = false; G.st = { engine: 'off', ready: false }; G.line = []; f.say();
      // Downloads that failed, are ready, or are stopped. And an answer that is an error.
      G.down = [{ id: 'd2', name: 'Model B', state: 'failed', why: 'The disk is full.', can: ['go-on', 'clear'] }, { id: 'd3', name: 'Model C', state: 'done', can: ['clear'] }, { id: 'd4', name: 'Model D', state: 'getting', bytes: 6e9, have: 3e9, can: ['pause', 'stop'] }]; f.say(); await until('a download that failed is told', async () => /1 didn't work/.test(await label()) && await text('#actCount') === '!');
      await b.click(); await dlg.getByText('Clear finished').click(); await until('Clear finished', () => G.did.some(d => d[0] === '/api/v1/downloads/clear')); const stop = dlg.locator('.job:not(.gone)', { hasText: 'Model D' }).getByRole('button', { name: 'Stop and delete' });
      await stop.click(); await q.getByText('Keep it').click(); await wait(150); ok('a download is not deleted without a yes', !G.did.some(d => d[0] === '/api/v1/downloads/d4/stop')); await stop.click(); await q.getByText('Stop it').click(); await until('and is with one', () => G.did.some(d => d[0] === '/api/v1/downloads/d4/stop'));
      G.fail = 'A made-up reason.'; await dlg.getByRole('button', { name: 'Try again' }).click(); await until('an error is said, inside the open window', () => dlg.locator('.say.error', { hasText: 'A made-up reason.' }).count()); G.fail = ''; await p.keyboard.press('Escape'); await until('and stays when that closes', () => p.locator('body > .says .say.error').count());
      for (const k of ['tts', 'music', 'upscale']) { await p.evaluate(() => { window.flew = 0; window.eye = window.eye || new MutationObserver(l => { for (const m of l) for (const n of m.addedNodes) if (n.className === 'fly') window.flew++; }); window.eye.observe(document.body, { childList: true }); }); await go(p, 'studio'); await old().evaluate(k => api[k]({ text: 'x', prompt: 'x' }), k); await until(`${k} flies to Activity too`, () => p.evaluate(() => window.flew > 0)); }
      // From Studio into the line
      G.line = []; G.down = []; f.say(); await go(p, 'studio'); await until('Studio is at its top again', () => old().evaluate(() => scrollY < 2)); await old().fill('#imgPrompt', 'a made-up lighthouse'); await p.evaluate(() => { window.flew = 0; new MutationObserver(l => { for (const m of l) for (const n of m.addedNodes) if (n.className === 'fly') window.flew++; }).observe(document.body, { childList: true }); });
      await old().click('#goBtn'); await until('Generate flies to Activity', () => p.evaluate(() => window.flew)); await until('which has the job', async () => /under way|waiting/.test(await label()));
    });
    await part('Status', WIDE, async ({ p, f, G, ok, until, text, shot }) => {
      G.st = { engine: 'llm', ready: true, memory: { used: 9 * 2 ** 30, total: 12 * 2 ** 30 } }; G.inUse = true; f.say('status'); await until('Ready', async () => await text('#statusText') === 'Ready'); await p.click('#statusBtn');
      ok('Status names the model and its memory', /Chat is loaded and ready[\s\S]*Test Model 35B[\s\S]*9\.0 of 12 GB/.test(await text('#status')), await text('#status')); await shot('wide-status');
      await p.click('text=Free the graphics card'); await until('something still runs: it asks first', () => p.locator('#question[open]').count()); ok('with the safe answer ready', await p.evaluate(() => document.activeElement.textContent) === 'Leave it'); await shot('wide-question');
      await p.click('#question >> text=Stop and free it'); await until('and then frees it', async () => await text('#statusText') === 'Idle');
      G.st = { engine: 'off', switching: { engine: 'llm', stage: 'error', error: 'The model needs more memory than there is.' } }; f.say('status'); await until('a model that didn\'t load says why', async () => /Chat didn't load[\s\S]*needs more memory/.test(await text('#status')));
    });
  },
  async say() {
    await part('messages', PHONE, async ({ p, ok, until, old, ctx, shot }) => {
      await old().evaluate(() => toast('Saved to your gallery.')); await until('a message from the page inside shows in the frame', () => p.locator('.say.ok').count());
      await old().evaluate(() => toast('Could not reach C:\\Users\\Somebody\\Northstar\\x.png for somebody@example.test (HTTP 500)', 'error')); await until('one about something that went wrong', () => p.locator('.say.error').count()); await shot('phone-say'); await until('the good news leaves by itself', async () => !(await p.locator('.say.ok').count()), 12000);
      ok('the bad one stays', await p.locator('.say.error').count() === 1, await p.locator('.say').evaluateAll(l => l.map(e => e.className + e.innerText)));
      ok('it is read out at once', await p.locator('.say.error').getAttribute('role') === 'alert');
      {
        await p.click('text=Show details'); ok('its details are there to copy', /HTTP 500/.test(await p.locator('#why .raw').innerText())); await shot('phone-why');
        await ctx.route('https://github.com/**', r => r.fulfill({ status: 200, contentType: 'text/html', body: 'made up' }));
        await p.click('text=Report this problem'); const w = p.locator('#report textarea'); await until('a report is shown first, with nothing of yours in it', async () => /1\.0\.0-test/.test(await w.inputValue()) && !/Somebody|example\.test/i.test(await w.inputValue())); await shot('phone-report');
        const [tab] = await Promise.all([ctx.waitForEvent('page'), p.click('text=Open GitHub')]); await tab.waitForURL(/github/); ok('and GitHub opens empty: only you send it', tab.url() === 'https://github.com/TheNeuroDev/Northstar-Studio/issues/new', tab.url()); await tab.close();
        const { clean } = await p.evaluate(async l => { const m = await import('say'); return { clean: l.map(m.clean) }; }, LEAKS.map(l => l[0])); const bad = LEAKS.filter((l, i) => clean[i].includes(l[1])); ok('what could name you is taken out', !bad.length, bad); await p.keyboard.press('Escape');
      }
      await p.keyboard.press('Escape'); await p.locator('.say.error [aria-label="Close this message"]').click(); await old().evaluate(() => toast('Use a whole number from 1 to 99.', 'error')); await until('a word about what to do first has no report', async () => await p.locator('.say.error').count() === 1 && !(await p.locator('.say-row').count()));
    });
  },
  async look() {
    await part('look', WIDE, async ({ p, ok, until, old, shot }) => {
      await go(p, 'manage'); await old().click('text=Text size, motion and hints'); await until('its window opens, Settings closes', async () => await p.locator('#look[open]').count() && !(await old().locator('dialog[open]').count()));
      const px = () => Promise.all([p.locator('#look h2').evaluate(e => parseFloat(getComputedStyle(e).fontSize)), old().locator('#chatInput').evaluate(e => parseFloat(getComputedStyle(e).fontSize))]);
      const a = await px(); await p.click('#look >> text=Large'); const b = await px(); ok('Large text, in the frame and in the page inside', b[0] / a[0] > 1.15 && b[1] / a[1] > 1.12, [a, b]); await shot('wide-look');
      await p.click('#look >> text="Off"'); ok('Motion off reaches both', await p.evaluate(() => document.documentElement.dataset.motion) === 'off' && await old().evaluate(() => document.documentElement.dataset.motion) === 'off');
      { const flew = await old().evaluate(() => { const b = document.querySelector('#chatInput').getBoundingClientRect(); parent.NorthstarFrame.fly(b, 'x'); return parent.document.querySelectorAll('.fly').length; }); ok('nothing flies then', flew === 0, flew); await wait(1300); }
      ok('and nothing moves then', await p.evaluate(() => [...document.querySelectorAll('*')].every(e => parseFloat(getComputedStyle(e).animationDuration) < .01 && parseFloat(getComputedStyle(e).transitionDuration) < .01)));
      await p.reload(); await p.waitForSelector('#splash.done', { state: 'attached', timeout: 25000 }); const c = await px().catch(() => null); ok('all of it is still so after a reload', c && Math.abs(c[1] - b[1]) < .1 && await old().evaluate(() => document.documentElement.dataset.motion) === 'off', [b, c]);
      await until('a hint shows once and one press ends it', () => p.locator('.hint').count()); await p.click('.hint button'); await go(p, 'studio'); await go(p, 'chat'); await wait(150); ok('for good', !(await p.locator('.hint[data-at="chat"]').count()));
      await go(p, 'manage'); await old().click('text=Text size, motion and hints'); await p.waitForSelector('#look[open]'); await p.keyboard.press('Escape'); await wait(250); ok('after Esc the keyboard goes on at the section, not at the top', await p.evaluate(() => !!document.activeElement.closest('#sections')), await p.evaluate(() => document.activeElement.outerHTML.slice(0, 80)));
      await go(p, 'manage'); await until('Settings', async () => await p.evaluate(() => document.body.dataset.at) === 'manage'); await wait(150); await p.reload(); await p.waitForSelector('#splash.done', { state: 'attached', timeout: 25000 }); await until('a reload in Settings opens Settings', async () => await p.evaluate(() => document.body.dataset.at) === 'manage');
      await old().click('text=Text size, motion and hints'); await p.click('text=Open Studio and Code as separate pages'); await p.reload(); await p.waitForSelector('#splash.done', { state: 'attached', timeout: 25000 }); await go(p, 'studio'); await p.waitForURL(/full=1/); ok('pages of their own: still so after a reload', true);
    });
    await part('a device that asks for less motion', PHONE, async ({ p, ok, old }) => {
      ok('starts calm', await p.evaluate(() => document.documentElement.dataset.motion) === 'calm' && await old().evaluate(() => document.documentElement.dataset.motion) === 'calm');
    }, { reducedMotion: 'reduce' });
  },
  // Everything can be reached and used with the keyboard, and everything has a name.
  async keys() {
    await part('keyboard', WIDE, async ({ p, ok, until, at, old }) => {
      const names = await p.evaluate(() => [...document.querySelectorAll('#frame button')].filter(b => b.checkVisibility() && !(b.getAttribute('aria-label') || b.innerText.trim())).map(b => b.id || b.outerHTML.slice(0, 80))); ok('every button has a name', !names.length, names);
      await p.evaluate(() => { document.body.tabIndex = -1; document.body.focus(); }); const seen = new Set(); for (let i = 0; i < 14; i++) { await p.keyboard.press('Tab'); const id = await p.evaluate(() => { const e = document.activeElement; const s = getComputedStyle(e); return e.tagName === 'IFRAME' ? 'inside' : (e.id || e.dataset.go || e.getAttribute('aria-label') || e.textContent.trim()) + (s.outlineStyle === 'none' ? ' (no ring)' : ''); }); seen.add(id); if (id === 'inside') break; }
      ok('Tab goes through the bar, the sections, and into the page', ['statusBtn', 'actBtn', 'chat', 'manage', 'inside'].every(k => seen.has(k)) && ![...seen].some(k => /no ring/.test(k)), [...seen]);
      await p.focus('#sections [data-go="chat"]'); await p.keyboard.press('ArrowDown'); await p.keyboard.press('Enter'); await until('arrows and Enter change the section', async () => await at() === 'studio');
      await p.focus('#tabs [aria-selected="true"]'); await p.keyboard.press('ArrowRight'); await until('arrows change Studio\'s tab', () => p.locator('#tabs [data-k="edit"][aria-selected="true"]').count()); ok('and the focus goes with it', await p.evaluate(() => document.activeElement.dataset.k) === 'edit');
      for (const [b, d] of [['#statusBtn', '#status'], ['#actBtn', '#activity']]) { await p.focus(b); await p.keyboard.press('Enter'); await until(d + ' opens', () => p.locator(d + '[open]').count()); for (let i = 0; i < 9; i++) await p.keyboard.press('Tab'); ok('Tab stays inside it', await p.evaluate(s => { const d = document.querySelector(s); return d.contains(document.activeElement) || document.activeElement === document.body; }, d)); await p.keyboard.press('Escape'); await until('Esc closes it, the focus is back', () => p.evaluate(s => !document.querySelector('dialog[open]') && document.activeElement === document.querySelector(s), b)); }
      await go(p, 'manage'); await old().waitForSelector('#modelsSheet[open]'); await old().locator('#modelsSheet button').first().focus(); await p.keyboard.press('Escape'); await until('Esc closes Settings', async () => await at() === 'studio');
    });
    await part('high contrast', WIDE, async ({ p, ok, shot }) => {
      const look = s => p.locator(s).evaluate(e => { const c = getComputedStyle(e); return [c.backgroundColor, c.color].join(); });
      ok('the section you are in looks different', await look('[data-go="chat"]') !== await look('[data-go="code"]')); await shot('contrast-chat'); await go(p, 'studio'); await wait(300); ok('and the chosen tab', await look('#tabs [aria-selected="true"]') !== await look('#tabs [aria-selected="false"] >> nth=0')); await shot('contrast-studio');
      await p.click('#actBtn'); await shot('contrast-activity');
    }, { forcedColors: 'active' });
  },
  // Nothing sticks out sideways or is cut off, from a small phone to a wide window, at 200% zoom and with large text.
  async sizes() {
    const all = [['small phone', { ...PHONE, viewport: { width: 320, height: 568 } }], ['phone, large text', PHONE, { text: 'large' }], ['half a window', HALF], ['200% zoom', { viewport: { width: 720, height: 450 }, deviceScaleFactor: 2 }], ['200% zoom of half a window', { viewport: { width: 380, height: 450 }, deviceScaleFactor: 2 }], ['wide', WIDE, { text: 'large' }]];
    await Promise.all([0, 1].map(async half => { for (const [name, dev, look] of all.filter((_, i) => i % 2 === half)) await part(name, dev, async ({ p, G, f, ok, old, at, until, shot, job }) => {
      G.line = [job('j_1', 'img_gen', 'running', { title: 'a very long made-up description that goes on and on and does not end where the window does' }), job('j_2', 'music', 'waiting')]; G.ended = [job('j_3', 'voice', 'failed', { why: 'The voice engine stopped before it was done, and this sentence is long.' })]; f.say();
      const wrong = () => p.evaluate(() => { const w = innerWidth, l = []; for (const e of document.querySelectorAll('#frame button, #frame h1, dialog[open], dialog[open] *')) { if (!e.checkVisibility() || e.closest('#tabs') || e.closest('svg')) continue; const r = e.getBoundingClientRect(); if (r.width && (r.right > w + 1 || r.left < -1)) l.push((e.id || e.className || e.tagName) + ' ' + Math.round(r.left) + '-' + Math.round(r.right)); } if (document.documentElement.scrollWidth > w) l.push('page ' + document.documentElement.scrollWidth); return l; });
      for (const k of ['chat', 'studio', 'gallery', 'code', 'manage']) { await go(p, k); await until(k, async () => await at() === k); await wait(120); const w = await wrong(), i = await old().evaluate(() => document.documentElement.scrollWidth - innerWidth); ok(`${k} fits`, !w.length && i <= 0, [w, i]); await shot(name.replace(/\W+/g, '-') + '-' + k); }
      await go(p, 'chat'); for (const [b, d] of [['#statusBtn', '#status'], ['#actBtn', '#activity']]) { await p.click(b); await wait(250); const w = await wrong(), r = await p.locator(d).boundingBox(), h = dev.viewport.height; ok(`${d} fits, and its end can be reached`, !w.length && r.y >= 0 && r.y + r.height <= h + 1 && await p.locator(d + ' .sheet-body').evaluate(e => { e.scrollTop = 1e6; const c = e.lastElementChild.getBoundingClientRect(), b = e.getBoundingClientRect(); return c.bottom <= b.bottom + 1; }), [w, r]); await shot(name.replace(/\W+/g, '-') + d.replace('#', '-')); await p.keyboard.press('Escape'); }
    }, { look: { hints: false, motion: 'off', ...look } }); }));
  },
  // The iPhone: how much of the screen is left for the chat, what a thumb can hit, and the keyboard.
  async phone() {
    await part('iPhone', PHONE, async ({ p, G, f, ok, until, old, shot, at }) => {
      G.st = { engine: 'llm', ready: true }; f.say('status'); await old().locator('.chat-recent-i').first().click(); await until('a chat is open', () => old().locator('#msgs .msg').count()); await wait(400);
      const free = async () => (await old().locator('#thread').boundingBox()).height / 852; const a = await free(); ok(`a chat has ${Math.round(a * 1000) / 10}% of the screen's height (the aim is 70)`, a >= .70, a); await shot('phone-talk');
      const low = await p.locator('#sections').boundingBox(); ok('the lowest buttons stay clear of the swipe line', await p.locator('#sections [data-go="code"]').evaluate(e => innerHeight - e.getBoundingClientRect().bottom) >= 13 && Math.round(low.y + low.height) === 852, low);
      const small = await p.evaluate(() => [...document.querySelectorAll('#bar button, #sections button')].filter(b => b.checkVisibility()).map(b => [b.id || b.dataset.go, b.getBoundingClientRect()]).filter(([, r]) => r.width < 44 || r.height < 44).map(([n, r]) => `${n} ${r.width}x${r.height}`)); ok('every button of the frame is 44 or more', !small.length, small);
      const inside = await old().evaluate(() => [...document.querySelectorAll('.chat-box button')].filter(b => b.checkVisibility()).map(b => [b.id || b.className, b.getBoundingClientRect(), parseFloat(getComputedStyle(b, '::after').top) || 0]).filter(([, r, m]) => r.height - 2 * m < 43.5).map(([n, r]) => n + ' ' + r.height)); ok('and those in the message box', !inside.length, inside);
      await old().click('.more-btn'); await until('its middle button brings Think, Search and the model', () => old().locator('#modelBtn').isVisible()); await shot('phone-tools'); await old().click('#modelBtn'); await until('the model list opens', () => old().locator('#modelPop').isVisible()); await p.keyboard.press('Escape');
      await old().locator('#thread').click({ position: { x: 5, y: 5 } }); await until('a press beside it makes it slim again', () => old().locator('.chat-box.slim').count());
      // The keyboard: iOS keeps the page's size and moves it; only the visible part changes. 336 points on this iPhone.
      await old().click('#chatInput'); await p.evaluate(() => { for (const [k, v] of [['height', 516], ['offsetTop', 120]]) Object.defineProperty(visualViewport, k, { configurable: true, get: () => v }); visualViewport.dispatchEvent(new Event('resize')); }); await wait(300);
      const box = await old().locator('.chat-box').boundingBox(), top = await p.locator('#bar').boundingBox(); ok('with the keyboard up the box stands right above it, the bar stays in view', Math.abs(box.y + box.height - (120 + 516)) < 14 && top.y >= 119, [box, top]); ok('and the section bar steps aside', !(await p.locator('#sections').isVisible()));
      await p.screenshot(SHOTS ? { path: path.join(SHOTS, 'frame-phone-typing.png') } : {});
      await p.evaluate(() => { delete visualViewport.height; delete visualViewport.offsetTop; visualViewport.dispatchEvent(new Event('resize')); }); await until('and comes back after it', () => p.locator('#sections').isVisible());
      await old().fill('#chatInput', 'half a thought'); await go(p, 'studio'); await until('Studio', async () => await at() === 'studio'); await go(p, 'chat'); await until('Chat', async () => await at() === 'chat'); ok('what you had written is still there', await old().inputValue('#chatInput') === 'half a thought' && await old().locator('#sendBtn').isVisible());
    }, { look: { hints: false } });
  },
};
// For the tests of the frame's own sections (manage_*_e2e.js): their parts, two at a time, with the same helpers. order: what goes first.
// first: the parts that take longest. alone: those that measure time, before anything runs beside them.
async function run(PARTS, first = [], alone = []) {
  try { browser = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : { channel: 'msedge' }); } catch { browser = await chromium.launch(); }
  // A press waits until what slides has arrived, as a person's does: Playwright calls a button still when it stood still for two pictures, and a slow computer draws two alike.
  const q = await browser.newPage(), L = Object.getPrototypeOf(q.locator('x')); await q.close();
  for (const k of ['click', 'tap']) { const press = L[k]; L[k] = async function (...a) {
    await this.waitFor({ state: 'attached', timeout: a[0]?.timeout }).catch(() => {});
    await this.page().evaluate(() => { const on = () => document.getAnimations().filter(a => a.playState === 'running' && !(a instanceof CSSTransition) && a.effect && isFinite(a.effect.getComputedTiming().endTime)); return Promise.race([new Promise(r => setTimeout(r, 1500)), (async () => { for (let l; (l = on()).length;) await Promise.all(l.map(a => a.finished.catch(() => {}))); await new Promise(r => requestAnimationFrame(() => r())); })()]); }).catch(() => {});
    // What a press starts can open or close room a moment later, and then the next button slides away between the finger's down and up: no click, as for a person, who presses it again.
    const e = await this.elementHandle({ timeout: 500 }).catch(() => null);
    for (let n = 0; ; n++) {
      await e?.evaluate(e => { const s = e.__said = { down: false, click: false }, o = { capture: true, once: true }; e.addEventListener('pointerdown', () => { s.down = true; }, o); e.addEventListener('click', () => { s.click = true; }, o); }).catch(() => {});
      const r = await press.apply(this, a);
      if (!e || n === 2 || a[0]?.trial || !(await e.evaluate(async e => { const s = e.__said; for (let i = 0; i < 10 && !s.click; i++) await new Promise(r => setTimeout(r, 25)); return s.down && !s.click && e.isConnected && e.checkVisibility(); }).catch(() => false))) return r;
      console.log('note: it slid away under the press, so it is pressed again:', String(this).slice(0, 120));
    } }; }
  const todo = only.length ? only.filter(k => PARTS[k]) : [...first, ...Object.keys(PARTS).filter(k => !first.includes(k))];
  for (const k of alone.filter(k => todo.includes(k))) { todo.splice(todo.indexOf(k), 1); await PARTS[k](); }
  await Promise.all([0, 1].map(async () => { while (todo.length) await PARTS[todo.shift()](); }));
  await browser.close(); console.log(`\n${runs - fails} of ${runs} ok`); process.exit(fails ? 1 : 0);
}
module.exports = { PARTS, part, go, wait, say, run, PHONE, WIDE, HALF };
if (require.main === module) run(PARTS, ['sizes']);
