// Talk (desktop/web/talk.js), without a browser: hold the orb, let go, and check what the page sends and says.
// A fake page (elements, microphone, recorder, audio, Chat) runs talk.js in a Node sandbox. No desktop, no GPU.
//   node tests\talk_logic_test.js
// Checks: the recording goes to /gw/talk/stt; the heard text goes to Chat as a spoken turn; the answer is spoken
// sentence by sentence while it streams (the first at once, code blocks and [remember: …] lines left out); holding
// the orb again stops the answer and its speech; a too-short press and an empty transcript say so; Close frees the mic.
// Kokoro fallback: the voice list has your voices and Kokoro's; a Kokoro voice (or no GPU voice installed) needs only
// Chat; your voice while the GPU is busy and Chat is loaded uses Chat as it is; when the desktop answers with Kokoro
// standing in, a line says why, and it goes when your voice answers again; the speech server's start and errors.
'use strict';
const fs = require('fs'), path = require('path'), vm = require('vm');
const SRC = fs.readFileSync(path.join(__dirname, '..', 'desktop', 'web', 'talk.js'), 'utf8');
let fails = 0;
const check = (ok, what) => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); if (!ok) fails++; };
const tick = (ms = 0) => new Promise(r => setTimeout(r, ms));

function page() {
  const els = {}, calls = [], said = [], toasts = [];
  const elOf = id => els[id] || (els[id] = { id, hidden: id === '#talkView', textContent: '', value: '', dataset: {}, options: [], innerHTML: '',
    on: {}, append(o) { this.options.push(o); }, addEventListener(t, f) { (this.on[t] = this.on[t] || []).push(f); }, focus() {},
    setPointerCapture() {}, fire(t, e = {}) { for (const f of this.on[t] || []) f(Object.assign({ preventDefault() {}, pointerId: 1 }, e)); } });
  const P = { secs: 1.2, stt: 'What is the weather like on Mars?', answer: null, ready: true, streaming: false, chatResult: undefined, chatCalls: [],
              st: { speech: 'ready', busy: 0 }, has: { voice: true, speech: true }, readyFor: null, needs: [], sayAnswers: [],
              voices: { cloned: ['Me'], kokoro: [{ id: 'af_heart', label: 'Heart (US)' }, { id: 'bm_george', label: 'George (UK)' }], fallback: 'af_heart', stt: { ready: true } } };
  const mic = { stopped: false, getTracks: () => [{ stop() { mic.stopped = true; } }] };
  let now = 0;
  class MediaRecorder {
    constructor() { this.state = 'inactive'; this.mimeType = 'audio/webm'; MediaRecorder.last = this; }
    start() { this.state = 'recording'; }
    stop() { this.state = 'inactive'; now += P.secs * 1000; if (this.ondataavailable) this.ondataavailable({ data: { size: 10 } }); if (this.onstop) this.onstop(); }
  }
  const sources = [];
  const ctx = { resume() {}, destination: {}, createBufferSource() {
    const s = { stopped: false, connect() {}, start() { sources.push(s); }, stop() { s.stopped = true; if (s.onended) s.onended(); } };
    return s;
  } };
  const Chat = {
    get streaming() { return P.streaming; },
    stop() { P.stopped = (P.stopped || 0) + 1; if (P.release) P.release(); },
    async talk(text, tap) {
      P.chatCalls.push(text);
      if (P.chatResult !== undefined) return P.chatResult;
      const parts = P.answer || []; let t = '';
      P.streaming = true;
      for (const p of parts) {
        if (p === 'WAIT') { await new Promise(r => { P.release = r; }); continue; }
        t += p; tap(t); await tick(1);
      }
      P.streaming = false;
      return { text: t.replace(/\n?\[remember:[^\]]*\]\s*$/i, '') };
    }
  };
  const sandbox = {
    $: sel => elOf(sel), store: { get: (k, d) => d, set() {} }, toast: (m, k) => toasts.push(m), ENGINE_LABEL: { talk: 'Chat with voice', llm: 'Chat' },
    installed: k => !!P.has[k], isReady: n => P.ready && (!P.readyFor || P.readyFor.includes(n.engine)),
    ensure: (need, label, run) => { P.needs.push(need.engine); run(); }, Chat,
    S: { get st() { return P.st; } }, refreshStatus: async () => { if (P.onRefresh) P.onRefresh(); }, sleep: ms => tick(Math.min(ms, 2)),
    document: { createElement: tag => ({ tag, label: '', options: [], append(o) { this.options.push(o); } }) },
    req: async url => { calls.push([url]); if (url === '/gw/talk/voices') return P.voices; return {}; },
    post: async (url, body) => {
      calls.push([url, body]);
      if (url === '/gw/talk/stt') return { text: P.stt };
      if (url === '/gw/talk/say') { said.push(body.text); return Object.assign({ wav: Buffer.from('RIFF').toString('base64'), engine: 'chatterbox' }, P.sayAnswers.shift() || {}); }
      return {};
    },
    audioCtx: () => ctx, decode: async () => ({ duration: 0.1 }), wavBase64: () => ({ b64: 'AAAA', secs: 1 }),
    atob: s => Buffer.from(s, 'base64').toString('binary'), Option: function (t, v) { this.text = t; this.value = v; },
    navigator: { mediaDevices: { getUserMedia: async () => mic } }, MediaRecorder, performance: { now: () => now },
    Blob: function (parts, o) { this.type = o && o.type; this.arrayBuffer = async () => new ArrayBuffer(4); },
    Uint8Array, Promise, setTimeout, console, String, RegExp, Math, Error
  };
  sandbox.window = sandbox;
  vm.createContext(sandbox);
  vm.runInContext(SRC + '\n;globalThis.__Talk = Talk;', sandbox, { filename: 'talk.js' });
  // Play finishes as soon as it starts, unless a test holds it (to interrupt mid-speech).
  const hold = { on: false };
  const origCreate = ctx.createBufferSource;
  ctx.createBufferSource = () => { const s = origCreate(); const st = s.start; s.start = () => { st(); if (!hold.on) setTimeout(() => s.onended && s.onended(), 2); }; return s; };
  // The voice list as the page shows it: every option in every group.
  const opts = () => elOf('#talkVoice').options.flatMap(g => g.options || [g]);
  return { T: sandbox.__Talk, el: elOf, P, calls, said, toasts, mic, sources, hold, opts };
}
const orbHold = async (g, wait = 0) => { g.el('#talkOrb').fire('pointerdown'); await tick(wait); g.el('#talkOrb').fire('pointerup'); };
const settle = async (g, ms = 400) => { for (let i = 0; i < ms / 10; i++) { await tick(10); if (g.el('#talkOrb').dataset.state === 'idle') break; } };

(async () => {
  // 1. A whole turn.
  let g = page();
  g.P.answer = ['Mars is cold', '. Days average about ', 'minus 60 degrees Celsius.', ' Here is code:\n```js\nconsole.log("no")\n```\n', 'It is also **very** dry!', '\n[remember: likes space]'];
  g.el('#voiceChatBtn').onclick();
  await tick(5);
  check(!g.el('#talkView').hidden && g.el('#talkOrb').dataset.state === 'idle', 'Talk opens ready to listen');
  check(g.opts().some(o => o.value === 'Me') && g.opts().some(o => o.value === 'kokoro:af_heart'), 'your cloned voices and the Kokoro voices are offered');
  check(g.calls.some(c => c[0] === '/gw/talk/start') && g.P.needs[0] === 'talk', 'opening starts the speech server and loads your voice beside Chat');
  await orbHold(g);
  await settle(g);
  const stt = g.calls.find(c => c[0] === '/gw/talk/stt');
  check(!!stt && stt[1].wav === 'AAAA', 'letting go sends the recording to speech-to-text');
  check(g.P.chatCalls[0] === 'What is the weather like on Mars?', 'the heard words go to Chat as the next turn');
  check(g.el('#talkYou').textContent === 'What is the weather like on Mars?', 'your words show as a caption');
  check(g.said[0] === 'Mars is cold. Days average about minus 60 degrees Celsius.' || g.said[0] === 'Mars is cold.', `the first sentence is spoken first (${JSON.stringify(g.said[0])})`);
  const all = g.said.join(' | ');
  check(!/console|```/.test(all), 'code blocks are not read aloud');
  check(!/remember/i.test(all), '[remember: …] lines are not read aloud');
  check(/It is also very dry!/.test(all) && !/\*/.test(all), 'Markdown marks are dropped from speech');
  check(g.sources.length === g.said.length, `each spoken piece is played once (${g.sources.length} of ${g.said.length})`);
  check(g.el('#talkOrb').dataset.state === 'idle', 'it is ready for the next turn afterwards');
  check(!/console/.test(g.el('#talkBot').textContent) && /very dry/.test(g.el('#talkBot').textContent), 'the answer caption has no code');

  // 2. Holding the orb while it speaks stops the answer and the speech.
  g = page();
  g.P.answer = ['First sentence here. ', 'WAIT', 'Second sentence never said. '];
  g.hold.on = true;
  g.el('#voiceChatBtn').onclick(); await tick(5);
  await orbHold(g); await tick(30);
  check(g.el('#talkOrb').dataset.state === 'speaking', 'it speaks while the answer is still being written');
  g.hold.on = false;
  g.el('#talkOrb').fire('pointerdown'); await tick(5);
  check(g.P.stopped === 1, 'holding the orb again stops the answer');
  check(g.sources.every(s => s.stopped), 'and cuts the speech off at once');
  check(g.el('#talkOrb').dataset.state === 'listening', 'and listens again');
  g.el('#talkOrb').fire('pointerup'); await settle(g);
  check(!g.said.includes('Second sentence never said.'), 'nothing from the stopped answer is spoken later');

  // 3. Too short, nothing heard, Chat busy, voice not loaded.
  g = page(); g.el('#voiceChatBtn').onclick(); await tick(5);
  g.P.secs = 0.1; await orbHold(g); await settle(g);
  check(!g.calls.some(c => c[0] === '/gw/talk/stt') && /Hold the button/.test(g.el('#talkState').textContent), 'a tap that is too short asks to hold');
  g.P.secs = 1; g.P.stt = '  '; await orbHold(g); await settle(g);
  check(/didn.t catch/.test(g.el('#talkState').textContent) && !g.P.chatCalls.length, 'nothing heard: says so and sends nothing to Chat');
  g.P.stt = 'hello'; g.P.chatResult = null; await orbHold(g); await settle(g);
  check(/busy/.test(g.el('#talkState').textContent), 'Chat busy: says so');
  g.P.ready = false; g.el('#talkOrb').fire('pointerdown'); await tick(5);
  check(/not loaded/.test(g.el('#talkState').textContent), 'voice not loaded: says so instead of recording');
  g.P.ready = true; g.el('#talkOrb').fire('pointerdown'); g.el('#talkOrb').fire('pointerup'); await tick(5);
  check(!g.P.chatCalls.includes('quick') && /Hold the button/.test(g.el('#talkState').textContent) && g.el('#talkOrb').dataset.state === 'idle', 'letting go before the mic is ready records nothing');

  // 4. Close frees the microphone and hides the view.
  g.el('#talkClose').onclick();
  check(g.el('#talkView').hidden && g.mic.stopped, 'Close hides Talk and turns the microphone off');

  // 5. Kokoro speaks for your voice: a line says why, and goes when your voice answers again.
  g = page(); g.el('#voiceChatBtn').onclick(); await tick(5);
  g.P.answer = ['One. ', 'WAIT'];
  g.P.sayAnswers = [{ engine: 'kokoro', fallback: 'voice-busy' }];
  await orbHold(g); await tick(30);
  check(!g.el('#talkFb').hidden && /Kokoro/.test(g.el('#talkFb').textContent) && /busy/.test(g.el('#talkFb').textContent), `Kokoro standing in is shown with why ("${g.el('#talkFb').textContent}")`);
  g.P.release(); await settle(g);
  g.P.answer = ['Two.']; g.P.sayAnswers = [{ engine: 'chatterbox' }];
  await orbHold(g); await settle(g);
  check(g.el('#talkFb').hidden, 'the line goes when your voice answers again');
  check(g.calls.filter(c => c[0] === '/gw/talk/say').every(c => c[1].voice === ''), 'the page still asks for your voice: the desktop picks who speaks');

  // 6. What Talk loads on the GPU.
  g = page(); g.P.readyFor = ['llm']; g.P.st = { speech: 'ready', busy: 1 };
  g.el('#voiceChatBtn').onclick(); await tick(5);
  check(g.P.needs[0] === 'llm', 'your voice while a Studio job runs and Chat is loaded: Talk uses Chat as it is (no switch)');
  g = page(); g.P.readyFor = ['llm']; g.P.st = { speech: 'ready', busy: 0 };
  g.el('#voiceChatBtn').onclick(); await tick(5);
  check(g.P.needs[0] === 'talk', 'your voice with the GPU free: loads your voice beside Chat');
  g.el('#talkVoice').onchange({ target: { value: 'kokoro:bm_george' } }); await tick(5);
  check(g.P.needs.length === 1, 'picking a Kokoro voice while Chat is loaded switches nothing');
  g.P.answer = ['Fine.']; await orbHold(g); await settle(g);
  const lastSay = g.calls.filter(c => c[0] === '/gw/talk/say').pop();
  check(lastSay && lastSay[1].voice === 'kokoro:bm_george' && g.el('#talkFb').hidden, 'a Kokoro voice you picked is asked for by name, with no fallback line');
  g = page(); g.P.has.voice = false; g.P.readyFor = ['llm'];
  g.el('#voiceChatBtn').onclick(); await tick(5);
  check(g.P.needs[0] === 'llm' && g.el('#talkVoice').value === 'kokoro:af_heart' && !g.opts().some(o => o.value === 'Me'), 'without the GPU voice installed: Chat only, Kokoro\'s fallback voice, no cloned voices');

  // 7. The speech server: not installed, starting, failed.
  g = page(); g.P.has.speech = false; g.el('#voiceChatBtn').onclick(); await tick(5);
  check(g.el('#talkView').hidden && /Add it in Settings/.test(g.toasts.join(" ")), 'speech server not installed: says how to install it, Talk stays closed');
  g = page(); g.P.st = { speech: 'starting', busy: 0 }; let n = 0;
  g.P.onRefresh = () => { if (++n === 3) g.P.st = { speech: 'ready', busy: 0 }; };
  g.el('#voiceChatBtn').onclick(); await tick(40);
  check(n >= 3 && g.el('#talkOrb').dataset.state === 'idle' && g.el('#talkState').textContent === 'Hold to talk', 'waits for the speech server to load, then is ready');
  g = page(); g.P.st = { speech: 'error', speech_error: 'not installed', busy: 0 };
  g.el('#voiceChatBtn').onclick(); await tick(20);
  check(/could not start: not installed/.test(g.el('#talkState').textContent), 'speech server failed: says why');
  g.P.st = { speech: 'off', busy: 0 }; g.el('#talkOrb').fire('pointerdown'); await tick(5);
  check(/not loaded/.test(g.el('#talkState').textContent) && !g.calls.some(c => c[0] === '/gw/talk/stt'), 'speech server gone: says so instead of recording');

  if (fails) { console.log(fails + ' failed'); process.exit(1); }
  console.log('all ok');
})().catch(e => { console.error(e); process.exit(1); });
