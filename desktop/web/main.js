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
// The loading screen (#splash) stays until this page shows your own things: the first status answer, then what the open
// view lists, and has its styles (stylesAgain, index.html). A gateway that is off or slow doesn't hold it: the page says so itself, and it never stays past 8 s from opening the page.
(async () => {
  const until = Math.max(8000, performance.now() + 2000), inTime = p => Promise.race([Promise.resolve(p).catch(() => {}), sleep(until - performance.now())]);
  await inTime(tickStatus());
  while (!S.st && !S.downN && performance.now() < until) await sleep(100);   // opened in the background: status is asked once it shows
  await inTime(Promise.all([V.data, S.galleryIn, ...stylesAgain]));
  $('#splash').classList.add('done');
  if (Inside) return Inside.ready();   // the frame counts how long opening took
  // How long opening took, from asking for the page to the frame that shows your own things: the mark tests\measure.js
  // reads, and one line in logs\chat-debug.log, which is how a phone's own times are measured.
  if (!document.hidden) requestAnimationFrame(() => setTimeout(() => { const m = performance.mark('northstar-ready'); Dbg.log(`opened ${Math.round(m.startTime)} ms view=${V.view} touch=${matchMedia('(pointer: coarse)').matches} ${innerWidth}x${innerHeight}`); }));
})();
if (UI.setup) Setup.open();   // first start (gw\setup.ps1)
