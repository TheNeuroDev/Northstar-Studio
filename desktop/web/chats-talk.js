// Chat: your voice and its voice. Read aloud says an answer sentence by sentence; the microphone turns what you say into words in the box, for
// you to look at first. Both use the speech server of today (gw\talk.ps1), on the processor. Map: AGENTS.md "Code map".
import { get, store, wait } from 'kit';
import { live } from 'live';
import { say } from 'say';
import { swap } from 'chat-move';
import { plain } from 'chat-md';
import { I, sign } from 'chat-base';

let ctx = null; const audio = () => ctx || (ctx = new (window.AudioContext || window.webkitAudioContext)());
const post = (what, body, ms = 60000) => get('/gw/talk/' + what, { body, ms });
// It starts with the first use and needs a few seconds then.
async function ready(go) {
  for (let i = 0; go(); i++) { const s = live.status && live.status.speech; if (s === 'ready') return true; if (s === 'error' || i > 200) break; if (i % 20 === 0) post('start', {}).catch(() => {}); await wait(300); }
  if (go()) say('The voice didn\'t start.', { kind: 'error', details: (live.status && live.status.speech_error) || 'The speech server gave no reason.' }); return false;
}

/* ---------------- read aloud ---------------- */
let now = null;   // { b, src, on }
export function stop() { const n = now; now = null; if (!n) return; n.on = false; try { n.src && n.src.stop(); } catch {} face(n.b, false); }
function face(b, on) { swap(b, () => { b.querySelector('svg').innerHTML = on ? I.stop : I.aloud; }); b.title = on ? 'Stop reading' : 'Read aloud'; b.setAttribute('aria-label', b.title); b.setAttribute('aria-pressed', on); }
// Whole sentences, the short ones together, never longer than the voice takes at once.
export function sentences(t) {
  const l = []; for (let s of plain(t).split(/(?<=[.!?\u2026]["'\u2019\u201d)\]]*)\s+|\n+/)) { s = s.replace(/\s+/g, ' ').trim(); if (!/[\p{L}\p{N}]/u.test(s)) continue; while (s.length > 500) { const i = s.lastIndexOf(' ', 500), c = i > 200 ? i : 500; l.push(s.slice(0, c)); s = s.slice(c).trim(); } if (l.length > 1 && l.at(-1).length < 80 && l.at(-1).length + s.length < 300) l[l.length - 1] += ' ' + s; else l.push(s); } return l;
}
export function aloud(m) {
  const b = sign('Read aloud', I.aloud, async () => {
    const was = now && now.b === b; stop(); if (was) return; const me = now = { b, on: true, src: null }; face(b, true); try { audio().resume(); } catch {}
    try {
      if (!await ready(() => me.on)) return;
      const one = s => post('say', { text: s, voice: store.get('talkVoice', '') }).then(r => audio().decodeAudioData(Uint8Array.from(atob(r.wav), c => c.charCodeAt(0)).buffer)), l = sentences(m.text); let next = l.length ? one(l[0]) : null;
      for (let i = 0; i < l.length && me.on; i++) { const buf = await next; next = i + 1 < l.length ? one(l[i + 1]) : null; next && next.catch(() => {}); if (me.on) await new Promise(done => { const s = me.src = audio().createBufferSource(); s.buffer = buf; s.connect(audio().destination); s.onended = done; s.start(); }); }
    } catch (e) { if (me.on) say('That could not be read aloud.', { kind: 'error', details: e.message }); } finally { if (now === me) stop(); }
  }, 'mini'); b.setAttribute('aria-pressed', 'false'); return b;
}

/* ---------------- the microphone ---------------- */
const MOST = 60; let mic = null;
export const listening = () => !!mic;
export function dictate(put, stand) {
  if (mic) { mic.end(); return; }
  if (!navigator.mediaDevices || !window.MediaRecorder) return void say('This browser can\'t record sound here.', { kind: 'info' });
  stop(); const me = mic = { on: true, end() { me.on = false; me.rec && me.rec.state === 'recording' ? me.rec.stop() : over(); } }, over = () => { me.on = false; me.stream && me.stream.getTracks().forEach(t => t.stop()); if (mic === me) mic = null; stand(''); };
  stand('listens'); post('start', {}).catch(() => {});
  (async () => {
    try { me.stream = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true } }); } catch (e) { over(); return void say('The microphone can\'t be used. Allow it for this page in your browser.', { kind: 'error', details: e.message || e.name }); }
    if (!me.on) return over();
    const l = [], t0 = performance.now(); me.rec = new MediaRecorder(me.stream); me.rec.ondataavailable = e => { if (e.data.size) l.push(e.data); }; me.rec.start(); const most = setTimeout(() => me.end(), MOST * 1000);
    me.rec.onstop = async () => {
      clearTimeout(most); const secs = (performance.now() - t0) / 1000; me.stream.getTracks().forEach(t => t.stop()); if (secs < .4) return over(); stand('writes');
      try { const wav = await wave(new Blob(l, { type: me.rec.mimeType })); if (!await ready(() => mic === me)) return over(); const text = ((await post('stt', { wav })).text || '').trim(); text ? put(text) : say('Nothing was understood. Try once more, a little closer.', { kind: 'info' }); } catch (e) { say('What you said could not be turned into words.', { kind: 'error', details: e.message }); } over();
    };
  })();
}
// 16 kHz, one channel: what the speech server listens to.
async function wave(blob) {
  const a = await audio().decodeAudioData(await blob.arrayBuffer()), rate = 16000, o = new OfflineAudioContext(1, Math.max(1, Math.ceil(a.duration * rate)), rate), s = o.createBufferSource(); s.buffer = a; s.connect(o.destination); s.start();
  const d = (await o.startRendering()).getChannelData(0), v = new DataView(new ArrayBuffer(44 + d.length * 2)), w = (i, t) => { for (let k = 0; k < t.length; k++) v.setUint8(i + k, t.charCodeAt(k)); };
  w(0, 'RIFF'); v.setUint32(4, 36 + d.length * 2, true); w(8, 'WAVEfmt '); v.setUint32(16, 16, true); v.setUint16(20, 1, true); v.setUint16(22, 1, true); v.setUint32(24, rate, true); v.setUint32(28, rate * 2, true); v.setUint16(32, 2, true); v.setUint16(34, 16, true); w(36, 'data'); v.setUint32(40, d.length * 2, true);
  for (let i = 0; i < d.length; i++) v.setInt16(44 + i * 2, Math.max(-1, Math.min(1, d[i])) * 32767, true);
  const b = new Uint8Array(v.buffer); let t = ''; for (let i = 0; i < b.length; i += 0x8000) t += String.fromCharCode(...b.subarray(i, i + 0x8000)); return btoa(t);
}
