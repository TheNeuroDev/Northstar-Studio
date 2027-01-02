// Setup in the new look: one screen after the other in the space, before the frame shows for the first time. It has no settings of its own.
// Each screen is the real part of Appearance or Settings (theme color, features, models, remote access, recovery code, lock), so what is
// chosen here is changed there. Nothing is downloaded before Next on the features. That setup is due is kept by the computer
// (gw\setup.ps1); which screen it stopped at, by this device. Switch: config\engine-room.json "setup": "new". Map: AGENTS.md "Code map".
import { $, UI, el, button, store, get, wait, motion, arrows, word, heard } from 'kit';
import { live } from 'live';
import * as look from 'look';
import * as sky from 'sky';
import { ask, size, note, bar, words, toggle, wrong, trouble, leave } from 'manage-kit';

const PARTS = {   // parts of Settings that stand in a screen as they are
  features: () => import('manage-features'), move: () => import('manage-move'), remote: () => import('manage-remote'), safe: () => import('manage-safe'), login: () => import('manage-login'),
};
const MODES = {
  connected: ['Connected', ['Model recommendations, refreshed weekly', 'Automatic update checks', 'Web search in Chat, web access in Code', 'Remote access setup']],
  offline: ['Offline first', ['All network settings start off', 'Models are added from files only', 'Network settings can be enabled individually', 'Features selected in setup are still downloaded']],
};
const TABS = { llm: [['llm', 'Chat']], code: [['llm', 'Chat and Code']], image: [['image', 'Image'], ['video', 'Video']], voice: [['voice', 'Voice']], music: [['music', 'Music']] };   // which models a feature takes
const ENGINE = ['voice', 'music'];   // their models can be listed only once their own program is here

const kept = { at: 'color', mode: '', import: false, ...store.get('setup', {}) }, keep = o => { Object.assign(kept, o); store.set('setup', kept); };
let m = null, parts = null, now = null, turn = 0, tab = '', Way = null, over = () => {}, icons = null;   // icons: what this computer is asked to make at the end, { desktop, start }
const box = el('main', 'setup'), dots = el('div', 'su-dots'), mid = el('div', 'su-mid'), foot = el('div', 'su-foot'), sum = el('p', 'su-sum'), back = button('btn quiet', 'Back', () => go(-1)), next = button('btn main', 'Next', () => go(1));
box.id = 'setup'; sum.setAttribute('role', 'status'); foot.append(back, sum, next); box.append(dots, mid, foot);

/* ---------------- the screens ---------------- */
// make(s, api): fills the screen s. It may answer { ok(): may Next be pressed, label(): what Next says, says(): a line beside it, next(): what
// Next does first (false or an error: you stay), live(kind): news, end(): the screen goes }.
const SCREENS = [
  { id: 'color', title: ['Pick ', 'your color.'], text: 'Applies to the stars, buttons and highlights.', make(s) {
    s.append(look.palette(), button('small su-import', 'Import from another PC', () => { keep({ import: true }); go(1); }));
  } },
  { id: 'import', on: () => kept.import, title: ['Import from ', 'another PC.'], make: s => part('move', 'move', s, { only: 'import' }) },
  { id: 'mode', title: ['How should Northstar ', 'use the internet?'], text: 'Sets the initial state of every network setting. Each one has its own switch in Settings.', make(s) {
    const row = el('div', 'su-cards'); let mode = kept.mode; row.setAttribute('role', 'radiogroup'); row.setAttribute('aria-label', 'Network mode');
    const face = () => [...row.children].forEach((b, i) => { const on = b.dataset.mode === mode; b.setAttribute('aria-checked', on); b.tabIndex = on || !mode && !i ? 0 : -1; });
    for (const k in MODES) { const b = button('su-card', '', () => { mode = k; face(); draw(); }), l = el('ul'); l.append(...MODES[k][1].map(t => el('li', null, t))); b.append(el('b', null, MODES[k][0]), l); b.dataset.mode = k; b.setAttribute('role', 'radio'); row.append(b); }
    arrows(row, () => [...row.children], true); face(); s.append(row);
    return { ok: () => !!mode, async next() { await get('/api/v1/network', { body: { mode, first: true }, ms: 60000 }); m.info.offline = mode === 'offline'; keep({ mode }); } };
  } },
  { id: 'features', title: ['Which features would you ', 'like to use?'], async make(s) {
    const scan = el('div', 'su-scan'), b = bar(null), list = el('div', 'su-feats'); scan.setAttribute('role', 'status'); b.setAttribute('aria-label', 'Checking'); scan.append(el('p', null, 'Checking hardware compatibility'), b);
    s.append(scan, list, note('Compatibility is calculated on this PC. Downloads start after Next.')); let c = null;
    const f = await part('features', 'features', list, { ticked: parts && parts.some(p => p.in || p.state) ? [] : ['llm'], changed(x) { c = x; parts = x.parts; draw(); } });
    leave(scan);
    return { ...f, ok: () => !!c && !c.short && !c.adding && (c.n > 0 || c.parts.some(p => p.in || p.state)),
      label: () => c && c.adding ? 'Starting' : c && c.n && c.get ? `Next, download ${c.some ? 'at least ' : ''}${size(c.get)}` : 'Next',
      says: () => !c ? '' : c.short ? `Insufficient disk space: ${size(c.get - c.free)} more is required.` : !c.n && !c.parts.some(p => p.in || p.state) ? 'Select at least one feature to continue.' : '',
      async next() { if (c.n && !await f.add()) return false; } };
  } },
  { id: 'models', on: () => tabs().length > 0, title: ['Your ', 'models.'], text: 'One model per selected feature. More can be added in Settings.', async make(s) {
    const { find } = await import('manage-find'), { add } = await import('manage-add'), { lists, coming } = await import('manage-down');
    const row = el('div', 'su-tabs'), at = el('div', 'su-find'), l = tabs(), own = el('div', 'card'), line = el('div', 'mrow'), t = el('div', 'mrow-t'); let stop = () => {}, was = '', over = false;
    row.setAttribute('role', 'tablist'); row.setAttribute('aria-label', 'Selected features'); at.id = 'suFind'; at.setAttribute('role', 'tabpanel');
    const feature = k => ({ llm: 'chat' })[k] || k, has = x => parts.some(p => x.keys.includes(p.key) && p.model === 'has'), due = x => coming(d => d.feature === feature(x.kind) || x.kind === 'llm' && (d.use || []).some(u => u === 'chat' || u === 'code'));
    for (const x of l) { const b = button('su-tab', x.name, () => open(x)); b.append(el('small')); b.setAttribute('role', 'tab'); b.setAttribute('aria-controls', 'suFind'); row.append(b); x.b = b; }
    row.hidden = l.length < 2; arrows(row, () => [...row.children], true);
    t.append(el('b', null, 'Bring your own model'), el('small', null, m.info.offline ? 'A model file on this PC. Northstar identifies its type and assigns it to the matching feature.' : 'A local file or a Hugging Face link. Northstar identifies its type and assigns it to the matching feature.'));
    line.append(t, button('small', 'Choose', () => add(tab, m))); own.append(line); s.append(row, at, own);
    // Voice and Music can list their models once their own program is here. Until then the tab says how far that is, and opens by itself.
    const waits = x => ENGINE.includes(x.kind) && !parts.some(p => x.keys.includes(p.key) && p.in);
    function open(x, anew) {
      if (tab === x.kind && !anew && was) return; tab = x.kind; stop(); stop = () => {}; face(); const w = waits(x); was = x.kind + w;
      own.hidden = ENGINE.includes(x.kind);
      if (w) at.replaceChildren(note(`Available once ${x.name} is installed. This can also be done later, in Settings.`));
      else if (m.info.offline) at.replaceChildren(...(ENGINE.includes(x.kind) ? [note(`${x.name} uses models made for its own engine, which are downloaded. Unavailable in Offline first.`)] : []));
      else stop = find(at, x.kind, { roles: () => x.kind === 'llm' ? ['chat', 'code'] : [], jump() {} });
    }
    function face() { for (const x of l) { const on = x.kind === tab; x.b.setAttribute('aria-selected', on); x.b.tabIndex = on ? 0 : -1; words(x.b.lastChild, has(x) ? 'Ready' : due(x) ? 'Downloading' : 'No model yet'); } draw(); }
    const read = async () => { try { const r = await ask('parts'); if (!over && r && r.parts) { parts = r.parts; const x = l.find(x => x.kind === tab); if (x && was !== x.kind + waits(x)) open(x, true); face(); } } catch (e) { console.error(e); } };
    lists.hear.add(read); const x0 = l.find(x => x.kind === tab) || l[0]; tab = ''; open(x0);
    const going = () => l.map(due).map(Boolean).join(), stands = () => ((live.manage && live.manage.parts) || []).map(p => p.key + p.state).join(); let busy = going(), stand = stands();
    return { ok: () => !m.info.offline || l.some(has), says: () => m.info.offline && !l.some(has) ? 'At least one compatible model file is required to finish setup.' : '',
      live(kind) { if (kind === 'downloads') { const is = going(); if (is !== busy) { busy = is; read(); } } else if (kind === 'manage') { const is = stands(); if (is !== stand) { stand = is; read(); } } },   // not at every step of a bar
      end() { over = true; stop(); lists.hear.delete(read); } };
  } },
  { id: 'remote', on: () => kept.mode === 'connected', title: ['A remote ', 'connection?'], make: async s => {
    const f = await part('remote', 'remote', s, {});
    s.append(note('On another device, Northstar opens in that device\'s browser, where browser extensions can read the page. Use a browser without extensions, or a private window.'), note('Phone notifications are enabled from the phone, in Settings. They are delivered by Apple\'s or Google\'s push service; the content is encrypted.'));
    return f;
  } },
  { id: 'safe', title: ['Keep it ', 'safe.'], text: 'Chats are encrypted on this PC. The recovery code restores access if Windows is reset. A lost code cannot be recovered.', async make(s) {
    const code = el('div'), lock = el('div'); s.append(code, el('h2', 'su-h', 'App lock'), lock); let has = false;
    const a = await part('safe', 'safe', code, { only: 'code', changed(g) { has = g.recovery.is === 'checked'; draw(); } }), b = await part('login', 'login', lock, { only: 'choose' });
    // Without an icon the only way back in is the address. Asked once, here, and made on Finish (gw\setup.ps1).
    const is = await get('/gw/shortcuts').catch(() => null);
    if (is && is.here && !is.asked) { icons = icons || { desktop: true, start: true }; const c = el('div', 'card pad'); c.append(toggle('Desktop', '', icons.desktop, on => { icons.desktop = on; }), toggle('Start menu', is.taken ? 'An existing "Northstar" shortcut is kept. This one is named "Northstar on this computer".' : '', icons.start, on => { icons.start = on; })); s.append(el('h2', 'su-h', 'Shortcuts'), c); }
    return { live(k) { a.live?.(k); b.live?.(k); }, end() { a.end?.(); b.end?.(); }, label: () => 'Finish', says: () => has ? '' : 'No recovery code yet. It can also be created later, in Settings.' };
  } },
];
// The features that are here or on their way, and which models they take; each kind once.
function tabs() {
  const l = new Map(); for (const p of parts || []) if (p.in || p.state) for (const [kind, name] of TABS[p.key] || []) if (l.has(kind)) { const x = l.get(kind); x.name = 'Chat and Code'; x.keys.push(p.key); } else l.set(kind, { kind, name: p.key === 'code' ? 'Code' : name, keys: [p.key] });
  return [...l.values()];
}
async function part(from, id, at, setup) {
  const f = [(await PARTS[from]()).default].flat().find(f => f.id === id), sec = { shows: true, show(is) { at.hidden = !is; } }, p = f.make(at, { ...m, setup }, sec) || {};
  await p.show?.(); return { ...p, end: () => { sec.shows = false; p.hide?.(); } };
}

/* ---------------- from one to the next ---------------- */
const order = () => SCREENS.filter(s => !s.on || s.on()), place = () => Math.max(0, order().findIndex(s => s.id === kept.at));
const wide = () => motion() === 'full';
function draw() {
  const l = order(), n = place(), s = now || {}; next.disabled = !now || !!s.busy || !!(s.ok && !s.ok()); back.style.visibility = n ? '' : 'hidden'; back.disabled = !!s.busy;
  word(next.lastChild, now && s.label ? s.label() : 'Next'); words(sum, now && s.says ? s.says() : '');
  if (dots.children.length !== l.length) dots.replaceChildren(...l.map(() => el('i'))); [...dots.children].forEach((d, i) => d.classList.toggle('on', i === n)); dots.setAttribute('role', 'img'); dots.setAttribute('aria-label', `Step ${n + 1} of ${l.length}`);
}
async function go(by) {
  if (now && now.busy) return; const t = now;
  if (by > 0 && t && t.next) { t.busy = true; draw(); try { if (await t.next() === false) return; } catch (e) { wrong(e); return; } finally { t.busy = false; draw(); } }
  const l = order(), to = l[place() + by]; if (!to) return by > 0 ? finish() : undefined;
  keep({ at: to.id }); await show(by);
}
async function show(by = 0) {
  const me = ++turn, s = order()[place()], old = mid.firstElementChild, page = el('div', 'su-page'), h = el('h1'), body = el('div', s.id === 'color' ? 'su-body' : 'su-body mg mg-body'); keep({ at: s.id });   // mg: the sizes and fields of Settings (manage.css)
  now?.end?.(); now = null; draw(); h.append(s.title[0], el('em', null, s.title[1])); h.tabIndex = -1; page.dataset.screen = s.id; page.append(h); if (s.text) page.append(el('p', 'su-text', s.text)); page.append(body);
  const to = (place() - 2.5) / 6; Way?.look(to, { now: !by }); sky.place(to, { now: !by });
  if (old) { old.inert = true; if (motion() !== 'off' && old.animate) { await old.animate({ opacity: [1, 0], transform: ['none', wide() ? `translateX(${-28 * by}px)` : 'none'] }, { duration: 150, easing: 'cubic-bezier(.5,0,.8,.4)', fill: 'forwards' }).finished.catch(() => {}); if (me !== turn) return; } }
  page.style.setProperty('--from', `${28 * by}px`); mid.replaceChildren(page); mid.scrollTop = 0; if (by) h.focus({ preventScroll: true });
  let made; try { made = await s.make(body); } catch (e) { if (me === turn) { console.error(e); body.replaceChildren(trouble('This step', e, () => show())); } return; }
  if (me !== turn) return void made?.end?.(); now = { ...made }; draw();
}

/* ---------------- the end ---------------- */
// The star comes, flashes and leaves as at every start, and the frame comes in from where it went.
async function finish() {
  const t = now; t.busy = true; draw();
  try { if (icons) { await get('/gw/shortcuts', { body: icons, ms: 30000 }); icons = null; } await get('/gw/setup', { body: { done: true }, ms: 30000 }); } catch (e) { t.busy = false; draw(); return wrong(e); }
  t.end?.(); turn++; UI.setup = false; store.set('setup', null); box.classList.add('ends');
  const old = mid.firstElementChild, page = el('div', 'su-page su-welcome'), h = el('h1'); h.append('Welcome to ', el('em', null, 'Northstar.')); h.tabIndex = -1; page.append(h, el('p', 'su-text', parts && parts.some(p => p.state) ? 'The selected features are being installed. Progress is shown in Activity.' : ''));
  if (old && motion() !== 'off' && old.animate) await old.animate({ opacity: [1, 0] }, { duration: 150, fill: 'forwards' }).finished.catch(() => {});
  mid.replaceChildren(page); h.focus({ preventScroll: true });
  const s = Way && Way.sky; if (s) { s.open({ motion: motion() }); s.progress(1); await wait(motion() === 'off' ? 600 : 1500); s.ready(); for (let i = 0; i < 100 && ['load', 'reach', 'flash'].includes(s.phase); i++) await wait(50); } else await wait(1200);
  const has = k => (parts || []).some(p => p.key === k && (p.in || p.state)), to = has('llm') ? 'chat' : has('code') ? 'code' : 'studio';
  document.body.classList.remove('setting'); over(to); Way?.come();
  if (motion() !== 'off' && box.animate) await box.animate({ opacity: [1, 0] }, { duration: 240, fill: 'forwards' }).finished.catch(() => {});
  box.remove(); css.remove();
}

/* ---------------- the start ---------------- */
// frame.js, when setup is due: the frame stays out of sight until over(section) is called.
const css = el('link'), manage = $('#manageCss');
export function begin(o) {
  ({ Way } = o); over = o.over; css.rel = 'stylesheet'; css.href = import.meta.resolve('setup-css'); document.head.append(css); if (manage) manage.media = 'all';
  document.body.classList.add('setting'); box.classList.add('waits'); document.body.append(box); draw(); const styles = Promise.race([new Promise(ok => { css.onload = css.onerror = ok; }), wait(4000)]);
  live.on(kind => now?.live?.(kind));
  const start = async () => {
    await styles; box.classList.remove('waits'); mid.replaceChildren();
    try { m = { info: await ask('/api/v1/manage'), go() {}, jump() {}, today() {} }; const n = await get('/api/v1/network').catch(() => null); if (kept.mode && n) m.info.offline = n.mode === 'offline'; parts = SCREENS.findIndex(s => s.id === kept.at) > SCREENS.findIndex(s => s.id === 'features') ? (await ask('parts')).parts : null; }   // not place(): without the features there is no screen for models yet
    catch (e) { console.error(e); mid.replaceChildren(trouble('Setup', e, start)); return; }
    if (!m.info.here) { foot.hidden = dots.hidden = true; const p = el('div', 'su-page'), h = el('h1'); p.dataset.screen = 'elsewhere'; h.append('Setup is ', el('em', null, 'not finished.')); p.append(h, el('p', 'su-text', 'Finish it on the PC that runs Northstar, then reload this page.'), button('btn', 'Reload', () => location.reload())); mid.replaceChildren(p); return; }
    get('/gw/setup', { body: { done: false } }).catch(e => console.error(e));   // begun: from now on it opens by itself until it is finished, whatever is installed meanwhile
    await show();
  };
  heard.addEventListener('open', start, { once: true });
}
