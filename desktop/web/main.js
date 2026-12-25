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
tickStatus();
if (UI.setup) Setup.open();   // first start (gw\setup.ps1)
