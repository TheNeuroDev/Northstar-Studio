// Manage > Sign-in: nothing, a password or a passkey before Northstar opens, on every device and on this computer too. Which devices are
// signed in, "Lock now", locking by itself, and "Password locks files too". Whatever makes it weaker or stronger asks once more who you are, in the same
// window. Program: engine-room\src\login\settings.rs. The page before you are in: login.html. Map: AGENTS.md "Code map".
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
  const now = field(o.first ? 'Your password now' : 'Your password', 'current-password'), next = field(o.proof ? 'The new password' : 'A password, at least 8 characters', 'new-password');
  if (o.about) f.append(note(o.about)); f.append(name); if (o.proof && s.password) f.append(now.l); if (o.first) f.append(next.l);
  const go = button('btn main', o.go), key = button('btn', o.first ? 'Use a passkey instead of the old one' : 'Use a passkey', () => send(true)); go.type = 'submit'; key.hidden = !(o.proof && !o.typed && can && s.passkeys.some(p => p.here));
  if (o.proof && key.hidden && !s.password) bad.textContent = 'Your passkey belongs to another address. Open Northstar there to change this.';
  acts.append(key, go); go.hidden = !!(o.proof && !s.password && !o.first); f.append(bad, acts); win.title.textContent = o.title; win.body.replaceChildren(f);
  let done = false;
  async function send(withKey) {
    if (o.first && next.i.value.normalize('NFC').length < 8) { words(bad, 'Your password needs at least 8 characters.'); return next.i.focus(); }
    go.disabled = key.disabled = true; words(bad, '');
    try {
      let proof; if (o.proof) proof = withKey ? { passkey: await show(await post('login/ask', { for: 'again' })) } : { password: now.i.value.normalize('NFC') };
      await o.run(proof, next.i.value.normalize('NFC')); done = true; win.close();
    } catch (e) {
      words(bad, e.name === 'NotAllowedError' ? 'No passkey was used. Try again.' : (e.data && e.data.error) || e.message);
      go.disabled = key.disabled = false; if (!withKey && o.proof && e.status === 403) now.i.select();
    }
  }
  f.onsubmit = e => { e.preventDefault(); send(false); };
  return new Promise(ok => { win.d.addEventListener('close', () => { win.body.replaceChildren(); ok(done); }, { once: true }); win.open(); (o.proof && s.password ? now.i : o.first ? next.i : go.hidden ? key : go).focus(); });
}
// For another section: run(proof) once it is clear who is there, or run() at once while no sign-in is on. True when it was done.
export async function who(o) { const s = await ask('login'); if (s.on) return window_(s, { ...o, proof: true }); await o.run(); return true; }

export default { id: 'login', title: 'Sign-in', make(body, m, sec) {
  let s = null; sec.show(!!m.info.own);
  const hold = el('div'), rest = el('div', 'mg-body'); body.append(note('Without a sign-in, anyone at this computer while it is unlocked can open Northstar and read everything in it. With one, every device asks first, this computer too.'), hold);

  // The other pages of this window learn at once that it is on or off (sign-in.js): the frame, and today's page inside it.
  const tell = () => { for (const w of [window, ...Array.from({ length: window.length }, (_, i) => window[i])]) try { w.NorthstarSignIn(s.on, s.after); } catch {} };
  const proof = (title, about, go, run, typed) => window_(s, { title, about, go, run, typed, proof: s.on });
  const take = v => { s = v; draw(); tell(); };

  /* ---------- what you need ---------- */
  const card = el('div', 'card pad'), what = el('fieldset', 'choice'), line = el('div', 'choice-row'), says = note(''); what.append(el('legend', null, 'To open Northstar you need'), line); card.append(what, says);
  for (const [k, t] of [['none', 'Nothing'], ['password', 'A password'], ['passkey', 'A passkey']]) { const b = button('', t, () => choose(k)); b.dataset.k = k; line.append(b); }
  arrows(line, () => [...line.children]);
  const is = () => !s.on ? 'none' : s.passkeys.length ? 'passkey' : 'password';
  async function choose(k) {
    try {
      if (k === is()) return;
      if (k === 'none') { if (await proof('Turn the sign-in off?', s.files.on ? 'Every device can open Northstar again without a password, and your files are no longer locked with it.' : 'Every device can open Northstar again without a password. Your passkeys here are forgotten.', 'Turn it off', async p => take(await post('login/off', { proof: p })))) say('The sign-in is off.'); return; }
      if (k === 'password') { if (!s.on) return void await password(); return void say(s.password ? 'Your password counts already. To sign in with it alone, remove your passkeys below.' : 'Set a password below first.'); }
      if (!s.on && s.recovery !== 'checked') { if (!s.address.name) return void words(says, nameless()); if (!await password('A password comes first: it is your second way in when your passkey is gone. Then comes the passkey.')) return; }
      await passkey();
    } catch (e) { wrong(e); }
  }
  const password = async about => {
    const was = s.on, ok = await window_(s, { title: s.password ? 'Change your password' : 'Set a password', about: about || (was ? 'Every other device is signed out and needs the new one.' + (s.files.on ? ' A copy of Northstar\'s data folder that was made before now still opens with the old one.' : '') : 'Write it down somewhere safe. Your other devices ask for it the next time you open Northstar there.'), first: true, proof: was, go: was ? 'Save' : 'Turn it on', run: async (p, n) => take(await post('login/password', { password: n, proof: p })) });
    if (ok) say(was ? 'The new password counts from now on.' : 'The sign-in is on. This browser is signed in.'); return ok;
  };
  const nameless = () => s.address.open ? `A passkey needs an address with a name. Open ${s.address.open} at this computer and make it there.` : 'A passkey can\'t be made at this address.';
  async function passkey() {
    if (!can) return say('This browser has no passkeys. Use a password, or another browser.'); if (!s.address.name) return words(says, nameless());
    // Who you are comes first, then the new one: the device asks for a finger or a face each time.
    if (await proof('Add a passkey', `It is made for ${s.address.name} and works only there. Your device asks for your face, your finger or its PIN.`, 'Make a passkey', async p => take(await post('login/add', { passkey: await make(await post('login/ask', { for: 'new' })), proof: p })))) say('Your passkey is here. Next time you can sign in with it.');
  }

  /* ---------- while it is on ---------- */
  const ways = el('div', 'card'), pass = row({ name: 'Password' }), keys = el('div'), add = button('btn', 'Add a passkey for this address', () => passkey().catch(wrong)), where = note('');
  const change = button('small', 'Change', () => password().catch(wrong)); pass.press(change); ways.append(pass.row, keys);
  const keyRows = list(keys, k => k.id, k => {
    const r = row({ cls: 'wide' }), b = button('small', 'Remove', async () => { try { await proof('Remove this passkey?', `Nobody can sign in with it any more. Your device may still offer it: remove it there too.`, 'Remove', async p => take(await post('login/remove', { id: k.id, proof: p }))); } catch (e) { wrong(e); } }); b.setAttribute('aria-label', `Remove the passkey of ${k.name}`); r.press(b);
    return { row: r.row, set(k) { r.say('name', 'Passkey: ' + k.name); r.say('note', dot(k.here ? 'for this address' : `for ${k.at}`, 'used ' + day(k.used))); } };
  });
  const times = el('fieldset', 'choice'), timeRow = el('div', 'choice-row wrap'); times.append(el('legend', null, 'Lock a device that nobody uses'), timeRow);
  for (const [n, t] of [[0, 'Never'], [5, '5 minutes'], [15, '15 minutes'], [60, '1 hour'], [240, '4 hours']]) { const b = button('', t, async () => { if (s.after === n) return; try { take(await post('login/after', { minutes: n })); } catch (e) { wrong(e); } }); b.dataset.m = n; timeRow.append(b); }
  arrows(timeRow, () => [...timeRow.children]); const rested = note('');
  const files = toggle('My password locks my files too', 'After a restart Northstar stays closed until somebody types the password, here or on another device. A passkey can\'t do that. While Northstar runs the files stay open, also after "Lock now". It covers your chats, notes and settings, not your pictures, projects and models.', false, async on => {
    const ok = await proof(on ? 'Lock your files with your password?' : 'Unlock your files?', on ? 'If you forget the password, only your recovery code opens them. Without both, nobody can. A copy of Northstar\'s data folder that was made before now still opens without the password.' : 'Northstar opens them by itself again when this computer starts.', on ? 'Lock them' : 'Unlock them', async p => take(await post('login/files', { on, proof: p })), true);
    if (ok) say(on ? 'Your files are locked with your password from the next start on.' : 'Your files open by themselves again.'); files.disabled = false; files.set(s.files.on);
  });
  const lockCard = el('div', 'card'), why = note(''); lockCard.append(files); const timeCard = el('div', 'card pad'); timeCard.append(times, rested);
  const locks = el('div', 'mg-acts'); locks.append(button('btn main', 'Lock now', () => out(false)), button('btn', 'Sign out every device', () => out(true)));
  async function out(all) { try { await post('login/lock', { all }); try { await caches.delete('northstar-page'); } catch {} location.replace('/login?to=' + encodeURIComponent('/#settings')); } catch (e) { wrong(e); } }
  const head = el('h3', null, 'Signed in'), devices = el('div', 'card');
  const deviceRows = list(devices, d => d.id, d => {
    const r = row(), b = button('small', 'Sign out', async () => { b.disabled = true; try { take(await post('login/device', { id: d.id })); } catch (e) { wrong(e); b.disabled = false; load(); } }); b.setAttribute('aria-label', `Sign out ${d.name}`); if (!d.this) r.press(b);
    return { row: r.row, set(d) { r.say('name', d.name); r.say('note', dot(d.this ? 'This browser' : d.where, `with a ${d.how}`, 'used ' + day(d.used))); } };
  });
  // "Add a device": a code for one new device. It is on this window only, and gone from it when the window closes or the code is over.
  const more = button('btn', 'Add a device', () => invite().catch(wrong));
  async function invite() {
    let c = null; if (!await proof('Add a device', 'A device that is new here needs a code, once. Then it gets a passkey of its own.', 'Show the code', async p => { c = await post('login/invite', { proof: p }); })) return;
    const known = new Set(s.devices.map(d => d.id)), box = el('div', 'mg-body'), says = note('On the new device, open Northstar and type this code. It works once.'), code = el('div', 'sf-code lg-code'), how = el('p', 'note'), acts = el('div', 'sheet-row'), ok = button('btn main', 'Close', () => win.close()), anew = button('btn', 'Make a new code', () => { next = true; win.close(); }); let next = false, missed = 0;
    code.append(...c.code.split('-').map(t => el('b', null, t))); how.setAttribute('role', 'status'); anew.hidden = true; acts.append(anew, ok); box.append(says, code, how, acts); win.title.textContent = 'Add a device'; win.body.replaceChildren(box);
    ask('remote').then(r => { if (r.step === 'on' && r.address) words(says, `On the new device, open ${r.address} and type this code. It works once.`); }).catch(() => {});
    const over = t => { clearInterval(clock); code.querySelectorAll('b').forEach(b => { b.textContent = ''; }); there(code, false); words(how, t); };
    const until = new Date(c.ends).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' }); how.textContent = `It counts until ${until}.`;
    const look = async () => { let v; try { v = await ask('login'); } catch { return; } if (!win.d.open) return; const came = v.devices.find(d => !known.has(d.id)); if (came) { over(`${came.name} is signed in.`); take(v); } else if (v.invite !== c.ends && missed++) { over('This code is over.'); reveal(anew); } }, clock = setInterval(look, 2000);
    win.d.addEventListener('close', () => { clearInterval(clock); box.remove(); load(); if (next) invite().catch(wrong); }, { once: true }); win.open(); ok.focus();
  }
  rest.append(ways, where, add, locks, timeCard, lockCard, why, head, devices, more);

  function draw() {
    for (const b of line.children) b.setAttribute('aria-pressed', b.dataset.k === is());
    words(says, !s.on ? 'A forgotten password can only be turned off at this computer.' : 'After 30 days each device has to sign in again. Code keeps a sign-in of its own.');
    there(rest, s.on, () => hold.append(rest)); if (!s.on) return;
    pass.say('note', s.password ? 'It counts at every address.' : 'You have none. It would be your second way in.'); words(change.querySelector('span'), s.password ? 'Change' : 'Set one'); keyRows.set(s.passkeys);
    add.hidden = !can || !s.address.name || s.passkeys.some(k => k.here); words(where, s.address.name ? 'A passkey works only at the address where it was made, so each device adds its own: open Northstar there, sign in once with your password, and it offers you that device\'s passkey for the next time. Without a password, "Add a device" below shows a code that lets it in.' : nameless());
    for (const b of timeRow.children) b.setAttribute('aria-pressed', +b.dataset.m === s.after); words(rested, s.after ? 'Without a touch, a key or the mouse for that long, a device has to sign in again. Each one counts for itself, and what Northstar is making goes on.' : 'A device stays signed in until you lock it or its 30 days are over.');
    files.set(s.files.on); files.disabled = !s.files.can; words(why, s.files.why); why.hidden = !s.files.why; deviceRows.set(s.devices);
  }
  async function load() { try { s = await ask('login'); if (!card.isConnected) { hold.replaceChildren(card); come(card); } draw(); } catch (e) { if (!s) hold.replaceChildren(trouble('Your sign-in', e, load)); } }
  return { show() { if (m.info.own) load(); } };
} };
