// Northstar's frame: the top bar, the sections, and today's page inside it (/?inside=1, inside.js) for all that isn't rebuilt yet.
// It opens once and stays, so what runs in it stays open while you switch. Map: AGENTS.md "Code map".
import { $, UI, settings, uiNow, el, icon, button, store, over, heard, sheet, arrows, phone, motion, IN, come, word } from 'kit';
import { live, begin, LONG } from 'live';
import { say, offline, cover, covers, uncover } from 'say';
import * as activity from 'activity';
import * as look from 'look';
import * as sky from 'sky';

const Way = typeof Entrance === 'undefined' ? null : Entrance;   // space.js: how all of this comes in. Without it the page is simply there
Way?.here(); $('#splash').classList.remove('failed');   // slow, but there
const root = document.documentElement, frame = $('#frame'), page = $('#page');
const FULL = ['studio', 'gallery', 'code'];                     // the plan's way out: these open as pages of their own
let old = null, api = null;                                     // the page inside, and what it answers to
let shows = { view: '', part: '', title: '', menu: false, tabs: [], tab: '', acts: [], over: 0, full: false };

/* ---------------- sections ---------------- */
const NAMES = { chat: 'Chat', studio: 'Studio', code: 'Code', gallery: 'Gallery', manage: 'Settings' };
// What stands in the address: the section was called Manage before, and an address that somebody kept still opens it.
const said = at => at === 'manage' ? 'settings' : at, asks = () => { const h = location.hash.slice(1); return h === 'settings' ? 'manage' : h; };
const nav = [...$('#sections').querySelectorAll('button')];
export function go(where, { back = false } = {}) {
  if (look.own.full && FULL.includes(where)) { location.href = '/?full=1#' + (where === 'gallery' ? 'archive' : where); return; }
  for (const o of [...over].reverse()) o.close();
  if (!api) return void missing();
  const again = steps && steps.at === where;
  api.show(where);
  if (!back && !again && where !== 'manage') note(where);   // Settings is a window over the section you are in
}
for (const b of nav) b.onclick = () => go(b.dataset.go);
arrows($('#sections'), () => nav);

// The page inside didn't come (an update that went wrong). Then the ways out are here, not behind Settings.
let gap = null;
function missing(is = true) {
  if (!is) { if (gap) uncover(gap); gap = null; return; }
  if (gap || !up) return;
  gap = cover('Northstar didn\'t open completely', 'Reload the page. If this happens again, the previous look is still available.', button('btn main', 'Reload', () => location.reload()), button('btn', 'Return to the previous look on this device', look.leave));
  covers(gap, c => page.prepend(c));   // under the words about a computer that doesn't answer
}

/* ---------------- what the page inside tells ---------------- */
// Named here before the page inside opens: it looks for this at its start.
window.NorthstarFrame = {
  hello(a) { api = a; missing(false); hears($('#old').contentWindow); if (keep && keep.controller) { keep.controller.postMessage('right?'); setTimeout(anyhow, Math.max(1200, 2500 - performance.now())); } look.pass(a); if (live.status) a.status(live.status); },
  ready() { ready(); },
  tell(o) { shows = { ...shows, ...o }; draw(); settle(); },
  // One stream for both pages: what the page inside wants to hear of it (models.js, fit.js), at once and whenever it changes.
  hear(subject, f) { const now = () => { const v = live[subject]; if (v != null) f(v); }; now(); return live.on(kind => { if (kind === subject) now(); }); },
  // The space and the way in are the frame's (space.js). Its parts come in together with those of the page inside.
  entrance: Way && { ...Way, resting: false, look() {}, come(short) { api?.tell(); Way.come(short); }, color: look.tint },
  ui: uiNow,
  say, status: () => live.up === true && live.status, fly: activity.fly, hint: look.hint, settings: () => look.open(),
};
function draw() {
  const at = shows.part || shows.view, title = shows.title || NAMES[at] || 'Northstar';
  document.body.dataset.at = at; document.title = shows.title && shows.title !== NAMES[at] ? `${shows.title} · Northstar` : 'Northstar';
  move(at);
  for (const b of nav) { if (b.dataset.go === at) b.setAttribute('aria-current', 'page'); else b.removeAttribute('aria-current'); }
  word($('#where'), title);
  if ($('#menuBtn').hidden === !!shows.menu) { $('#menuBtn').hidden = !shows.menu; come($('#menuBtn'), { from: 'scale(.7)' }); }
  const more = shows.acts.length > 0; $('#whereBtn').disabled = !more; $('#whereBtn').title = more ? title : '';
  if (up && (shows.part === 'manage') !== store.get('manage', false)) store.set('manage', shows.part === 'manage');
  drawTabs(); drawActs();
  frame.classList.toggle('whole', !!shows.full);
  if (at && usable) look.hint(at);
}
// The sections lie in the space as they do on the screen: under each other beside a column, beside each other over a phone's row. What you open comes
// from its side, and the sky moves along. Settings is a window over a section and comes by itself. Only what you do moves you: where a start puts you
// (a section from last time, Settings that was open) is simply where you are.
let was = '', yours = false;
const press = () => { yours = yours || came; }; function hears(w) { sky.hears(w); for (const k of ['pointerdown', 'keydown']) w.addEventListener(k, press, true); } hears(window);
let came = false; heard.addEventListener('open', () => { came = true; });
function move(at) {
  if (at === was || !at) return; const n = k => nav.findIndex(b => b.dataset.go === k), by = Math.sign(n(at) - n(was)), flat = at === 'manage' || was === 'manage' || !was, to = (n(at) - 2) / 2, how = { now: !yours, up: !phone.matches }; was = at;
  Way?.look(to, how); sky.place(to, how);
  if (flat || !yours || motion() === 'off' || !old?.animate) return;
  old.animate([{ opacity: 0, transform: motion() === 'full' ? `translate${how.up ? 'Y' : 'X'}(${28 * by}px)` : 'none' }, { opacity: 1, transform: 'none' }], { duration: motion() === 'full' ? 380 : 320, easing: IN });
}
// Tabs of the page inside (Studio's modes, a Code project's views), here so that they take no row of their own.
let tabsAre = '';
function drawTabs() {
  const box = $('#tabs'), is = shows.tabs.map(t => t.k + t.l).join('|');
  box.hidden = !shows.tabs.length; frame.classList.toggle('has-tabs', !box.hidden);
  if (is !== tabsAre) {
    tabsAre = is; box.setAttribute('aria-label', shows.view === 'code' ? 'Views of this project' : 'What to make');
    box.replaceChildren(...shows.tabs.map(t => { const b = button('tab', t.l, () => api.tab(t.k)); if (t.i) b.prepend(icon(t.i)); b.dataset.k = t.k; b.setAttribute('role', 'tab'); return b; })); come(box, { from: 'none' });
  }
  for (const b of box.children) {
    const on = b.dataset.k === shows.tab, was = b.getAttribute('aria-selected') === 'true';
    b.setAttribute('aria-selected', on); b.tabIndex = on ? 0 : -1;
    if (on && !was) b.scrollIntoView({ block: 'nearest', inline: 'center', behavior: look.moves() ? 'smooth' : 'auto' });
  }
}
arrows($('#tabs'), () => [...$('#tabs').children], true);
let actsAre = '';
function drawActs() {
  const is = shows.acts.map(a => a.k + a.l).join('|'); if (is === actsAre) return; actsAre = is;
  $('#acts').replaceChildren(...shows.acts.map(a => { const b = button('ib', '', () => api.act(a.k), a.i); b.title = a.l; b.setAttribute('aria-label', a.l); return b; })); come($('#acts'), { from: 'none' });
}
// On a phone the title is the button for what a wide window shows beside it.
const menu = sheet('where-menu', 'Chat', 'menu');
$('#whereBtn').onclick = () => {
  menu.title.textContent = shows.title;
  menu.body.replaceChildren(...shows.acts.map(a => button('row', a.l, () => { menu.close(); api.act(a.k); }, a.i)));
  menu.open();
};
arrows(menu.body, () => [...menu.body.children]);
$('#menuBtn').onclick = () => api?.menu();

/* ---------------- Back ---------------- */
// Every section and everything that lies over the page is one step back. The page inside only says how many of its own are open.
// st.n: how many were open at this step. It is set right a moment later, when a window has opened or closed for good.
// st.i: its number, counted from the first,, so that Back is told from Forward.
let steps = history.state && history.state.n != null ? { i: 0, ...history.state } : null, soon = 0, moving = 0, gaveUp = -1e9, long = 0;
const open = () => over.length + (shows.over || 0), here = () => shows.part === 'gallery' ? 'gallery' : shows.view;   // Settings is a window over a section
function put(st) { steps = { ...st, i: steps ? steps.i + 1 : 0 }; history.pushState(steps, '', '#' + said(st.at)); long = history.length; }
function note(where) { if (!moving) put({ at: where, n: 0 }); }   // while a step is taken back, settle() does it afterwards: two at once can land anywhere
heard.addEventListener('over', () => settle());
function settle() { clearTimeout(soon); soon = setTimeout(() => {
  if (moving) return;
  const at = here(); if (!at) return;
  if (!steps) { steps = { at, n: 0, i: 0 }; history.replaceState(steps, '', '#' + said(at)); }
  if (steps.at !== at && !(at === 'gallery' && steps.at === 'studio')) return put({ at, n: open() });   // the page inside went there itself
  const n = open();
  if (n > steps.n) put({ ...steps, n });
  else if (n < steps.n) {   // closed by hand: its step goes too
    // Not when a project in Code has written steps of its own on top of it, in the same history: Back would take one of those, and
    // nothing would be heard here. Then the step stays, as an empty one. (The same when it turns out so only afterwards.)
    const empty = n => { steps = { ...steps, n }; history.replaceState(steps, ''); };
    if (history.length > long) return empty(n);
    history.back();
    moving = setTimeout(() => { moving = 0; gaveUp = performance.now(); empty(0); settle(); }, 1000);
  }
}, 60); }
addEventListener('popstate', e => {
  press(); const was = steps, own = moving; clearTimeout(moving); moving = 0;
  steps = { i: 0, ...(e.state && e.state.n != null ? e.state : { at: NAMES[asks()] ? asks() : shows.view, n: 0 }) };
  if (own) return settle();   // the step taken back above. What was opened or chosen meanwhile stays, and gets a step of its own.
  if (open() > steps.n) { for (let i = open() - steps.n; i > 0; i--) { if (over.length) over.at(-1).close(); else api?.back(); } }
  else if (NAMES[steps.at] && steps.at !== here()) go(steps.at, { back: true });
  else if (was && steps.i < was.i && steps.i > 0 && performance.now() - gaveUp > 3000) return history.back();   // an empty step: a press on Back never does nothing
  settle();
});

/* ---------------- the keyboard ---------------- */
// An iPhone lays its keyboard over the page and moves it up. The frame takes the part that is left instead, so the page inside
// is simply shorter and its message box stands right above the keyboard. The section bar steps aside meanwhile.
if (window.visualViewport) {
  const vv = visualViewport; let q = 0;
  const fit = () => {
    q = 0; const typing = vv.scale < 1.02 && root.clientHeight - vv.height > 120;
    root.classList.toggle('typing', typing);
    root.style.setProperty('--top', typing ? Math.max(0, vv.offsetTop) + 'px' : '0px'); root.style.setProperty('--high', typing ? vv.height + 'px' : '100%');
    if (!typing && scrollY) scrollTo(0, 0);   // iOS can leave the page moved once the keyboard is gone
  };
  const later = () => { if (!q) q = requestAnimationFrame(fit); };
  for (const [t, e] of [[vv, 'resize'], [vv, 'scroll'], [window, 'resize'], [window, 'focusin'], [window, 'focusout']]) t.addEventListener(e, later);
}

/* ---------------- start ---------------- */
// The page may come from this device (sw.js). Then the star stays until your computer has said that it is still the right one.
const keep = navigator.serviceWorker; let up = false, usable = false, inner = false, right = !(keep && keep.controller);
function anyhow() { right = true; if (inner) ready(); }   // a slow connection: open, and say it when there is a new one. Counted from the question, so a slow device doesn't pass it over
let going = false;
function renew() {
  if (going) return;
  // Opening it again by itself happens once in 20 seconds, so a page that differs every time doesn't turn in circles. Only that counts, not a
  // message: else the next opening would take itself for the second try and keep the old version. And an old version never stands there without a word.
  if (!up && Date.now() - store.get('renewed', 0) > 20000) { going = true; store.set('renewed', Date.now()); location.reload(); return; }
  anyhow(); say('Northstar was updated.', { kind: 'info', seconds: 60, action: { label: 'Open the new version', run: () => location.reload() } });
}
if (keep) {
  if (keep.controller) keep.controller.postMessage('first');   // another version by now: it opens before the page inside has even begun
  keep.addEventListener('message', e => { const is = e.data && e.data.page; if (e.data && e.data.first) { if (is === 'new' && !up && Date.now() - store.get('renewed', 0) > 20000) renew(); return; } if (e.data && e.data.kept === false) api?.log('this device could not keep the page: its store is full or broken'); if (is === 'new') renew(); else if (is) { right = true; if (inner) ready(); } });
  keep.register('/sw.js', { updateViaCache: 'none' }).catch(() => {});   // without it the page opens as any other
}
function ready(anyway) {
  inner = true; if (up || (!right && !anyway)) return; up = true; draw(); heard.dispatchEvent(new Event('ready'));
  const m = performance.mark('northstar-ready');   // everything is in; `northstar-open`, when it can be used, is about 1.6 s later by design (main.js, tests\measure.js)
  const inIs = () => { setTimeout(() => { usable = true; draw(); }, 1200); heard.dispatchEvent(new Event('open')); if (!document.hidden) requestAnimationFrame(() => setTimeout(() => { const o = performance.mark('northstar-open'); api?.log(`opened ${Math.round(m.startTime)} ms view=${shows.view} frame touch=${matchMedia('(pointer: coarse)').matches} ${innerWidth}x${innerHeight} usable=${Math.round(o.startTime)}`); })); };
  if (Way) Way.ready(anyway || live.up !== true).then(inIs); else { $('#splash').classList.add('done'); inIs(); }   // plain, without the flash, when something is wrong
}
look.start(() => api);
activity.start({ go, act: k => api?.act(k), inside: () => api });
live.on(() => { const away = live.up === false && live.downFor() > LONG; offline(away); if (away) ready(true); if (live.status) api?.status(live.status); });
begin();
{
  const asked = asks(), below = asked === 'gallery' ? 'studio' : asked === 'manage' ? '' : asked;   // to the page inside the gallery is a part of Studio
  // Settings is a window over a section, so a reload (an update, too) has to be told that it was open.
  if (asked === 'manage' || performance.getEntriesByType('navigation')[0]?.type === 'reload' && store.get('manage', false)) heard.addEventListener('open', () => go('manage'), { once: true });
  if (asked === 'gallery') heard.addEventListener('ready', () => go(asked, { back: true }), { once: true });
  if (look.own.full && FULL.includes(asked)) location.replace('/?full=1#' + asked);
  old = el('iframe'); old.id = 'old'; old.title = 'Northstar'; old.name = 'northstar-inside'; old.allow = 'microphone; camera; clipboard-read; clipboard-write; fullscreen; autoplay';
  const late = () => { ready(true); if (!api) missing(); }, never = setTimeout(late, 20000);   // whatever happens, the star doesn't stay
  settings().then(async () => {
    if (UI.installing) Way?.installs(UI.installing);
    // The first start: setup has the window, and the section it ends on is simply where you are then (setup-new.js).
    if (UI.setup && root.dataset.setup === 'new') try { (await import('setup')).begin({ Way, over(at) { yours = false; was = ''; if (here() === at) draw(); else go(at, { back: true }); } }); } catch (e) { console.error(e); delete root.dataset.setup; }   // the page inside shows today's then
    old.src = '/?inside=1#' + (below || (UI.setup ? '' : store.get('at', ''))); page.append(old); clearTimeout(never); setTimeout(late, 10000);
  });
}
phone.addEventListener('change', () => settle());
