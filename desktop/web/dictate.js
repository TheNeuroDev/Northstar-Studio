// Northstar page: the microphone in Chat's message box types what you say (voice to text). Tap it, speak, tap it again
// (it stops by itself after a minute). The desktop's speech server (speech-to-text on the CPU, the same one Voice chat
// uses: gw\talk.ps1) turns it into words, which go into the box at the cursor for you to edit and send; nothing is sent
// by itself, and no GPU model loads. Voice chat, where you speak and hear the answer, is the button next to New chat
// (talk.js). Uses decode() and wavBase64() from studio.js.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
const Dictate = (() => {
  const btn = $('#micBtn'), input = $('#chatInput');
  const MAX_SECS = 60, MIN_SECS = 0.4;
  const D = { mic: null, rec: null, t0: 0, timer: null, starting: false };
  const LABEL = { idle: 'Speak to type', rec: 'Stop and type what you said', hear: 'Typing what you said…' };
  function set(state) {
    btn.dataset.state = state; btn.setAttribute('aria-pressed', String(state === 'rec'));
    btn.title = LABEL[state]; btn.setAttribute('aria-label', LABEL[state]);
  }
  function freeMic() { if (D.mic) { D.mic.getTracks().forEach(t => t.stop()); D.mic = null; } }
  // The speech server starts when you start speaking, so its models load while you talk.
  async function speechReady() {
    for (let i = 0; i < 120; i++) {
      const st = S.st || {};
      if (st.speech === 'ready') return true;
      if (st.speech === 'error') return false;
      if (st.speech === 'off' && i % 10 === 9) post('/gw/talk/start', {}).catch(() => {});
      await sleep(500); await refreshStatus();
    }
    return false;
  }
  async function start() {
    if (!installed('speech')) { toast(typeof Install !== 'undefined' && Install.wait('voice') || 'Speaking to type needs the speech server. Install it with tools\\setup-audio.ps1 on your computer.', 'error', 6000); return; }
    if (!navigator.mediaDevices || !window.MediaRecorder) { toast('This browser can\u2019t record audio here.', 'error', 5000); return; }
    D.starting = true;
    post('/gw/talk/start', {}).catch(() => {});
    try { D.mic = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true } }); }
    catch (e) { D.starting = false; toast('Microphone unavailable: ' + (e.message || e.name), 'error', 6000); return; }
    D.starting = false;
    const chunks = [];
    try { D.rec = new MediaRecorder(D.mic); } catch (e) { freeMic(); set('idle'); toast('This browser can\u2019t record audio here.', 'error', 5000); return; }
    D.rec.ondataavailable = e => { if (e.data && e.data.size) chunks.push(e.data); };
    D.rec.onstop = () => done(new Blob(chunks, { type: D.rec.mimeType || 'audio/webm' }), (performance.now() - D.t0) / 1000);
    D.rec.start(); D.t0 = performance.now(); set('rec');
    D.timer = setTimeout(stop, MAX_SECS * 1000);
  }
  function stop() { clearTimeout(D.timer); if (D.rec && D.rec.state === 'recording') D.rec.stop(); }
  async function done(blob, secs) {
    D.rec = null; freeMic();
    if (secs < MIN_SECS) { set('idle'); toast('Tap the microphone, speak, then tap it again.', 'info', 3600); return; }
    set('hear');
    try {
      if (!await speechReady()) throw new Error((S.st && S.st.speech_error) || 'the speech server didn\u2019t start (see logs\\speech-server.log on your computer)');
      const { b64 } = wavBase64(await decode(await blob.arrayBuffer()), MAX_SECS);
      const text = ((await post('/gw/talk/stt', { wav: b64 })).text || '').trim();
      if (text) insert(text); else toast('I didn\u2019t catch that. Try again.', 'info', 3600);
    } catch (e) { toast('Could not type that: ' + e.message, 'error', 6000); }
    set('idle');
  }
  // Into the box at the cursor (or over the selection), with a space on either side where it needs one.
  function insert(text) {
    const v = input.value, a = input.selectionStart == null ? v.length : input.selectionStart, b = input.selectionEnd == null ? a : input.selectionEnd;
    const before = v.slice(0, a), after = v.slice(b);
    const left = before && !/\s$/.test(before) ? ' ' : '', right = after && !/^\s/.test(after) ? ' ' : '';
    input.value = before + left + text + right + after;
    const at = (before + left + text).length;
    input.focus(); if (input.setSelectionRange) input.setSelectionRange(at, at);
    input.dispatchEvent(new Event('input'));
  }
  btn.onclick = () => { if (btn.dataset.state === 'hear' || D.starting) return; if (D.rec) stop(); else start(); };
  set('idle');
  return { stop, get recording() { return !!D.rec; } };
})();
