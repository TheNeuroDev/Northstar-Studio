// The words that Manage shows, on the page (desktop\web\manage*.js) and from the program (engine-room\src\manage\*.rs, without its tests):
// things are called what they are ("Your creations", "Chats and memory"), never "what you made", and no wording comes back that the owner didn't like.
//   node tests\manage_words_test.js
'use strict';
const fs = require('fs'), path = require('path'), at = (...p) => path.join(__dirname, '..', ...p);
const NOT = [[/\b(?:what|everything|all) you(?:'ve| have)? ma[dk]e\b/i, 'things by their names, not "what you made"'], [/\ball (?:is |are )?good\b|everything is fine/i, '"Good" is enough'], [/\bnot yet\b/i, 'say what it does ("Downloading..."), not "not yet"'], [/keeps? in mind|reads? at once/i, '"Context: 32K"'], [/can (?:also )?see images|not known if censored/i, 'a drawing and a small label beside the name, and nothing where it isn\'t known']];
const files = [...fs.readdirSync(at('desktop', 'web')).filter(f => /^manage.*\.js$/.test(f)).map(f => at('desktop', 'web', f)), ...fs.readdirSync(at('engine-room', 'src', 'manage')).filter(f => f.endsWith('.rs') && !/_test\.rs$|^made_/.test(f)).map(f => at('engine-room', 'src', 'manage', f))];
// Only what stands in quotes: comments may talk about anything.
const said = t => t.split('#[cfg(test)]')[0].split('\n').filter(l => !/^\s*\/\//.test(l)).flatMap(l => l.replace(/\s\/\/ .*$/, '').match(/'(?:\\.|[^'\\])*'|"(?:\\.|[^"\\])*"|`(?:\\.|[^`\\])*`/g) || []);
let fails = 0, n = 0;
for (const f of files) for (const s of said(fs.readFileSync(f, 'utf8'))) { n++; for (const [re, why] of NOT) if (re.test(s)) { fails++; console.log(`FAIL ${path.basename(f)}: ${s.slice(0, 120)} -> ${why}`); } }
if (files.length < 12 || n < 1000) { fails++; console.log('FAIL the words were not found', files.length, n); }
if (fails) process.exit(1); console.log(`ok   ${n} texts in ${files.length} files`);
