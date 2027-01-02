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
      u.slow = true; await look(p).click(); await until('it says that it looks', async () => await look(p).innerText() === 'Looking'); ok('and can\'t be pressed twice', await look(p).isDisabled()); await until('the computer has heard it', () => u.checking); u.found();
      await until('what is there', () => row(p, 'Chat').locator('.upd-offer').count()); const chat = await row(p, 'Chat').innerText();
      ok('both labels, in words', /200[^]*Tested with Northstar/.test(chat) && /230[^]*New, not tested on Northstar yet/.test(chat) && /795 MB/.test(chat), chat); ok('Northstar itself is on top', /^Northstar/.test(await p.locator('#mg-updates .upd').first().innerText()));
      ok('one that is held back has a reason and no button', /leave out something/.test(await row(p, 'Image and video').innerText()) && !(await row(p, 'Image and video').locator('.upd-offer').count()));
      const link = row(p, 'Chat').locator('text=What\'s new').first(); ok('What\'s new leads to the release', await link.getAttribute('href') === 'https://example.test/b200' && await link.getAttribute('target') === '_blank');
      await until('a quiet dot on Settings', () => dot.count()); ok('that is said in words too', await p.locator('#sections [data-go="manage"]').getAttribute('aria-label') === 'Settings, updates are there'); ok('and no message', !(await p.locator('.say').count()));
    }, { set });
    await part('no way out', PHONE, async ({ p, G, ok, until }) => {
      const u = G.m.updates; u.slow = true; await opened(p); await look(p).click(); await until('it looks', () => u.checking); u.checking = false; u.v.trouble = 'GitHub has answered too many questions from your network. Try again in an hour.'; u.say();
      await until('says why, in a sentence', () => p.locator('#mg-updates', { hasText: 'Try again in an hour' }).count()); ok('and it can be pressed again', await look(p).isEnabled());
    }, { set });
  },
  async update() {
    await part('updating', WIDE, async ({ p, G, ok, until }) => {
      const u = G.m.updates; u.found(); await opened(p); const chat = row(p, 'Chat');
      const old = await chat.elementHandle(); await update(chat).click(); await until('it was asked for that version', () => G.did.some(([k, b]) => /updates/.test(k) && b.key === 'llm' && b.version === 'b200'));
      u.set('llm', { state: 'getting', text: 'Fetching it', done: 4e8, total: 795e6 }); await until('how far it is', () => chat.locator('text=400 MB of 795 MB').count()); ok('with a bar', await chat.locator('[role="progressbar"]').getAttribute('aria-valuenow') === '50');
      u.set('llm', { state: 'getting', done: 7e8 }); await wait(150); ok('the row stays the same one', await old.evaluate(e => e.isConnected)); ok('it can be stopped', await chat.locator('text="Stop"').isVisible());
      u.set('llm', { state: 'trying', text: 'Trying it' }); await until('not any more while it is put in', async () => !(await chat.locator('text="Stop"').isVisible()));
      u.end('llm', 'back', { why: 'It didn\'t work here, so the version from before is back.', details: 'load: made up trouble' }); await until('a broken one says that the old one is back', () => chat.locator('text=the version from before is back').count());
      await until('and stands in what happened', async () => /Chat: b200 didn't work here/.test(await p.locator('.upd-past').innerText())); await chat.locator('text=Show details').click(); await p.locator('.say').locator('text=Show details').click(); await until('its raw words are one press away', () => p.locator('dialog[open]', { hasText: 'made up trouble' }).count()); await p.keyboard.press('Escape');
      u.on = []; await update(chat).click(); await until('asked for once more', () => u.on.some(i => i.key === 'llm')); u.end('llm', 'done'); await until('a good one says its version', () => chat.locator('text=Version b200').count()); await until('and the way back', () => chat.locator('text=Go back to b100').isVisible());
      await chat.locator('text=Go back to b100').click(); await until('asked for', () => G.did.some(([k, b]) => b && b.do === 'back' && b.key === 'llm'));
    }, { set });
    await part('all', WIDE, async ({ p, G, ok, until }) => {
      const u = G.m.updates; u.found(); await opened(p); ok('it says what Update All leaves out', /Update All leaves out what was not tested yet \(Voice\)/.test(await p.locator('#mg-updates').innerText()));
      await p.locator('#mg-updates').locator('text="Update All"').click(); await until('the tested ones wait', () => row(p, 'Northstar').locator('text=Waiting its turn').count()); ok('the other one doesn\'t', await row(p, 'Voice').locator('.upd-offer button').isEnabled());
      u.end('llm', 'done'); u.set('northstar', { state: 'trying', text: 'Northstar is updating and will be right back' }); await until('Northstar\'s own says that it comes back', () => p.locator('text=will be right back').count());
      u.end('northstar', 'done'); await until('nothing tested is left, so the dot goes', async () => !(await p.locator('#sections .news').count()));
    }, { set });
    await part('the switch', WIDE, async ({ p, G, ok, until }) => {
      await opened(p); const s = p.locator('#mg-updates [role="switch"]'); ok('off until you turn it on', await s.getAttribute('aria-checked') === 'false'); await s.click(); await until('kept', () => G.m.updates.v.auto); ok('on', await s.getAttribute('aria-checked') === 'true');
    }, { set });
    await part('another device', PHONE, async ({ p, G, ok }) => { G.m.updates.found(); await opened(p); ok('somebody else\'s sees it, and can press nothing', await p.locator('#mg-updates .upd-offer button').evaluateAll(l => l.length && l.every(b => b.disabled)) && await look(p).isDisabled()); }, { set: G => { set(G); G.m.own = false; } });
  },
  async sizes() {
    for (const [name, dev, look] of [['small phone', { ...PHONE, viewport: { width: 320, height: 568 } }], ['phone, large text', PHONE, { text: 'large' }], ['wide', WIDE]]) await part(name, dev, async ({ p, G, ok, shot }) => {
      G.m.updates.found(); G.m.updates.set('llm', { state: 'waiting', text: 'Ready. It is put in as soon as nothing is being made or answered' }); await opened(p); await wait(300);
      const bad = await p.evaluate(() => { const l = []; for (const e of document.querySelectorAll('#mg-updates *')) { if (!e.checkVisibility() || e.closest('svg') || e.closest('.sr-only')) continue; const r = e.getBoundingClientRect(); if (r.width && (r.right > innerWidth + 1 || r.left < -1)) l.push((e.className || e.tagName) + ' ' + Math.round(r.right)); } return l; }); ok('everything fits', !bad.length, bad);
      await p.locator('#mg-updates').scrollIntoViewIfNeeded(); await shot('updates-' + name.replace(/\W+/g, '-'));
    }, { set, look: { hints: false, motion: 'off', ...look } });
  },
};
run(PARTS, ['update']);
