// Manage > Remote connection: Northstar on your phone, a tablet or another computer, through Tailscale. The steps run on the computer
// itself (engine-room\src\manage\remote.rs); this page shows which one is due, with one button for it, and at the end waits for the phone.
// Map: AGENTS.md "Code map".
import { el, button } from 'kit';
import { live } from 'live';
import { say } from 'say';
import { ask, post, row, words, list, note, copy, come, leave, there, wrong, gap, dot } from 'manage-kit';

const GET = 'https://tailscale.com/download';
const STEPS = [['install', 'Get Tailscale'], ['sign-in', 'Sign in'], ['share', 'Let your devices open Northstar']];
const link = (cls, text, href, press) => { const a = el('a', cls, text); a.href = href; a.target = '_blank'; a.rel = 'noopener noreferrer'; if (press) a.addEventListener('click', press); return a; };
// The drawing of a code that a phone's camera reads (qr.js, a plain script of today's page). Fetched when one is shown.
let maker = null;
function code(text, what) {
  const b = el('div', 'rm-qr'); maker = maker || new Promise((ok, no) => { const s = el('script'); s.src = '/qr.js'; s.onload = ok; s.onerror = no; document.head.append(s); });
  maker.then(() => { const s = QR.svg(text); s.setAttribute('role', 'img'); s.setAttribute('aria-label', what); b.append(s); }).catch(() => { maker = null; b.remove(); }); return b;
}
const ago = at => { const s = (Date.now() - at) / 1000; return s < 90 ? 'opened Northstar just now' : s < 5400 ? `opened Northstar ${Math.round(s / 60)} minutes ago` : `opened Northstar at ${new Date(at).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })}`; };

export default { id: 'remote', title: 'Remote connection', make(body, m, sec) {
  const none = gap(body, 'Your remote connection'); let r = null, was = '', wants = 0, timer = 0, ends = false, held = false, seen = !!m.info.own;
  sec.show(seen);
  body.append(note('Open Northstar on your phone, a tablet or another computer, wherever you are. It uses Tailscale, a free service that connects your own devices with each other privately over the internet. Nobody else can reach Northstar. You need an account with Tailscale.'));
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
  const page = (text, url, how) => { const d = el('div', 'rm-pair'), t = el('div', 'rm-in'); t.append(note(text), acts(link('btn main', how, url), does('Cancel', 'stop', 'btn'))); d.append(code(url, 'A code for your phone\'s camera that opens this page of Tailscale\'s'), t); return d; };
  function steps() {
    const b = r.busy, l = r.link, k = r.step === 'install' ? 'install' : ['share', 'taken'].includes(r.step) || b === 'share' ? 'share' : 'sign-in', do_ = nodes => due(k, [k, r.here, b, l, r.step, r.taken].join(), nodes);
    if (!r.here) return do_(() => [note('Do this at the computer that runs Northstar.')]);
    if (k === 'install') return do_(() => b
      ? [note('Install it from Tailscale\'s page. Windows asks for an administrator. This goes on by itself as soon as it is there.'), acts(link('btn', 'Open Tailscale\'s page again', GET))]
      : [note('Its own page opens in a new window. Download it there and run it.'), acts(link('btn main', 'Get Tailscale', GET, () => press('install')))]);
    if (k === 'share') return do_(() =>
      l ? [page('Tailscale has to allow this once for your devices: open its page and press Enable. Then this goes on by itself.', l, 'Open Tailscale\'s page')]
      : b ? [note('One moment.')]
      : r.step === 'taken' ? [note(`This computer already shares something else at its Tailscale address (${r.taken}). Northstar doesn't take its place. End that one, or give it another port, then try again.`), acts(button('btn', 'Look again', load))]
      : [note(`Only devices signed in to your own Tailscale account can open it. The address has this computer's name in it${r.name ? ` (${r.name})` : ''}, and Tailscale puts that in a public list of web certificates. If the name is private, change it in Windows first.`), acts(does('Share with my devices', 'share'))]);
    do_(() =>
      l ? [page('Sign in on Tailscale\'s page, here or on your phone. A new account is made there too, and its terms are between you and Tailscale.', l, 'Open the sign-in page')]
      : b ? [note('One moment.')]
      : r.step === 'approve' ? [note('Your Tailscale account has to let this computer in first. That is on Tailscale\'s page, under Machines.'), acts(link('btn main', 'Open Machines', 'https://login.tailscale.com/admin/machines'))]
      : r.step === 'start' ? [note('Tailscale is switched off on this computer.'), acts(does('Turn it on', 'sign-in'))]
      : r.step === 'sign-in' ? [note('Its sign-in page opens from here. You sign in there, not in Northstar.'), acts(does('Sign in', 'sign-in'))]
      : [note(r.step === 'wait' ? 'Tailscale is starting.' : 'Tailscale doesn\'t answer as it should.'), acts(button('btn', 'Look again', load))]);
  }

  /* ---------- it is on ---------- */
  const on = el('div', 'mg-body'), pair = el('div', 'card pad rm-pair'), side = el('div', 'rm-in'), addr = copy(''), found = el('p', 'rm-found'), askBtn = button('small', 'Check another device', () => press('check'));
  let qr = null; const how = el('ol', 'rm-how'); for (const t of ['On your phone, get Tailscale and sign in with the same account.', 'Scan this code with its camera, or type the address.', 'Add the page to your Home Screen. Then Northstar opens like an app.']) how.append(el('li', null, t));
  found.setAttribute('role', 'status'); found.tabIndex = -1; const fr = el('div', 'rm-check'); fr.append(found, askBtn); side.append(how, addr, fr); pair.append(side);
  const codeRow = row({ name: 'Code on your devices', note: 'It has an address of its own there, behind Code\'s sign-in.' });
  const devCard = el('div', 'card'), devHead = el('h3', null, 'Your devices'), devNone = note('No other device of yours is in your Tailscale network yet.');
  const devs = list(devCard, d => d.k, () => { const x = row(); return { row: x.row, set(d) { x.name.textContent = d.name; x.say('note', dot(d.kind === 'device' ? '' : d.kind, d.at && ago(d.at))); x.say('side', d.online ? 'Connected' : 'Not connected'); } }; });
  const off = button('btn', 'Turn off', async () => { await press('stop', off); off.disabled = false; });
  const offRow = el('div', 'mg-acts'), far = note('You can turn this off at the computer that runs Northstar.'); offRow.append(off);
  on.append(pair, codeRow.row, devHead, devCard, devNone, offRow, far); codeRow.row.classList.add('card');
  function drawOn() {
    if (addr.is !== r.address) { addr.is = r.address; addr.set(r.address); qr?.remove(); pair.prepend(qr = code(r.address, 'A code for your phone\'s camera that opens Northstar')); }
    qr.hidden = how.hidden = !r.here;   // who came from afar knows the way
    words(found, r.phone ? `Your ${r.phone.kind} is connected.` : r.waits ? 'Waiting for your phone. This changes by itself when it opens the page.' : 'It is on. Your devices can open Northstar.'); found.dataset.is = r.phone ? 'good' : r.waits ? 'waits' : ''; askBtn.hidden = r.waits;
    codeRow.row.hidden = r.code === 'on' || r.busy === 'share'; codeRow.say('note', r.code === 'taken' ? 'Something else on this computer uses port 8443, so Code can\'t be opened from afar. Everything else can.' : 'Code has an address of its own, and that isn\'t shared yet.');
    if (r.code === 'off' && r.here && !codeRow.acts.children.length) codeRow.press(does('Share Code too', 'share', 'small main')); if (r.code !== 'off' || !r.here) codeRow.press(); for (const b of codeRow.acts.children) b.disabled = !!r.busy;
    devs.set(r.devices.map((d, i, l) => ({ ...d, k: d.name + l.slice(0, i).filter(x => x.name === d.name).length }))); devCard.hidden = !r.devices.length; devNone.hidden = !!r.devices.length; offRow.hidden = !r.here; far.hidden = r.here; off.disabled = !!r.busy;
  }

  /* ---------- news ---------- */
  function draw() {
    if (!!r.own !== seen) sec.show(seen = !!r.own); if (!r.own) return;
    const t = r.funnel ? 'Something on this computer is open to the whole internet through Tailscale\'s Funnel. Northstar never uses that. Turn it off on Tailscale\'s page, or with "tailscale funnel reset" on this computer.' : r.step === 'taken' ? '' : r.error;
    if (t !== was) { const first = !was; was = t; if (t) { const d = r.details; trouble.replaceChildren(el('p', null, t), ...(d && !r.funnel ? [button('small', 'Show details', () => say(t, { kind: 'error', details: d }))] : [])); if (first) { trouble.hidden = false; come(trouble); } } else trouble.hidden = true; }
    const isOn = r.step === 'on', to = isOn ? on : ol; if (isOn) drawOn(); else steps();
    if (main.now !== to) { const old = main.now; main.now = to; (old ? leave(old) : Promise.resolve()).then(() => { if (main.now === to) { there(to, true, () => main.append(to)); if (isOn && lost()) found.focus({ preventScroll: true }); } }); }
  }
  function take(v) {
    none.over();
    r = v; draw(); clearTimeout(timer);
    if (ends && !r.busy) { ends = false; if (r.step === 'share' && !r.error) say('The remote connection is off. Your devices can\'t open Northstar any more.', { action: { label: 'Turn it on again', run: () => press('share') } }); }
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
