// The new Manage: Storage, About Northstar and Advanced (desktop\web\manage-storage.js, manage-here.js) with a made-up Northstar.
//   node tests\manage_here_e2e.js [storage here advanced network] [--shots]
const { part, go, wait, run, PHONE, WIDE } = require('./frame_e2e');
const SETS = [['wide', WIDE], ['phone', PHONE]], at = { at: '#settings', look: { hints: false } }, on = f => G => { G.manage = 'new'; if (f) f(G); };
// Nothing may stick out at the side, and what a thumb presses is big enough (with the room around a small button).
const tidy = p => p.evaluate(() => { const own = document.querySelector('#own-manage'), w = own.clientWidth; return [own.scrollWidth > w && 'wider than the screen', ...[...own.querySelectorAll('#mg-storage *, #mg-here *, #mg-advanced *')].filter(e => e.checkVisibility() && !e.closest('.sr-only') && e.getBoundingClientRect().right > w + 1).map(e => (e.className || e.tagName) + ' sticks out'), ...[...own.querySelectorAll('#mg-storage button, #mg-here button')].filter(b => b.checkVisibility()).map(b => [b.textContent, b.getBoundingClientRect().height - 2 * (parseFloat(getComputedStyle(b, '::after').top) || 0)]).filter(([, h]) => h < 43.5).map(([t, h]) => `${t} ${h}`)].filter(Boolean); });

const PARTS = {
  async storage() {
    for (const [name, dev] of SETS) await part('storage, ' + name, dev, async ({ p, G, f, ok, until, shot, text }) => {
      const S = '#mg-storage ', kind = k => p.locator(`${S}[data-k="${k}"]`); await until('it is there', () => p.locator(S + '.disk').count().then(n => n === 3));
      const said = await p.locator(S + '.card.pad').first().innerText(); ok('a disk says in words what its bar shows', /C:/.test(said) && /212 GB free of 1000 GB/.test(said) && /Northstar 137 GB/.test(said) && /Everything else 65\d GB/.test(said), said);
      ok('and to somebody who can\'t see it', /Northstar uses 137 GB/.test(await p.locator(S + '.disk').first().getAttribute('aria-label')));
      const w = await p.locator(S + '.disk').first().evaluate(b => [b.offsetWidth, ...[...b.children].map(i => i.offsetWidth)]); ok('the bar is right', Math.abs(w[1] / w[0] - .1365) < .02 && Math.abs(w[2] / w[0] - .6515) < .02, w);
      const IN = S + '[data-part="share"]', inside = await text(IN); ok('a bar of its own says what is inside Northstar\'s share', ['Models 111 GB', 'Engines 21', 'Your creations 64', 'Code projects 3.1 GB', 'Chats and memory 400 MB', 'Other 3.2 GB'].every(t => inside.includes(t)) && /Northstar\s+203 GB/.test(inside), inside);
      const share = await p.locator(IN + ' .disk').evaluate(b => [b.offsetWidth, ...[...b.children].map(i => i.offsetWidth)]); ok('and the two never say the same thing twice: this one is full', share.slice(1).reduce((a, x) => a + x, 0) > share[0] - 14 && Math.abs(share[1] / share[0] - .547) < .03, share); ok('in words too', /^Northstar, 203 GB: Models 111 GB, /.test(await p.locator(IN + ' .disk').getAttribute('aria-label')));
      ok('every kind has its line', await p.locator(S + '[data-k]').count() === 11 && /64 GB/.test(await kind('studio').innerText()), await kind('studio').innerText()); await shot(`storage-${name}`); ok('tidy', !(await tidy(p)).length, await tidy(p));
      // Counted again: the last numbers stay, the rows stay the same ones, and the end is told.
      await kind('models').evaluate(r => { r.mine = true; }); G.m.countMs = 3000; await p.click(S + '>> text=Recalculate'); await until('it says that it counts', async () => /Recalculating/.test(await text(S)) && await p.locator(S + 'button:has-text("Recalculate")').isDisabled());
      ok('with the last numbers', /58 GB/.test(await kind('models').innerText())); G.m.storage.kinds[3].bytes = 70e9; await until('then the new ones', async () => /70 GB/.test(await kind('models').innerText()) && /Calculated just now/.test(await text(S)));
      ok('in the same rows', await kind('models').evaluate(r => r.mine === true)); await wait(300);
      // For good, with a second press.
      const del = kind('deleted').locator('button'); await del.click(); ok('deleting for good asks once more', /permanently/.test(await del.innerText()) && !G.did.some(d => d[1].do === 'empty')); await del.click();
      await until('and then does it', async () => G.did.some(([u, b]) => u === '/api/v1/manage/storage' && b.do === 'empty') && !(await del.isVisible()));
      await kind('models').locator('button').click(); await until('a line leads to its models', () => p.evaluate(() => document.activeElement?.id === 'mg-models-h'));
      await kind('code').locator('button').click(); await until('or to its section', async () => await p.evaluate(() => document.body.dataset.at) === 'code');
    }, { ...at, set: on() });
    // (The count begins while the page still comes in, and has to go on after that.)
    await part('storage, the first count', PHONE, async ({ p, G, f, until, text }) => {
      await until('it says that it counts for the first time', async () => /Calculating\. This can take/.test(await text('#mg-storage')) && /…/.test(await text('#mg-storage [data-k="studio"]')));
      await until('and shows what came out', async () => /64 GB/.test(await text('#mg-storage [data-k="studio"]')), 15000);
    }, { ...at, set: on(G => { G.m.storage.counted = null; G.m.countMs = 6000; }) });
    await part('storage, another account', PHONE, async ({ p, ok, until }) => {
      await until('it is there', () => p.locator('#mg-storage .disk').count()); ok('only looks', !(await p.locator('#mg-storage button:has-text("Recalculate")').isVisible()) && !(await p.locator('#mg-storage [data-k="deleted"] button').count()));
    }, { ...at, set: on(G => { G.m.own = G.m.here = false; }) });
  },
  async here() {
    await part('this Northstar, icons', WIDE, async ({ p, G, ok, until, shot }) => {
      const sw = n => p.locator(`#mg-icons [role="switch"]:has-text("${n}")`), on = async n => await sw(n).getAttribute('aria-checked') === 'true'; await until('the switches say what is there', async () => await sw('Desktop').isVisible() && await on('Desktop') && !(await on('Start menu')));
      await sw('Start menu').click(); await until('one press makes one', async () => G.m.icons.start && G.m.icons.desktop && await on('Start menu')); await shot('here-icons');
      G.m.icons.taken = true; await sw('Desktop').click(); await until('the next takes one away, and it says which icon is whose', async () => !G.m.icons.desktop && !(await on('Desktop')) && await p.locator('#mg-icons .note').isVisible());
      G.m.noIcon = true; await sw('Desktop').click(); await until('refused: the switch goes back', async () => !(await on('Desktop')) && !(await sw('Desktop').isDisabled())); ok('and nothing was made', !G.m.icons.desktop);
    }, { ...at, set: on(), broken: true });
    await part('this Northstar, no icons elsewhere', PHONE, async ({ p, ok, until }) => {
      await until('it is there', () => p.locator('#mg-here #mg-health').isVisible()); await wait(600); ok('a phone has no say in the icons of the computer', !(await p.locator('#mg-icons').isVisible()));
    }, { ...at, set: on(G => { G.m.here = false; }) });
    for (const [name, dev] of SETS) await part('this Northstar, ' + name, dev, async ({ p, G, ok, until, shot, text }) => {
      const H = '#mg-here ', health = () => text(H + '#mg-health'); await until('all is well, in one line', async () => /^All services responding$/m.test(await health())); ok('which one it is', /1\.0\.0-test/.test(await text(H)) && /TEST-PC/.test(await text(H)) && /abc1234/.test(await text(H)));
      const more = p.locator(H + '#mg-health button'); await more.click(); await until('what was looked at is behind a press', async () => /Sufficient space on every drive/.test(await text(H + '.mg-lines')) && await more.getAttribute('aria-expanded') === 'true'); await shot(`here-${name}`); ok('tidy', !(await tidy(p)).length, await tidy(p));
      await more.click(); await more.click(); await wait(500); await until('three quick presses end open', async () => await p.locator(H + '.mg-lines').isVisible() && await p.locator(H + '.mg-lines').evaluate(l => l.offsetHeight > 80)); await more.click(); await until('and it closes', async () => !(await p.locator(H + '.mg-lines').count()));
      // Something is wrong: said in one line, the raw words only in the details.
      G.m.health = { ...G.m.health, good: false, lines: [{ is: 'look', text: 'D: has only 12 GB left. A model can take more than that.', more: '' }, { is: 'look', text: 'Something went wrong 23 times in the last day. If Northstar works as it should, there is nothing to do.', more: '2026-12-31 music failed: os error 5' }, ...G.m.health.lines.slice(1)] };
      await go(p, 'chat'); await go(p, 'manage'); await until('two things need a look', async () => /2 services need attention/.test(await health())); ok('without raw words', !/os error/.test(await text(H))); await more.click(); await until('they come first', async () => /^D: has only 12 GB/.test((await text(H + '.mg-lines')).trim()) && /os error 5/.test(await text(H + '.mg-lines'))); await more.click();
      G.m.healthDown = true; await go(p, 'chat'); await go(p, 'manage'); await until('no answer: a sentence and a way on', async () => /Status unavailable/.test(await health())); G.m.healthDown = false; await p.click(H + '>> text=Try again'); await until('which works', async () => /2 services/.test(await health()));
      await p.click(H + '[aria-label="Open: Previous settings page"]'); await until('the page of before is one press away', () => p.frame({ name: 'northstar-inside' }).evaluate(() => document.querySelector('#modelsSheet').open));
    }, { ...at, set: on() });
    await part('set up again', WIDE, async ({ p, until }) => { await p.click('#mg-here [aria-label="Open: Run setup again"]'); await until('the first steps open', () => p.frameLocator('#old').locator('#welcome').isVisible()); }, { ...at, set: on() });
  },
  // The network mode: nothing changes before Proceed, and the notice says what the switches say.
  async network() {
    for (const [name, dev] of SETS) await part('network mode, ' + name, dev, async ({ p, G, f, ok, until, shot, text }) => {
      const N = '.net-mode ', pick = n => p.locator(N + 'button', { hasText: n }), at = async n => await pick(n).getAttribute('aria-pressed') === 'true', W = p.locator('#network'), lines = async () => (await W.locator('li').allInnerTexts()).map(t => t.replace(/\s*\n\s*/g, ': ')), posts = () => G.did.filter(d => d[0] === '/api/v1/network').length;
      const sw = n => p.locator('#mg-advanced [role="switch"]', { hasText: n }), is = async n => await sw(n).getAttribute('aria-checked') === 'true';
      await until('the mode is there', () => at('Connected')); await until('and the two switches in Advanced', async () => await is('Web access in Code') && await sw('Model recommendations').isVisible() && !(await is('Model recommendations')));
      G.net.downloads = ['Vela 8B']; G.net.runs = true; await pick('Offline first').click(); await until('a notice comes first', () => W.isVisible()); await wait(450);
      const l = await lines(); ok('it lists each change, from the switches as they are; what is off already isn\'t there', l.join('|') === 'Web search in Chat: On \u2192 Off|Web search in Code: On \u2192 Off|Web page reading in Code: On \u2192 Off|Automatic update checks: On \u2192 Off|Phone notifications: On \u2192 Unavailable|Model links: Available \u2192 Files only|Vela 8B: Running \u2192 Paused', l);
      ok('and that Code restarts, because it runs', /Code restarts to apply its settings/.test(await W.innerText())); ok('in the middle, with its two buttons, and the quiet one has the keyboard', await W.evaluate(d => { const r = d.getBoundingClientRect(); return Math.abs(r.left + r.width / 2 - innerWidth / 2) < 2 && Math.abs(r.top + r.height / 2 - innerHeight / 2) < 2 && document.activeElement.textContent === 'Go Back' && [...d.querySelectorAll('.sheet-row button')].map(b => b.textContent).join() === 'Go Back,Proceed'; })); await shot(`network-${name}`);
      await W.locator('button', { hasText: 'Go Back' }).click(); await until('back: nothing has changed', async () => !(await W.isVisible()) && await at('Connected') && !posts() && await is('Web access in Code'));
      await pick('Offline first').click(); await until('again', () => W.isVisible()); G.net.down = true; await W.locator('button', { hasText: 'Proceed' }).click(); await until('refused: it says so and stays open', async () => await p.locator('.say', { hasText: 'could not be saved' }).isVisible() && await W.isVisible() && await W.locator('button', { hasText: 'Proceed' }).isEnabled()); G.net.down = false;
      await W.locator('button', { hasText: 'Proceed' }).click(); await until('Proceed does it', async () => !(await W.isVisible()) && await at('Offline first') && !(await is('Web access in Code')) && posts() === 2); ok('and it is kept, and Code started again once', G.net.mode === 'offline' && !G.net.on.updates && G.net.restarts === 1, G.net.restarts);
      await until('notifications say why they are gone', async () => /Unavailable in Offline first/.test(await text('#mg-pings'))); await p.locator('#mg-models button', { hasText: 'Add a model' }).click(); await until('and models come from files only', async () => await p.locator('#add-model').isVisible() && !(await p.locator('#add-model .add-link').count())); await p.keyboard.press('Escape'); await wait(350);
      await sw('Web access in Code').click(); await until('one switch can still be turned on by itself', async () => G.net.on.code_web && G.net.on.code_pages && await is('Web access in Code')); await p.locator('#mg-advanced button', { hasText: 'Restart Code' }).click(); await until('and Code takes it over when you say so', async () => G.net.restarts === 2 && !(await p.locator('#mg-advanced button', { hasText: 'Restart Code' }).isVisible()));
      await pick('Connected').click(); await until('the way back', () => W.isVisible()); const b = await lines(); ok('brings back what was on, and only what is still off', b.join('|') === 'Web search in Chat: Off \u2192 On|Automatic update checks: Off \u2192 On|Phone notifications: Unavailable \u2192 On|Model links: Files only \u2192 Available|Vela 8B: Paused \u2192 Running', b);
      await W.locator('button', { hasText: 'Proceed' }).click(); await until('as it was', async () => await at('Connected') && G.net.on.updates && !G.net.on.picks && G.net.on.phone); G.net.mode = 'offline'; f.say('network'); await until('changed on another device: seen here too', () => at('Offline first'));
    }, { ...at, set: on() });
    await part('network mode, Offline first since setup', WIDE, async ({ p, until, ok }) => {
      await until('it is known', async () => await p.locator('.net-mode button', { hasText: 'Offline first' }).getAttribute('aria-pressed') === 'true'); await p.locator('.net-mode button', { hasText: 'Connected' }).click(); await until('the notice', () => p.locator('#network').isVisible()); ok('nothing is turned on, and it says where each setting is', /No setting is turned on: web search is in Chat/.test(await p.locator('#network').innerText()) && !/\u2192 On/.test(await p.locator('#network').innerText()));
    }, { ...at, set: on(G => { G.net.mode = 'offline'; for (const k in G.net.on) G.net.on[k] = false; }) });
    await part('network mode, another account', PHONE, async ({ p, until, ok }) => { await until('it sees the mode', () => p.locator('.net-mode').isVisible()); ok('and can\'t change it', await p.locator('.net-mode button:enabled').count() === 0); }, { ...at, set: on(G => { G.m.own = G.m.here = false; G.net.late = 400; }) });   // late: when the other parts have their answers
    await part('network mode, a computer without it', WIDE, async ({ p, until, ok }) => { await until('the page is there', () => p.locator('#mg-health').isVisible()); await wait(500); ok('has no such row', !(await p.locator('.net-mode').isVisible())); }, { ...at, set: on(G => { G.net.mode = null; }), broken: true });
  },
  async advanced() {
    for (const [name, dev] of SETS) await part('advanced, ' + name, dev, async ({ p, G, ok, until, shot, text, ctx }) => {
      const A = '#mg-advanced '; await until('every engine that is here', () => p.locator(A + '.eng').count().then(n => n === 3)); const t = await text(A); ok('its version, its folder, who made it', /Version b12939/.test(t) && /C:\\Northstar\\Engine\\llama\.cpp/.test(t) && /Powered by llama\.cpp/.test(t), t);
      ok('no version is made up', !/Version\s*(\n|$)/.test(await p.locator(A + '.eng').nth(1).innerText())); const a = p.locator(A + '.eng a').first(); ok('the link is a link out, and tells nobody where you came from', await a.getAttribute('href') === 'https://github.com/ggml-org/llama.cpp' && /noopener/.test(await a.getAttribute('rel')) && await a.getAttribute('target') === '_blank');
      await p.locator(A + '.eng button').first().click(); await until('its folder can be copied', async () => /Copied|Selected/.test(await p.locator(A + '.eng button').first().innerText())); await shot(`advanced-${name}`); ok('tidy', !(await tidy(p)).length, await tidy(p));
    }, { ...at, set: on() });
  },
};
run(PARTS);
