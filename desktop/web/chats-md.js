// Northstar Chat: an answer's Markdown as page elements. Map: AGENTS.md "Code map".
// Everything a model or a web page wrote goes in as text (createTextNode, setAttribute), never as HTML, and a link is http, https or mailto or it stays text.
// CommonMark's rules, except where chats are better off without: every line end is a line break, an indented line is no code, `---` under
// a line is a rule and no heading, a picture is a link (nothing is loaded from the web), and a list forgives sloppy indents.
import { math } from './chats-math.js';

const DEEP = 16;   // lists in lists, quotes in quotes, marks in marks: what is deeper stays text
const FENCE = /^(`{3,}|~{3,})([^`]*)$/, INNER_FENCE = /^[ \t]*(?:(?:[-*+]|\d{1,9}[.)])[ \t]+)*(`{3,}|~{3,})[^`]*$/;
const RULE = /^([-*_])([ \t]*\1){2,}[ \t]*$/;
const HEAD = /^(#{1,6})[ \t]+(?=\S)/;
const ITEM = /^[ \t]*(?:([-*+])|(\d{1,9})([.)]))(?=[ \t]|$)/;
const TASK = /^\[([ xX])\][ \t\n]+(?=\S)/;

function make(tag, how, ...inside) {
  const n = document.createElement(tag);
  for (const k in how) if (how[k] != null) n.setAttribute(k, how[k]);
  n.append(...inside); return n;
}
const blank = l => !l.trim();
function indent(l) { let w = 0; for (const c of l) { if (c === ' ') w++; else if (c === '\t') w += 4 - w % 4; else break; } return w; }
function cut(l, w) {   // without the first w columns of its indent
  let at = 0, i = 0;
  for (; at < w && (l[i] === ' ' || l[i] === '\t'); i++) at += l[i] === '\t' ? 4 - at % 4 : 1;
  return ' '.repeat(Math.max(0, at - w)) + l.slice(i);
}

/* ---------------- blocks: which lines belong together ---------------- */
const closes = (l, mark) => { const t = l.trim(); return t.length >= mark.length && t[0] === mark[0] && (mark[0] === '`' ? /^`+$/ : /^~+$/).test(t); };
function item(l) {
  const m = ITEM.exec(l); if (!m || RULE.test(l.trim())) return null;
  const rest = l.slice(m[0].length), w = indent(rest), at = indent(l), wide = m[0].trimStart().length, pad = blank(rest) || w > 4 ? 1 : w;
  return { at, off: at + wide + pad, kind: m[1] || m[3], num: m[2], text: cut(rest, pad), empty: blank(rest) };
}
const isTable = (lines, i) => {
  const next = (lines[i + 1] || '').trim(); if (!lines[i].includes('|') || !next.includes('-') || !/^[|:\- \t]+$/.test(next)) return false;
  const c = cells(next); return c.every(x => /^:?-+:?$/.test(x)) && (next.includes('|') || cells(lines[i]).length === 1);
};
// $$ … $$ or \[ … \] that begins this line: the line after it, the formula, and what follows it on its last line. No blank line in it.
function formula(lines, i) {
  const t = lines[i].trimStart(), open = t.slice(0, 2), mark = open === '$$' ? '$$' : open === '\\[' ? '\\]' : ''; if (!mark) return null;
  const none = lines.none ||= {}, whole = t.trim() === open; if (i < none[mark] && !(whole && none[mark] === lines.length)) return null;   // looked for already
  let tex = '', j = i;
  for (let l = t.slice(2); j < lines.length && (j === i || !blank(lines[j])); l = lines[++j]) {
    const end = seek(l, mark, 0);
    if (end >= 0) { tex += l.slice(0, end); return tex.trim() ? { to: j + 1, tex: tex.trim(), tail: l.slice(end + 2).trim() } : null; }
    tex += l + '\n';
    if (j === lines.length - 1 && whole && tex.trim()) return { to: j + 1, tex: tex.trim(), tail: '', open: true };   // still being written
  }
  none[mark] = j; return null;
}
const seek = (s, mark, from) => { for (let j = from; j < s.length; j += s[j] === '\\' ? 2 : 1) if (s.startsWith(mark, j)) return j; return -1; };
// What begins at line i, or null for plain text. `inside`: right after a line of text, where "1986. A good year" is no list.
function begins(lines, i, deep, inside) {
  const l = lines[i], t = l.trim();
  if (FENCE.test(t)) return 'code';
  if (HEAD.test(t)) return 'head';
  if (RULE.test(t)) return 'rule';
  if (t[0] === '>' && deep < DEEP) return 'quote';
  const it = deep < DEEP && item(l); if (it && !(inside && (it.empty || (it.num && +it.num !== 1)))) return 'list';
  return isTable(lines, i) ? 'table' : formula(lines, i)?.tail.length < 2 ? 'math' : null;
}
function listEnd(lines, i, b) {
  let it = item(lines[i]), code = INNER_FENCE.exec(it.text)?.[1] || '', cur = [it.text];
  const { kind } = it; Object.assign(b, { num: it.num, items: [cur], loose: false });
  for (i++; i < lines.length; i++) {
    let j = i; while (j < lines.length && blank(lines[j])) j++;
    if (j === lines.length && !code) return i;
    const gap = j - i; i = Math.min(j, lines.length - 1);
    const l = lines[i], w = indent(l), next = !code && item(l), same = next && next.kind === kind;
    if (code || w >= it.off || (w >= it.at + 2 && !same) || (!gap && w && !begins(lines, i, 0, false))) {
      for (let k = 0; k < gap; k++) cur.push('');
      if (j === lines.length) return j;
      const x = cut(l, it.off); cur.push(x);
      code = code ? (closes(x, code) ? '' : code) : INNER_FENCE.exec(x)?.[1] || '';
    } else if (same) { it = next; b.items.push(cur = [it.text]); code = INNER_FENCE.exec(it.text)?.[1] || ''; if (gap) b.loose = true; }
    else return i - gap;
  }
  return i;
}
function split(lines, deep) {
  const out = []; let gap = false;
  for (let i = 0; i < lines.length;) {
    if (blank(lines[i])) { i++; gap = true; continue; }
    const from = i, b = { kind: begins(lines, i, deep, false) || 'text', gap }; gap = false;
    if (b.kind === 'code') {
      const m = FENCE.exec(lines[i].trim()), w = indent(lines[i]); b.name = m[2].trim(); b.body = [];
      while (++i < lines.length && !closes(lines[i], m[1])) b.body.push(cut(lines[i], w));
      i++;
    } else if (b.kind === 'head' || b.kind === 'rule') { b.text = lines[i++].trim(); }
    else if (b.kind === 'quote') { b.body = []; while (i < lines.length && lines[i].trimStart()[0] === '>') b.body.push(lines[i++].trimStart().replace(/^> ?/, '')); }
    else if (b.kind === 'list') { i = listEnd(lines, i, b); }
    else if (b.kind === 'table') {
      b.head = cells(lines[i]); b.how = cells(lines[i + 1]); b.rows = []; i += 2;
      while (i < lines.length && lines[i].includes('|') && [null, 'table'].includes(begins(lines, i, deep, false))) b.rows.push(cells(lines[i++]));
    } else if (b.kind === 'math') { Object.assign(b, formula(lines, i)); i = b.to; }
    else {
      const t = [];
      do { const f = formula(lines, i), to = f ? f.to : i + 1; while (i < to) t.push(lines[i++].trimStart()); } while (i < lines.length && !blank(lines[i]) && !begins(lines, i, deep, true));
      b.text = t.join('\n').trimEnd();
    }
    i = Math.max(i, from + 1);   // whatever happens: on to the next line, so this always ends
    b.src = [b.kind, ...lines.slice(from, i)].join('\n'); out.push(b);
  }
  return out;
}
// A table row's cells. \| is a | in a cell, and a | inside code or a formula divides nothing.
function cells(l) {
  l = l.trim(); const out = []; let c = '', last = false;
  for (let i = l[0] === '|' ? 1 : 0; i < l.length;) {
    last = false; let end = 0;
    if (l[i] === '\\') { c += l[i + 1] === '|' ? '|' : l.slice(i, i + 2); i += 2; continue; }
    if (l[i] === '|') { out.push(c.trim()); c = ''; last = true; i++; continue; }
    if (l[i] === '`') end = codeEnd(l, i);
    else if (l[i] === '$') { const e = moneyless(l, i); if (e && !/\w/.test(l[e] || '') && l.slice(i, e).split('|').length % 2) end = e; }
    if (!end) end = i + (l[i] === '`' ? run(l, i) : 1);
    c += l.slice(i, end).replace(/\\\|/g, '|'); i = end;
  }
  if (!last) out.push(c.trim());
  return out;
}

/* ---------------- inside a line: code, formulas, links, bold … ---------------- */
const run = (s, i) => { let n = 1; while (s[i + n] === s[i]) n++; return n; };
// Where the code that begins at i ends, or 0.
function codeEnd(s, i) {
  const n = run(s, i);
  for (let j = i + n; (j = s.indexOf('`', j)) >= 0;) { const m = run(s, j); j += m; if (m === n) return j; }
  return 0;
}
// Where the formula $…$ ends, or 0 when it is money, a variable of a shell, or nothing.
function moneyless(s, i) {
  if (!s[i + 1] || /[\s$]/.test(s[i + 1])) return 0;
  let j = i + 1; while (j < s.length && s[j] !== '$' && s[j] !== '\n') j += s[j] === '\\' ? 2 : 1;
  if (s[j] !== '$' || /\s/.test(s[j - 1]) || /\d/.test(s[j + 1] || '')) return 0;
  const t = s.slice(i + 1, j);
  if (/^\d/.test(t) && /(^|[^A-Za-z\\])[A-Za-z]{2,}|[*_([/–-]$/.test(t.replace(/\\[A-Za-z]+(\{[^{}]*\})?/g, ''))) return 0;   // $5, or 6$ more
  return /^[A-Za-z_]{2,}/.test(t) && /\w/.test(s[j + 1] || '') ? 0 : j + 1;                                       // $HOME/$USER
}
const PUNCT = /[!-/:-@[-`{-~]/;
const bare = s => s.replace(/\\([!-/:-@[-`{-~])/g, '$1');
function address(u) { if (!/^(https?:\/\/|mailto:)[^\s]/i.test(u)) return null; try { new URL(u); return u; } catch { return null; } }
// (address "title") from i on
const TITLE = /[ \t\n]+(?:"((?:[^"\\]|\\[^])*)"|'((?:[^'\\]|\\[^])*)'|\(((?:[^()\\]|\\[^])*)\))/y, SPACES = /[ \t\n]*/y, SCHEME = /<?(?:https?:|mailto:)/iy;
function target(s, i) {
  const skip = () => { SPACES.lastIndex = i; i += SPACES.exec(s)[0].length; };
  skip(); if (!at(SCHEME, s, i)) return null;
  let to = '';
  if (s[i] === '<') { const e = s.indexOf('>', i); if (e < 0 || e - i > 2000) return null; to = s.slice(i + 1, e); i = e + 1; }
  else {
    const from = i; let deep = 0;
    for (; i < s.length && i - from < 2000 && !/\s/.test(s[i]); i++) { if (s[i] === '\\' && PUNCT.test(s[i + 1] || '')) i++; else if (s[i] === '(') deep++; else if (s[i] === ')' && --deep < 0) break; }
    to = s.slice(from, i);
  }
  const href = address(bare(to)); if (!href) return null;
  TITLE.lastIndex = i; const m = TITLE.exec(s); if (m) i += m[0].length;
  skip(); return s[i] === ')' ? { href, title: m ? bare(m[1] ?? m[2] ?? m[3]) : null, end: i + 1 } : null;
}
// A plain address from i on: up to a space or a bracket that closes something around it, without the full stop after it.
function plainEnd(s, i) {
  let j = i, round = 0, square = 0;
  for (; j < s.length && !/[\s<>"`\u3000-\u303f\uff00-\uffef\u2018-\u201f«»]/.test(s[j]); j++) {
    if (s[j] === '\\' && PUNCT.test(s[j + 1] || '')) j++;
    else if (s[j] === '(') round++; else if (s[j] === '[') square++;
    else if ((s[j] === ')' && --round < 0) || (s[j] === ']' && --square < 0)) break;
  }
  while (j > i && /[.,;:!?'*_~\\]/.test(s[j - 1])) j--;
  return j;
}
const WAKE = /[\\`*_~[\]!<$\n]|https?:\/\//gi, CITE = /\[(\d{1,3}(?:[ \t]*,[ \t]*\d{1,3})*)\](?!\()/y, BR = /<br[ \t]*\/?>/iy, ANGLE = /<((?:https?:\/\/|mailto:)[^\s<>]+)>/iy;
const EDGE = /[\s\p{P}\p{S}\p{sc=Han}\p{sc=Hira}\p{sc=Kana}\p{sc=Hang}]/u;   // Chinese, Japanese and Korean put no spaces around bold words
const punct = c => /[\p{P}\p{S}]/u.test(c), at = (re, s, i) => { re.lastIndex = i; return re.exec(s); };

// The pieces of a text: strings, elements, { mark, n, … } for * _ ~~, { href, kids } for links, { cite } for numbered sources.
function pieces(s, how) {
  const out = [], waiting = [], none = {}; let i = 0, text = '';
  const put = p => { if (text) { out.push(text); text = ''; } out.push(p); };
  // none: what was looked for in this text and isn't there, so nothing is searched for twice
  const until = (mark, from) => { if (none[mark]) return -1; const e = seek(s, mark, from); if (e < 0) none[mark] = true; return e; };
  const lineEnd = () => { text = text.trimEnd(); put(make('br')); while (s[i] === ' ' || s[i] === '\t') i++; };
  while (i < s.length) {
    const m = at(WAKE, s, i); if (!m) { text += s.slice(i); break; }
    text += s.slice(i, m.index); i = m.index;
    const c = s[i], next = s[i + 1] || '';
    let end = 0, x;
    if (c === '\\') {
      if (next === '\n') { i += 2; lineEnd(); }
      else if ((next === '(' || next === '[') && (end = until(next === '(' ? '\\)' : '\\]', i + 2)) > 0 && !blank(s.slice(i + 2, end))) { put(math(s.slice(i + 2, end).trim(), next === '[')); i = end + 2; }
      else if (PUNCT.test(next)) { text += next; i += 2; } else { text += c; i++; }
    } else if (c === '\n') { i++; lineEnd(); }
    else if (c === '`') {
      const n = run(s, i); end = codeEnd(s, i);
      if (end) { let t = s.slice(i + n, end - n).replace(/\n/g, ' '); if (t[0] === ' ' && t.at(-1) === ' ' && !blank(t)) t = t.slice(1, -1); put(make('code', null, t)); i = end; } else { text += s.slice(i, i + n); i += n; }
    } else if (c === '$') {
      if (next === '$') { end = until('$$', i + 2); if (end > 0 && !blank(s.slice(i + 2, end))) { put(math(s.slice(i + 2, end).trim(), true)); i = end + 2; } else { text += '$$'; i += 2; } }
      else if ((end = moneyless(s, i))) { put(math(s.slice(i + 1, end - 1), false)); i = end; } else { text += c; i++; }
    } else if (c === '*' || c === '_' || c === '~') {
      const n = run(s, i), before = s.slice(/[\udc00-\udfff]/.test(s[i - 1]) ? i - 2 : i - 1, i) || ' ', after = String.fromCodePoint(s.codePointAt(i + n) ?? 32);
      i += n;
      if (c === '~' && n !== 2) { text += c.repeat(n); continue; }
      const left = !/\s/.test(after) && (!punct(after) || EDGE.test(before)), right = !/\s/.test(before) && (!punct(before) || EDGE.test(after));
      const sum = c === '*' && n === 1 && /\w/.test(before) && /\w/.test(after) && (/\d/.test(before) || /\d/.test(after));   // 2*3*4
      const bold = c === '*' && n === 2 && !/\s/.test(before + after), name = c === '_' && n === 2 && /^(\(|\.\w)/.test(s.slice(i, i + 2));   // **Note:**so is bold to everyone but CommonMark; __init__.py is a name
      put({ mark: c, n, was: n, open: !sum && (left || (bold && /[(\["'“‘]/.test(after))) && (c !== '_' || !right || punct(before)),
        close: !sum && !name && (right || (bold && /[:.,;!?%)\]"'”’]/.test(before))) && (c !== '_' || !left || punct(after)), ends: 0, starts: [] });
    } else if (c === '!') { if (next === '[') { put({ text: '![' }); waiting.push({ at: out.length - 1, picture: true, live: true }); i += 2; } else { text += c; i++; } }
    else if (c === '[') {
      if ((x = at(CITE, s, i)) && x[1].split(',').some(n => how.sources[n - 1])) {
        for (const n of x[1].split(',')) { if (how.sources[n - 1]) put({ cite: +n }); else text += `[${n.trim()}]`; }
        i += x[0].length;
      } else { put({ text: '[' }); waiting.push({ at: out.length - 1, live: true }); i++; }
    } else if (c === ']') {
      const b = waiting.pop(), to = b && b.live && next === '(' && target(s, i + 2); i++;
      if (!to) { text += c; continue; }
      if (text) { out.push(text); text = ''; }
      const kids = out.splice(b.at + 1); out.pop(); pairs(kids);
      put({ href: to.href, title: to.title, kids: flat(kids) }); i = to.end;
      if (!b.picture) for (let k = waiting.length - 1; k >= 0 && (waiting[k].live || waiting[k].picture); k--) if (!waiting[k].picture) waiting[k].live = false;   // no link in a link
    } else if (c === '<') {
      if (how.cell && (x = at(BR, s, i))) { put(make('br')); i += x[0].length; }
      else if ((x = at(ANGLE, s, i)) && address(x[1])) { put({ href: x[1], kids: [x[1]] }); i += x[0].length; }
      else { text += c; i++; }
    } else {
      end = /\w/.test(s[i - 1] || '') ? 0 : plainEnd(s, i); const u = bare(s.slice(i, end || i));
      if (/^https?:\/\/[^/?#]/i.test(u) && address(u)) { put({ href: u, kids: [u] }); i = end; } else { text += m[0]; i += m[0].length; }
    }
  }
  if (text) out.push(text);
  pairs(out); return out;
}
// A link holds no other link and no button.
const flat = kids => kids.flatMap(k => k.href ? k.kids : k.cite ? [`[${k.cite}]`] : [k]);
// Which * and _ belong together (CommonMark's "process emphasis"). low: below this, a mark of the same sort was looked for in vain.
function pairs(list) {
  const open = [], low = {};
  for (const d of list) {
    if (!d.mark || d.done) continue;
    d.done = true;
    while (d.close && d.n) {
      const sort = d.mark + d.open + d.was % 3; let k = open.length - 1;
      const fits = o => o.mark === d.mark && !((o.close || d.open) && d.was % 3 && (o.was + d.was) % 3 === 0);
      while (k >= (low[sort] || 0) && !fits(open[k])) k--;
      if (k < (low[sort] || 0)) { low[sort] = open.length; break; }
      const o = open[k], n = o.n > 1 && d.n > 1 ? 2 : 1;
      o.n -= n; d.n -= n; o.starts.unshift(d.mark === '~' ? 'del' : n > 1 ? 'strong' : 'em'); d.ends++;
      open.length = o.n ? k + 1 : k;
      for (const s in low) low[s] = Math.min(low[s], open.length);
    }
    if (d.open && d.n) open.push(d);
  }
}
function write(box, list, how) {
  const stack = [box]; let text = '';
  const top = () => stack[stack.length - 1], flush = () => { if (text) { top().append(text); text = ''; } };
  for (const p of list) {
    if (typeof p === 'string') { text += p; continue; }
    if (p.nodeType) { flush(); top().append(p); continue; }
    if (p.text) { text += p.text; continue; }
    if (p.mark) {
      for (let k = 0; k < p.ends; k++) { flush(); stack.pop(); }
      text += p.mark.repeat(p.n);
      for (const tag of p.starts) { flush(); if (stack.length > DEEP) stack.push(top()); else { const n = make(tag); top().append(n); stack.push(n); } }
      continue;
    }
    flush();
    if (p.cite) { const t = how.sources[p.cite - 1].title; top().append(make('button', { type: 'button', class: 'cite', 'data-i': p.cite, 'aria-label': `Source ${p.cite}${t ? ': ' + t : ''}` }, String(p.cite))); }
    else { const a = make('a', { href: p.href, target: '_blank', rel: 'noopener noreferrer', title: p.title || null }); write(a, p.kids, how); if (!a.textContent.trim()) a.append(p.href); top().append(a); }
  }
  flush(); return box;
}
const inline = (box, text, how) => write(box, pieces(text, how), how);

/* ---------------- each block's element ---------------- */
function draw(b, how, deep) {
  switch (b.kind) {
    case 'code': return make('figure', { class: 'code' }, make('figcaption', { class: 'code-head' }, make('span', null, b.name || 'text'), make('button', { type: 'button', 'data-copy': '' }, 'Copy')), make('pre', null, make('code', null, b.body.join('\n'))));
    case 'head': {
      const n = HEAD.exec(b.text)[1].length; let t = b.text.slice(n).trim(), e = t.length;
      while (t[e - 1] === '#') e--;                                      // ## Title ##
      if (e < t.length && /[ \t]/.test(t[e - 1] || '')) t = t.slice(0, e).trimEnd();
      return inline(make('h' + Math.min(4, n)), t, how);                 // h4 at most, as the page's styles have it
    }
    case 'rule': return make('hr');
    case 'quote': { const n = make('blockquote'); for (const x of split(b.body, deep + 1)) n.append(draw(x, how, deep + 1)); return n; }
    case 'math': return make('div', { class: 'math' }, b.open ? make('code', { class: 'tex' }, b.tex) : math(b.tex, true), ...(b.tail ? [b.tail] : []));
    case 'table': {
      const side = b.how.map(x => x.at(-1) === ':' ? (x[0] === ':' ? 'center' : 'right') : x[0] === ':' ? 'left' : null), wide = b.head.length;
      const row = (tag, r) => { const n = make('tr'); for (let k = 0; k < Math.max(r.length, wide); k++) n.append(inline(make(tag, { style: side[k] ? 'text-align:' + side[k] : null }), r[k] || '', { ...how, cell: true })); return n; };
      const body = make('tbody'); for (const r of b.rows) body.append(row('td', r));
      return make('div', { class: 'tbl' }, make('table', null, make('thead', null, row('th', b.head)), body));
    }
    case 'list': {
      const items = b.items.map(l => split(l, deep + 1)), loose = b.loose || items.some(l => l.some((x, k) => k && x.gap));
      const n = make(b.num ? 'ol' : 'ul', { start: b.num && +b.num !== 1 ? +b.num : null });
      for (const l of items) {
        const li = make('li'); n.append(li);
        l.forEach((x, k) => {
          const task = !k && x.kind === 'text' && TASK.exec(x.text);
          if (task) { li.className = 'task'; li.append(inline(make('label', null, make('input', { type: 'checkbox', disabled: '', checked: task[1] === ' ' ? null : '' }), ' '), x.text.slice(task[0].length), how)); }
          else if (x.kind === 'text' && !loose) inline(li, x.text, how); else li.append(draw(x, how, deep + 1));
        });
      }
      return n;
    }
    default: return inline(make('p'), b.text, how);
  }
}
const blocks = text => split(String(text ?? '').replace(/\r\n?|[\u2028\u2029]/g, '\n').replace(/\0/g, '\ufffd').trimEnd().split('\n'), 0);

// sources: a list; [1] in the text is its first one ({ title } names it for screen readers).
export function render(text, { sources = [] } = {}) {
  const out = document.createDocumentFragment();
  for (const b of blocks(text)) out.append(draw(b, { sources }, 0));
  return out;
}

// For reading aloud: no code blocks and no marks, a bare address is "a link", a formula is its source.
export function plain(text) {
  const say = n => {
    if (n.nodeType === 3) return n.data;
    const t = n.localName;
    if (t === 'figure') return '';
    if (t === 'br') return '\n';
    if (t === 'math') return n.lastChild.lastChild.textContent;
    const s = [...n.childNodes].map(say).join('');
    if (t === 'a') return /^(https?:\/\/|mailto:)/i.test(s) ? 'a link' : s;
    return t === 'th' || t === 'td' ? s + ', ' : t === 'tr' ? s.replace(/[, ]+$/, '') + '\n' : /^(p|h\d|li|ul|ol|div|label|blockquote)$/.test(t) ? s + '\n' : s;
  };
  return [...render(text).childNodes].map(say).join('').replace(/[ \t]*\n\s*/g, '\n').trim();
}

// An answer that is still being written. set(text) as often as you like: blocks that are done stay as they are in the page, the last ones are
// changed in place (so a marked word, a scrolled code block and a fade stay), and only a new block gets the class "new". end() takes that off.
export class Growing {
  constructor(box, { sources = [] } = {}) { this.box = box; this.how = { sources }; this.done = []; box.replaceChildren(); }
  set(text) {
    const now = blocks(text), had = this.done; let k = 0;
    while (k < now.length && k < had.length && now[k].src === had[k].src) k++;
    this.done = now.map((b, i) => {
      if (i < k) return had[i];
      let n = draw(b, this.how, 0);
      const was = had[i]?.n;
      if (!was || was.localName !== n.localName || was.classList.contains('new')) n.classList.add('new');   // a line that turns into a table is new too
      if (was) n = patch(was, n); else this.box.append(n);
      return { src: b.src, n };
    });
    for (const x of had.slice(now.length)) x.n.remove();
  }
  end() { for (const { n } of this.done) { n.classList.remove('new'); if (!n.className) n.removeAttribute('class'); } }
}
function patch(a, b) {
  if (a.nodeName !== b.nodeName) { a.replaceWith(b); return b; }
  if (a.nodeType === 3) { if (b.data.startsWith(a.data)) { if (b.data.length > a.data.length) a.appendData(b.data.slice(a.data.length)); } else a.data = b.data; return a; }
  for (const { name, value } of b.attributes) if (a.getAttribute(name) !== value) a.setAttribute(name, value);
  for (const { name } of [...a.attributes]) if (!b.hasAttribute(name)) a.removeAttribute(name);
  const was = [...a.childNodes], now = [...b.childNodes];
  now.forEach((n, i) => { if (i < was.length) patch(was[i], n); else a.append(n); });
  for (const n of was.slice(now.length)) n.remove();
  return a;
}
