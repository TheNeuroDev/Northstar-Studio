// Chat's microphone types what you say (desktop/web/dictate.js), without a browser: a fake page (elements, microphone,
// recorder, the speech server) runs dictate.js in a Node sandbox. No desktop, no GPU.
//   node tests\dictate_logic_test.js
// Checks: tap starts recording and starts the speech server; tap again sends the audio to /gw/talk/stt and puts the
// words in the box at the cursor with spaces where needed (nothing is sent to Chat); the mic is freed; a too-short tap
// and an empty transcript say so; no speech server installed says how to add it; a speech server still starting is
// waited for; a mic that is refused says so.
'use strict';
const fs = require('fs'), path = require('path'), vm = require('vm');
const SRC = fs.readFileSync(path.join(__dirname, '..', 'desktop', 'web', 'dictate.js'), 'utf8');
let fails = 0;
const check = (ok, what) => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); if (!ok) fails++; };
const tick = (ms = 0) => new Promise(r => setTimeout(r, ms));
function page(o = {}) {
  const calls = [], toasts = [], events = [];
  const attrs = {};
  const btn = { dataset: {}, title: '', setAttribute(k, v) { attrs[k] = v; }, onclick: null };
  const input = { value: o.value || '', selectionStart: o.at, selectionEnd: o.at, focus() {}, setSelectionRange(a, b) { this.selectionStart = a; this.selectionEnd = b; },
    dispatchEvent(e) { events.push(e.type); } };
  const P = { secs: 2, stt: o.stt === undefined ? 'hello there' : o.stt, st: { speech: o.speech || 'ready' }, has: { speech: o.has !== false }, denied: !!o.denied };
  const mic = { stopped: false, getTracks: () => [{ stop() { mic.stopped = true; } }] };
  let now = 0;
  class MediaRecorder {
    constructor() { this.state = 'inactive'; this.mimeType = 'audio/webm'; }
    start() { this.state = 'recording'; }
    stop() { this.state = 'inactive'; now += P.secs * 1000; this.ondataavailable && this.ondataavailable({ data: { size: 10 } }); this.onstop && this.onstop(); }
  }
  const sb = {
    $: s => (s === '#micBtn' ? btn : input), toast: m => toasts.push(m), installed: k => !!P.has[k],
    S: { get st() { return P.st; } }, refreshStatus: async () => { if (P.onRefresh) P.onRefresh(); }, sleep: () => tick(1),
    post: async (url, body) => { calls.push(url); if (url === '/gw/talk/stt') return { text: P.stt }; return {}; },
    decode: async () => ({}), wavBase64: () => ({ b64: 'AAAA' }), Event: function (t) { this.type = t; },
    navigator: { mediaDevices: { getUserMedia: async () => { if (P.denied) { const e = new Error('Permission denied'); throw e; } return mic; } } },
    MediaRecorder, performance: { now: () => now }, Blob: function () { this.arrayBuffer = async () => new ArrayBuffer(4); },
    setTimeout, clearTimeout, Promise, String, console
  };
  sb.window = sb; vm.createContext(sb);
  vm.runInContext(SRC + '\n;globalThis.__D = Dictate;', sb, { filename: 'dictate.js' });
  return { btn, input, P, calls, toasts, events, mic, attrs };
}
const tap = async (g, w = 5) => { g.btn.onclick(); await tick(w); };
(async () => {
  let g = page();
  await tap(g);
  check(g.btn.dataset.state === 'rec' && g.attrs['aria-pressed'] === 'true' && g.calls.includes('/gw/talk/start'), 'tap: records, and the speech server starts while you speak');
  await tap(g, 20);
  check(g.input.value === 'hello there' && g.calls.includes('/gw/talk/stt') && g.events.includes('input'), 'tap again: the words go into the box');
  check(!g.calls.some(u => /llm|chat/.test(u)), 'nothing is sent to Chat by itself');
  check(g.mic.stopped && g.btn.dataset.state === 'idle', 'the mic is freed and the button is back');
  g = page({ value: 'Draft:end', at: 6 });
  await tap(g); await tap(g, 20);
  check(g.input.value === 'Draft: hello there end' && g.input.selectionStart === 'Draft: hello there'.length, `at the cursor, with spaces (${JSON.stringify(g.input.value)})`);
  g = page(); g.P.secs = 0.1;
  await tap(g); await tap(g, 20);
  check(!g.calls.includes('/gw/talk/stt') && /Tap the microphone/.test(g.toasts.join()), 'a too-short tap says how it works');
  g = page({ stt: '' });
  await tap(g); await tap(g, 20);
  check(g.input.value === '' && /catch that/.test(g.toasts.join()), 'nothing heard: says so, the box stays as it was');
  g = page({ has: false });
  await tap(g);
  check(g.btn.dataset.state === 'idle' && /Add it in Settings/.test(g.toasts.join()), 'no speech server installed: says how to add it');
  g = page({ speech: 'starting' }); let n = 0; g.P.onRefresh = () => { if (++n === 3) g.P.st = { speech: 'ready' }; };
  await tap(g); await tap(g, 40);
  check(g.input.value === 'hello there', 'a speech server still starting is waited for');
  g = page({ denied: true });
  await tap(g);
  check(g.btn.dataset.state === 'idle' && /Microphone unavailable/.test(g.toasts.join()), 'a refused microphone says so');
  console.log(fails ? `${fails} check(s) failed` : 'all ok'); process.exit(fails ? 1 : 0);
})();
