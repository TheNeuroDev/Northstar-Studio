// What the page takes out of a text before it goes into a bug report (desktop\web\frame-say.js, clean): the cases of tests\clean_cases.json,
// which the program's own rule has to fulfil too (engine-room\src\manage\clean_test.rs).
//   node tests\clean_test.js
'use strict';
const fs = require('fs'), path = require('path'), at = (...p) => path.join(__dirname, '..', ...p);
const src = fs.readFileSync(at('desktop', 'web', 'frame-say.js'), 'utf8'), from = src.indexOf('const FILE ='), to = src.indexOf('\n}\n', src.indexOf('export function clean(')) + 3;
const clean = new Function(src.slice(from, to).replace('export function', 'function') + '\nreturn clean;')();
const c = JSON.parse(fs.readFileSync(at('tests', 'clean_cases.json'), 'utf8')); let fails = 0;
for (const [t, want] of c.both) { const got = clean(t); if (got !== want) { fails++; console.log(`FAIL ${t}\n     want ${want}\n     got  ${got}`); } }
// What only the computer knows by name is still no path and no file.
for (const [t] of c.computer) { const got = clean(t); if (/[a-z]:[\\/]|\.(?:png|gguf)\b|gift/i.test(got)) { fails++; console.log(`FAIL ${t}\n     got  ${got}`); } }
// The log was cleaned by the computer. A second time over it would take words out that are no names.
const logs = fs.readFileSync(at('desktop', 'web', 'manage-logs.js'), 'utf8'); if (/\bclean\b\(/.test(logs)) { fails++; console.log('FAIL manage-logs.js cleans what the computer has cleaned'); }
if (c.both.length < 30) { fails++; console.log('FAIL too few cases'); }
if (fails) process.exit(1); console.log(`ok   ${c.both.length + c.computer.length} texts`);
