// Northstar's frame: the top bar, the sections, and today's page inside it (/?inside=1, inside.js) for all that isn't rebuilt yet.
// It opens once and stays, so what runs in it stays open while you switch. Map: AGENTS.md "Code map".
import { $, UI, el, icon, button, store, over, heard, sheet, arrows, phone } from 'kit';
import { live, begin } from 'live';
import { say, offline } from 'say';
import * as activity from 'activity';
import * as look from 'look';

const root = document.documentElement, frame = $('#frame'), page = $('#page');
const FULL = ['studio', 'gallery', 'code'];                     // the plan's way out: these open as pages of their own
let old = null, api = null;                                     // the page inside, and what it answers to
let shows = { view: '', part: '', title: '', menu: false, tabs: [], tab: '', acts: [], over: 0, full: false };

/* ---------------- sections ---------------- */
const NAMES = { chat: 'Chat', studio: 'Studio', code: 'Code', gallery: 'Gallery', manage: 'Manage' };
const nav = [...$('#sections').querySelectorAll('button')];
export function go(where, { back = false } = {}) {
  if (look.own.full && FULL.includes(where)) { location.href = '/?full=1#' + (where === 'gallery' ? 'archive' : where); return; }
  while (over.length) over.at(-1).close();
  api?.show(where);
  if (!back && where !== 'manage') note(where);   // Manage is a window over the section you are in
}
for (const b of nav) b.onclick = () => go(b.dataset.go);
arrows($('#sections'), () => nav);

/* ---------------- what the page inside tells ---------------- */
// Named here before the page inside opens: it looks for this at its start.
window.NorthstarFrame = {
  hello(a) { api = a; if (keep && keep.controller) keep.controller.postMessage('right?'); look.pass(a); if (live.status) a.status(live.status); },
  ready() { ready(); },
  tell(o) { shows = { ...shows, ...o }; draw(); settle(); },
  // One stream for both pages: what the page inside wants to hear of it (models.js, fit.js), at once and whenever it changes.
  hear(subject, f) { const now = () => { const v = live[subject]; if (v != null) f(v); }; now(); return live.on(kind => { if (kind === subject) now(); }); },
  say, status: () => live.up === true && live.status, fly: activity.fly, hint: look.hint, settings: () => look.open(),
};
function draw() {
  const at = shows.part || shows.view, title = shows.title || NAMES[at] || 'Northstar';
  document.body.dataset.at = at; document.title = shows.title && shows.title !== NAMES[at] ? `${shows.title} · Northstar` : 'Northstar';
  for (const b of nav) { if (b.dataset.go === at) b.setAttribute('aria-current', 'page'); else b.removeAttribute('aria-current'); }
  $('#where').textContent = title;
  $('#menuBtn').hidden = !shows.menu;
  const more = shows.acts.length > 0; $('#whereBtn').disabled = !more; $('#whereBtn').title = more ? title : '';
  drawTabs(); drawActs();
  frame.classList.toggle('whole', !!shows.full);
  if (at) look.hint(at);
}
// Tabs of the page inside (Studio's modes, a Code project's views), here so that they take no row of their own.
let tabsAre = '';
function drawTabs() {
  const box = $('#tabs'), is = shows.tabs.map(t => t.k + t.l).join('|');
  box.hidden = !shows.tabs.length; frame.classList.toggle('has-tabs', !box.hidden);
  if (is !== tabsAre) {
    tabsAre = is; box.setAttribute('aria-label', shows.view === 'code' ? 'Views of this project' : 'What to make');
    box.replaceChildren(...shows.tabs.map(t => { const b = button('tab', t.l, () => api.tab(t.k)); if (t.i) b.prepend(icon(t.i)); b.dataset.k = t.k; b.setAttribute('role', 'tab'); return b; }));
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
  $('#acts').replaceChildren(...shows.acts.map(a => { const b = button('ib', '', () => api.act(a.k), a.i); b.title = a.l; b.setAttribute('aria-label', a.l); return b; }));
}
// On a phone the title is the button for what a wide window shows beside it.
const menu = sheet('where-menu', 'Chat', 'menu');
$('#whereBtn').onclick = () => {
  menu.title.textContent = shows.title;
  menu.body.replaceChildren(...shows.acts.map(a => button('row', a.l, () => { menu.close(); api.act(a.k); }, a.i)));
  menu.open();
};
arrows(menu.body, () => [...menu.body.children]);
$('#menuBtn').onclick = () => api.menu();

/* ---------------- Back ---------------- */
// Every section and everything that lies over the page is one step back. The page inside only says how many of its own are open.
// st.n: how many were open at this step. It is set right a moment later, when a window has opened or closed for good.
let steps = history.state && history.state.n != null ? history.state : null, soon = 0, moving = false;
const open = () => over.length + (shows.over || 0);
function note(where) { steps = { at: where, n: 0 }; history.pushState(steps, '', '#' + where); }
heard.addEventListener('over', () => settle());
function settle() { clearTimeout(soon); soon = setTimeout(() => {
  if (moving) return;
  const at = shows.view; if (!at) return;
  if (!steps) { steps = { at, n: 0 }; history.replaceState(steps, '', '#' + at); }
  if (steps.at !== at && !shows.part) { steps = { at, n: open() }; history.pushState(steps, '', '#' + at); return; }   // the page inside went there itself
  const n = open();
  if (n > steps.n) { steps = { ...steps, n }; history.pushState(steps, ''); }
  else if (n < steps.n) { moving = true; history.back(); }   // closed by hand: its step goes too
}, 60); }
addEventListener('popstate', e => {
  const st = e.state || { at: (location.hash.slice(1) || shows.view), n: 0 }, own = moving; moving = false; steps = st;
  if (own) return settle();   // the step taken back above. What was opened or chosen meanwhile stays, and gets a step of its own.
  if (open() > st.n) { for (let i = open() - st.n; i > 0; i--) { if (over.length) over.at(-1).close(); else api?.back(); } }
  else if (NAMES[st.at] && st.at !== shows.view && st.at !== shows.part) go(st.at, { back: true });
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
const keep = navigator.serviceWorker; let up = false, inner = false, right = !(keep && keep.controller);
function renew() {
  const last = store.get('renewed', 0);
  if (Date.now() - last < 20000) return void (right = true, ready());   // once is enough: a page that differs every time must not turn in circles
  store.set('renewed', Date.now());
  if (!up) location.reload(); else say('Northstar was updated.', { kind: 'info', seconds: 60, action: { label: 'Open the new version', run: () => location.reload() } });
}
if (keep) {
  keep.addEventListener('message', e => { const is = e.data && e.data.page; if (is === 'new') renew(); else if (is) { right = true; if (inner) ready(); } });
  keep.register('/sw.js', { updateViaCache: 'none' }).catch(() => {});   // without it the page opens as any other
}
function ready(anyway) {
  inner = true; if (up || (!right && !anyway)) return; up = true; $('#splash').classList.add('done'); draw(); heard.dispatchEvent(new Event('ready'));
  if (!document.hidden) requestAnimationFrame(() => setTimeout(() => { const m = performance.mark('northstar-ready'); api?.log(`opened ${Math.round(m.startTime)} ms view=${shows.view} frame touch=${matchMedia('(pointer: coarse)').matches} ${innerWidth}x${innerHeight}`); }));   // tests\measure.js
}
look.start(() => api);
activity.start({ go, act: k => api?.act(k), inside: () => api });
live.on(() => { const away = live.up === false && live.downFor() > 7000; offline(away); if (away) ready(true); if (live.status) api?.status(live.status); });
begin();
{
  const asked = location.hash.slice(1), below = asked === 'gallery' ? 'studio' : asked;   // to the page inside the gallery is a part of Studio
  if (asked === 'gallery') heard.addEventListener('ready', () => go(asked, { back: true }), { once: true });
  if (look.own.full && FULL.includes(asked)) location.replace('/?full=1#' + asked);
  old = el('iframe'); old.id = 'old'; old.title = 'Northstar'; old.name = 'northstar-inside'; old.allow = 'microphone; camera; clipboard-read; clipboard-write; fullscreen; autoplay';
  old.src = '/?inside=1#' + (below || (UI.setup ? '' : store.get('at', ''))); page.append(old);
  setTimeout(() => ready(true), 10000);   // whatever happens inside, the star doesn't stay
  setTimeout(() => { right = true; if (inner) ready(); }, 2500);   // a slow connection: open, and say it when there is a new one
}
phone.addEventListener('change', () => settle());
