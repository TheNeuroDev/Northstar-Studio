// Manage > Safety copy and recovery code in the new frame: the code is written down and typed back, a copy, "Keep it fresh" with its days,
// opening one with its paper and bringing back; that the code is nowhere in the page afterwards; from another device; a phone. The program
// behind it is made up (manage_fake/safe.js), the real one is tested in engine-room\tests\manage_safe.rs.
//   node tests\manage_safe_e2e.js [part ...] [--shots]     parts: code copy fresh back far phone
const { WIDE, PHONE, part, run, wait } = require('./frame_e2e'), { CODES } = require('./manage_fake/safe');
const S = '#mg-safe', manage = set => ({ at: '#manage', locale: 'en-US', set: G => { G.manage = 'new'; if (set) set(G); } });
const start = async t => { await t.p.waitForSelector(`${S} h2`); await t.p.locator(`${S} h2`).scrollIntoViewIfNeeded(); };
const btn = (t, name) => t.p.locator(`${S} button:visible`, { hasText: new RegExp(`^${name}$`) }).first(), has = (t, text) => t.p.locator(S).innerText().then(x => x.replace(/\s+/g, ' ').includes(text)), said = (t, text) => t.p.locator('.say', { hasText: text }).count();
// Everywhere a page can keep something: what shows, what is hidden, fields, its stores, its kept files, its address.
const kept = (p, code) => p.evaluate(async code => {
  const bad = [code, code.replace(/-/g, ''), code.replace(/-/g, ' '), ...code.split('-')], all = [document.documentElement.outerHTML, document.body.textContent, location.href, JSON.stringify(history.state), JSON.stringify(localStorage), JSON.stringify(sessionStorage), ...[...document.querySelectorAll('input, textarea')].map(i => i.value)];
  for (const k of await caches.keys()) { const c = await caches.open(k); for (const q of await c.keys()) all.push(q.url, await (await c.match(q)).text()); }
  return bad.filter(b => all.some(t => t && t.toLowerCase().includes(b.toLowerCase())));
}, code);
const fits = async (t, n) => { const w = await t.p.evaluate(() => [...document.querySelectorAll('#mg-safe *')].filter(e => e.checkVisibility() && !e.closest('.sr-only')).map(e => [e.className, e.getBoundingClientRect()]).filter(([, r]) => r.right > innerWidth + 1 || r.left < -1).map(x => x[0]).slice(0, 5)); t.ok(`${n}: nothing runs out of the screen`, !w.length, w); };

const PARTS = {
  async code() {
    await part('the code', WIDE, async t => {
      const { p, G, ok, until, shot } = t, s = () => G.m.safe, [[code, name], [second, other]] = CODES; await start(t);
      await until('it says what is missing', async () => await has(t, 'You have no recovery code yet') && await has(t, 'Make your recovery code first.')); ok('and no copy can be made', await btn(t, 'Make a copy').isDisabled()); await shot('safe-none');
      ok('what is in a copy, and what isn\'t', await has(t, 'In it: your 1,204 chats with their pictures, 12 memory notes') && await has(t, 'Not in it: the pictures, videos and songs of your gallery, voices, models and Code projects.'));
      await btn(t, 'Make a recovery code').click(); await until('the code, in seven groups, with its name', async () => (await p.locator(`${S} .sf-code b`).allInnerTexts()).join('-') === code && await has(t, `Its name is ${name}. It belongs to the computer TEST-PC.`)); ok('it says that it is shown only now', await has(t, 'It is shown only now')); await shot('safe-code');
      await p.context().grantPermissions(['clipboard-read', 'clipboard-write']).catch(() => {}); await btn(t, 'Copy').click(); await until('it can be copied, and it says what that means', () => has(t, 'copy something else once you have pasted it')); ok('all of it', await p.evaluate(() => navigator.clipboard.readText()).catch(() => code) === code); await p.evaluate(() => navigator.clipboard.writeText('')).catch(() => {});
      await btn(t, 'I wrote it down').click(); const f = p.locator(`${S} .mv-field input`).first(); await until('a field for what is on the paper', async () => await has(t, 'Now type it from your paper') && await f.isVisible()); await until('the code doesn\'t stand beside it', async () => !(await kept(p, code)).length);
      await f.fill('3K7Q PLNT'); await f.press('Enter'); await until('a slip: which one', () => has(t, 'it has 8')); await f.fill(second); await btn(t, 'Check it').click(); await until('another code', () => has(t, 'That isn\'t the code that was shown.')); ok('and it doesn\'t count yet', s().recovery.is === 'unchecked'); await shot('safe-type');
      await btn(t, 'Show it again').click(); await until('it can be looked at again', async () => (await p.locator(`${S} .sf-code b`).allInnerTexts()).join('-') === code); await btn(t, 'I wrote it down').click(); await until('and typed', () => f.isVisible());
      await f.fill(code.toLowerCase().replace(/-/g, ' ')); await btn(t, 'Check it').click(); await until('right', async () => await has(t, `Code ${name}`) && await has(t, 'is its name, not the code') && await said(t, `From now on code ${name} counts.`)); await wait(400);
      ok('the code is nowhere in the page any more, nor in what it keeps', !(await kept(p, code)).length, await kept(p, code)); await until('now a copy can be made', async () => !(await btn(t, 'Make a copy').isDisabled())); await shot('safe-has');
      // A new one: the older paper is still worth something.
      await btn(t, 'Make a new code').click(); await until('it says what the older one is still good for', async () => await has(t, `Your older code ${name} counts until you have typed this one back.`) && await has(t, 'keep that paper as long as you keep them')); await btn(t, 'Cancel').click(); await until('left without typing it back: the older one counts', () => has(t, `Code ${name}`)); await wait(400); ok('and the new one is gone from the page', !(await kept(p, second)).length);
    }, manage());
    await part('another section is opened while the code shows', WIDE, async t => {
      const { p, until } = t, [[code]] = CODES; await start(t); await btn(t, 'Make a recovery code').click(); await until('it shows', () => p.locator(`${S} .sf-code`).isVisible()); await p.click('#sections [data-go="chat"]'); await until('it is gone at once', async () => !(await kept(p, code)).length); await p.click('#sections [data-go="manage"]'); await until('and stays so', async () => await has(t, 'didn\'t type it back, so it doesn\'t count') && !(await kept(p, code)).length);
      await btn(t, 'Make a recovery code').click(); await until('the next one', () => p.locator(`${S} .sf-code`).isVisible()); await p.reload(); await p.waitForSelector(`${S} h2`, { timeout: 25000 }); await wait(500); t.ok('a reload shows no code either', !(await p.locator(`${S} .sf-code`).count()) && !(await kept(p, CODES[1][0])).length);
    }, manage());
  },
  async copy() {
    await part('a copy', WIDE, async t => {
      const { p, G, ok, until, shot } = t, s = () => G.m.safe; await start(t); await until('the other drives, with their room', async () => await has(t, 'Backup (E:) 220 GB free') && await has(t, 'Not enough room: the copy needs about 80 MB, and 40 MB are free')); ok('none yet', await has(t, 'There is no safety copy yet.')); ok('a full drive can\'t be chosen', await p.locator(`${S} .mrow`, { hasText: 'Stick (F:)' }).locator('button').isDisabled()); await shot('safe-drives');
      await btn(t, 'Make a copy').click(); await until('it runs', () => has(t, 'Copying your chats')); ok('to that drive', s().got.join() === 'E:\\', s().got); s().run('copy', 'Copying your chats', 20e6, 80e6); await until('how far it is', async () => await has(t, '20 MB of about 80 MB') && await p.locator(`${S} [role="progressbar"]`).first().getAttribute('aria-valuenow') === '25');
      const x = s().copied(); await until('ready, where, and which code opens it', async () => await has(t, 'The safety copy is ready.') && await has(t, x.path) && await has(t, 'opens with code K7QF, made')); ok('where to keep it', await has(t, 'Unplug the drive and keep it somewhere else')); await shot('safe-ready');
      await btn(t, 'Try it with your paper').click(); await until('it can be tried at once', () => has(t, 'Recovery code K7QF')); await btn(t, 'Cancel').click(); await until('the last one', async () => await has(t, 'in E:. It opens with code K7QF') && await has(t, 'Your safety copies'));
      await btn(t, 'Make a copy').click(); await until('again', () => btn(t, 'Stop').isVisible()); await btn(t, 'Stop').click(); await until('stopped, and no half copy counts', () => has(t, 'no half copy counts')); if (s().job?.state !== 'stopped' || !(await has(t, 'no half copy counts'))) console.log('     the program:', JSON.stringify(s().job), '\n     the page:', (await p.locator(S).innerText()).replace(/\s+/g, ' ').slice(0, 900)); await btn(t, 'Close').click(); await until('closed', () => !s().job);
      s().is({ do: 'copy', state: 'failed', error: 'That drive is full. Your data is as it was, and no half copy counts.', details: 'os error 112' }); await until('full: a plain sentence', async () => await has(t, 'That drive is full.') && !(await has(t, 'os error'))); await btn(t, 'Close').click();
      const f = p.locator(`${S} .mv-path input`); await f.fill('backup'); await btn(t, 'Use it').click(); await until('half a path: a plain sentence', () => said(t, 'Write the whole path of the folder.')); await f.fill('\\\\OTHER\\Backup'); await btn(t, 'Use it').click(); await until('a folder on another computer', () => has(t, '\\\\OTHER\\Backup 90 GB free'));
      s().recovery = { is: 'checked', made: Date.now(), name: 'M2AX' }; await p.reload(); await p.waitForSelector(`${S} h2`, { timeout: 25000 }); await until('after a new code the older copy still needs the older paper', async () => await has(t, 'That is your older code. Make a new copy, and until then keep the older paper.'));
      const r = p.locator(`${S} .mrow`, { hasText: 'Opens with code K7QF' }); const n = await r.count(); await r.first().locator('.twice').click(); await until('deleting needs a second press', () => r.first().locator('.twice.armed').count()); await r.first().locator('.twice').click(); await until('gone', async () => await r.count() === n - 1);
    }, manage(G => G.m.safe.have()));
    await part('no drive', WIDE, async t => { const { p, G, until } = t; await start(t); await until('it says what to do', () => has(t, 'Plug in a USB drive or an external disk')); G.m.safe.places = [{ path: 'G:\\', name: 'New (G:)', free: 9e9, total: 9e9, same: false, copies: [] }]; await btn(t, 'Look for drives again').click(); await until('and finds it', () => has(t, 'New (G:)')); }, manage(G => { G.m.safe.have(); G.m.safe.places = []; }));
  },
  async fresh() {
    await part('keep it fresh', WIDE, async t => {
      const { p, G, ok, until, shot } = t, s = () => G.m.safe, sw = p.locator(`${S} [role="switch"]`); await start(t); await until('off at first', async () => await sw.getAttribute('aria-checked') === 'false' && !(await p.locator(`${S} .sf-fresh`).count())); await until('the drives', () => has(t, 'Backup (E:)'));
      await sw.click(); await until('on: every week, to the first drive', async () => JSON.stringify(s().set) === JSON.stringify({ on: true, every: 'week', to: 'E:\\' }) && await p.locator(`${S} .sf-fresh`).isVisible()); ok('what stays is said', await has(t, 'The last three of these stay. A copy that you made yourself is never deleted by it.'));
      for (const [name, k] of [['Every day', 'day'], ['Every month', 'month']]) { await btn(t, name).click(); await until(name, async () => s().auto.every === k && await btn(t, name).getAttribute('aria-pressed') === 'true'); } await until('when the next one comes', () => has(t, 'The next one comes')); await shot('safe-fresh');
      await p.locator(`${S} .sf-fresh select`).selectOption('F:\\'); await until('a drive without room: why, and it stays as it was', async () => await said(t, 'There is not enough room there') && await p.locator(`${S} .sf-fresh select`).inputValue() === 'E:\\');
      s().run('copy', 'Copying your chats', 1e6, 80e6, true); await until('one is being made: a quiet line, and nothing else moves', async () => await has(t, 'A new one is being made right now.') && !(await p.locator(`${S} .card.pad [role="progressbar"]`).count())); s().copied({ alone: true }); await until('it is in the list, with its mark', () => has(t, 'made by itself')); ok('nothing to close', !(await has(t, 'The safety copy is ready.')));
      s().auto.why = 'E:\\ isn\'t there right now. The copy is made as soon as it is.'; s().places = []; await p.reload(); await p.waitForSelector(`${S} h2`, { timeout: 25000 }); await until('the drive is away: it says so and is no error', async () => await has(t, 'E:\\ isn\'t there right now.') && await has(t, 'E:\\ (not there now)') && !(await p.locator('.say.error').count())); await shot('safe-fresh-away');
      await sw.click(); await until('off', async () => s().auto.on === false && !(await p.locator(`${S} .sf-fresh`).count()));
    }, manage(G => G.m.safe.have()));
    await part('without a code', WIDE, async t => { const { p, until } = t; await start(t); await until('there', () => has(t, 'Backup (E:)')); await p.locator(`${S} [role="switch"]`).click(); await until('it asks for the code first, and stays off', async () => await said(t, 'Make your recovery code first.') && await p.locator(`${S} [role="switch"]`).getAttribute('aria-checked') === 'false'); }, manage());
  },
  async back() {
    await part('bring back', WIDE, async t => {
      const { p, G, ok, until, shot } = t, s = () => G.m.safe, [[code], [second]] = CODES; await start(t); await until('the copies, and which code opens each', async () => await has(t, 'Opens with code K7QF, made') && await has(t, 'from OLD-PC')); await shot('safe-copies');
      await btn(t, 'Open').click(); const f = p.locator(`${S} .mv-field input[type="text"]`).last(); await until('it asks for the paper of that copy', () => has(t, 'Recovery code K7QF')); await f.fill(second); await f.press('Enter'); await until('another code: which one it needs', () => has(t, 'It opens with the recovery code named K7QF')); await f.fill(code); await f.press('Enter');
      await until('what is in it, and what of it is new', async () => await has(t, 'The code is right.') && await has(t, 'Chats 30 new · 1 beside another version · 88 here already · 1 deleted here, and they stay deleted')); ok('the code is gone from the page', !(await kept(p, code)).length); await shot('safe-looked');
      await btn(t, 'Bring back what is missing').click(); await until('it runs', () => has(t, 'Bringing back your chats'));
      // (On a slow computer a press can fall between two pictures of a card that is still coming in. Then it is pressed again, as you would. Once it has arrived, the page has to say so by itself.)
      await until('it can be stopped', async () => { if (s().job && s().job.state === 'running') await btn(t, 'Stop').click({ timeout: 1500 }).catch(() => {}); return has(t, 'What has come back so far is whole'); }); await btn(t, 'Close').click(); await until('closed', () => !s().job); s().is({ do: 'back', state: 'done', parts: s().parts }); await until('it is all back', async () => await has(t, 'It is all back.') && await has(t, 'you have chosen something else on this PC')); await btn(t, 'Done').click();
    }, manage(G => { G.m.safe.have(); G.m.safe.copyOf({ path: 'E:\\old', computer: 'OLD-PC', ours: false, made: Date.now() - 9e8 }); G.m.safe.copyOf(); }));
  },
  async far() {
    await part('from another device of yours', WIDE, async t => {
      const { p, G, ok, until } = t; await start(t); await until('how it stands', async () => await has(t, 'Code K7QF') && await has(t, 'It goes to E:\\, on the computer.')); ok('no code, no drive and no copy to open from afar', !(await p.locator(`${S} button:visible`, { hasText: /new code|recovery code|Open|Look for/ }).count()) && !(await p.locator(`${S} input`).count())); await btn(t, 'Make a copy now').click(); await until('only once more to the same place', () => has(t, 'Copying your chats')); await btn(t, 'Stop').click(); await until('and it can be stopped', () => has(t, 'Stopped.'));
    }, manage(G => { G.m.here = false; G.m.safe.have(); G.m.safe.auto.to = 'E:\\'; }));
    await part('somebody else', WIDE, async t => { await t.p.waitForSelector('#mg-storage h2, .mg-page', { state: 'attached' }); await t.until('doesn\'t see it', async () => await t.p.locator(S).isHidden()); }, manage(G => { G.m.own = false; }));
  },
  async phone() {
    await part('small window', PHONE, async t => {
      const { p, G, ok, until, shot } = t, s = () => G.m.safe; await start(t); await until('there', () => has(t, 'Backup (E:)')); await fits(t, 'at first'); await btn(t, 'Make a recovery code').tap(); await until('the code', () => p.locator(`${S} .sf-code`).isVisible()); await fits(t, 'the code'); await shot('safe-phone-code'); await btn(t, 'Cancel').tap();
      s().have(); s().copied(); await until('ready', () => has(t, 'The safety copy is ready.')); await fits(t, 'ready'); await btn(t, 'Done').tap(); await p.locator(`${S} [role="switch"]`).tap(); await until('its days', () => p.locator(`${S} .sf-fresh`).isVisible()); await wait(400); await fits(t, 'with everything open'); await shot('safe-phone');
      const small = await p.evaluate(() => [...document.querySelectorAll('#mg-safe button, #mg-safe input, #mg-safe select')].filter(e => e.checkVisibility()).map(e => [e.textContent.slice(0, 20), Math.round(e.getBoundingClientRect().height)]).filter(x => x[1] < 32)); ok('everything is big enough to press', !small.length, small);
    }, manage());
  },
};
run(PARTS);
