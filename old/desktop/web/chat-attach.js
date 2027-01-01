// Northstar page: what Chat's attach button (and paste and drop) can take, read in the browser. Text, code and PDF go
// to any model as text in the message; images and video frames only to a model that can see; audio only to a model
// that can hear (llama-server's /props "modalities"). ChatAttach.read(file, caps) -> one attachment, or throws with
// why it can't go. Nothing here is sent anywhere: chat.js puts the result in the message.
// PDFs: a small text reader for PDFs that hold their own text (pages, content streams, object streams, Flate and
// ToUnicode maps); a scanned PDF (pictures of pages) has no text to read, and it says so.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
const ChatAttach = (() => {
  const TEXT_EXT = /\.(txt|md|markdown|csv|tsv|json|jsonl|xml|ya?ml|toml|ini|cfg|conf|log|html?|css|scss|js|mjs|cjs|jsx|ts|tsx|py|ps1|psm1|bat|cmd|sh|bash|zsh|c|h|cc|cpp|hpp|cs|java|kt|go|rs|rb|php|swift|lua|r|m|sql|tex|srt|vtt|gcode|scad|vue|svelte|dart|scala|pl|ex|exs|clj|hs|ml|fs|vb|asm|cmake|gradle|dockerfile|env|gitignore|patch|diff)$/i;
  const kindOf = f => {
    const t = (f.type || '').toLowerCase(), n = f.name || '';
    if (/\.[cm]?tsx?$/i.test(n)) return 'text';   // TypeScript: browsers often call .ts an MPEG video (video/mp2t)
    if (t.startsWith('image/')) return 'image';
    if (t.startsWith('video/')) return 'video';
    if (t.startsWith('audio/')) return 'audio';
    if (t === 'application/pdf' || /\.pdf$/i.test(n)) return 'pdf';
    if (t.startsWith('text/') || /json|xml|javascript|x-sh|x-python|yaml|toml|csv/.test(t) || TEXT_EXT.test(n) || /^(dockerfile|makefile|readme|license)$/i.test(n)) return 'text';
    return '';
  };
  // What the open model takes, for the file picker and the button's title.
  function accept(caps) {
    const a = ['text/*', 'application/pdf', '.pdf', '.md', '.csv', '.json', '.js', '.ts', '.py', '.ps1', '.html', '.css', '.xml', '.yaml', '.yml', '.toml', '.ini', '.log', '.c', '.cpp', '.h', '.cs', '.java', '.go', '.rs', '.rb', '.php', '.sh', '.bat', '.sql', '.lua', '.swift', '.kt'];
    if (caps.vision !== false) a.push('image/*', 'video/*');
    if (caps.audio) a.push('audio/*');
    return a.join(',');
  }
  function title(caps) {
    const k = ['text', 'code', 'PDFs'];
    if (caps.vision !== false) k.push('images', 'video (as frames)');
    if (caps.audio) k.push('audio');
    return 'Attach ' + k.slice(0, -1).join(', ') + ' or ' + k[k.length - 1];
  }
  // Text kept per file: up to half the model's context (about 3.5 characters a token), so the reply has room.
  const textCap = caps => Math.max(4000, Math.floor((caps.nctx || 16384) * 0.5 * 3.5));
  const fmtT = s => { s = Math.max(0, Math.round(s)); return Math.floor(s / 60) + ':' + String(s % 60).padStart(2, '0'); };

  async function read(file, caps) {
    const kind = kindOf(file);
    if (!kind) throw new Error(`${file.name} isn't a file Chat can read. It takes ${title(caps).replace(/^Attach /, '')}.`);
    if ((kind === 'image' || kind === 'video') && caps.vision === false) throw new Error('This model can\u2019t see, so images and video can\u2019t go to it. A model with vision can (pick one in the model menu).');
    if (kind === 'audio' && !caps.audio) throw new Error('This model can\u2019t hear audio. A model with an audio part (like Qwen2.5-Omni or Gemma 3n) can. To send what was said instead, use the microphone or a transcript.');
    if (kind === 'image') return { kind, name: file.name, url: await shrink(file) };
    if (kind === 'video') return Object.assign({ kind, name: file.name }, await videoFrames(file, caps.frames || 8));
    if (kind === 'audio') return Object.assign({ kind, name: file.name }, await audioClip(file, caps.audioSecs || 120));
    let text;
    if (kind === 'pdf') { text = await pdfText(await file.arrayBuffer()); if (!text.trim()) throw new Error(`${file.name} has no text to read (it may be scanned pages). Attach the pages as images instead.`); }
    else { const b = new Uint8Array(await file.arrayBuffer()); if (b.subarray(0, 4096).includes(0)) throw new Error(`${file.name} isn't plain text.`); text = new TextDecoder().decode(b); }
    const cap = textCap(caps), whole = text.length;
    return { kind, name: file.name, text: text.slice(0, cap), cut: whole > cap ? whole : 0 };
  }

  function shrink(file, max = 1280) {
    return new Promise((res, rej) => {
      const url = URL.createObjectURL(file), img = new Image();
      img.onload = () => { const s = Math.min(1, max / Math.max(img.width, img.height)); const cv = document.createElement('canvas'); cv.width = Math.round(img.width * s); cv.height = Math.round(img.height * s); cv.getContext('2d').drawImage(img, 0, 0, cv.width, cv.height); URL.revokeObjectURL(url); res(cv.toDataURL('image/jpeg', 0.85)); };
      img.onerror = () => { URL.revokeObjectURL(url); rej(new Error('Could not read that image')); };
      img.src = url;
    });
  }
  // A handful of frames, spread over the clip, as JPEGs. The browser has to be able to play the video.
  async function videoFrames(file, n, max = 768) {
    const url = URL.createObjectURL(file), v = document.createElement('video');
    v.muted = true; v.preload = 'auto'; v.playsInline = true; v.src = url;
    const once = ev => new Promise((res, rej) => { const ok = () => { off(); res(); }, bad = () => { off(); rej(new Error(`This browser can\u2019t play ${file.name}, so no frames could be taken from it.`)); };
      const off = () => { v.removeEventListener(ev, ok); v.removeEventListener('error', bad); }; v.addEventListener(ev, ok); v.addEventListener('error', bad); });
    try {
      await once('loadeddata');
      const dur = v.duration; if (!isFinite(dur) || dur <= 0) throw new Error(`Couldn\u2019t find how long ${file.name} is.`);
      const s = Math.min(1, max / Math.max(v.videoWidth, v.videoHeight)), cv = document.createElement('canvas');
      cv.width = Math.round(v.videoWidth * s); cv.height = Math.round(v.videoHeight * s);
      const frames = [], times = [];
      for (let i = 0; i < n; i++) {
        const t = dur * (i + 0.5) / n; v.currentTime = t; await once('seeked');
        cv.getContext('2d').drawImage(v, 0, 0, cv.width, cv.height); frames.push(cv.toDataURL('image/jpeg', 0.82)); times.push(fmtT(t));
      }
      return { frames, times, dur: fmtT(dur) };
    } finally { URL.revokeObjectURL(url); v.removeAttribute('src'); }
  }
  // 16 kHz mono WAV (what speech encoders use), up to the longest clip set in Chat settings.
  async function audioClip(file, maxSecs) {
    let abuf; try { abuf = await decode(await file.arrayBuffer()); } catch { throw new Error(`This browser can\u2019t read ${file.name}.`); }
    const secs = Math.min(abuf.duration, maxSecs), rate = 16000;
    const off = new OfflineAudioContext(1, Math.ceil(secs * rate), rate), src = off.createBufferSource();
    src.buffer = abuf; src.connect(off.destination); src.start();
    const { b64 } = wavBase64(await off.startRendering(), maxSecs);
    return { data: b64, secs: Math.round(secs), cut: abuf.duration > maxSecs + 0.5 ? Math.round(abuf.duration) : 0 };
  }

  /* ----- PDF text ----- */
  const latin1 = b => { let s = ''; for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode.apply(null, b.subarray(i, i + 0x8000)); return s; };
  async function inflate(bytes) {
    const ds = new DecompressionStream('deflate'), w = ds.writable.getWriter(), out = [];
    w.write(bytes).catch(() => {}); w.close().catch(() => {});
    const r = ds.readable.getReader();
    try { for (;;) { const { value, done } = await r.read(); if (done) break; out.push(value); } } catch { /* keep what came out */ }
    let n = 0; for (const c of out) n += c.length;
    const all = new Uint8Array(n); let o = 0; for (const c of out) { all.set(c, o); o += c.length; }
    return all;
  }
  function a85(b) {
    const s = latin1(b).replace(/^\s*<~/, '').replace(/~>[\s\S]*$/, '').replace(/\s+/g, ''), out = [];
    for (let i = 0; i < s.length;) {
      if (s[i] === 'z') { out.push(0, 0, 0, 0); i++; continue; }
      const g = s.slice(i, i + 5), n = g.length; i += 5;
      let v = 0; for (let k = 0; k < 5; k++) v = v * 85 + ((k < n ? g.charCodeAt(k) : 117) - 33);
      const four = [v >>> 24 & 255, v >>> 16 & 255, v >>> 8 & 255, v & 255]; out.push(...four.slice(0, n - 1));
    }
    return new Uint8Array(out);
  }
  function ahx(b) { const h = latin1(b).replace(/>[\s\S]*$/, '').replace(/[^0-9a-fA-F]/g, ''), out = new Uint8Array(Math.ceil(h.length / 2)); for (let i = 0; i < out.length; i++) out[i] = parseInt((h.slice(i * 2, i * 2 + 2) + '0').slice(0, 2), 16); return out; }
  async function pdfText(buf) {
    const bytes = new Uint8Array(buf), s = latin1(bytes), objs = new Map();
    const re = /(\d+)\s+\d+\s+obj\b/g; let m;
    while ((m = re.exec(s))) {
      const start = m.index + m[0].length, end = s.indexOf('endobj', start); if (end < 0) break;
      const body = s.slice(start, end), si = body.search(/\bstream\r?\n/);
      if (si >= 0) {
        const dict = body.slice(0, si), ds = start + si + body.slice(si).match(/^stream\r?\n/)[0].length;
        const lenM = dict.match(/\/Length\s+(\d+)(?!\s+\d+\s+R)/), es = s.lastIndexOf('endstream', end);
        const de = lenM && ds + +lenM[1] <= es ? ds + +lenM[1] : es;
        objs.set(+m[1], { dict, raw: bytes.subarray(ds, de) });
      } else objs.set(+m[1], { dict: body });
      re.lastIndex = end;
    }
    // A stream's bytes after its filters, in order (ASCII85, hex and Flate; others leave it unread).
    const data = async o => {
      if (!o || !o.raw) return new Uint8Array(0); if (o.data) return o.data;
      const f = o.dict.match(/\/Filter\s*(\[[^\]]*\]|\/\w+)/), names = f ? [...f[1].matchAll(/\/(\w+)/g)].map(x => x[1]) : [];
      let d = o.raw;
      for (const n of names) {
        if (n === 'FlateDecode' || n === 'Fl') d = await inflate(d);
        else if (n === 'ASCII85Decode' || n === 'A85') d = a85(d);
        else if (n === 'ASCIIHexDecode' || n === 'AHx') d = ahx(d);
        else { d = new Uint8Array(0); break; }
      }
      return (o.data = d);
    };
    // Objects kept inside object streams (most PDFs made since 2010 keep fonts and pages there).
    for (const o of [...objs.values()]) {
      if (!/\/Type\s*\/ObjStm/.test(o.dict)) continue;
      const t = latin1(await data(o)), first = +(o.dict.match(/\/First\s+(\d+)/) || [])[1], nums = t.slice(0, first).trim().split(/\s+/).map(Number);
      for (let i = 0; i < nums.length; i += 2) { const a = first + nums[i + 1], b = i + 3 < nums.length ? first + nums[i + 3] : t.length; if (!objs.has(nums[i])) objs.set(nums[i], { dict: t.slice(a, b) }); }
    }
    const ref = (d, key) => { const r = d.match(new RegExp('/' + key + '\\s+(\\d+)\\s+\\d+\\s+R')); return r ? objs.get(+r[1]) : null; };
    const inline = (d, key) => { const i = d.search(new RegExp('/' + key + '\\s*<<')); if (i < 0) return null; let k = d.indexOf('<<', i), depth = 0, j = k;
      for (; j < d.length; j++) { if (d.startsWith('<<', j)) { depth++; j++; } else if (d.startsWith('>>', j)) { depth--; j++; if (!depth) break; } } return d.slice(k, j + 1); };
    const sub = (d, key) => inline(d, key) || (ref(d, key) || {}).dict || '';
    // Pages in reading order, from the page tree.
    const pages = [];
    const walk = (o, seen) => { if (!o || seen.has(o)) return; seen.add(o);
      if (/\/Type\s*\/Page\b/.test(o.dict)) { pages.push(o); return; }
      const kids = (o.dict.match(/\/Kids\s*\[([^\]]*)\]/) || [])[1] || ''; for (const k of kids.matchAll(/(\d+)\s+\d+\s+R/g)) walk(objs.get(+k[1]), seen); };
    const roots = [...objs.values()].filter(o => /\/Type\s*\/Pages\b/.test(o.dict) && !/\/Parent\s+\d+/.test(o.dict));
    const seen = new Set(); for (const r of roots) walk(r, seen);
    if (!pages.length) for (const o of objs.values()) if (/\/Type\s*\/Page\b/.test(o.dict)) pages.push(o);
    const cmaps = new Map();
    const cmapOf = async fo => {
      if (cmaps.has(fo)) return cmaps.get(fo);
      const tu = fo && ref(fo.dict, 'ToUnicode'); let cm = null;
      if (tu) {
        const t = latin1(await data(tu)), map = new Map(); let width = 1;
        const cs = t.match(/begincodespacerange\s*<([0-9a-fA-F]+)>/); if (cs) width = cs[1].length / 2;
        const u16 = h => { let r = ''; for (let i = 0; i + 4 <= h.length; i += 4) r += String.fromCharCode(parseInt(h.slice(i, i + 4), 16)); return r; };
        for (const b of t.matchAll(/beginbfchar([\s\S]*?)endbfchar/g)) for (const p of b[1].matchAll(/<([0-9a-fA-F]+)>\s*<([0-9a-fA-F]*)>/g)) map.set(parseInt(p[1], 16), u16(p[2]));
        for (const b of t.matchAll(/beginbfrange([\s\S]*?)endbfrange/g)) for (const p of b[1].matchAll(/<([0-9a-fA-F]+)>\s*<([0-9a-fA-F]+)>\s*(<([0-9a-fA-F]+)>|\[([^\]]*)\])/g)) {
          const lo = parseInt(p[1], 16), hi = parseInt(p[2], 16);
          if (p[4] != null) { const base = parseInt(p[4], 16); for (let c = lo; c <= hi && c - lo < 65536; c++) map.set(c, String.fromCharCode(base + c - lo)); }
          else { const list = [...p[5].matchAll(/<([0-9a-fA-F]*)>/g)]; list.forEach((x, k) => map.set(lo + k, u16(x[1]))); }
        }
        cm = { map, width };
      }
      cmaps.set(fo, cm); return cm;
    };
    const out = [];
    for (const pg of pages) {
      let res = sub(pg.dict, 'Resources'), up = pg; while (!res && up) { up = ref(up.dict, 'Parent'); res = up ? sub(up.dict, 'Resources') : ''; }
      const fontDict = sub(res, 'Font'), fonts = new Map();
      for (const f of fontDict.matchAll(/\/([^\s/<>\[\]()]+)\s+(\d+)\s+\d+\s+R/g)) fonts.set(f[1], objs.get(+f[2]));
      const cont = (pg.dict.match(/\/Contents\s*(\[[^\]]*\]|\d+\s+\d+\s+R)/) || [])[1] || '';
      let src = ''; for (const c of cont.matchAll(/(\d+)\s+\d+\s+R/g)) src += latin1(await data(objs.get(+c[1]))) + '\n';
      out.push(await runText(src, fonts, cmapOf));
    }
    return out.join('\n\n').replace(/[ \t]+\n/g, '\n').replace(/\n{3,}/g, '\n\n').trim();
  }
  // The text operators of one page's content: Tf picks the font, Tj ' " TJ show strings, Td TD T* Tm ET move lines.
  async function runText(src, fonts, cmapOf) {
    let out = '', cm = null; const stack = [];
    const decodeStr = bytesStr => {
      if (!cm) return bytesStr;
      let r = ''; for (let i = 0; i + cm.width <= bytesStr.length; i += cm.width) {
        let c = 0; for (let k = 0; k < cm.width; k++) c = c * 256 + bytesStr.charCodeAt(i + k);
        r += cm.map.has(c) ? cm.map.get(c) : (cm.width === 1 ? String.fromCharCode(c) : '');
      }
      return r;
    };
    const lit = (i) => { let depth = 1, r = ''; i++;
      for (; i < src.length && depth; i++) { const ch = src[i];
        if (ch === '\\') { const n = src[++i]; const esc = { n: '\n', r: '\r', t: '\t', b: '\b', f: '\f' };
          if (esc[n]) r += esc[n]; else if (/[0-7]/.test(n)) { let o = n; while (o.length < 3 && /[0-7]/.test(src[i + 1])) o += src[++i]; r += String.fromCharCode(parseInt(o, 8)); } else if (n === '\r' || n === '\n') { if (n === '\r' && src[i + 1] === '\n') i++; } else r += n; }
        else if (ch === '(') { depth++; r += ch; } else if (ch === ')') { depth--; if (depth) r += ch; } else r += ch; }
      return [r, i]; };
    for (let i = 0; i < src.length; i++) {
      const ch = src[i];
      if (ch === '%') { while (i < src.length && src[i] !== '\n') i++; continue; }
      if (ch === '(') { const [r, j] = lit(i); stack.push({ s: r }); i = j - 1; continue; }
      if (ch === '<' && src[i + 1] !== '<') { const j = src.indexOf('>', i); if (j < 0) break; const h = src.slice(i + 1, j).replace(/\s+/g, ''); let r = ''; for (let k = 0; k < h.length; k += 2) r += String.fromCharCode(parseInt((h.slice(k, k + 2) + '0').slice(0, 2), 16)); stack.push({ s: r }); i = j; continue; }
      if (ch === '[') { stack.push('['); continue; }
      if (ch === ']') { const arr = []; while (stack.length && stack[stack.length - 1] !== '[') arr.unshift(stack.pop()); stack.pop(); stack.push({ a: arr }); continue; }
      if (/[\s<>]/.test(ch)) { if (ch === '<' || ch === '>') i++; continue; }
      let j = i; while (j < src.length && !/[\s()<>\[\]/%]/.test(src[j])) j++;
      if (ch === '/') { j = i + 1; while (j < src.length && !/[\s()<>\[\]/%]/.test(src[j])) j++; stack.push({ n: src.slice(i + 1, j) }); i = j - 1; continue; }
      const tok = src.slice(i, j); i = j - 1;
      if (/^[-+.\d]+$/.test(tok)) { stack.push(+tok); continue; }
      if (tok === 'Tf') { const name = stack.length >= 2 && stack[stack.length - 2]; cm = name && name.n ? await cmapOf(fonts.get(name.n)) : null; }
      else if (tok === 'Tj' || tok === "'" || tok === '"') { const t = stack.pop(); if (tok !== 'Tj') out += '\n'; if (t && t.s != null) out += decodeStr(t.s); }
      else if (tok === 'TJ') { const t = stack.pop(); for (const x of (t && t.a) || []) { if (x && x.s != null) out += decodeStr(x.s); else if (typeof x === 'number' && x < -200 && !/\s$/.test(out)) out += ' '; } }
      else if (tok === 'Td' || tok === 'TD') { const ty = stack[stack.length - 1]; if (typeof ty === 'number' && Math.abs(ty) > 0.5) out += '\n'; else if (!/\s$/.test(out)) out += ' '; }
      else if (tok === 'T*' || tok === 'ET') { if (!/\n$/.test(out)) out += '\n'; }
      else if (tok === 'Tm') { if (out && !/\n$/.test(out)) out += '\n'; }
      stack.length = 0;
    }
    return out;
  }
  return { read, accept, title, kindOf, pdfText, textCap, shrink };
})();
