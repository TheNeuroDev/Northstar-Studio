// The new Manage as one page (desktop\web\manage.js): how fast it opens, that it rests, Back and reload, its scroll place, that news never
// moves what you press, the keyboard alone, less motion, and how all of it looks at every size (--shots: one long picture and one a section).
//   node tests\manage_page_e2e.js [part ...] [--shots]     parts: open rest back asked still pops shut keys motion look windows states
const { part, go, wait, run, PHONE, WIDE, HALF } = require('./frame_e2e'), fs = require('fs'), path = require('path');
const GB = 1e9, SHOTS = process.argv.includes('--shots') && path.join(__dirname, 'shots'), HINT = { hints: false }, NEW = G => { G.manage = 'new'; }, on = (o = {}) => ({ at: '#manage', look: HINT, ...o, set: G => { NEW(G); o.set?.(G); } });
// Each step of Part 7 brings sections of its own (manage-<name>.js): what isn't there yet is not asked for.
const has = id => fs.existsSync(path.join(__dirname, '..', 'desktop', 'web', `manage-${id}.js`)), LATER = { updates: '.upd', power: '.pw-spans', remote: '.rm-steps, .rm-pair', pings: '', safe: '', login: '', move: '.mv-stage .card', logs: '#mg-logs .card', uninstall: '.un-list li' };
const ORDER = 'look features models login remote safe move storage power updates advanced here'.split(' ').filter(id => !(id in LATER) || has(id)), THERE = ['.feat', '.model', '.disk', '#mg-health', '.eng', ...Object.keys(LATER).filter(id => LATER[id] && has(id)).map(id => LATER[id])];
const ready = async t => { const is = await t.until('all of it is there', () => t.p.evaluate(l => l.every(s => document.querySelector('.mg ' + s)), THERE), 10000); await t.in(); return is; };
const own = p => p.locator('#own-manage').isVisible(), D = (id, name, state, o) => ({ id, name, feature: 'chat', use: [], state, bytes: 4 * GB, have: GB, speed: null, left: null, files: 1, file: 1, trying: null, why: '', code: '', can: [], asked: 1, changed: 1, ...o });

const PARTS = {
  async open() {
    // The best of three: the computer that tests does other things meanwhile.
    const took = []; let early = [], last, inside; for (let i = 0; i < 3 && !(Math.min(...took) < 300); i++) await part('opening', WIDE, async ({ p, G, ok, until }) => {
      const asked = []; p.on('request', r => asked.push(new URL(r.url()).pathname)); await wait(1200); early = [...asked, ...await p.evaluate(() => performance.getEntriesByType('resource').map(e => new URL(e.name).pathname))].filter(u => /\/manage[\w-]*\.js|\/api\/v1\/manage/.test(u));
      took.push(await p.evaluate(n => new Promise(done => { const t = performance.now(), look = () => document.querySelectorAll('.mg-sec').length >= n && document.querySelector('.feat') && document.querySelector('.model') && document.querySelector('.disk') ? done(Math.round(performance.now() - t)) : requestAnimationFrame(look); document.querySelector('#sections [data-go="manage"]').click(); look(); }), ORDER.length));
      last = await p.locator('.mg-sec:visible').evaluateAll(l => l.map(s => s.id.slice(3))); inside = await p.locator('.mg-sub:visible').evaluateAll(l => l.map(s => `${s.parentNode.id.slice(3)}>${s.id.slice(3)}`).join());
      await until('each part has its heading, and the way through names the same ones', async () => (await p.locator('.mg-sec:visible > h2').allInnerTexts()).join() === (await p.locator('.mg-index button:visible').allInnerTexts()).join()); ok('nothing is folded away', !(await p.locator('.mg details').count()));
      const k = has('updates') ? 'updates' : 'models'; await p.locator(`.mg-index [data-k="${k}"]`).click(); await until('a press there leads to it', () => p.evaluate(k => document.activeElement.id === `mg-${k}-h` && Math.abs(document.querySelector(`#mg-${k}`).getBoundingClientRect().top - document.querySelector('#own-manage').getBoundingClientRect().top) < 3 && document.querySelector('.mg-index [aria-current]').dataset.k === k, k));
    }, { look: HINT, set: NEW });
    const { say } = require('./frame_e2e'); say('opening: within 300 ms after the press', Math.min(...took) < 300 * (process.env.SLOW || 1), took); say('opening: nothing of it is fetched before that', !early.length, early); say('opening: in the order that was decided', last.join() === ORDER.join(), last); say('opening: what belongs to another part stands in it', inside === 'remote>pings,advanced>logs,here>uninstall', inside);
  },
  // At rest it costs nothing: no question, no timer, nothing that moves.
  async rest() {
    await part('at rest', WIDE, async t => {
      const { p, ok } = t; await t.ctx.addInitScript(() => { window.woke = []; for (const k of ['setTimeout', 'setInterval', 'requestAnimationFrame']) { const f = window[k]; window[k] = (...a) => { woke.push([k, new Error().stack]); return f.apply(window, a); }; } });
      await p.reload(); await p.waitForSelector('#splash.done', { state: 'attached', timeout: 25000 }); await ready(t); await wait(2500); const asked = []; p.on('request', r => { if (/manage|\/gw\/models|downloads/.test(r.url())) asked.push(r.url()); }); await p.evaluate(() => { woke.length = 0; }); await wait(4000);
      const w = await p.evaluate(() => woke.filter(([, s]) => /\/manage/.test(s)).map(([k, s]) => k + s.split('\n').slice(2, 4).join())); ok('no timer runs', !w.length, w); ok('nothing is asked', !asked.length, asked);
      const a = await p.evaluate(() => document.querySelector('#own-manage').getAnimations({ subtree: true }).filter(a => a.playState === 'running').map(a => a.animationName || a.transitionProperty || JSON.stringify(a.effect.getKeyframes()[0]))); ok('nothing moves', !a.length, a);
    }, on());
  },
  async back() {
    for (const [name, dev] of [['wide', WIDE], ['phone', PHONE]]) await part('back, ' + name, dev, async t => {
      const { p, ok, until, at, old } = t; await go(p, 'manage'); await ready(t); await p.goBack(); await until('Back leads to where you were', async () => await at() === 'chat' && !(await own(p))); await p.goForward(); await until('Forward to Settings again', () => own(p)); ok('its address says so', /#settings$/.test(p.url()), p.url());
      await p.reload(); await p.waitForSelector('#splash.done', { state: 'attached', timeout: 25000 }); await until('a reload stays in it', () => own(p)); await ready(t);
      // The place on the page is still the same after a look at another section.
      await p.locator('#mg-storage').evaluate(e => e.scrollIntoView()); await wait(300); const place = () => p.locator('#own-manage').evaluate(e => Math.round(e.scrollTop)), was = await place(); await go(p, 'chat'); await until('Chat', async () => await at() === 'chat'); await go(p, 'manage'); await wait(700); ok('the place is kept', was > 300 && Math.abs(await place() - was) <= 2, [was, await place()]);
      await p.click('[aria-label="Open: Previous settings page"]'); const sheet = () => old().evaluate(() => document.querySelector('#modelsSheet').open); await until('the page of before is one press away', async () => await sheet() && !(await own(p))); await wait(200); await p.goBack(); await until('and Back leads from it to the new one', async () => await own(p) && !(await sheet())); await wait(200); await p.goBack(); await until('and from there to Chat', async () => await at() === 'chat' && !(await own(p)));
    }, { look: HINT, set: NEW });
  },
  // A notification or a bookmark opens Manage, and just then there is a new version: the page is loaded once more, and it is still Manage.
  async asked() {
    await part('asked for by its address', WIDE, async t => {
      const { p, G, ok, until } = t, mark = () => p.locator('meta[name="newer"]').count(), open = async () => { await p.goto(t.f.url + '/sw.js'); await p.goto(t.f.url + '/#manage'); await t.in(); };
      await until('the page is kept', () => p.evaluate(async () => !!navigator.serviceWorker.controller)); await p.reload(); await t.in(); await until('both of it', () => p.evaluate(async () => { const b = await caches.open('northstar-page'); return await b.match('/') && await b.match('/?inside=1'); }));
      const at = []; p.on('framenavigated', f => { if (f === p.mainFrame()) at.push(new URL(f.url()).hash); }); G.mark = '<meta name="newer">'; await open(); await until('the new version, and Settings in it', async () => { const b = p.locator('.say button', { hasText: 'Open the new version' }); if (await b.count()) await b.click({ timeout: 2000 }).catch(() => {}); return await mark() && await own(p) && /#settings$/.test(p.url()); });
      ok('an address from before, #manage, opens it and becomes #settings', at[0] === '#manage' || at.includes('#manage'), at);
      ok('and no other section on the way there', !at.some(h => h && h !== '#manage' && h !== '#settings'), at);
    }, on());
  },
  // News comes while you are about to press: a download starts, a feature gets a line. What is under your finger stays there.
  async still() {
    for (const [name, dev] of [['mouse', WIDE], ['finger', PHONE]]) await part('news, ' + name, dev, async t => {
      const { p, G, f, ok, until } = t; await ready(t); await wait(400);
      // In each picture as it is drawn: how far it is from where it was. (An IntersectionObserver says where a thing stands in the picture that
      // is being made; asked from a timer, the browser already tells of a later moment of what moves.)
      const watch = (sel, ms) => p.evaluate(([sel, ms]) => new Promise(done => { const e = document.querySelector(sel), y = e.getBoundingClientRect().top, t = performance.now(); let far = 0, n = 0; const off = [], look = () => new IntersectionObserver(([i], o) => { o.disconnect(); n++; const by = Math.abs(i.boundingClientRect.top - y); if (by > 1.5 && off.length < 12) off.push([Math.round(i.time - t), Math.round(by), Math.round(document.querySelector('#own-manage').scrollTop)]); far = Math.max(far, by); performance.now() - t < ms ? look() : done({ far: Math.round(far), n, off }); }).observe(e); look(); }), [sel, ms]), calm = async (n, w) => { const r = await w; ok(n, r.far <= 1 && r.n > 5, r); };
      const B = '.model[data-key="llm:Small-Model-4B-Q4_K_M.gguf"] .twice', T = '#mg-look button', near = async s => { const e = p.locator(s).first(); if (name === 'mouse') await e.hover(); else await e.focus(); await wait(100); };
      await near(T); ok('at the very top at first', await p.locator('#own-manage').evaluate(e => e.scrollTop) === 0); let far = watch(T, 1000); await wait(60); G.down = [D('d_1', 'A made-up model', 'getting', { can: ['pause', 'stop'] })]; f.say('downloads'); await wait(300); G.m.part('image', { state: 'running', text: 'Picture engine', done: 4e8, total: 16e8 }); await calm('at the top of the page', far); await until('though the download is there', () => p.locator('.dl').isVisible());
      await p.locator(B).evaluate(e => e.scrollIntoView({ block: 'center' })); await near(B); far = watch(B, 1400); await wait(60); G.down = []; f.say('downloads'); await wait(300); G.m.part('image', { state: 'failed', error: 'The connection dropped three times, and this is a sentence that takes more than one line on a phone.' }); await wait(300); G.down = [D('d_2', 'Another one', 'getting', { can: ['stop'] })]; f.say(); await calm('and further down', far);
      const focus = await p.evaluate(() => document.activeElement.className); await p.locator(B).click(); ok('so the press meets what it was meant for', /Press again to delete/.test(await p.locator(B).innerText()), focus);
    }, on());
  },
  // His rule: nothing is suddenly there and nothing suddenly gone. Every picture that is drawn is looked at, while time runs slower for what moves (rate): so a
  // test computer that draws few pictures still sees each way in and out. Then the same with Calm.
  async pops() {
    const RATE = .4;
    for (const motion of ['full', 'calm']) await part('no popups, ' + motion, WIDE, async t => {
      const { p, G, f, ok, ctx } = t, u = G.m.updates, S = id => p.locator('#mg-' + id), cdp = await ctx.newCDPSession(p); await ready(t); await wait(600); await cdp.send('Animation.enable'); await cdp.send('Animation.setPlaybackRate', { playbackRate: RATE });
      // at: what is pressed there. It stays where it is as long as it is there.
      const look = async (what, id, act, at) => {
        await S(id).evaluate(e => e.scrollIntoView({ block: 'start', behavior: 'instant' })); await p.mouse.move(2, 2); if (at) await at.hover(); await wait(900); await p.evaluate(WATCH, at && await at.elementHandle()); let e = ''; try { await act(); } catch (x) { e = String(x).slice(0, 200); } await wait(1400);
        const l = await p.evaluate(() => window.endWatch()); ok(what, !l.length && !e, e ? [e, ...l] : l.slice(0, 8));
      };
      const trash = S('models').locator('.twice').first(); await look('the red beside the trash can comes', 'models', () => trash.click(), trash.locator('svg')); await look('and goes', 'models', () => wait(4000), trash.locator('svg')); await look('a model is deleted', 'models', async () => { await trash.click(); await wait(500); await trash.click(); });
      const use = S('models').getByRole('button', { name: 'Use for Chat' }).first(); await look('a button that did its work', 'models', () => use.click());
      await look('updates: what there is', 'updates', async () => { await S('updates').getByRole('button', { name: 'Check for updates' }).click(); await wait(600); });
      const up = S('updates').getByRole('button', { name: 'Update Chat to b200' }); await look('one is pressed: the offers go, Stop comes', 'updates', async () => { await up.click(); await wait(700); u.set('llm', { state: 'getting', text: 'Downloading', done: 1e8, total: 795e6 }); }, up);
      await look('Stop goes while it is put in', 'updates', () => u.set('llm', { state: 'trying', text: 'Testing', done: 0, total: 0 })); await look('it is back', 'updates', () => u.end('llm', 'back', { why: 'The new version failed on this PC. The previous one was restored.', details: 'x' }));
      await look('Update all: it goes too', 'updates', () => S('updates').getByRole('button', { name: 'Update all' }).click()); await look('all is done', 'updates', () => { for (const k of ['llm', 'northstar']) u.end(k, 'done'); });
      for (const [what, k] of [['it is installed', 'installed'], ['the sign-in page', 'link'], ['signed in', 'signed'], ['it is shared', 'shared'], ['the phone is there', 'phone'], ['it is off', 'off'], ['an error', 'fails']]) await look('remote access: ' + what, 'remote', () => G.remoteGoes(k));
      const near = p.locator('.mg-index [data-k="look"]'); await look('a download comes', 'features', () => { G.down = [D('d_1', 'A made-up model', 'getting', { can: ['pause', 'stop'] })]; f.say('downloads'); }, near); await look('Pause becomes Resume', 'downloads', () => S('downloads').getByRole('button', { name: 'Pause' }).click()); await look('it goes and is back before it is gone', 'features', async () => { const l = G.down; G.down = []; f.say('downloads'); await wait(150); G.down = l; f.say('downloads'); }, near); ok('and stays', await p.locator('.dl').isVisible() && await p.locator('.mg-index [data-k="downloads"]').isVisible());
      await look('it goes, and the word for it in the list of sections', 'features', () => { G.down = []; f.say('downloads'); }, near);
      await look('a feature is being added', 'features', () => G.m.part('voice', { state: 'running', text: 'torch', done: 4e8, total: 16e8 })); await look('it fails', 'features', () => G.m.part('voice', { state: 'failed', error: 'The connection dropped three times.' })); await look('once more', 'features', () => S('features').getByRole('button', { name: 'Try again' }).click()); await look('it is in: the line under it goes', 'features', () => G.m.part('voice', null));
      const gen = S('move').getByRole('button', { name: 'Generate a password' }), many = S('move').getByRole('checkbox', { name: /^Models/ }); await look('a password for the export is made up', 'move', () => gen.click(), gen); await look('the models of the export one by one', 'move', () => many.click(), many); await look('and closed again', 'move', () => many.click(), many);
      const auto = S('safe').getByRole('switch', { name: 'Auto Backup' }); await look('a recovery code is missing: Auto Backup says so', 'safe', () => auto.click(), auto);
      await look('details in the log', 'logs', () => S('logs').getByRole('button', { name: /^Show details/ }).first().click()); await look('and closed', 'logs', () => S('logs').getByRole('button', { name: /details/ }).first().click());
    }, on({ look: { ...HINT, motion } }));
  },
  // The switch back to the page of before, while this one is open (L12).
  async shut() {
    await part('switched off meanwhile', WIDE, async t => {
      const { p, G, ok, until, at, old } = t; await ready(t); G.manage = ''; await p.locator('#mg-updates').getByRole('button', { name: 'Check for updates' }).click(); const c = p.locator('#own-manage .away'); await until('a press says so', async () => /turned off on the PC/.test(await c.innerText())); await wait(400); ok('in one sentence, not as an error of that button', !(await p.locator('.say').count()));
      ok('the old numbers don\'t stand there as if they counted', await p.evaluate(() => { const r = document.querySelector('#mg-storage').getBoundingClientRect(), b = document.querySelector('#own-manage').getBoundingClientRect(); return document.querySelector('.mg').inert && !!document.elementFromPoint(b.x + b.width / 2, b.y + 40).closest('.away'); }));
      await c.getByRole('button', { name: 'Reload' }).click(); await p.waitForSelector('#splash.done', { state: 'attached', timeout: 25000 }); await until('the way on leads to the page of before', async () => await old().evaluate(() => !!document.querySelector('#modelsSheet').open) && !(await own(p)));
    }, on());
  },
  // Every button, link and field, with nothing but Tab: each can be seen when it has the focus, and each has a name.
  async keys() {
    await part('keyboard only', WIDE, async t => {
      const { p, G, f, ok, shot } = t; G.m.updates?.found(); G.down = [D('d_1', 'A made-up model', 'getting', { can: ['pause', 'stop'] })]; f.say(); await ready(t); await wait(500); await p.focus('#sections [data-go="manage"]'); const been = [], bad = [];
      for (let i = 0; i < 400; i++) {
        await p.keyboard.press('Tab'); const s = await p.evaluate(() => {
          const e = document.activeElement; if (!e.closest('.mg')) return null; if (e.been) return 'again'; e.been = true;
          const show = e.matches('.pw-plot input') ? e.parentNode : e, r = show.getBoundingClientRect(), b = document.querySelector('#own-manage').getBoundingClientRect(), n = e.getAttribute('aria-label') || e.innerText || (e.labels && e.labels[0] && e.labels[0].innerText) || (e.getAttribute('aria-labelledby') || '').split(' ').map(i => document.getElementById(i)?.innerText).join(' ');
          return [n.trim().slice(0, 40), [!n.trim() && 'no name ' + e.outerHTML.slice(0, 90), getComputedStyle(show).outlineStyle === 'none' && 'no ring', (r.bottom < b.top + 4 || r.top > b.bottom - 4) && 'out of sight'].filter(Boolean)];
        }); if (!s) break; if (s === 'again') { bad.push('goes round in a circle'); break; } been.push(s[0]); if (s[1].length) bad.push(s);
      }
      ok(`${been.length} stops, each named and to be seen`, been.length > (has('uninstall') ? 60 : 25) && !bad.length, bad.length ? bad : been.length); const left = await p.evaluate(() => [...document.querySelectorAll('.mg :is(button, a, input, select)')].filter(e => e.checkVisibility({ visibilityProperty: true }) && !e.disabled && !e.been && e.tabIndex >= 0).map(e => e.getAttribute('aria-label') || e.innerText || e.outerHTML.slice(0, 80))); ok('and nothing is left out', !left.length, left);
      const last = 'here'; await p.focus(`.mg-index [data-k="${last}"]`); await p.keyboard.press('Enter'); await wait(1200); await p.keyboard.press('Tab'); ok('the way through leads the keyboard along', await p.evaluate(k => !!document.activeElement.closest('#mg-' + k), last), await p.evaluate(() => document.activeElement.outerHTML.slice(0, 80))); await shot('manage-keys');
    }, on());
  },
  // Calm: things fade and nothing flies or grows. Off: they are simply there.
  async motion() {
    // In the picture after the press: how much of it can be seen, and from which side it comes: from below or above beside the column of sections,
    // from the right or left over a phone's row, and never askew.
    const press = (p, k, s) => p.evaluate(([k, s]) => { document.querySelector(`#sections [data-go="${k}"]`).click(); const e = document.querySelector(s), c = e && getComputedStyle(e); const m = new DOMMatrix(c.transform); return e && [+c.opacity, Math.sign(innerWidth < 641 ? m.m41 : m.m42), Math.sign(innerWidth < 641 ? m.m42 : m.m41), c.visibility]; }, [k, s]), stands = (p, s) => p.evaluate(s => { const c = getComputedStyle(document.querySelector(s)); return c.opacity === '1' && c.transform === 'none'; }, s);
    for (const [motion, want, dev] of [['full', [0, 1], WIDE], ['full', [0, 1], PHONE], ['calm', [0, 0], WIDE], ['off', [1, 0], WIDE]]) await part(`comes in, ${motion}, ${dev === WIDE ? 'wide' : 'phone'}`, dev, async t => {
      const { p, ok, until } = t, side = (r, w) => r && Math.round(r[0]) === w[0] && r[1] === w[1] && !r[2] && r[3] === 'visible'; await wait(1300);
      let r = await press(p, 'manage', '#own-manage'); ok('the first time from its side', side(r, want), r); await until('and stands', () => stands(p, '#own-manage')); await ready(t); await wait(400);
      r = await press(p, 'studio', '#old'); ok('Studio comes from the other one', side(r, [want[0], -want[1] || 0]), r); await until('and stands too', () => stands(p, '#old')); r = await press(p, 'manage', '#own-manage'); ok('and Settings again as the first time', side(r, want), r); await until('with all of it', async () => await stands(p, '#own-manage') && await p.locator('.feat').first().isVisible());
      await p.locator('#mg-storage .mg-acts, #mg-storage').first().evaluate(e => { const n = document.querySelector('#mg-storage .mg-body > *'); n.hidden = true; window.hid = n; }); await wait(600); r = await p.evaluate(async () => { hid.hidden = false; await null; await null; return +getComputedStyle(hid).opacity; }); ok('what a part shows again is not suddenly there', motion === 'off' ? r === 1 : r < .3, r);
    }, { look: { ...HINT, motion }, set: NEW });
    for (const motion of ['calm', 'off']) await part('motion ' + motion, PHONE, async t => {
      const { p, G, f, ok, until } = t; await ready(t); await wait(500);
      await p.evaluate(() => { window.moved = new Set(); const box = document.querySelector('#own-manage'), end = performance.now() + 2600, look = () => { for (const a of box.getAnimations({ subtree: true })) { if (a.playState !== 'running' || a.effect.target.closest('.meter') || a.effect.getComputedTiming().duration < 5) continue; for (const k of a.effect.getKeyframes()) for (const n in k) if (!['offset', 'computedOffset', 'easing', 'composite'].includes(n) && k[n] !== 'none') moved.add(n); } if (performance.now() < end) requestAnimationFrame(look); }; look(); });
      G.down = [D('d_1', 'A made-up model', 'getting', { can: ['stop'] })]; f.say('downloads'); await wait(400); G.m.part('voice', { state: 'failed', error: 'The connection dropped.' }); G.m.updates?.found(); await p.locator('#mg-health button').click(); await wait(400); G.down = []; f.say('downloads'); await wait(400); await go(p, 'chat'); await go(p, 'manage'); await wait(1600);
      const l = await p.evaluate(() => [...moved]), wrong = l.filter(n => motion === 'off' || !/^(opacity|color|backgroundColor|borderColor|border\w+Color|outline\w*)$/.test(n)); ok(motion === 'off' ? 'nothing moves' : 'only light and color change', !wrong.length, l); await until('and all of it came', async () => await p.locator('.mg-lines').isVisible() && !(await p.locator('#mg-downloads').isVisible()));
    }, on({ look: { ...HINT, motion } }));
  },

  /* ---------------- how it looks ---------------- */
  async look() {
    const all = [['wide', WIDE], ['half', HALF], ['phone', PHONE], ['phone-large', PHONE, { text: 'large' }], ['phone-small', { ...PHONE, viewport: { width: 320, height: 568 } }], ['wide-large', WIDE, { text: 'large' }], ['wide-small', WIDE, { text: 'small' }], ['wide-contrast', WIDE, {}, { forcedColors: 'active' }]];
    await Promise.all([0, 1].map(async half => { for (const [name, dev, look, more] of all.filter((_, i) => i % 2 === half)) await part('look, ' + name, dev, async t => { t.G.m.updates?.found(); await ready(t); await tidy(t); await pictures(t, name, ['wide', 'half', 'phone'].includes(name)); }, on({ ...more, look: { ...HINT, motion: 'off', ...look } })); }));
  },
  // The windows of the models: Add a model in its three ways, the context, the label.
  async windows() {
    for (const [name, dev, look] of [['wide', WIDE], ['phone', PHONE], ['phone-small', { ...PHONE, viewport: { width: 320, height: 568 } }], ['phone-large', PHONE, { text: 'large' }]]) await part('windows, ' + name, dev, async t => {
      const { p, until, shot } = t, w = p.locator('#add-model'), press = n => w.getByRole('button', { name: n, exact: true }).click(), file = n => w.locator('input[type="file"]').setInputFiles({ name: n, mimeType: 'application/octet-stream', buffer: Buffer.alloc(9000, 1) }); await ready(t);
      await p.locator('#mg-models').getByRole('button', { name: 'Add a model' }).click(); await until('the suggestions', async () => await w.locator('.offer').count() === 3); await tidy(t, '#add-model', 'suggestions: '); await shot(`add-${name}`); await w.getByRole('button', { name: /^Show all/ }).click(); await tidy(t, '#add-model', 'all of them: ');
      await press('Image'); await until('pictures', () => w.locator('.offer', { hasText: 'Quick Pictures' }).count()); await w.getByRole('button', { name: /^Show 2 more/ }).click(); await tidy(t, '#add-model', 'pictures: ');
      await press('Bring your own model'); await file('chat-writer.gguf'); await until('a file for something else', () => w.locator('.offers .mg-acts button').count()); await tidy(t, '#add-model', 'a wrong file: '); await shot(`wrong-file-${name}`); await file('riddle.gguf'); await until('one that nobody can tell', () => w.locator('.offers select').count()); await tidy(t, '#add-model', 'what is it for: '); await p.keyboard.press('Escape');
      for (const [b, s, k] of [['.model .view:visible', '#context', 'context: '], ['.model button.lbl', '#label', 'label: ']]) { await p.locator(b).first().click(); await p.locator(s).waitFor(); await tidy(t, s, k); await shot(s.slice(1) + '-' + name); await p.keyboard.press('Escape'); await wait(350); }
    }, on({ look: { ...HINT, ...look } }));
  },
  async states() {
    const BUSY = G => {
      G.m.updates?.found(); G.m.updates?.set('llm', { state: 'getting', text: 'Downloading', done: 4e8, total: 795e6 }); G.m.updates?.end('code', 'back', { to: '2.6.0', why: 'The new version failed on this PC. The previous one was restored.', details: 'made up' }); G.m.updates?.v.history.push({ key: 'image', how: 'done', to: 'master-1117', at: Date.now() - 2e8, why: '', details: '' });
      G.down = [D('d_1', 'A model with a rather long name that goes on and on', 'getting', { speed: 3e7, left: 100, files: 3, file: 2, can: ['pause', 'stop'] }), D('d_2', 'Second', 'failed', { why: 'There is not enough free room.', can: ['go-on', 'stop'] }), D('d_3', 'Third', 'done', { have: 4 * GB, use: ['chat'], can: ['clear'] }), D('d_4', 'Fourth', 'stopped', { can: ['clear'] })];
      G.m.files.llm.push({ path: 'A-model-with-an-extraordinarily-long-name-that-somebody-made-Instruct-v2-Q4_K_M.gguf', bytes: 9 * GB, used: ['Chat'], parts: 1, complete: false, vision: false, runs: 'no', why: 'It needs more memory than there is.', label: '', takes: ['pictures', 'audio'] });
      G.m.part('image', { state: 'running', text: 'Picture engine', done: 4e8, total: 16e8 }); G.m.part('voice', { state: 'failed', error: 'The connection dropped three times.' }); G.m.part('music', { state: 'waiting' });
      G.m.storage.counting = true; G.m.health = { ...G.m.health, good: false, lines: [{ is: 'look', text: 'D: has only 12 GB left. A model can take more than that.', more: '' }, { is: 'bad', text: 'The picture engine doesn\'t start.', more: '2026-12-31 image failed: os error 5' }, ...G.m.health.lines.slice(1)] };
      G.remoteGoes?.('shared'); G.m.move?.run('out', 'Adding your gallery', 3 * GB, 14 * GB); if (G.power) G.power.count = 'all';
    }, EMPTY = G => { G.m.files = { llm: [], image: [] }; G.m.engines = []; G.m.programs = []; for (const x of G.m.parts) Object.assign(x, { in: false, get: x.get || GB, keep: null }); if (G.power) G.power.on = false; G.m.storage.counted = null; G.m.countMs = 1e6; if (G.m.move) G.m.move.counting = true; }, BROKEN = G => { G.m.fails = { models: true }; G.m.down = ['parts', 'storage', 'updates', 'remote', 'health', 'health/engines', 'logs', 'uninstall']; };
    const armed = { models: ({ p }) => p.locator('.model .twice').first().click(), uninstall: ({ p }) => p.locator('#mg-uninstall .twice').click(), here: async ({ p }) => { if (!(await p.locator('.mg-lines').count())) await p.locator('#mg-health button').click(); } };
    await Promise.all([['wide', WIDE], ['phone', PHONE]].map(async ([name, dev]) => {
      const o = set => on({ set, look: { ...HINT, motion: 'off' } });
      await part('busy, ' + name, dev, async t => { await t.until('all of it goes on', async () => await t.p.locator('.dl').count() === 4 && (!has('remote') || await t.p.locator('.rm-qr svg').count())); await wait(500); await tidy(t); await pictures(t, 'busy-' + name, true, armed); }, o(BUSY));
      await part('empty, ' + name, dev, async t => { await t.until('it says so', async () => /No models installed/.test(await t.text('#mg-models'))); await wait(500); await tidy(t); await pictures(t, 'empty-' + name); }, o(EMPTY));
      await part('trouble, ' + name, dev, async t => { const say = t.p.locator('.trouble:visible'); await t.until('each part says so by itself', () => say.count().then(n => n === 4 + ['updates', 'remote', 'logs', 'uninstall'].filter(has).length)); await wait(500); await tidy(t); await pictures(t, 'trouble-' + name); t.G.m.fails = {}; t.G.m.down = []; await t.p.locator('#mg-health button').click(); while (await say.count()) { const n = await say.count(); await say.first().locator('text=Try again').click(); if (!await t.until('Try again brings it', async () => await say.count() < n)) break; } await ready(t); }, o(BROKEN));
    }));
  },
};
// In the page: what is there at once, or gone at once, is written down, and how far hold is from where it was. (The idea is the independent check's, pops.js.)
// Seen counts from a little over half; what comes or goes with the thing it stands in is not named again; one that is only small now has closed its room.
function WATCH(hold) {
  const root = document.querySelector('#own-manage'), light = e => { let o = 1; for (; e && e !== root.parentElement; e = e.parentElement) o *= +getComputedStyle(e).opacity; return o; }, name = e => `${e.tagName.toLowerCase()}.${String(e.className.baseVal ?? e.className).split(' ').join('.')} "${(e.innerText || '').replace(/\s+/g, ' ').slice(0, 50)}"`;
  const see = () => { const m = new Map(), walk = e => { for (const c of e.children) { const s = getComputedStyle(c); if (s.display === 'none' || s.visibility === 'hidden') continue; const r = c.getBoundingClientRect(); if (r.height >= 9 && r.width >= 9) m.set(c, light(c)); if (c.tagName !== 'svg') walk(c); } }; walk(root); return m; }, own = e => [...e.childNodes].some(n => n.nodeType === 3 && n.data.trim()), fresh = (e, m) => !e.innerText || [e, ...e.querySelectorAll('*')].some(c => m.get(c) > .55 && !was.has(c) && own(c));
  const place = () => { const r = hold && hold.isConnected && !hold.closest('[inert]') && hold.getBoundingClientRect(); return r && r.width ? [r.x, r.y] : null; }, at = place(), out = new Set(); let was = see(), names = new Map([...was.keys()].map(e => [e, name(e)])), said = new Set([...was.keys()].filter(own)), on = true, far = 0;
  const tick = () => {
    const is = see(); for (const [e, o] of is) if (!was.has(e) && o > .55 && !(is.has(e.parentElement) && !was.has(e.parentElement)) && fresh(e, is)) out.add(`there at once: ${name(e)} (${o.toFixed(2)})`);
    for (const [e, o] of was) if (!is.has(e) && !(e.isConnected && e.checkVisibility({ visibilityProperty: true })) && o > .45 && !(was.has(e.parentElement) && !is.has(e.parentElement))) out.add(`gone at once: ${names.get(e)} (${o.toFixed(2)})`);
    for (const e of said) if (was.get(e) > .45 && e.isConnected && !own(e) && !e.children.length) out.add(`its words gone at once: ${names.get(e)} (${was.get(e).toFixed(2)})`);
    const now = place(); if (at && now) far = Math.max(far, Math.abs(now[0] - at[0]), Math.abs(now[1] - at[1])); was = is; for (const e of is.keys()) names.set(e, name(e)); said = new Set([...is.keys()].filter(own)); if (on) requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick); window.endWatch = () => { on = false; if (far > 1.5) out.add(`what was under the pointer moved by ${Math.round(far)}`); return [...out]; };
}
// A label beside a name can be pressed all around it (.lbl::after in manage.css), so that is its size here.
// (A small button has 2 px more at each side that only a finger meets: .small::after in frame.css. They count as its width.)
// Nothing sticks out, nothing is cut, no two things to press lie over each other, no list has a stray dot.
async function tidy({ p, ok, stands }, at = '#own-manage', n = '') {
  await stands(at); const bad = await p.evaluate(at => {
    const own = document.querySelector(at), w = own.getBoundingClientRect(), l = [], see = [...own.querySelectorAll('*')].filter(e => e.checkVisibility({ visibilityProperty: true }) && !e.closest('svg, .sr-only, .rm-qr')), name = e => (e.innerText || e.getAttribute('aria-label') || e.className || e.tagName).slice(0, 40);
    if (own.scrollWidth > own.clientWidth) l.push('scrolls sideways');
    for (const e of see) { const r = e.getBoundingClientRect(); if (r.width && (r.right > w.right + 1 || r.left < w.left - 1)) l.push('sticks out: ' + name(e)); if (e.scrollWidth > e.clientWidth + (e.matches('.small') ? 3 : e.matches('.lbl, .marks') ? 9 : 1) && e.clientWidth && getComputedStyle(e).display !== 'inline' && !e.matches('input, select, .raw, .meter')) l.push('cut: ' + name(e)); if (!e.children.length && e.matches('b, small, span, p') && /^\s*·|·\s*$|·\s*·/.test(e.textContent)) l.push('stray dot: ' + e.textContent); }
    // (of what is scrolled in a window only the part that can be seen)
    const all = e => { const r = e.getBoundingClientRect(), s = e.closest('.sheet-body')?.getBoundingClientRect(); if (s) { const y = Math.max(r.y, s.y); return new DOMRect(r.x, y, r.width, Math.max(0, Math.min(r.bottom, s.bottom) - y)); } if (!e.matches('.lbl')) return r; const a = getComputedStyle(e, '::after'), x = parseFloat(a.left), y = parseFloat(a.top); return new DOMRect(r.x + x, r.y + y, r.width - 2 * x, r.height - 2 * y); };
    const b = see.filter(e => e.matches('button, a, input, select') && !e.matches('.pw-plot input')).map(e => [e, all(e)]).filter(([, r]) => r.width && r.height); for (let i = 0; i < b.length; i++) for (let j = i + 1; j < b.length; j++) { const [e, a] = b[i], [f, c] = b[j]; if (!e.contains(f) && !f.contains(e) && a.left < c.right - 1 && c.left < a.right - 1 && a.top < c.bottom - 1 && c.top < a.bottom - 1) l.push(`over each other: ${name(e)} / ${name(f)}`); }
    if (innerWidth < 641) for (const [e, r] of b.map(([e, r]) => e.matches('.lbl') ? [e, r] : [e, e.getBoundingClientRect()])) if (!e.matches('.note a, small a') && (r.height < 43.5 || r.width < 43.5)) l.push(`small for a thumb: ${name(e)} ${Math.round(r.width)}x${Math.round(r.height)}`);
    return [...new Set(l)];
  }, at); ok(n + 'nothing sticks out, is cut off, too small or over something else', !bad.length, bad);
}
// One long picture, and each section by itself. The window is made as high as what is taken: the page scrolls inside the frame.
async function pictures({ p, ok }, name, each, before = {}) {
  if (!SHOTS) return; const { width } = p.viewportSize(), shot = (n, o) => p.screenshot({ path: path.join(SHOTS, `page-${n}.png`), ...o }).catch(e => console.log('no picture', n, String(e).slice(0, 90)));
  if (each) for (const s of await p.locator('.mg-sec:visible').evaluateAll(l => l.map(s => s.id.slice(3)))) {
    const h = await p.locator('#mg-' + s).evaluate(e => { e.scrollIntoView(); return e.offsetHeight; }); await p.setViewportSize({ width, height: Math.max(400, Math.min(4000, h + 150)) }); await before[s]?.({ p }); await wait(120); await p.locator('#mg-' + s).evaluate(e => e.scrollIntoView()); await wait(60);
    const b = await p.locator('#mg-' + s).boundingBox(), low = await p.locator('#sections').boundingBox(), end = width < 641 ? low.y : p.viewportSize().height; await shot(`${name}-${s}`, { clip: { x: Math.max(0, b.x - 12), y: b.y, width: Math.min(width - Math.max(0, b.x - 12), b.width + 24), height: Math.min(b.height, end - b.y) } });
  }
  const high = await p.evaluate(() => document.querySelector('.mg').offsetHeight + innerHeight - document.querySelector('#own-manage').clientHeight); await p.setViewportSize({ width, height: high }); await wait(200); await p.locator('#own-manage').evaluate(e => { e.scrollTop = 0; }); await shot(`${name}-whole`, { scale: 'css' }); ok('a picture of all of it', high > 1000, high);
}
run(PARTS, ['states'], ['open']);
