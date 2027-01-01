// Chat: your voice and its voice. Read aloud says an answer sentence by sentence, also while it is still being written; one press on the
// microphone listens, Stop stands in its place, and what you said is put into the box for you to look at first. Both use the speech server of today (gw\talk.ps1), on the processor. Map: AGENTS.md "Code map".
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
let now = null;   // { b, n, src, on }
export function stop() { const n = now; now = null; if (!n) return; n.on = false; try { n.src && n.src.stop(); } catch {} n.b && face(n.b, false); }
function face(b, on) { swap(b, () => { b.querySelector('svg').innerHTML = on ? I.stop : I.aloud; }); b.title = on ? 'Stop reading' : 'Read aloud'; b.setAttribute('aria-label', b.title); b.setAttribute('aria-pressed', on); }
// Whole sentences, the short ones together, never longer than the voice takes at once.
export function sentences(t, together = true) {
  const l = []; for (let s of plain(t).split(/(?<=[.!?\u2026]["'\u2019\u201d)\]]*)\s+|\n+/)) { s = s.replace(/\s+/g, ' ').trim(); if (!/[\p{L}\p{N}]/u.test(s)) continue; while (s.length > 500) { const i = s.lastIndexOf(' ', 500), c = i > 200 ? i : 500; l.push(s.slice(0, c)); s = s.slice(c).trim(); } if (together && l.length > 1 && l.at(-1).length < 80 && l.at(-1).length + s.length < 300) l[l.length - 1] += ' ' + s; else l.push(s); } return l;
}
export function aloud(m) {
  const b = sign('Read aloud', I.aloud, async () => {
    const was = now && now.b === b; stop(); if (was) return; const me = now = { b, n: m.n, on: true, src: null }, l = sentences(m.text); face(b, true); read(me, async i => l[i]);
  }, 'mini'), on = now && now.n === m.n; if (on) now.b = b; if (on) face(b, true); else b.setAttribute('aria-pressed', 'false'); return b;
}
// An answer as it is written: each sentence as soon as it is whole. get() -> { text, over }, or null: it is not on the screen any more.
export function follow(n, get) {
  stop(); const me = now = { b: null, n, on: true, src: null };
  read(me, async i => { for (; me.on; await wait(150)) { const g = get(); if (!g) return; const l = sentences(g.text, false); if (i < l.length - (g.over ? 0 : 1)) return l[i]; if (g.over) return; } });
}
// The next one is made while this one is heard.
async function read(me, at) {
  try { audio().resume(); } catch {}
  try {
    const one = async i => { const s = await at(i); return s && me.on ? audio().decodeAudioData(Uint8Array.from(atob((await post('say', { text: s, voice: store.get('talkVoice', '') })).wav), c => c.charCodeAt(0)).buffer) : null; };
    if (!await ready(() => me.on)) return; let next = one(0);
    for (let i = 1, buf; me.on && (buf = await next); i++) { next = one(i); next.catch(() => {}); if (me.on) await new Promise(done => { const s = me.src = audio().createBufferSource(); s.buffer = buf; s.connect(audio().destination); s.onended = done; s.start(); }); }
  } catch (e) { if (me.on) say('That could not be read aloud.', { kind: 'error', details: e.message }); } finally { if (now === me) stop(); }
}

/* ---------------- the microphone ---------------- */
const MOST = 60; let mic = null;
// You went somewhere else: nobody listens any more, and what was heard so far is dropped.
export function hush() { stop(); if (!mic) return; mic.drop = true; mic.end(); }
export function dictate(put, stand) {
  if (mic) { mic.end(); return; }
  if (!navigator.mediaDevices || !window.MediaRecorder) return void say('This browser can\'t record sound here.', { kind: 'info' });
  stop(); try { audio().resume(); } catch {} const me = mic = { on: true, end() { me.on = false; me.rec && me.rec.state === 'recording' ? me.rec.stop() : over(); } }, over = () => { me.on = false; me.stream && me.stream.getTracks().forEach(t => t.stop()); if (mic === me) mic = null; stand(''); };
  stand('listens'); post('start', {}).catch(() => {});
  (async () => {
    try { me.stream = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true } }); } catch (e) { over(); return void say('The microphone can\'t be used. Allow it for this page in your browser.', { kind: 'error', details: e.message || e.name }); }
    if (!me.on) return over();
    const l = [], t0 = performance.now(); me.rec = new MediaRecorder(me.stream); me.rec.ondataavailable = e => { if (e.data.size) l.push(e.data); }; me.stream.getTracks()[0].onended = () => me.end(); me.rec.start();   // a headset that is pulled out, a phone that sleeps
    const most = setTimeout(() => { say('A minute is the most at once. Press the microphone again to go on.', { kind: 'info' }); me.end(); }, MOST * 1000);
    me.rec.onstop = async () => {
      clearTimeout(most); const secs = (performance.now() - t0) / 1000; me.stream.getTracks().forEach(t => t.stop()); if (secs < .4 || me.drop) return over(); stand('writes');
      try { const wav = await wave(new Blob(l, { type: me.rec.mimeType })); if (me.drop || !await ready(() => mic === me && !me.drop)) return over(); const text = ((await post('stt', { wav })).text || '').trim(); if (me.drop) return over(); text ? put(text) : say('Nothing was understood. Try once more, a little closer.', { kind: 'info' }); } catch (e) { if (!me.drop) say('What you said could not be turned into words.', { kind: 'error', details: e.message }); } over();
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
