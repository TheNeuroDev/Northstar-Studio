// Manage > Move to another PC in the new frame: export with its choices, password and end; import with the look, a wrong password, a stop
// and the way on; two pages at once; a phone. The program behind it is made up (manage_fake/move.js), the real one is tested in
// engine-room\tests\manage_move.rs.
//   node tests\manage_move_e2e.js [part ...] [--shots]     parts: out into other phone
const { WIDE, PHONE, part, run, wait } = require('./frame_e2e'), fs = require('fs'), path = require('path');
const GB = 1e9, MB = 1e6, S = '#mg-move';
const manage = set => ({ at: '#settings', set: G => { G.manage = 'new'; if (set) set(G); } });
const start = async t => { await t.p.waitForSelector(`${S} h2`); await t.p.locator(`${S} h2`).scrollIntoViewIfNeeded(); };
const btn = (t, name) => t.p.locator(`${S} button:visible`, { hasText: new RegExp(`^${name}$`) }).first(), has = (t, text) => t.p.locator(S).innerText().then(x => x.replace(/\s+/g, ' ').includes(text));

const PARTS = {
  async out() {
    await part('export', WIDE, async t => {
      const { p, G, ok, until, shot } = t, s = () => G.m.move; await start(t);
      await until('what there is, with its size', async () => await has(t, 'Chats 1,204 · 78 MB') && await has(t, 'Settings 3 that you changed')); await until('and how big the file will be, and where it goes', () => has(t, 'The file will be about 1.2 GB · it goes to C:\\Users\\You\\Downloads.'));
      ok('models and projects are off at first', await p.locator(`${S} [role="checkbox"][aria-checked="true"]`).count() === 0); ok('what stays on this PC is said before', await has(t, 'Sign-ins and keys: you enter them again on the other PC.')); await shot('move-export');
      await p.locator(`${S} [role="checkbox"]`, { hasText: 'Models' }).click(); await until('the models one by one, all on', async () => await p.locator(`${S} .mv-more [aria-checked="true"]`).count() === 3 && await has(t, 'about 23 GB'));
      await p.locator(`${S} .mv-more [role="checkbox"]`, { hasText: 'a.gguf' }).click(); await until('one of them off', () => has(t, 'about 14 GB'));
      ok('without a password it says what that means', await has(t, 'Anyone who gets this file can read it.'));
      await p.locator(`${S} [role="switch"]`).click(); await until('a forgotten password can\'t be recovered, and it says so', () => has(t, 'Nobody can recover it, Northstar can\'t either')); const [a, b] = [p.locator(`${S} input[type="password"]`).nth(0), p.locator(`${S} input[type="password"]`).nth(1)];
      await btn(t, 'Export').click(); await until('no password: it asks for one', () => p.locator('.say', { hasText: 'Type a password' }).count()); await a.fill('one two'); await b.fill('one two'); await btn(t, 'Export').click(); await until('too short', () => p.locator('.say', { hasText: 'at least 12 characters' }).count()); await a.fill('one two three'); await b.fill('one two tree'); await btn(t, 'Export').click(); await until('two that differ', () => p.locator('.say', { hasText: 'are not the same' }).count()); ok('and nothing was started', !s().job);
      await btn(t, 'Make one for me').click(); await until('one that Northstar makes up: it shows, and is in both fields', async () => { const v = await a.inputValue(); return /^([a-hjkmnp-z2-9]{4}-){3}[a-hjkmnp-z2-9]{4}$/.test(v) && await b.inputValue() === v && await has(t, v); }); const mine = await a.inputValue();
      await b.fill('one two three'); await until('changed by hand: it is gone', async () => !(await has(t, mine)) && !(await has(t, 'Anyone who gets this file can read it.'))); await a.fill('one two three'); await btn(t, 'Export').click(); await until('it runs', () => has(t, 'Adding your chats')); ok('with what was chosen', JSON.stringify(s().got) === JSON.stringify({ models: ['llm/b.gguf', 'image/c.safetensors'], code: [], password: 'one two three' }), s().got);
      s().run('out', 'Adding your gallery', 3 * GB, 14 * GB); await until('how far it is', async () => await has(t, '3.0 GB of about 14 GB') && await p.locator(`${S} [role="progressbar"]`).getAttribute('aria-valuenow') === '21'); ok('the import waits meanwhile', await p.locator(`${S} .mv-stage`).nth(1).evaluate(e => e.inert)); await shot('move-running');
      await p.reload(); await p.waitForSelector(`${S} h2`, { timeout: 25000 }); await until('after a reload it still runs', () => has(t, 'Adding your gallery'));
      s().is({ do: 'out', state: 'done', path: 'C:\\Users\\You\\Downloads\\Northstar 2026-12-31.northstar', name: 'Northstar 2026-12-31.northstar', bytes: 13.8 * GB, locked: true, left: ['1 chat could not be read.'] });
      await until('it is ready, with the whole path', async () => await has(t, 'The file is ready.') && await p.locator(`${S} .copy code`).innerText() === 'C:\\Users\\You\\Downloads\\Northstar 2026-12-31.northstar'); ok('and what is not in it', await has(t, '1 chat could not be read.')); ok('no download at the computer itself', !(await p.locator(`${S} a.btn`).isVisible())); await shot('move-ready');
      await btn(t, 'Show in folder').click(); await until('the folder opens', () => s().shown); await btn(t, 'Done').click(); await until('and it begins anew', () => btn(t, 'Export').isVisible());
      await btn(t, 'Export').click(); await until('again', () => btn(t, 'Stop').isVisible()); await btn(t, 'Stop').click(); await until('stopped, and it says so', () => has(t, 'Stopped. Nothing of yours was changed.')); await btn(t, 'Close').click(); await until('closed', () => !s().job);
      s().is({ do: 'out', state: 'failed', error: 'There is not enough room for this file. It needs about 14 GB, and 3.0 GB are free in C:\\. Make room, or leave out the models.', details: '' }); await until('no room: a plain sentence', () => has(t, 'There is not enough room for this file.'));
    }, manage());
    await part('still counting', WIDE, async t => {
      const { p, G, ok, until } = t; await start(t); await until('it says that it counts', () => has(t, 'Counting')); ok('and can\'t start yet', await btn(t, 'Export').isDisabled()); G.m.move.counting = false; await until('then the numbers', async () => await has(t, 'Chats 1,204') && !(await btn(t, 'Export').isDisabled()));
    }, manage(G => { G.m.move.counting = true; }));
  },
  async into() {
    await part('import', WIDE, async t => {
      const { p, G, ok, until, shot } = t, s = () => G.m.move; await start(t); await until('a file in Downloads is offered', () => has(t, 'Northstar 2026-12-30.northstar'));
      await p.locator(`${S} .mv-path input`).fill('D:\\nope'); await p.locator(`${S} .mv-path button`).click(); await until('a wrong path: a plain sentence', () => p.locator('.say', { hasText: 'There is no such file' }).count());
      s().password = 'open'; await p.locator(`${S} .mrow button`, { hasText: 'Look inside' }).click(); await until('it asks for the password', () => has(t, 'is protected with a password.')); const w = p.locator(`${S} input[type="password"]`); await w.fill('wrong'); await btn(t, 'Open').click(); await until('a wrong one', () => has(t, 'That password doesn\'t open this file.')); await w.fill('open'); await w.press('Enter');
      await until('what is in it, and what of it is new', async () => await has(t, '30 new · 1 beside another version · 8 here already · 1 deleted here, and they stay deleted') && await has(t, 'Kept as they are here')); ok('nothing has come in yet', s().got.password === 'open'); await shot('move-looked');
      await p.locator(`${S} [role="checkbox"]`, { hasText: 'Take in the models too' }).click(); await btn(t, 'Import').click(); await until('it runs', () => has(t, 'Taking in your chats')); ok('without the models', JSON.stringify(s().got) === '{"skip":["models"]}', s().got); ok('the export waits meanwhile', await p.locator(`${S} .mv-stage`).first().evaluate(e => e.inert));
      await btn(t, 'Stop').click(); await until('stopped, with what came in before that', async () => await has(t, 'What has come in so far is whole') && await has(t, 'What came in before that')); s().password = ''; await btn(t, 'Go on').click(); await until('and on from there', () => btn(t, 'Import').isVisible());
      await btn(t, 'Import').click(); await until('it runs again', () => btn(t, 'Stop').isVisible()); s().is({ do: 'in', state: 'done', name: 'x', parts: s().parts }); await until('everything is in', async () => await has(t, 'Everything is in.') && await has(t, 'you have chosen something else on this PC')); await shot('move-in'); await btn(t, 'Done').click(); await until('and it begins anew', () => btn(t, 'Choose the file').isVisible());
      s().is({ do: 'in', state: 'cut', name: 'x', text: 'Northstar was closed while it was taking in x. What had come in is whole. It can go on where it stopped.' }); await until('after a crash the way on is there', async () => await has(t, 'It can go on where it stopped.') && await btn(t, 'Go on').isVisible());
      s().looked({ short: 'There is not enough room on this PC. What is new needs about 9.0 GB, and 3.0 GB are free. Make room, or leave out the models or projects.' }); await until('no room, before anything comes in', () => has(t, 'There is not enough room on this PC.'));
      s().looked({ parts: s().parts.map(x => ({ ...x, here: x.n, new: 0, beside: 0, gone: 0, bytes: 0 })) }); await until('all of it here already: nothing to press', async () => await has(t, 'Everything in this file is here already.') && !(await p.locator(`${S} button:visible`, { hasText: /^Import$/ }).count()));
    }, manage());
    await part('choosing a file', WIDE, async t => {
      const { p, until } = t; await start(t); const f = path.join(require('os').tmpdir(), 'mine.northstar'); fs.writeFileSync(f, Buffer.alloc(300000, 1)); await until('the button', () => btn(t, 'Choose the file').isVisible()); await p.locator(`${S} input[type="file"]`).setInputFiles(f); await until('it goes over and is looked at', () => has(t, 'mine.northstar')); fs.unlinkSync(f);
    }, manage());
  },
  async other() {
    await part('somebody else', WIDE, async t => { await t.p.waitForSelector('#mg-storage h2, .mg-page', { state: 'attached' }); await t.until('doesn\'t see it', async () => await t.p.locator(S).isHidden()); }, manage(G => { G.m.own = false; }));
  },
  async phone() {
    await part('phone', PHONE, async t => {
      const { p, G, ok, until, shot } = t, s = () => G.m.move, fits = async n => { const w = await p.evaluate(() => { const b = document.querySelector('#mg-move'); return [...b.querySelectorAll('*')].filter(e => e.checkVisibility() && !e.closest('.sr-only') && !e.classList.contains('sr-only')).map(e => e.getBoundingClientRect()).filter(r => r.right > innerWidth + 1 || r.left < -1).length; }); ok(`${n}: nothing runs out of the screen`, w === 0, w); };
      await start(t); await until('the choices', () => has(t, 'Chats 1,204')); await fits('export'); await shot('move-phone'); ok('no path and no file of the computer\'s from afar', !(await p.locator(`${S} .mv-path`).count()) && !(await has(t, '2026-12-30')));
      await p.locator(`${S} [role="checkbox"]`, { hasText: 'Models' }).tap(); await p.locator(`${S} [role="switch"]`).tap(); await wait(500); await fits('with everything open');
      s().is({ do: 'out', state: 'done', path: 'C:\\Users\\You\\Downloads\\Northstar 2026-12-31.northstar', name: 'n', bytes: 1.2 * GB, locked: false, left: [] }); await until('ready: a download for this device', () => p.locator(`${S} a.btn`, { hasText: 'Download it to this device' }).isVisible()); ok('and no folder to show', !(await p.locator(`${S} button:visible`, { hasText: 'Show in folder' }).count())); await fits('ready'); await shot('move-phone-ready');
      s().looked(); await until('the look', () => has(t, '30 new')); await fits('the look'); await shot('move-phone-looked');
      const small = await p.evaluate(() => [...document.querySelectorAll('#mg-move button, #mg-move a.btn, #mg-move input')].filter(e => e.checkVisibility() && !e.classList.contains('sr-only')).map(e => [e.textContent.slice(0, 20), Math.round(e.getBoundingClientRect().height)]).filter(x => x[1] < 32)); ok('everything is big enough to press', !small.length, small);
    }, manage(G => { G.m.here = false; }));
  },
};
run(PARTS);
