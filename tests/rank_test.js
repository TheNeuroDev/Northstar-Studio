// Model ranking (desktop/web/rank.js) without a browser: bigger is not better by itself, and each pick's line stands
// on its own.
//   node tests\rank_test.js
// Checks: a newer, smaller model that runs on the GPU comes before an older, bigger one that spills into RAM; llmfit's
// quality score is used (with the mixture-of-experts fix); a speed you measured wins over the guess; each line says what
// the model is good at and why it suits this computer, names no other model and makes no comparison; Studio ranks only
// by measured scores from gw\picker-families.json (no estimates), and keeps size order when nothing is scored.
'use strict';
const fs = require('fs'), path = require('path'), vm = require('vm');
const SRC = fs.readFileSync(path.join(__dirname, '..', 'desktop', 'web', 'rank.js'), 'utf8');
const ctx = {}; vm.createContext(ctx); vm.runInContext(SRC + '\nthis.Rank = Rank;', ctx);
const { llm, studio, speed, compare, llmQuality, studioSpeed } = ctx.Rank;
let fails = 0;
const check = (ok, what) => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); if (!ok) fails++; };
const ago = months => new Date(Date.now() - months * 30.44 * 864e5).toISOString().slice(0, 10), GB = 1073741824;
const M = (name, params_b, o = {}) => Object.assign({ name, params: params_b + 'B', params_b, fit: 'good', run: 'gpu', score: 50, date: ago(1), category: 'General', caps: [], repos: ['r/x'], quant: 'Q4_K_M' }, o);
const SYS = { gpu: 'Test GPU', vram_gb: 12, ram_gb: 32 };
// A line stands on its own: no comparison words, no size or model names, nothing about other picks.
const alone = line => !/\b(than|best pick|the others?|\d+(\.\d+)?B\b|scores?|smaller version|larger|bigger)\b/i.test(line) && /\.$/.test(line);

// The example from the request: on a 12 GB card a 35B doesn't fit and spills into RAM; a recent 9B fits.
let r = llm([M('org/Old-35B', 35, { run: 'cpu_offload', quality: 92, date: ago(14), mem: 22 }), M('org/New-9B', 9, { quality: 84, mem: 6.5, caps: ['vision'] })], SYS);
check(r[0].m.name === 'org/New-9B' && r[0].label === 'Best for this computer', `a recent 9B on the GPU beats an older 35B that spills into RAM (${r[0].m.name})`);
check(/^Chats, helps with code, and can look at pictures you attach\. Released \w+ \d{4}\. Fits fully on your graphics card \(about 6\.5 of its 12 GB\), so replies come quickly\.$/.test(r[0].reason), `its line says what it's good at and why it suits this computer (${r[0].reason})`);
check(r[1] && r[1].m.name === 'org/Old-35B' && r[1].label === 'Stronger, slower' && /Rated more capable for harder tasks\..*part of it runs from regular memory and replies come slowly/.test(r[1].reason), `the 35B is still offered, as stronger but slower (${r[1] && r[1].reason})`);
check(r.every(p => alone(p.reason)), `no line names another model or compares with one (${r.map(p => p.reason).join(' | ')})`);
check(!/Released/.test(llm([M('org/Old-8B', 8, { date: ago(30) })], SYS)[0].reason), 'an old release date is left out');

// Same speed: the higher quality wins, whatever its size.
r = llm([M('org/Older-32B', 32, { quality: 80, date: ago(20) }), M('org/Newer-14B', 14, { quality: 86 })], SYS);
check(r[0].m.name === 'org/Newer-14B', 'a newer 14B that scores higher comes first');
r = llm([M('org/Big-32B', 32, { quality: 90 }), M('org/Small-8B', 8, { quality: 78, category: 'Coding' })], SYS);
check(r[0].m.name === 'org/Big-32B', 'a bigger model that is better and fast enough stays first');
check(r[1].m.name === 'org/Small-8B' && r[1].label === 'Lighter' && /^Made for writing and fixing code\./.test(r[1].reason), `a smaller one is offered as Lighter, with what it's for (${r[1].reason})`);
check(/^Only a small part of it works on each word/.test(llm([M('org/Mix-35B-A3B', 35, { moe: true, run: 'moe_offload' })], SYS)[0].reason.replace(/^.*?\. (Released.*?\. )?/, '')), 'a mixture-of-experts model that stays quick says why');
check(/Measured on this computer: replies come quickly\./.test(llm([M('a/X-70B', 70, { run: 'cpu_offload', measured: 25 })], SYS)[0].reason), 'a measured speed is said as measured');
check(/^Made for step-by-step thinking/.test(llm([M('a/R-14B', 14, { category: 'Reasoning' })], SYS)[0].reason), 'a reasoning model says so');
check(/Fits fully on your graphics card, so replies/.test(llm([M('a/Z-8B', 8)], {})[0].reason), 'with no memory figures it still says where it runs');

// llmfit rates a 35B-A3B like a 3B; the fix rates it like a ~10B dense model.
check(Math.round(llmQuality(M('org/Mix-35B-A3B', 35, { moe: true, run: 'moe_offload', quality: 62 }))) === 84, 'a 35B-A3B gets the ~10B tier, not the 3B one');
check(llmQuality(M('org/Dense-9B', 9, { quality: 77 })) === 77, 'a dense model keeps llmfit\'s score as is');
// No llmfit score (an older llmfit, or a model too new to be scored): size tier, recency and quantization.
check(llmQuality(M('org/A-9B', 9, { date: ago(1), quant: 'Q8_0' })) > llmQuality(M('org/B-9B', 9, { date: ago(24), quant: 'Q8_0' })), 'without llmfit\'s score a newer model of one size scores higher');
check(llmQuality(M('org/A-9B', 9, { quant: 'Q4_K_M' })) < llmQuality(M('org/A-9B', 9, { quant: 'Q8_0' })), 'without llmfit\'s score a heavier quantization scores lower');

check(speed(M('a/X-35B-A3B', 35, { run: 'moe_offload' })) === 'Fast' && speed(M('a/X-70B', 70, { run: 'cpu_offload' })) === 'Slow', 'speed words follow where the model runs');
check(speed(M('a/X-70B', 70, { run: 'cpu_offload', measured: 25 })) === 'Fast', 'a speed you measured wins over the guess');
check([M('a/Big-70B', 70, { run: 'cpu_offload', quality: 95 }), M('a/Fresh-8B', 8, { quality: 80 })].sort(compare)[0].name === 'a/Fresh-8B', 'Manage\'s Best for this computer sort uses the same ranking');
check(llm([], SYS).length === 0 && llm([M('a/One-7B', 7)], SYS).length === 1, 'no models, no picks; one model, one pick');
const three = llm([M('a/P-30B', 30, { quality: 88, _family: 'p' }), M('a/Q-27B', 27, { quality: 86, _family: 'q' }), M('a/P-4B', 4, { quality: 70, _family: 'p' }), M('a/P-14B', 14, { quality: 80, _family: 'p' })], SYS);
check(three.map(x => x.role).join() === 'best,lighter,also' && three[2].m.name === 'a/Q-27B', `Also good comes from another family (${three.map(x => x.role + ':' + x.m.name)})`);

// Studio: measured scores only, from the families the search sent (gw\picker-families.json).
const FAMS = [{ id: 'z-image-turbo', about: 'Quick, photo-like pictures.', score: { elo: 935 } }, { id: 'flux2-klein-4b', about: 'A small, quick model.', score: { elo: 835 } },
  { id: 'sdxl', about: 'An older, very popular model.' }, { id: 'new-family', about: 'A model nobody has scored yet.' }];
const P = (id, label, family, quant, need, steps) => ({ id, label, family, quant, need_gb: need, bytes: (need - 1.5) * GB, parts: [], steps, fit: 'fits', disk_ok: true, official: true, feature: 'image' });
const pk = [P('old', 'SDXL', 'sdxl', 'F16', 11, [10, 50, 25]), P('turbo', 'Z-Image Turbo', 'z-image-turbo', 'Q8_0', 10.2, [4, 20, 9]), P('turbo4', 'Z-Image Turbo', 'z-image-turbo', 'Q4_K_M', 6.1, [4, 20, 9]), P('klein', 'FLUX.2 Klein 4B', 'flux2-klein-4b', 'Q4_K_M', 8, [2, 12, 4])];
r = studio(pk, 12, FAMS);
check(r[0].m.id === 'turbo' && r[0].label === 'Best for this computer', `the best-scored family comes first, not the one that needs the most GPU memory (${r.map(x => x.m.id)})`);
check(r[0].reason === 'Quick, photo-like pictures. This download keeps full detail. Fits in your graphics card\'s memory with about 1.8 GB to spare.', `its line: what it's good at, which version, why it fits (${r[0].reason})`);
check(r[1].m.id === 'turbo4' && r[1].label === 'Lighter' && /This download is compressed to save space and memory, at a small cost in detail\..*about 5\.9 GB to spare/.test(r[1].reason), `the lighter version says what it gives up and what it frees (${r[1].reason})`);
check(r.every(p => alone(p.reason) && !pk.some(o => o !== p.m && p.reason.includes(o.label))), 'no Studio line names another model or compares with one');
const unscored = studio([P('n', 'New Thing', 'new-family', 'Q8_0', 9, [4, 20, 8]), P('k', 'FLUX.2 Klein 4B', 'flux2-klein-4b', 'Q8_0', 9.5, [2, 12, 4])], 12, FAMS);
check(unscored[0].m.id === 'k' && unscored.length === 2 && unscored.every(p => !/rated higher/i.test(p.reason)) && unscored.find(p => p.m.id === 'n').reason.startsWith('A model nobody has scored yet.'), 'a family with no score comes after a measured one, with its own description, never said to be rated higher or lower');
check(studio(pk, 12, FAMS.map(f => ({ id: f.id, about: f.about }))) === null, 'with no measured score at all, size order is kept (null): no estimates');
check(studio([P('m', 'ACE-Step', 'ace-step', '', 9, [])], 12, []) === null, 'Music, Voice and families not rated yet keep size order');
check(studio(pk, 0, FAMS)[0].reason === 'Quick, photo-like pictures. This download keeps full detail.', 'with the GPU memory unknown it says nothing about fitting');
check(studioSpeed(pk[0]) === 'Moderate' && studioSpeed(pk[3]) === 'Quick', 'speed per picture follows model size times its steps');

// gw\picker-families.json: scores only where measured, with the day checked; every about is plain enough to show.
const fams = JSON.parse(fs.readFileSync(path.join(__dirname, '..', 'desktop', 'gw', 'picker-families.json'), 'utf8')).families;
const scored = fams.filter(f => f.score);
check(scored.length > 0 && scored.every(f => f.score.elo > 0 && /^\d{4}-\d\d-\d\d$/.test(f.score.checked) && /^(text-to-image|editing)$/.test(f.score.board) && !f.score.est), `scores carry their board and the day checked, and none is an estimate (${scored.map(f => f.id)})`);
const labels = fams.map(f => f.label);
check(fams.filter(f => /^(image|edit)$/.test(f.feature)).every(f => f.about && !/\bGPUs?\b|\bsteps?\b|fine-tunes?|\b(larger|bigger|the small|than most)\b/i.test(f.about) && !labels.some(l => l !== f.label && !f.label.includes(l) && f.about.includes(l))),
  'image and edit descriptions use plain words and name no other model family');

console.log(fails ? `${fails} failed` : 'all ok'); process.exit(fails ? 1 : 0);
