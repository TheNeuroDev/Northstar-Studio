// Northstar's sign-in page (login.html). Afterwards you are where you wanted to go: the page that this one stands in for is loaded again,
// or the one in ?to= (sign-in.js sends you here with it). What it asks: GET /api/v1/login/state, POST in, ask, recover. A passkey belongs to
// one address, so each device makes its own: after the password it is offered here, with one press (POST settings/ask, settings/add). Where
// there is no password, a code from a device that is signed in does the same (Manage > Sign-in > Add a device).
'use strict';
(async () => {
  const $ = id => document.getElementById(id), here = location.pathname === '/login';
  if (window.top !== window) return void window.top.location.replace('/login?to=' + encodeURIComponent(window.top.location.pathname + window.top.location.search));   // a page inside a page
  // Only a page of this very address.
  const to = () => { try { const u = new URL(new URLSearchParams(location.search).get('to') || '/', location.origin); if (u.origin === location.origin && u.pathname !== '/login') return u.pathname + u.search + u.hash; } catch {} return '/'; };
  const go = () => here ? location.replace(to()) : location.reload();
  const says = (t, bad = true) => { clearInterval(clock); $('says').removeAttribute('aria-live'); $('says').textContent = t; $('says').classList.toggle('bad', bad); };
  const lock = is => { for (const b of [$('in'), $('key'), $('join'), $('use'), $('yes'), $('no')]) b.disabled = is; };
  let clock = 0, st = {};
  async function ask(path, body) {
    let r; try { r = await fetch('/api/v1/login/' + path, body ? { method: 'POST', cache: 'no-store', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) } : { cache: 'no-store' }); } catch { throw { text: 'Your computer didn\'t answer. Try again.' }; }
    const d = await r.json().catch(() => ({})); if (!r.ok) throw { text: d.error || 'That didn\'t work. Try again.', wait: d.wait }; return d;
  }
  const time = s => s < 91 ? `${s} second${s === 1 ? '' : 's'}` : `${Math.ceil(s / 60)} minutes`;
  function wait(s, text) {
    const end = Date.now() + s * 1000; lock(true);
    const tick = () => { const n = Math.ceil((end - Date.now()) / 1000); if (n > 0) $('says').textContent = `${text} Try again in ${time(n)}.`.trim(); else { says('', false); lock(false); $(st.password ? 'password' : 'pairing').focus(); } };
    says('', true); tick(); setTimeout(() => $('says').setAttribute('aria-live', 'off'), 500); clock = setInterval(tick, 1000);   // read out once, not every second
  }
  function failed(e) { lock(false); if (e.wait) wait(e.wait, e.text.replace(/ ?Try again in .*$/, '')); else says(e.text || String(e.message || e)); }
  function opened(off) { says(st.files ? 'Opening Northstar. This can take a moment.' : off ? 'The sign-in is off.' : 'You are signed in.', false); go(); }

  const from = t => Uint8Array.from(atob(t.replace(/-/g, '+').replace(/_/g, '/')), c => c.charCodeAt(0));
  const text = b => btoa(String.fromCharCode(...new Uint8Array(b))).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');

  // True: it is on the screen, and its two buttons go on from here. Once you said no, this device isn't asked again (Manage has it too).
  // proof: the password. After a code there is none, and none is asked for: then this passkey is its way in, so an older no doesn't count.
  async function offer(proof) {
    let can = false; try { can = (!proof || localStorage.northstarPasskey !== 'no') && !!window.PublicKeyCredential && await PublicKeyCredential.isUserVerifyingPlatformAuthenticatorAvailable(); } catch {}
    if (!can) return false; const kind = /iPhone|Android.+Mobile/.test(navigator.userAgent) ? 'phone' : /iPad|Android/.test(navigator.userAgent) ? 'tablet' : 'computer';
    $('title').textContent = 'You are signed in'; $('about').textContent = `Next time your face, your finger or the PIN of this ${kind} can open Northstar.${proof || st.password ? ' Your password still works.' : ' Without that it needs a new code when you are signed out.'}`; $('yes').textContent = `Use this ${kind}'s passkey next time`;
    $('ways').hidden = $('lost').hidden = $('help').hidden = true; $('offer').hidden = false; lock(false); $('yes').focus();
    $('no').onclick = () => { try { localStorage.northstarPasskey = 'no'; } catch {} opened(); };
    $('yes').onclick = async () => {
      lock(true); says('', false);
      try {
        const q = await ask('settings/ask', { for: 'new' });
        const c = await navigator.credentials.create({ publicKey: { ...q, challenge: from(q.challenge), user: { ...q.user, id: from(q.user.id) }, excludeCredentials: (q.excludeCredentials || []).map(c => ({ ...c, id: from(c.id) })) } });
        await ask('settings/add', { passkey: { id: text(c.rawId), client: text(c.response.clientDataJSON), attestation: text(c.response.attestationObject) }, proof }); opened();
      } catch (x) { lock(false); says(x.text || 'No passkey was made. Try again, or go on without one.'); }
    };
    return true;
  }
  $('form').onsubmit = async e => {
    e.preventDefault(); if ($('in').disabled) return; lock(true); says('', false);
    const password = $('password').value.normalize('NFC');
    try { const d = await ask('in', { password }); if (!(d.offer && await offer({ password }))) opened(); } catch (x) { failed(x); if (!x.wait) $('password').select(); }
  };
  $('pair').onsubmit = async e => { e.preventDefault(); if ($('join').disabled) return; lock(true); says('', false); try { const d = await ask('in', { code: $('pairing').value }); $('pairing').value = ''; if (!(d.offer && await offer())) opened(); } catch (x) { failed(x); if (!x.wait) $('pairing').select(); } };
  $('have').onclick = () => { $('pair').hidden = false; $('have').hidden = true; $('pairing').focus(); };
  $('key').onclick = async () => {
    lock(true); says('', false);
    try {
      const q = await ask('ask', {});
      const c = await navigator.credentials.get({ publicKey: { ...q, challenge: from(q.challenge), allowCredentials: q.allowCredentials.map(c => ({ ...c, id: from(c.id) })) } });
      await ask('in', { passkey: { id: text(c.rawId), client: text(c.response.clientDataJSON), device: text(c.response.authenticatorData), signature: text(c.response.signature) } }); opened();
    } catch (x) { failed(x.text ? x : { text: st.password ? 'No passkey was used. Try again, or type your password.' : 'No passkey was used. Try again.' }); }
  };
  $('paper').onsubmit = async e => { e.preventDefault(); if ($('use').disabled) return; lock(true); says('', false); try { await ask('recover', { code: $('code').value }); opened(true); } catch (x) { failed(x); } };
  $('show').onclick = () => { const on = $('password').type === 'password'; $('password').type = on ? 'text' : 'password'; $('show').textContent = on ? 'Hide' : 'Show'; $('show').setAttribute('aria-pressed', on); };
  $('lost').onclick = () => { const is = $('help').hidden; $('help').hidden = !is; $('lost').setAttribute('aria-expanded', is); if (is && st.recover) $('code').focus(); };

  try { st = await ask('state'); } catch (e) { says(e.text); setTimeout(() => location.reload(), 5000); return; }
  if (!st.on || st.in) {   // signed in already, or it is off: go on. Not twice in a row, or two answers that don't agree would never end
    let last = 0; try { last = +sessionStorage.northstarIn || 0; sessionStorage.northstarIn = Date.now(); } catch {}
    if (Date.now() - last > 8000) return void location.replace(here ? to() : location.hash ? '/login?to=' + encodeURIComponent(location.pathname + location.search + location.hash) : location.pathname + location.search);
  }
  try { caches.delete('northstar-page'); } catch {}   // what sw.js kept of the page belongs to somebody who is signed in
  const number = /^[\d.]+$|^\[/.test(location.hostname), name = `http://localhost${location.port ? ':' + location.port : ''}`;
  $('form').hidden = !st.password; $('key').hidden = !st.passkey || !window.PublicKeyCredential; $('key').classList.toggle('second', st.password);
  if (st.broken) $('about').textContent = 'Northstar can\'t read its sign-in file, so nobody can sign in right now.';
  else if (st.files) $('about').textContent = 'Your files are locked. Your password opens them.';
  else if (st.elsewhere) { $('about').textContent = number ? 'Your passkey works at ' : `Your passkey belongs to another address, so it can't be used here. Use your password, and it offers you one for this device.`; if (number) { const a = document.createElement('a'); a.href = name + '/'; a.textContent = name; $('about').append(a, '.'); } }
  // No password, and no passkey of this address: a code is the way in.
  const only = !st.broken && !st.files && !st.password && !number && (st.elsewhere || $('key').hidden); $('pair').hidden = !only; $('have').hidden = only || st.broken || st.files;
  if (only) $('about').textContent = 'This device is new here. On a device that is signed in, open Settings, then Sign-in, and press "Add a device". Type its code here.';
  $('paper').hidden = !st.recover; if (st.files) $('use').textContent = 'Open my files and turn the sign-in off';
  $('how').textContent = st.recover ? 'It is the code with 28 letters that you wrote on paper. After that anyone at this computer can open Northstar, until you turn the sign-in on again.' : 'At the computer that Northstar runs on, your recovery code turns the sign-in off. Without one: stop Northstar there, then run this in PowerShell, with the folder that Northstar is in:';
  if (!st.recover) { const c = document.createElement('code'); c.textContent = 'C:\\Northstar\\Engine\\northstar.exe login off --root C:\\Northstar\\Engine'; $('how').append(c); }
  $('main').classList.add('ready'); if (st.wait) wait(st.wait, ''); else if (st.password || only) $(only ? 'pairing' : 'password').focus({ preventScroll: true });
})();
