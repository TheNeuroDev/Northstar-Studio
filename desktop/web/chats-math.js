// Northstar Chat: a formula written in TeX, as MathML, which the browser draws itself. Map: AGENTS.md "Code map".
// math(tex, block) gives one element. A command that isn't in the lists below, or a slip in the formula: the source as code, never a guess.
const NS = 'http://www.w3.org/1998/Math/MathML';
const DEEP = 60, LONG = 20000;   // groups inside groups, characters: beyond that it is no formula that anybody reads

const words = s => new Map(s.trim().split(/\s+/).map((w, i, a) => i % 2 ? null : [w, a[i + 1]]).filter(Boolean));
const LETTER = words(`alpha α beta β gamma γ delta δ epsilon ϵ varepsilon ε zeta ζ eta η theta θ vartheta ϑ iota ι kappa κ varkappa ϰ lambda λ mu μ nu ν xi ξ
  omicron ο pi π varpi ϖ rho ρ varrho ϱ sigma σ varsigma ς tau τ upsilon υ phi ϕ varphi φ chi χ psi ψ omega ω`);
const UPRIGHT = words(`Gamma Γ Delta Δ Theta Θ Lambda Λ Xi Ξ Pi Π Sigma Σ Upsilon Υ Phi Φ Psi Ψ Omega Ω infty ∞ partial ∂ nabla ∇ hbar ℏ ell ℓ Re ℜ Im ℑ aleph ℵ
  beth ℶ wp ℘ emptyset ∅ varnothing ∅ imath ı jmath ȷ angle ∠ measuredangle ∡ triangle △ square □ blacksquare ■ Box □ top ⊤ bot ⊥ degree ° checkmark ✓ complement ∁
  ldots … dots … dotsc … dotsb ⋯ cdots ⋯ dotsm ⋯ vdots ⋮ ddots ⋱ % % $ $ # # & & _ _ S § P ¶ pounds £ clubsuit ♣ diamondsuit ♢ heartsuit ♡ spadesuit ♠ flat ♭ natural ♮ sharp ♯`);
const SIGN = words(`times × div ÷ cdot ⋅ pm ± mp ∓ ast ∗ star ⋆ circ ∘ bullet ∙ oplus ⊕ ominus ⊖ otimes ⊗ oslash ⊘ odot ⊙ dagger † ddagger ‡ cap ∩ cup ∪ uplus ⊎
  sqcap ⊓ sqcup ⊔ vee ∨ lor ∨ wedge ∧ land ∧ setminus ∖ smallsetminus ∖ backslash ∖ wr ≀ amalg ⨿ ltimes ⋉ rtimes ⋊ bigtriangleup △ diamond ⋄ neg ¬ lnot ¬ prime ′
  leq ≤ le ≤ geq ≥ ge ≥ neq ≠ ne ≠ ll ≪ gg ≫ lll ⋘ ggg ⋙ leqslant ⩽ geqslant ⩾ approx ≈ approxeq ≊ equiv ≡ cong ≅ sim ∼ simeq ≃ propto ∝ doteq ≐ triangleq ≜ coloneqq ≔
  prec ≺ succ ≻ preceq ⪯ succeq ⪰ asymp ≍ lesssim ≲ gtrsim ≳ lt < gt > in ∈ notin ∉ ni ∋ subset ⊂ supset ⊃ subseteq ⊆ supseteq ⊇ subsetneq ⊊ supsetneq ⊋ nsubseteq ⊈
  sqsubseteq ⊑ sqsupseteq ⊒ mid ∣ nmid ∤ parallel ∥ nparallel ∦ perp ⟂ vdash ⊢ dashv ⊣ models ⊨ vDash ⊨ Vdash ⊩ bowtie ⋈ forall ∀ exists ∃ nexists ∄ therefore ∴ because ∵ colon :
  to → rightarrow → gets ← leftarrow ← leftrightarrow ↔ Rightarrow ⇒ Leftarrow ⇐ Leftrightarrow ⇔ iff ⟺ implies ⟹ impliedby ⟸ longrightarrow ⟶ longleftarrow ⟵
  longleftrightarrow ⟷ Longrightarrow ⟹ Longleftarrow ⟸ Longleftrightarrow ⟺ mapsto ↦ longmapsto ⟼ hookrightarrow ↪ hookleftarrow ↩ uparrow ↑ downarrow ↓ updownarrow ↕
  Uparrow ⇑ Downarrow ⇓ nearrow ↗ searrow ↘ swarrow ↙ nwarrow ↖ rightharpoonup ⇀ rightharpoondown ⇁ leftharpoonup ↼ leftharpoondown ↽ rightleftharpoons ⇌ leadsto ⇝
  rightrightarrows ⇉ twoheadrightarrow ↠ rightarrowtail ↣ nrightarrow ↛ nleftarrow ↚`);
const LARGE = words('sum ∑ prod ∏ coprod ∐ bigcup ⋃ bigcap ⋂ bigoplus ⨁ bigotimes ⨂ bigodot ⨀ bigvee ⋁ bigwedge ⋀ bigsqcup ⨆ biguplus ⨄ int ∫ iint ∬ iiint ∭ oint ∮ oiint ∯');
const OPEN = words('( ( [ [ { { lbrace { lbrack [ langle ⟨ lfloor ⌊ lceil ⌈ lvert | lVert ‖ lgroup ⟮');
const CLOSE = words(') ) ] ] } } rbrace } rbrack ] rangle ⟩ rfloor ⌋ rceil ⌉ rvert | rVert ‖ rgroup ⟯');
const BAR = words('| | vert | Vert ‖');
const FN = new Set('sin cos tan cot sec csc sinh cosh tanh coth arcsin arccos arctan log ln lg exp dim ker hom deg arg'.split(' '));
const LIM = new Map([...'lim max min sup inf det gcd Pr argmax argmin'.split(' ').map(w => [w, w]), ['limsup', 'lim sup'], ['liminf', 'lim inf']]);   // their bounds stand below
const SPACE = words(', .1667 : .2222 > .2222 ; .2778 thinspace .1667 enspace .5 quad 1 qquad 2');
const ACCENT = words('hat ^ widehat ^ bar ¯ overline ‾ vec → overrightarrow → overleftarrow ← dot ˙ ddot ¨ dddot ⃛ tilde ~ widetilde ~ check ˇ breve ˘ acute ´ grave ` mathring ˚ overbrace ⏞');
const BELOW = words('underline _ underbrace ⏟');
const FONT = words('mathbf bf textbf bf boldsymbol bi bm bi mathbb bb mathcal cal mathscr cal mathfrak frak mathsf sf mathtt tt mathrm rm mathit it mathnormal it');
const TEXT = words('text - textrm - textnormal - mbox - textup - textsf - textbf font-weight:bold textit font-style:italic emph font-style:italic texttt font-family:monospace');
// Where Unicode keeps A, a and 0 of each kind of letter, and the letters that it had before and keeps elsewhere.
const ABC = { bf: [0x1D400, 0x1D41A, 0x1D7CE], bi: [0x1D468, 0x1D482, 0x1D7CE], bb: [0x1D538, 0x1D552, 0x1D7D8], cal: [0x1D49C, 0x1D4B6], frak: [0x1D504, 0x1D51E], sf: [0x1D5A0, 0x1D5BA, 0x1D7E2], tt: [0x1D670, 0x1D68A, 0x1D7F6] };
const ELSEWHERE = { bb: 'CℂHℍNℕPℙQℚRℝZℤ', cal: 'BℬEℰFℱHℋIℐLℒMℳRℛeℯgℊoℴ', frak: 'CℭHℌIℑRℜZℨ' };
// Tables: what stands left and right of them, and how the columns line up ("rl": a sum of steps, right and left in turn).
const TABLE = new Map(Object.entries({ matrix: ['', '', 'c'], smallmatrix: ['', '', 'c'], pmatrix: ['(', ')', 'c'], bmatrix: ['[', ']', 'c'], Bmatrix: ['{', '}', 'c'], vmatrix: ['|', '|', 'c'], Vmatrix: ['‖', '‖', 'c'],
  cases: ['{', '', 'l'], dcases: ['{', '', 'l'], rcases: ['', '}', 'l'], aligned: ['', '', 'rl'], align: ['', '', 'rl'], split: ['', '', 'rl'], gathered: ['', '', 'c'], gather: ['', '', 'c'], equation: ['', '', 'rl'], array: ['', '', ''] }));

function make(tag, how, ...inside) {
  const n = document.createElementNS(NS, tag);
  for (const k in how) if (how[k] != null) n.setAttribute(k, how[k]);
  n.append(...inside); return n;
}
const one = l => l.length === 1 ? l[0] : make('mrow', null, ...l);
const mo = (c, how) => make('mo', how, c);
const mi = c => make('mi', [...c].length === 1 ? { mathvariant: 'normal' } : null, c);   // a single letter would lean
const gap = w => make('mspace', { width: w + 'em' });
const wall = (c, form) => mo(c, { form, stretchy: 'true', symmetric: 'true' });          // a bracket as high as what it holds
const fail = why => { throw new Error(why); };
function letter(c, font) {
  const a = ABC[font], x = c.codePointAt(0);
  if (!a) return c;
  const away = (ELSEWHERE[font] || '').indexOf(c);
  if (away >= 0 && x < 128) return ELSEWHERE[font][away + 1];
  const from = /[A-Z]/.test(c) ? [a[0], 65] : /[a-z]/.test(c) ? [a[1], 97] : /\d/.test(c) ? [a[2], 48]
    : font[0] !== 'b' || font === 'bb' ? [] : x >= 0x391 && x <= 0x3A9 ? [0x1D6A8, 0x391] : x >= 0x3B1 && x <= 0x3C9 ? [font === 'bi' ? 0x1D736 : 0x1D6C2, 0x3B1] : [];
  return from[0] ? String.fromCodePoint(from[0] + x - from[1]) : c;
}

// One formula, read from left to right. An atom is { n: its element, k: 'op' | 'open' | '', fn: a function's name, lim: bounds below and above }.
function read(s, deep, block) {
  let i = 0, font = '';
  const at = re => { re.lastIndex = i; const m = re.exec(s); if (m) i += m[0].length; return m; };
  const peek = () => { at(/\s+/y); const from = i, m = at(/\\(?:[a-zA-Z]+|[^]?)|[^]/uy); i = from; return m ? m[0] : ''; };
  const take = () => { const t = peek(); i += t.length; return t; };
  const need = t => { if (take() !== t) fail('no ' + t); };
  const has = t => peek() === t && !!take();
  // {…} as it stands there, for words and names
  function raw() {
    need('{');
    for (let from = i, d = 1; i < s.length; i++) {
      if (s[i] === '\\') i++;
      else if (s[i] === '{') d++;
      else if (s[i] === '}' && !--d) return s.slice(from, i++);
    }
    fail('no }');
  }
  function row(ends) {
    const out = []; let k = 'open', bars = 0;
    if (++deep > DEEP) fail('too deep');
    for (let t; (t = peek()) && !ends.includes(t);) {
      if (t === '\\displaystyle' || t === '\\textstyle') { take(); out.push(make('mstyle', { displaystyle: String(t === '\\displaystyle'), scriptlevel: '0' }, ...row(ends))); break; }
      if (t === '\\!' || t === '\\nonumber' || t === '\\notag') { take(); continue; }
      let a;
      if (BAR.has(t.replace('\\', '')) || t === '\\|') { take(); const first = bars++ % 2 === 0; a = scripts({ n: mo(t === '\\|' ? '‖' : BAR.get(t.replace('\\', '')), { form: first ? 'prefix' : 'postfix', stretchy: 'false' }), k: first ? 'open' : '' }); }
      else a = scripts(atom());
      if (/^[-+]$|^\\(pm|mp)$/.test(t) && k) a.n.setAttribute('form', 'prefix');   // a = -b: a sign, not a subtraction
      if (a.fn && !k) out.push(gap('.1667'));
      out.push(a.n); k = a.k;
      if (a.fn && !/^(|[()[\]},|&/^_]|\\(left|right|middle|end|[bB]igg?[lrm]?|q?quad|[\\,;:!> ]))$/.test(peek())) out.push(gap('.1667'));
    }
    deep--; return out;
  }
  // An argument: {…} or the next single thing (\frac12)
  function arg() {
    const t = peek();
    if (/^[0-9A-Za-z]$/.test(t)) { take(); return leaf(t); }
    if (!t || /^[}&^_]$/.test(t)) fail('nothing there');
    return atom().n;
  }
  const leaf = t => /\d/.test(t) ? make('mn', null, letter(t, font)) : font === 'rm' ? mi(t) : make('mi', null, letter(t, font));
  function scripts(a) {
    let up = null, down = null, primes = '', lim = a.lim;
    for (;;) {
      const t = peek();
      if (t === '^') { if (up) fail('two powers'); take(); up = arg(); }
      else if (t === '_') { if (down) fail('two indices'); take(); down = arg(); }
      else if (t === "'") { if (up) fail('a prime after a power'); take(); primes += '′'; }
      else if (t === '\\limits') { take(); lim = true; if (a.n.localName === 'mo') a.n.setAttribute('movablelimits', 'false'); }
      else if (t === '\\nolimits') { take(); lim = false; }
      else break;
    }
    if (primes) up = up ? make('mrow', null, mo(primes), up) : mo(primes);
    if (!up && !down) return a;
    const tag = lim ? (up && down ? 'munderover' : up ? 'mover' : 'munder') : up && down ? 'msubsup' : up ? 'msup' : 'msub';
    return { ...a, n: make(tag, null, a.n, ...[down, up].filter(Boolean)) };
  }
  // A bracket after \left, \right, \middle, \big
  function bracket() {
    const t = take(), w = t.length > 1 ? t.slice(1) : t;
    if (t === '.') return '';
    if (t === '<' || t === '>') return t === '<' ? '⟨' : '⟩';
    if (t === '/' || t === '\\backslash') return t === '/' ? '/' : '\\';
    if (t === '\\|') return '‖';
    if (/^\\?[()[\]]$/.test(t) && t.length > 1 || t === '{' || t === '}') fail('no bracket');
    return OPEN.get(w) || CLOSE.get(w) || BAR.get(w) || (/arrow$/.test(w) && SIGN.get(w)) || fail('no bracket');
  }
  // Rows and cells, up to one of `ends`. A line (\hline) is drawn on the row below it, the last one under the table.
  function cells(ends) {
    const rows = []; let line = false;
    for (;;) {
      while (has('\\hline')) line = true;
      const r = { c: [], line }; rows.push(r); line = false;
      do r.c.push(row(['&', '\\\\', '\\cr', ...ends])); while (has('&'));
      if (!has('\\\\') && !has('\\cr')) break;
      at(/\s*\[\s*-?[\d.]+\s*[a-z]{2}\s*\]/y);   // \\[4pt]
    }
    const end = rows.at(-1);
    if (rows.length > 1 && end.c.length === 1 && !end.c[0].length) { rows.pop(); if (end.line) rows.at(-1).under = true; }
    return rows;
  }
  function table(rows, cols) {
    const bars = [], side = []; for (const c of cols) c === '|' ? bars[side.length] = true : /[lcr]/.test(c) ? side.push(c) : c.trim() && fail('columns');
    const how = (r, x) => {
      const steps = cols === 'rl', c = steps ? cols[x % 2] : side.length === 1 ? side[0] : side[x] || 'c';
      return [c !== 'c' && `text-align:${c === 'l' ? 'left' : 'right'}`, steps && `padding-${x % 2 ? 'left' : 'right'}:0`, bars[x] && 'border-left:1px solid', bars[x + 1] && x === r.c.length - 1 && 'border-right:1px solid',
        r.line && 'border-top:1px solid', r.under && 'border-bottom:1px solid'].filter(Boolean).join(';') || null;
    };
    return make('mtable', cols === 'rl' ? { displaystyle: 'true' } : null, ...rows.map(r => make('mtr', null, ...r.c.map((c, x) => make('mtd', { style: how(r, x) }, ...c)))));
  }
  function atom() {
    const from = i, t = take();
    if (++deep > DEEP) fail('too deep');
    const a = t[0] === '\\' ? command(t.slice(1)) : sign(t, from);
    deep--; return a.nodeType ? { n: a, k: '' } : a;
  }
  function sign(t, from) {
    if (t === '{') { const l = row(['}']); need('}'); return one(l); }
    if (/^[\^_']$/.test(t)) { i = from; return make('mrow'); }   // a power of nothing: {}^2
    if (/\d/.test(t) && t < '\x7f') { i -= 1; return make('mn', null, [...at(/\d+(?:,\d{3}(?!\d))*(?:\.\d+)?/y)[0]].map(c => letter(c, font)).join('')); }
    if (/[A-Za-z]/.test(t)) return font === 'rm' ? mi(t + at(/[A-Za-z]*/y)[0]) : leaf(t);
    if (OPEN.has(t)) return { n: mo(t, { form: 'prefix', stretchy: 'false' }), k: 'open' };
    if (CLOSE.has(t) && t !== '}') return { n: mo(t, { form: 'postfix', stretchy: 'false' }), k: '' };
    if (t === '~') return gap('.25');
    if (/^[-+*=<>/:,;]$/.test(t)) return { n: mo(t === '-' ? '−' : t === '*' ? '∗' : t), k: 'op' };
    if (t === '!') return mo(t, { form: 'postfix' });
    if (/^[.?%@"]$/.test(t) || /\p{L}/u.test(t)) return mi(t);
    if (t < '\x7f') fail(t);   // } & # $ ` and control characters
    return /[\p{S}\p{P}]/u.test(t) ? { n: mo(t), k: /[\p{Sm}]/u.test(t) ? 'op' : '' } : make('mtext', null, t);
  }
  function command(w) {
    let g;
    if ((g = LETTER.get(w))) return make('mi', null, letter(g, font));
    if ((g = UPRIGHT.get(w))) return mi(letter(g, font));
    if ((g = SIGN.get(w))) return { n: mo(g), k: 'op' };
    if ((g = LARGE.get(w))) return { n: mo(g), k: 'op', lim: !/int$/.test(w) };
    if (FN.has(w)) return { n: mi(w), k: '', fn: true };
    if ((g = LIM.get(w))) return { n: mo(g, { movablelimits: 'true', lspace: '0', rspace: '0', form: 'prefix' }), k: '', fn: true, lim: true };
    if (w === '{' || (w.length > 1 && OPEN.has(w))) return { n: mo(OPEN.get(w), { form: 'prefix', stretchy: 'false' }), k: 'open' };
    if (w === '}' || (w.length > 1 && CLOSE.has(w))) return { n: mo(CLOSE.get(w), { form: 'postfix', stretchy: 'false' }), k: '' };
    if ((g = SPACE.get(w))) return gap(g);
    if (/^\s$/.test(w)) return gap('.25');
    if ((g = ACCENT.get(w))) return { n: make('mover', { accent: 'true' }, arg(), mo(g, { stretchy: String(/^(wide|over)/.test(w)) })), k: '', lim: w === 'overbrace' };
    if ((g = BELOW.get(w))) return { n: make('munder', { accentunder: 'true' }, arg(), mo(g, { stretchy: 'true' })), k: '', lim: w === 'underbrace' };
    if (TEXT.has(w)) return said(raw(), TEXT.get(w));
    if ((g = FONT.get(w))) { const was = font; font = g; const n = arg(); font = was; return n; }
    if (/^[bB]igg?[lrm]?$/.test(w)) {
      const size = (w[0] === 'B' ? 1.8 : 1.2) * (/gg/.test(w) ? 1.5 : 1) + 'em', c = bracket();
      return { n: mo(c, { stretchy: 'true', symmetric: 'true', minsize: size, maxsize: size, form: /l$/.test(w) ? 'prefix' : /r$/.test(w) ? 'postfix' : null }), k: /l$/.test(w) ? 'open' : '' };
    }
    switch (w) {
      case 'frac': case 'cfrac': return make('mfrac', null, arg(), arg());
      case 'dfrac': case 'tfrac': return make('mstyle', { displaystyle: String(w === 'dfrac'), scriptlevel: '0' }, make('mfrac', null, arg(), arg()));
      case 'binom': case 'dbinom': case 'tbinom': return make('mrow', null, wall('(', 'prefix'), make('mfrac', { linethickness: '0' }, arg(), arg()), wall(')', 'postfix'));
      case 'sqrt': {
        if (!has('[')) return make('msqrt', null, arg());
        const n = one(row([']'])); need(']'); return make('mroot', null, arg(), n);
      }
      case 'left': {
        const l = [], put = form => { const c = bracket(); if (c) l.push(wall(c, form)); };
        put('prefix');
        for (;;) { l.push(...row(['\\right', '\\middle'])); if (!has('\\middle')) break; put('infix'); }
        need('\\right'); put('postfix'); return make('mrow', null, ...l);
      }
      case 'begin': {
        const name = raw(), how = TABLE.get(name.replace(/\*$/, '')) || fail(name), cols = name === 'array' ? raw() : how[2];
        const n = table(cells(['\\end']), cols); need('\\end'); if (raw() !== name) fail('another end');
        if (!how[0] && !how[1]) return n;
        return make('mrow', null, ...(how[0] ? [wall(how[0], 'prefix')] : []), n, ...(how[1] ? [wall(how[1], 'postfix')] : []));
      }
      case 'substack': { need('{'); const n = table(cells(['}']), 'c'); need('}'); return n; }
      case 'operatorname': { const lim = has('*'), n = raw().replace(/\\[,;: ]/g, ' ').trim(); if (!n || /[\\{}$]/.test(n)) fail('a name'); return { n: mi(n), k: '', fn: true, lim }; }
      case 'overset': case 'stackrel': { const a = arg(), n = arg(); return { n: make('mover', null, n, a), k: 'op' }; }
      case 'underset': { const a = arg(), n = arg(); return { n: make('munder', null, n, a), k: 'op' }; }
      case 'xrightarrow': case 'xleftarrow': {
        const below = has('[') ? one(row([']'])) : null; if (below) need(']');
        const to = mo(w === 'xrightarrow' ? '→' : '←', { stretchy: 'true' });
        return { n: below ? make('munderover', null, to, below, arg()) : make('mover', null, to, arg()), k: 'op' };
      }
      case 'not': { const a = atom(); if (a.k !== 'op' || a.n.localName !== 'mo') fail('not what'); return { n: mo((a.n.textContent + '\u0338').normalize('NFC')), k: 'op' }; }
      case 'bmod': case 'mod': return { n: mo('mod', { lspace: '.2222em', rspace: '.2222em' }), k: 'op' };
      case 'pmod': return make('mrow', null, gap('1'), mo('(', { stretchy: 'false' }), mi('mod'), gap('.3333'), arg(), mo(')', { stretchy: 'false' }));
      case 'boxed': return make('mrow', { style: 'border:1px solid;padding:.2em .35em' }, arg());
      case 'tag': return make('mrow', null, gap('2'), said('(' + raw() + ')', '-'));
      case 'hspace': { const m = /^\s*(-?[\d.]+)\s*em\s*$/.exec(raw()); return m && m[1] >= 0 ? gap(m[1]) : fail('width'); }
      default: return fail('\\' + w);
    }
  }
  // Words inside a formula, and a formula inside those words: \text{if $x$ is odd}
  function said(t, style) {
    const parts = t.split(/(?<!\\)\$/); if (parts.length % 2 === 0) fail('half a formula');
    const l = parts.map((p, x) => {
      if (x % 2) return one(read(p, deep + 1).body);
      if (/\\(?![%_&#${} ])/.test(p)) fail('a command in words');
      return make('mtext', style === '-' ? null : { style }, p.replace(/\\(.)|[{}]/g, '$1').replace(/[\s~]+/g, '\u00a0'));
    });
    return one(l.filter(n => n.localName !== 'mtext' || n.textContent || l.length === 1));
  }
  const rows = cells([]); if (peek()) fail(peek());
  return { body: rows.length === 1 && rows[0].c.length === 1 ? rows[0].c[0] : [table(rows, block ? 'rl' : 'c')] };
}

export function math(tex, block = false) {
  const s = String(tex);
  try {
    if (!s.trim() || s.length > LONG) fail('no formula');
    // The source goes along as MathML keeps it: not shown, but there for copying and reading aloud.
    return make('math', block ? { display: 'block' } : null, make('semantics', null, make('mrow', null, ...read(s, 0, block).body), make('annotation', { encoding: 'application/x-tex' }, s)));
  } catch {
    const n = document.createElement('code'); n.className = 'tex'; n.textContent = s; return n;
  }
}
