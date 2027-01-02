// Manage > Uninstall Northstar (desktop\web\manage-uninstall.js): the two lists in plain words, the box for the models, the second press,
// what the page says while the window on the computer goes on, and that a page that gets no answer any more says why.
//   node tests\manage_uninstall_e2e.js [part ...] [--shots]     parts: lists press window phone
const { part, go, wait, run, PHONE, WIDE } = require('./frame_e2e');
const NEW = (more = () => {}) => G => { G.manage = 'new'; const un = {}; G.later = un; more(G, un); };
const S = '#mg-uninstall';
async function open({ p, G }) { Object.assign(G.un, G.later); await go(p, 'manage'); await p.waitForSelector(`${S} .un-list li`); await p.locator(S).scrollIntoViewIfNeeded(); }
const items = (p, n) => p.locator(`${S} .un-list`).nth(n).locator('li').allInnerTexts();
const press = p => p.locator(`${S} .twice`).click();
const fits = async (p, ok) => { const w = await p.evaluate(s => [...document.querySelectorAll(s + ' *')].filter(e => e.checkVisibility() && !e.closest('svg') && !e.classList.contains('sr-only')).filter(e => { const r = e.getBoundingClientRect(); return r.right > innerWidth + 1 || r.left < -1; }).map(e => e.tagName + '.' + e.className), S); ok('nothing sticks out sideways', !w.length, w); };

const PARTS = {
  async lists() {
    await part('uninstall, lists', WIDE, async t => {
      const { p, G, ok, until, shot } = t; await open(t);
      ok('it is on the page, by its name', await p.locator(`${S} > h3`).innerText() === 'Uninstall Northstar');
      const ids = await p.evaluate(() => [...document.querySelectorAll('.mg-sec, .mg-sub')].map(s => s.id)); ok('the last thing on the page, in About Northstar', ids.at(-1) === 'mg-uninstall' && ids.at(-2) === 'mg-here', ids);
      ok('two headings', (await p.locator(`${S} .un > h3`).allInnerTexts()).join('|') === 'Removed|Kept on this PC', await p.locator(`${S} h3`).allInnerTexts());
      const all = await p.locator(S).innerText(); ok('no raw output of a script (review problem 159)', !/plan only|scheduled tasks|uninstall: plan|REMOVE|\.ps1/.test(all), all);
      ok('sizes where they are known', (await items(p, 0))[1].includes('18 GB'), await items(p, 0));
      ok('the models stay', (await items(p, 1)).some(x => x.startsWith('Your models')) && !(await items(p, 0)).some(x => x.startsWith('Your models')), await items(p, 1));
      ok('the box says what they take', /61 GB/.test(await p.locator(`${S} [role="checkbox"]`).innerText()) && await p.locator(`${S} [role="checkbox"]`).getAttribute('aria-checked') === 'false');
      await p.locator(`${S} [role="checkbox"]`).click(); await until('ticked: they are among what goes', async () => (await items(p, 0)).some(x => x.startsWith('Your models')) && !(await items(p, 1)).some(x => x.startsWith('Your models'))); await wait(300); await shot('uninstall-models');
      await p.locator(`${S} [role="checkbox"]`).click(); await until('and back', async () => (await items(p, 1)).some(x => x.startsWith('Your models')));
      const paths = await p.locator(`${S} .copy code`).allInnerTexts(); ok('the whole place of your files, and of what lies elsewhere', paths.join('|') === 'C:\\Northstar|D:\\My pictures\\Studio', paths);
      await p.click(`${S} >> text=Open my files`); await until('Open my files asks the computer', () => G.un.opened === 1); ok('nothing was started by any of it', !G.un.asked.length); await shot('uninstall'); await fits(p, ok);
    }, { set: NEW() });
    await part('uninstall, still counting', WIDE, async t => {
      const { p, G, ok, until } = t; await open(t); ok('the lists are there without sizes', (await items(p, 0)).length === 6 && !/GB|MB/.test((await items(p, 0)).join()), await items(p, 0));
      G.un.sizes = true; await until('and get them when they are counted', async () => /18 GB/.test((await items(p, 0)).join()));
    }, { set: NEW((G, un) => { un.sizes = false; }) });
  },
  async press() {
    await part('uninstall, two presses', WIDE, async t => {
      const { p, G, ok, until } = t; await open(t); ok('it says beforehand that Windows will ask', /Windows then asks for permission/.test(await p.locator(`${S} .un-act`).innerText()));
      ok('nothing has to be typed', !(await p.locator(`${S} input`).count()));
      await press(p); await until('one press only asks for another', async () => /Press again to uninstall/.test(await p.locator(`${S} .twice`).innerText())); ok('and starts nothing', !G.un.asked.length);
      await wait(4600); ok('left alone it forgets the first', !/Press again/.test(await p.locator(`${S} .twice`).innerText())); await press(p); ok('so one more is the first again', !G.un.asked.length);
      await press(p); await until('the second starts it, with the models kept', () => G.un.asked.length === 1 && G.un.asked[0].models === false);
      await until('first its window counts down, and can cancel it', async () => /starts in a few seconds unless it is canceled/.test(await p.locator(`${S} .un-says`).innerText())); G.un.set({ state: 'asking' });
      await until('it says where to look', async () => /Windows is asking for administrator permission/.test(await p.locator(`${S} .un-says`).innerText())); await until('the button waits meanwhile', () => p.locator(`${S} .twice`).isDisabled());
      G.un.set({ state: 'no' }); await until('No: nothing was changed', async () => /Nothing was changed/.test(await p.locator(`${S} .un-says`).innerText()) && await p.locator(`${S} .twice`).isEnabled());
      G.un.set(null); await wait(400); ok('and that stays readable once the window is closed', /Nothing was changed/.test(await p.locator(`${S} .un-says`).innerText()), await p.locator(`${S} .un-says`).innerText());
      await p.locator(`${S} [role="checkbox"]`).click(); await press(p); await press(p); await until('with the box ticked the models go too', () => G.un.asked.length === 2 && G.un.asked[1].models === true);
    }, { set: NEW() });
    await part('uninstall, no window', WIDE, async t => {
      const { p, ok, until, shot } = t; await open(t); await press(p); await press(p); await until('the way by hand (review problem 365)', async () => /Run as administrator/.test(await p.locator(`${S} .un-says`).innerText()));
      ok('with the line to copy, and that nothing happened yet', /uninstall\.ps1" -Yes/.test(await p.locator(`${S} .un-says code`).innerText()) && /Nothing has been removed yet/.test(await p.locator(`${S} .un-says`).innerText())); await wait(300); await shot('uninstall-by-hand'); await fits(p, ok);
    }, { set: NEW((G, un) => { un.started = false; }) });
    await part('uninstall, its files are missing', WIDE, async t => { await open(t); t.ok('no button that can\'t work', !(await t.p.locator(`${S} .twice`).isVisible()) && /install line/.test(await t.p.locator(`${S} .un-act`).innerText())); }, { set: NEW((G, un) => { un.can = false; }) });
  },
  // The window goes on, the page follows, and then nobody answers.
  async window() {
    await part('uninstall, how it goes', WIDE, async t => {
      const { p, G, f, ok, until, shot } = t; await open(t); await press(p); await press(p); await until('started', () => G.un.asked.length === 1);
      const parts = (...is) => ['Northstar and its AI engines stop', 'Your own things are put aside', 'The program, the engines and your settings'].map((text, i) => ({ key: 'k' + i, text, is: is[i] || '' }));
      G.un.set({ state: 'running', parts: parts('now') }); await until('it is being removed, and the window is named', async () => /Uninstalling\. Progress is shown in a separate window/.test(await p.locator(`${S} .un-says`).innerText()));
      const first = await p.locator(`${S} .un-done li`).first().elementHandle(); G.un.set({ state: 'running', parts: parts('done', 'done', 'now') });
      await until('the parts are ticked off', async () => await p.locator(`${S} .un-done [data-is="done"]`).count() === 2); ok('in the same lines', await first.evaluate(e => e.isConnected)); await wait(300); await shot('uninstall-goes');
      ok('this browser keeps no copy of the page', await p.evaluate(async () => (await navigator.serviceWorker.getRegistrations()).length + (await caches.keys()).length) === 0);
      G.gone = G.away = true; f.drop(); await until('nobody answers: that is right', async () => /Northstar no longer answers here/.test(await p.locator('.away').innerText()) && /That is right/.test(await p.locator('.away').innerText()), 25000);
      ok('not "start it again"', !/isn't running|Start it again/.test(await p.locator('.away').innerText())); await shot('uninstall-gone');
    }, { set: NEW() });
    await part('uninstall, opened while it goes', WIDE, async t => { await open(t); await t.until('a page that is opened meanwhile says so too', async () => /Uninstalling/.test(await t.p.locator(`${S} .un-says`).innerText())); }, { set: NEW((G, un) => { un.now = { state: 'running', parts: [] }; }) });
  },
  async phone() {
    await part('uninstall, iPhone', PHONE, async t => {
      const { p, G, ok, shot } = t; await open(t); ok('both lists are there', (await items(p, 0)).length === 6 && (await items(p, 1)).length === 5);
      ok('it says that it only works at the computer', /only on the PC that runs Northstar/.test(await p.locator(`${S} .un-act`).innerText())); ok('and offers no button, no box and no command', !(await p.locator(`${S} .twice, ${S} [role="checkbox"]`).count()) && !/powershell/i.test(await p.locator(S).innerText()) && !/Open my files/.test(await p.locator(S).innerText()));
      await wait(200); await shot('uninstall-phone'); await fits(p, ok); ok('nothing was asked of the computer', !G.un.asked.length && !G.un.opened);
    }, { set: G => { NEW()(G); G.m.here = false; } });
    await part('uninstall, a narrow window at the computer', { ...PHONE, isMobile: false, hasTouch: false }, async t => { await open(t); await fits(t.p, t.ok); const h = await t.p.locator(`${S} .twice`).evaluate(e => e.getBoundingClientRect().height); t.ok('the button is large enough for a thumb', h >= 44, h); await t.shot('uninstall-narrow'); }, { set: NEW() });
  },
};
run(PARTS);
