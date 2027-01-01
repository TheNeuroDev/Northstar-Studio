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
  for (const [, id] of HTML.matchAll(/ id="([\w-]+)"/g)) els[id] = node(id); els.help.hidden = els.paper.hidden = true;
  const location = { origin: u.origin, pathname: u.pathname, search: u.search, hash: u.hash, hostname: u.hostname, port: u.port, protocol: u.protocol, replace: x => went.push(x), reload: () => went.push('reload') };
  const w = { location, document: { getElementById: id => els[id] || assert.fail('no #' + id), createElement: node0 => node(node0) }, URL, URLSearchParams, Uint8Array, atob, btoa, Date, JSON, Math, String, Error, encodeURIComponent, setTimeout, clearInterval, setInterval: (f, ms) => { const t = setInterval(f, ms); t.unref(); return t; }, sessionStorage: store, caches: { delete: k => { did.push('forget ' + k); } }, PublicKeyCredential: more.keys ? {} : undefined, navigator: { credentials: { get: more.keys } },
    fetch: async (url, o = {}) => { const k = url.replace('/api/v1/login/', ''), b = o.body && JSON.parse(o.body); did.push(b ? [k, b] : k); const a = answers[k]; if (!a) throw new TypeError('no answer'); const [code, v] = typeof a === 'function' ? a(b) : a; return { ok: code < 400, status: code, json: async () => v }; } };
  w.window = w; w.top = more.top || w; vm.runInNewContext(read('login.js'), w); return { els, did, went, w };
}
const state = o => ({ state: [200, { on: true, in: false, files: false, broken: false, password: true, passkey: false, elsewhere: false, recover: false, wait: 0, ...o }] });
const type = async (p, t) => { p.els.password.value = t; await p.els.form.onsubmit({ preventDefault() {} }); await tick(); };

(async () => {
  // Where you wanted to go, and nowhere else.
  for (const [to, want] of [['/#manage', '/#manage'], ['/?view=chat#c_1', '/?view=chat#c_1'], ['', '/'], ['//evil.test/x', '/'], ['https://evil.test/', '/'], ['/\\evil.test', '/'], ['javascript:alert(1)', '/'], ['/login?to=/x', '/'], ['data:text/html,x', '/'], ['\t//evil.test', '/'], ['http://127.0.0.1:1241/', '/']]) {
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
  p = open('https://studio.example.test/', state({ elsewhere: true })); await tick(); ok('on the phone: why it can\'t be used', /belongs to another address/.test(p.els.about.textContent) && !p.els.about.kids.length);

  // Can't sign in, and locked files.
  p = open('http://127.0.0.1:1240/', { ...state({ recover: true }), recover: [200, { ok: true, off: true }] }); await tick(); p.els.lost.onclick(); ok('the paper, at this computer', !p.els.help.hidden && !p.els.paper.hidden && p.els.lost.attrs['aria-expanded'] === true); p.els.code.value = 'ABCD'; await p.els.paper.onsubmit({ preventDefault() {} }); await tick(); ok('and it goes on', p.went[0] === 'reload');
  p = open('https://studio.example.test/', state()); await tick(); p.els.lost.onclick(); ok('elsewhere: what to do at the computer', p.els.paper.hidden && /login off --root/.test(p.els.how.textContent));
  p = open('http://127.0.0.1:1240/', state({ files: true })); await tick(); ok('locked files say so', /Your files are locked/.test(p.els.about.textContent) && p.els.key.hidden);
  ok('nothing of it in an address or a form that would be sent', !/action="(?!\/login")/.test(HTML) && /autocomplete="username"/.test(HTML) && /autocomplete="current-password"/.test(HTML));
  ok('small', (HTML + read('login.css') + read('login.js')).length < 15000);

  // sign-in.js: only the word "sign in first" leads there, once, and whoever asked hears nothing more.
  const page = code => { const went = [], w = { encodeURIComponent, Promise, fetch: async () => ({ status: code, headers: { get: k => k === 'x-northstar-login' && code === 401 ? '1' : null } }) }; w.window = w; w.top = { location: { pathname: '/', search: '?a=1', hash: '#code', replace: x => went.push(x) } }; vm.runInNewContext(read('sign-in.js'), w); return { w, went }; };
  let q = page(200); ok('any other answer passes', (await q.w.fetch('/x')).status === 200 && !q.went.length); q = page(403); ok('also a no', (await q.w.fetch('/x')).status === 403 && !q.went.length);
  q = page(401); let heard = 0; for (let i = 0; i < 3; i++) q.w.fetch('/x').then(() => heard++, () => heard++); await tick(20); ok('signed out: to the sign-in page, once, and back here', q.went.join() === '/login?to=' + encodeURIComponent('/?a=1#code') && !heard, q.went);
  const index = read('index.html'); ok('it is in the head of the page, before every other script', index.indexOf('src="/sign-in.js"') > 0 && index.indexOf('src="/sign-in.js"') < index.search(/<script(?! src="\/sign-in)/));
  console.log(`${n} checks passed`); process.exit(0);
})().catch(e => { console.error(e); process.exit(1); });
