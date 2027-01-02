// Settings > Remote access, Phone notifications: straight from Northstar (Web Push), beside today's pings through ntfy. This page signs the device up
// that it is open on, sends a test, and runs the three-day delivery test that decides whether ntfy can go. What you hear about and the quiet hours
// are the settings of today's pings (/gw/notify). Program: engine-room\src\manage\push.rs, on the phone sw.js. Map: AGENTS.md "Code map".
import { el, button } from 'kit';
import { live } from 'live';
import { ask, post, row, words, list, note, toggle, twice, bar, come, leave, there, wrong, trouble, dot, many } from 'manage-kit';
import { net, offline } from 'manage-network';

const ua = navigator.userAgent, IPAD = /iPad/.test(ua) || (/Macintosh/.test(ua) && navigator.maxTouchPoints > 1), IOS = /iPhone|iPod/.test(ua) || IPAD;
const NAME = IPAD ? 'iPad' : IOS ? 'iPhone' : /Android/.test(ua) ? (/Mobile/.test(ua) ? 'Android phone' : 'Android tablet') : /Windows/.test(ua) ? 'Windows computer' : /Macintosh/.test(ua) ? 'Mac' : 'Device';
const home = () => matchMedia('(display-mode: standalone)').matches || navigator.standalone === true;   // opened from the Home Screen
const can = () => isSecureContext && 'serviceWorker' in navigator && 'PushManager' in window && 'Notification' in window;
const today = t => new Date(t).toDateString() === new Date().toDateString(), clock = t => new Date(t).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
const when = t => (today(t) ? '' : new Date(t).toLocaleDateString([], { weekday: 'long' }) + ' ') + clock(t), date = t => new Date(t).toLocaleDateString([], { day: 'numeric', month: 'long' });
const took = ms => ms < 1000 ? 'less than a second' : ms < 90e3 ? many(Math.round(ms / 1000), 'second') : ms < 90 * 60e3 ? many(Math.round(ms / 60e3), 'minute') : many(Math.round(ms / 36e5), 'hour');
const bytes = t => Uint8Array.from(atob(t.replace(/-/g, '+').replace(/_/g, '/')), c => c.charCodeAt(0));
const acts = (...l) => { const d = el('div', 'mg-acts'); d.append(...l); return d; };

export default { id: 'pings', title: 'Phone notifications', make(body, m, sec) {
  let v = null, me = '', set = null, seen = !!m.info.own, wants = 0, timer = 0, heard = null; sec.show(seen);
  body.append(note('Sends finished jobs and requests to the phone while Northstar is closed there. Delivery uses Apple\'s or Google\'s push service; the content is end-to-end encrypted.'));
  // A part of this section that shows one thing at a time: what is there goes first, then the next one comes. The same again: nothing moves.
  const part = () => { const b = el('div', 'mg-body'); b.tabIndex = -1; b.is = ''; body.append(b); return b; };
  function show(b, key, nodes) {
    if (b.is === key) return; const first = !b.is, had = b.contains(document.activeElement); b.is = key;
    Promise.all([...b.children].map(n => leave(n))).then(() => { if (b.is !== key) return; const l = nodes(); b.replaceChildren(...l); if (!first) l.forEach(n => come(n)); if (had) (b.querySelector('button, a, select') || b).focus({ preventScroll: true }); });
  }
  const bad = part(), here = part(), devCard = el('div', 'card'), kinds = part(), trial = part();

  /* ---------- this device ---------- */
  const steps = l => { const c = el('div', 'card pad'), o = el('ol', 'rm-how'); for (const t of l) { const li = el('li'); li.append(...[t].flat()); o.append(li); } c.append(o); return c; };
  function drawHere() {
    const mine = v.devices.some(d => d.id === me), add = 'Press Share, then Add to Home Screen.', last = 'Open Northstar from the Home Screen, return here and press Turn on.';
    const ios = note('iPhone requires iOS 16.4 or later. On Android, open the address in Chrome and press Turn on.');
    if (offline()) return show(here, 'offline', () => [note('Unavailable in Offline first: delivery requires Apple\'s or Google\'s push service. Notices still appear on this PC and inside Northstar.')]);
    if (mine) return show(here, 'mine', () => [note(`This ${NAME} receives notifications.`)]);
    if (m.info.here) return show(here, 'at the computer ' + v.address, () => [steps([...(v.address ? [] : [['Turn on ', button('small', 'Remote access', () => m.jump('remote')), ' on this PC.']]), `On your iPhone, open ${v.address || 'the address shown there'} in Safari.`, add, last]), ios]);
    if (IOS && !home()) return show(here, 'safari', () => [steps([add, last]), note('iPhone requires iOS 16.4 or later and Northstar on the Home Screen.')]);
    if (!can()) return show(here, 'no', () => [note(isSecureContext ? IOS ? 'Requires iOS 16.4 or later.' : 'This browser does not support notifications. Use another one.' : 'Available only at the https address shown in Remote access.')]);
    if (Notification.permission === 'denied') return show(here, 'denied', () => [note(IOS ? 'Notifications are blocked on this phone. Allow them in its settings under Notifications, Northstar.' : 'Notifications are blocked in this browser. Allow them in the site settings.')]);
    show(here, 'can', () => { const b = button('btn main', `Turn on for this ${NAME}`, () => turnOn(b)); return [acts(b)]; });
  }
  net.hear.add(() => { if (v && v.own) drawHere(); });   // another account is told nothing but that
  async function turnOn(b) {
    b.disabled = true;
    try {
      if (await Notification.requestPermission() !== 'granted') { b.disabled = false; return drawHere(); }   // first of all: an iPhone asks only right after a press
      const reg = await Promise.race([navigator.serviceWorker.ready, new Promise((_, no) => setTimeout(no, 10000, new Error('The helper of this page did not start.')))]);
      await (await reg.pushManager.getSubscription())?.unsubscribe();   // one that your computer doesn't know any more
      const s = await reg.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: bytes(v.key) }), j = s.toJSON();
      const n = ++wants, r = await post('pings', { do: 'on', endpoint: j.endpoint, p256dh: j.keys.p256dh, auth: j.keys.auth, name: NAME }); await own(); if (n === wants) take(r);
    } catch (e) { wrong(e, 'This device could not be registered. Reload the page and try again.'); }
    b.disabled = false;
  }
  // Which of them this one is. Your computer names a device by its address at Apple or Google, never the address itself.
  async function own() {
    try { const s = can() && await (await navigator.serviceWorker.getRegistration())?.pushManager.getSubscription(); me = s ? [...new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(s.endpoint)))].slice(0, 6).map(b => b.toString(16).padStart(2, '0')).join('') : ''; } catch (e) { console.error(e); me = ''; }
  }
  const press = async o => { const n = ++wants; try { const r = await post('pings', o); if (n === wants) take(r); } catch (e) { wrong(e); } };

  /* ---------- your devices ---------- */
  const says = d => d.test ? d.test.why ? `The test could not be sent. ${d.test.why}` : d.test.ms != null ? `Test delivered after ${took(d.test.ms)}.` : `Test sent${d.by ? ` through ${d.by}` : ''}.` : d.trouble ? `The last notification could not be sent. ${d.trouble}` : dot(`Active since ${date(d.added)}`, d.came ? `last delivered ${when(d.came)}` : '');
  const devs = list(devCard, d => d.id, d => {
    const r = row({ cls: 'wide' }), t = button('small', 'Send a test', async () => { t.disabled = true; await press({ do: 'test', id: d.id }); t.disabled = false; });
    const off = twice('Turn off', null, async () => { if (d.id === me) try { await (await (await navigator.serviceWorker.getRegistration())?.pushManager.getSubscription())?.unsubscribe(); } catch {} await press({ do: 'off', id: d.id }); }, { again: 'Press again to turn off', cls: 'small' });
    r.press(t, off); r.note.setAttribute('role', 'status'); return { row: r.row, set(d) { r.name.textContent = d.id === me ? `This ${d.name}` : d.name; r.say('note', says(d)); } };
  });

  /* ---------- what you hear about: the settings of today's pings ---------- */
  async function settings() {
    try { set = await ask('/gw/notify'); if (!set.quiet) throw new Error('no settings'); } catch (e) { return show(kinds, 'gap', () => [trouble('Notify about', e, () => { kinds.is = ' '; settings(); })]); }
    show(kinds, 'there', () => {
      const put = async o => { set = await post('/gw/notify', o); }, c = el('div', 'card'), q = el('div', 'card'), times = el('div', 'pn-times');
      for (const [k, label] of Object.entries(set.labels || {})) c.append(toggle(label, k === 'agent' && !set.on ? 'Requires ntfy notifications.' : '', set.types[k], on => put({ types: { [k]: on } })));
      c.append(toggle('Include details', 'Includes chat titles, prompts and project names. Visible on the lock screen.', set.details, on => put({ details: on })));
      const at = (k, name) => { const l = el('label', null, name), i = el('input'); i.type = 'time'; i.value = set.quiet[k]; i.onchange = async () => { if (i.value) try { await put({ quiet: { [k]: i.value } }); } catch (e) { i.value = set.quiet[k]; wrong(e); } }; l.append(i); return l; };
      times.append(at('from', 'From'), at('to', 'To'));
      q.append(toggle('Quiet hours', 'Notifications arrive silently.', set.quiet.on, async on => { await put({ quiet: { on } }); there(times, on, () => q.append(times)); })); if (set.quiet.on) q.append(times);
      return [el('h3', null, 'Notification types'), c, q, note('ntfy notifications use the same settings.')];
    });
  }

  /* ---------- the trial ---------- */
  const T = {};   // the parts of a trial that is under way, there to be changed
  function drawTrial() {
    const t = v.trial, on = t && ['runs', 'waits'].includes(t.state), ds = v.devices.map(d => d.id).join();
    if (!v.devices.length && !t) return show(trial, 'none', () => []);
    if (!on) return show(trial, ['rest', ds, me, t && [t.from, t.state, t.came, t.missing.length]].join(), () => {
      const pick = el('select'), start = button(t ? 'btn' : 'btn main', t ? 'Start again' : 'Start delivery test', async () => { start.disabled = true; await press({ do: 'trial', id: pick.value }); start.disabled = false; });
      for (const d of v.devices) { const o = el('option', null, d.id === me ? `This ${d.name}` : `${d.name}, active since ${date(d.added)}`); o.value = d.id; pick.append(o); } if (v.devices.some(d => d.id === me)) pick.value = me; pick.setAttribute('aria-label', 'Which device'); pick.hidden = v.devices.length < 2;
      return [el('h3', null, 'Delivery test'), ...(t ? [result(t)] : []), note('Sends 50 notifications over three days, outside quiet hours, and records when each arrives. No action is required. If all 50 arrive, push notifications can replace ntfy.'), ...(v.devices.length ? [acts(pick, start)] : [])];
    });
    show(trial, 'on ' + t.from, () => {
      const c = el('div', 'card pad'); T.says = el('p', 'pn-says'); T.says.setAttribute('role', 'status'); T.bar = bar(0); T.bar.setAttribute('aria-label', 'Delivery test'); T.next = note(''); T.gaps = note('');
      c.append(T.says, T.bar, T.next, T.gaps, acts(twice('Stop test', null, () => press({ do: 'stop' }), { again: 'Press again to stop', cls: 'btn' }))); requestAnimationFrame(running); return [el('h3', null, 'Delivery test'), c];
    });
    running();
  }
  const slow = t => t.slowest == null ? '' : `, longest delivery ${took(t.slowest)}`;
  function running() {
    const t = v.trial; if (!T.says || !t) return;
    words(T.says, t.sent ? `${t.came} of ${t.sent} delivered${slow(t)}.` : 'First notification sent.'); T.bar.set(t.sent / t.of);
    words(T.next, t.state === 'waits' ? 'All 50 sent. Waiting up to one hour for the last deliveries.' : `Sent to ${t.device}: ${t.sent} of ${t.of}. Next at about ${when(Math.max(t.next, Date.now()))}. The test resumes after Northstar or the PC restarts.`);
    words(T.gaps, gaps(t)); T.gaps.hidden = !t.missing.length;
  }
  const gaps = t => t.missing.length ? `Not delivered: ${t.missing.slice(0, 12).map(x => `number ${x.n} (${when(x.at)}${x.why ? `: ${x.why.replace(/\.$/, '')}` : ''})`).join(', ')}${t.missing.length > 12 ? ` and ${t.missing.length - 12} more` : ''}.` : '';
  function result(t) {
    const c = el('div', 'card pad'), n = t.of - t.came, s = el('p', 'pn-says', { all: `All ${t.of} delivered.`, missing: `${n} not delivered. ntfy remains in use.`, stopped: `Test stopped. ${t.came} of ${t.sent} delivered.`, gone: `Test ended early: ${t.device} is no longer registered. ntfy remains in use.` }[t.state] || ''); s.dataset.is = t.state;
    c.append(s); const more = [t.state !== 'gone' && t.came ? `Longest delivery time: ${took(t.slowest || 0)}.` : '', t.state === 'stopped' ? '' : gaps(t)].filter(Boolean).join(' '); if (more) c.append(note(more)); return c;
  }

  /* ---------- news ---------- */
  function take(o) {
    v = o; if (!!v.own !== seen) sec.show(seen = !!v.own); if (!v.own) return; show(bad, 'fine', () => []);
    const some = v.devices.length > 0; drawHere(); if (some) devs.set(v.devices); there(devCard, some, () => body.insertBefore(devCard, kinds)); drawTrial();
    if (!set && (some || m.info.here)) { set = {}; settings(); }
    clearTimeout(timer); if (v.trial && ['runs', 'waits'].includes(v.trial.state)) timer = setTimeout(again, 60e3);   // an hour that is over is no news from your computer
  }
  const again = () => { if (!sec.shows) return; if (document.hidden) timer = setTimeout(again, 60e3); else load(); };
  async function load() { const n = ++wants; await own(); try { const r = await ask('pings'); if (n === wants) take(r); } catch (e) { console.error(e); if (!v) show(bad, 'gap', () => [trouble('Phone notifications', e, () => { bad.is = ' '; load(); })]); } }
  return {
    show() { sec.shows = true; load(); if (v && v.own && set) settings(); }, hide() { sec.shows = false; clearTimeout(timer); },
    live(kind) { const now = live.manage?.pings?.turn ?? null; if (kind !== 'manage' || now === heard) return; heard = now; load(); },
  };
} };
