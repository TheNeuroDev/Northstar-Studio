// Northstar page: Start-up: runs once every other file is loaded (order in index.html matters).
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
Cost.init();

buildComposer(); buildFilters(); layoutStage();
{
  const voice = () => location.hash === '#code/voice', h = voice() ? 'code' : location.hash.slice(1);
  const pane = voice() || (h !== 'code' && store.get('code.pane', '') === 'voice'), asked = voice();
  V.launch = h === 'launch';
  const v0 = VIEWS.includes(h) ? h : (h ? 'studio' : (UI.startView || store.get('view', 'studio')));
  applyView(VIEWS.includes(v0) ? v0 : 'studio');
  VoiceControl.show(pane, { keep: true, quiet: !asked });
  addEventListener('hashchange', () => { const x = voice() ? 'code' : location.hash.slice(1); if (x === 'code' && voice() !== VoiceControl.on) VoiceControl.show(voice()); if (VIEWS.includes(x) && x !== V.view) goView(x, { passive: true }); });
}
// clip-ai.js (Clip > Instructions for AI) builds on these
window.NorthstarKit = { $, el, svg, IC, store, toast, copyText, itemTitle, fmtDur, renderClips, post, ensure, isReady, needFor };
const Way = typeof Entrance === 'undefined' ? null : Entrance;   // space.js didn't come: the page then shows without it
const filesIn = performance.now(); if (Way) Way.start('Checking engine status');
const newSetup = Inside && parent.document.documentElement.dataset.setup === 'new', setup = UI.setup && !newSetup && Setup.open();   // first start (gw\setup.ps1). In the new look the frame has it (setup-new.js)
// The loading screen (#splash) stays until this page shows your own things: the first status answer, then what the open
// view lists, and has its styles (stylesAgain, index.html). A gateway that is off or slow doesn't hold it: the page says so itself, and it never waits past 8 s from opening the page.
(async () => {
  const until = Math.max(8000, performance.now() + 2000), inTime = p => Promise.race([Promise.resolve(p).catch(() => {}), sleep(until - performance.now())]);
  await inTime(tickStatus());
  while (!S.st && !S.downN && performance.now() < until) await sleep(100);   // opened in the background: status is asked once it shows
  if (Way) Way.step(.85);
  const lists = [['Preparing setup', setup], [V.view === 'code' ? 'Opening projects' : 'Opening chats', V.data], ['Opening gallery', S.galleryIn], ...stylesAgain.map(s => ['Loading styles', s])].filter(x => x[1]);
  if (Way) Way.wait(lists);
  await inTime(Promise.all(lists.map(x => x[1])));
  if (Inside) { $('#splash').classList.add('done'); return Inside.ready(); }   // the frame has the space, and counts how long opening took
  // How long opening took, from asking for the page until your own things are in it: the mark tests\measure.js reads. Then
  // the space brings the page in, by design in about 1.6 seconds (northstar-open). Both are one line in logs\chat-debug.log, which is how a phone's own times are measured.
  const mark = performance.mark('northstar-ready');
  if (Way) await Way.ready(!S.st); else $('#splash').classList.add('done');
  if (!document.hidden) requestAnimationFrame(() => setTimeout(() => { const open = performance.mark('northstar-open'); Dbg.log(`opened ${Math.round(mark.startTime)} ms view=${V.view} touch=${matchMedia('(pointer: coarse)').matches} ${innerWidth}x${innerHeight} usable=${Math.round(open.startTime)} connected=${Math.round((performance.getEntriesByType('navigation')[0] || {}).responseStart || 0)} files=${Math.round(filesIn)}`); }));
})();
