// The new frame (desktop\web\frame.html): its bar, its sections, Back, the news from the computer, Activity, messages, look, keyboard
// and sizes. A made-up Northstar over a real connection (frame_fake.js), so a cut line is a cut line.
//   node tests\frame_e2e.js [part ...] [--shots]     parts: open keep go back live activity say look keys sizes phone
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw; const fs = require('fs'), path = require('path'), fake = require('./frame_fake');
const args = process.argv.slice(2), SHOTS = args.includes('--shots') ? path.join(__dirname, 'shots') : null, only = args.filter(a => !a.startsWith('--'));
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });
const wait = ms => new Promise(r => setTimeout(r, ms));
const PHONE = { ...devices['iPhone 13'], viewport: { width: 393, height: 852 }, screen: { width: 393, height: 852 }, deviceScaleFactor: SHOTS ? 2 : 1 }, WIDE = { viewport: { width: 1440, height: 900 } }, HALF = { viewport: { width: 760, height: 900 } };
let browser, runs = 0, fails = 0;
const say = (name, c, got) => { runs++; if (!c) fails++; console.log(`${c ? 'ok  ' : 'FAIL'} ${name}${c || got === undefined ? '' : ' -> ' + JSON.stringify(got)}`); return c; };

// One page with a Northstar of its own. o.set changes that Northstar before the page opens.
async function part(name, dev, fn, { at = '#chat', set, look, ...ctxo } = {}) {
  const f = await fake.start(); if (set) set(f.G);
  const ctx = await browser.newContext({ ...dev, colorScheme: 'dark', ...ctxo }), p = await ctx.newPage(), errors = []; p.setDefaultTimeout(9000); p.setDefaultNavigationTimeout(40000);
  p.on('pageerror', e => errors.push(String(e.stack || e).slice(0, 300)));
  if (look) await ctx.addInitScript(l => { if (!localStorage.getItem('northstar.look')) localStorage.setItem('northstar.look', JSON.stringify(l)); }, look);
  if (dev.isMobile) { const s = await ctx.newCDPSession(p); await s.send('Emulation.setSafeAreaInsetsOverride', { insets: { top: 59, bottom: 34 } }).catch(() => {}); }
  const ok = (n, c, got) => say(`${name}: ${n}`, c, got), t = {
    f, G: f.G, p, ctx, ok, old: () => p.frame({ name: 'northstar-inside' }),
    open: async (hash = at) => { await p.goto(f.url + '/' + hash); await p.waitForSelector('#splash.done', { state: 'attached', timeout: 25000 }); },
    until: async (n, c, ms = 6000) => { let v; for (const end = Date.now() + ms; ;) { try { v = await c(); } catch (e) { v = null; } if (v) return ok(n, true); if (Date.now() > end) return ok(n, false, await t.where()); await wait(60); } },
    where: () => p.evaluate(() => ({ hash: location.hash, state: history.state, at: document.body.dataset.at, open: [...document.querySelectorAll('dialog[open]')].map(d => d.id), len: history.length })).catch(e => String(e)),
    at: () => p.evaluate(() => document.body.dataset.at), text: s => p.locator(s).innerText(), shot: async n => { if (SHOTS) { await wait(250); await p.screenshot({ path: path.join(SHOTS, `frame-${n}.png`) }).catch(e => console.log('no picture', n, String(e).slice(0, 80))); } },
    job: (id, kind, state, more = {}) => ({ id, kind, state, title: 'a made-up ' + kind, asked: Date.now(), changed: Date.now(), ...more }),
  };
  try { await t.open(); await fn(t); } catch (e) { ok('ran to its end', false, String(e.stack || e).slice(0, 500)); }
  ok('no script errors', !errors.length, errors); await ctx.close(); await f.stop();
}
const go = (p, where) => p.click(`#sections [data-go="${where}"]`);

const PARTS = {
  // The switch per computer and per device, and the way out.
  async open() {
    await part('open', WIDE, async ({ p, G, f, ok, ctx, open }) => {
      ok('the new frame shows, with today\'s page inside it once', await p.locator('#bar').isVisible() && await p.locator('iframe').count() === 1);
      ok('its own bars are gone inside', await p.frameLocator('#old').locator('#top, #siderail').evaluateAll(l => l.every(e => !e.offsetParent)));
      ok('it says when it was ready (tests\\measure.js)', await p.evaluate(() => performance.getEntriesByName('northstar-ready').length) === 1);
      G.frame = 'old'; await p.goto(f.url + '/'); await p.waitForSelector('#top', { state: 'visible' }); ok('switched off: today\'s page, and nothing of the new one', await p.locator('#top').isVisible() && !(await p.locator('#sections').count()) && !(await p.locator('text=Try the new look').count()));
      G.frame = 'try'; await p.goto(f.url + '/'); await p.waitForSelector('#top', { state: 'visible' }); ok('try: today\'s page until this device says otherwise', await p.locator('#top').isVisible());
      await p.locator('#railManage').click(); await p.locator('text=Try the new look on this device').click(); await p.waitForSelector('#sections'); await p.waitForSelector('#splash.done', { state: 'attached', timeout: 25000 });
      ok('one press in Manage turns it on for this device', await p.locator('#bar').isVisible() && (await ctx.cookies()).find(c => c.name === 'northstar-frame')?.value === 'new');
      await go(p, 'manage'); await p.frameLocator('#old').locator('text=Text size, motion and hints').click(); await p.click('text=Back to the old look on this device'); await p.waitForSelector('#top');
      ok('and one press takes it back', !(await p.locator('#sections').count()));
    });
    await part('full pages', PHONE, async ({ p, ok, f }) => {
      await go(p, 'studio'); await p.waitForSelector('#top'); ok('Studio opens as a page of its own when chosen', p.url().startsWith(f.url + '/?full=1') && await p.locator('#goBtn').isVisible(), p.url());
      await p.locator('[data-view="chat"]:visible').first().click(); await p.waitForSelector('#sections'); ok('Chat there leads back into the frame', p.url().endsWith('/#chat'), p.url());
    }, { look: { full: true } });
    await part('first start', WIDE, async ({ p, ok }) => {
      ok('the welcome has the whole window', await p.frameLocator('#old').locator('#welcome').isVisible() && !(await p.locator('#bar').isVisible()));
    }, { at: '', set: G => { G.ui = { setup: true }; } });
  },
  // The page is kept on the device: it opens at once, and never as an old version.
  async keep() {
    await part('kept page', PHONE, async ({ p, G, f, ok, until }) => {
      const done = () => p.waitForSelector('#splash.done', { state: 'attached', timeout: 15000 }), kept = () => p.evaluate(async () => (await (await caches.open('northstar-page')).keys()).map(k => new URL(k.url).pathname + new URL(k.url).search)), mark = m => p.locator(`meta[name="${m}"]`).count();
      await until('it takes the page over at the first visit', () => p.evaluate(() => !!navigator.serviceWorker.controller)); await p.reload(); await done(); await until('and keeps it with its scripts', async () => { const l = await kept(); return l.includes('/') && l.includes('/?inside=1') && l.some(k => /^\/frame\.js\?v=/.test(k)); });
      ok('nothing of yours is kept', !(await kept()).some(k => /gw|api|sdcpp/.test(k)), await kept());
      G.slow = 1500; let t = Date.now(); await p.reload({ waitUntil: 'commit' }); await p.waitForSelector('#splash', { state: 'attached' }); const star = Date.now() - t; await done(); G.slow = 0; ok(`the star is there in ${star} ms although the computer takes 1500`, star < 1200, star);
      G.mark = '<meta name="second">'; await p.reload(); await done(); await until('after an update the new version is what opens', () => mark('second')); ok('and in the page inside too', await p.frameLocator('#old').locator('meta[name="second"]').count() === 1);
      const n = (await kept()).length; await p.reload(); await done(); ok('nothing piles up', (await kept()).length === n, [n, (await kept()).length]);
      await wait(200); G.gone = G.away = true; f.drop(); await p.reload(); await until('with the computer off it opens too, and says so', () => p.locator('.away').isVisible(), 20000); G.gone = G.away = false;
      await p.click('.away button'); await until('and goes on when it is back', async () => !(await p.locator('.away').count()));
      G.frame = 'old'; await p.evaluate(() => localStorage.removeItem('northstar.renewed')); await p.reload(); await until('switched off on the computer: the old look, right away', () => p.locator('#top').isVisible(), 15000);
      await p.reload(); await until('and nothing is kept any more', async () => await p.evaluate(async () => (await caches.keys()).length + (await navigator.serviceWorker.getRegistrations()).length) === 0);
    });
  },
  async go() {
    for (const [name, dev] of [['wide', WIDE], ['phone', PHONE]]) await part('sections, ' + name, dev, async ({ p, ok, at, until, old, shot, text }) => {
      for (const [k, title] of [['studio', 'Studio'], ['gallery', 'Gallery'], ['code', 'Code'], ['chat', 'Chat'], ['manage', 'Manage']]) {
        await go(p, k); await until(`${k} opens`, async () => await at() === k && await p.locator(`#sections [data-go="${k}"]`).getAttribute('aria-current') === 'page'); await shot(`${name}-${k}`);
        if (k === 'gallery' || k === 'manage' || k === 'code') ok(`${k} has its name in the bar`, await text('#where') === title, await text('#where'));
      }
      await go(p, 'gallery'); await until('the gallery again', async () => await at() === 'gallery'); await wait(200); await p.reload(); await p.waitForSelector('#splash.done', { state: 'attached', timeout: 25000 }); await until('a reload stays in the gallery', async () => await at() === 'gallery'); await go(p, 'studio'); await until('Studio is not the gallery', async () => await at() === 'studio'); await p.reload(); await p.waitForSelector('#splash.done', { state: 'attached', timeout: 25000 }); await wait(500); ok('a reload stays in Studio', await at() === 'studio', await at()); await go(p, 'manage'); await until('Manage', async () => await at() === 'manage');
      ok('the window title says where you are', (await p.title()).startsWith('Manage') || await p.title() === 'Northstar');
      await go(p, 'studio'); await until('Studio again, Manage closed', async () => await at() === 'studio' && !(await old().locator('dialog[open]').count()));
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
      await go(p, 'manage'); await until('Manage opens', () => inside('#modelsSheet[open]')); await wait(150); await p.goBack(); await until('Back closes Manage', async () => !(await inside('#modelsSheet[open]')) && await at() === 'chat'); await wait(150);
      const before = (await where()).state; await p.click('#statusBtn'); await until('Status', open); await wait(150); await p.click('#status .sheet-head .ib'); await until('closed by its cross', async () => !(await open())); await wait(200);
      ok('closed by hand leaves no empty step', JSON.stringify((await where()).state) === JSON.stringify(before), [before, await where()]);
      // On a slow phone the next press comes while the step of what was just closed is still being taken back.
      const during = async sel => { await p.click('#statusBtn'); await until('Status again', open); await wait(200); await p.evaluate(sel => { const real = history.back; history.back = function () { delete history.back; real.call(history); document.querySelector(sel).click(); }; }, sel); await p.keyboard.press('Escape'); await wait(500); };
      await during('#actBtn'); ok('Activity, opened at that moment, stays open', await p.locator('#activity[open]').count() === 1); await p.goBack(); await until('and Back closes it', async () => !(await open()) && await at() === 'chat'); await wait(200);
      await during('[data-go="studio"]'); ok('and Studio, chosen at that moment, stays', await at() === 'studio', await where()); await p.goBack(); await until('and Back is Chat', async () => await at() === 'chat'); await wait(200);
      await go(p, 'gallery'); await until('Gallery', async () => await at() === 'gallery'); await wait(200);
      await old().locator('#archive img').first().click(); await until('a picture opens over all', async () => await inside('#lb[open]') && !(await p.locator('#bar').isVisible())); await wait(150); await p.goBack(); await until('Back closes the picture', async () => !(await inside('#lb[open]')) && await p.locator('#bar').isVisible() && ['gallery', 'studio'].includes(await at())); await wait(150);
      await go(p, 'code'); await until('Code', async () => await at() === 'code'); await old().locator('#codeView >> text=demo').first().click(); await until('a project', () => inside('#codeView[data-state="workspace"]')); await wait(200); await p.goBack(); await until('Back leaves the project, not Code', async () => await inside('#codeView:not([data-state="workspace"])') && await at() === 'code');
      await p.reload(); await p.waitForSelector('#splash.done', { state: 'attached', timeout: 25000 }); ok('a reload stays in the section', await at() === 'code', await where());
      await wait(200); await p.goBack(); await until('and Back still works after it', async () => await at() !== 'code');
    });
  },
  // How things stand comes as news over one line. Cut it as often as you like: nothing is missed.
  async live() {
    await part('news', WIDE, async ({ p, f, G, ok, until, old, text, job }) => {
      await until('connected, over one line', () => f.streams.size === 1); await until('nothing loaded: Idle', async () => await text('#statusText') === 'Idle');
      const asks = G.asks; G.st = { engine: 'llm', ready: true }; f.say('status'); await until('a loaded model shows at once', async () => await text('#statusText') === 'Ready', 1500);
      await until('the page inside hears it too', () => old().evaluate(() => S.engine === 'llm' || (S.st || {}).engine === 'llm'));
      await wait(4500); ok('nobody asks every second any more', G.asks - asks < 3, G.asks - asks);
      await go(p, 'manage'); await old().waitForSelector('#modelsSheet[open]'); G.down = [{ id: 'd1', name: 'Made-up model', state: 'getting', bytes: 6e9, have: 2e9, can: ['pause', 'stop'] }]; f.say('downloads');
      await until('Manage hears of a download over the same line', () => old().locator('#modelsSheet').getByText('Made-up model').count()); ok('still one line', f.streams.size === 1, f.streams.size);
      await go(p, 'chat'); G.down = []; f.say('downloads');
      // Fifty cuts, and something changes during every one of them.
      let missed = 0; const began = Date.now(); for (let i = 1; i <= 50; i++) {
        f.drop(); G.line = [job('j_' + i, 'img_gen', 'waiting', { title: 'number ' + i })]; G.st = i % 2 ? { engine: 'llm', ready: true } : { engine: 'off' };
        await p.evaluate(() => dispatchEvent(new Event('online')));
        const right = () => p.evaluate(async ([title, word]) => { const { live } = await import('live'); return live.jobs.jobs[0]?.title === title && document.querySelector('#actBtn').getAttribute('aria-label') === 'Activity: 1 waiting' && document.querySelector('#statusText').textContent === word; }, ['number ' + i, i % 2 ? 'Ready' : 'Idle']);
        let is = false; for (const end = Date.now() + 5000; !is && Date.now() < end;) { is = await right(); if (!is) await wait(25); } if (!is) missed++;
      }
      ok('fifty cut lines, nothing missed', missed === 0, missed); console.log('     ' + (Date.now() - began) + ' ms for fifty');
    }, { look: { motion: 'off' } });
    await part('no connection', PHONE, async ({ p, f, G, until, ok, shot, text }) => {
      await until('connected', () => f.streams.size === 1); await p.evaluate(() => { const t = performance.now.bind(performance); let plus = 0; performance.now = () => t() + plus; window.later = ms => { plus += ms; }; });
      G.away = true; f.drop(); await until('the dot says Offline', async () => await p.locator('#statusBtn').getAttribute('data-state') === 'offline'); ok('a short gap covers nothing', !(await p.locator('.away').count()));
      await p.evaluate(() => window.later(8000)); await until('after some seconds it says so over the page', () => p.locator('.away').count(), 12000); await shot('phone-away');
      ok('and what to do', /Is it on/.test(await text('.away')) || /shortcut/.test(await text('.away'))); G.away = false; await p.click('.away button'); await until('and it goes by itself', async () => !(await p.locator('.away').count()));
    });
    await part('an older engine room', WIDE, async ({ p, G, until, text }) => {
      await until('without that line it asks, as before', async () => await text('#statusText') === 'Idle'); G.st = { engine: 'image', ready: true }; await until('and still shows what changes', async () => await text('#statusText') === 'Ready');
    }, { set: G => { G.live = false; } });
  },
  async activity() {
    await part('Activity', WIDE, async ({ p, f, G, ok, until, old, text, job, shot }) => {
      const b = p.locator('#actBtn'), label = () => b.getAttribute('aria-label'), dlg = p.locator('#activity');
      await until('at rest it only has its name', async () => await label() === 'Activity' && await b.getAttribute('data-state') === 'rests');
      G.line = [job('j_1', 'img_gen', 'running', { progress: { progress: { stage: 'sampling', completed: 6, total: 12 } } }), job('j_2', 'vid_gen', 'waiting'), job('j_3', 'music', 'waiting')]; f.say();
      await until('the ring fills with the job, the number says how many wait', async () => /Picture under way, 4\d percent, 2 waiting/.test(await label()) && await text('#actCount') === '2');
      G.ended = [job('j_0', 'voice', 'failed', { why: 'The voice engine stopped.' })]; f.say('jobs'); await until('a job that failed is told without opening anything', async () => /1 didn't work/.test(await label()) && await text('#actCount') === '!');
      await b.click(); await until('the list: now, next, what failed and why', async () => /Now[\s\S]*Next, 2 waiting[\s\S]*Didn't work[\s\S]*The voice engine stopped/.test(await dlg.innerText())); await shot('wide-activity');
      await dlg.locator('.job', { hasText: 'Song' }).getByText('Run now').click(); await until('Run now puts it first', () => G.did.some(d => d[0] === '/api/v1/jobs/j_3/now'));
      await dlg.locator('.job', { hasText: 'Video' }).getByRole('button', { name: 'Take it off the list' }).click(); await until('the cross takes one off the list', async () => !/Video/.test(await dlg.innerText()));
      await dlg.getByRole('button', { name: 'Clear', exact: true }).click(); await until('Clear puts away what failed', async () => !/Didn't work/.test(await dlg.innerText()));
      G.stopped = true; G.line = [job('j_9', 'img_gen', 'waiting')]; f.say('jobs'); await until('a list that waits for you has Go on', () => dlg.getByText('Go on').count()); await dlg.getByText('Go on').click(); await until('and it goes on', () => G.did.some(d => d[0] === '/api/v1/jobs/go-on'));
      G.stopped = false; G.down = [{ id: 'd1', name: 'Model A', state: 'getting', bytes: 6e9, have: 3e9, speed: 3e7, left: 100, can: ['pause', 'stop'] }]; G.line = []; f.say(); await until('downloads: size, speed, time left', async () => /2\.8 of 5\.6 GB, 28\.6 MB a second, about 2 minutes left/.test(await dlg.innerText()));
      await dlg.getByRole('button', { name: 'Pause' }).click(); await until('Pause', () => G.did.some(d => d[0] === '/api/v1/downloads/d1/pause')); await p.keyboard.press('Escape'); await until('Esc closes it', async () => !(await p.locator('dialog[open]').count()));
      ok('and the focus is on its button again', await p.evaluate(() => document.activeElement.id) === 'actBtn');
      // From Studio into the line
      G.down = []; f.say(); await go(p, 'studio'); await old().fill('#imgPrompt', 'a made-up lighthouse'); await p.evaluate(() => { window.flew = 0; new MutationObserver(l => { for (const m of l) for (const n of m.addedNodes) if (n.className === 'fly') window.flew++; }).observe(document.body, { childList: true }); });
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
        const [tab] = await Promise.all([ctx.waitForEvent('page'), p.click('text=Report this problem')]); await tab.waitForURL(/github/); const u = decodeURIComponent(tab.url());
        ok('a report is filled in, with nothing of yours in it', /issues\/new/.test(u) && !/Somebody|example\.test/i.test(u) && /1\.0\.0-test/.test(u), u); await tab.close();
      }
      await p.keyboard.press('Escape'); await p.locator('.say.error [aria-label="Close this message"]').click(); await old().evaluate(() => toast('Use a whole number from 1 to 99.', 'error')); await until('a word about what to do first has no report', async () => await p.locator('.say.error').count() === 1 && !(await p.locator('.say-row').count()));
    });
  },
  async look() {
    await part('look', WIDE, async ({ p, ok, until, old, shot }) => {
      await go(p, 'manage'); await old().click('text=Text size, motion and hints'); await until('its window opens, Manage closes', async () => await p.locator('#look[open]').count() && !(await old().locator('dialog[open]').count()));
      const px = () => Promise.all([p.locator('#look h2').evaluate(e => parseFloat(getComputedStyle(e).fontSize)), old().locator('#chatInput').evaluate(e => parseFloat(getComputedStyle(e).fontSize))]);
      const a = await px(); await p.click('#look >> text=Large'); const b = await px(); ok('Large text, in the frame and in the page inside', b[0] / a[0] > 1.15 && b[1] / a[1] > 1.12, [a, b]); await shot('wide-look');
      await p.click('#look >> text="Off"'); ok('Motion off reaches both', await p.evaluate(() => document.documentElement.dataset.motion) === 'off' && await old().evaluate(() => document.documentElement.dataset.motion) === 'off');
      ok('and nothing moves then', await p.evaluate(() => [...document.querySelectorAll('*')].every(e => parseFloat(getComputedStyle(e).animationDuration) < .01 && parseFloat(getComputedStyle(e).transitionDuration) < .01)));
      await p.reload(); await p.waitForSelector('#splash.done', { state: 'attached', timeout: 25000 }); const c = await px().catch(() => null); ok('all of it is still so after a reload', c && Math.abs(c[1] - b[1]) < .1 && await old().evaluate(() => document.documentElement.dataset.motion) === 'off', [b, c]);
      ok('a hint shows once and one press ends it', await p.locator('.hint').count() === 1); await p.click('.hint button'); await go(p, 'studio'); await go(p, 'chat'); await wait(150); ok('for good', !(await p.locator('.hint[data-at="chat"]').count()));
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
      await go(p, 'manage'); await old().waitForSelector('#modelsSheet[open]'); await old().locator('#modelsSheet button').first().focus(); await p.keyboard.press('Escape'); await until('Esc closes Manage', async () => await at() === 'studio');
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
module.exports = { PARTS, part, go, wait, say, PHONE, WIDE, HALF };

if (require.main === module) (async () => {
  try { browser = await chromium.launch({ channel: 'msedge' }); } catch { browser = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {}); }
  const todo = only.length ? only : ['sizes', ...Object.keys(PARTS).filter(k => k !== 'sizes')];   // two at a time
  await Promise.all([0, 1].map(async () => { while (todo.length) await PARTS[todo.shift()](); }));
  await browser.close(); console.log(`\n${runs - fails} of ${runs} ok`); process.exit(fails ? 1 : 0);
})();
