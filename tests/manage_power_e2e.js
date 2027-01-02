// Manage > Power and cost, and Remote connection (desktop\web\manage-power.js, manage-remote.js), wide and on a phone, against the
// made-up computer of tests\manage_fake\.     node tests\manage_power_e2e.js [part ...] [--shots]     parts: power remote far
const { part, wait, run, PHONE, WIDE } = require('./frame_e2e');
const SIZES = [['wide', WIDE], ['phone', PHONE]], at = (name, dev, fn, set) => part(name, dev, async t => {
  const P = t.p.locator('#mg-power'), R = t.p.locator('#mg-remote'); await t.ctx.route(/tailscale\.com/, r => r.fulfill({ body: 'made up' })); await t.p.waitForSelector('#mg-remote', { state: 'attached' });
  const fits = async (n, sec) => t.ok(`${n}: nothing sticks out, and what you press is big enough`, ...await t.p.evaluate(sec => { const s = document.querySelector(sec), w = document.querySelector('#own-manage'), small = [...s.querySelectorAll('button, a, select, input')].filter(b => b.checkVisibility()).map(b => { const r = b.getBoundingClientRect(); return [b.textContent.slice(0, 30) || b.id, Math.round(r.width), Math.round(r.height + (b.classList.contains('small') ? 12 : 0))]; }).filter(b => b[1] < 43 || b[2] < 43); return [!small.length && w.scrollWidth <= w.clientWidth + 1 && s.scrollWidth <= s.clientWidth + 1, { small, wide: [w.scrollWidth, w.clientWidth] }]; }, sec));   // .small: its reach is bigger than it looks (frame.css)
  await fn({ ...t, P, R, fits });
}, { at: '#manage', locale: 'en-US', set: G => { G.manage = 'new'; set?.(G); } });
const PARTS = {
  async power() {
    for (const [sz, dev] of SIZES) await at('power, ' + sz, dev, async ({ p, G, f, P, ok, until, fits, shot }) => {
      const tile = n => P.locator('.pw-spans button', { hasText: n }), posted = () => G.did.filter(d => d[0].endsWith('/power')).map(d => d[1]);
      await until('it shows', () => P.locator('.pw-spans').isVisible()); await P.scrollIntoViewIfNeeded(); await wait(400); await shot('power');
      ok('the words on every choice stand in its middle', await P.locator('.choice-row button, .pw-spans button').evaluateAll(l => l.length > 7 && l.every(b => getComputedStyle(b).textAlign === 'center')));
      ok('each total is there once, with its energy (finding 305)', (await P.locator('.pw-spans b').allInnerTexts()).every(t => /^\$\d+\.\d\d$/.test(t)) && await tile('Today').locator('b').innerText() === '$0.04', await P.locator('.pw-spans').innerText());
      ok('what it was for has plain names, and not the time when nothing was made', /3D models/.test(await P.innerText()) && !/\bcad\b|Idle/.test(await P.innerText()));
      ok('no guessing: it says so', /partly guessed, so it isn't shown/.test(await P.innerText()) && !/wall|estimat/i.test(await P.innerText()));
      await fits('Power and cost', '#mg-power');
      await tile('Today').click(); await until('the list is about the time you press', async () => /What it was for: today/.test(await P.innerText()) && await tile('Today').getAttribute('aria-pressed') === 'true'); ok('less than a cent is no zero', /under \$0\.01/.test(await P.innerText()), await P.innerText());
      const day = P.locator('.pw-plot input'); await day.focus(); await p.keyboard.press('ArrowLeft'); const said = await day.getAttribute('aria-valuetext'); ok('the days can be read with the keyboard and a screen reader', /^\w+day, \w+ \d+: \$\d+\.\d\d, [\d.]+ k?Wh$/.test(said) && await P.locator('.pw-read').innerText() === said, said);
      await p.keyboard.press('End'); ok('up to today', /^Today: /.test(await day.getAttribute('aria-valuetext')));
      const price = P.locator('#pwPrice'); await price.fill('0,31'); await p.keyboard.press('Enter'); await until('a price with a comma counts', async () => posted().some(b => b.price === 0.31) && /Saved/.test(await P.innerText()));
      await price.fill('cheap'); await p.keyboard.press('Enter'); await wait(150); await until('what is no price is said, and not sent', async () => /Invalid price/.test(await P.innerText()) && posted().filter(b => 'price' in b).length === 1); await price.fill('0.31'); await p.keyboard.press('Enter');
      const list = P.locator('select[aria-label="Currency"]'); ok('every currency can be chosen (finding 132)', await list.locator('option').count() > 100 && /Swiss Franc/i.test(await list.innerText())); await list.selectOption('EUR'); await until('and everything is in it', async () => (await P.locator('.pw-spans b').allInnerTexts()).every(t => t.includes('€')));
      f.say('status'); await p.click('#statusBtn'); await until('in Status too', async () => /€0\.20/.test(await p.locator('#status').innerText())); await p.locator('#status .row', { hasText: 'cost' }).click(); await until('from there it leads here', async () => !(await p.locator('#status[open]').count()) && await p.evaluate(() => document.activeElement.id === 'mg-power-h'));
      await P.locator('button', { hasText: 'While open' }).click(); await until('the whole time can be counted', async () => /Idle/.test(await P.innerText()) && posted().some(b => b.count === 'all'));
      await P.locator('.choice button', { hasText: 'Off' }).click(); await until('Off: nothing but the switch is left', async () => posted().some(b => b.on === false) && !(await P.locator('.pw-spans').count()) && /Measurement is off/.test(await P.innerText())); f.say('status');
      await p.click('#statusBtn'); await until('and Status has no cost', async () => !/cost/i.test(await p.locator('#status').innerText())); await p.keyboard.press('Escape');
      await P.locator('.choice button', { hasText: 'GPU only' }).click(); await until('and back', () => P.locator('.pw-spans').isVisible());
    });
    await at('a card that reports nothing', WIDE, async ({ p, P, ok }) => { await wait(600); ok('has no such section', !(await P.isVisible()) && !(await p.locator('.mg-index [data-k="power"]:visible').count())); }, G => { G.power.available = false; });
  },
  async remote() {
    for (const [sz, dev] of SIZES) await at('remote, ' + sz, dev, async ({ p, G, R, ok, until, fits, shot }) => {
      const did = () => G.did.filter(d => d[0].endsWith('/remote')).map(d => d[1].do).join(), press = async t => { const n = G.did.length; await R.locator('button, a').filter({ hasText: t }).first().click(); while (G.did.length === n) await wait(20); await wait(60); }, now = () => R.locator('li[aria-current="step"]').innerText();
      await until('it begins with the first step', async () => /Get Tailscale/.test(await now())); await R.scrollIntoViewIfNeeded(); ok('says what Tailscale is', /private encrypted network/.test(await R.innerText()) && /No port is opened to the internet/.test(await R.innerText())); ok('one button', await R.locator('.rm-steps button:visible, .rm-steps a:visible').count() === 1); await fits('the steps', '#mg-remote'); await shot('remote-steps');
      const [w] = await Promise.all([p.context().waitForEvent('page'), press('Get Tailscale')]); ok('its own page opens in a window of its own', /^https:\/\/tailscale\.com\/download/.test(w.url()), w.url()); await w.close();
      await until('and Northstar waits for it', async () => did() === 'install' && /continues automatically/.test(await now())); G.remoteGoes('installed');
      await until('the next step comes by itself', async () => /Sign in/.test(await now()) && await R.locator('li[data-is="done"]').count() === 1); await press('Sign in'); await until('one moment', async () => /One moment/.test(await now())); G.remoteGoes('link');
      await until('a code for the phone, and the page', async () => await R.locator('li .rm-qr svg').count() === 1 && await R.locator('a', { hasText: 'Open the sign-in page' }).getAttribute('href') === 'https://login.tailscale.com/a/0123456789ab'); await fits('signing in', '#mg-remote'); await shot('remote-sign-in');
      await press('Cancel'); await until('it can be left', async () => did() === 'install,sign-in,stop' && await R.locator('button', { hasText: 'Sign in' }).isVisible()); await press('Sign in'); G.remoteGoes('fails'); await until('what goes wrong is said, with its details behind a button', async () => /isn't running/.test(await R.locator('[role="alert"]').innerText()) && await R.locator('button', { hasText: 'Show details' }).isVisible()); ok('not its raw words', !/made-up words/.test(await R.innerText()));
      await press('Sign in'); G.remoteGoes('signed'); await until('then sharing, with the word about the name', async () => /public certificate log/.test(await now()) && /TEST-PC/.test(await now())); await R.locator('button', { hasText: 'Share with my devices' }).focus(); await p.keyboard.press('Enter'); await until('the keyboard does it too', async () => did().endsWith('share')); await wait(60); G.remoteGoes('consent'); await until('Tailscale\'s own yes', async () => /Press Enable on its page/.test(await now()));
      G.remoteGoes('shared'); await until('it is on: the code, the address, and it waits for the phone', async () => await R.locator('.rm-qr svg').count() === 1 && /https:\/\/test-pc\.example\.ts\.net\//.test(await R.innerText()) && /Waiting for a connection from the phone/.test(await R.innerText())); await fits('on', '#mg-remote'); await shot('remote-on');
      G.remoteGoes('phone'); await until('the phone reports in', async () => await R.locator('.rm-found').innerText() === 'Your iPhone is connected.'); ok('your devices are listed, two of one name too', await R.locator('.mrow:visible').count() === 3, await R.innerText());
      await press('Test another device'); await until('and another one can', async () => /Waiting for a connection from the phone/.test(await R.innerText()));
      Object.assign(G.remote, { code: 'off' }); G.remoteGoes('phone'); await until('Code that isn\'t shared yet has a button (finding 59)', () => R.locator('button', { hasText: 'Share Code' }).isVisible());
      await press('Turn off'); await until('it is turned off', async () => did().endsWith('stop')); G.remoteGoes('off'); await until('and says how to turn it on again', () => p.locator('.say button', { hasText: 'Turn it on again' }).isVisible()); await p.locator('.say button', { hasText: 'Turn it on again' }).click(); await until('with one press', async () => did().endsWith('share')); await wait(60);
      G.remoteGoes('taken'); await until('something else that is shared stays, and is named (finding 117)', async () => /8096/.test(await now()) && /assign it another port/.test(await now()) && !(await R.locator('button', { hasText: 'Share with my devices' }).count()));
    });
  },
  async far() {
    await at('from afar', PHONE, async ({ G, R, ok, until, fits }) => {
      await until('it shows', () => R.locator('.copy').isVisible()); ok('you see it and can\'t turn it off there', !(await R.locator('button', { hasText: 'Turn off' }).isVisible()) && /at the computer that runs Northstar/.test(await R.innerText())); await fits('from afar', '#mg-remote');
    }, G => { G.m.here = false; Object.assign(G.remote, { step: 'on', code: 'on', address: 'https://test-pc.example.ts.net/' }); });
    await at('another account', PHONE, async ({ R, ok }) => { await wait(600); ok('sees none of it', !(await R.isVisible())); }, G => { G.m.own = false; });
  },
};
run(PARTS);
