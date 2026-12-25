// Model ranking (desktop/web/rank.js) without a browser: bigger is not better by itself.
//   node tests\rank_test.js
// Checks: a newer, smaller model that runs on the GPU comes before an older, bigger one that spills into RAM; llmfit's
// quality score is used (with the mixture-of-experts fix); a speed you measured wins over the guess; each pick has a
// reason in plain words; Studio ranks rated families by quality and speed, not by GPU memory, and keeps size order
// (null) for families it can't rate.
'use strict';
const fs = require('fs'), path = require('path'), vm = require('vm');
const SRC = fs.readFileSync(path.join(__dirname, '..', 'desktop', 'web', 'rank.js'), 'utf8');
const ctx = {}; vm.createContext(ctx); vm.runInContext(SRC + '\nthis.Rank = Rank;', ctx);
const { llm, studio, speed, compare, llmQuality, studioSpeed, STUDIO } = ctx.Rank;
let fails = 0;
const check = (ok, what) => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); if (!ok) fails++; };
const ago = months => new Date(Date.now() - months * 30.44 * 864e5).toISOString().slice(0, 10), GB = 1073741824;
const M = (name, params_b, o = {}) => Object.assign({ name, params: params_b + 'B', params_b, fit: 'good', run: 'gpu', score: 50, date: ago(1), category: 'General', caps: [], repos: ['r/x'], quant: 'Q4_K_M' }, o);

// The example from the request: on a 12 GB card a 35B doesn't fit and spills into RAM; a recent 9B fits.
let r = llm([M('org/Old-35B', 35, { run: 'cpu_offload', quality: 92, date: ago(14) }), M('org/New-9B', 9, { quality: 84 })]);
check(r[0].m.name === 'org/New-9B' && r[0].label === 'Best for this computer', `a recent 9B on the GPU beats an older 35B that spills into RAM (${r[0].m.name})`);
check(/^Newer and faster here than the 35B/.test(r[0].reason), `its reason says why in plain words (${r[0].reason})`);
check(r[1] && r[1].m.name === 'org/Old-35B' && r[1].label === 'Stronger, slower' && /spills into RAM/.test(r[1].reason), `the 35B is still offered, as stronger but slower (${r[1] && r[1].reason})`);

// Same speed, newer and smaller wins when it scores higher; the reason says it scores higher.
r = llm([M('org/Older-32B', 32, { quality: 80, date: ago(20) }), M('org/Newer-14B', 14, { quality: 86 })]);
check(r[0].m.name === 'org/Newer-14B' && /scores higher/.test(r[0].reason), `a newer 14B that scores higher comes first (${r[0].reason})`);
// When the bigger one really is better and just as fast, it stays first.
r = llm([M('org/Big-32B', 32, { quality: 90 }), M('org/Small-8B', 8, { quality: 78 })]);
check(r[0].m.name === 'org/Big-32B' && r[0].reason === 'The strongest model that runs well on this computer.', 'a bigger model that is better and fast enough stays first');
check(r[1].m.name === 'org/Small-8B' && r[1].label === 'Lighter' && /About 25% of the size/.test(r[1].reason), `a smaller one is offered as Lighter (${r[1].reason})`);

// llmfit rates a 35B-A3B like a 3B; the fix rates it like a ~10B dense model.
const moe = M('org/Mix-35B-A3B', 35, { moe: true, run: 'moe_offload', quality: 62 });
check(Math.round(llmQuality(moe)) === 84, `a 35B-A3B gets the ~10B tier, not the 3B one (${llmQuality(moe)})`);
check(llmQuality(M('org/Dense-9B', 9, { quality: 77 })) === 77, 'a dense model keeps llmfit\'s score as is');
// No llmfit score (older llmfit): size tier, recency and quantization, the same rules llmfit uses.
check(llmQuality(M('org/A-9B', 9, { date: ago(1), quant: 'Q8_0' })) > llmQuality(M('org/B-9B', 9, { date: ago(24), quant: 'Q8_0' })), 'without llmfit\'s score a newer model of one size scores higher');
check(llmQuality(M('org/A-9B', 9, { quant: 'Q4_K_M' })) < llmQuality(M('org/A-9B', 9, { quant: 'Q8_0' })), 'without llmfit\'s score a heavier quantization scores lower');

check(speed(M('a/X-35B-A3B', 35, { run: 'moe_offload' })) === 'Fast' && speed(M('a/X-70B', 70, { run: 'cpu_offload' })) === 'Slow', 'speed words follow where the model runs');
check(speed(M('a/X-70B', 70, { run: 'cpu_offload', measured: 25 })) === 'Fast', 'a speed you measured wins over the guess');
check([M('a/Big-70B', 70, { run: 'cpu_offload', quality: 95 }), M('a/Fresh-8B', 8, { quality: 80 })].sort(compare)[0].name === 'a/Fresh-8B', 'Manage\'s Best for this computer sort uses the same ranking');
check(llm([]).length === 0 && llm([M('a/One-7B', 7)]).length === 1, 'no models, no picks; one model, one pick');
const three = llm([M('a/P-30B', 30, { quality: 88, _family: 'p' }), M('a/Q-27B', 27, { quality: 86, _family: 'q' }), M('a/P-4B', 4, { quality: 70, _family: 'p' }), M('a/P-14B', 14, { quality: 80, _family: 'p' })]);
check(three.map(x => x.role).join() === 'best,lighter,also' && three[2].m.name === 'a/Q-27B', `Also good comes from another family (${three.map(x => x.role + ':' + x.m.name)})`);

// Studio: rated families by quality and speed, not by GPU memory. needs: [label, family, quant, need_gb, steps].
const P = (id, label, family, quant, need, steps) => ({ id, label, family, quant, need_gb: need, bytes: (need - 1.5) * GB, parts: [], steps, fit: 'fits', disk_ok: true, official: true });
r = studio([P('old', 'SDXL', 'sdxl', 'F16', 11, [10, 50, 25]), P('turbo', 'Z-Image Turbo', 'z-image-turbo', 'Q8_0', 10.2, [4, 20, 9]), P('turbo4', 'Z-Image Turbo', 'z-image-turbo', 'Q4_K_M', 6.1, [4, 20, 9]), P('klein', 'FLUX.2 Klein 4B', 'flux2-klein-4b', 'Q4_K_M', 8, [2, 12, 4])]);
check(r[0].m.id === 'turbo' && r[0].label === 'Best for this computer', `the best-rated family comes first, not the one that needs the most GPU memory (${r.map(x => x.m.id)})`);
check(r[0].reason === 'Newer and faster here than the SDXL F16, and it scores higher.', `its reason compares it with the bigger one (${r[0].reason})`);
check(r[1].m.id === 'turbo4' && r[1].label === 'Lighter', 'a lighter file of the same family is offered next');
check(studioSpeed(P('x', 'X', 'sdxl', 'F16', 11, [10, 50, 25])) === 'Moderate' && studioSpeed(P('x', 'X', 'flux2-klein-4b', 'Q4_K_M', 8, [2, 12, 4])) === 'Quick', 'speed per picture follows model size times its steps');
check(studio([P('m', 'ACE-Step', 'ace-step', '', 9, [])]) === null, 'Music, Voice and families not rated yet keep size order');
check(Object.values(STUDIO).every(x => /^\d{4}-\d\d$/.test(x.date) && x.elo > 0), 'every rated family has a score and a month');

console.log(fails ? `${fails} failed` : 'all ok'); process.exit(fails ? 1 : 0);
