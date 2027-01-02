// Manage > Logs (desktop\web\manage-logs.js), wide and on a phone, against the made-up computer of tests\manage_fake\logs.js.
//   node tests\manage_logs_e2e.js [logs others] [--shots]. Its program: engine-room\src\manage\logs.rs, engine-room\tests\manage.rs.
const { part, go, wait, run, PHONE, WIDE } = require('./frame_e2e');
const L = '#mg-logs', at = (set, more = {}) => ({ at: '#settings', locale: 'en-US', look: { hints: false }, set: G => { G.manage = 'new'; if (set) set(G); }, ...more });
const btn = (p, name) => p.locator(`${L} button:visible`, { hasText: new RegExp(`^${name}$`) }).first(), again = async p => { await go(p, 'chat'); await go(p, 'manage'); };
const tidy = p => p.evaluate(() => { const own = document.querySelector('#own-manage'), w = own.clientWidth; return [own.scrollWidth > w && 'wider than the screen', ...[...own.querySelectorAll('#mg-logs *')].filter(e => e.checkVisibility() && e.getBoundingClientRect().right > w + 1).map(e => (e.className || e.tagName) + ' sticks out'), ...[...own.querySelectorAll('#mg-logs button')].filter(e => e.checkVisibility() && e.getBoundingClientRect().height < 32).map(e => e.innerText + ' is small')].filter(Boolean); });
const PARTS = {
  async logs() {
    for (const [name, dev] of [['wide', WIDE], ['phone', PHONE]]) await part('logs, ' + name, dev, async ({ p, G, ok, until, text, shot, ctx }) => {
      await until('two things went wrong', () => p.locator(`${L} .mrow`).count().then(n => n === 2)); const t = await text(L);
      ok('in plain words, with how often', /Song generation failed\. Out of VRAM\./.test(t) && /2 times/.test(t) && /last 7 days/.test(t), t); ok('the log\'s own lines only behind a press', !/OutOfMemoryError|gallery:/.test(t), t);
      const more = p.locator(`${L} .mrow button`).first(); await more.click(); await until('then they are there', async () => /task music_9 failed/.test(await text(L))); ok('and the button says so', await more.getAttribute('aria-expanded') === 'true' && await more.innerText() === 'Hide details');
      await more.click(); await until('and go again', async () => !/task music_9/.test(await text(L))); await more.click(); await wait(400); ok('tidy', !(await tidy(p)).length, await tidy(p));
      // For a bug report.
      if (ctx.grantPermissions) await ctx.grantPermissions(['clipboard-read', 'clipboard-write']).catch(() => {});
      await btn(p, 'Copy for a bug report').click(); await until('what was copied is shown', () => p.locator(`${L} textarea`).isVisible()); const said = await p.locator(`${L} textarea`).inputValue();
      ok('it says what, when, how often and with which Northstar', /^Northstar \S+ \(\w+\)/.test(said) && /Song generation failed/.test(said) && /\(2 times\)/.test(said) && /OutOfMemoryError/.test(said) && /\d{4}-\d\d-\d\d \d\d:\d\dZ/.test(said), said);
      ok('no name, folder or address of anybody', !/Ann|trip|example\.test|100\.64|D:\\|C:\\/.test(said) && /<a file>/.test(said), said); const clip = await p.evaluate(() => navigator.clipboard.readText()).catch(() => null); ok('and just that was copied', clip === null || clip.replace(/\r/g, '') === said, clip);
      ok('it says to read it first, and that nothing is sent', /review the text before posting/.test(await text(L)) && /sends nothing/.test(await text(L)) && !G.did.some(d => JSON.stringify(d).includes('OutOfMemory'))); await until('the button is itself again', async () => await btn(p, 'Copy for a bug report').count() === 1); await shot(`logs-${name}`);
      await wait(400); ok('still tidy', !(await tidy(p)).length, await tidy(p));
      // The folder.
      await btn(p, 'Open folder').click(); await until('the folder opens there', () => G.m.opened === 1); ok('and no path is in the way', !(await p.locator(`${L} .copy`).count()));
      G.m.window = false; await btn(p, 'Open folder').click(); await until('where no window can open: its path to copy', async () => /C:\\Northstar\\Engine\\logs/.test(await text(L))); ok('said without an error', !(await p.locator('.say').count())); await btn(p, 'Open folder').click(); await wait(300); ok('once is enough', await p.locator(`${L} .copy`).count() === 1);
      // Nothing wrong, and no answer.
      G.m.logs = { ...G.m.logs, items: [] }; await again(p); await until('a good week', async () => /No errors in the last 7 days/.test(await text(L)) && !(await p.locator(`${L} .mrow`).count())); ok('nothing to copy then', !(await btn(p, 'Copy for a bug report').count()) && await btn(p, 'Open folder').count() === 1);
      G.m.logs = { ...G.m.logs, unread: ['gateway.log'] }; await again(p); await until('a log that can\'t be read is no good week', async () => { const t = await text(L); return /can't be read completely \(gateway\.log\)/.test(t) && !/No errors/.test(t); });
    }, at());
    await part('no answer', WIDE, async ({ p, G, until }) => { await until('it says so', async () => /couldn't be read/.test(await p.locator(L).innerText())); G.m.logsDown = false; await btn(p, 'Try again').click(); await until('and goes on', () => p.locator(`${L} .mrow`).count().then(n => n === 2)); }, at(G => { G.m.logsDown = true; }));
  },
  async others() {
    await part('from your phone', PHONE, async ({ p, until, ok }) => { await until('you can read them', () => p.locator(`${L} .mrow`).count().then(n => n === 2)); ok('but open no folder there', !(await btn(p, 'Open folder').count()) && await btn(p, 'Copy for a bug report').count() === 1); }, at(G => { G.m.here = false; }));
    await part('another account', PHONE, async ({ p, until, ok, G }) => { await until('the page is there', () => p.locator('#mg-here .mrow').count()); ok('has no Logs, and doesn\'t ask', !(await p.locator(L).isVisible()) && !(await p.locator('.mg-index [data-k="logs"]').isVisible()) && !G.m.asked); }, at(G => { G.m.here = G.m.own = false; }));
  },
};
run(PARTS);
