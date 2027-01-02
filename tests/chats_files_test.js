// The new Chat's file reader (desktop/web/chats-files.js) without a browser: every file here is made in the test, byte by byte.
//   node tests\chats_files_test.js
// Checks: which kind a file is and what the picker offers; text in UTF-8, UTF-16 and Windows-1252, binary refused, long ones in parts with
// nothing lost; Word: stored, packed and with sizes behind the data, headings, lists, tables, footnotes, tracked changes, a zip bomb, broken
// and old files; PDF with the real pdf.js: plain, object streams, text inside forms, LZW, two columns, tables, sideways, filled-in forms,
// 300 pages, locked, broken, scans (JPEG 2000 and fax pictures are really unpacked) and at most 20 of them; and that today's reader
// (chat-attach.js) fails where this one doesn't. Pictures, video and what a drawn page looks like need a browser: chats_files_e2e.js.
'use strict';
const fs = require('fs'), path = require('path'), vm = require('vm'), zlib = require('zlib'), crypto = require('crypto'), { pathToFileURL } = require('url');
const WEB = path.join(__dirname, '..', 'desktop', 'web');

/* ---------------- files made here (chats_files_e2e.js uses them too) ---------------- */
const file = (name, type, bytes) => new File([bytes], name, { type });
const u16 = n => { const b = Buffer.alloc(2); b.writeUInt16LE(n); return b; }, u32 = n => { const b = Buffer.alloc(4); b.writeUInt32LE(n >>> 0); return b; };
// A zip. how: 'stored' | 'deflate' | 'behind' (packed, and the sizes stand behind the data, as programs do that write while they pack)
function zip(entries) {
  const out = [], dir = []; let at = 0;
  for (const [name, text, how = 'deflate'] of entries) {
    const raw = Buffer.from(text), data = how === 'stored' ? raw : zlib.deflateRawSync(raw), n = Buffer.from(name), later = how === 'behind', crc = u32(zlib.crc32 ? zlib.crc32(raw) : 0);
    const say = [crc, u32(data.length), u32(raw.length)], mid = [u16(20), u16(later ? 8 : 0), u16(how === 'stored' ? 0 : 8), u32(0)];
    const head = Buffer.concat([u32(0x04034b50), ...mid, ...(later ? [u32(0), u32(0), u32(0)] : say), u16(n.length), u16(0), n]), tail = later ? Buffer.concat([u32(0x08074b50), ...say]) : Buffer.alloc(0);
    dir.push(Buffer.concat([u32(0x02014b50), u16(20), ...mid, ...say, u16(n.length), u16(0), u16(0), u16(0), u16(0), u32(0), u32(at), n]));
    out.push(head, data, tail); at += head.length + data.length + tail.length;
  }
  const d = Buffer.concat(dir); return Buffer.concat([...out, d, u32(0x06054b50), u16(0), u16(0), u16(entries.length), u16(entries.length), u32(d.length), u32(at), u16(0)]);
}
const W = 'xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:v="urn:schemas-microsoft-com:vml"';
const p = (text, style = '', more = '') => `<w:p>${style || more ? `<w:pPr>${style && `<w:pStyle w:val="${style}"/>`}${more}</w:pPr>` : ''}<w:r><w:t xml:space="preserve">${text}</w:t></w:r></w:p>`;
const STYLES = `<?xml version="1.0"?><w:styles ${W}><w:style w:type="paragraph" w:styleId="berschrift1"><w:name w:val="heading 1"/></w:style><w:style w:type="paragraph" w:styleId="Mine"><w:name w:val="My own"/><w:basedOn w:val="berschrift1"/></w:style><w:style w:type="paragraph" w:styleId="Dots"><w:name w:val="List Bullet"/><w:pPr><w:numPr><w:numId w:val="3"/></w:numPr></w:pPr></w:style></w:styles>`;
const docx = (body, { how, main = 'word/document.xml', rest = [] } = {}) => zip([['_rels/.rels', `<Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="${main}"/></Relationships>`, how],
  [main, `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n<w:document ${W}><w:body>${body}<w:sectPr/></w:body></w:document>`, how], ['word/styles.xml', STYLES, how], ...rest]);

// RC4 and the oldest lock of PDFs (40 bit), enough to make a locked one.
const rc4 = (key, data) => { const s = [...Array(256).keys()], out = Buffer.from(data); for (let i = 0, j = 0; i < 256; i++) { j = (j + s[i] + key[i % key.length]) & 255; [s[i], s[j]] = [s[j], s[i]]; } for (let k = 0, i = 0, j = 0; k < out.length; k++) { i = (i + 1) & 255; j = (j + s[i]) & 255; [s[i], s[j]] = [s[j], s[i]]; out[k] ^= s[(s[i] + s[j]) & 255]; } return out; };
const md5 = (...b) => crypto.createHash('md5').update(Buffer.concat(b)).digest(), PAD = Buffer.from('28BF4E5E4E758A4164004E56FFFA01082E2E00B6D0683E802F0CA9FE6453697A', 'hex');
// A PDF. pages: [{ text: 'operators', more: 'keys of the page', filter, data }], objects: { 20: 'dict' | ['dict', bytes] }, packed: dictionaries inside
// an object stream with a cross-reference stream, lock: { user, owner }.
function pdf(pages, { objects = {}, packed = false, lock = null } = {}) {
  const obj = new Map([[1, ['<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [] >> >>']], [3, ['<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>']]]), first = 100;
  obj.set(2, [`<< /Type /Pages /Count ${pages.length} /Kids [${pages.map((_, i) => `${first + i * 2} 0 R`).join(' ')}] >>`]);
  pages.forEach((g, i) => {
    obj.set(first + i * 2, [`<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents ${first + i * 2 + 1} 0 R ${/\/Resources/.test(g.more || '') ? '' : '/Resources << /Font << /F1 3 0 R >> >>'} ${g.more || ''} >>`]);
    obj.set(first + i * 2 + 1, [g.filter ? `<< /Filter /${g.filter}` : '<<', g.data || Buffer.from(g.text || '', 'latin1')]);
  });
  for (const [n, o] of Object.entries(objects)) obj.set(+n, [].concat(o));
  let key = null, enc = '';
  if (lock) {
    const pad = s => Buffer.concat([Buffer.from(s), PAD]).subarray(0, 32), P = Buffer.from([0xfc, 0xff, 0xff, 0xff]), id = Buffer.from('0123456789abcdef'), O = rc4(md5(pad(lock.owner)).subarray(0, 5), pad(lock.user));
    key = md5(pad(lock.user), O, P, id).subarray(0, 5);
    enc = ` /ID [<${id.toString('hex')}> <${id.toString('hex')}>] /Encrypt << /Filter /Standard /V 1 /R 2 /P -4 /O <${O.toString('hex')}> /U <${rc4(key, PAD).toString('hex')}> >>`;
  }
  const out = [Buffer.from('%PDF-1.5\n%\xe2\xe3\xcf\xd3\n', 'latin1')], where = new Map(); let at = out[0].length;
  const put = (n, dict, data) => {
    if (data && key) data = rc4(md5(key, Buffer.from([n & 255, n >> 8, 0, 0, 0])).subarray(0, 10), data);
    const b = Buffer.concat([Buffer.from(`${n} 0 obj\n${data ? `${dict} /Length ${data.length} >>\nstream\n` : dict}`, 'latin1'), data || Buffer.alloc(0), Buffer.from(data ? '\nendstream\nendobj\n' : '\nendobj\n')]); where.set(n, at); out.push(b); at += b.length;
  };
  const inside = [];
  for (const [n, [dict, data]] of obj) if (packed && !data) inside.push([n, dict]); else put(n, dict, data);
  const size = Math.max(...obj.keys()) + 3, start = () => at;
  if (packed) {
    const S = size - 2, X = size - 1; let head = '', body = ''; for (const [n, d] of inside) { head += `${n} ${body.length} `; body += d + '\n'; }
    put(S, `<< /Type /ObjStm /N ${inside.length} /First ${head.length} /Filter /FlateDecode`, zlib.deflateSync(head + body));
    const row = n => { const i = inside.findIndex(x => x[0] === n), b = Buffer.alloc(7); if (i >= 0) { b[0] = 2; b.writeUInt32BE(S, 1); b.writeUInt16BE(i, 5); } else if (where.has(n) || n === X) { b[0] = 1; b.writeUInt32BE(n === X ? start() : where.get(n), 1); } return b; }, x = start();
    put(X, `<< /Type /XRef /Size ${size} /W [1 4 2] /Root 1 0 R /Filter /FlateDecode`, zlib.deflateSync(Buffer.concat([...Array(size).keys()].map(row)))); out.push(Buffer.from(`startxref\n${x}\n%%EOF\n`));
  } else {
    const x = start(); let t = `xref\n0 ${size}\n0000000000 65535 f \n`; for (let n = 1; n < size; n++) t += where.has(n) ? `${String(where.get(n)).padStart(10, '0')} 00000 n \n` : '0000000000 00000 f \n';
    out.push(Buffer.from(`${t}trailer\n<< /Size ${size} /Root 1 0 R${enc} >>\nstartxref\n${x}\n%%EOF\n`));
  }
  return Buffer.concat(out);
}
const say = (x, y, t, size = 11) => `BT /F1 ${size} Tf ${x} ${y} Td (${t}) Tj ET\n`;
// A page of a black and white scanner: fax (CCITT group 4), 64 dots wide and high, a black bar in the middle of every line.
const bits = s => Buffer.from(s.padEnd(Math.ceil(s.length / 8) * 8, '0').match(/.{8}/g).map(b => parseInt(b, 2)));
const FAX = bits('001' + '101010' + '000001101010' + '1' + '111'.repeat(63) + '000000000001'.repeat(2));   // line 1: 16 white, 32 black (001 and their two codes), rest white; then 63 lines the same as the one above; end
const picture = (n = 20) => ({ text: 'q 612 0 0 792 0 0 cm /Im1 Do Q', more: `/Resources << /XObject << /Im1 ${n} 0 R >> >>` });
const FAXED = ['<< /Type /XObject /Subtype /Image /Width 64 /Height 64 /BitsPerComponent 1 /ColorSpace /DeviceGray /Filter /CCITTFaxDecode /DecodeParms << /K -1 /Columns 64 /Rows 64 >>', FAX];
// JPEG 2000, 16 dots wide and high, its left half black.
const JPX = ['<< /Type /XObject /Subtype /Image /Width 16 /Height 16 /BitsPerComponent 8 /ColorSpace /DeviceGray /Filter /JPXDecode', Buffer.from('/0//UQApAAAAAAAQAAAAEAAAAAAAAAAAAAAAEAAAABAAAAAAAAAAAAABBwEB/1IADAAAAAEAAAQEAAH/XAAEQED/ZAAlAAFDcmVhdGVkIGJ5IE9wZW5KUEVHIHZlcnNpb24gMi41LjT/kAAKAAAAAACuAAH/k9+FOhFQUxkKrq56Cr6l9h+AAAADCQl+HxgAAAAAwjWH2P0U4R9ymiPuU0R9ymiPuU0R9ymiPuU0R9ymiPuU0R9ymiPuU0R9ymiPuU0R9ymiPuU0R9ymiPuU0R9ymiPuU0R9ymiPuU0R9ymiPuU0R9ymiPuU0R9ymiPuU0R9ymiPuU0R9ymiPuU0R9ymiPuU0R9ymiPuU0R9ymiPuU0R/3//2Q==', 'base64')];
module.exports = { zip, docx, p, pdf, say, picture, FAXED, JPX };
if (require.main !== module) return;

/* ---------------- what stands in for the browser ---------------- */
// Enough of DOMParser for the reader: elements with nodeName, childNodes, getAttribute, textContent, getElementsByTagName.
class DOMParser {
  parseFromString(s) {
    const un = t => t.replace(/&(#x?)?(\w+);/g, (_, n, w) => n ? String.fromCodePoint(parseInt(w, n === '#x' ? 16 : 10)) : { amp: '&', lt: '<', gt: '>', quot: '"', apos: '\'' }[w]);
    const node = (nodeName, a = '') => ({ nodeName, nodeType: 1, childNodes: [], a: Object.fromEntries([...a.matchAll(/([\w:]+)="([^"]*)"/g)].map(m => [m[1], un(m[2])])), getAttribute(k) { return this.a[k] ?? null; }, get textContent() { return this.childNodes.map(c => c.textContent).join(''); }, getElementsByTagName(t) { return this.childNodes.flatMap(c => c.nodeType === 1 ? [...(c.nodeName === t ? [c] : []), ...c.getElementsByTagName(t)] : []); } });
    const top = node('#document'), open = [top], broken = () => ({ documentElement: node('parsererror') });
    for (const m of s.replace(/<\?[\s\S]*?\?>|<!--[\s\S]*?-->/g, '').matchAll(/<(\/?)([\w:]+)([^>]*?)(\/?)>|([^<]+)/g)) {
      const at = open[open.length - 1];
      if (m[5]) at.childNodes.push({ nodeName: '#text', nodeType: 3, childNodes: [], textContent: un(m[5]) });
      else if (m[1]) { if (open.pop().nodeName !== m[2]) return broken(); }
      else { const n = node(m[2], m[3]); at.childNodes.push(n); if (!m[4]) open.push(n); }
    }
    return open.length === 1 && top.childNodes.length ? { documentElement: top.childNodes.find(c => c.nodeType === 1) } : broken();
  }
}
let fails = 0; const check = (ok, what, got) => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}${ok || got === undefined ? '' : `\n       ${JSON.stringify(got).slice(0, 900)}`}`); if (!ok) fails++; };
const same = (got, want, what) => check(JSON.stringify(got) === JSON.stringify(want), what, got);

(async () => {
  globalThis.DOMParser = DOMParser;
  // pdf.js takes the way of a browser here, with a canvas that draws nothing and notes what comes out of it: pages (drawn) and unpacked pictures (shown).
  Object.defineProperty(process, 'versions', { value: { ...process.versions, nw: '1' } }); const drawn = [], shown = [];
  const pen = canvas => new Proxy({ canvas, getTransform: () => new DOMMatrix(), createImageData: (w, h) => ({ width: w, height: h, data: new Uint8ClampedArray(w * h * 4) }), putImageData: d => shown.push({ ...d, width: d.width, height: d.height, data: Uint8Array.from(d.data) }) }, { get: (o, k) => o[k] ?? (() => ({})), set: (o, k, v) => { o[k] = v; return true; } });
  globalThis.document = { baseURI: 'http://127.0.0.1/', createElement: () => { const c = { width: 0, height: 0, toDataURL: t => { drawn.push(`${c.width}x${c.height}`); return `data:${t};base64,AA==`; }, getContext: () => x }, x = pen(c); return c; } };
  globalThis.DOMMatrix ??= class { a = 1; b = 0; c = 0; d = 1; e = 0; f = 0; multiplySelf() { return this; } invertSelf() { return this; } }; globalThis.Path2D ??= class { addPath() {} rect() {} }; globalThis.ImageData ??= class {};
  const black = ({ width: w, height: h, data }) => { const rows = Array.from({ length: h }, (_, y) => { const l = Array.from({ length: w }, (_, x) => data[(y * w + x) * 4] < 128); return `${l.indexOf(true)} to ${l.lastIndexOf(true) + 1}`; }); return `${w}x${h}, black from ${[...new Set(rows)].join(', ')} in ${rows.length} lines`; };
  const { kindOf, accept, read } = await import(pathToFileURL(path.join(WEB, 'chats-files.js')).href);
  const ctx = { DecompressionStream, TextDecoder, Uint8Array, console, Promise, Map, Set, String, Math, RegExp, Error, Object, Array, JSON }; vm.createContext(ctx);
  vm.runInContext(fs.readFileSync(path.join(WEB, 'chat-attach.js'), 'utf8') + '\nthis.CA = ChatAttach;', ctx); const old = ctx.CA;
  const why = async (f, how) => { try { const r = await read(f, how); return `read: ${JSON.stringify(r).slice(0, 200)}`; } catch (e) { return e.plain ? e.message : `NOT PLAIN ${e.stack}`; } };
  const before = async (f, caps = { vision: false, nctx: 8192 }) => { try { return (await old.read(f, caps)).text; } catch (e) { return 'refused: ' + e.message; } };

  // kinds
  same([['a.png', 'image/png'], ['a.HEIC', ''], ['a.pdf', ''], ['a', 'application/pdf'], ['a.docx', ''], ['a.doc', 'application/msword'], ['a.rtf', 'text/rtf'], ['a.ts', 'video/mp2t'], ['a.mov', 'video/quicktime'], ['a.mkv', ''], ['a.m4a', 'audio/mp4'], ['a.csv', 'application/vnd.ms-excel'], ['Makefile', ''], ['a.svg', 'image/svg+xml'],
    ['a.xlsx', 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet'], ['a.pptx', 'application/vnd.openxmlformats-officedocument.presentationml.presentation'], ['a.exe', 'application/x-msdownload'], ['a.zip', 'application/zip']].map(([name, type]) => kindOf({ name, type })),
  ['image', 'image', 'pdf', 'pdf', 'word', 'word', 'word', 'text', 'video', 'video', 'audio', 'text', 'text', 'image', '', '', '', ''], 'kinds: by type and by name');
  check(/image\/\*/.test(accept({ vision: null })) && !/image|video|audio/.test(accept({ vision: false })) && /audio/.test(accept({ audio: true })) && /\.docx/.test(accept()), 'the picker offers what the model takes, and pictures while it is not known whether it can see');
  check(/is not a supported file type/.test(await why(file('a.xlsx', '', 'x'))), 'a kind that isn\'t read says what is');
  check(/does not support images/.test(await why(file('a.png', 'image/png', 'x'), { vision: false })) && /does not support audio/.test(await why(file('a.mp3', 'audio/mpeg', 'x'), {})), 'a picture for a model that can\'t see and a sound for one that can\'t hear say why');
  check(/is empty/.test(await why(file('a.txt', '', ''))), 'an empty file says so');

  // text
  const T = async b => (await read(file('a.txt', 'text/plain', b))).pages.join('\n');
  let r = await read(file('a.md', '', 'Grüße\r\n\r\n– ok 😀\r\n'), { vision: false });
  same(r, { kind: 'text', name: 'a.md', bytes: Buffer.byteLength('Grüße\r\n\r\n– ok 😀\r\n'), pages: ['Grüße\n\n– ok 😀'], original: 'data:text/plain;base64,' + Buffer.from('Grüße\r\n\r\n– ok 😀\r\n').toString('base64'), left: 0, note: '' }, 'text: everything the computer needs, and the file itself');
  same([await T(Buffer.from('\ufeffmark', 'utf8')), await T(Buffer.from('\ufeffGrüße', 'utf16le')), await T(Buffer.from('\ufeffGrüße', 'utf16le').swap16()), await T(Buffer.from('caf\xe9 \x80 5', 'latin1'))], ['mark', 'Grüße', 'Grüße', 'café € 5'], 'UTF-8 and UTF-16 with a mark, Windows-1252');
  check(/plain text/.test(await why(file('a.txt', 'text/plain', Buffer.from([77, 90, 0, 3])))) && /plain text/.test(await why(file('a.txt', '', Buffer.from(Array.from({ length: 900 }, (_, i) => i % 255 + 1))))), 'a program named .txt is refused, with and without zeros at its start');
  const long = Array.from({ length: 4000 }, (_, i) => `line ${i} ${'word '.repeat(i % 20)}end`).join('\n'); r = await read(file('long.txt', '', long));
  check(r.pages.join('\n') === long && r.pages.every(x => x.length <= 3000) && r.pages.slice(0, -1).every(x => x.length > 2800 && x.endsWith('end')), 'a long text is there from the first to the last line, in parts that end at a line end', r.pages.map(x => x.length));
  const was = await before(file('long.txt', '', long)); check(was.length < long.length / 5 && !was.includes('line 3999'), `today's reader keeps only the start (${was.length} of ${long.length} letters)`);
  r = await read(file('a.json', '', '😀'.repeat(5000) + ' ' + 'x'.repeat(5000))); check(r.pages.join('').replace(/\s/g, '') === '😀'.repeat(5000) + 'x'.repeat(5000) && r.pages.every(x => x.length <= 4500 && x.isWellFormed()), 'one endless line is cut too, never through an emoji', r.pages.map(x => x.length));
  r = await read(file('big.txt', '', Buffer.alloc(26 * 1048576, 'some words\n'))); check(r.original === null && r.pages.length > 9000, 'over 25 MB the file itself isn\'t sent along');

  // Word
  const D = async (body, o) => (await read(file('a.docx', '', docx(body, o)), { vision: false })).pages, body = p('My &amp; title', 'berschrift1') + p('First.') + p('Second &#x263A;.');
  for (const how of ['stored', 'deflate', 'behind']) same(await D(body, { how }), ['# My & title\n\nFirst.\n\nSecond ☺.'], `Word, ${how}`);
  same(await D(body, { main: 'word/document2.xml' }), ['# My & title\n\nFirst.\n\nSecond ☺.'], 'its text under another name');
  same(await D(p('Own style', 'Mine') + p('By level', '', '<w:outlineLvl w:val="2"/>') + p('one', 'Dots') + p('two', '', '<w:numPr><w:ilvl w:val="1"/><w:numId w:val="1"/></w:numPr>') + p('not listed', 'Dots', '<w:numPr><w:numId w:val="0"/></w:numPr>')), ['# Own style\n\n### By level\n\n- one\n  - two\n\nnot listed'], 'headings and lists, from the paragraph, its style, or the style under that');
  same(await D('<w:p><w:pPr><w:tabs><w:tab w:val="left" w:pos="9"/></w:tabs></w:pPr><w:r><w:t>a</w:t><w:tab/><w:t>b</w:t><w:br/><w:t>c</w:t></w:r><w:hyperlink><w:r><w:t> link</w:t></w:r></w:hyperlink><w:r><w:instrText>PAGE</w:instrText></w:r><w:sdt><w:sdtContent><w:r><w:t> field</w:t></w:r></w:sdtContent></w:sdt></w:p>'), ['a\tb\nc link field'], 'tabs, line breaks, links and fields');
  same(await D('<w:p><w:r><w:t>We pay </w:t></w:r><w:del><w:r><w:delText>100</w:delText></w:r></w:del><w:ins><w:r><w:t>200</w:t></w:r></w:ins></w:p><w:moveFrom><w:p><w:r><w:t>gone</w:t></w:r></w:p></w:moveFrom><w:tbl><w:tr><w:trPr><w:del/></w:trPr><w:tc>' + p('gone') + '</w:tc></w:tr><w:tr><w:tc>' + p('stays') + '</w:tc></w:tr></w:tbl>'), ['We pay 200\n\nstays'], 'tracked changes: what was deleted stays out, what came in is there');
  const cell = (t, more = '') => `<w:tc>${more && `<w:tcPr>${more}</w:tcPr>`}${p(t)}</w:tc>`;
  same(await D(`<w:tbl><w:tr>${cell('Name')}${cell('A|B')}${cell('Sum')}</w:tr><w:tr>${cell('wide', '<w:gridSpan w:val="2"/>')}${cell('3', '<w:vMerge w:val="restart"/>')}</w:tr><w:tr>${cell('x')}${cell('y')}${cell('', '<w:vMerge/>')}</w:tr></w:tbl>${p('after')}`), ['| Name | A\\|B | Sum |\n| --- | --- | --- |\n| wide |  | 3 |\n| x | y |  |\n\nafter'], 'a table, with cells over two columns and rows');
  const note = `<w:footnotes ${W}><w:footnote w:id="-1" w:type="separator"><w:p/></w:footnote><w:footnote w:id="7">${p(' See page 4.')}</w:footnote></w:footnotes>`;
  same(await D('<w:p><w:r><w:t>Claim</w:t><w:footnoteReference w:id="7"/></w:r></w:p>' + p('End.'), { rest: [['word/footnotes.xml', note]] }), ['Claim[^1]\n\nEnd.\n\n[^1]: See page 4.'], 'footnotes stand at the end');
  same(await D(`<w:p><w:r><w:t>Text</w:t></w:r><w:r><mc:AlternateContent><mc:Choice><w:txbxContent>${p('in a box')}</w:txbxContent></mc:Choice><mc:Fallback><w:pict><v:textbox><w:txbxContent>${p('in a box')}</w:txbxContent></v:textbox></w:pict></mc:Fallback></mc:AlternateContent></w:r></w:p>`), ['Text\n\nin a box'], 'a text box is read once');
  r = await D(Array.from({ length: 200 }, (_, i) => p(`Paragraph ${i} ${'and so on '.repeat(9)}`)).join('')); check(r.length > 5 && r.every(x => x.length <= 3000 && /^Paragraph \d+ /.test(x)) && r.join().includes('Paragraph 199 '), 'a long one comes in parts that begin with a paragraph', r.map(x => x.slice(0, 20)));
  const t0 = Date.now(); check(/expands to an unusual size/.test(await why(file('bomb.docx', '', docx(p('a'.repeat(200 << 20)))))) && Date.now() - t0 < 20000, 'a zip bomb is stopped');
  const whole = docx(body), hurt = Buffer.from(whole); hurt.fill(0x55, 330, 420);
  for (const [b, what] of [[whole.subarray(0, whole.length - 60), 'cut off'], [hurt, 'damaged inside'], [Buffer.from('PK nothing'), 'not a zip'], [zip([['_rels/.rels', ''], ['word/document.xml', '<w:document><w:body>']]), 'half an XML']]) check(/could not be read. The file may be damaged/.test(await why(file('a.docx', '', b))), `a broken one says so (${what})`);
  const ole = Buffer.from('d0cf11e0a1b11ae1', 'hex'); check(/Save it as \.docx or PDF/.test(await why(file('a.doc', '', ole))) && /Save it as \.docx or PDF/.test(await why(file('a.rtf', '', '{\\rtf1 x}'))) && /Save it as \.docx or PDF/.test(await why(file('a.odt', '', zip([['content.xml', '<a/>']])))) && /password/.test(await why(file('a.docx', '', ole))), 'old .doc, .rtf and .odt say what helps, a locked .docx that it is locked');
  check(/contains no text/.test(await why(file('a.docx', '', docx('<w:p/>')))), 'one without text says so');

  // PDF, with the real pdf.js
  const F = b => file('a.pdf', 'application/pdf', b), P = async (b, how = { vision: false }) => (await read(F(b), how)).pages;
  const two = [{ text: say(72, 700, 'Page one \\(first\\)') + say(72, 686, 'second line') + say(72, 650, 'A new paragraph') }, { text: say(72, 700, 'Page two') }];
  r = await read(F(pdf(two)), { vision: false }); same([r.kind, r.pages, r.scans, r.left, r.note, r.original.slice(0, 40)], ['pdf', ['Page one (first)\nsecond line\n\nA new paragraph', 'Page two'], {}, 0, '', 'data:application/pdf;base64,JVBERi0xLjUK'], 'a plain PDF: pages apart, lines and paragraphs, the file itself');
  same(await P(pdf(two, { packed: true })), ['Page one (first)\nsecond line\n\nA new paragraph', 'Page two'], 'objects and cross-references packed in streams');
  const inForm = pdf([{ text: '/Fm1 Do', more: '/Resources << /XObject << /Fm1 20 0 R >> >>' }], { objects: { 20: ['<< /Type /XObject /Subtype /Form /BBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >>', Buffer.from(say(72, 700, 'Text inside a form'))] } });
  // LZW with a clear code before each 200 letters, so every code has 9 bits.
  const lzw = s => bits([...s].map((c, i) => (i % 200 ? '' : '100000000') + c.charCodeAt(0).toString(2).padStart(9, '0')).join('') + '100000001'), packedOld = pdf([{ filter: 'LZWDecode', data: lzw(say(72, 700, 'Packed the old way')) }]), readOnly = pdf([{ text: say(72, 700, 'Open to read, locked to change') }], { lock: { user: '', owner: 'boss' } });
  for (const [b, want, what] of [[inForm, 'Text inside a form', 'text inside a form object'], [packedOld, 'Packed the old way', 'LZW'], [readOnly, 'Open to read, locked to change', 'locked against changes only']]) { same(await P(b), [want], `PDF, ${what}`); const o = await before(F(b)); check(o !== want, `today's reader: ${JSON.stringify(o).slice(0, 90)}`); }
  check(/password-protected/.test(await why(F(pdf(two, { lock: { user: 'secret', owner: 'boss' } })))), 'one with a password says so');
  check(/not a PDF/.test(await why(F('<html>Sign in</html>'))) && !/^(read|NOT)/.test(await why(F(pdf(two).subarray(0, 90)))), 'a broken one says so', await why(F(pdf(two).subarray(0, 90))));
  // Two columns, written line by line across both, under a title.
  const L = i => `left column line ${i} has words in it`, R = i => `right column line ${i} has other words`, cols = pdf([{ text: say(72, 740, 'A title that stands over both of the two columns', 18) + Array.from({ length: 12 }, (_, i) => say(72, 700 - i * 13, L(i)) + say(320, 698 - i * 13, R(i))).join('') + say(290, 40, '1') }]), all = f => Array.from({ length: 12 }, (_, i) => f(i)).join('\n');
  same(await P(cols), [`A title that stands over both of the two columns\n\n${all(L)}\n\n${all(R)}\n\n1`], 'two columns are read one after the other, the title before them, the page number behind');
  check(/line 0 has words in it\s+right column line 0/.test(await before(F(cols))), 'today\'s reader mixes them');
  const grid = [['Item', 'Pieces', 'Price'], ...Array.from({ length: 9 }, (_, i) => [`Part number ${i}`, String(i * 3), `${i}.50`])]; same(await P(pdf([{ text: grid.map((g, i) => g.map((t, k) => say([72, 260, 400][k], 700 - i * 15, t)).join('')).join('') }])), [grid.map(g => g.join('\t')).join('\n')], 'a table is read row by row');
  same(await P(pdf([{ text: say(72, 700, 'Upright') + 'BT /F1 11 Tf 0 1 -1 0 30 300 Tm (On its side) Tj ET\n' }, { more: '/Rotate 90', text: 'BT /F1 11 Tf 0 1 -1 0 100 72 Tm (First) Tj ET BT /F1 11 Tf 0 1 -1 0 114 72 Tm (second) Tj ET' }])), ['Upright\n\nOn its side', 'First\nsecond'], 'text on its side, and a page that is turned');
  same(await P(pdf([{ text: say(72, 700, 'Name:') + say(72, 680, 'Member:'), more: '/Annots [20 0 R 21 0 R]' }], { objects: { 20: '<< /Type /Annot /Subtype /Widget /FT /Tx /T (n) /V (Ada Example) /Rect [120 696 300 712] >>', 21: '<< /Type /Annot /Subtype /Widget /FT /Btn /T (m) /V /Yes /AS /Yes /AP << /N << /Yes 22 0 R /Off 22 0 R >> >> /Rect [120 678 130 690] >>', 22: ['<< /Type /XObject /Subtype /Form /BBox [0 0 10 10]', Buffer.from(' ')] } })), ['Name: Ada Example\nMember: x'], 'what was filled in on a form is there');
  const steps = []; let turns = 0; const tick = setInterval(() => turns++, 5), many = pdf(Array.from({ length: 300 }, (_, i) => ({ text: Array.from({ length: 40 }, (_, k) => say(72, 750 - k * 15, `Page ${i + 1}, line ${k + 1} of forty`)).join('') })), { packed: true }), t1 = Date.now();
  r = await read(F(many), { vision: false, onStep: s => steps.push(s) }); clearInterval(tick);
  check(r.pages.length === 300 && r.pages.every((t, i) => t.startsWith(`Page ${i + 1}, line 1 of forty\n`) && t.endsWith('line 40 of forty')) && steps.length === 300 && steps[11] === 'page 12 of 300', `300 pages in ${Date.now() - t1} ms, each told`, steps.slice(0, 3)); if (!process.versions.bun) check(turns > 3, `and the page gets its turn meanwhile (${turns} times)`);   // Bun's timers wait for messages, a browser's don't

  // scans
  const O = { 20: FAXED }, scan = pdf([picture(), picture()], { objects: O });
  check(await why(F(scan), { vision: false }) === 'These pages are scanned images, and this model does not support images.', 'a scan for a model that can\'t see says why', await why(F(scan), { vision: false }));
  r = await read(F(pdf([two[0], picture(), {}, picture()], { objects: O })), { vision: false }); check(r.pages.length === 4 && r.pages[0] && !r.pages[1] && r.left >= 2 && /does not support images/.test(r.note), 'one with text and scans is read, and says how many pages are missing', [r.left, r.note]);
  check(/no readable content/.test(await why(F(pdf([{}, {}])))), 'empty pages are not called pictures');
  check(/East Asian/.test(await why(F(pdf([{ text: 'BT /F2 12 Tf 72 700 Td <82a082a2> Tj ET', more: '/Resources << /Font << /F2 20 0 R >> >>' }], { objects: { 20: '<< /Type /Font /Subtype /Type0 /BaseFont /Ryumin-Light /Encoding /90ms-RKSJ-H /DescendantFonts [21 0 R] >>', 21: '<< /Type /Font /Subtype /CIDFontType0 /BaseFont /Ryumin-Light /CIDSystemInfo << /Registry (Adobe) /Ordering (Japan1) /Supplement 2 >> /FontDescriptor 22 0 R >>', 22: '<< /Type /FontDescriptor /FontName /Ryumin-Light /Flags 4 /FontBBox [0 0 1000 1000] /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 >>' } })))), 'an old East Asian encoding says that it can\'t be read here');
  shown.length = 0;
  r = await read(F(pdf([two[0], ...Array(23).fill(picture()), { text: say(72, 700, 'Last') }], { objects: O })), { vision: true });
  check(Object.keys(r.scans).join() === Array.from({ length: 20 }, (_, i) => i + 2).join() && r.left === 3 && /first 20 are included, 3 are not/.test(r.note) && r.pages[24] === 'Last' && Object.values(r.scans).every(u => u.startsWith('data:image/jpeg')), 'at most 20 scanned pages are drawn, under their page numbers, and how many stayed out is told', [Object.keys(r.scans), r.left, r.note]);
  check(drawn.length === 20 && drawn.every(d => d === '1082x1400'), 'each 1400 dots at its longest side', drawn[0]);

  check(shown.length >= 80 && shown.slice(0, 4).every(s => black(s) === '64x16, black from 16 to 48 in 16 lines'), 'a fax page is really unpacked (jbig2.wasm): the bar stands where it was', shown.slice(0, 4).map(black));
  shown.length = 0; await read(F(pdf([picture()], { objects: { 20: JPX } })), { vision: true }); check(shown[0] && black(shown[0]) === '16x16, black from 0 to 8 in 16 lines', 'and one in JPEG 2000 (openjpeg.wasm)', shown.map(black));
  // The two readers for scanners' pictures are what the header of the file says, and they work inside pdf.js.
  const pics = fs.readFileSync(path.join(WEB, 'pdf-pictures.js'), 'utf8'), { files } = await import(pathToFileURL(path.join(WEB, 'pdf-pictures.js')).href);
  check(Object.entries(files).length === 2 && Object.entries(files).every(([n, b]) => pics.includes(`${n} ${crypto.createHash('sha256').update(zlib.inflateRawSync(Buffer.from(b, 'base64'))).digest('hex')}`)), 'jbig2.wasm and openjpeg.wasm match the sums in their file');
  const NOTICES = fs.readFileSync(path.join(__dirname, '..', 'THIRD-PARTY-NOTICES.md'), 'utf8'); check(['pdf-lib.js', 'pdf-worker.js', 'pdf-pictures.js'].every(n => NOTICES.includes(`desktop/web/${n}`)) && ['Apache License', 'Denis Pushkarev', 'The PDFium Authors', 'Universite catholique de Louvain'].every(n => NOTICES.includes(n)), 'their licenses are in THIRD-PARTY-NOTICES.md');

  // sound: what the browser hands over is written as a WAV
  globalThis.OfflineAudioContext = class { constructor(c, n, rate) { this.rate = rate; } async decodeAudioData() { const rate = this.rate; return { length: rate * 3, duration: 3, numberOfChannels: 2, getChannelData: c => new Float32Array(rate * 3).fill(c ? 0 : 1) }; } };
  r = await read(file('a.mp3', 'audio/mpeg', 'x'), { audio: true, soundSecs: 2 }); const wav = Buffer.from(r.sound.split(',')[1], 'base64');
  same([wav.length, wav.toString('latin1', 0, 4), wav.readUInt32LE(4), wav.toString('latin1', 8, 16), wav.readUInt32LE(16), wav.readUInt16LE(20), wav.readUInt16LE(22), wav.readUInt32LE(24), wav.readUInt32LE(28), wav.readUInt16LE(32), wav.readUInt16LE(34), wav.toString('latin1', 36, 40), wav.readUInt32LE(40), wav.readInt16LE(44), r.note],
    [64044, 'RIFF', 64036, 'WAVEfmt ', 16, 1, 1, 16000, 32000, 2, 16, 'data', 64000, 16383, 'Only the first 0:02 of 0:03 is included.'], 'sound: 16 kHz mono WAV, both sides mixed, cut at the longest length');
  console.log(fails ? `${fails} check(s) failed` : 'all ok'); process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
