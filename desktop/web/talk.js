// Northstar page: Voice chat (the button next to New chat): push-to-talk voice chat in the open Chat. The microphone in
// the message box is dictation instead (dictate.js).
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
// Hold the orb and speak; let go and the speech server's speech-to-text (CPU) turns it into text, Chat answers as
// usual, and each finished sentence is spoken while the rest is still being written. Holding the orb again stops
// the answer and its speech at once. Uses audioCtx(), decode() and wavBase64() from studio.js.
// Voices: your own (Chatterbox on the GPU, loaded beside the Chat model: mode.ps1 talk) or a Kokoro preset voice
// (CPU, needs only Chat). When your voice can't speak (not loaded, busy with a Studio job, failed), the desktop has
// Kokoro say the sentence instead and the answer says why (gw\talk.ps1); Talk shows that in a line.
'use strict';
const Talk = (() => {
  const K = { open: false, mic: null, rec: null, t0: 0, gen: 0, said: 0, pend: '', first: true,
              src: null, chain: Promise.resolve(), voice: store.get('talkVoice', ''), need: null, fb: null };
  const view = $('#talkView'), orb = $('#talkOrb'), stateEl = $('#talkState'), you = $('#talkYou'), bot = $('#talkBot');
  const fbEl = $('#talkFb');
  const MIN_SECS = 0.4, MAX_SECS = 60, NEED_TALK = { engine: 'talk', profile: null }, NEED_CHAT = { engine: 'llm', profile: null };
  const FB_WHY = { 'voice-off': 'your voices are not loaded on the GPU', 'voice-busy': 'your voice is busy with a Studio job',
                   'voice-error': 'your voice did not answer' };
  const WORDS = { idle: 'Hold to talk', listening: 'Listening… let go when you are done', hearing: 'Hearing you…',
                  thinking: 'Thinking…', speaking: 'Speaking · hold to interrupt' };
  function setState(s, msg) { orb.dataset.state = s; stateEl.textContent = msg || WORDS[s] || ''; }

  const isKokoro = v => /^kokoro:/.test(v || '');
  // What the GPU has to run. Your voices need Chatterbox beside the Chat model (mode.ps1 talk); a Kokoro voice needs
  // only Chat. If the GPU is busy with a job (switching now would stop it) and Chat is loaded, Talk uses Chat as it is
  // and Kokoro speaks for your voice until the job is done.
  function need() {
    if (isKokoro(K.voice) || !installed('voice')) return NEED_CHAT;
    if (isReady(NEED_TALK)) return NEED_TALK;
    const st = S.st || {}, busy = st.busy > 0 || !!st.clip || !!st.agent_job;
    return busy && isReady(NEED_CHAT) ? NEED_CHAT : NEED_TALK;
  }
  const needLabel = n => n === NEED_TALK ? ENGINE_LABEL.talk : ENGINE_LABEL.llm;
  async function open() {
    if (typeof Dictate !== 'undefined') Dictate.stop();   // one microphone at a time: dictation stops (and types what it heard) first
    if (!installed('speech')) { toast(typeof Install !== 'undefined' && Install.wait('voice') || 'Voice chat needs its speech server. Install it with tools\\setup-audio.ps1 on your computer.', 'error', 6000); return; }
    post('/gw/talk/start', {}).catch(e => toast('Voice chat could not start: ' + e.message, 'error', 6000));
    K.need = need();
    ensure(K.need, needLabel(K.need), show);
  }
  async function show() {
    if (K.open) return;
    K.open = true; view.hidden = false; you.textContent = ''; bot.textContent = ''; fallback(null);
    setState('idle', 'Starting…');
    const mic = micOn();
    if (!await speechUp()) return;
    await loadVoices();
    if (await mic) setState('idle');
    orb.focus();
  }
  // The CPU speech server (hearing + Kokoro) starts when Talk opens; its models take a few seconds to load.
  async function speechUp() {
    for (let i = 0; K.open; i++) {
      const st = S.st || {};
      if (st.speech === 'ready') return true;
      if (st.speech === 'error' || i >= 240) { setState('idle', 'Voice chat could not start: ' + (st.speech_error || 'see logs\\speech-server.log on your computer')); return false; }
      if (st.speech === 'off' && i % 10 === 9) post('/gw/talk/start', {}).catch(() => {});
      await sleep(500); await refreshStatus();
    }
    return false;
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
  // Your voices (when the GPU voice is installed) and Kokoro's, from the speech server.
  async function loadVoices() {
    const sel = $('#talkVoice'), values = [];
    let r = {};
    try { r = await req('/gw/talk/voices'); } catch { /* keep the list as it is */ }
    const group = label => { const g = document.createElement('optgroup'); g.label = label; return g; };
    const add = (g, text, value) => { g.append(new Option(text, value)); values.push(value); };
    sel.innerHTML = '';
    if (installed('voice')) {
      const g = group('Your voices · GPU');
      add(g, 'Built-in voice', '');
      for (const n of r.cloned || []) add(g, n, n);
      sel.append(g);
    }
    if ((r.kokoro || []).length) {
      const g = group('Kokoro · CPU, preset voices');
      for (const v of r.kokoro) add(g, v.label, 'kokoro:' + v.id);
      sel.append(g);
    }
    if (!values.includes(K.voice)) K.voice = installed('voice') ? '' : (r.fallback ? 'kokoro:' + r.fallback : values[0] || '');
    sel.value = K.voice;
    if (r.stt && !r.stt.ready) setState('idle', 'Speech-to-text is not ready: ' + (r.stt.error || 'try again in a moment'));
  }
  // A line under the orb while Kokoro speaks for your voice, with why. null hides it.
  function fallback(why) {
    K.fb = why;
    fbEl.hidden = !why;
    fbEl.textContent = why ? 'Kokoro is answering on the CPU: ' + (FB_WHY[why] || why) + '.' : '';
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
    if (!isReady(K.need || NEED_TALK) || (S.st || {}).speech !== 'ready') { setState('idle', 'Chat or its voice is not loaded right now. Close Voice chat and open it again.'); return; }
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
      .then(r => {
        if (gen === K.gen && !isKokoro(K.voice) && (r.fallback || null) !== K.fb) fallback(r.fallback || null);
        return decode(Uint8Array.from(atob(r.wav), ch => ch.charCodeAt(0)).buffer);
      });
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

  $('#voiceChatBtn').onclick = open;
  $('#talkClose').onclick = close;
  $('#talkVoice').onchange = e => {
    K.voice = e.target.value; store.set('talkVoice', K.voice); fallback(null);
    const n = need();   // your voice while only Chat is loaded: load it beside Chat, unless the GPU is busy
    if (n !== K.need) { K.need = n; if (!isReady(n)) ensure(n, needLabel(n), () => setState('idle')); }
  };
  orb.addEventListener('pointerdown', e => { e.preventDefault(); try { orb.setPointerCapture(e.pointerId); } catch {} press(); });
  orb.addEventListener('pointerup', release);
  orb.addEventListener('pointercancel', release);
  orb.addEventListener('contextmenu', e => e.preventDefault());   // a long press must not open the phone's menu
  orb.addEventListener('keydown', e => { if ((e.key === ' ' || e.key === 'Enter') && !e.repeat) { e.preventDefault(); press(); } });
  orb.addEventListener('keyup', e => { if (e.key === ' ' || e.key === 'Enter') { e.preventDefault(); release(); } });
  view.addEventListener('keydown', e => { if (e.key === 'Escape') close(); });
  return { open, close, get isOpen() { return K.open; } };
})();
