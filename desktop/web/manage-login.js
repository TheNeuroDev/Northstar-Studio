// Manage > Sign-in: nothing, a password or a passkey before Northstar opens, on every device and on this computer too. Which devices are
// signed in, "Lock now", and "Password locks files too". Whatever makes it weaker or stronger asks once more who you are, in the same
// window. Program: engine-room\src\login\settings.rs. The page before you are in: login.html. Map: AGENTS.md "Code map".
import { el, button, arrows, sheet } from 'kit';
import { say } from 'say';
import { ask, post, row, words, list, toggle, note, come, there, trouble, wrong, dot } from 'manage-kit';

const from = t => Uint8Array.from(atob(t.replace(/-/g, '+').replace(/_/g, '/')), c => c.charCodeAt(0));
const text = b => btoa(String.fromCharCode(...new Uint8Array(b))).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
const ids = l => (l || []).map(c => ({ ...c, id: from(c.id) }));
// The two questions to the device, and its answers as the program reads them.
async function make(q) { const c = await navigator.credentials.create({ publicKey: { ...q, challenge: from(q.challenge), user: { ...q.user, id: from(q.user.id) }, excludeCredentials: ids(q.excludeCredentials) } }); return { id: text(c.rawId), client: text(c.response.clientDataJSON), attestation: text(c.response.attestationObject) }; }
async function show(q) { const c = await navigator.credentials.get({ publicKey: { ...q, challenge: from(q.challenge), allowCredentials: ids(q.allowCredentials) } }); return { id: text(c.rawId), client: text(c.response.clientDataJSON), device: text(c.response.authenticatorData), signature: text(c.response.signature) }; }
const CSS = '.lg-field { display: grid; gap: 6px; font-weight: 600; } .lg-field input { min-height: 2.75rem; min-width: 0; padding: 0 12px; border: 1px solid var(--line-2); border-radius: 12px; background: var(--panel-2); color: var(--text); font: 400 1rem var(--sans); } #signin .note.bad { min-height: 1.45em; }';   // for manage.css, once this lies beside it
const day = at => { const d = new Date(at), now = new Date(), t = d.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' }); return d.toDateString() === now.toDateString() ? `today at ${t}` : d.toDateString() === new Date(now - 864e5).toDateString() ? `yesterday at ${t}` : 'on ' + d.toLocaleDateString(undefined, { day: 'numeric', month: 'long', ...(d.getFullYear() === now.getFullYear() ? {} : { year: 'numeric' }) }); };

export default { id: 'login', title: 'Sign-in', make(body, m, sec) {
  let s = null, can = !!window.PublicKeyCredential; sec.show(!!m.info.own);
  document.head.append(el('style', null, CSS));
  const hold = el('div'), rest = el('div', 'mg-body'); body.append(note('Without a sign-in, anyone at this computer while it is unlocked can open Northstar and read everything in it. With one, every device asks first, this computer too.'), hold);

  /* ---------- the window: who are you, a new password ---------- */
  // o: { title, about, first (a new password is typed too), proof (it asks who you are), typed (only the password will do), go: the button, run(proof, new password) }. True when it was done.
  let win = null;
  function window_(o) {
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
  const proof = (title, about, go, run, typed) => window_({ title, about, go, run, typed, proof: s.on });
  const take = v => { s = v; draw(); };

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
    const was = s.on, ok = await window_({ title: s.password ? 'Change your password' : 'Set a password', about: about || (was ? 'Every other device is signed out and needs the new one.' : 'Write it down somewhere safe. Your other devices ask for it the next time you open Northstar there.'), first: true, proof: was, go: was ? 'Save' : 'Turn it on', run: async (p, n) => take(await post('login/password', { password: n, proof: p })) });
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
  const files = toggle('My password locks my files too', 'After each start Northstar opens only once somebody typed the password. A passkey can\'t do that. It covers chats, notes and settings, not your pictures, projects and models, and not older copies of Northstar\'s folder.', false, async on => {
    const ok = await proof(on ? 'Lock your files with your password?' : 'Unlock your files?', on ? 'If you forget the password, only your recovery code opens them. Without both, nobody can.' : 'Northstar opens them by itself again when this computer starts.', on ? 'Lock them' : 'Unlock them', async p => take(await post('login/files', { on, proof: p })), true);
    if (ok) say(on ? 'Your files are locked with your password from the next start on.' : 'Your files open by themselves again.'); files.disabled = false; files.set(s.files.on);
  });
  const lockCard = el('div', 'card'), why = note(''); lockCard.append(files);
  const locks = el('div', 'mg-acts'); locks.append(button('btn main', 'Lock now', () => out(false)), button('btn', 'Sign out every device', () => out(true)));
  async function out(all) { try { await post('login/lock', { all }); try { await caches.delete('northstar-page'); } catch {} location.replace('/login?to=' + encodeURIComponent('/#manage')); } catch (e) { wrong(e); } }
  const head = el('h3', null, 'Signed in'), devices = el('div', 'card');
  const deviceRows = list(devices, d => d.id, d => {
    const r = row(), b = button('small', 'Sign out', async () => { b.disabled = true; try { take(await post('login/device', { id: d.id })); } catch (e) { wrong(e); b.disabled = false; load(); } }); b.setAttribute('aria-label', `Sign out ${d.name}`); if (!d.this) r.press(b);
    return { row: r.row, set(d) { r.say('name', d.name); r.say('note', dot(d.this ? 'This browser' : d.where, `with a ${d.how}`, 'used ' + day(d.used))); } };
  });
  rest.append(ways, where, add, locks, lockCard, why, head, devices);

  function draw() {
    for (const b of line.children) b.setAttribute('aria-pressed', b.dataset.k === is());
    words(says, !s.on ? 'A forgotten password can only be turned off at this computer.' : 'A device that isn\'t used for 30 days has to sign in again. Code keeps a sign-in of its own.');
    there(rest, s.on, () => hold.append(rest)); if (!s.on) return;
    pass.say('note', s.password ? 'It counts at every address.' : 'You have none. It would be your second way in.'); words(change.querySelector('span'), s.password ? 'Change' : 'Set one'); keyRows.set(s.passkeys);
    add.hidden = !can || !s.address.name || s.passkeys.some(k => k.here); words(where, s.address.name ? 'A passkey belongs to one address, so your phone and this computer each need one of their own.' : nameless());
    files.set(s.files.on); files.disabled = !s.files.can; words(why, s.files.why); why.hidden = !s.files.why; deviceRows.set(s.devices);
  }
  async function load() { try { s = await ask('login'); if (!card.isConnected) { hold.replaceChildren(card); come(card); } draw(); } catch (e) { if (!s) hold.replaceChildren(trouble('Your sign-in', e, load)); } }
  return { show() { if (m.info.own) load(); } };
} };
