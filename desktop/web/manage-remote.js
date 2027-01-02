// Settings > Remote access: Northstar on your phone, a tablet or another computer, through Tailscale. The steps run on the computer
// itself (engine-room\src\manage\remote.rs); this page shows which one is due, with one button for it, and at the end waits for the phone.
// Map: AGENTS.md "Code map".
import { el, button } from 'kit';
import { live } from 'live';
import { say } from 'say';
import { ask, post, row, words, list, note, copy, come, leave, there, wrong, gap, dot } from 'manage-kit';

const GET = 'https://tailscale.com/download';
const STEPS = [['install', 'Get Tailscale'], ['sign-in', 'Sign in'], ['share', 'Allow your devices']];
const link = (cls, text, href, press) => { const a = el('a', cls, text); a.href = href; a.target = '_blank'; a.rel = 'noopener noreferrer'; if (press) a.addEventListener('click', press); return a; };
// The drawing of a code that a phone's camera reads (qr.js, a plain script of today's page). Fetched when one is shown.
let maker = null;
function code(text, what) {
  const b = el('div', 'rm-qr'); maker = maker || new Promise((ok, no) => { const s = el('script'); s.src = '/qr.js'; s.onload = ok; s.onerror = no; document.head.append(s); });
  maker.then(() => { const s = QR.svg(text); s.setAttribute('role', 'img'); s.setAttribute('aria-label', what); b.append(s); }).catch(() => { maker = null; b.remove(); }); return b;
}
const ago = at => { const s = (Date.now() - at) / 1000; return s < 90 ? 'last seen just now' : s < 5400 ? `last seen ${Math.round(s / 60)} minutes ago` : `last seen at ${new Date(at).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })}`; };

export default { id: 'remote', title: 'Remote access', make(body, m, sec) {
  const none = gap(body, 'Remote access'); let r = null, was = '', wants = 0, timer = 0, ends = false, held = false, seen = !!m.info.own;
  sec.show(seen);
  body.append(note('Access Northstar from your other devices through Tailscale, a private encrypted network between devices on your account. Requires a free Tailscale account. No port is opened to the internet.'));
  const trouble = el('div', 'rm-bad'), main = el('div', 'rm-main'); trouble.hidden = true; trouble.setAttribute('role', 'alert'); body.append(trouble, main);
  const press = async (what, b) => { if (b) b.disabled = true; const n = ++wants; held = !!b; ends = what === 'stop' && !!r && r.step === 'on'; try { const v = await post('remote', { do: what }); if (n === wants) take(v); } catch (e) { wrong(e); load(); } if (b) b.disabled = false; };
  const does = (text, what, cls = 'btn main') => { const b = button(cls, text, () => press(what, b)); return b; };

  const lost = () => held && document.activeElement === document.body;   // the button you pressed is gone: the keyboard goes on where it goes on

  /* ---------- the steps ---------- */
  const ol = el('ol', 'card rm-steps'), step = {};
  for (const [k, name] of STEPS) { const li = el('li'), t = el('div', 'rm-t'), b = el('b', null, name), box = el('div', 'rm-do'), done = el('span', 'sr-only'); li.tabIndex = -1; t.append(b, done, box); li.append(el('i', 'rm-n'), t); ol.append(li); step[k] = { li, box, done, is: '' }; }
  // What stands under the step that is due. A new one comes only when the old one is gone, and nothing is redrawn while it is the same.
  function due(k, key, nodes) {
    const at = STEPS.findIndex(s => s[0] === k);
    STEPS.forEach(([n], i) => {
      const s = step[n], to = i === at ? key : ''; s.li.dataset.is = i < at ? 'done' : i === at ? 'now' : 'later'; if (i === at) s.li.setAttribute('aria-current', 'step'); else s.li.removeAttribute('aria-current');
      s.done.textContent = i < at ? 'Done' : '';
      if (s.is === to) return; s.is = to; const old = [...s.box.children], had = s.box.contains(document.activeElement);
      Promise.all(old.map(n => leave(n))).then(() => { if (s.is !== to || !to) return; const d = el('div', 'rm-in'); d.append(...nodes()); s.box.append(d); come(d); if (had || lost()) (d.querySelector('button, a') || s.li).focus({ preventScroll: true }); });
    });
  }
  const acts = (...l) => { const d = el('div', 'mg-acts'); d.append(...l); return d; };
  const page = (text, url, how) => { const d = el('div', 'rm-pair'), t = el('div', 'rm-in'); t.append(note(text), acts(link('btn main', how, url), does('Cancel', 'stop', 'btn'))); d.append(code(url, 'QR code for this Tailscale page'), t); return d; };
  function steps() {
    const b = r.busy, l = r.link, k = r.step === 'install' ? 'install' : ['share', 'taken'].includes(r.step) || b === 'share' ? 'share' : 'sign-in', do_ = nodes => due(k, [k, r.here, b, l, r.step, r.taken].join(), nodes);
    if (!r.here) return do_(() => [note('Available only on the PC that runs Northstar.')]);
    if (k === 'install') return do_(() => b
      ? [note('Install Tailscale from its page. Windows asks for administrator permission. Setup continues automatically.'), acts(link('btn', 'Reopen the download page', GET))]
      : [note('The Tailscale page opens in the browser. Download and run the installer.'), acts(link('btn main', 'Get Tailscale', GET, () => press('install')))]);
    if (k === 'share') return do_(() =>
      l ? [page('Tailscale requires a one-time approval for your devices. Press Enable on its page; setup then continues.', l, 'Open the Tailscale page')]
      : b ? [note('One moment.')]
      : r.step === 'taken' ? [note(`Another service already uses this PC's Tailscale address (${r.taken}). Stop it or assign it another port, then try again.`), acts(button('btn', 'Check again', load))]
      : [note(`Only devices signed in to your Tailscale account can connect. The address contains this PC's name${r.name ? ` (${r.name})` : ''}, which is published in the public certificate log. To keep the name private, change it in Windows first.`), acts(does('Share with my devices', 'share'))]);
    do_(() =>
      l ? [page('Sign in on Tailscale\'s page. New accounts are created there, under Tailscale\'s own terms.', l, 'Open the sign-in page')]
      : b ? [note('One moment.')]
      : r.step === 'approve' ? [note('This PC needs approval in your Tailscale account, under Machines.'), acts(link('btn main', 'Open Machines', 'https://login.tailscale.com/admin/machines'))]
      : r.step === 'start' ? [note('Tailscale is stopped on this PC.'), acts(does('Turn on', 'sign-in'))]
      : r.step === 'sign-in' ? [note('Opens Tailscale\'s sign-in page.'), acts(does('Sign in', 'sign-in'))]
      : [note(r.step === 'wait' ? 'Tailscale is starting.' : 'Tailscale is not responding correctly.'), acts(button('btn', 'Check again', load))]);
  }

  /* ---------- it is on ---------- */
  const on = el('div', 'mg-body'), pair = el('div', 'card pad rm-pair'), side = el('div', 'rm-in'), addr = copy(''), found = el('p', 'rm-found'), askBtn = button('small', 'Test another device', () => press('check'));
  let qr = null; const how = el('ol', 'rm-how'); for (const t of ['Install Tailscale on the phone and sign in with the same account.', 'Scan the code with the camera, or enter the address.', 'Add the page to the Home Screen to open Northstar as an app.']) how.append(el('li', null, t));
  found.setAttribute('role', 'status'); found.tabIndex = -1; const fr = el('div', 'rm-check'); fr.append(found, askBtn); side.append(how, addr, fr); pair.append(side);
  const codeRow = row({ name: 'Code on your devices', note: 'Uses a separate address, protected by Code\'s sign-in.' });
  const devCard = el('div', 'card'), devHead = el('h3', null, 'Your devices'), devNone = note('No other devices in your Tailscale network.');
  const devs = list(devCard, d => d.k, () => { const x = row(); return { row: x.row, set(d) { x.name.textContent = d.name; x.say('note', dot(d.kind === 'device' ? '' : d.kind, d.at && ago(d.at))); x.say('side', d.online ? 'Connected' : 'Not connected'); } }; });
  const off = button('btn', 'Turn off', async () => { await press('stop', off); off.disabled = false; });
  const offRow = el('div', 'mg-acts'), far = note('Can be turned off only on the PC that runs Northstar.'); offRow.append(off);
  on.append(pair, codeRow.row, devHead, devCard, devNone, offRow, far); codeRow.row.classList.add('card');
  function drawOn() {
    if (addr.is !== r.address) { addr.is = r.address; addr.set(r.address); qr?.remove(); pair.prepend(qr = code(r.address, 'QR code for the address of Northstar')); }
    qr.hidden = how.hidden = !r.here;   // who came from afar knows the way
    words(found, r.phone ? `Your ${r.phone.kind} is connected.` : r.waits ? r.here ? 'Waiting for a connection from the phone.' : 'Waiting for a connection from another device.' : 'Your devices can open Northstar.'); found.dataset.is = r.phone ? 'good' : r.waits ? 'waits' : ''; askBtn.hidden = r.waits;
    codeRow.row.hidden = r.code === 'on' || r.busy === 'share'; codeRow.say('note', r.code === 'taken' ? 'Port 8443 is in use, so Code is not available remotely. All other features are.' : 'Code uses a separate address that is not shared yet.');
    if (r.code === 'off' && r.here && !codeRow.acts.children.length) codeRow.press(does('Share Code', 'share', 'small main')); if (r.code !== 'off' || !r.here) codeRow.press(); for (const b of codeRow.acts.children) b.disabled = !!r.busy;
    devs.set(r.devices.map((d, i, l) => ({ ...d, k: d.name + l.slice(0, i).filter(x => x.name === d.name).length }))); devCard.hidden = !r.devices.length; devNone.hidden = !!r.devices.length; offRow.hidden = !r.here; far.hidden = r.here; off.disabled = !!r.busy;
  }

  /* ---------- news ---------- */
  function draw() {
    if (!!r.own !== seen) sec.show(seen = !!r.own); if (!r.own) return;
    const t = r.funnel ? 'A service on this PC is open to the internet through Tailscale Funnel. Northstar does not use Funnel. Turn it off on Tailscale\'s page, or run "tailscale funnel reset".' : r.step === 'taken' ? '' : r.error;
    if (t !== was) { const first = !was; was = t; if (t) { const d = r.details; trouble.replaceChildren(el('p', null, t), ...(d && !r.funnel ? [button('small', 'Show details', () => say(t, { kind: 'error', details: d }))] : [])); if (first) { trouble.hidden = false; come(trouble); } } else trouble.hidden = true; }
    const isOn = r.step === 'on', to = isOn ? on : ol; if (isOn) drawOn(); else steps();
    if (main.now !== to) { const old = main.now; main.now = to; (old ? leave(old) : Promise.resolve()).then(() => { if (main.now === to) { there(to, true, () => main.append(to)); if (isOn && lost()) found.focus({ preventScroll: true }); } }); }
  }
  function take(v) {
    none.over();
    r = v; draw(); clearTimeout(timer);
    if (ends && !r.busy) { ends = false; if (r.step === 'share' && !r.error) say('Remote access is off. Your devices can no longer open Northstar.', { action: { label: 'Turn on again', run: () => press('share') } }); }
    if (r.own && !r.busy && !['on', 'share', 'taken', 'install'].includes(r.step)) timer = setTimeout(again, 5000);   // what somebody does in Tailscale itself, Northstar isn't told
  }
  const again = () => { if (!sec.shows) return; if (document.hidden) timer = setTimeout(again, 5000); else load(); };
  async function load() { const n = ++wants; try { const v = await ask('remote', { ms: 30000 }); if (n === wants) take(v); } catch (e) { if (!r && n === wants) none.fail(e, load); } }
  let heard = '';
  return {
    show() { sec.shows = true; return load(); }, hide() { sec.shows = false; clearTimeout(timer); },
    live(kind) { if (kind !== 'manage') return; const now = JSON.stringify(live.manage.remote || null); if (now !== heard) { heard = now; load(); } },
  };
} };
