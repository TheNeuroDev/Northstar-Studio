// The new Chat's Markdown (desktop/web/chats-md.js) and formulas (chats-math.js), without a browser: a tiny made-up page is enough to
// build what they build and to read it back.
//   node tests/chats_md_test.js        NORTHSTAR_WEB=<folder> tests another copy of desktop/web
// Cases marked "was wrong" are also given to today's md() (chat.js) and must fail there: so the check sees the fault, not only the repair.
'use strict';
const fs = require('fs'), path = require('path'), vm = require('vm'), { pathToFileURL } = require('url');
const WEB = process.env.NORTHSTAR_WEB || path.join(__dirname, '..', 'desktop', 'web');

/* ---------------- the page ---------------- */
class Nod {
  constructor(type, name) { this.nodeType = type; this.nodeName = name; this.childNodes = []; this.parentNode = null; }
  append(...l) { for (const x of l) for (const n of x && x.nodeType === 11 ? [...x.childNodes] : [x && x.nodeType ? x : new Txt(String(x))]) { n.remove(); n.parentNode = this; this.childNodes.push(n); } }
  remove() { const p = this.parentNode; if (p) { p.childNodes.splice(p.childNodes.indexOf(this), 1); this.parentNode = null; } }
  replaceWith(n) { const p = this.parentNode; n.remove(); p.childNodes[p.childNodes.indexOf(this)] = n; n.parentNode = p; this.parentNode = null; }
  replaceChildren(...l) { for (const n of [...this.childNodes]) n.remove(); this.append(...l); }
  get lastChild() { return this.childNodes[this.childNodes.length - 1] || null; }
  get textContent() { return this.childNodes.map(n => n.textContent).join(''); }
  set textContent(t) { this.replaceChildren(...(t === '' ? [] : [new Txt(String(t))])); }
}
class Txt extends Nod {
  constructor(t) { super(3, '#text'); this.data = t; }
  appendData(t) { this.data += t; }
  get textContent() { return this.data; }
}
class Ele extends Nod {
  constructor(tag, ns) {
    super(1, ns ? tag : tag.toUpperCase()); this.localName = tag; this.namespaceURI = ns || 'http://www.w3.org/1999/xhtml'; this.attributes = [];
    const list = () => this.className.split(/\s+/).filter(Boolean);
    this.classList = { contains: c => list().includes(c), add: c => { if (!list().includes(c)) this.className = [...list(), c].join(' '); }, remove: c => { this.className = list().filter(x => x !== c).join(' '); } };
  }
  setAttribute(name, value) {
    if (!/^[a-z][\w-]*$/i.test(name)) throw new Error('attribute ' + name);
    const a = this.attributes.find(x => x.name === name); if (a) a.value = String(value); else this.attributes.push({ name, value: String(value) });
  }
  getAttribute(name) { const a = this.attributes.find(x => x.name === name); return a ? a.value : null; }
  hasAttribute(name) { return this.attributes.some(x => x.name === name); }
  removeAttribute(name) { this.attributes = this.attributes.filter(x => x.name !== name); }
  get className() { return this.getAttribute('class') || ''; }
  set className(v) { this.setAttribute('class', v); }
}
const page = { createElement: t => new Ele(t), createElementNS: (ns, t) => new Ele(t, ns), createTextNode: t => new Txt(t), createDocumentFragment: () => new Nod(11, '#document-fragment') };
const esc = s => String(s).replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
const html = n => n.nodeType === 3 ? esc(n.data) : n.nodeType === 11 ? n.childNodes.map(html).join('')
  : `<${n.localName}${n.attributes.map(a => ` ${a.name}="${esc(a.value)}"`).join('')}>` + (/^(br|hr|input)$/.test(n.localName) ? '' : n.childNodes.map(html).join('') + `</${n.localName}>`);
const old = () => {   // today's md()
  const src = fs.readFileSync(path.join(__dirname, '..', 'desktop', 'web', 'chat.js'), 'utf8'), a = src.indexOf('function mdInline('), b = src.indexOf("document.addEventListener('click'", a);
  const ctx = vm.createContext({ IC: { copy: '' }, esc: s => String(s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c])) });
  vm.runInContext(src.slice(a, b), ctx); return s => { ctx.__s = s; return vm.runInContext('md(__s)', ctx, { timeout: 2000 }); };
};
module.exports = { page, html, WEB };
if (require.main !== module) return;
if (process.argv[2] !== 'run') {   // in a process of its own, so that a renderer that never ends fails instead of holding up every other test
  const r = require('child_process').spawnSync(process.execPath, [__filename, 'run'], { stdio: 'inherit', timeout: 60000, killSignal: 'SIGKILL' });
  if (r.error) console.log('FAIL it never ends, or did not start: ' + r.error.message);
  process.exitCode = r.status === 0 ? 0 : 1; return;
}

/* ---------------- the cases ---------------- */
(async () => {
  globalThis.document = page;
  const { render, plain, Growing } = await import(pathToFileURL(path.join(WEB, 'chats-md.js'))), { math } = await import(pathToFileURL(path.join(WEB, 'chats-math.js')));
  let fails = 0, n = 0;
  const check = (ok, what, got) => { n++; if (!ok) { fails++; console.log('FAIL ' + what + (got == null ? '' : '\n     got ' + got)); } };
  const A = (u, t = u) => `<a href="${esc(u)}" target="_blank" rel="noopener noreferrer">${t}</a>`;
  const today = old(), how = { sources: [{ title: 'One' }, { title: 'Two' }, { title: 'Three' }] };
  const go = (s, o) => html(render(s, o)), WAS_WRONG = 'was wrong';
  // text, what must be in the result (all of it, or a part when it begins with "…"), "was wrong"
  const cases = {
    'links and addresses': [
      ['[a](https://x.y/Foo_(bar)_b)', `<p>${A('https://x.y/Foo_(bar)_b', 'a')}</p>`, WAS_WRONG],
      ['[a_b_c](https://x.y/a_b_c/_d_)', `<p>${A('https://x.y/a_b_c/_d_', 'a_b_c')}</p>`, WAS_WRONG],
      ['see https://x.y/_a_/b_c_ or', `…${A('https://x.y/_a_/b_c')}`, WAS_WRONG],
      ['(https://en.x.org/wiki/Foo_(bar)), so', `<p>(${A('https://en.x.org/wiki/Foo_(bar)')}), so</p>`, WAS_WRONG],
      ['https://x.y/?a[0]=1&b=2.', `<p>${A('https://x.y/?a[0]=1&b=2').replace('&b=2</a>', '&amp;b=2</a>')}.</p>`],
      ['**https://x.y/a**: b', `<p><strong>${A('https://x.y/a')}</strong>: b</p>`, WAS_WRONG],
      ['[see [1] here](http://x.y)', `<p>${A('http://x.y', 'see [1] here')}</p>`, WAS_WRONG],
      ['[**b** `c_d`](http://x.y "T")', '<p><a href="http://x.y" target="_blank" rel="noopener noreferrer" title="T"><strong>b</strong> <code>c_d</code></a></p>', WAS_WRONG],
      ['[https://x.y](https://x.y)', `<p>${A('https://x.y')}</p>`],
      ['[m](mailto:a@b.c) <https://x.y/a_b>', `<p>${A('mailto:a@b.c', 'm')} ${A('https://x.y/a_b')}</p>`, WAS_WRONG],
      ['[x](https://a.b/foo\\_bar) https://a.b/foo\\_bar', `<p>${A('https://a.b/foo_bar', 'x')} ${A('https://a.b/foo_bar')}</p>`, WAS_WRONG],
      ['[a](javascript:alert(1)) [b](JaVaScRiPt:x) [c](data:text/html,x) [d](/x) [e](java\nscript:x)', '<p>[a](javascript:alert(1)) [b](JaVaScRiPt:x) [c](data:text/html,x) [d](/x) [e](java<br>script:x)</p>'],
      ['![a cat](https://x.y/c.png)', `<p>${A('https://x.y/c.png', 'a cat')}</p>`, WAS_WRONG],
      ['[![b](https://x.y/b.svg)](https://x.y)', `<p>${A('https://x.y', 'b')}</p>`, WAS_WRONG],
      ['[](https://x.y)', `<p>${A('https://x.y')}</p>`, WAS_WRONG],
      ['https://x.y/路径。后', `<p>${A('https://x.y/路径')}。后</p>`, WAS_WRONG],
      ['xhttp://a.b https:// http://?', '<p>xhttp://a.b https:// http://?</p>'],
    ],
    'words and emphasis': [
      ['snake_case_name and my_var_ and _x_y', '<p>snake_case_name and my_var_ and _x_y</p>'],
      ['*a* _b_ **c** __d__ ~~e~~', '<p><em>a</em> <em>b</em> <strong>c</strong> <strong>d</strong> <del>e</del></p>'],
      ['***a***', '<p><em><strong>a</strong></em></p>'],
      ['**a *b* c**', '<p><strong>a <em>b</em> c</strong></p>', WAS_WRONG],
      ['*a **b** c*', '<p><em>a <strong>b</strong> c</em></p>'],
      ['**a _b_** *c __d__*', '<p><strong>a <em>b</em></strong> <em>c <strong>d</strong></em></p>'],
      ['**a** b * c * d ** e', '<p><strong>a</strong> b * c * d ** e</p>', WAS_WRONG],
      ['2*3*4, 5 * 6 and a**b', '<p>2*3*4, 5 * 6 and a**b</p>'],
      ['**two\nlines**', '<p><strong>two<br>lines</strong></p>', WAS_WRONG],
      ['*a\\*b* \\*c\\* \\_d\\_ C:\\dir', '<p><em>a*b</em> *c* _d_ C:\\dir</p>', WAS_WRONG],
      ['**中文。**后面 ~5 and ~6', '<p><strong>中文。</strong>后面 ~5 and ~6</p>'],
      ['**Note:**so a**(b)**c', '<p><strong>Note:</strong>so a<strong>(b)</strong>c</p>'],
      ['__init__.py __call__() **a**(b) **c** (d)', '<p>__init__.py __call__() <strong>a</strong>(b) <strong>c</strong> (d)</p>', WAS_WRONG],
      ['**open *and `code', '<p>**open *and `code</p>'],
    ],
    'code in a line': [
      ['`a_b_c` ``x ` y`` `<b>` ` `` `', '<p><code>a_b_c</code> <code>x ` y</code> <code>&lt;b&gt;</code> <code>``</code></p>', WAS_WRONG],
      ['`**a**` and `$x$ [1]`', '<p><code>**a**</code> and <code>$x$ [1]</code></p>'],
    ],
    'lists': [
      ['- [ ] a\n- [x] **b**\n- [X] c', '<ul><li class="task"><label><input type="checkbox" disabled=""> a</label></li><li class="task"><label><input type="checkbox" disabled="" checked=""> <strong>b</strong></label></li><li class="task"><label><input type="checkbox" disabled="" checked=""> c</label></li></ul>', WAS_WRONG],
      ['- [ ] a\n  - [x] b', '…</label><ul><li class="task"><label><input type="checkbox" disabled="" checked=""> b</label></li></ul></li>', WAS_WRONG],
      ['- [ ]\n- [x](http://x.y)', `<ul><li>[ ]</li><li>${A('http://x.y', 'x')}</li></ul>`],
      ['- a\n  - b\n    - c\n- d', '<ul><li>a<ul><li>b<ul><li>c</li></ul></li></ul></li><li>d</li></ul>', WAS_WRONG],
      ['1. a\n   - b\n2. c', '<ol><li>a<ul><li>b</li></ul></li><li>c</li></ol>'],
      ['1. a\n  - b\n2. c', '<ol><li>a<ul><li>b</li></ul></li><li>c</li></ol>'],
      ['- a\n    1. b\n    2. c', '<ul><li>a<ol><li>b</li><li>c</li></ol></li></ul>'],
      ['3. a\n4. b', '<ol start="3"><li>a</li><li>b</li></ol>'],
      ['0) a', '<ol start="0"><li>a</li></ol>'],
      ['1. a\n\n2. b', '<ol><li><p>a</p></li><li><p>b</p></li></ol>', WAS_WRONG],
      ['- a\n\n  b\n- c', '<ul><li><p>a</p><p>b</p></li><li><p>c</p></li></ul>'],
      ['- a\n* b', '<ul><li>a</li></ul><ul><li>b</li></ul>'],
      ['- a\nb', '<ul><li>a</li></ul><p>b</p>'],
      ['In\n1986. was good', '<p>In<br>1986. was good</p>', WAS_WRONG],
      ['1. run:\n   ```sh\n   a\n     b\n\n   c\n   ```\n2. x', '<ol><li>run:<figure class="code"><figcaption class="code-head"><span>sh</span><button type="button" data-copy="">Copy</button></figcaption><pre><code>a\n  b\n\nc</code></pre></figure></li><li>x</li></ol>', WAS_WRONG],
      ['- run:\n  ```\nleft\n- 1\n  ```\n- x', '…<pre><code>left\n- 1</code></pre></figure></li><li>x</li></ul>', WAS_WRONG],
      ['1. a\n```\nb\n```\n2. c', '…</figure><ol start="2"><li>c</li></ol>'],
      ['- a\n  ```js\n  let x', '…<pre><code>let x</code></pre></figure></li></ul>'],
      ['- ', '<ul><li></li></ul>'],
      ['-\t\tx\n+ y', '<ul><li>x</li></ul><ul><li>y</li></ul>'],
    ],
    'code blocks': [
      ['```js\nif (a < b) {\n\tc;\n}\n```\nz', '<figure class="code"><figcaption class="code-head"><span>js</span><button type="button" data-copy="">Copy</button></figcaption><pre><code>if (a &lt; b) {\n\tc;\n}</code></pre></figure><p>z</p>'],
      ['```\nnot closed **yet**\n\n- a', '…<span>text</span><button type="button" data-copy="">Copy</button></figcaption><pre><code>not closed **yet**\n\n- a</code></pre></figure>'],
      ['````md\n```js\nx\n```\n````', '…<pre><code>```js\nx\n```</code></pre>'],
      ['```\n```js\nx\n```', '…<pre><code>```js\nx</code></pre></figure>', WAS_WRONG],
      ['~~~\na\n~~~~', '…<pre><code>a</code></pre></figure>'],
    ],
    'tables': [
      ['| A | B | C | D |\n|---|:--|:-:|--:|\n| 1 | 2 | 3 | 4 |', '<div class="tbl"><table><thead><tr><th>A</th><th style="text-align:left">B</th><th style="text-align:center">C</th><th style="text-align:right">D</th></tr></thead><tbody><tr><td>1</td><td style="text-align:left">2</td><td style="text-align:center">3</td><td style="text-align:right">4</td></tr></tbody></table></div>', WAS_WRONG],
      ['|A|B|\n|-|-|\n|a \\| b|`c|d` `e\\|f`|', '…<tr><td>a | b</td><td><code>c|d</code> <code>e|f</code></td></tr>', WAS_WRONG],
      ['A | B\n--|--\n1 |\n2 | 3 | 4', '…<tbody><tr><td>1</td><td></td></tr><tr><td>2</td><td>3</td><td>4</td></tr></tbody>', WAS_WRONG],
      ['|A|\n|--|\n|a<br>b<BR/>c `<br>`|', '…<td>a<br>b<br>c <code>&lt;br&gt;</code></td>', WAS_WRONG],
      ['|A|B|\n|--|--|\n| $|x|$ | $5 |', '…<annotation encoding="application/x-tex">|x|</annotation></semantics></math></td><td>$5</td>', WAS_WRONG],
      ['|A|\n|--|\n|a|\ntext', '…</div><p>text</p>'],
      ['a | b\n---', '<p>a | b</p><hr>', WAS_WRONG],
      ['text\n| A |\n|---|\n| 1 |', '<p>text</p><div class="tbl">…'],
    ],
    'quotes, headings, rules, lines': [
      ['> a\n> - b\n>> c', '<blockquote><p>a</p><ul><li>b</li></ul><blockquote><p>c</p></blockquote></blockquote>'],
      ['# A *b*\n## C ##\n##### D#\n#no\n#', '<h1>A <em>b</em></h1><h2>C</h2><h4>D#</h4><p>#no<br>#</p>', WAS_WRONG],
      ['a\n---\n* * *\nb', '<p>a</p><hr><hr><p>b</p>', WAS_WRONG],
      ['a  \nb\\\nc\nd', '<p>a<br>b<br>c<br>d</p>', WAS_WRONG],
      ['a\r\nb\u2028c\rd', '<p>a<br>b<br>c<br>d</p>'],
      ['<b>x</b> <script>alert(1)</script> <br> &amp; <img src=x onerror=y>', '<p>&lt;b&gt;x&lt;/b&gt; &lt;script&gt;alert(1)&lt;/script&gt; &lt;br&gt; &amp;amp; &lt;img src=x onerror=y&gt;</p>'],
      ['\u00a0> q\n\u3000- x', '<blockquote><p>q</p></blockquote><p>- x</p>', WAS_WRONG],
      ['', ''], ['\n \n', ''],
    ],
  };
  const matches = (got, want) => !want.includes('…') ? got === want : want.split('…').every((w, i) => (i ? got.includes(w) : got.startsWith(w)));
  let wrong = 0;
  for (const [group, list] of Object.entries(cases)) for (const [text, want, was] of list) {
    const got = go(text); check(matches(got, want), `${group}: ${JSON.stringify(text)}`, got);
    if (was) {   // today's code block has another frame around it, which is no fault
      wrong++; const h = today(text).replace(/<div class="code"><div class="code-head">(<span>.*?<\/span>)<button type="button" data-code>Copy<\/button><\/div>(<pre>.*?<\/pre>)<\/div>/gs, '<figure class="code"><figcaption class="code-head">$1<button type="button" data-copy="">Copy</button></figcaption>$2</figure>');
      check(!matches(h, want), `today's md() has that fault: ${JSON.stringify(text)}`, h);
    }
  }

  /* numbered sources */
  const B = (i, t) => `<button type="button" class="cite" data-i="${i}" aria-label="Source ${i}: ${t}">${i}</button>`;
  for (const [text, want] of [
    ['a [1].', `<p>a ${B(1, 'One')}.</p>`], ['a [1][3]', `<p>a ${B(1, 'One')}${B(3, 'Three')}</p>`], ['a [1, 3]', `<p>a ${B(1, 'One')}${B(3, 'Three')}</p>`],
    ['a [4] [0] [x] [1, 9]', `<p>a [4] [0] [x] ${B(1, 'One')}[9]</p>`], ['`[1]` b', '<p><code>[1]</code> b</p>'], ['[see [1]](http://x.y)', `<p>${A('http://x.y', 'see [1]')}</p>`],
    ['[1](http://x.y)', `<p>${A('http://x.y', '1')}</p>`], ['```\n[1]\n```', '…<pre><code>[1]</code></pre></figure>'], ['|A|\n|--|\n|**b [2]**|', `…<td><strong>b ${B(2, 'Two')}</strong></td>`],
  ]) { const got = go(text, how); check(matches(got, want), 'sources: ' + JSON.stringify(text), got); }
  check(go('a [1]') === '<p>a [1]</p>', 'no sources, no buttons');

  /* formulas: in the text */
  const tex = s => [...go(s).matchAll(/<annotation[^>]*>([^<]*)</g)].map(m => m[1]).join(' ; ');
  for (const [text, want] of [
    ['$x_1$ and \\(y*z*w\\)', 'x_1 ; y*z*w'], ['$$\na\n- b\n$$', 'a\n- b'], ['text\n\\[ x = 1 \\]\nmore', 'x = 1'], ['so $$x$$ it is', 'x'], ['- a\n  $$\n  b\n  $$', 'b'],
    ['$5 and $10', ''], ['it costs $5, or 6$ more', ''], ['$ x$ and $x $', ''], ['$100M or *$a$*', 'a'], ['$200M, *$a$*', 'a'], ['$a$5', ''], ['$HOME/$USER', ''], ['\\$a\\$', ''], ['`$x$`', ''], ['$2x + 3$ and $n$th', '2x + 3 ; n'], ['$$ $$', ''], ['$2 \\text{ per unit}$', '2 \\text{ per unit}'],
  ]) check(tex(text) === want, 'formula in ' + JSON.stringify(text), tex(text));
  check(go('a\n$$x$$.\nb').startsWith('<p>a</p><div class="math"><math display="block">') && go('a\n$$x$$.\nb').endsWith('</math>.</div><p>b</p>'), 'a formula on its own line stands alone', go('a\n$$x$$.\nb'));
  check(go('$$\nx_1 *a*') === go('$$\nx_1 *a*\n') && go('$$\nx_1 *a*') === '<div class="math"><code class="tex">x_1 *a*</code></div>', 'a formula still being written is its source', go('$$\nx_1 *a*'));

  /* formulas: what they become. Attributes left out, the annotation too */
  const M = s => { const m = math(s); return m.localName === 'code' ? 'CODE' : html(m.childNodes[0].childNodes[0]).replace(/ [a-z-]+="[^"]*"/g, '').replace(/^<mrow>|<\/mrow>$/g, ''); };
  const i = c => `<mi>${c}</mi>`, o = c => `<mo>${c}</mo>`, d = c => `<mn>${c}</mn>`;
  for (const [text, want] of [
    ['\\frac{a}{b}', `<mfrac>${i('a')}${i('b')}</mfrac>`], ['\\frac12', `<mfrac>${d(1)}${d(2)}</mfrac>`], ['\\sqrt{x}', `<msqrt>${i('x')}</msqrt>`], ['\\sqrt[3]{x}', `<mroot>${i('x')}${d(3)}</mroot>`],
    ['x^2', `<msup>${i('x')}${d(2)}</msup>`], ['x_i^{2}', `<msubsup>${i('x')}${i('i')}${d(2)}</msubsup>`], ['x^23', `<msup>${i('x')}${d(2)}</msup>${d(3)}`], ["f'^2", `<msup>${i('f')}`, 1], ["f''", `<msup>${i('f')}${o('′′')}</msup>`],
    ['\\sum_{i=1}^n i', `<munderover>${o('∑')}<mrow>${i('i')}${o('=')}${d(1)}</mrow>${i('n')}</munderover>${i('i')}`], ['\\int_0^1', `<msubsup>${o('∫')}${d(0)}${d(1)}</msubsup>`], ['\\lim_{x \\to 0}', `<munder>${o('lim')}<mrow>${i('x')}${o('→')}${d(0)}</mrow></munder>`],
    ['\\alpha\\Omega\\le\\infty', i('α') + i('Ω') + o('≤') + i('∞')], ['1,000.5', d('1,000.5')], ['a \\neq b \\Rightarrow c', i('a') + o('≠') + i('b') + o('⇒') + i('c')],
    ['\\text{if } x', `<mtext>if\u00a0</mtext>${i('x')}`], ['\\text{if $x$ is}', `<mrow><mtext>if\u00a0</mtext>${i('x')}<mtext>\u00a0is</mtext></mrow>`],
    ['\\mathbf{v}\\mathbb{R}\\mathcal{L}\\mathrm{dx}', i('𝐯') + i('ℝ') + i('ℒ') + i('dx')], ['\\boldsymbol{\\alpha}', i('𝜶')], ['\\mathbb R^n', `<msup>${i('ℝ')}${i('n')}</msup>`],
    ['\\left( x \\right.', `<mrow>${o('(')}${i('x')}</mrow>`], ['\\left\\{ x \\middle| y \\right\\}', `<mrow>${o('{')}${i('x')}${o('|')}${i('y')}${o('}')}</mrow>`],
    ['\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}', `<mrow>${o('(')}<mtable><mtr><mtd>${i('a')}</mtd><mtd>${i('b')}</mtd></mtr><mtr><mtd>${i('c')}</mtd><mtd>${i('d')}</mtd></mtr></mtable>${o(')')}</mrow>`],
    ['\\begin{cases} 1 & x \\\\[2pt] 0 \\\\ \\end{cases}', `<mrow>${o('{')}<mtable><mtr><mtd>${d(1)}</mtd><mtd>${i('x')}</mtd></mtr><mtr><mtd>${d(0)}</mtd></mtr></mtable></mrow>`],
    ['\\begin{align*} a &= b \\\\ &= c \\end{align*}', `<mtable><mtr><mtd>${i('a')}</mtd><mtd>${o('=')}${i('b')}</mtd></mtr><mtr><mtd></mtd><mtd>${o('=')}${i('c')}</mtd></mtr></mtable>`],
    ['\\hat{x}\\overline{ab}\\underline{c}', `<mover>${i('x')}${o('^')}</mover><mover><mrow>${i('a')}${i('b')}</mrow>${o('‾')}</mover><munder>${i('c')}${o('_')}</munder>`], ['\\vec v\\dot x\\tilde y\\bar z', ['v→', 'x˙', 'y~', 'z¯'].map(p => `<mover>${i(p[0])}${o(p[1])}</mover>`).join('')],
    ['\\binom{n}{k}', `<mrow>${o('(')}<mfrac>${i('n')}${i('k')}</mfrac>${o(')')}</mrow>`], ['2\\sin x', d(2) + '<mspace></mspace>' + i('sin') + '<mspace></mspace>' + i('x')], ['\\log_2(x)', `<msub>${i('log')}${d(2)}</msub>${o('(')}${i('x')}${o(')')}`],
    ['a\\,b\\quad c', i('a') + '<mspace></mspace>' + i('b') + '<mspace></mspace>' + i('c')], ['x \\not\\in A', i('x') + o('∉') + i('A')], ['\\boxed{42}', `<mrow>${d(42)}</mrow>`], ['\\operatorname{rank} A', i('rank') + '<mspace></mspace>' + i('A')],
    ['50\\%', d(50) + i('%')], ['|x|', o('|') + i('x') + o('|')],
    ...['\\unknown x', 'x^', 'x^a^b', '{x', 'x}', '\\frac{1}', '\\left( x', '\\begin{foo}x\\end{foo}', '\\begin{matrix}x\\end{pmatrix}', '\\constructor', '\\__proto__', '\\', '#', '\\text{\\foo}', '{'.repeat(5000), '\\hat'.repeat(5000), 'a'.repeat(30000)].map(t => [t, 'CODE']),
  ]) if (M(text) !== want && !(M(text).startsWith(want) && text === "f'^2")) check(false, 'formula ' + JSON.stringify(text).slice(0, 60), M(text)); else n++;
  check(math('\\foo<b>').textContent === '\\foo<b>', 'an unknown formula is shown as it was written');
  check(math('x', true).getAttribute('display') === 'block' && math('x').getAttribute('display') == null, 'a block formula and one in a line');
  check(html(math('a=-b')).includes('<mo form="prefix">−</mo>') && html(math('a-b')).includes('<mo>−</mo>'), 'a sign is no subtraction');

  /* reading aloud */
  for (const [text, want] of [
    ['# Hi\n\n**a** `b` [the docs](http://x.y) and https://x.y/z.\n\n```js\nlet no\n```\n- c\n- [x] d', 'Hi\na b the docs and a link.\nc\nd'], ['so $x^2$\n\n|A|B|\n|--|--|\n|1|2|', 'so x^2\nA, B\n1, 2'], ['[https://x.y](https://x.y)', 'a link'], ['', ''],
  ]) check(plain(text) === want, 'aloud: ' + JSON.stringify(text), JSON.stringify(plain(text)));

  /* growing */
  const text = '# T\n\nSome **bold** and a list:\n- a\n- [x] b [1]\n\n```js\nlet a = 1;\nlet b;\n```\n\n| A | B |\n|---|--:|\n| 1 | 2 |\n\n$$\nx^2\n$$\nEnd [1](http://x.y/_a_).', box = page.createElement('div'), g = new Growing(box, how);
  let bad = '', head = null;
  for (let k = 0; k <= text.length; k++) { g.set(text.slice(0, k)); const got = html(box).replace(/ class="new"| new(?=")/g, ''), want = `<div>${go(text.slice(0, k), how)}</div>`; if (got !== want && !bad) bad = `at ${k}: ${got}\n    want ${want}`; if (k === 8) head = box.childNodes[0]; }
  check(!bad, 'growing gives what render gives, at every letter', bad);
  for (const s of [...Object.values(cases).flat().map(c => c[0]), '$$\nx\n\ny', '- a\n\n\nb\n\n  c', 'abc', 'abd', '- a\n- b', '- a\n* b']) {   // one after the other in one box: longer, shorter, another text as long
    const b = page.createElement('div'), h = new Growing(b, {}); let at = -1;
    for (let k = 0; k <= s.length; k++) { h.set(s.slice(0, k)); if (at < 0 && html(b).replace(/ class="new"| new(?=")/g, '') !== `<div>${go(s.slice(0, k))}</div>`) at = k; }
    h.set(s.split('').reverse().join('')); if (at < 0 && html(b).replace(/ class="new"| new(?=")/g, '') !== `<div>${go(s.split('').reverse().join(''))}</div>`) at = 'the other text';
    check(at < 0, 'growing: ' + JSON.stringify(s) + ' at ' + at);
  }
  check(box.childNodes[0] === head && head.classList.contains('new'), 'a block that is done stays the same element');
  const fig = box.childNodes.find(x => x.localName === 'figure'); g.set(text + ' More.'); check(box.childNodes.includes(fig), 'and stays while the text goes on');
  const p = box.lastChild; g.set(text + ' More and more.'); check(box.lastChild === p, 'the last block is changed in place, so its fade does not begin again');
  g.end(); check(html(box) === `<div>${go(text + ' More and more.', how)}</div>`, 'end() leaves no trace', html(box));
  g.set('other'); check(html(box).replace(' class="new"', '') === '<div><p>other</p></div>', 'another text replaces it', html(box));

  /* fast enough for ten times a second on a slow phone: a hundredth of a second here, with a wide margin for a busy test computer */
  const long = (text + '\n\n').repeat(120).slice(0, 20000), gb = new Growing(page.createElement('div'), how); gb.set(long.slice(0, -300));
  const t0 = performance.now(); for (let k = 300; k > 0; k -= 10) gb.set(long.slice(0, -k)); const each = (performance.now() - t0) / 30;
  check(each < 50, `20,000 characters, one step: ${each.toFixed(1)} ms`);

  console.log(fails ? `${fails} of ${n} checks failed` : `ok: ${n} checks, ${wrong} of them faults that today's md() still has; one step at 20,000 characters ${each.toFixed(1)} ms`);
  process.exitCode = fails ? 1 : 0;
})();
