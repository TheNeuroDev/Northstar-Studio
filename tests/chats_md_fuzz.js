// Random and damaged text for the new Chat's Markdown and formulas (desktop/web/chats-md.js, chats-math.js). No browser, no computer to reach.
//   node tests/chats_md_fuzz.js [seed] [how many]        NORTHSTAR_WEB=<folder> tests another copy of desktop/web
// Each text must: end in time and without an error; lose no letter and no digit that isn't part of a mark; make only elements and
// attributes from the lists here; link to http, https and mailto only; come out the same when it grows piece by piece.
'use strict';
const fs = require('fs'), path = require('path'), vm = require('vm');
const { page, html, WEB } = require('./chats_md_test.js');
const file = f => fs.readFileSync(path.join(WEB, f), 'utf8').replace(/^import .*$/gm, '').replace(/^export /gm, '');
// Plain scripts in a sandbox instead of modules: only there can a text that never ends be stopped, and named.
const ctx = vm.createContext({ document: page, URL });
vm.runInContext(`const { math } = (() => { ${file('chats-math.js')}\nreturn { math }; })();\n${file('chats-md.js')}\nfunction __grow(s, cuts, sources) {
  const box = document.createElement('div'), g = new Growing(box, { sources }), out = []; for (const c of cuts) { g.set(s.slice(0, c)); out.push(box.childNodes.map(__html).join('')); } return out; }`, Object.assign(ctx, { __html: html }));
const run = (code, vars, ms = 3000) => vm.runInContext(code, Object.assign(ctx, vars), { timeout: ms });

let seed = +process.argv[2] || 7; const MANY = +process.argv[3] || 1500;
const rnd = n => { seed = (Math.imul(seed, 1103515245) + 12345) & 0x7fffffff; return (seed >>> 8) % n; }, pick = l => l[rnd(l.length)];
let fails = 0; const seen = new Set();
const bad = (what, s, more = '') => { fails++; if (seen.has(what)) return; seen.add(what); console.log(`FAIL ${what}: ${JSON.stringify(s).slice(0, 400).replace(/[^ -~]/g, c => "\\u" + c.charCodeAt(0).toString(16).padStart(4, "0"))} ${String(more).slice(0, 600)}`); };   // the first of each kind

const TAGS = new Set(('p h1 h2 h3 h4 hr blockquote ul ol li label input figure figcaption span button pre code div table thead tbody tr th td a em strong del br '
  + 'math semantics annotation mrow mi mn mo mtext mspace mstyle mfrac msqrt mroot msub msup msubsup munder mover munderover mtable mtr mtd').split(' '));
const ATTRS = new Set(('class type disabled checked start href target rel title style data-copy data-i aria-label display encoding form stretchy symmetric separator mathvariant '
  + 'width linethickness accent accentunder displaystyle scriptlevel movablelimits lspace rspace minsize maxsize').split(' '));
const STYLE = /^((text-align:(left|right|center)|padding-(left|right):0|border(-\w+)?:1px solid|padding:\.2em \.35em|font-(weight:bold|style:italic|family:monospace))(;|$))+$/;
function look(n, s) {
  if (n.nodeType === 3) return;
  if (n.nodeType === 1) {
    if (!TAGS.has(n.localName)) bad('an element that isn\'t allowed', s, n.localName);
    for (const { name, value } of n.attributes) {
      if (!ATTRS.has(name)) bad('an attribute that isn\'t allowed', s, name);
      if (name === 'href' && !/^(https?:\/\/|mailto:)/i.test(value)) bad('an address that isn\'t allowed', s, value);
      if (name === 'style' && !STYLE.test(value)) bad('a style that isn\'t allowed', s, value);
    }
    if (n.localName === 'a' && (n.getAttribute('rel') !== 'noopener noreferrer' || n.getAttribute('target') !== '_blank')) bad('a link that keeps a hold on the page', s);
    if (n.localName === 'input' && !n.hasAttribute('disabled')) bad('a checkbox that can be pressed', s);
  }
  for (const c of n.childNodes) { if (c.parentNode !== n) bad('a broken tree', s); look(c, s); }
}
// Every letter and digit, counted. In a mark, so not expected: a list's number, [x], <br> in a table. A named link keeps its address in href.
const count = t => { const m = new Map(); for (const c of t.match(/[\p{L}\p{N}]/gu) || []) m.set(c, (m.get(c) || 0) + 1); return m; };
function shown(n) {
  if (n.nodeType === 3) return n.data;
  if (n.localName === 'math') return n.lastChild.lastChild.textContent;   // the source once, not also what is drawn
  const t = n.childNodes.map(shown).join('');
  return n.localName === 'a' ? t + (n.getAttribute('href') === t ? '' : ' ' + n.getAttribute('href')) + (n.getAttribute('title') || '') : n.localName === 'button' && n.hasAttribute('data-copy') ? '' : t;
}
function lost(s, out) {
  const want = count(s.replace(/\r\n?|[\u2028\u2029]/g, '\n').replace(/^(?:[^\S\n]*(?:[-*+>]|\d{1,9}[.)](?=\s|$)))+/gm, '').replace(/\[[xX]\][ \t\n]/g, '').replace(/<br[ \t]*\/?>/gi, '')), got = count(shown(out));
  return [...want].filter(([c, k]) => (got.get(c) || 0) < k).map(([c, k]) => `${c}: ${got.get(c) || 0} of ${k}`).join(', ');
}
const SOURCES = [{ title: 'One' }, null, { title: '"><b>' }];
let slowest = 0, hung = 0;
function one(s, cuts) {
  let out; const t = performance.now();
  try { out = run('render(__s, { sources: __src })', { __s: s, __src: SOURCES }); } catch (e) { const never = /timed out/.test(e.message); bad(never ? 'it never ends' : 'an error', s, e.stack); if (never && ++hung === 3) { console.log('stopped after three texts that never end'); process.exit(1); } return; }
  const ms = performance.now() - t; slowest = Math.max(slowest, ms); if (ms > 500) bad('too slow', s, ms.toFixed(0) + ' ms for ' + s.length + ' characters');
  look(out, s);
  const gone = lost(s, out); if (gone) bad('text is lost', s, gone + '\n     ' + html(out));
  try { const p = run('plain(__s)', {}); if (typeof p !== 'string' || /\n\n|^\s|\s$/.test(p)) bad('reading aloud gives no clean text', s, JSON.stringify(p)); } catch (e) { bad('reading aloud fails', s, e.stack); }
  if (!cuts) return;
  try {
    const grown = run('__grow(__s, __cuts, __src)', { __cuts: cuts });
    cuts.forEach((c, i) => { const want = html(run('render(__s.slice(0, __c), { sources: __src })', { __c: c })), got = grown[i].replace(/ class="new"| new(?=")/g, ''); if (got !== want) bad('growing gives another page', s.slice(0, c), `\n     grown ${got}\n     whole ${want}`); });
  } catch (e) { bad('growing fails', s, e.stack); }
}
const every = s => Array.from({ length: s.length + 1 }, (_, i) => i);
const some = s => [...new Set([...Array.from({ length: 6 }, () => rnd(s.length + 1)), s.length])].sort((a, b) => a - b);

const SAMPLES = [
  '# Head *a* ##\n\nText with **bold _and_ `co|de`** and [a](https://x.y/a_(b)_c "t") https://a.b/c_d_e. [1][3] [1, 2]\nnext  \nline\\\nend',
  '- one\n- [x] two\n  - three\n\n    more\n  ```js\n  let a_b = 1;\n  ```\n- four\n\n7. a\n8. b\n   > q\n   > - r\n',
  '| A | B |\n|:--|--:|\n| a \\| b | `c|d` $|x|$ |\n| e<br>f | [1] | g |\ntext\n---\n~~~\nx\n~~~\n',
  'so $x_1^2$ is \\(a*b*c\\), $5 and $10.\n$$\n\\frac{a}{b} \\\\\n- c\n$$\n\\[ \\begin{cases} 1 & x \\\\ 0 \\end{cases} \\]\n> quote\n>> deep ***both*** <b>raw</b>\n',
];
const BITS = ['-', '*', '+', '1.', '2)', '12.', ' ', '  ', '    ', '\t', '\n', '\n', '\n\n', '\r\n', '|', '|---|', '\n|--|--:|\n', '```', '```js', '~~~', '````', '>', '> ', '#', '## ', 'a', 'b7', 'Zoë', '中文', '。', '😀', '**', '*', '_', '__', '***', '~~', '`', '``',
  '\u2028', '\u00a0', '\u3000', '\n\u00a0> ', '\0', ':', '[', ']', '(', ')', '![', '](', '](http://x.y/', '](javascript:', ' "t")', '<', '>', '<br>', '<b>', '<script>', '&amp;', 'http://a.b/c_d', 'https://', 'mailto:q@r.s', 'javascript:alert(1)', '\\', '\\\n', '\\|', '\\*', '[ ] ', '[x] ', '- [x] ', '- ', '1. ', '[1]', '[1, 3]', '[2]',
  '$', '$$', '\\(', '\\)', '\\[', '\\]', '\\frac', '{', '}', '^', '&', '\\\\', '\\begin{cases}', '\\end{cases}', '\\left(', '\\right)', '\\text{', '\\sum', '\\nope', "'", '!', '---', '***', '===', '5', '$5'];
const TEX = ['\\frac', '\\sqrt', '[3]', '{', '}', '{', '}', 'x', '12', 'ab', '^', '_', "'", '&', '\\\\', '\\left', '\\right', '\\middle', '(', ')', '|', '\\{', '.', '\\sum', '\\int', '\\lim', '\\limits', '\\sin', '\\alpha', '\\to', '\\text{a $b$}', '\\text', '\\mathbf', '\\mathbb', '\\mathrm', '\\hat', '\\overline', '\\binom',
  '\\begin{matrix}', '\\end{matrix}', '\\begin{aligned}', '\\end{aligned}', '\\begin{array}{c|c}', '\\end{array}', '\\hline', '\\not', '=', '-', '+', ',', '\\,', '\\quad', '\\displaystyle', '\\big', '\\operatorname{q}', '\\boxed', '\\underset', '\\xrightarrow', '\\pmod', '\\tag{1}', '%', '$', '#', '\\', ' ', '中', '😀', '\\nope', '\\substack{a\\\\b}'];

const WHOLE = ['\\frac{a}{b}', 'x_1^2', '\\sqrt[3]{x}', '\\sum_{i=1}^n', '\\left(a\\right)', '\\begin{pmatrix}1 & 2 \\\\ 3 & 4\\end{pmatrix}', '\\mathbf{v}', '\\hat{x}', '\\text{if }', '\\sin x', '\\alpha', '\\le', '{x+y}', '|x|', "f'", '\\int_0^1', '-', '=', '7'];

for (const s of SAMPLES) one(s, every(s));
for (let t = 0; t < MANY && fails < 40; t++) {
  let s = '';
  if (t % 2) { for (let k = 1 + rnd(16); k > 0; k--) s += pick(BITS); }                                  // from pieces
  else {                                                                                                // a good text, damaged
    s = pick(SAMPLES);
    for (let k = 1 + rnd(5); k > 0; k--) { const a = rnd(s.length + 1), b = Math.min(s.length, a + rnd(12)); s = rnd(3) ? s.slice(0, a) + pick(BITS) + s.slice(rnd(2) ? a : b) : s.slice(0, a) + s.slice(b) + s.slice(a, b); }
  }
  one(s, s.length < 50 ? every(s) : some(s));
}
let drawn = 0;
for (let t = 0; t < MANY && fails < 40; t++) {
  let s = ''; for (let k = 1 + rnd(10); k > 0; k--) s += pick(rnd(4) ? WHOLE : TEX) + (rnd(3) ? '' : ' ');
  try {
    const m = run('math(__s, __b)', { __s: s, __b: !!rnd(2) }); look(m, s);
    if (m.localName === 'math') { drawn++; if (m.lastChild.lastChild.textContent !== s) bad('a formula without its source', s); } else if (m.localName !== 'code' || m.textContent !== s) bad('neither a formula nor its source', s, html(m));
  } catch (e) { bad('a formula fails', s, e.stack); }
}
if (!fails && drawn < MANY / 5) bad('hardly any formula was drawn, so this proves little', String(drawn));

// Long and nasty: what makes careless searches start again at every letter, or go too deep.
const LONG = 20000, fill = p => p.repeat(Math.ceil(LONG / p.length)).slice(0, LONG);
for (const p of ['*', '_', '**a ', '*a **b ', '***a', 'a**b', '*a_b', '`', '`a``b```c````', '[', ']', '[a](', '[a](b "', '[a](http://x (', '[a](http://x.y)', '![', '![a](http://b)', '(', 'http://', 'http://a(', '<', '<http://', '\\', '\\(', '\\[', '\\[a\n', '$$a\n\n', '$', '$a', '$$', '$$ ', '> ', '>', '- ', '- a\n', ' - a\n', '1. ', '\t', ' ', ' \n', '|', '|a', 'a|b\n', 'a|b\n-|-\n', '|`', '|$a', '```\n', '```a\n\n', '- ```\n', '~~a', '~~', '#', '# #', '[1]', '[1,', '-', '- - ', '* * a', '\n', '&', '.', 'a.', '[ ] ', '- [ ] a\n', '  - b\n    - c\n', '$\\frac{', '$$\\hat', 'a\n$$\n'])
  for (const s of [fill(p), 'a' + fill(p) + 'x', fill(p).slice(0, LONG / 2) + 'x' + ' '.repeat(LONG / 2) + 'x']) one(s, s[0] === 'a' ? null : [LONG]);
for (const p of ['{', '\\frac{', '\\sqrt', '\\hat', '\\left(', '^', '_', 'a^', 'a_{', '\\text{', '\\text{a$', '\\begin{matrix}', '&', '\\\\', "'", '1,', ' ', '|', '\\not', '\\big', '\\mathbf', 'a'])
  for (const s of [fill(p), 'x' + fill(p)]) { const t = performance.now(); try { look(run('math(__s, true)', { __s: s }), s); } catch (e) { bad('a formula fails', s, e.stack); } const ms = performance.now() - t; slowest = Math.max(slowest, ms); if (ms > 500) bad('a slow formula', s, ms.toFixed(0) + ' ms'); }

console.log(fails ? `${fails} failing inputs` : `ok: ${MANY} texts and ${MANY} formulas (${drawn} drawn, the others shown as their source), slowest ${slowest.toFixed(0)} ms`);
process.exitCode = fails ? 1 : 0;
