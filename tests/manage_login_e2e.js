// Manage > Sign-in (desktop\web\manage-login.js), wide and on a phone, against the made-up computer of tests\manage_fake\login.js, with the
// browser's own made-up security key. The program itself: engine-room\tests\login.rs. The page before you are in: tests\login_page_test.js.
//   node tests\manage_login_e2e.js [part ...] [--shots]     parts: on keys devices code after files phone lock far
const { part, wait, run, PHONE, WIDE } = require('./frame_e2e');
const SIZES = [['wide', WIDE], ['phone', PHONE]], WORD = 'seven blue herons';
const DEVICE = (id, more = {}) => ({ id, name: 'iPhone, Safari', where: 'Over Tailscale', how: 'password', made: Date.now() - 9e8, used: Date.now() - 864e5, this: false, ...more });
const at = (name, dev, fn, host) => part(name, dev, async t => {
  if (host) await t.p.goto(t.f.url.replace('127.0.0.1', host) + '/#settings');   // a passkey needs a name
  const S = t.p.locator('#mg-login'), box = t.p.locator('#signin'); await t.p.waitForSelector('#mg-login .choice-row button'); await S.scrollIntoViewIfNeeded();
  // A made-up security key: it says yes to every question.
  const cdp = await t.ctx.newCDPSession(t.p); await cdp.send('WebAuthn.enable'); await cdp.send('WebAuthn.addVirtualAuthenticator', { options: { protocol: 'ctap2', transport: 'internal', hasResidentKey: true, hasUserVerification: true, isUserVerified: true } });
  const pick = k => S.locator(`.choice-row [data-k="${k}"]`), pressed = k => pick(k).getAttribute('aria-pressed').then(v => v === 'true');
  const fits = async n => { await t.in(); await t.stands('#signin'); t.ok(`${n}: nothing sticks out, and what you press is big enough`, ...await t.p.evaluate(() => { const l = [document.querySelector('#mg-login'), document.querySelector('#signin[open]')].filter(Boolean), small = l.flatMap(s => [...s.querySelectorAll('button, input:not(.sr-only)')]).filter(b => b.checkVisibility()).map(b => { const r = b.getBoundingClientRect(); return [b.textContent.slice(0, 30) || b.type, Math.round(r.width), Math.round(r.height + (b.classList.contains('small') ? 12 : 0))]; }).filter(b => b[1] < 43 || b[2] < 43); return [!small.length && l.every(s => s.scrollWidth <= s.clientWidth + 1), small]; })); };
  await fn({ ...t, S, box, pick, pressed, fits, L: t.G.login, posted: w => t.G.did.filter(d => d[0].endsWith('/login/' + w)).map(d => d[1]) });
}, { at: '#settings', locale: 'en-US', set: G => { G.manage = 'new'; } });
const PARTS = {
  async on() {
    for (const [sz, dev] of SIZES) await at('turning it on, ' + sz, dev, async ({ p, S, box, L, ok, until, pick, pressed, fits, posted, shot }) => {
      ok('it is off, and says what that means', await pressed('none') && /App lock is off|can open Northstar/.test(await S.innerText()) && !(await S.locator('text=Lock now').count())); await fits('off'); await shot('login-off');
      await pick('password').click(); await box.waitFor(); await fits('a password'); ok('nothing asks for an old one', await box.locator('[autocomplete="current-password"]').count() === 0 && await box.locator('[autocomplete="new-password"]').count() === 1);
      await box.locator('input[type="password"]').fill('short'); await box.locator('text=Turn on').click(); await until('too short: it says so, and nothing is sent', async () => /at least 8/.test(await box.innerText()) && !posted('password').length);
      await box.locator('input[type="password"]').fill(WORD); await box.locator('text=Turn on').click(); await until('it is on', () => pressed('password')); ok('sent once', posted('password').length === 1 && L.word === WORD);
      await until('this browser is in the list, and can\'t sign itself out there', async () => /Windows, Edge/.test(await S.innerText()) && !(await S.locator('text=/^Sign out$/').count())); await wait(300); await fits('on'); await shot('login-on');
      await pick('none').click(); await box.waitFor(); await box.locator('input[type="password"]').fill('something else'); await box.locator('text=Turn off >> nth=-1').click(); await until('off asks for the password, and a wrong one changes nothing', async () => /isn't right/.test(await box.innerText()) && L.on);
      await p.keyboard.press('Escape'); await until('Esc: it stays on', async () => await pressed('password') && !(await box.isVisible()));
      await pick('none').click(); await box.locator('input[type="password"]').fill(WORD); await box.locator('text=Turn off >> nth=-1').click(); await until('the right one turns it off', () => pressed('none')); await until('and the rest is gone', async () => !(await S.locator('text=Lock now').count()));
    });
  },
  async keys() {
    await at('passkeys', WIDE, async ({ S, box, L, ok, until, pick, pressed, posted, shot }) => {
      await pick('passkey').click(); await box.waitFor(); ok('a password comes first', /A password is required first/.test(await box.innerText()));
      await box.locator('input[type="password"]').fill(WORD); await box.locator('text=Turn on').click(); await until('then the passkey, with the password as a proof', async () => await box.locator('text=Register passkey').isVisible());
      await box.locator('input[type="password"]').fill(WORD); await box.locator('text=Register passkey').click(); await until('it is there', async () => await pressed('passkey') && L.keys.length === 1); await wait(300); await shot('login-passkey');
      const a = posted('add')[0]; ok('what the browser said is passed on whole', a.passkey.id && a.passkey.client && a.passkey.attestation && JSON.parse(Buffer.from(a.passkey.client, 'base64url')).type === 'webauthn.create', a);
      await until('one per address, so no more is offered here', async () => !(await S.locator('text=Add a passkey for this address').isVisible()));   // it fades
      await S.locator('text=Change').click(); await box.locator('[autocomplete="new-password"]').fill('another sentence'); await box.locator('text=Confirm with a passkey').click(); await until('the passkey proves it is you', () => L.word === 'another sentence'); ok('with a signature', !!posted('password').at(-1).proof.passkey.signature);
      await S.locator('text=/^Remove$/').click(); await box.locator('text=Use a passkey').click(); await until('removed', async () => await pressed('password') && !L.keys.length);
    }, 'localhost');
    await at('at a number', WIDE, async ({ S, L, until, pick }) => { L.address = { name: null, open: 'http://localhost:1240' }; L.recovery = 'checked'; await S.page().reload(); await S.page().waitForSelector('#mg-login .choice-row button'); await pick('passkey').click(); await until('it says where to go', async () => /http:\/\/localhost:1240/.test(await S.innerText())); });
  },
  async devices() {
    for (const [sz, dev] of SIZES) await at('devices, ' + sz, dev, async ({ p, f, S, box, L, ok, until, fits, posted }) => {
      Object.assign(L, { on: true, word: WORD, devices: [DEVICE('aaaa000011112222', { name: 'Windows, Edge', this: true }), DEVICE('bbbb000011112222'), DEVICE('cccc000011112222', { name: 'iPad, Safari' })] }); await p.reload(); await until('all three', () => S.locator('text=iPad, Safari').isVisible()); await fits('devices');
      const out = S.locator('[aria-label="Sign out iPad, Safari"]'), send = async w => { await box.locator('input[type="password"]').fill(w); await box.locator('button', { hasText: 'Sign out' }).click(); };
      await out.click(); await box.waitFor(); ok('it says which one', /iPad, Safari/.test(await box.innerText())); await fits('signing one out'); await send('something else'); await until('not without a proof', async () => /isn't right/.test(await box.innerText()) && L.devices.length === 3); await p.keyboard.press('Escape'); await until('called off: it is still there', async () => !(await box.isVisible()) && await out.isVisible());
      await out.click(); await send(WORD); await until('one is signed out, the others stay', async () => !(await S.locator('text=iPad, Safari').count()) && await S.locator('text=iPhone, Safari').isVisible()); ok('that one', posted('device').at(-1).id === 'cccc000011112222'); ok('how the phone gets its own passkey', /once with the password/.test(await S.innerText()));
      await p.route('**/login?to=*', async r => { await wait(400); await r.fulfill({ contentType: 'text/html', body: '<title>in</title>' }).catch(() => {}); });   // not at once, as from a phone: nothing may call the way there off
      await S.getByRole('button', { name: 'Sign out all devices' }).click(); await box.waitFor(); await p.keyboard.press('Escape'); await until('all of them: it asks first', async () => !(await box.isVisible()) && !L.locked && !posted('lock').length); await S.getByRole('button', { name: 'Lock now' }).click(); await until('Lock now leads to the sign-in page, and back here', () => p.url().endsWith('/login?to=%2F%23settings') && L.locked === 'this' && posted('lock').length === 1);
      await p.goto(f.url + '/#settings'); await until('back in Settings', () => S.getByRole('button', { name: 'Sign out all devices' }).isVisible(), 25000); await S.getByRole('button', { name: 'Sign out all devices' }).click(); await box.waitFor(); await send(WORD); await until('with the password all are out, this browser too', () => L.locked === 'all' && p.url().endsWith('/login?to=%2F%23settings'));
    });
  },
  async code() {
    for (const [sz, dev] of SIZES) await at('a code for a new device, ' + sz, dev, async ({ p, S, box, L, ok, until, fits, posted, shot }) => {
      Object.assign(L, { on: true, word: WORD, devices: [DEVICE('aaaa000011112222', { name: 'Windows, Edge', this: true })] }); await p.reload(); const press = () => S.locator('text=/^Add a device$/').click(), prove = async w => { await box.locator('input[type="password"]').fill(w); await box.locator('text=Show the code').click(); };
      await press(); await box.waitFor(); await prove('something else'); await until('not without a proof', async () => /isn't right/.test(await box.innerText()) && !L.invite); await prove(WORD); await until('the code is there', async () => /K7QF/.test(await box.innerText()) && /2MHX/.test(await box.innerText())); await wait(300); await fits('the code'); await shot('login-code');
      ok('and nowhere else on the page', !/K7QF/.test(await S.innerText())); L.invite = null; L.devices.push(DEVICE('dddd000011112222', { name: 'iPhone, Chrome', how: 'code' })); await until('the new device came in: it says so, and the code goes', async () => /iPhone, Chrome signed in/.test(await box.innerText()) && !/K7QF/.test(await box.innerText())); await p.keyboard.press('Escape'); await until('it is in the list', () => S.locator('text=iPhone, Chrome').isVisible());
      await press(); await prove(WORD); await until('a new one', async () => /K7QF/.test(await box.innerText())); L.invite = null; await until('used up or too late: it says so, with a way to another', async () => /Code expired/.test(await box.innerText()) && await box.locator('text=New code').isVisible()); await p.keyboard.press('Escape'); await until('closed, nothing of it is left', async () => !/K7QF/.test(await p.evaluate(() => document.body.textContent))); ok('each with its own proof', posted('invite').filter(b => b.proof.password === WORD).length === 2);
    });
  },
  async after() {
    for (const [sz, dev] of SIZES) await at('locks by itself, ' + sz, dev, async ({ p, S, box, L, ok, until, fits, posted, shot }) => {
      Object.assign(L, { on: true, word: WORD, devices: [DEVICE('aaaa000011112222', { this: true })] }); await p.reload(); const b = m => S.locator(`[data-m="${m}"]`); await until('it starts at Never', async () => await b(0).getAttribute('aria-pressed') === 'true' && (await S.locator('[data-m]').allInnerTexts()).join() === 'Never,5 minutes,15 minutes,1 hour,4 hours');
      await fits('the times'); await b(15).click(); await until('15 minutes, and it says what that means', async () => await b(15).getAttribute('aria-pressed') === 'true' && L.after === 15 && /after this time without input/.test(await S.innerText())); await shot('login-after');
      await b(15).click(); await b(5).click(); await until('sooner needs no password', () => L.after === 5); await b(60).click(); await box.waitFor(); await fits('later'); await p.keyboard.press('Escape'); await until('later does, and called off it stays', async () => !(await box.isVisible()) && L.after === 5 && await b(5).getAttribute('aria-pressed') === 'true');
      await b(0).click(); await box.locator('input[type="password"]').fill(WORD); await box.locator('button', { hasText: 'Turn off' }).click(); await until('and never', async () => L.after === 0 && await b(0).getAttribute('aria-pressed') === 'true'); ok('pressing what is on asks nothing', posted('after').map(x => x.minutes).join() === '15,5,0', posted('after'));
    });
  },
  async files() {
    await at('files', WIDE, async ({ p, S, box, L, ok, until, posted }) => {
      const sw = S.locator('[role="switch"]'); Object.assign(L, { on: true, word: WORD, devices: [DEVICE('aaaa000011112222', { this: true })] }); await p.reload(); await until('not without a recovery code, and it says so', async () => await sw.isDisabled() && /recovery code first/.test(await S.innerText()));
      L.recovery = 'checked'; L.files = { on: false, can: true, why: '' }; await p.reload(); await until('now it can', () => sw.isEnabled()); await sw.click(); await box.waitFor(); ok('it says what a forgotten password means', /only the recovery code opens the files/.test(await box.innerText()));
      await p.keyboard.press('Escape'); await until('called off: the switch goes back', async () => await sw.getAttribute('aria-checked') === 'false' && !posted('files').length);
      await sw.click(); await box.locator('input[type="password"]').fill(WORD); await box.locator('text=Lock files').click(); await until('on', async () => await sw.getAttribute('aria-checked') === 'true' && L.files.on);
    });
  },
  // A device of your own, from afar: it can't turn it on, and says so where the choice would be.
  async phone() {
    await at('on your phone', PHONE, async ({ p, G, S, box, L, ok, until, pick, pressed, fits, shot }) => {
      G.m.here = false; await p.reload(); await until('off: it says where it is turned on', async () => /can be turned on only on the PC/.test(await S.innerText())); ok('in place of the choice', !(await S.locator('.choice-row button').count())); await fits('off'); await shot('login-phone-off');
      Object.assign(L, { on: true, word: WORD, devices: [DEVICE('aaaa000011112222', { this: true })] }); await p.reload(); await until('on: it can be changed there', () => pressed('password'));
      await pick('none').click(); await box.waitFor(); ok('turning it off says that it can\'t be turned on again from here', /again only on the PC/.test(await box.innerText())); await box.locator('input[type="password"]').fill(WORD); await box.locator('button', { hasText: 'Turn off' }).click(); await until('then the choice goes, and the words are there', async () => !(await S.locator('.choice-row button').count()) && /can be turned on only on the PC/.test(await S.innerText()));
    });
  },
  // Locked from another device: nothing stays on this one, not on the screen, not in its store, not behind Back.
  async lock() {
    for (const [sz, dev] of SIZES) await at('locked and Back, ' + sz, dev, async ({ p, f, L, ok, until, old }) => {
      const kept = () => p.evaluate(async () => await caches.has('northstar-page') && !!await (await caches.open('northstar-page')).match('/')), door = async () => await p.title() === 'Sign in to Northstar' && await p.locator('#password').isVisible() && !(await p.locator('#frame, #old').count()), enter = async () => { await p.fill('#password', WORD); await p.click('#in'); await p.waitForSelector('#splash.done', { state: 'attached', timeout: 25000 }); };
      await until('before: the page is kept on this device', async () => { if (await p.evaluate(() => !!navigator.serviceWorker.controller) && await kept()) return true; await p.reload(); await p.waitForSelector('#splash.done', { state: 'attached', timeout: 25000 }); return false; }, 40000);
      for (const k of ['chat', 'studio']) { await p.click(`#sections [data-go="${k}"]`); await until(k, () => p.evaluate(k => document.body.dataset.at === k, k)); await wait(200); }
      Object.assign(L, { on: true, word: WORD }); f.lock(); await until('locked: the sign-in page', door, 10000); ok('with the way back to where you were', p.url().endsWith('/login?to=%2F%23studio'), p.url()); ok('and nothing is kept any more', !(await kept()));
      await p.goBack(); await until('Back: the sign-in page again', door, 10000); ok('with nothing of yours in it', !(await p.evaluate(() => /Plan a weekend|test picture|Test Model/.test(document.documentElement.innerHTML))));
      await enter(); await until('the password opens it', async () => await p.locator('#sections').isVisible() && !!old()); ok('while it is on nothing is kept', !(await kept()));
      // As Safari brings a page back: whole, as it was, out of its memory.
      L.out = true; ok('out of the browser\'s memory: nothing shows before it was asked', await p.evaluate(() => { dispatchEvent(new PageTransitionEvent('pageshow', { persisted: true })); return getComputedStyle(document.documentElement).visibility; }) === 'hidden'); await until('then the sign-in page', door, 10000);
      await enter(); L.out = false; await p.evaluate(() => { dispatchEvent(new PageTransitionEvent('pageshow', { persisted: true })); }); await until('still signed in: it is there again', () => p.evaluate(() => getComputedStyle(document.documentElement).visibility === 'visible' && !!document.querySelector('#frame')));
      // A device that slept meanwhile hears of nothing, and has the page of before.
      L.on = false; await p.reload(); await p.waitForSelector('#splash.done', { state: 'attached', timeout: 25000 }); await until('off: it is kept again', kept, 10000); Object.assign(L, { on: true, out: true }); await p.goto('about:blank'); await p.goto(f.url + '/#chat').catch(() => {}); await until('opened later it is the sign-in page all the same', door, 15000); ok('and what was kept is gone', !(await kept()));
    });
  },
  async far() { await part('somebody else\'s account', WIDE, async ({ p, ok }) => { await p.waitForSelector('#mg-login', { state: 'attached' }); await wait(500); ok('it is not theirs to see', !(await p.locator('#mg-login').isVisible())); }, { at: '#settings', set: G => { G.manage = 'new'; G.m.own = false; } }); },
};
if (require.main === module) run(PARTS);
