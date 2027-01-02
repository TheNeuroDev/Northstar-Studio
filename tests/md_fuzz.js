// Fuzz the page's markdown renderer (md() in web/chat.js) for hangs: run each input in a worker with a time limit.
//   node tests/md_fuzz.js        (about 10 s; no browser, no desktop)
const fs = require('fs'), path = require('path'), vm = require('vm');
const src = fs.readFileSync(process.env.NORTHSTAR_CHATJS || path.join(__dirname, '..', 'desktop', 'web', 'chat.js'), 'utf8');   // NORTHSTAR_CHATJS: test another copy
const a = src.indexOf('function mdInline('), b = src.indexOf("document.addEventListener('click'", a);
const code = src.slice(a, b);
const ctx = { IC: { copy: '' }, esc: s => String(s).replace(/[&<>"']/g, c => '&#' + c.charCodeAt(0) + ';') };
vm.createContext(ctx); vm.runInContext(code, ctx);
const run = s => { ctx.__s = s; vm.runInContext('__r = md(__s)', ctx, { timeout: 1000 }); };
const samples = [
  'Here is a list:\n- one\n- two\n  - nested\n\n1. a\n2. b\n',
  '| A | B |\n|---|---|\n| 1 | 2 |\n',
  '```js\nconst x = 1;\n```\n> quote\n> more\n\n# Head\n---\n**bold** *em* `code` [l](https://x.y) https://a.b/c.',
  '- item continued\n- next', '1. x', '* a\n\n   * b\n\n      * c\n', '>\n>- a\n>  - b', '-\t\tx', '  - x', '　- x'
];
const chars = ['-', '*', '+', '1.', '2)', ' ', '  ', '\t', '\n', '\n\n', '|', '---', '```', '~~~', '>', '#', 'a', '**', '_', '`', ' ', ' ', ' ', '　', ':', '['];
let fails = 0;
const tryOne = s => { try { run(s); } catch (e) { fails++; console.log('HANG/ERR', JSON.stringify(s).slice(0, 200), String(e.message).slice(0, 80)); } };
for (const s of samples) for (let k = 1; k <= s.length; k++) tryOne(s.slice(0, k));
let seed = 7; const rnd = n => { seed = (seed * 1103515245 + 12345) & 0x7fffffff; return seed % n; };
for (let t = 0; t < 30000 && fails < 15; t++) { let s = ''; const L = 1 + rnd(14); for (let k = 0; k < L; k++) s += chars[rnd(chars.length)]; tryOne(s); }
console.log(fails ? `${fails} failing inputs` : 'no hangs found');
process.exitCode = fails ? 1 : 0;
