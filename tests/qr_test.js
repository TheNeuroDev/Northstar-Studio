// QR codes (desktop/web/qr.js) without a browser: each code must match, module for module, what the reference
// Python library "qrcode" makes for the same text, version and mask (level M). The fingerprints below came from that
// library; the same codes were also read back by OpenCV's QR decoder when they were made.
//   node tests\qr_test.js
'use strict';
const fs = require('fs'), path = require('path'), vm = require('vm'), crypto = require('crypto');
const SRC = fs.readFileSync(path.join(__dirname, '..', 'desktop', 'web', 'qr.js'), 'utf8');
const ctx = { TextEncoder }; vm.createContext(ctx); vm.runInContext(SRC + '\nthis.QR = QR;', ctx);
let fails = 0;
const check = (ok, what) => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); if (!ok) fails++; };
const CASES = [
  ['ntfy://ntfy.sh/northstar-i0VpEBOW', 29, 'fcd204f602e26285'],
  ['a', 21, 'e8ab680854e4019c'],
  ['https://example.com/x?y=1', 25, '7e7d5eb491b68c0a'],
  ['\u00fc\u20ac unicode \u2713', 25, 'c082593d4457fb3f'],
  ['y'.repeat(213), 57, '3bb4dc258df63cd7'],
  ['ntfy://my.server.example:8080/' + 'z'.repeat(24) + '?display=Northstar', 37, '9b7e21fb61397a51'],
];
for (const [text, size, want] of CASES) {
  const m = ctx.QR.encode(text), got = crypto.createHash('sha256').update(m.map(r => r.map(b => b ? 1 : 0).join('')).join('\n')).digest('hex').slice(0, 16);
  check(m.length === size && got === want, `${JSON.stringify(text.length > 40 ? text.slice(0, 40) + '…' : text)}: ${m.length}x${m.length}, matches the reference`);
}
let threw = false; try { ctx.QR.encode('y'.repeat(214)); } catch { threw = true; }
check(threw, 'text too long for version 10 is refused, not drawn wrong');
const NOTICES = fs.readFileSync(path.join(__dirname, '..', 'THIRD-PARTY-NOTICES.md'), 'utf8');
check(/Project Nayuki/.test(SRC) && /desktop\/web\/qr\.js[^]*Copyright \(c\) Project Nayuki\. \(MIT License\)[^]*Permission is hereby granted[^]*The Software is provided "as is"/.test(NOTICES), 'the library it follows is credited, with its license text');
console.log(fails ? `${fails} failed` : `all ${CASES.length + 2} ok`); process.exit(fails ? 1 : 0);
