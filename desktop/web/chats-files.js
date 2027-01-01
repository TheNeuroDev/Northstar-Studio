// The new Chat: what a file holds, read here in the browser, so the computer gets text and pictures and never has to open a file itself.
// read(file, how) -> { kind: 'image', name, url } for a picture (it goes with the message), else what POST /api/v1/chat/file takes:
// { kind, name, bytes, pages, scans, frames, times, sound, original }, and two for the page: left (how many pages could not go along)
// and note (a sentence for the person, or ''). What goes wrong is thrown as a plain sentence. Map: AGENTS.md "Code map".
const MB = 1048576, KEEP = 25 * MB, MOST = 300 * MB;   // KEEP: the file itself is kept up to this size. MOST: read at all
const PART = 3000;       // letters in a part of a text or a Word file, which have no pages
const SCANS = 20;        // pages drawn as pictures
const plain = text => Object.assign(new Error(text), { plain: true });
const breathe = () => new Promise(r => { const c = new MessageChannel(); c.port1.onmessage = () => { c.port1.close(); r(); }; c.port2.postMessage(0); });   // lets the page draw; a timer would crawl in a hidden tab

const TEXT = /\.(txt|md|markdown|csv|tsv|json|jsonl|xml|ya?ml|toml|ini|cfg|conf|log|html?|css|scss|js|mjs|cjs|jsx|ts|tsx|py|ps1|psm1|bat|cmd|sh|bash|zsh|c|h|cc|cpp|hpp|cs|java|kt|go|rs|rb|php|swift|lua|r|m|sql|tex|srt|vtt|gcode|scad|vue|svelte|dart|scala|pl|ex|exs|clj|hs|ml|fs|vb|asm|cmake|gradle|dockerfile|env|gitignore|patch|diff)$/i;
export function kindOf(f) {
  const t = (f.type || '').toLowerCase(), n = f.name || '';
  if (/\.[cm]?tsx?$/i.test(n)) return 'text';   // TypeScript: browsers often call .ts an MPEG video (video/mp2t)
  if (t === 'application/pdf' || /\.pdf$/i.test(n)) return 'pdf';
  if (/wordprocessingml|msword|rtf|opendocument\.text$/.test(t) || /\.(docx|docm|dotx|dotm|doc|dot|rtf|odt)$/i.test(n)) return 'word';   // the old ones only to say what helps
  if (t.startsWith('image/') || /\.(png|jpe?g|webp|gif|avif|bmp|svg|hei[cf]|tiff?)$/i.test(n)) return 'image';
  if (t.startsWith('video/') || /\.(mp4|m4v|mov|webm|mkv|avi)$/i.test(n)) return 'video';
  if (t.startsWith('audio/') || /\.(mp3|m4a|wav|flac|ogg|opus|aac)$/i.test(n)) return 'audio';
  if (t.startsWith('text/') || /json|xml$|javascript|x-sh|x-python|yaml|toml|csv/.test(t) || TEXT.test(n) || /^(dockerfile|makefile|readme|license)$/i.test(n)) return 'text';
  return '';
}
// For the file picker: what the open model takes. vision null: not known, so it may.
export function accept({ vision, audio } = {}) {
  const a = ['text/*', 'application/pdf', '.pdf', '.docx', 'application/vnd.openxmlformats-officedocument.wordprocessingml.document', '.md', '.csv', '.json', '.js', '.ts', '.py', '.ps1', '.html', '.css', '.xml', '.yaml', '.yml', '.toml', '.ini', '.log', '.c', '.cpp', '.h', '.cs', '.java', '.go', '.rs', '.rb', '.php', '.sh', '.bat', '.sql', '.lua', '.swift', '.kt'];
  if (vision !== false) a.push('image/*', 'video/*');
  if (audio) a.push('audio/*');
  return a.join(',');
}

export async function read(file, { vision, audio, frames = 8, soundSecs = 120, onStep = () => {} } = {}) {
  const kind = kindOf(file), name = file.name || 'file', out = { kind, name, bytes: file.size, pages: [], original: null, left: 0, note: '' };
  if (!kind) throw plain(`${name} isn't a file Chat can read. It takes text, code, PDF, Word (.docx)${vision !== false ? ', pictures, video' : ''}${audio ? ', sound' : ''}.`);
  if ((kind === 'image' || kind === 'video') && vision === false) throw plain('This model can\'t see, so pictures and video can\'t go to it. A model with vision can (pick one in the model menu).');
  if (kind === 'audio' && !audio) throw plain('This model can\'t hear. A model with an audio part can. To send what was said, use the microphone or a transcript.');
  if (!file.size) throw plain(`${name} is empty.`);
  if (file.size > MOST && kind !== 'video') throw plain(`${name} is too big to read here (${Math.round(file.size / MB)} MB, ${MOST / MB} at most).`);
  try {
    if (kind === 'image') return { kind, name, url: await picture(file, name) };
    const bytes = kind === 'video' ? null : new Uint8Array(await file.arrayBuffer());
    if (kind === 'pdf') Object.assign(out, await pdf(bytes, name, vision !== false, onStep));
    else if (kind === 'word') out.pages = await word(bytes, name);
    else if (kind === 'text') out.pages = parts(plainText(bytes, name).split('\n').map(l => l + '\n'));
    else if (kind === 'video') Object.assign(out, await video(file, name, frames, onStep));
    else Object.assign(out, await sound(bytes, name, soundSecs));
    if (kind === 'text' || kind === 'word') { if (!out.pages.some(p => p.trim())) throw plain(`${name} has no text in it.`); }
    // A page of text is handed back as text: nothing that is in it can run.
    if (file.size <= KEEP) out.original = dataUrl(new Uint8Array(await file.arrayBuffer()), kind === 'text' ? 'text/plain' : kind === 'pdf' ? 'application/pdf' : /^[\w.+-]+\/[\w.+-]+$/.test(file.type) ? file.type : 'application/octet-stream');
    return out;
  } catch (e) { throw e.plain ? e : Object.assign(plain(`${name} couldn't be read. It may be broken.`), { cause: e }); }
}

function dataUrl(bytes, type) {
  let s = `data:${type};base64,`;
  for (let i = 0; i < bytes.length; i += 24576) s += btoa(String.fromCharCode.apply(null, bytes.subarray(i, i + 24576)));   // a multiple of 3, so the pieces fit together
  return s;
}
// Pieces (lines, paragraphs) put together to parts of about PART letters. One that is longer by itself is cut at a line end or a space.
function parts(pieces) {
  const out = []; let at = '';
  const close = () => { if (at) out.push(at.replace(/\n+$/, '')); at = ''; };
  for (let p of pieces) {
    if (at.length + p.length > PART) close();
    while (p.length > PART * 1.5) {
      let cut = Math.max(p.lastIndexOf('\n', PART - 1), p.lastIndexOf(' ', PART - 1)) + 1; if (cut < PART / 2) cut = PART;
      if (/[\ud800-\udbff]/.test(p[cut - 1])) cut--;   // never through the middle of an emoji
      out.push(p.slice(0, cut)); p = p.slice(cut);
    }
    at += p;
  }
  close(); return out;
}

/* ---------------- text and code ---------------- */
function plainText(b, name) {
  const no = () => plain(`${name} isn't plain text.`), wide = b[0] === 0xff && b[1] === 0xfe ? 'utf-16le' : b[0] === 0xfe && b[1] === 0xff ? 'utf-16be' : ''; let t;
  if (wide) t = new TextDecoder(wide).decode(b);
  else {
    if (b.subarray(0, 4096).includes(0)) throw no();
    try { t = new TextDecoder('utf-8', { fatal: true }).decode(b); }
    catch { t = new TextDecoder('windows-1252').decode(b); if ((t.match(/[\0-\x08\x0e-\x1f]/g) || []).length > t.length / 100) throw no(); }   // what older Windows programs write
  }
  return t.replace(/\r\n?/g, '\n').replace(/\0/g, '');
}

/* ---------------- Word (.docx): a zip with XML in it ---------------- */
// One file from the zip, or null. room: how many bytes all of them may take when unpacked, so a small file can't fill the memory.
function unzip(b) {
  const v = new DataView(b.buffer, b.byteOffset, b.length), files = new Map(), room = { left: 64 * MB };
  let end = b.length - 22; while (end >= 0 && v.getUint32(end, true) !== 0x06054b50) end--;
  if (end < 0) throw new Error('no zip');
  for (let i = 0, p = v.getUint32(end + 16, true); i < v.getUint16(end + 10, true); i++) {
    if (v.getUint32(p, true) !== 0x02014b50) throw new Error('broken zip');
    const n = v.getUint16(p + 28, true); files.set(new TextDecoder().decode(b.subarray(p + 46, p + 46 + n)), p); p += 46 + n + v.getUint16(p + 30, true) + v.getUint16(p + 32, true);
  }
  return async name => {
    const p = files.get(name); if (p === undefined) return null;
    const how = v.getUint16(p + 10, true), size = v.getUint32(p + 20, true), at = v.getUint32(p + 42, true), from = at + 30 + v.getUint16(at + 26, true) + v.getUint16(at + 28, true);   // the sizes stand here even when the entry itself has them behind it
    if (v.getUint32(at, true) !== 0x04034b50 || from + size > b.length) throw new Error('broken zip');
    if (how !== 0 && how !== 8) throw new Error('packed in another way');
    return new TextDecoder().decode(how ? await inflate(b.subarray(from, from + size), room) : take(b.subarray(from, from + size), room));
  };
}
function take(c, room) { room.left -= c.length; if (room.left < 0) throw plain('This Word file unpacks to far more than a document should. It wasn\'t opened.'); return c; }
async function inflate(b, room) {
  const r = new Blob([b]).stream().pipeThrough(new DecompressionStream('deflate-raw')).getReader(), all = []; let n = 0;
  try { for (;;) { const { value, done } = await r.read(); if (done) break; all.push(take(value, room)); n += value.length; } } catch (e) { r.cancel().catch(() => {}); throw e; }
  const out = new Uint8Array(n); n = 0; for (const c of all) { out.set(c, n); n += c.length; } return out;
}
async function word(b, name) {
  const old = b[0] === 0xd0 && b[1] === 0xcf && b[2] === 0x11 && b[3] === 0xe0, zip = b[0] === 0x50 && b[1] === 0x4b;
  if (old && /\.(docx|docm|dotx|dotm)$/i.test(name)) throw plain(`${name} is protected with a password. Open it in Word, save a copy without the password, and add that one.`);
  const other = () => plain(`${name} is in an older or another format. Open it in Word, save it as .docx or PDF, and add that one.`);
  if (old || !zip && /\.(doc|dot|rtf|odt)$/i.test(name)) throw other();
  const open = unzip(b), xml = async n => { const t = await open(n); if (t === null) return null; const d = new DOMParser().parseFromString(t, 'application/xml').documentElement; if (!d || d.nodeName === 'parsererror' || d.getElementsByTagName('parsererror').length) throw new Error('broken XML'); return d; };
  // The document has another name in some files (word/document2.xml); _rels/.rels says which.
  const main = /<Relationship\b[^>]*\/officeDocument"[^>]*>/.exec(await open('_rels/.rels') || ''), path = main && /\bTarget="\/?([^"]+)"/.exec(main[0])?.[1] || 'word/document.xml', near = path.replace(/[^/]*$/, '');
  const doc = await xml(path); if (!doc) throw other();
  const kids = (n, tag) => n ? [...n.childNodes].filter(k => tag ? k.nodeName === tag : k.nodeType === 1) : [], kid = (n, ...tags) => tags.reduce((k, t) => kids(k, t)[0], n), val = n => n?.getAttribute('w:val');
  // Styles have names of their own in every language; what they are is in styles.xml, or in the style that they build on.
  const styles = new Map(kids(await xml(near + 'styles.xml'), 'w:style').map(s => [s.getAttribute('w:styleId'), s]));
  const level = p => { const o = val(kid(p, 'w:outlineLvl')); return o && +o < 9 ? +o + 1 : 0; }, listed = p => { const l = kid(p, 'w:numPr'), id = val(kid(l, 'w:numId')); return l && id !== '0' && (id || kid(l, 'w:ilvl')) ? 1 + +(val(kid(l, 'w:ilvl')) || 0) : id === '0' ? -1 : 0; };
  const style = (id, deep = 0) => {
    const s = styles.get(id); if (!s || deep > 9) return { head: +/^heading ?(\d)$/i.exec(id || '')?.[1] || 0, list: 0 };
    const n = val(kid(s, 'w:name')) || '', up = style(val(kid(s, 'w:basedOn')), deep + 1), p = kid(s, 'w:pPr');
    return { head: /^title$/i.test(n) ? 1 : +/^heading (\d)$/i.exec(n)?.[1] || level(p) || up.head, list: listed(p) || up.list };
  };
  const notes = [];
  // The words of one paragraph. Text boxes stand inside one: they come after it.
  const words = (n, boxes) => {
    let t = '';
    for (const k of kids(n)) switch (k.nodeName) {
      case 'w:t': case 'm:t': t += k.textContent; break;
      case 'w:tab': case 'w:ptab': t += '\t'; break;
      case 'w:br': case 'w:cr': t += '\n'; break;
      case 'w:noBreakHyphen': t += '-'; break;
      case 'w:footnoteReference': case 'w:endnoteReference': notes.push([k.nodeName.slice(2, -9), k.getAttribute('w:id')]); t += `[^${notes.length}]`; break;
      case 'w:txbxContent': boxes.push(...blocks(k)); break;
      case 'w:del': case 'w:moveFrom': case 'mc:Fallback': case 'w:pPr': case 'w:rPr': case 'w:delText': case 'w:instrText': case 'w:rt': break;   // deleted, said twice, or not text
      default: t += words(k, boxes);
    }
    return t;
  };
  const row = cells => '| ' + cells.join(' | ') + ' |';
  const table = n => {
    const rows = [], cell = c => blocks(c).map(b => b.t).join(' ').replace(/\s+/g, ' ').replace(/\|/g, '\\|').trim();
    const cells = (r, all = []) => { for (const c of kids(r)) if (c.nodeName === 'w:tc') { const p = kid(c, 'w:tcPr'), m = kid(p, 'w:vMerge'); all.push(m && val(m) !== 'restart' ? '' : c); for (let i = 1; i < Math.min(64, +val(kid(p, 'w:gridSpan')) || 1); i++) all.push(''); } else if (/^w:(sdt|sdtContent|ins)$/.test(c.nodeName)) cells(c, all); return all; };
    const find = t => { for (const r of kids(t)) if (r.nodeName === 'w:tr') { if (!kid(r, 'w:trPr', 'w:del')) rows.push(cells(r)); } else if (/^w:(sdt|sdtContent|ins)$/.test(r.nodeName)) find(r); }; find(n);
    if (rows.every(r => r.length < 2)) return rows.flatMap(r => r.flatMap(c => c ? blocks(c) : []));   // a frame around text, not a table
    const wide = Math.max(...rows.map(r => r.length)), md = rows.map(r => row([...r.map(c => c && cell(c)), ...Array(wide - r.length).fill('')]));
    return [{ t: [md[0], row(Array(wide).fill('---')), ...md.slice(1)].join('\n') }];
  };
  const blocks = n => {
    const out = [];
    for (const k of kids(n)) {
      if (k.nodeName === 'w:p') {
        const p = kid(k, 'w:pPr'), s = style(val(kid(p, 'w:pStyle'))), head = Math.min(6, level(p) || s.head), list = listed(p) || s.list, boxes = [], t = words(k, boxes).trim();
        if (t) out.push(head ? { t: '#'.repeat(head) + ' ' + t.replace(/\n+/g, ' ') } : list > 0 ? { t: '  '.repeat(Math.min(8, list - 1)) + '- ' + t, list: true } : { t });
        out.push(...boxes);
      } else if (k.nodeName === 'w:tbl') out.push(...table(k));
      else if (!/^(w:(del|moveFrom|sectPr|tcPr|sdtPr)|mc:Fallback)$/.test(k.nodeName)) out.push(...blocks(k));
    }
    return out;
  };
  const all = blocks(doc), from = {};
  for (let i = 0; i < notes.length; i++) {   // a note may have a note
    const [kind, id] = notes[i]; from[kind] ??= kids(await xml(`${near}${kind}s.xml`), 'w:' + kind);
    const t = from[kind].filter(n => n.getAttribute('w:id') === id).flatMap(blocks).map(b => b.t).join(' '); if (t) all.push({ t: `[^${i + 1}]: ${t}`, list: true });
  }
  return parts(all.map((b, i) => b.t + (b.list && all[i + 1]?.list ? '\n' : '\n\n')));
}

/* ---------------- PDF: pdf.js, fetched when the first one is added ---------------- */
const at = name => { if (globalThis.window) try { return import.meta.resolve(name); } catch {} return new URL(`./${name}.js`, import.meta.url).href; };   // the page's import map knows the address with ?v=
let lib = null;
const load = () => lib ??= import(at('pdf-lib')).then(m => { m.GlobalWorkerOptions.workerSrc = at('pdf-worker'); return m; }).catch(e => { lib = null; throw Object.assign(plain('The part that reads PDFs didn\'t load. Check the connection to your computer and try again.'), { cause: e }); });
// What pdf.js asks for on the way: the two readers for the pictures of scanners (JPEG 2000; JBIG2 and fax), kept in pdf-pictures.js.
// Its tables for old East Asian encodings and its stand-ins for missing fonts are not here (1.2 and 0.8 MB).
const extras = missing => class {
  async fetch({ kind, filename }) {
    const files = kind === 'wasmUrl' ? (await import(at('pdf-pictures'))).files : {};
    if (!files[filename]) { missing.add(kind); throw new Error(`${filename} is not here`); }
    return inflate(Uint8Array.from(atob(files[filename]), c => c.charCodeAt(0)), { left: MB });
  }
};
async function pdf(data, name, sees, onStep) {
  const js = await load(), missing = new Set();
  const task = js.getDocument({ data, BinaryDataFactory: extras(missing), useWorkerFetch: false, isEvalSupported: false, maxImageSize: 1e8, verbosity: 0 });
  try {
    const doc = await task.promise.catch(e => { throw e.name === 'PasswordException' ? plain(`${name} is protected with a password. Open it, save or print a copy without the password, and add that one.`) : e.name === 'InvalidPDFException' ? plain(`${name} is broken, or it isn't really a PDF.`) : e; });
    const pages = [], scans = {}, n = doc.numPages; let drawn = 0, left = 0, bad = 0, rest = performance.now();
    for (let i = 1; i <= n; i++) {
      onStep(`page ${i} of ${n}`); if (performance.now() - rest > 40) { await breathe(); rest = performance.now(); }
      let text = '';
      try {
        const page = await doc.getPage(i), view = page.getViewport({ scale: 1 }); text = await pageText(page, view, js);
        const letters = text.replace(/[\s\p{P}]/gu, '').length;
        // Almost no text: a picture of a page? Once the pictures are used up (or can't go at all), an empty page is taken for one without looking: looking means unpacking it.
        if (letters < 25) { if (drawn < (sees ? SCANS : 0) || !left) { if (await pictured(page, js)) { if (sees && drawn < SCANS) { scans[i] = await draw(page, view); drawn++; } else left++; } } else if (!letters) left++; }
        page.cleanup();
      } catch (e) { if (e.plain) throw e; left++; bad++; }
      pages.push(text);
    }
    if (!drawn && !pages.some(p => p.trim())) throw plain(bad === n ? `${name} couldn't be read. It may be broken.` : missing.has('cMapUrl') ? `${name} is written in an old East Asian encoding that can't be read here. Print it to a new PDF, or add pictures of its pages.` : left ? 'These are pictures of pages, and this model can\'t see pictures.' : `${name} has nothing in it to read.`);
    const why = !left ? '' : bad === left ? `Pages that couldn't be read: ${left}.` : sees ? `Pages that are pictures: the first ${SCANS} go along, ${left} stayed out.` : `Pages that are pictures: ${left}. This model can't see them.`;
    return { pages, scans, left, note: [why, missing.has('cMapUrl') && 'Some of the text is in an old East Asian encoding and is missing here.'].filter(Boolean).join(' ') };
  } finally { task.destroy().catch(() => {}); }
}
async function pictured(page, js) {
  const { fnArray } = await page.getOperatorList({ intent: 'print' }), O = js.OPS, images = new Set([O.paintImageXObject, O.paintInlineImageXObject, O.paintImageMaskXObject, O.paintInlineImageXObjectGroup, O.paintImageXObjectRepeat, O.paintImageMaskXObjectGroup, O.paintImageMaskXObjectRepeat, O.paintSolidColorImageMask]);
  return fnArray.some(f => images.has(f)) || fnArray.filter(f => f === O.constructPath).length > 40;   // or letters that were turned into shapes
}
async function draw(page, view) {
  const viewport = page.getViewport({ scale: 1400 / Math.max(view.width, view.height) }), cv = document.createElement('canvas'); cv.width = Math.round(viewport.width); cv.height = Math.round(viewport.height);
  await page.render({ canvas: cv, viewport, intent: 'print' }).promise;   // print: not tied to the screen, so it goes on in a hidden tab
  const url = cv.toDataURL('image/jpeg', .85); cv.width = cv.height = 0; return url;
}
// A PDF only says where each bit of text stands. bits: { s, x, y (down, of the line it stands on), w, h (size of the letters), rtl }, by direction.
async function pageText(page, view, js) {
  const { items, styles } = await page.getTextContent(), turned = [[], [], [], []]; let down = '', last = null;
  for (const t of items) {
    const [a, b, c, d, x, y] = js.Util.transform(view.transform, t.transform), s = t.str.replace(/[\0-\x08\x0e-\x1f]/g, '');
    if (styles[t.fontName]?.vertical) { down += s + (t.hasEOL ? '\n' : ''); continue; }   // Chinese or Japanese from top to bottom: as the file has it
    if (!s.trim()) { if (last && s) last.gap = true; continue; }
    const q = Math.round(Math.atan2(b, a) / (Math.PI / 2)) & 3;   // text on its side is read from its side
    turned[q].push(last = { s, w: t.width, h: Math.hypot(c, d) || 10, rtl: t.dir === 'rtl', x: [x, y, -x, -y][q], y: [y, -x, -y, x][q] });
  }
  for (const f of await page.getAnnotations().catch(() => [])) {   // what was filled in on a form
    const v = f.checkBox || f.radioButton ? f.fieldValue && f.fieldValue !== 'Off' && f.fieldValue === (f.exportValue ?? f.buttonValue) && 'x' : [].concat(f.fieldValue ?? []).join(', ').replace(/\s+/g, ' ').trim();
    if (f.subtype !== 'Widget' || f.password || !v) continue;
    const [x, y] = view.convertToViewportPoint(f.rect[0], f.rect[1]), tall = f.rect[3] - f.rect[1], h = Math.min(12, tall);
    turned[0].push({ s: v, x, y: tall > 24 ? y - tall + h : y - h / 4, w: f.rect[2] - f.rect[0], h });
  }
  return [...turned.map(b => columns(runs(b)).map(paragraphs).join('\n\n')), down].filter(t => t.trim()).join('\n\n').trim();
}
const middle = l => l.sort((a, b) => a - b)[l.length >> 1] || 0;
const glue = (a, gap, h, b) => a.s + (gap > 1.5 * h ? '\t' : (gap > .12 * h || a.gap) && !/\s$/.test(a.s) && !/^\s/.test(b.s) ? ' ' : '') + b.s;
// Bits of one line with hardly a gap between them are one run, in whatever order the file has them.
function runs(bits) {
  const out = [];
  for (const l of lines(bits)) {
    let r = null, was = null;
    for (const b of l.all.sort((a, b) => a.x - b.x)) {
      const h = r && Math.max(r.h, b.h), gap = r && b.x - r.x - r.w;
      if (r && b.s === was.s && b.x - was.x < .15 * h) continue;   // printed twice to look bold
      if (r && !r.rtl === !b.rtl && gap > -.5 * h && gap < .9 * h) Object.assign(r, { s: b.rtl ? glue(b, gap, h, r) : glue(r, gap, h, b), w: Math.max(r.w, b.x + b.w - r.x), y: b.h > r.h ? b.y : r.y, h, gap: b.gap });
      else out.push(r = { ...b });
      was = b;
    }
  }
  return out;
}
// Two or more columns of sentences are read one after the other, a table row by row. The gap between columns is a strip that few runs
// cross; those that do (a title, a wide picture's text) part the page into bands.
function columns(runs) {
  if (runs.length < 8) return runs.length ? [runs] : [];
  const h = middle(runs.map(r => r.h)), from = Math.min(...runs.map(r => r.x)), wide = Math.max(...runs.map(r => r.x + r.w)) - from, step = h / 8, n = Math.min(20000, Math.ceil(wide / step) + 1), over = new Int32Array(n + 1);
  for (const r of runs) { over[Math.min(n, Math.max(0, Math.floor((r.x - from) / step)))]++; over[Math.min(n, Math.max(0, Math.ceil((r.x + r.w - from) / step)))]--; }
  // The emptiest place inside each strip: lines that end unevenly reach into it from the left.
  let best = null, start = -1, low = null;
  for (let i = 0, c = 0; i <= n; i++) {
    c += over[i];
    if (i > n * .12 && i < n * .88 && c <= runs.length * .2) { if (start < 0) { start = i; low = null; } if (!low || c < low.c) low = { c, a: i, b: i }; else if (c === low.c && low.b === i - 1) low.b = i; }
    else if (start >= 0) { if ((i - start) * step >= .8 * h && (!best || low.c < best.c)) best = { c: low.c, x: from + (low.a + low.b + 1) / 2 * step }; start = -1; }
  }
  if (!best) return [runs];
  const sides = [runs.filter(r => r.x + r.w <= best.x), runs.filter(r => r.x >= best.x)], across = runs.filter(r => r.x < best.x && r.x + r.w > best.x).sort((a, b) => a.y - b.y);
  const spans = sides.map(s => [Math.min(...s.map(r => r.y)), Math.max(...s.map(r => r.y))]), both = Math.min(spans[0][1], spans[1][1]) - Math.max(spans[0][0], spans[1][0]);
  const sentences = s => { const l = lines(s); return l.length > 3 && s.reduce((n, r) => n + r.s.length, 0) / l.length >= 15; };
  if (!sides.every(sentences) || both < .5 * Math.min(...spans.map(([a, b]) => b - a))) return [runs];
  const out = []; let top = -Infinity, title = [];
  for (const a of [...across, null]) {
    const band = sides.map(s => s.filter(r => r.y > top && r.y <= (a ? a.y : Infinity)));
    if (band.some(s => s.length)) { if (title.length) out.push(title); title = []; out.push(...band.flatMap(columns)); }
    if (a) { title.push(a); top = a.y; }
  }
  if (title.length) out.push(title); return out;
}
function lines(runs) {
  const out = []; let l = null;
  for (const r of [...runs].sort((a, b) => a.y - b.y)) { if (l && r.y - l.y < .5 * Math.max(l.h, r.h)) { l.all.push(r); l.h = Math.max(l.h, r.h); } else out.push(l = { y: r.y, h: r.h, all: [r] }); }
  return out;
}
function paragraphs(runs) {
  const all = lines(runs), steps = all.slice(1).map((l, i) => l.y - all[i].y), usual = all.length > 3 ? middle([...steps]) : 1.4 * all[0].h; let t = '';
  all.forEach((l, i) => {
    const rtl = l.all.filter(r => r.rtl).length > l.all.length / 2, row = l.all.sort((a, b) => rtl ? b.x - a.x : a.x - b.x).reduce((a, b) => ({ ...b, s: glue(a, rtl ? a.x - b.x - b.w : b.x - a.x - a.w, l.h, b) }));
    const p = all[i - 1], gap = p && steps[i - 1] > 1.35 * usual, size = p && Math.abs(l.h / p.h - 1) > .15;
    t += (p ? gap || size ? '\n\n' : '\n' : '') + row.s.trimEnd();
  });
  return t;
}

/* ---------------- pictures, video, sound: what the browser itself can open ---------------- */
async function picture(file, name) {
  const url = URL.createObjectURL(file), img = new Image(); img.src = url;
  try {
    await soon(img.decode(), 30, name).catch(e => { throw e.plain ? e : plain(`This browser can't open ${name}. Save it as a JPEG or PNG and add that one.`); });
    const w = img.naturalWidth || 1024, h = img.naturalHeight || 1024; if (w * h > 3e8) throw plain(`${name} is too big a picture (${w} x ${h}).`);
    return jpeg(img, w, h, 1536, .88);
  } finally { URL.revokeObjectURL(url); }
}
// On white, because a JPEG has no see-through: what was, turned black. Models lose it in a PNG too. A picture that moves gives its first
// frame, and one from a phone stands upright, as the browser shows it.
function jpeg(from, w, h, max, quality) {
  const s = Math.min(1, max / Math.max(w, h)), cv = document.createElement('canvas'), c = (cv.width = Math.max(1, Math.round(w * s)), cv.height = Math.max(1, Math.round(h * s)), cv.getContext('2d'));
  c.fillStyle = '#fff'; c.fillRect(0, 0, cv.width, cv.height); c.imageSmoothingQuality = 'high'; c.drawImage(from, 0, 0, cv.width, cv.height);
  const url = cv.toDataURL('image/jpeg', quality); cv.width = cv.height = 0; return url;
}
const soon = (p, secs, name) => { let t; return Promise.race([p, new Promise((_, no) => { t = setTimeout(() => no(plain(`${name} took too long to open.`)), secs * 1000); })]).finally(() => clearTimeout(t)); };
const clock = s => { s = Math.max(0, Math.round(s)); return Math.floor(s / 60) + ':' + String(s % 60).padStart(2, '0'); };
// A handful of frames, spread over the clip. The browser has to be able to play it.
async function video(file, name, n, onStep) {
  const url = URL.createObjectURL(file), v = document.createElement('video'); v.muted = true; v.preload = 'auto'; v.playsInline = true;
  const once = ev => soon(new Promise((ok, no) => { v.addEventListener(ev, ok, { once: true }); v.addEventListener('error', () => no(plain(`This browser can't play ${name}, so no frames could be taken from it.`)), { once: true }); }), 30, name);
  try {
    const ready = once('loadeddata'); v.src = url; await ready;
    if (v.duration === Infinity) { const end = once('seeked'); v.currentTime = 1e9; await end; }   // recorded in a browser: its length is known only once its end was seen
    if (!isFinite(v.duration) || v.duration <= 0) throw plain(`Couldn't find how long ${name} is.`);
    const frames = [], times = [];
    for (let i = 0; i < n; i++) {
      onStep(`frame ${i + 1} of ${n}`); const t = v.duration * (i + .5) / n, there = once('seeked'), drawn = new Promise(ok => { const look = (_, m) => Math.abs(m.mediaTime - t) <= v.duration / n / 2 ? ok() : v.requestVideoFrameCallback(look); if (v.requestVideoFrameCallback) v.requestVideoFrameCallback(look); else ok(); });
      v.currentTime = t; await there; await Promise.race([drawn, new Promise(r => setTimeout(r, 400))]);   // on a busy computer the picture of the place before still stands there when it says that it is at this one
      frames.push(jpeg(v, v.videoWidth, v.videoHeight, 768, .82)); times.push(clock(t));
    }
    return { frames, times };
  } finally { v.removeAttribute('src'); v.load(); URL.revokeObjectURL(url); }
}
// 16 kHz mono WAV, what the hearing part of a model takes, up to the longest clip set in Chat's settings.
async function sound(bytes, name, most) {
  const rate = 16000; let a;
  try { a = await new OfflineAudioContext(1, 1, rate).decodeAudioData(bytes.buffer); } catch { throw plain(`This browser can't read ${name}.`); }   // decoded at that rate
  const n = Math.min(a.length, Math.floor(most * rate)), all = Array.from({ length: a.numberOfChannels }, (_, c) => a.getChannelData(c)), out = new DataView(new ArrayBuffer(44 + n * 2));
  [0x52494646, 36 + n * 2, 0x57415645, 0x666d7420, 16, 0x10001, rate, rate * 2, 0x100002, 0x64617461, n * 2].forEach((x, i) => out.setUint32(i * 4, x, ![0, 2, 3, 9].includes(i)));   // RIFF, WAVE, fmt, data: letters from the front, numbers from the back
  for (let i = 0; i < n; i++) { let s = 0; for (const c of all) s += c[i]; s = Math.max(-1, Math.min(1, s / all.length)); out.setInt16(44 + i * 2, s < 0 ? s * 0x8000 : s * 0x7fff, true); }
  return { sound: dataUrl(new Uint8Array(out.buffer), 'audio/wav'), note: a.duration > most + .5 ? `Only the first ${clock(most)} of ${clock(a.duration)} goes along.` : '' };
}
