// Setup in the new look (desktop\web\setup-new.js), wide and on a phone, against the made-up computer of tests\frame_fake.js and
// tests\manage_fake.js: every screen with its real part of Settings, in both network modes, stopped and gone on, in less motion.
//   node tests\setup_new_e2e.js [part ...] [--shots]     parts: way offline again back away calm
const { part, wait, run, PHONE, WIDE } = require('./frame_e2e');
const SIZES = [['wide', WIDE], ['phone', PHONE]];
const fresh = G => { G.manage = G.setup = 'new'; G.ui = { setup: true }; for (const p of G.m.parts) Object.assign(p, { in: false, keep: null, get: p.key === 'music' ? 9e10 : 1e9, model: p.model === 'none' ? 'none' : 'needs' }); G.m.icons.asked = false; };   // a computer where no feature is yet
const at = (name, dev, fn, set = () => {}, more = {}) => part(name, dev, async t => {
  const S = t.p.locator('#setup'), screen = () => t.p.evaluate(() => { const p = document.querySelector('.su-page'); return p ? p.dataset.screen || 'none' : ''; }), next = S.locator('.su-foot .main'), says = () => S.locator('.su-sum').innerText();
  // Nothing sticks out sideways, no words are cut, what you press is big enough, and Back and Next are always in sight.
  const fits = async n => { await wait(700); t.ok(`${n}: it fits, and Back and Next are in sight`, ...await t.p.evaluate(() => { const b = document.querySelector('#setup'), m = b.querySelector('.su-mid'), seen = e => e.checkVisibility() && e.getBoundingClientRect().width > 0, bad = [];
    if (m.scrollWidth > m.clientWidth + 1) bad.push('wider than the window'); for (const e of b.querySelectorAll('button, input:not(.sr-only):not([type="color"])')) if (seen(e)) { const r = e.getBoundingClientRect(), a = getComputedStyle(e, '::after'), h = Math.max(r.height, a.content !== 'none' ? parseFloat(a.height) || 0 : 0); if (h < (innerWidth < 641 ? 43.5 : 35.5)) bad.push([e.textContent.slice(0, 30), h]); }
    for (const e of b.querySelectorAll('.su-foot .btn')) { const r = e.getBoundingClientRect(); if (seen(e) && (r.bottom > innerHeight + 1 || r.right > innerWidth + 1 || r.left < -1)) bad.push(['out of sight', e.textContent]); } return [!bad.length, bad]; })); };
  await t.until('setup stands there', async () => await screen() !== '' && await screen() !== 'none', 15000);
  await fn({ ...t, S, screen, next, says, fits, posted: w => t.G.did.filter(d => d[0].endsWith(w)).map(d => d[1]), on: async to => { await next.click(); await t.until(`Next opens ${to}`, async () => await screen() === to && !(await S.locator('.looking').count()), 8000); } });
}, { set: G => { fresh(G); set(G); }, locale: 'en-US', ...more });

const PARTS = {
  // From the first screen to Chat, Connected.
  async way() {
    for (const [sz, dev] of SIZES) await at('all of it, ' + sz, dev, async ({ p, S, G, f, screen, next, says, fits, ok, until, on, posted, shot, old }) => {
      ok('it begins with the color, purple is chosen, and the frame is out of sight', await screen() === 'color' && await S.locator('.hue').first().getAttribute('aria-checked') === 'true' && !(await p.locator('#sections').isVisible())); await fits('color'); await shot(sz + '-setup-color');
      ok('a color of your own is the last one', await S.locator('.hue').last().evaluate(e => e.classList.contains('custom'))); ok('no Back on the first', !(await S.locator('.su-foot .quiet').isVisible()));
      await S.locator('.hue').nth(5).click(); await until('the color is kept', () => posted('/gw/setup').some(b => b.accent)); await on('mode');
      ok('no network mode is chosen for you', await S.locator('[aria-checked="true"]').count() === 0 && await next.isDisabled()); await fits('mode');
      await S.locator('[data-mode="connected"]').click(); ok('then Next is ready', await next.isEnabled()); await shot(sz + '-setup-mode'); await on('features');
      ok('the choice is sent once, as setup\'s', JSON.stringify(posted('/api/v1/network')) === '[{"mode":"connected","first":true}]', posted('/api/v1/network'));
      await until('every feature has its label, and Chat is ticked', async () => await S.locator('.feat').count() >= 5 && await S.locator('.feat-tick[aria-checked="true"]').count() === 1); ok('Next says how much it downloads', /Next, download 1(\.0)? GB/.test(await next.innerText()), await next.innerText());
      ok('nothing has been asked for yet', posted('/parts').length === 0); await S.locator('[data-key="music"] .feat-tick').click(); await until('what doesn\'t fit on the disk is said, and Next waits', async () => /Insufficient disk space/.test(await says()) && await next.isDisabled()); await S.locator('[data-key="music"] .feat-tick').click();
      await S.locator('[data-key="image"] .feat-tick').click(); await S.locator('[data-key="voice"] .feat-tick').click(); await fits('features'); await shot(sz + '-setup-features'); await on('models');
      ok('only now they are added, in order', posted('/parts').map(b => b.do + ' ' + b.key).join() === 'add llm,add image,add voice', posted('/parts')); ok('a tab for each kind of model', (await S.locator('.su-tab').evaluateAll(l => l.map(b => b.firstChild.textContent))).join() === 'Chat,Image,Video,Voice');
      await until('models that fit are suggested', () => S.locator('.offer').count().then(n => n >= 2), 8000); await fits('models'); await shot(sz + '-setup-models');
      await S.locator('.offer [data-get]').first().click(); await until('a press starts one download', () => G.did.filter(d => /download/.test(d[0])).length > 0); await wait(300); ok('its tab says so, and no notice covers the screen', await p.locator('.say').count() === 0 && /Downloading/.test(await S.locator('.su-tab').first().innerText()), await S.locator('.su-tab').first().innerText());
      await S.locator('.su-tab', { hasText: 'Voice' }).click(); ok('Voice says that its engine comes first', /once Voice is installed/.test(await S.locator('.su-find').innerText())); G.m.part('voice', null); await until('and opens by itself when that is there', async () => !/once Voice is installed/.test(await S.locator('.su-find').innerText()), 5000);
      await on('remote'); await until('the real steps of the remote connection', () => S.locator('.rm-steps li, .rm-pair').count()); await fits('remote'); await shot(sz + '-setup-remote'); await on('safe');
      await until('the recovery code and the lock', async () => await S.locator('text=Create recovery code').isVisible() && await S.locator('.choice-row').count() === 1); ok('without a code it says so, and doesn\'t hold you up', /No recovery code yet/.test(await says()) && await next.isEnabled() && await next.innerText() === 'Finish'); await fits('safe'); await shot(sz + '-setup-safe');
      await S.locator('text=Create recovery code').click(); await until('a code', () => S.locator('.sf-code b').count().then(n => n > 4)); await fits('the code'); await next.click();
      await until('it says welcome', async () => /Welcome to Northstar/.test(await S.innerText())); ok('where the progress is, it says', /Progress is shown in Activity/.test(await S.innerText())); await shot(sz + '-setup-welcome'); await until('then the frame, in Chat', async () => await p.locator('#setup').count() === 0 && await p.locator('#sections').isVisible() && await p.evaluate(() => document.body.dataset.at) === 'chat', 9000);
      ok('that it was begun was told at its first screen, that it is over once, at the end', posted('/gw/setup').map(b => b.done).filter(d => d !== undefined).join() === 'false,true', posted('/gw/setup'));
      // What setup asked for is being installed: Activity shows it, and no bar comes into the page for it.
      await until('the model that was picked is what the ring shows first', async () => /Download under way/.test(await p.locator('#actBtn').getAttribute('aria-label'))); G.down = []; f.say('downloads');
      G.m.part('image', { state: 'running', text: 'downloading it', done: 1.5 * 2 ** 30, total: 3 * 2 ** 30 }); const act = p.locator('#activity'), name = () => p.locator('#actBtn').getAttribute('aria-label'); await until('the ring tells how far it is', async () => /Installing Image and video, 50 percent/.test(await name())); await p.click('#actBtn');
      await until('Activity lists it, with how much is here', async () => /Features[\s\S]*Image and video[\s\S]*Downloading it, 1\.5 GB of 3\.0 GB/.test(await act.innerText())); await wait(400); await shot(sz + '-activity-installing');
      ok('and there is no separate bar, in the frame or in the page inside', await p.locator('#instBar').count() === 0 && !(await old().locator('#instBar').isVisible())); await p.keyboard.press('Escape'); ok('and the icons are made only then, both ticked', JSON.stringify(posted('/gw/shortcuts')) === '[{"desktop":true,"start":true}]', posted('/gw/shortcuts')); await wait(600); ok('the code is nowhere in the page', await p.evaluate(() => !document.querySelector('.sf-code'))); ok('today\'s setup never opened', await old().locator('#welcome').isHidden()); await shot(sz + '-setup-after');
    });
  },
  async offline() {
    await at('Offline first', WIDE, async ({ S, G, next, says, ok, until, on, posted, shot }) => {
      await on('mode'); await S.locator('[data-mode="offline"]').click(); await on('features'); await until('features', () => S.locator('.feat').count()); await on('models');
      ok('nothing is suggested, and nothing was searched', await S.locator('.offer').count() === 0 && !G.did.some(d => /fit|picker/.test(d[0]))); ok('a model file is needed, and it says so', await next.isDisabled() && /model file is required/.test(await says())); await shot('wide-setup-offline');
      await S.locator('text=Choose').last().click(); await until('bring your own, from a file only', async () => await S.page().locator('#add-model').isVisible() && !(await S.page().locator('#add-model input[type="url"]').count())); await S.page().keyboard.press('Escape');
      G.m.parts.find(p => p.key === 'llm').model = 'has'; G.m.part('llm', null); await until('one is there: it goes on', () => next.isEnabled(), 6000); await on('safe'); ok('the remote connection isn\'t offered', posted('/remote').length === 0);
    });
  },
  // Closed in the middle: it opens on the same screen.
  async again() {
    await at('stopped and gone on', WIDE, async ({ p, S, screen, ok, until, on }) => {
      await on('mode'); await S.locator('[data-mode="connected"]').click(); await on('features'); await until('features', () => S.locator('.feat').count()); await on('models'); await p.reload(); await until('the same screen, with its tab: only Chat was ticked', async () => await screen() === 'models' && await S.locator('.su-tab').count() === 1, 15000); ok('Back leads to the features', await S.locator('.su-foot .quiet').isVisible());
      await S.locator('.su-foot .quiet').click(); await until('which are on their way', async () => await screen() === 'features' && await S.locator('.feat').count() > 0);
    });
  },
  async back() {
    await at('Back, the keyboard, and a computer that refuses', WIDE, async ({ p, S, G, screen, next, ok, until, on }) => {
      await S.locator('text=Import from another PC').click(); await until('the import of Settings', async () => await screen() === 'import' && await S.locator('text=Select file').isVisible()); ok('without the export', !(await S.locator('text=Generate a password').count())); await S.locator('.su-foot .quiet').click(); await until('Back', async () => await screen() === 'color'); await on('import'); await on('mode');
      await S.locator('[data-mode="connected"]').focus(); await p.keyboard.press('ArrowRight'); ok('the arrow keys choose', await S.locator('[data-mode="offline"]').getAttribute('aria-checked') === 'true'); G.net.down = true; await next.click(); await until('a refusal is said, and you stay', async () => await p.locator('.say.error').count() === 1 && await screen() === 'mode' && await next.isEnabled()); G.net.down = false; await on('features');
      ok('the heading has the keyboard after a change', await p.evaluate(() => document.activeElement.tagName === 'H1'));
    });
  },
  async away() {
    await at('from another device', PHONE, async ({ S, ok, fits, shot }) => { ok('it says where to finish', /Finish it on the PC that runs Northstar/.test(await S.innerText())); await shot('phone-setup-elsewhere'); }, G => { G.m.here = false; });
  },
  async calm() {
    for (const m of ['calm', 'off']) await at('motion ' + m, WIDE, async ({ p, S, screen, ok, until, on }) => {
      await on('mode'); ok('nothing moves sideways', await p.evaluate(() => !document.getAnimations().some(a => a.effect && a.effect.getKeyframes().some(k => /translate/.test(k.transform || ''))))); await S.locator('[data-mode="connected"]').click(); await on('features');
    }, () => {}, { look: { motion: m } });
  },
};
module.exports = { PARTS };
if (require.main === module) run(PARTS);
