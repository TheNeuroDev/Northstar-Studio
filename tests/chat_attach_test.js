// Chat attachments without a browser (desktop/web/chat-attach.js, and the message builder in chat.js): which files go
// to which model, text from text files and PDFs, and the message the model gets. No desktop, no model.
//   node tests\chat_attach_test.js
// Checks: text, code and PDF go to any model; images and video need vision, audio needs audio, and each refusal says
// why; binary files and unknown types are refused; long text is cut to half the context and says so; PDFs: plain
// fonts, ASCII85 + Flate streams, object streams and ToUnicode maps (2-byte codes, bfrange, TJ spacing), pages in
// order; a PDF with no text says so; the message: files as <file> blocks, video frames as pictures with their
// times, audio as input_audio only with the newest message and only when the model can hear, no pictures for a model
// that can't see. Video frames and audio decoding need a browser and are not covered here.
'use strict';
const fs = require('fs'), path = require('path'), vm = require('vm'), zlib = require('zlib');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
let fails = 0;
const check = (ok, what) => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); if (!ok) fails++; };
const ctx = { DecompressionStream, TextDecoder, Uint8Array, console, Promise, Map, Set, String, Math, RegExp, Error, Object, Array, JSON };
vm.createContext(ctx); vm.runInContext(fs.readFileSync(path.join(WEB, 'chat-attach.js'), 'utf8') + '\nthis.CA = ChatAttach;', ctx);
const CA = ctx.CA;
const file = (name, type, bytes) => ({ name, type, arrayBuffer: async () => { const b = Buffer.from(bytes); return b.buffer.slice(b.byteOffset, b.byteOffset + b.length); } });
// A PDF built here: page 1 in a plain font, page 2 in a 2-byte font with a ToUnicode map, kept in an object stream.
function pdf() {
  const stmObjs = { 2: '<< /Type /Pages /Kids [3 0 R 8 0 R] /Count 2 >>', 3: '<< /Type /Page /Parent 2 0 R /Resources << /Font << /F1 9 0 R >> >> /Contents 10 0 R >>',
    8: '<< /Type /Page /Parent 2 0 R /Resources << /Font << /F9 5 0 R >> >> /Contents 4 0 R >>', 5: '<< /Type /Font /Subtype /Type0 /BaseFont /X /ToUnicode 6 0 R >>',
    9: '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>' };
  let hdr = '', body = ''; for (const [k, v] of Object.entries(stmObjs)) { hdr += `${k} ${body.length} `; body += v + '\n'; }
  const cmap = 'begincmap\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n2 beginbfchar\n<0003> <0048>\n<0004> <0069>\nendbfchar\n1 beginbfrange\n<0010> <0012> <0041>\nendbfrange\nendcmap\n';
  const p2 = zlib.deflateSync('BT /F9 12 Tf 72 720 Td <00030004> Tj 0 -20 Td [<0010> -300 <00110012>] TJ ET');
  const p1 = 'BT /F1 12 Tf 72 720 Td (Page one \\(first\\)) Tj T* (second line) Tj ET';
  const zs = zlib.deflateSync(hdr + body);
  const parts = [[1, '<< /Type /Catalog /Pages 2 0 R >>'], [10, `<< /Length ${p1.length} >>`, Buffer.from(p1)], [4, `<< /Length ${p2.length} /Filter /FlateDecode >>`, p2],
    [6, `<< /Length ${cmap.length} >>`, Buffer.from(cmap)], [7, `<< /Type /ObjStm /N 5 /First ${hdr.length} /Length ${zs.length} /Filter /FlateDecode >>`, zs]];
  const out = [Buffer.from('%PDF-1.5\n')];
  for (const [n, d, s] of parts) out.push(Buffer.from(`${n} 0 obj\n${d}`), s ? Buffer.concat([Buffer.from('\nstream\n'), s, Buffer.from('\nendstream')]) : Buffer.alloc(0), Buffer.from('\nendobj\n'));
  out.push(Buffer.from('trailer\n<< /Root 1 0 R >>\n%%EOF\n'));
  return Buffer.concat(out);
}
// The same text in an ASCII85 + Flate stream, the way some PDF makers write it.
function a85(buf) { let o = ''; for (let i = 0; i < buf.length; i += 4) { const ch = buf.subarray(i, i + 4), n = ch.length, b = Buffer.concat([ch, Buffer.alloc(4 - n)]); let v = b.readUInt32BE(0);
  if (!v && n === 4) { o += 'z'; continue; } const g = []; for (let k = 0; k < 5; k++) { g.unshift(String.fromCharCode(v % 85 + 33)); v = Math.floor(v / 85); } o += g.join('').slice(0, n + 1); } return o + '~>'; }
function pdfA85() {
  const c = a85(zlib.deflateSync('BT /F1 12 Tf 72 700 Td (Made with ASCII85) Tj ET'));
  return Buffer.from(`%PDF-1.4\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n3 0 obj\n<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>\nendobj\n4 0 obj\n<< /Length ${c.length} /Filter [ /ASCII85Decode /FlateDecode ] >>\nstream\n${c}\nendstream\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n`, 'latin1');
}
(async () => {
  const see = { vision: true, audio: false, nctx: 8192 }, blind = { vision: false, audio: false, nctx: 8192 }, hears = { vision: false, audio: true, nctx: 8192 };
  let a = await CA.read(file('notes.md', 'text/markdown', '# Plan\nShip it.'), blind);
  check(a.kind === 'text' && a.text === '# Plan\nShip it.' && !a.cut, 'a text file goes to a model that can\u2019t see');
  a = await CA.read(file('main.ps1', '', 'Write-Host hi'), blind);
  check(a.kind === 'text', 'code is recognised by its extension');
  const long = 'x'.repeat(20000); a = await CA.read(file('big.txt', 'text/plain', long), blind);
  check(a.text.length === CA.textCap(blind) && a.cut === 20000, `long text is cut to half the context (${a.text.length} of ${a.cut})`);
  let err = ''; try { await CA.read(file('app.exe', 'application/octet-stream', 'MZ'), see); } catch (e) { err = e.message; }
  check(/isn.t a file Chat can read/.test(err), 'an unknown type is refused, saying what Chat takes');
  err = ''; try { await CA.read(file('data.txt', 'text/plain', Buffer.from([65, 0, 66])), see); } catch (e) { err = e.message; }
  check(/plain text/.test(err), 'a binary file named .txt is refused');
  err = ''; try { await CA.read(file('cat.png', 'image/png', 'x'), blind); } catch (e) { err = e.message; }
  check(/can\u2019t see/.test(err), 'an image to a model that can\u2019t see says why');
  err = ''; try { await CA.read(file('clip.mp4', 'video/mp4', 'x'), blind); } catch (e) { err = e.message; }
  check(/can\u2019t see/.test(err), 'a video to a model that can\u2019t see says why');
  err = ''; try { await CA.read(file('memo.m4a', 'audio/mp4', 'x'), see); } catch (e) { err = e.message; }
  check(/can\u2019t hear/.test(err) && /microphone/.test(err), 'audio to a model that can\u2019t hear says why and points to the mic');
  check(!/audio/.test(CA.accept(see)) && /image/.test(CA.accept(see)) && /audio/.test(CA.accept(hears)) && !/image/.test(CA.accept(blind)), 'the file picker offers only what the model takes');
  check(/video/.test(CA.title(see)) && !/images/.test(CA.title(blind)), `the button says what it takes ("${CA.title(blind)}")`);
  a = await CA.read(file('report.pdf', 'application/pdf', pdf()), blind);
  check(a.kind === 'pdf' && a.text === 'Page one (first)\nsecond line\n\nHi\nA BC', `PDF text: plain font, object stream, ToUnicode, TJ spacing, pages in order (${JSON.stringify(a.text)})`);
  a = await CA.read(file('a85.pdf', '', pdfA85()), blind);
  check(a.text === 'Made with ASCII85', `PDF text in an ASCII85 + Flate stream (${JSON.stringify(a.text)})`);
  err = ''; try { await CA.read(file('scan.pdf', 'application/pdf', '%PDF-1.4\n1 0 obj\n<< /Type /Page >>\nendobj\n'), see); } catch (e) { err = e.message; }
  check(/no text to read/.test(err), 'a PDF with no text says so');

  // The message builder from chat.js, with its globals stood in for.
  const src = fs.readFileSync(path.join(WEB, 'chat.js'), 'utf8');
  const i = src.indexOf('  function userContent(m, newest) {'), j = src.indexOf('\n  }\n', i) + 4;
  check(i > 0, 'chat.js has the message builder');
  const C = { vision: true, audio: false }, AUDIO = new Map(), fmtDur = s => '0:' + String(s).padStart(2, '0');
  const userContent = new Function('C', 'AUDIO', 'fmtDur', src.slice(i, j) + '; return userContent;')(C, AUDIO, fmtDur);
  const m = { id: 'u1', text: 'Sum these up', images: ['data:img1'], files: [{ kind: 'text', name: 'a.md', text: 'alpha' }, { kind: 'pdf', name: 'b.pdf', text: 'beta', cut: 9000 },
    { kind: 'video', name: 'v.mp4', frames: ['data:f1', 'data:f2'], times: ['0:01', '0:03'], dur: '0:04' }, { kind: 'audio', name: 'n.wav', secs: 7 }] };
  AUDIO.set('u1', [{}, {}, {}, { data: 'UklGRg==' }]);
  let c = userContent(m, true), t = c[0].text;
  check(/<file name="a.md">\nalpha\n<\/file>/.test(t) && /Only the first 4 of 9000 characters of b.pdf/.test(t), 'files go as <file> blocks, a cut one says so');
  check(c.filter(p => p.type === 'image_url').map(p => p.image_url.url).join() === 'data:img1,data:f1,data:f2' && /frames from it, at 0:01, 0:03/.test(t), 'video frames go as pictures after the images, with their times');
  check(!c.some(p => p.type === 'input_audio') && /was attached earlier/.test(t), 'no audio part for a model that can\u2019t hear');
  C.audio = true; c = userContent(m, true);
  check(c.some(p => p.type === 'input_audio' && p.input_audio.format === 'wav' && p.input_audio.data === 'UklGRg==') && /is attached/.test(c[0].text), 'audio goes as input_audio when the model can hear');
  c = userContent(m, false);
  check(!c.some(p => p.type === 'input_audio'), 'audio goes only with the newest message');
  C.vision = false; c = userContent({ id: 'u2', text: '', files: [{ kind: 'text', name: 'x.txt', text: 'hello' }] }, true);
  check(typeof c === 'string' && /hello/.test(c), 'text only: a plain string, no parts');
  c = userContent({ id: 'u3', text: 'look', images: ['data:i'], files: [{ kind: 'video', name: 'v.mp4', frames: ['data:f'], times: ['0:00'], dur: '0:01' }] }, true);
  check(typeof c === 'string' && /can't see, so its frames were left out/.test(c), 'no pictures for a model that can\u2019t see, and the message says why');
  console.log(fails ? `${fails} check(s) failed` : 'all ok'); process.exit(fails ? 1 : 0);
})();
