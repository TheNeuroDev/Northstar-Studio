// The sign-in page (desktop\web\login.js) and what leads to it (sign-in.js), without a browser: a page made of only what they touch.
//   node tests\login_page_test.js
const fs = require('fs'), path = require('path'), vm = require('vm'), assert = require('assert');
const read = f => fs.readFileSync(path.join(__dirname, '..', 'desktop', 'web', f), 'utf8'), HTML = read('login.html');
const tick = (ms = 5) => new Promise(r => setTimeout(r, ms));
let n = 0; const ok = (what, c, got) => { n++; console.log(`${c ? 'ok  ' : 'FAIL'} ${what}`); assert(c, `${what} ${JSON.stringify(got)}`); };

// at: the address. answers: { state, in, ask, recover } -> [code, object]. What it did is in `did`, where it went in `went`.
function open(at, answers, more = {}) {
  const u = new URL(at), did = [], went = [], els = {}, store = more.store || {};
  const node = id => ({ id, hidden: false, disabled: false, value: '', textContent: '', type: id === 'password' ? 'password' : '', attrs: {}, kids: [], cls: new Set(), classList: { add(c) { els[id].cls.add(c); }, toggle(c, is) { els[id].cls[is ? 'add' : 'delete'](c); } }, setAttribute(k, v) { this.attrs[k] = v; }, removeAttribute(k) { delete this.attrs[k]; }, append(...l) { this.kids.push(...l); this.textContent += l.map(x => x.textContent ?? x).join(''); }, focus() {}, select() {} });
  for (const [, id] of HTML.matchAll(/ id="([\w-]+)"/g)) els[id] = node(id); els.help.hidden = els.paper.hidden = els.offer.hidden = true;
  const location = { origin: u.origin, pathname: u.pathname, search: u.search, hash: u.hash, hostname: u.hostname, port: u.port, protocol: u.protocol, replace: x => went.push(x), reload: () => went.push('reload') };
  const w = { location, document: { getElementById: id => els[id] || assert.fail('no #' + id), createElement: node0 => node(node0) }, URL, URLSearchParams, Uint8Array, atob, btoa, Date, JSON, Math, String, Error, encodeURIComponent, setTimeout, clearInterval, setInterval: (f, ms) => { const t = setInterval(f, ms); t.unref(); return t; }, sessionStorage: store, caches: { delete: k => { did.push('forget ' + k); } }, PublicKeyCredential: more.keys ? { isUserVerifyingPlatformAuthenticatorAvailable: async () => more.platform !== false } : undefined, localStorage: more.local || {}, navigator: { userAgent: more.agent || 'Mozilla/5.0 (Windows NT 10.0)', credentials: { get: more.keys, create: more.make } },
    fetch: async (url, o = {}) => { const k = url.replace('/api/v1/login/', ''), b = o.body && JSON.parse(o.body); did.push(b ? [k, b] : k); const a = answers[k]; if (!a) throw new TypeError('no answer'); const [code, v] = typeof a === 'function' ? a(b) : a; return { ok: code < 400, status: code, json: async () => v }; } };
  w.window = w; w.top = more.top || w; vm.runInNewContext(read('login.js'), w); return { els, did, went, w };
}
const state = o => ({ state: [200, { on: true, in: false, files: false, broken: false, password: true, passkey: false, elsewhere: false, recover: false, wait: 0, ...o }] });
const type = async (p, t) => { p.els.password.value = t; await p.els.form.onsubmit({ preventDefault() {} }); await tick(); };

(async () => {
  // Where you wanted to go, and nowhere else.
  for (const [to, want] of [['/#settings', '/#settings'], ['/#manage', '/#manage'], ['/?view=chat#c_1', '/?view=chat#c_1'], ['', '/'], ['//evil.test/x', '/'], ['https://evil.test/', '/'], ['/\\evil.test', '/'], ['javascript:alert(1)', '/'], ['/login?to=/x', '/'], ['data:text/html,x', '/'], ['\t//evil.test', '/'], ['http://127.0.0.1:1241/', '/']]) {
    const p = open('http://127.0.0.1:1240/login?to=' + encodeURIComponent(to), { ...state(), in: [200, { ok: true }] }); await tick(); await type(p, 'seven blue herons'); ok(`to=${JSON.stringify(to)} leads to ${want}`, p.went.length === 1 && p.went[0] === want, p.went);
  }
  let p = open('http://127.0.0.1:1240/?a=1#x', { ...state(), in: [200, { ok: true }] }); await tick(); ok('nothing shows before it is known what there is, then all of it', p.els.main.cls.has('ready') && !p.els.form.hidden && p.els.key.hidden);
  ok('what was kept of the page goes', p.did.includes('forget northstar-page')); await type(p, 'cafe\u0301 au lait'); ok('in the place of a page: that page again', p.went[0] === 'reload'); ok('one way of writing for a password, whatever the keyboard', p.did.find(d => d[0] === 'in')[1].password === 'caf\u00e9 au lait');

  // Signed in already (a link from another site brings no cookie with it), but never round and round.
  const store = {}; p = open('http://127.0.0.1:1240/?a=1', state({ in: true }), { store }); await tick(); ok('signed in already: straight on', p.went.join() === '/?a=1');
  p = open('http://127.0.0.1:1240/?a=1', state({ in: true }), { store }); await tick(); ok('the second time in a moment it asks instead', !p.went.length && p.els.main.cls.has('ready'));
  p = open('http://127.0.0.1:1240/#manage', state({ in: true })); await tick(); ok('with a # by way of /login', p.went[0] === '/login?to=%2F%23manage'); p = open('http://127.0.0.1:1240/login', { state: [200, { on: false }] }); await tick(); ok('off: nothing to sign in to', p.went[0] === '/');
  const top = { location: { pathname: '/', search: '', replace: x => top.to = x } }; p = open('http://127.0.0.1:1240/?inside=1', state(), { top }); await tick(); ok('inside another page the whole page signs in', top.to === '/login?to=%2F' && !p.did.length);

  // Wrong, and too often.
  p = open('http://127.0.0.1:1240/', { ...state(), in: [403, { error: 'That password isn\'t right.' }] }); await tick(); await type(p, 'x'); ok('wrong: it says so, and you can try again', p.els.says.textContent === 'That password isn\'t right.' && !p.els.in.disabled && !p.went.length);
  p = open('http://127.0.0.1:1240/', { ...state(), in: [403, { error: 'That password isn\'t right. Try again in 1 second.', wait: 1 }] }); await tick(); await type(p, 'x'); ok('too often: it counts down', p.els.says.textContent === 'That password isn\'t right. Try again in 1 second.' && p.els.in.disabled); await type(p, 'x'); ok('and sends nothing meanwhile', p.did.filter(d => d[0] === 'in').length === 1); await tick(2100); ok('then again', !p.els.in.disabled && p.els.says.textContent === '');
  p = open('http://127.0.0.1:1240/', state({ wait: 200 })); await tick(); ok('still waiting after a reload', p.els.says.textContent === 'Try again in 4 minutes.' && p.els.in.disabled, p.els.says.textContent);
  p = open('http://127.0.0.1:1240/', state()); await tick(); await type(p, 'x'); ok('no answer: it says so', /didn't answer/.test(p.els.says.textContent) && !p.els.in.disabled);

  // Passkeys.
  const buf = t => new TextEncoder().encode(t).buffer; let asked = null;
  const keys = async q => { asked = q.publicKey; return { rawId: buf('id?>'), response: { clientDataJSON: buf('{}'), authenticatorData: buf('auth'), signature: buf('sig') } }; };
  const Q = { challenge: 'AAEC-_8', rpId: 'localhost', allowCredentials: [{ type: 'public-key', id: 'aWQ_Pg' }], userVerification: 'required' };
  p = open('http://localhost:1240/', { ...state({ passkey: true }), ask: [200, Q], in: [200, { ok: true }] }, { keys }); await tick(); ok('the button is there', !p.els.key.hidden); await p.els.key.onclick(); await tick();
  ok('the question arrives as bytes', [...asked.challenge].join() === '0,1,2,251,255' && Buffer.from(asked.allowCredentials[0].id).toString() === 'id?>', asked); const sent = p.did.find(d => d[0] === 'in')[1].passkey; ok('and the answer as text without + / =', sent.id === 'aWQ_Pg' && Buffer.from(sent.signature, 'base64url').toString() === 'sig' && p.went[0] === 'reload', sent);
  p = open('http://localhost:1240/', { ...state({ passkey: true }), ask: [200, Q] }, { keys: async () => { throw new Error('NotAllowedError'); } }); await tick(); await p.els.key.onclick(); ok('called off: a plain sentence', /No passkey was used/.test(p.els.says.textContent) && !p.els.key.disabled);
  p = open('http://127.0.0.1:1240/', state({ elsewhere: true })); await tick(); ok('at a number: the address where it works', p.els.about.kids[0].href === 'http://localhost:1240/' && /Your passkey works at http:\/\/localhost:1240\./.test(p.els.about.textContent), p.els.about.textContent);
  // A passkey and no password: a code from a device that is signed in.
  p = open('https://studio.example.test/', { ...state({ elsewhere: true, password: false }), in: [200, { ok: true, offer: true }], 'settings/ask': [200, { challenge: 'AAEC-_8', user: { id: 'AQ' }, excludeCredentials: [] }], 'settings/add': [200, {}] }, { keys: async () => {}, make: async () => ({ rawId: buf('new'), response: { clientDataJSON: buf('{}'), attestationObject: buf('att') } }), local: { northstarPasskey: 'no' }, agent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X)' }); await tick();
  ok('only a passkey elsewhere: it asks for a code, and says where that is', !p.els.pair.hidden && p.els.form.hidden && p.els.have.hidden && /"Add a device"/.test(p.els.about.textContent)); p.els.pairing.value = 'k7qf 2mhx'; await p.els.pair.onsubmit({ preventDefault() {} }); await tick();
  ok('in with it, and its own passkey is offered at once, whatever was said before', p.did.find(d => d[0] === 'in')[1].code === 'k7qf 2mhx' && !p.went.length && !p.els.offer.hidden && p.els.pairing.value === '' && !/password/.test(p.els.about.textContent)); await p.els.yes.onclick(); ok('made without a proof: there is none yet', !('proof' in p.did.find(d => d[0] === 'settings/add')[1]) && p.went[0] === 'reload');
  p = open('https://studio.example.test/', { ...state({ passkey: true, password: false }), in: [403, { error: 'That code doesn\'t count. Check it, or make a new one.' }] }, { keys: async () => {} }); await tick(); ok('a second phone finds it too', p.els.pair.hidden && !p.els.have.hidden); p.els.have.onclick(); p.els.pairing.value = 'x'; await p.els.pair.onsubmit({ preventDefault() {} }); ok('a wrong code: it says so, and you can try again', /doesn't count/.test(p.els.says.textContent) && !p.els.join.disabled && !p.els.pair.hidden);
  p = open('http://127.0.0.1:1240/', state({ files: true })); await tick(); ok('locked files take no code', p.els.pair.hidden && p.els.have.hidden);
  p = open('https://studio.example.test/', state({ elsewhere: true })); await tick(); ok('on the phone: why it can\'t be used', /belongs to another address/.test(p.els.about.textContent) && !p.els.about.kids.length);

  // Can't sign in, and locked files.
  p = open('http://127.0.0.1:1240/', { ...state({ recover: true }), recover: [200, { ok: true, off: true }] }); await tick(); p.els.lost.onclick(); ok('the paper, at this computer', !p.els.help.hidden && !p.els.paper.hidden && p.els.lost.attrs['aria-expanded'] === true); p.els.code.value = 'ABCD'; await p.els.paper.onsubmit({ preventDefault() {} }); await tick(); ok('and it goes on', p.went[0] === 'reload');
  p = open('https://studio.example.test/', state()); await tick(); p.els.lost.onclick(); ok('elsewhere: what to do at the computer', p.els.paper.hidden && /login off --root/.test(p.els.how.textContent));
  p = open('http://127.0.0.1:1240/', state({ files: true })); await tick(); ok('locked files say so', /Your files are locked/.test(p.els.about.textContent) && p.els.key.hidden);
  ok('nothing of it in an address or a form that would be sent', !/action="(?!\/login")/.test(HTML) && /autocomplete="username"/.test(HTML) && /autocomplete="current-password"/.test(HTML));
  ok('small', (HTML + read('login.css') + read('login.js')).length < 19000);

  // After the password: this device's passkey for the next time. Only where it can have one, and only until you say no.
  const made = async q => { asked = q.publicKey; return { rawId: buf('new'), response: { clientDataJSON: buf('{}'), attestationObject: buf('att') } }; }, N = { challenge: 'AAEC-_8', user: { id: 'AQ' }, excludeCredentials: [] };
  const signedIn = async (o = {}) => { const p = open('https://studio.example.test/#chat', { ...state(), in: [200, { ok: true, offer: true }], 'settings/ask': [200, N], 'settings/add': [200, {}], ...o.answers }, { keys: async () => {}, make: made, ...o }); await tick(); await type(p, 'seven blue herons'); return p; };
  p = await signedIn({ agent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X)' }); ok('on the phone it offers the phone\'s passkey, and waits', !p.went.length && !p.els.offer.hidden && p.els.ways.hidden && p.els.yes.textContent === 'Use this phone\'s passkey next time' && !p.els.yes.disabled, p.els.yes.textContent);
  await p.els.yes.onclick(); const add = p.did.find(d => d[0] === 'settings/add')[1]; ok('one press makes it, with the password as the proof, and goes on', add.proof.password === 'seven blue herons' && Buffer.from(add.passkey.attestation, 'base64url').toString() === 'att' && [...asked.challenge].length === 5 && p.went[0] === 'reload', add);
  const keep = {}; p = await signedIn({ local: keep }); ok('elsewhere it has the right word', p.els.yes.textContent === 'Use this computer\'s passkey next time'); p.els.no.onclick(); ok('not now: it goes on', p.went[0] === 'reload' && !p.did.some(d => d[0] === 'settings/add')); p = await signedIn({ local: keep }); ok('and isn\'t asked again', p.went[0] === 'reload' && p.els.offer.hidden);
  p = await signedIn({ make: async () => { throw new Error('NotAllowedError'); } }); await p.els.yes.onclick(); ok('called off: both ways are still there', !p.went.length && /No passkey was made/.test(p.els.says.textContent) && !p.els.yes.disabled && !p.els.no.disabled);
  p = await signedIn({ platform: false }); ok('a device without one isn\'t asked', p.went[0] === 'reload'); p = await signedIn({ answers: { in: [200, { ok: true, offer: false }] } }); ok('nor one that has its passkey', p.went[0] === 'reload');

  // sign-in.js, in the head of every page.
  const page = (o = {}) => {
    const went = [], sent = [], on = {}, root = { style: {}, hasAttribute: () => !!o.on, getAttribute: () => o.on === true ? '' : o.on }, answers = { code: 200, state: { on: true, in: true }, here: [200, { on: true, after: 5 }], ...o };
    const hear = (k, f) => (on[k] = on[k] || []).push(f), r = (code, v) => ({ status: code, headers: { get: k => k === 'x-northstar-login' && code === 401 ? '1' : null }, json: async () => v });
    const w = { encodeURIComponent, AbortSignal, Promise, Date: o.Date || Date, caches: { delete: async k => { sent.push('forget ' + k); } }, document: { documentElement: root, hidden: false, addEventListener: hear }, addEventListener: hear,
      EventSource: class { constructor(u) { this.u = u; w.news = this; this.l = {}; } addEventListener(k, f) { this.l[k] = f; } },
      fetch: async u => { sent.push(u); if (answers.away) throw new TypeError('away'); return u === '/api/v1/login/here' ? r(...answers.here) : u === '/api/v1/login' ? r(200, answers.state) : r(answers.code, {}); } };
    w.window = w.top = w; w.location = { pathname: '/', search: '?a=1', hash: '#code', replace: x => went.push(x), reload: () => went.push('reload') }; vm.runInNewContext(read('sign-in.js'), w); return { w, went, sent, root, answers, fire: (k, e = {}) => { for (const f of on[k] || []) f({ isTrusted: true, ...e }); } };
  }, LED = '/login?to=' + encodeURIComponent('/?a=1#code');
  let q = page(); ok('any other answer passes', (await q.w.fetch('/x')).status === 200 && !q.went.length); q.fire('keydown'); await tick(); ok('while the sign-in is off it asks nothing', q.sent.join() === '/x', q.sent); q = page({ code: 403 }); ok('also a no', (await q.w.fetch('/x')).status === 403 && !q.went.length);
  q = page({ code: 401 }); let heard = 0; for (let i = 0; i < 3; i++) q.w.fetch('/x').then(() => heard++, () => heard++); await tick(20); ok('signed out: to the sign-in page, once, and back here', q.went.join() === LED && !heard, q.went); ok('nothing stays on the screen or in the store of this device', q.root.style.visibility === 'hidden' && q.sent.includes('forget northstar-page'));
  q = page({ on: true }); new q.w.EventSource('/api/v1/live'); q.w.news.l.locked(); ok('locked, on the line of news: the same at once', q.went.join() === LED && q.root.style.visibility === 'hidden');
  let now = 1e12; class Clock extends Date { static now() { return now; } } const count = q => q.sent.filter(u => u === '/api/v1/login/here').length;
  q = page({ on: true, Date: Clock }); await tick(); ok('an opened page says that somebody is here', count(q) === 1); q.fire('pointerdown'); q.fire('keydown', { isTrusted: false }); ok('not with every touch', count(q) === 1); now += 21000; q.fire('keydown', { isTrusted: false }); ok('what a script does is nobody', count(q) === 1); q.fire('wheel'); ok('then again', count(q) === 2);
  q = page({ on: true, here: [401, {}] }); await tick(); ok('too late: the sign-in page', q.went.join() === LED);
  const away = async (q, ms) => { q.w.document.hidden = true; q.fire('visibilitychange'); now += ms; q.w.document.hidden = false; q.fire('visibilitychange'); const during = q.root.style.visibility; await tick(); return during; };
  q = page({ on: true, Date: Clock }); await tick(); ok('back after a moment: nothing happens', await away(q, 5000) !== 'hidden' && !q.sent.includes('/api/v1/login')); ok('back after two minutes: it shows nothing until it was asked', await away(q, 120000) === 'hidden' && q.root.style.visibility === '' && !q.went.length);
  q.answers.state = { on: true, in: false }; await away(q, 120000); ok('signed out meanwhile: the sign-in page', q.went.join() === LED); q = page({ on: true, Date: Clock }); await tick(); q.answers.away = true; await away(q, 360000); ok('longer than it may rest: also when the computer doesn\'t answer', q.went.join() === LED);
  q = page({ on: true, Date: Clock }); await tick(); q.answers.state = { on: true, in: false }; q.fire('pageshow', { persisted: true }); ok('out of the browser\'s memory: hidden first', q.root.style.visibility === 'hidden'); await tick(); ok('then asked', q.went.join() === LED);
  q.fire('pageshow', { persisted: true }); ok('back to a page that was left covered: it is loaded anew, never an empty screen', q.went.at(-1) === 'reload');
  q = page(); q.answers.state = { on: true, in: false }; q.fire('pageshow', { persisted: true }); ok('a page from before the sign-in was turned on asks too', q.root.style.visibility === 'hidden'); await tick(); ok('and leads to the sign-in page', q.went.join() === LED);
  q = page({ on: true, here: [200, { on: true, after: 0 }] }); await tick(); q.answers.away = true; q.fire('pageshow', { persisted: true }); await tick(); ok('no answer: nothing of an old page is shown', q.went.join() === 'reload' && q.root.style.visibility === 'hidden'); q = page(); q.answers.state = { on: false }; q.fire('pageshow', { persisted: true }); await tick(); ok('off: it is there again', !q.went.length && q.root.style.visibility === '');
  q = page({ on: 'abc123' }); ok('a preview gets this device\'s word', q.w.NorthstarSignIn.raw() === 'abc123/' && page().w.NorthstarSignIn.raw() === '');
  q = page(); q.w.NorthstarSignIn(true, 5); await tick(); ok('turned on in this page: it counts from now on', count(q) === 1);
  // sw.js: a page that the program marks (the sign-in is on) is kept nowhere, and what was kept before is gone.
  const worker = pages => {
    const store = new Map(), on = {}, headers = c => ({ get: k => k === 'cache-control' ? c : null }), answer = (b, c, status = 200) => ({ ok: status < 400, status, headers: headers(c), text: async () => b, clone() { return answer(b, c, status); } });
    const box = { match: async k => store.get(k.url || k), put: async (k, r) => { store.set(k.url || k, r); }, keys: async () => [], delete: async () => {} };
    const w = { URL, Map, Promise, Object, caches: { open: async () => box, delete: async () => { store.clear(); return true; } }, addEventListener: (k, f) => { on[k] = f; }, location: { origin: 'http://x' }, fetch: async q => { const [b, c, s] = pages[new URL(q.url).pathname]; return answer(b, c, s); } };
    w.self = w; vm.runInNewContext(read('sw.js'), w);
    return { store, get: async (p, mode) => { let r; const all = []; on.fetch({ request: { method: 'GET', url: 'http://x' + p, mode }, respondWith: x => { r = x; }, waitUntil: x => all.push(x) }); const b = r && await (await r).text(); await Promise.all(all); return b; } };
  }, SHELL = '<html lang="en" data-frame="new"><nav id="sections">', JS = ['x', 'public, max-age=31536000, immutable'], pages = { '/': [SHELL, 'no-cache'], '/frame.js': JS };
  let s = worker(pages); await s.get('/', 'navigate'); await s.get('/frame.js?v=abc'); ok('the page and its scripts are kept', s.store.has('/') && s.store.size === 2, [...s.store.keys()]);
  pages['/'] = [SHELL + ' mine', 'no-store']; await s.get('/', 'navigate'); ok('with the sign-in on nothing of it stays', s.store.size === 0, [...s.store.keys()]); ok('nor comes back', await s.get('/', 'navigate') === SHELL + ' mine' && await s.get('/frame.js?v=abc') === 'x' && s.store.size === 0);
  pages['/'] = ['<html lang="en">sign in', 'no-store', 401]; ok('signed out: the sign-in page', /sign in/.test(await s.get('/', 'navigate')) && s.store.size === 0); pages['/'] = [SHELL, 'no-cache']; await s.get('/', 'navigate'); ok('and off again it is kept as before', s.store.has('/'));
  for (const f of ['index.html', 'frame.html']) { const index = read(f); const at = index.indexOf('src="/sign-in.js"'); ok(f + ': the first of its scripts, and behind the star, which waits for nothing', at > index.indexOf('id="splash"') && at < index.indexOf('src="/gw/ui.js"') && index.slice(0, at).search(/<script src="\/(?!sign-in|space)/) < 0); }
  console.log(`${n} checks passed`); process.exit(0);
})().catch(e => { console.error(e); process.exit(1); });
