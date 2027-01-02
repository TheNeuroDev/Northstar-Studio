// The new Chat's file reader in a real browser (desktop/web/chats-files.js): what needs a canvas, a video player or the browser's own XML
// reader. The rest is in chats_files_test.js, which also makes the files.
//   node tests\chats_files_e2e.js   (NODE_PATH=%TEMP%\northstar-e2e\node_modules)
// Checks: a see-through PNG stands on white (today's reader: black), a photo from a phone upright, a big one made smaller, one that can't be
// opened says so; scanned pages drawn, with pdf.js in its worker at the addresses of the import map, and nothing of it fetched before the first
// PDF; a Word file; frames of a video, also of one that doesn't say how long it is; a sound as 16 kHz WAV.
'use strict';
let pw; try { pw = require('playwright-core'); } catch { pw = require('playwright'); }
const { chromium, devices } = pw;
const fs = require('fs'), http = require('http'), path = require('path'), { docx, p, pdf, say, picture, FAXED, JPX } = require('./chats_files_test.js');
const WEB = path.join(__dirname, '..', 'desktop', 'web');
// Two seconds, 64 x 48, red and then blue (VP8). LIVE: the same without its length, as a browser records it.
const VIDEO = 'GkXfo59ChoEBQveBAULygQRC84EIQoKEd2VibUKHgQJChYECGFOAZwEAAAAAAAMXEU2bdLpNu4tTq4QVSalmU6yBoU27i1OrhBZUrmtTrIHYTbuMU6uEElTDZ1OsggEeTbuMU6uEHFO7a1OsggLv7AEAAAAAAABZAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAVSalmsirXsYMPQkBNgI1MYXZmNjAuMTYuMTAxV0GNTGF2ZjYwLjE2LjEwMUSJiECfQAAAAAAAFlSua8GuAQAAAAAAADjXgQFzxYjijK9budxH0ZyBACK1nIN1bmSIgQCGhVZfVlA4g4EBI+ODhAvrwgDgibCBQLqBMJqBAhJUw2f8c3OgY8CAZ8iaRaOHRU5DT0RFUkSHjUxhdmY2MC4xNi4xMDFzc9ZjwItjxYjijK9budxH0WfIoUWjh0VOQ09ERVJEh5RMYXZjNjAuMzEuMTAyIGxpYnZweGfIoUWjiERVUkFUSU9ORIeTMDA6MDA6MDIuMDAwMDAwMDAwAB9DtnVBSueBAKPCgQAAgJADAJ0BKkAAMAAARwiFhYiFhIgCAgJ1qgP4A/oCBzt54s8zHl4A/v1u8//jmTcwxP+Obf/xYTwOKMj/8VEAo5aBAMgA0QEAARAQABgAGFgv9AAIjAAAo5aBAZAA0QEAARAQABgAGFgv9AAIjAAAo5aBAlgA0QEAARAQABgAGFgv9AAIjAAAo5aBAyAA0QEAARAQABgAGFgv9AAIjAAAo8GBA+iAUAMAnQEqQAAwAABHCIWFiIWEiAICAnWqA/gCBwjVZ5mPN9IA/v9NEv/8WFfxYV/FhX/xYV/8/M7txfzmAKOWgQSwANEBAAEQEAAYABhYL/QACIwAAKOWgQV4ANEBAAEQEAAYABhYL/QACIwAAKOWgQZAANEBAAEQEAAYABhYL/QACIwAAKOWgQcIANEBAAEQEAAYABhYL/QACIwAABxTu2uju4+zgQC3iveBAfGCAZ/wgQO7kLOCA+i3iveBAfGCAZ/wgac=';
const LIVE = 'GkXfo59ChoEBQveBAULygQRC84EIQoKEd2VibUKHgQJChYECGFOAZwH/////////EU2bdKtNu4tTq4QVSalmU6yBoU27i1OrhBZUrmtTrIHYTbuMU6uEElTDZ1OsggEe7AEAAAAAAABoAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAVSalmsirXsYMPQkBNgI1MYXZmNjAuMTYuMTAxV0GNTGF2ZjYwLjE2LjEwMeyJAAAAAAAAAAAAFlSua8GuAQAAAAAAADjXgQFzxYhgNiW/c4AuJ5yBACK1nIN1bmSIgQCGhVZfVlA4g4EBI+ODhAvrwgDgibCBQLqBMJqBAhJUw2fYc3OgY8CAZ8iaRaOHRU5DT0RFUkSHjUxhdmY2MC4xNi4xMDFzc7JjwItjxYhgNiW/c4AuJ2fIoUWjh0VOQ09ERVJEh5RMYXZjNjAuMzEuMTAyIGxpYnZweB9DtnVA6ueBAKPCgQAAgJADAJ0BKkAAMAAARwiFhYiFhIgCAgJ1qgP4A/oCBzt54s8zHl4A/v1u8//jmTcwxP+Obf/xYTwOKMj/8VEAo5aBAMgA0QEAARAQABgAGFgv9AAIjAAAo5aBAZAA0QEAARAQABgAGFgv9AAIjAAAo5aBAlgA0QEAARAQABgAGFgv9AAIjAAAo5aBAyAA0QEAARAQABgAGFgv9AAIjAAAo8GBA+iAUAMAnQEqQAAwAABHCIWFiIWEiAICAnWqA/gCBwjVZ5mPN9IA/v9NEv/8WFfxYV/FhX/xYV/8/M7txfzmAB9DtnXk54IEsKOWgQAAANEBAAEQEAAYABhYL/QACIwAAKOWgQDIANEBAAEQEAAYABhYL/QACIwAAKOWgQGQANEBAAEQEAAYABhYL/QACIwAAKOWgQJYANEBAAEQEAAYABhYL/QACIwAAA==';
const PAGE = `<!doctype html><meta charset="utf-8"><script type="importmap">{ "imports": { "files": "/chats-files.js?v=1", "pdf-lib": "/pdf-lib.js?v=2", "pdf-worker": "/pdf-worker.js?v=3", "pdf-pictures": "/pdf-pictures.js?v=4" } }</script><script src="/chat-attach.js"></script>
<script>
const F = (name, type, b64) => new File([Uint8Array.from(atob(b64), c => c.charCodeAt(0))], name, { type });
const tryRead = async (f, how) => { try { return await (await import('files')).read(f, how); } catch (e) { return { error: e.message, cause: String(e.cause || '') }; } };
// The size of a picture and its color at places given in parts of it: [[.5, .25], ...] -> { size, at: ['red', ...] }
const look = async (url, places) => { const i = new Image(); i.src = url; await i.decode(); const c = document.createElement('canvas'); c.width = i.naturalWidth; c.height = i.naturalHeight; const x = c.getContext('2d'); x.drawImage(i, 0, 0);
  return { size: c.width + 'x' + c.height, at: places.map(([a, b]) => { const [r, g, l] = x.getImageData(a * c.width | 0, b * c.height | 0, 1, 1).data, on = v => v > 170 ? 1 : v < 85 ? 0 : 2; return { '111': 'white', '000': 'black', '100': 'red', '001': 'blue' }['' + on(r) + on(g) + on(l)] || [r, g, l].join(); }) }; };
const paint = (w, h, how) => { const c = document.createElement('canvas'); c.width = w; c.height = h; how(c.getContext('2d')); return c; };
</script>`;
const asked = [];
const server = http.createServer((req, res) => {
  asked.push(req.url); const n = new URL(req.url, 'http://x').pathname.slice(1);
  if (!n) { res.writeHead(200, { 'content-type': 'text/html' }); return res.end(PAGE); }
  if (!/^[a-z0-9-]+\.js$/.test(n) || !fs.existsSync(path.join(WEB, n))) { res.writeHead(404); return res.end(); }   // the names that page.rs serves, as it serves them
  res.writeHead(200, { 'content-type': 'text/javascript', 'x-content-type-options': 'nosniff' }); res.end(fs.readFileSync(path.join(WEB, n)));
});
// One second of 44.1 kHz in stereo.
const wav = () => { const n = 44100, b = Buffer.alloc(44 + n * 4); b.write('RIFF', 0); b.writeUInt32LE(36 + n * 4, 4); b.write('WAVEfmt ', 8); b.writeUInt32LE(16, 16); b.writeUInt16LE(1, 20); b.writeUInt16LE(2, 22); b.writeUInt32LE(n, 24); b.writeUInt32LE(n * 4, 28); b.writeUInt16LE(4, 32); b.writeUInt16LE(16, 34); b.write('data', 36); b.writeUInt32LE(n * 4, 40); for (let i = 0; i < n * 2; i++) b.writeInt16LE(8000, 44 + i * 2); return b.toString('base64'); };
(async () => {
  let fails = 0; const check = (ok, what, got) => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}${ok || got === undefined ? '' : `\n       ${JSON.stringify(got).slice(0, 900)}`}`); if (!ok) fails++; }, same = (got, want, what) => check(JSON.stringify(got) === JSON.stringify(want), what, got);
  await new Promise(r => server.listen(0, '127.0.0.1', r));
  let browser; try { browser = await chromium.launch({ channel: 'msedge' }); } catch { browser = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {}); }
  for (const [name, opts] of [['desktop', { viewport: { width: 1400, height: 900 } }], ['phone', devices['iPhone 13']]]) {
    const { defaultBrowserType, ...o } = opts, page = await (await browser.newContext(o)).newPage(), wrong = []; page.on('pageerror', e => wrong.push(e.message)); asked.length = 0;
    await page.goto(`http://127.0.0.1:${server.address().port}/`);
    const read = (n, type, b, how) => page.evaluate(([n, t, b, how]) => tryRead(F(n, t, b), how), [n, type, Buffer.from(b).toString('base64'), how]), look = (url, at) => page.evaluate(([u, a]) => look(u, a), [url, at]);

    // pictures
    const png = await page.evaluate(() => paint(40, 20, c => { c.fillStyle = '#f00'; c.fillRect(0, 0, 20, 20); }).toDataURL('image/png').split(',')[1]);
    let r = await read('logo.png', 'image/png', Buffer.from(png, 'base64')); same([r.kind, r.name, r.url.slice(0, 15), await look(r.url, [[.25, .5], [.75, .5]])], ['image', 'logo.png', 'data:image/jpeg', { size: '40x20', at: ['red', 'white'] }], `${name}: a see-through PNG stands on white`);
    const was = await page.evaluate(async b => (await ChatAttach.read(F('logo.png', 'image/png', b), { vision: true })).url, png); same((await look(was, [[.75, .5]])).at, ['black'], `${name}: today's reader turns it black`);
    // A photo that is stored on its side with the note "turn me" (EXIF orientation 6): its left, red, belongs on top.
    const side = Buffer.from(await page.evaluate(() => paint(400, 200, c => { c.fillStyle = '#f00'; c.fillRect(0, 0, 200, 200); c.fillStyle = '#00f'; c.fillRect(200, 0, 200, 200); }).toDataURL('image/jpeg', 1).split(',')[1]), 'base64');
    const turn = Buffer.from('ffe10022457869660000' + '49492a0008000000' + '0100' + '1201030001000000' + '06000000' + '00000000', 'hex');
    r = await read('photo.jpg', 'image/jpeg', Buffer.concat([side.subarray(0, 2), turn, side.subarray(2)])); same(await look(r.url, [[.5, .2], [.5, .8]]), { size: '200x400', at: ['red', 'blue'] }, `${name}: a photo from a phone stands upright`);
    r = await page.evaluate(async () => tryRead(F('big.png', 'image/png', paint(3000, 2000, c => { c.fillStyle = '#00f'; c.fillRect(0, 0, 3000, 2000); }).toDataURL('image/png').split(',')[1]))); same(await look(r.url, [[.5, .5]]), { size: '1536x1024', at: ['blue'] }, `${name}: a big one is 1536 at its longest side`);
    r = await read('photo.heic', '', 'not a picture'); check(/cannot open photo\.heic/.test(r.error), `${name}: one that the browser can't open says so`, r);

    // Word, with the browser's own DOMParser
    r = await read('a.docx', '', docx(p('Title', 'berschrift1') + p('Grüße &amp; more') + `<w:tbl><w:tr><w:tc>${p('a')}</w:tc><w:tc>${p('b')}</w:tc></w:tr></w:tbl>`), { vision: false }); same(r.pages, ['# Title\n\nGrüße & more\n\n| a | b |\n| --- | --- |'], `${name}: a Word file`);
    r = await read('a.docx', '', docx('<w:p>')); check(/may be damaged/.test(r.error), `${name}: a broken one says so`, r);

    // PDF
    check(!asked.some(u => /pdf-/.test(u)), `${name}: nothing of pdf.js is fetched before the first PDF`, asked);
    r = await read('a.pdf', 'application/pdf', pdf([{ text: say(72, 700, 'Hello') }, { text: say(72, 700, 'again') }]), { vision: true }); same([r.pages, r.scans], [['Hello', 'again'], {}], `${name}: a PDF with text`);
    check(asked.includes('/pdf-lib.js?v=2') && asked.includes('/pdf-worker.js?v=3') && !asked.some(u => /pdf-pictures/.test(u)), `${name}: at the addresses of the import map, its picture readers not yet`, asked);
    r = await read('scan.pdf', 'application/pdf', pdf([{ text: say(72, 700, 'A page of text in front of it') }, picture(20), picture(21)], { objects: { 20: FAXED, 21: JPX } }), { vision: true }); same([r.pages, Object.keys(r.scans), r.left], [['A page of text in front of it', '', ''], ['2', '3'], 0], `${name}: scanned pages are pictures`);
    same([await look(r.scans[2], [[.1, .5], [.5, .1], [.5, .9], [.9, .5]]), await look(r.scans[3], [[.25, .5], [.75, .5]])], [{ size: '1082x1400', at: ['white', 'black', 'black', 'white'] }, { size: '1082x1400', at: ['black', 'white'] }], `${name}: drawn as they are, fax and JPEG 2000`);
    check(asked.includes('/pdf-pictures.js?v=4'), `${name}: with the readers for them`, asked);
    const many = pdf(Array.from({ length: 300 }, (_, i) => ({ text: Array.from({ length: 40 }, (_, k) => say(72, 750 - k * 15, `Page ${i + 1}, line ${k + 1}`)).join('') }))).toString('base64');
    r = await page.evaluate(async b => { let last = performance.now(), hold = 0, steps = 0; const t = setInterval(() => { const n = performance.now(); hold = Math.max(hold, n - last); last = n; }, 10), f = F('many.pdf', '', b), { read } = await import('files'); last = performance.now(); const { pages } = await read(f, { vision: true, onStep: () => steps++ }); clearInterval(t); return { n: pages.length, last: pages[299], steps, hold: Math.round(hold) }; }, many);
    check(r.n === 300 && r.last.startsWith('Page 300, line 1\n') && r.steps === 300 && r.hold < 1000, `${name}: 300 pages, and the page never stands still for a second (${r.hold} ms)`, r);

    // video and sound
    for (const [b, what] of [[VIDEO, 'a video'], [LIVE, 'one that doesn\'t say how long it is']]) { r = await read('v.webm', 'video/webm', Buffer.from(b, 'base64'), { frames: 4 }); const l = await Promise.all((r.frames || []).map(u => look(u, [[.5, .5]]))); same([r.kind, l.map(x => x.size + ' ' + x.at), r.times, r.error], ['video', ['64x48 red', '64x48 red', '64x48 blue', '64x48 blue'], ['0:00', '0:01', '0:01', '0:02'], undefined], `${name}: frames of ${what}`); }
    r = await read('v.mp4', 'video/mp4', 'not a video'); check(/cannot play v\.mp4/.test(r.error), `${name}: one that can't be played says so`, r);
    r = await read('s.wav', 'audio/wav', Buffer.from(wav(), 'base64'), { audio: true }); const s = Buffer.from((r.sound || ',').split(',')[1], 'base64'); check(s.length > 31900 && s.length < 32200 && s.readUInt32LE(24) === 16000 && s.readUInt16LE(22) === 1 && Math.abs(s.readInt16LE(16044) - 8000) < 200, `${name}: a sound as 16 kHz mono`, [r.error, s.length]);
    same(wrong, [], `${name}: no script errors`);
  }
  await browser.close(); server.close();
  if (fails) { console.log(fails + ' failed'); process.exit(1); }
  console.log('all ok');
})().catch(e => { console.error(e); process.exit(1); });
