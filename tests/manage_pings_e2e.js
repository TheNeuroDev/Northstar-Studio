// Manage > Notifications on your phone (desktop\web\manage-pings.js), wide and on a phone, against the made-up computer of tests\manage_fake\.
// The browser's own part (permission, signing up) is made up here; what the phone does with a notification is in push_worker_test.js.
//     node tests\manage_pings_e2e.js [part ...] [--shots]     parts: phone steps trial far
const { part, wait, run, PHONE, WIDE } = require('./frame_e2e');
// o.may: what the person answers. o.home: opened from the Home Screen. A sign-up stays over a reload.
const browser = o => {
  let L = {}; try { L = localStorage; } catch {} const URL_ = 'https://web.push.apple.com/made-up'; let may = L.may || 'default'; window.PushManager = window.PushManager || class {};
  const sub = () => L.sub ? { endpoint: URL_, toJSON: () => ({ endpoint: URL_, keys: { p256dh: 'made-up-key', auth: 'made-up-secret' } }), unsubscribe: async () => { delete L.sub; return true; } } : null;
  window.Notification = class { static get permission() { return may; } static async requestPermission() { window.asked = (window.asked || 0) + 1; return L.may = may = o.may; } };
  PushManager.prototype.getSubscription = async () => sub(); PushManager.prototype.subscribe = async x => { window.signed = { all: x.userVisibleOnly, key: x.applicationServerKey.length }; L.sub = 1; return sub(); };
  if (o.home) Object.defineProperty(navigator, 'standalone', { value: true });
};
const at = (name, dev, o, fn, set) => part(name, dev, async t => {
  const P = t.p.locator('#mg-pings'), again = async () => { await t.p.reload(); await t.p.waitForSelector('#splash.done', { state: 'attached' }); await t.p.waitForSelector('#mg-pings', { state: 'attached' }); };
  await t.ctx.addInitScript(browser, { may: 'granted', home: false, ...o }); await again();
  const fits = async n => t.ok(`${n}: nothing sticks out, and what you press is big enough`, ...await t.p.evaluate(() => { const s = document.querySelector('#mg-pings'), w = document.querySelector('#own-manage'), small = [...s.querySelectorAll('button, a, select, input')].filter(b => b.checkVisibility()).map(b => { const r = b.getBoundingClientRect(); return [b.textContent.slice(0, 30) || b.type, Math.round(r.width), Math.round(r.height + (b.classList.contains('small') ? 12 : 0))]; }).filter(b => b[1] < 43 || b[2] < 43); return [!small.length && w.scrollWidth <= w.clientWidth + 1 && s.scrollWidth <= s.clientWidth + 1, { small, wide: [w.scrollWidth, w.clientWidth] }]; }));
  await fn({ ...t, P, again, fits, did: () => t.G.did.filter(d => d[0].endsWith('/pings')).map(d => d[1]), press: n => P.locator('button:visible', { hasText: n }).first().click(), says: async re => re.test(await P.innerText()) });
}, { at: '#manage', locale: 'en-US', set: G => { G.manage = 'new'; set?.(G); } });
const SIZES = [['wide', WIDE], ['phone', PHONE]];
const PARTS = {
  async phone() {
    await at('on the phone', PHONE, { home: true }, async ({ p, f, G, P, ok, until, fits, shot, did, press, says, again }) => {
      await until('one button to begin', () => P.locator('button', { hasText: 'Turn on for this iPhone' }).isVisible()); ok('who carries it, and that they can\'t read it', await says(/Apple brings it to an iPhone, Google to an Android phone\. .*can't read it/)); ok('nothing is asked before you press', !(await p.evaluate(() => window.asked))); await P.scrollIntoViewIfNeeded(); await fits('before'); await shot('pings-before');
      await press('Turn on for this iPhone'); await until('it is on', () => says(/This iPhone gets notifications/)); const on = did().find(d => d.do === 'on'); ok('the device is signed up with its own keys', on.endpoint.startsWith('https://web.push.apple.com/') && on.p256dh === 'made-up-key' && on.auth === 'made-up-secret' && on.name === 'iPhone', on); ok('for what Northstar signs, and always shown', await p.evaluate(() => signed.all === true && signed.key === 65));
      await until('it is in the list', async () => /This iPhone/.test(await P.locator('.mrow').first().innerText())); await until('with what you hear about', () => says(/What you hear about/)); await fits('on'); await shot('pings-on');
      await press('Send a test'); await until('a test is on its way', () => says(/on its way through Apple/)); G.pingsGo('arrives'); await until('and arrives', () => says(/The test arrived after 2 seconds/)); await press('Send a test'); await until('another one is on its way', () => says(/on its way through Apple/)); G.pingsGo('fails'); await until('or says why not', () => says(/The test wasn't sent\. Apple's service was too busy/));
      // The settings of today's pings: one set for both.
      const sw = n => P.locator('.switch-row', { hasText: n }), notify = () => G.did.filter(d => d[0] === '/gw/notify').map(d => d[1]); ok('no names unless you want them', await sw('Include details').getAttribute('aria-checked') === 'false'); await sw('Code finishes').click(); await until('a kind can be switched off', async () => notify().some(d => d.types && d.types.codeDone === false));
      ok('what needs ntfy says so', /Only while the pings through ntfy are on/.test(await sw('The Code agent').innerText())); await sw('Quiet hours').click(); await until('quiet hours have times', () => P.locator('input[type="time"]').first().isVisible()); await P.locator('input[type="time"]').first().fill('23:15'); await P.locator('input[type="time"]').first().blur(); await until('which are kept', async () => notify().some(d => d.quiet && d.quiet.from === '23:15')); await wait(300); await fits('the settings');
      await sw('Quiet hours').click(); await until('and go again', async () => !(await P.locator('input[type="time"]').count()));
      // The page is in front: it says so when it is asked, once.
      const front = () => did().filter(d => d.do === 'front').length; G.pingsGo('asks'); await until('in front it says that this device needs none', async () => front() === 1); G.pingsGo('arrives'); await wait(300); ok('once', front() === 1);
      await again(); await until('it is still on after a reload', () => says(/This iPhone gets notifications/));
      // The old look on this device: the helper stays, or no notification would come any more.
      await p.evaluate(() => fetch('/api/v1/frame', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: '{"use":"old"}' })); await p.goto(f.url + '/'); await until('the old look opens', () => p.locator('#top').isVisible(), 15000); await wait(500); ok('and what brings the notifications is still there', await p.evaluate(async () => (await navigator.serviceWorker.getRegistrations()).length) === 1);
    }, G => { G.m.here = false; });
    await at('turned off again', PHONE, { home: true }, async ({ p, G, P, until, did, press, says }) => {
      await press('Turn on for this iPhone'); await until('it is on', () => says(/This iPhone gets/)); await press('Turn off'); await until('it asks once more', () => P.locator('button', { hasText: 'Press again to turn off' }).isVisible()); await press('Press again'); await until('it is off, here and there', async () => did().some(d => d.do === 'off') && !(await p.evaluate(() => localStorage.sub)) && !(await P.locator('.mrow').count()));
      await until('and can be turned on again', () => P.locator('button', { hasText: 'Turn on for this iPhone' }).isVisible());
    }, G => { G.m.here = false; });
    await at('a no', PHONE, { home: true, may: 'denied' }, async ({ until, ok, did, press, says }) => { await press('Turn on for this iPhone'); await until('says where to change it', () => says(/In its settings, open Notifications, then Northstar/)); ok('and nothing is signed up', !did().some(d => d.do === 'on')); }, G => { G.m.here = false; });
  },
  async steps() {
    for (const [sz, dev] of SIZES) await at('at the computer, ' + sz, dev, {}, async ({ p, G, P, ok, until, fits, shot, says, again }) => {
      await until('the steps for the phone, with the address', () => says(/On your iPhone, open https:\/\/test-pc\.example\.ts\.net\/ in Safari/)); ok('to the Home Screen first', await says(/Add to Home Screen/)); ok('no button here', !(await P.locator('button', { hasText: /^Turn on/ }).count())); ok('it comes after Remote connection', await p.evaluate(() => { const l = [...document.querySelectorAll('.mg-sec')].map(s => s.id); return l.indexOf('mg-pings') === l.indexOf('mg-remote') + 1; })); await P.scrollIntoViewIfNeeded(); await fits('the steps'); await shot('pings-steps-' + sz);
      G.pings.address = ''; await again(); await until('without a remote connection that comes first', () => says(/First turn on\s+Remote connection/)); await P.locator('button', { hasText: 'Remote connection' }).click(); await until('one press away', () => p.evaluate(() => document.activeElement.id === 'mg-remote-h'));
    });
    await at('in Safari', PHONE, {}, async ({ P, ok, until, says }) => { await until('it says how to get to the Home Screen', () => says(/allows this only from the Home Screen/)); ok('and has no button that can\'t work', !(await P.locator('button:visible', { hasText: /^Turn on/ }).count())); }, G => { G.m.here = false; });
  },
  async trial() {
    for (const [sz, dev] of SIZES) await at('the trial, ' + sz, dev, {}, async ({ P, G, ok, until, fits, shot, did, press, says }) => {
      await until('it can be started', () => P.locator('button', { hasText: 'Start the three-day trial' }).isVisible()); ok('and says what it is', await says(/50 small ones over three days, none in your quiet hours/)); ok('with two devices you choose', await P.locator('select').isVisible()); await P.locator('select').selectOption('aaaaaaaaaaaa');
      await press('Start the three-day trial'); await until('it goes', async () => did().some(d => d.do === 'trial' && d.id === 'aaaaaaaaaaaa') && await says(/The first one is on its way/)); G.pingsGo('some'); await until('how it stands', () => says(/37 of 38 arrived so far, the slowest after 4 seconds\./)); ok('and which one is missing', await says(/Not arrived: number 12/)); await P.locator('.pn-says').scrollIntoViewIfNeeded(); await wait(300); await fits('under way'); await shot('pings-trial-' + sz);
      G.pingsGo('missing'); await until('a plain result', () => says(/3 did not arrive: ntfy stays\./)); ok('with the reason where there is one', await says(/number 40 \(.*too busy to take it\)/)); await wait(300); await fits('the result'); await press('Start it again'); await until('again', () => says(/The first one is on its way/)); G.pingsGo('all'); await until('or all of them', () => says(/All 50 arrived\./));
      await press('Start it again'); await until('once more', () => P.locator('button', { hasText: 'Stop the trial' }).isVisible()); await press('Stop the trial'); await press('Press again to stop'); await until('it can be stopped', async () => did().some(d => d.do === 'stop') && await says(/You stopped the trial/));
    }, G => { G.pings.devices = [G.device({}), G.device({ id: 'bbbbbbbbbbbb', name: 'iPad' })]; });
  },
  async far() { await at('another account', PHONE, {}, async ({ P, ok }) => { await wait(600); ok('sees none of it', !(await P.isVisible())); }, G => { G.m.own = false; G.m.here = false; }); },
};
run(PARTS);
