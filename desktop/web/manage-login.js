// Settings > App lock: nothing, a password or a passkey before Northstar opens, on every device and on this computer too. Which devices are
// signed in, "Lock now", locking by itself, and "Password locks files too". Whatever makes it weaker or stronger, or signs others out, asks
// once more who you are, in the same window. It is turned on at the computer alone: another device only says so. Program:
// engine-room\src\login\settings.rs. The page before you are in: login.html. Map: AGENTS.md "Code map".
import { el, button, arrows, sheet } from 'kit';
import { say } from 'say';
import { ask, post, row, words, list, toggle, note, come, there, reveal, trouble, wrong, dot } from 'manage-kit';

const from = t => Uint8Array.from(atob(t.replace(/-/g, '+').replace(/_/g, '/')), c => c.charCodeAt(0));
const text = b => btoa(String.fromCharCode(...new Uint8Array(b))).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
const ids = l => (l || []).map(c => ({ ...c, id: from(c.id) }));
// The two questions to the device, and its answers as the program reads them.
async function make(q) { const c = await navigator.credentials.create({ publicKey: { ...q, challenge: from(q.challenge), user: { ...q.user, id: from(q.user.id) }, excludeCredentials: ids(q.excludeCredentials) } }); return { id: text(c.rawId), client: text(c.response.clientDataJSON), attestation: text(c.response.attestationObject) }; }
async function show(q) { const c = await navigator.credentials.get({ publicKey: { ...q, challenge: from(q.challenge), allowCredentials: ids(q.allowCredentials) } }); return { id: text(c.rawId), client: text(c.response.clientDataJSON), device: text(c.response.authenticatorData), signature: text(c.response.signature) }; }
const day = at => { const d = new Date(at), now = new Date(), t = d.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' }); return d.toDateString() === now.toDateString() ? `today at ${t}` : d.toDateString() === new Date(now - 864e5).toDateString() ? `yesterday at ${t}` : 'on ' + d.toLocaleDateString(undefined, { day: 'numeric', month: 'long', ...(d.getFullYear() === now.getFullYear() ? {} : { year: 'numeric' }) }); };

/* ---------- the window: who are you, a new password ---------- */
// o: { title, about, first (a new password is typed too), proof (it asks who you are), typed (only the password will do), go: the button, run(proof, new password) }. True when it was done.
const can = !!window.PublicKeyCredential; let win = null;
// s: how the sign-in stands (GET login).
function window_(s, o) {
  win = win || sheet('signin', '', 'small-sheet'); const f = el('form', 'mg-body'), bad = el('p', 'note bad'), acts = el('div', 'sheet-row'); bad.setAttribute('role', 'alert'); f.autocomplete = 'on';
  const field = (label, auto) => { const l = el('label', 'lg-field'), i = el('input'); i.type = 'password'; i.autocomplete = auto; i.required = true; i.maxLength = 1000; l.append(el('span', null, label), i); return { l, i }; };
  const name = el('input', 'sr-only'); Object.assign(name, { type: 'text', autocomplete: 'username', value: 'Northstar', tabIndex: -1, readOnly: true }); name.setAttribute('aria-hidden', 'true');   // password managers keep a name with each password
  const now = field(o.first ? 'Current password' : 'Your password', 'current-password'), next = field(o.proof ? 'New password' : 'Password, at least 8 characters', 'new-password');
  if (o.about) f.append(note(o.about)); f.append(name); if (o.proof && s.password) f.append(now.l); if (o.first) f.append(next.l);
  const go = button('btn main', o.go), key = button('btn', o.first ? 'Confirm with a passkey' : 'Use a passkey', () => send(true)); go.type = 'submit'; key.hidden = !(o.proof && !o.typed && can && s.passkeys.some(p => p.here));
  if (o.proof && key.hidden && !s.password) bad.textContent = 'The passkey is registered for another address. Open Northstar at that address to change this setting.';
  acts.append(key, go); go.hidden = !!(o.proof && !s.password && !o.first); f.append(bad, acts); win.title.textContent = o.title; win.body.replaceChildren(f);
  let done = false;
  async function send(withKey) {
    if (o.first && next.i.value.normalize('NFC').length < 8) { words(bad, 'Minimum 8 characters.'); return next.i.focus(); }
    go.disabled = key.disabled = true; words(bad, '');
    try {
      let proof; if (o.proof) proof = withKey ? { passkey: await show(await post('login/ask', { for: 'again' })) } : { password: now.i.value.normalize('NFC') };
      await o.run(proof, next.i.value.normalize('NFC')); done = true; win.close();
    } catch (e) {
      words(bad, e.name === 'NotAllowedError' ? 'The passkey was not used. Try again.' : (e.data && e.data.error) || e.message);
      go.disabled = key.disabled = false; if (!withKey && o.proof && e.status === 403) now.i.select();
    }
  }
  f.onsubmit = e => { e.preventDefault(); send(false); };
  return new Promise(ok => { win.d.addEventListener('close', () => { win.body.replaceChildren(); ok(done); }, { once: true }); win.open(); (o.proof && s.password ? now.i : o.first ? next.i : go.hidden ? key : go).focus(); });
}
// For another section: run(proof) once it is clear who is there, or run() at once while no sign-in is on. True when it was done.
export async function who(o) { const s = await ask('login'); if (s.on) return window_(s, { ...o, proof: true }); await o.run(); return true; }

export default { id: 'login', title: 'App lock', make(body, m, sec) {
  let s = null; sec.show(!!m.info.own);
  const hold = el('div'), rest = el('div', 'mg-body'); body.append(note('Requires a password or passkey before Northstar opens, on every device. Without it, anyone with access to this unlocked PC can open Northstar.'), hold);

  // The other pages of this window learn at once that it is on or off (sign-in.js): the frame, and today's page inside it.
  const tell = () => { for (const w of [window, ...Array.from({ length: window.length }, (_, i) => window[i])]) try { w.NorthstarSignIn(s.on, s.after); } catch {} };
  const proof = (title, about, go, run, typed) => window_(s, { title, about, go, run, typed, proof: s.on });
  const take = v => { s = v; draw(); tell(); };

  /* ---------- what you need ---------- */
  const card = el('div', 'card pad'), what = el('fieldset', 'choice'), line = el('div', 'choice-row'), says = note(''); what.append(el('legend', null, 'Requirement'), line); card.append(what, says);
  for (const [k, t] of [['none', 'Off'], ['password', 'Password'], ['passkey', 'Passkey']]) { const b = button('', t, () => choose(k)); b.dataset.k = k; line.append(b); }
  arrows(line, () => [...line.children]);
  const is = () => !s.on ? 'none' : s.passkeys.length ? 'passkey' : 'password';
  async function choose(k) {
    try {
      if (k === is()) return;
      if (k === 'none') { if (await proof('Turn off App lock?', (s.files.on ? 'Every device can open Northstar without a password, and your files are no longer locked with it.' : 'Every device can open Northstar without a password. Registered passkeys are removed.') + (s.here ? '' : ' App lock can be turned on again only on the PC that runs Northstar.'), 'Turn off', async p => take(await post('login/off', { proof: p })))) say('App lock is off.'); return; }
      if (k === 'password') { if (!s.on) return void await password(); return void say(s.password ? 'A password is already set. To use it alone, remove the passkeys below.' : 'Set a password below first.'); }
      if (!s.on && s.recovery !== 'checked') { if (!s.address.name) return void words(says, nameless()); if (!await password('A password is required first, as a fallback if the passkey is lost.')) return; }
      await passkey();
    } catch (e) { wrong(e); }
  }
  const password = async about => {
    const was = s.on, ok = await window_(s, { title: s.password ? 'Change password' : 'Set a password', about: about || (was ? 'All other devices are signed out and require the new password.' + (s.files.on ? ' Copies of the data folder made before this change still open with the old password.' : '') : 'Store the password safely. Other devices ask for it at the next start.'), first: true, proof: was, go: was ? 'Save' : 'Turn on', run: async (p, n) => take(await post('login/password', { password: n, proof: p })) });
    if (ok) say(was ? 'Password changed.' : 'App lock is on. This browser is signed in.'); return ok;
  };
  const nameless = () => s.address.open ? `Passkeys require an address with a host name. Open ${s.address.open} on this PC and add the passkey there.` : 'Passkeys are not supported at this address.';
  async function passkey() {
    if (!can) return say('This browser does not support passkeys. Use a password or another browser.'); if (!s.address.name) return words(says, nameless());
    // Who you are comes first, then the new one: the device asks for a finger or a face each time.
    if (await proof('Add a passkey', `Valid only for ${s.address.name}. The device asks for face, fingerprint or PIN.`, 'Register passkey', async p => take(await post('login/add', { passkey: await make(await post('login/ask', { for: 'new' })), proof: p })))) say('Passkey registered.');
  }

  /* ---------- while it is on ---------- */
  const ways = el('div', 'card'), pass = row({ name: 'Password' }), keys = el('div'), add = button('btn', 'Add a passkey for this address', () => passkey().catch(wrong)), where = note('');
  const change = button('small', 'Change', () => password().catch(wrong)); pass.press(change); ways.append(pass.row, keys);
  const keyRows = list(keys, k => k.id, k => {
    const r = row({ cls: 'wide' }), b = button('small', 'Remove', async () => { try { await proof('Remove this passkey?', `This passkey can no longer be used to sign in. Remove it from the device's own settings as well.`, 'Remove', async p => take(await post('login/remove', { id: k.id, proof: p }))); } catch (e) { wrong(e); } }); b.setAttribute('aria-label', `Remove the passkey of ${k.name}`); r.press(b);
    return { row: r.row, set(k) { r.say('name', 'Passkey: ' + k.name); r.say('note', dot(k.here ? 'for this address' : `for ${k.at}`, 'used ' + day(k.used))); } };
  });
  const times = el('fieldset', 'choice'), timeRow = el('div', 'choice-row wrap'); times.append(el('legend', null, 'Auto-lock'), timeRow);
  // Sooner needs nothing more; later or never does.
  const later = async (n, t) => { if (s.after === n) return; const set = async p => take(await post('login/after', { minutes: n, proof: p })); if (s.after && (!n || n > s.after)) await proof(n ? `Auto-lock after ${t}?` : 'Turn off Auto-lock?', n ? 'Each device stays signed in for this long without input.' : 'Each device stays signed in until it is locked, or for 30 days.', n ? 'Save' : 'Turn off', set); else await set(); };
  for (const [n, t] of [[0, 'Never'], [5, '5 minutes'], [15, '15 minutes'], [60, '1 hour'], [240, '4 hours']]) { const b = button('', t, () => later(n, t).catch(wrong)); b.dataset.m = n; timeRow.append(b); }
  arrows(timeRow, () => [...timeRow.children]); const rested = note('');
  const files = toggle('Lock files with the password', 'After a restart, chats, notes and settings stay encrypted until the password is entered; a passkey is not sufficient. Images, projects and models are not included. "Lock now" does not close the files.', false, async on => {
    const ok = await proof(on ? 'Lock data files with the password?' : 'Stop locking data files?', on ? 'If the password is lost, only the recovery code opens the files. Without both, they cannot be recovered. Copies of the data folder made before this change open without the password.' : 'Northstar opens the files automatically when this PC starts.', on ? 'Lock files' : 'Stop locking', async p => take(await post('login/files', { on, proof: p })), true);
    if (ok) say(on ? 'Files are locked with the password from the next start.' : 'Files open automatically.'); files.disabled = false; files.set(s.files.on);
  });
  const lockCard = el('div', 'card'), why = note(''); lockCard.append(files); const timeCard = el('div', 'card pad'); timeCard.append(times, rested);
  const locks = el('div', 'mg-acts'); locks.append(button('btn main', 'Lock now', () => out(false)), button('btn', 'Sign out all devices', () => out(true)));
  async function out(all) { try { if (all) return void await proof('Sign out all devices?', 'Every device, including this one, has to sign in again.', 'Sign out', p => gone({ all, proof: p })); await gone({ all }); } catch (e) { wrong(e); } }
  async function gone(b) { await post('login/lock', b); try { await caches.delete('northstar-page'); } catch {} location.replace('/login?to=' + encodeURIComponent('/#settings')); }
  const head = el('h3', null, 'Signed-in devices'), devices = el('div', 'card');
  const deviceRows = list(devices, d => d.id, d => {
    const r = row(), b = button('small', 'Sign out', async () => { try { if (!await proof('Sign out this device?', `${d.name} has to sign in again.`, 'Sign out', async p => take(await post('login/device', { id: d.id, proof: p })))) load(); } catch (e) { wrong(e); } }); b.setAttribute('aria-label', `Sign out ${d.name}`); if (!d.this) r.press(b);
    return { row: r.row, set(d) { r.say('name', d.name); r.say('note', dot(d.this ? 'This browser' : d.where, `with a ${d.how}`, 'used ' + day(d.used))); } };
  });
  // "Add a device": a code for one new device. It is on this window only, and gone from it when the window closes or the code is over.
  const more = button('btn', 'Add a device', () => invite().catch(wrong));
  async function invite() {
    let c = null; if (!await proof('Add a device', 'A new device requires a one-time code, then registers its own passkey.', 'Show the code', async p => { c = await post('login/invite', { proof: p }); })) return;
    const known = new Set(s.devices.map(d => d.id)), box = el('div', 'mg-body'), says = note('Open Northstar on the new device and enter this code. Valid once.'), code = el('div', 'sf-code lg-code'), how = el('p', 'note'), acts = el('div', 'sheet-row'), ok = button('btn main', 'Close', () => win.close()), anew = button('btn', 'New code', () => { next = true; win.close(); }); let next = false, missed = 0;
    code.append(...c.code.split('-').map(t => el('b', null, t))); how.setAttribute('role', 'status'); anew.hidden = true; acts.append(anew, ok); box.append(says, code, how, acts); win.title.textContent = 'Add a device'; win.body.replaceChildren(box);
    ask('remote').then(r => { if (r.step === 'on' && r.address) words(says, `Open ${r.address} on the new device and enter this code. Valid once.`); }).catch(() => {});
    const over = t => { clearInterval(clock); code.querySelectorAll('b').forEach(b => { b.textContent = ''; }); there(code, false); words(how, t); };
    const until = new Date(c.ends).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' }); how.textContent = `Valid until ${until}.`;
    const look = async () => { let v; try { v = await ask('login'); } catch { return; } if (!win.d.open) return; const came = v.devices.find(d => !known.has(d.id)); if (came) { over(`${came.name} signed in.`); take(v); } else if (v.invite !== c.ends && missed++) { over('Code expired.'); reveal(anew); } }, clock = setInterval(look, 2000);
    win.d.addEventListener('close', () => { clearInterval(clock); box.remove(); load(); if (next) invite().catch(wrong); }, { once: true }); win.open(); ok.focus();
  }
  rest.append(ways, where, add, locks, timeCard, lockCard, why, head, devices, more);

  function draw() {
    for (const b of line.children) b.setAttribute('aria-pressed', b.dataset.k === is());
    const may = s.on || s.here; there(what, may, () => card.prepend(what));
    words(says, !may ? 'App lock can be turned on only on the PC that runs Northstar.' : !s.on ? 'A forgotten password can be reset only on this PC.' : 'Sessions expire after 30 days. Code uses a separate sign-in.');
    there(rest, s.on && !m.setup, () => hold.append(rest)); if (!s.on || m.setup) return;
    pass.say('note', s.password ? 'Valid at every address.' : 'Not set. Serves as a fallback for the passkey.'); words(change.querySelector('span'), s.password ? 'Change' : 'Set'); keyRows.set(s.passkeys);
    add.hidden = !can || !s.address.name || s.passkeys.some(k => k.here); words(where, s.address.name ? 'Each device registers its own passkey, valid only at the address where it was added. Sign in on that device once with the password, or use "Add a device" for a one-time code.' : nameless());
    for (const b of timeRow.children) b.setAttribute('aria-pressed', +b.dataset.m === s.after); words(rested, s.after ? 'Signs a device out after this time without input. Running jobs continue.' : 'Devices stay signed in until locked or for 30 days.');
    files.set(s.files.on); files.disabled = !s.files.can; words(why, s.files.why); why.hidden = !s.files.why; deviceRows.set(s.devices);
  }
  async function load() { try { s = await ask('login'); if (!card.isConnected) { if (!s.on && !s.here) what.remove(); hold.replaceChildren(card); come(card); } draw(); } catch (e) { if (!s) hold.replaceChildren(trouble('App lock', e, load)); } }
  return { show() { if (m.info.own) load(); } };
} };
