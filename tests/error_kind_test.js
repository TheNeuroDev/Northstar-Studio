// What the page tells the log of an error (errorKind in desktop\web\core.js): the plain sentence, or how it begins and its kind.
// Never what an engine, a file or a model said: that can be your words.   node tests\error_kind_test.js
'use strict';
const fs = require('fs'), path = require('path'), vm = require('vm'), src = fs.readFileSync(path.join(__dirname, '..', 'desktop', 'web', 'core.js'), 'utf8');
const from = src.indexOf('const PLAIN_ERRORS = ['), to = src.indexOf('function toast('), P = 'my secret PLANTED sentence', box = {}; let fails = 0;
vm.runInNewContext(src.slice(from, to) + ';this.kind = errorKind;', box);
const check = (ok, what, got) => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}${ok ? '' : ' -> ' + got}`); if (!ok) fails++; };
for (const [what, text, has] of [['an engine\'s whole answer', `music generation failed: {"lyrics":"${P}"}`, 'music generation failed'], ['a number of the web', `could not write lyrics: HTTP 422 {"input":"${P}"}`, 'HTTP 422'],
  ['a traceback', `Song failed: ${P}\ntorch.cuda.SomeOtherError: ${P}`, 'SomeOtherError'], ['a name in quotes', `"${P}" can't be opened`, "can't be opened"], ['curly quotes', `The project “${P}” exists`, 'The project'],
  ['a known one', `CUDA out of memory while writing ${P}`, 'ran out of memory'], ['one of Northstar\'s own', 'The import took too long.', 'The import took too long.'], ['nothing', undefined, '']]) { const g = box.kind(text); check(g.includes(has) && !g.includes('PLANTED') && g.length < 260, what, g); }
const web = path.join(__dirname, '..', 'desktop', 'web'), raw = fs.readdirSync(web).filter(f => f.endsWith('.js')).flatMap(f => fs.readFileSync(path.join(web, f), 'utf8').split('\n').map((l, i) => [f, i + 1, l])).filter(([, , l]) => /Dbg\.log\(.*(\+ ?(msg|err|e)\b(?!\.name)|\.message|m\.error)/.test(l.replace(/errorKind\([^)]*\)/g, '')));
check(!raw.length, 'no line of the page hands an error\'s own words to the log', raw.map(r => r.join(':')).join(' | ').slice(0, 300));
process.exit(fails ? 1 : 0);
