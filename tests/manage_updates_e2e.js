// Manage > Updates (desktop\web\manage-updates.js): nothing is asked for without a press, the two labels, one by one and all, a broken one
// that came back, the switch, the quiet dot, and every size. Its program: engine-room\tests\updates.rs.
//   node tests\manage_updates_e2e.js [part ...] [--shots]
const { part, go, wait, run, PHONE, WIDE } = require('./frame_e2e');
const set = G => { G.manage = 'new'; };
const opened = async p => { await go(p, 'manage'); await p.waitForSelector('#mg-updates .upd'); };
const row = (p, name) => p.locator('#mg-updates .upd', { has: p.locator('.mrow-t > b', { hasText: new RegExp(`^${name}$`) }) });
const look = p => p.locator('#mg-updates .card button.small').first(), update = l => l.locator('.upd-offer button').first();
const PARTS = {
  async look() {
    await part('looking', WIDE, async ({ p, G, ok, until }) => {
      const u = G.m.updates, dot = p.locator('#sections [data-go="manage"] .news'); ok('no dot while nothing is known', !(await dot.count()));
      await opened(p); ok('Updates stands after Storage, with everything that Northstar uses', await p.locator('#mg-updates h2').innerText() === 'Updates' && await p.locator('#mg-updates .upd').count() === 5);
      ok('opening it looks for nothing', !G.did.some(([k]) => /updates/.test(k)) && u.v.checked === null); ok('a version that can\'t be told says so', /Version unknown/.test(await row(p, 'Voice').innerText()));
      u.slow = true; await look(p).click(); await until('it says that it looks', async () => await look(p).innerText() === 'Checking'); ok('and can\'t be pressed twice', await look(p).isDisabled()); await until('the computer has heard it', () => u.checking); u.found();
      await until('what is there', () => row(p, 'Chat').locator('.upd-offer').count()); const chat = await row(p, 'Chat').innerText();
      ok('both labels, in words', /200[^]*Tested with Northstar/.test(chat) && /230[^]*New, not tested on Northstar yet/.test(chat) && /795 MB/.test(chat), chat); ok('Northstar itself is on top', /^Northstar/.test(await p.locator('#mg-updates .upd').first().innerText()));
      ok('one that is held back has a reason and no button', /leave out something/.test(await row(p, 'Image and video').innerText()) && !(await row(p, 'Image and video').locator('.upd-offer').count()));
      const link = row(p, 'Chat').locator('text=Release notes').first(); ok('Release notes leads to the release', await link.getAttribute('href') === 'https://example.test/b200' && await link.getAttribute('target') === '_blank');
      await until('a quiet dot on Settings', () => dot.count()); ok('that is said in words too', await p.locator('#sections [data-go="manage"]').getAttribute('aria-label') === 'Settings, updates are there'); ok('and no message', !(await p.locator('.say').count()));
    }, { set });
    // "Everything is up to date" is said only of what could be looked at.
    await part('not all could be checked', WIDE, async ({ p, G, ok, until }) => {
      const u = G.m.updates, says = () => p.locator('#mg-updates .mrow').first().innerText(), again = async () => { u.v.checked = null; await look(p).click(); await until('looked', () => u.v.checked); await wait(300); return says(); }; u.there = {}; u.v.items.find(i => i.key === 'llm').trouble = 'GitHub did not answer for this one.'; await opened(p); let t = await again();
      ok('how many could not be checked, and which', !/up to date/.test(t) && /2 of 5 components could not be checked: Chat, Voice\./.test(t), t); ok('each says why', /GitHub did not answer/.test(await row(p, 'Chat').innerText()) && /can't be determined/.test(await row(p, 'Voice').innerText()) && !/Up to date/.test(await row(p, 'Voice').innerText()) && /Up to date/.test(await row(p, 'Northstar').innerText()));
      u.there = { northstar: [{ version: 'v1.0.1', tested: true, page: 'https://example.test/', date: '2026-12-20', bytes: 21e6 }] }; t = await again(); ok('beside what there is', /1 update available\. 2 of 5 components could not be checked/.test(t), t);
      u.there = {}; u.v.items.find(i => i.key === 'llm').trouble = ''; u.v.items.find(i => i.key === 'voice').now = '0.1.8'; t = await again(); ok('and the good words when all of them are', /Everything is up to date\.$/.test(t.split('\n').find(l => /Last checked/.test(l))), t);
    }, { set });
    await part('no way out', PHONE, async ({ p, G, ok, until }) => {
      const u = G.m.updates; u.slow = true; await opened(p); await look(p).click(); await until('it looks', () => u.checking); u.checking = false; u.v.trouble = 'GitHub\'s request limit for this network is reached. Try again in an hour.'; u.say();
      await until('says why, in a sentence', () => p.locator('#mg-updates', { hasText: 'Try again in an hour' }).count()); ok('and it can be pressed again', await look(p).isEnabled());
    }, { set });
  },
  async update() {
    await part('updating', WIDE, async ({ p, G, ok, until }) => {
      const u = G.m.updates; u.found(); await opened(p); const chat = row(p, 'Chat');
      const old = await chat.elementHandle(); await update(chat).click(); await until('it was asked for that version', () => G.did.some(([k, b]) => /updates/.test(k) && b.key === 'llm' && b.version === 'b200'));
      u.set('llm', { state: 'getting', text: 'Downloading', done: 4e8, total: 795e6 }); await until('how far it is', () => chat.locator('text=400 MB of 795 MB').count()); ok('with a bar', await chat.locator('[role="progressbar"]').getAttribute('aria-valuenow') === '50');
      u.set('llm', { state: 'getting', done: 7e8 }); await wait(150); ok('the row stays the same one', await old.evaluate(e => e.isConnected)); ok('it can be stopped', await chat.locator('text="Stop"').isVisible());
      u.set('llm', { state: 'trying', text: 'Testing' }); await until('not any more while it is put in', async () => !(await chat.locator('text="Stop"').isVisible()));
      u.end('llm', 'back', { why: 'The new version failed on this PC. The previous one was restored.', details: 'load: made up trouble' }); await until('a broken one says that the old one is back', () => chat.locator('text=The previous one was restored.').count());
      await until('and stands in what happened', async () => /Chat: b200 failed on this PC/.test(await p.locator('.upd-past').innerText())); await chat.locator('text=Show details').click(); await p.locator('.say').locator('text=Show details').click(); await until('its raw words are one press away', () => p.locator('dialog[open]', { hasText: 'made up trouble' }).count()); await p.keyboard.press('Escape');
      u.on = []; await update(chat).click(); await until('asked for once more', () => u.on.some(i => i.key === 'llm')); u.end('llm', 'done'); await until('a good one says its version', () => chat.locator('text=Version b200').count()); await until('and the way back', () => chat.locator('text=Restore b100').isVisible());
      await chat.locator('text=Restore b100').click(); await until('asked for', () => G.did.some(([k, b]) => b && b.do === 'back' && b.key === 'llm'));
    }, { set });
    for (const motion of ['full', 'off']) await part('pressed twice, motion ' + motion, WIDE, async ({ p, G, ok, until }) => {
      const u = G.m.updates, sent = () => G.did.filter(([k]) => /updates/.test(k)).map(d => d[1]); u.found(); u.v.items.find(i => i.key === 'code').before = '2.5.0'; await opened(p); await update(row(p, 'Chat')).dblclick(); await wait(700); ok('a double click on Update asks once', sent().length === 1 && sent()[0].version === 'b200', sent()); ok('and nothing complains', !(await p.locator('.say.error').count()));
      G.did.length = 0; await row(p, 'Code').locator('text=Restore 2.5.0').dblclick(); await wait(700); ok('and one on Restore', sent().length === 1 && sent()[0].do === 'back', sent()); G.did.length = 0; await look(p).dblclick(); await until('looked', () => u.v.checked); await wait(300); ok('and one on Check for updates', sent().length === 1, sent());
    }, { set, look: { hints: false, motion } });
    await part('all', WIDE, async ({ p, G, ok, until }) => {
      const u = G.m.updates; u.found(); await opened(p); ok('it says what Update all leaves out', /Update all skips untested versions \(Voice\)/.test(await p.locator('#mg-updates').innerText()));
      await p.locator('#mg-updates').locator('text="Update all"').click(); await until('the tested ones wait', () => row(p, 'Northstar').locator('text=Queued').count()); ok('the other one doesn\'t', await row(p, 'Voice').locator('.upd-offer button').isEnabled());
      u.end('llm', 'done'); u.set('northstar', { state: 'trying', text: 'Northstar is updating and restarts shortly' }); await until('Northstar\'s own says that it comes back', () => p.locator('text=restarts shortly').count());
      u.end('northstar', 'done'); await until('nothing tested is left, so the dot goes', async () => !(await p.locator('#sections .news').count()));
    }, { set });
    await part('the switch', WIDE, async ({ p, G, ok, until }) => {
      await opened(p); const s = p.locator('#mg-updates [role="switch"]'); ok('off until you turn it on', await s.getAttribute('aria-checked') === 'false'); await s.click(); await until('kept', () => G.m.updates.v.auto); ok('on', await s.getAttribute('aria-checked') === 'true');
    }, { set });
    await part('another device', PHONE, async ({ p, G, ok }) => { G.m.updates.found(); await opened(p); ok('somebody else\'s sees it, and can press nothing', await p.locator('#mg-updates .upd-offer button').evaluateAll(l => l.length && l.every(b => b.disabled)) && await look(p).isDisabled()); }, { set: G => { set(G); G.m.own = false; } });
  },
  async sizes() {
    for (const [name, dev, look] of [['small phone', { ...PHONE, viewport: { width: 320, height: 568 } }], ['phone, large text', PHONE, { text: 'large' }], ['wide', WIDE]]) await part(name, dev, async ({ p, G, ok, shot }) => {
      G.m.updates.found(); G.m.updates.set('llm', { state: 'waiting', text: 'Ready. Installs when running jobs finish' }); await opened(p); await wait(300);
      const bad = await p.evaluate(() => { const l = []; for (const e of document.querySelectorAll('#mg-updates *')) { if (!e.checkVisibility() || e.closest('svg') || e.closest('.sr-only')) continue; const r = e.getBoundingClientRect(); if (r.width && (r.right > innerWidth + 1 || r.left < -1)) l.push((e.className || e.tagName) + ' ' + Math.round(r.right)); } return l; }); ok('everything fits', !bad.length, bad);
      await p.locator('#mg-updates').scrollIntoViewIfNeeded(); await shot('updates-' + name.replace(/\W+/g, '-'));
    }, { set, look: { hints: false, motion: 'off', ...look } });
  },
};
run(PARTS, ['update']);
