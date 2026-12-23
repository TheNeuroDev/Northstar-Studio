// Northstar page: Talk: push-to-talk voice chat in the open Chat (Chat model + voice server, mode.ps1 talk).
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
// Hold the orb and speak; let go and the voice server's speech-to-text (CPU) turns it into text, Chat answers as
// usual, and each finished sentence is spoken while the rest is still being written. Holding the orb again stops
// the answer and its speech at once. Uses audioCtx(), decode() and wavBase64() from studio.js.
'use strict';
const Talk = (() => {
  const K = { open: false, mic: null, rec: null, t0: 0, gen: 0, said: 0, pend: '', first: true,
              src: null, chain: Promise.resolve(), voice: store.get('talkVoice', '') };
  const view = $('#talkView'), orb = $('#talkOrb'), stateEl = $('#talkState'), you = $('#talkYou'), bot = $('#talkBot');
  const MIN_SECS = 0.4, MAX_SECS = 60, NEED = { engine: 'talk', profile: null };
  const WORDS = { idle: 'Hold to talk', listening: 'Listening… let go when you are done', hearing: 'Hearing you…',
                  thinking: 'Thinking…', speaking: 'Speaking · hold to interrupt' };
  function setState(s, msg) { orb.dataset.state = s; stateEl.textContent = msg || WORDS[s] || ''; }

  async function open() {
    if (!installed('voice')) { toast('Talk needs the voice engine. Install it with tools\\setup-audio.ps1 on your desktop.', 'error', 6000); return; }
    ensure(NEED, ENGINE_LABEL.talk, show);
  }
  async function show() {
    if (K.open) return;
    K.open = true; view.hidden = false; you.textContent = ''; bot.textContent = '';
    setState('idle');
    loadVoices();
    await micOn();
    orb.focus();
  }
  async function micOn() {
    if (K.mic) return true;
    if (!navigator.mediaDevices || !window.MediaRecorder) { setState('idle', 'This browser cannot record audio here.'); return false; }
    // Echo cancellation on (unlike Add voice): the phone's speaker must not be heard as the next question.
    try { K.mic = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true } }); return true; }
    catch (e) { setState('idle', 'Microphone unavailable: ' + (e.message || e.name)); return false; }
  }
  function close() {
    if (!K.open) return;
    interrupt();
    if (K.rec && K.rec.state !== 'inactive') { K.rec.onstop = null; K.rec.stop(); }
    K.rec = null;
    if (K.mic) { K.mic.getTracks().forEach(t => t.stop()); K.mic = null; }
    K.open = false; view.hidden = true;
  }
  async function loadVoices() {
    const sel = $('#talkVoice');
    try {
      const r = await req('/gw/voice/voices');
      sel.innerHTML = '';
      sel.append(new Option('Built-in voice', ''));
      for (const v of r.voices || []) sel.append(new Option(v.name, v.name));
      sel.value = [...sel.options].some(o => o.value === K.voice) ? K.voice : '';
    } catch { /* the built-in voice still works */ }
  }

  // Stop whatever is being said or written: a newer turn (K.gen) makes every older callback a no-op.
  function interrupt() {
    K.gen++;
    if (K.src) { try { K.src.stop(); } catch {} K.src = null; }
    K.chain = Promise.resolve();
    if (Chat.streaming) Chat.stop();
  }
  async function press() {
    if (!K.open || (K.rec && K.rec.state === 'recording')) return;
    K.holding = true;
    try { audioCtx().resume(); } catch {}   // iOS plays audio only after a tap has started it
    interrupt();
    if (!isReady(NEED)) { setState('idle', 'The voice is not loaded right now. Close Talk and open it again.'); return; }
    if (!await micOn()) return;
    if (!K.holding) { setState('idle', 'Hold the button while you talk.'); return; }   // let go before the mic was ready
    const chunks = [];
    K.rec = new MediaRecorder(K.mic);
    K.rec.ondataavailable = e => { if (e.data && e.data.size) chunks.push(e.data); };
    K.rec.onstop = () => heard(new Blob(chunks, { type: K.rec.mimeType || 'audio/webm' }), (performance.now() - K.t0) / 1000);
    K.rec.start(); K.t0 = performance.now();
    setState('listening');
  }
  function release() { K.holding = false; if (K.rec && K.rec.state === 'recording') K.rec.stop(); }

  async function heard(blob, secs) {
    const gen = K.gen;
    K.rec = null;
    if (secs < MIN_SECS) { setState('idle', 'Hold the button while you talk.'); return; }
    setState('hearing');
    let text = '';
    try {
      const { b64 } = wavBase64(await decode(await blob.arrayBuffer()), MAX_SECS);
      text = ((await post('/gw/talk/stt', { wav: b64 })).text || '').trim();
    } catch (e) { if (gen === K.gen) setState('idle', 'Could not hear that: ' + e.message); return; }
    if (gen !== K.gen) return;
    if (!text) { setState('idle', 'I didn\u2019t catch that. Hold and try again.'); return; }
    you.textContent = text; bot.textContent = '';
    setState('thinking');
    K.said = 0; K.pend = ''; K.first = true;
    const m = await Chat.talk(text, t => { if (gen === K.gen) feed(t, false, gen); });
    if (gen !== K.gen) return;
    if (!m) { setState('idle', 'Chat is busy. Try again in a moment.'); return; }
    if (m.error && !m.text) { setState('idle', m.error); return; }
    feed(m.text, true, gen);
    await K.chain;
    if (gen === K.gen) setState('idle');
  }

  // The answer so far: show it, and hand each finished sentence to the voice. Short sentences are joined (fewer
  // requests), except the first, which is spoken as soon as it is complete. Positions count in the cleaned text,
  // which only grows at its end while the answer is written.
  function feed(text, done, gen) {
    const c = clean(text);
    bot.textContent = c.replace(/\s+/g, ' ').trim();
    const SENT = /[.!?\u2026]+["'\u2019\u201d)\]]*(?=\s)|\n/g;
    let end = K.said;
    for (let rest = c.slice(K.said), m; (m = SENT.exec(rest));) end = K.said + m.index + m[0].length;
    if (done) end = c.length;
    if (end > K.said) { K.pend += c.slice(K.said, end); K.said = end; }
    if (K.pend.trim() && (done || K.first || K.pend.length >= 80)) { say(K.pend, gen); K.pend = ''; K.first = false; }
  }
  // What the voice should say: lines kept, but no code blocks, Markdown marks, links or [remember: …] lines.
  function clean(s) {
    let inside = false;
    return String(s).split('\n').map(line => {
      if (/^\s*(```|~~~)/.test(line)) { inside = !inside; return ''; }
      if (inside || /^\s*\[remember:/i.test(line)) return '';
      return line.replace(/\[([^\]]+)\]\([^)]*\)/g, '$1').replace(/https?:\/\/\S+/g, 'a link')
        .replace(/^\s*(#{1,6}|[-*+]|\d+[.)]|>)\s+/, '').replace(/[*_`~|#]/g, '');
    }).join('\n');
  }
  function say(raw, gen) {
    let line = raw.replace(/\s+/g, ' ').trim();
    while (line.length > 500) {   // one request per sentence-sized piece (the gateway takes up to 600 characters)
      const cut = line.lastIndexOf(' ', 500) > 200 ? line.lastIndexOf(' ', 500) : 500;
      say(line.slice(0, cut), gen); line = line.slice(cut).trim();
    }
    if (!/[\p{L}\p{N}]/u.test(line)) return;
    // Ask for the audio now (the desktop renders the next sentence while this one plays); play them in order.
    const audio = post('/gw/talk/say', { text: line, voice: K.voice })
      .then(r => decode(Uint8Array.from(atob(r.wav), ch => ch.charCodeAt(0)).buffer));
    audio.catch(() => {});
    K.chain = K.chain.then(async () => {
      if (gen !== K.gen) return;
      let buf;
      try { buf = await audio; } catch (e) { if (gen === K.gen) toast('Could not speak that: ' + e.message, 'error'); return; }
      if (gen !== K.gen) return;
      setState('speaking');
      await play(buf);
    });
  }
  function play(buf) {
    return new Promise(res => {
      const c = audioCtx(), s = c.createBufferSource();
      s.buffer = buf; s.connect(c.destination); s.onended = () => { if (K.src === s) K.src = null; res(); };
      K.src = s; s.start();
    });
  }

  $('#talkBtn').onclick = open;
  $('#talkClose').onclick = close;
  $('#talkVoice').onchange = e => { K.voice = e.target.value; store.set('talkVoice', K.voice); };
  orb.addEventListener('pointerdown', e => { e.preventDefault(); try { orb.setPointerCapture(e.pointerId); } catch {} press(); });
  orb.addEventListener('pointerup', release);
  orb.addEventListener('pointercancel', release);
  orb.addEventListener('contextmenu', e => e.preventDefault());   // a long press must not open the phone's menu
  orb.addEventListener('keydown', e => { if ((e.key === ' ' || e.key === 'Enter') && !e.repeat) { e.preventDefault(); press(); } });
  orb.addEventListener('keyup', e => { if (e.key === ' ' || e.key === 'Enter') { e.preventDefault(); release(); } });
  view.addEventListener('keydown', e => { if (e.key === 'Escape') close(); });
  return { open, close, get isOpen() { return K.open; } };
})();
