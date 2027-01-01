// Model ranking (desktop/web/rank.js) without a browser: bigger is not better by itself, and each pick's line stands
// on its own.
//   node tests\rank_test.js
// Checks: a newer, smaller model that runs on the GPU comes before an older, bigger one that spills into RAM; llmfit's
// quality score is used (with the mixture-of-experts fix); a speed you measured wins over the guess; every penalty counts;
// the label is the server's own when it sends one, else worked out from the older fit fields, and never names a speed;
// each line says what the model is good at, names no other model and makes no comparison; a guess is never called a
// rating; Studio ranks Image and Edit by speed and detail, with nobody's rating, and keeps size order where no speed is known.
'use strict';
const fs = require('fs'), path = require('path'), vm = require('vm');
const SRC = fs.readFileSync(path.join(__dirname, '..', 'desktop', 'web', 'rank.js'), 'utf8');
const ctx = {}; vm.createContext(ctx); vm.runInContext(SRC + '\nthis.Rank = Rank;', ctx);
const { RUNS, runs, settle, llmWhy, studioWhy, llm, studio, compare, llmQuality, studioSpeed } = ctx.Rank;
let fails = 0;
const check = (ok, what) => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); if (!ok) fails++; };
const ago = months => new Date(Date.now() - months * 30.44 * 864e5).toISOString().slice(0, 10), GB = 1073741824;
const M = (name, params_b, o = {}) => Object.assign({ name, params: params_b + 'B', params_b, fit: 'good', run: 'gpu', score: 50, date: ago(1), category: 'General', caps: [], repos: ['r/x'], quant: 'Q4_K_M' }, o);
const SYS = { gpu: 'Test GPU', vram_gb: 12, ram_gb: 32 };
// A line stands on its own: no comparison words, no size or model names, nothing about other picks.
const alone = line => !/\b(than|best pick|the others?|\d+(\.\d+)?B\b|scores?|smaller version|larger|bigger)\b/i.test(line) && /\.$/.test(line);

// The example from the request: on a 12 GB card a 35B doesn't fit and spills into RAM; a recent 9B fits.
let r = llm([M('org/Old-35B', 35, { run: 'cpu_offload', quality: 92, date: ago(14), mem: 22 }), M('org/New-9B', 9, { quality: 84, mem: 6.5, caps: ['vision'] })]);
check(r[0].m.name === 'org/New-9B' && r[0].label === 'Best for this computer', `a recent 9B on the GPU beats an older 35B that spills into RAM (${r[0].m.name})`);
check(/^Chats, helps with code, and can look at pictures you attach\. Released \w+ \d{4}\.$/.test(r[0].reason), `its line says what it's good at (${r[0].reason})`);
check(runs(r[0].m) === 'well' && llmWhy(r[0].m, SYS) === 'Fits fully on your graphics card (about 6.5 of its 12 GB).', `its label says why it suits this computer (${llmWhy(r[0].m, SYS)})`);
check(r[1] && r[1].m.name === 'org/Old-35B' && r[1].label === 'Stronger, slower' && /Rated more capable for harder tasks\.$/.test(r[1].reason) && runs(r[1].m) === 'slowly' && /part of it runs from regular memory and replies come slowly/.test(llmWhy(r[1].m, SYS)), `the 35B is still offered, as stronger but slower (${r[1] && r[1].reason})`);
check(r.every(p => alone(p.reason)), `no line names another model or compares with one (${r.map(p => p.reason).join(' | ')})`);
check(!/Released/.test(llm([M('org/Old-8B', 8, { date: ago(30) })])[0].reason), 'an old release date is left out');

// Same speed: the higher quality wins, whatever its size.
r = llm([M('org/Older-32B', 32, { quality: 80, date: ago(20) }), M('org/Newer-14B', 14, { quality: 86 })]);
check(r[0].m.name === 'org/Newer-14B', 'a newer 14B that scores higher comes first');
r = llm([M('org/Big-32B', 32, { quality: 90 }), M('org/Small-8B', 8, { quality: 78, category: 'Coding' })]);
check(r[0].m.name === 'org/Big-32B', 'a bigger model that is better and fast enough stays first');
check(r[1].m.name === 'org/Small-8B' && r[1].label === 'Lighter' && /^Made for writing and fixing code\./.test(r[1].reason), `a smaller one is offered as Lighter, with what it's for (${r[1].reason})`);
check(/^Only a small part of it works on each word/.test(llmWhy(M('org/Mix-35B-A3B', 35, { moe: true, run: 'moe_offload' }), SYS)), 'a mixture-of-experts model that stays quick says why');
check(/Measured on this computer: replies come quickly\./.test(llmWhy(M('a/X-70B', 70, { run: 'cpu_offload', measured: 25 }), SYS)), 'a measured speed is said as measured');
check(/^Made for step-by-step thinking/.test(llm([M('a/R-14B', 14, { category: 'Reasoning' })])[0].reason), 'a reasoning model says so');
check(/^Fits fully on your graphics card\.$/.test(llmWhy(M('a/Z-8B', 8), {})), 'with no memory figures it still says where it runs');

// llmfit rates a 35B-A3B like a 3B; the fix rates it like a ~10B dense model.
check(Math.round(llmQuality(M('org/Mix-35B-A3B', 35, { moe: true, run: 'moe_offload', quality: 62 }))) === 84, 'a 35B-A3B gets the ~10B tier, not the 3B one');
check(llmQuality(M('org/Dense-9B', 9, { quality: 77 })) === 77, 'a dense model keeps llmfit\'s score as is');
// No llmfit score (an older llmfit, or a model too new to be scored): size tier, recency and quantization.
check(llmQuality(M('org/A-9B', 9, { date: ago(1), quant: 'Q8_0' })) > llmQuality(M('org/B-9B', 9, { date: ago(24), quant: 'Q8_0' })), 'without llmfit\'s score a newer model of one size scores higher');
check(llmQuality(M('org/A-9B', 9, { quant: 'Q4_K_M' })) < llmQuality(M('org/A-9B', 9, { quant: 'Q8_0' })), 'without llmfit\'s score a heavier quantization scores lower');

// The label. An older server sends no runs: where the model runs and how tight it is say it, never a tok/s guess.
const label = o => runs(M('a/X-35B-A3B', o.b || 35, o));
check(label({ run: 'gpu' }) === 'well' && label({ run: 'moe_offload' }) === 'well' && runs(M('a/X-235B-A22B', 235, { run: 'moe_offload' })) === 'slowly' && runs(M('a/X-70B', 70, { run: 'cpu_offload' })) === 'slowly', 'older server: the label follows where the model runs');
check(runs(M('a/X-3B', 3, { run: 'cpu_only' })) === 'slowly' && runs(M('a/X-14B', 14, { run: 'cpu_only' })) === 'slowly', 'older server: on the processor alone it never says Runs well');
check(label({ run: 'gpu', fit: 'marginal' }) === 'slowly' && runs(M('a/X-70B', 70, { run: 'cpu_offload', fit: 'marginal' })) === 'no', 'older server: a tight fit is Runs, but slowly, a tight and slow one Not recommended');
check(runs(M('a/X-70B', 70, { run: 'cpu_offload', measured: 25 })) === 'well' && label({ run: 'gpu', measured: 3 }) === 'slowly', 'a speed you measured wins over the guess');
check(label({ run: 'gpu', runs: 'no' }) === 'no' && runs(M('a/X-70B', 70, { run: 'cpu_offload', runs: 'well' })) === 'well' && label({ run: 'gpu', runs: 'fast' }) === 'well', 'the server\'s own label wins, a word nobody knows is left out');
check(llmWhy(M('a/X-8B', 8, { why: 'Uses 6.1 of the 11.2 GB that are free.' }), SYS) === 'Uses 6.1 of the 11.2 GB that are free.', 'and so does its sentence');
check(['fits', 'tight', 'big', 'unknown'].map(fit => runs({ fit })).join() === 'well,slowly,no,', 'Studio with an older server: fits, tight and big are the three labels, unknown is none');
check(Object.values(RUNS).join('|') === 'Runs well|Runs, but slowly|Not recommended', 'the three labels');
check(!/\bFast\b|tok\/s/.test(SRC.replace(/\/\/.*$/gm, '')), 'nothing on the page says Fast or tok/s');

// A laptop with 6 GB on its card and 23 GB of memory was given a 26B mixture as the best one, in a 23 GB file that left no memory free and wrote 3 to 5
// words a second. The same file choice as the engine room's: never one that fills the memory, and it is not called quick.
const LAP = { vram_gb: 6, ram_gb: 23 }, mix = (name, b, quant, o) => M(name, b, Object.assign({ moe: true, run: 'moe_offload', quant, quality: 70 }, o));
const on = (sys, ...l) => settle(l, sys).map(m => `${m.quant} ${runs(m)}`).join();
check(on(LAP, mix('google/gemma-4-26B-A4B-it', 25.8, 'Q8_0'), mix('Qwen/Qwen3.6-35B-A3B', 36, 'Q5_K_M')) === 'Q4_K_M slowly,Q4_K_M slowly', 'older server: a mixture that fills a laptop\'s memory gets a smaller file and Runs, but slowly');
check(llm(settle([mix('google/gemma-4-26B-A4B-it', 25.8, 'Q8_0'), M('org/Good-4B', 4.7, { quality: 68 })], LAP))[0].m.name === 'org/Good-4B', 'older server: and one that fits the card is the best for that laptop');
check(on(SYS, mix('org/Mix-35B-A3B', 35, 'Q6_K')) === 'Q4_K_M well' && on({ vram_gb: 12, ram_gb: 64 }, mix('org/Mix-35B-A3B', 35, 'Q8_0')) === 'Q8_0 well', 'older server: with enough memory it still runs well, in the biggest file that leaves room');
check(on({ vram_gb: 6, ram_gb: 16 }, mix('org/Mix-35B-A3B', 35, 'Q4_K_M'), mix('org/Mix-80B-A3B', 80, 'IQ3_M')) === 'Q4_K_M no,IQ3_M no' && on({}, mix('org/Mix-35B-A3B', 35, 'Q6_K')) === 'Q6_K well' && on(LAP, mix('a/M-35B-A3B', 35, 'Q8_0', { runs: 'well' }), M('a/X-8B', 8)) === 'Q8_0 well,Q4_K_M well', 'older server: too big is said, and nothing changes where nothing is known or the server says it');
check(llmQuality(settle([mix('org/Mix-35B-A3B', 35, 'Q6_K')], SYS)[0]) === llmQuality(mix('org/Mix-35B-A3B', 35, 'Q6_K')) - 4, 'older server: the smaller file costs what it loses');

// Every penalty counts: two models of the same quality, one with the drawback. The other one comes first, although it is the older and
// the smaller one, which would lose the tie.
const pair = (what, o, name = 'a/Bad-14B', b = 14) => { const bad = M(name, b, Object.assign({ quality: 80, date: ago(1) }, o)), good = M('a/Good-13B', 13, { quality: 80, date: ago(5) });
  check(llm([bad, good])[0].m === good && [bad, good].sort(compare)[0] === good, `${what} costs a place`); };
check(llm([M('a/Bad-14B', 14, { quality: 80, date: ago(1) }), M('a/Good-13B', 13, { quality: 80, date: ago(5) })])[0].m.name === 'a/Bad-14B', 'with no drawback the newer one would come first');
pair('a steady pace instead of a quick one', { run: 'moe_offload' }, 'a/Bad-14B-A9B');
pair('a slow pace', { run: 'cpu_offload' });
pair('a tight fit', { fit: 'marginal' });
pair('a Q2 file', { quant: 'Q2_K' }); pair('a Q1 file', { quant: 'IQ1_S' });
pair('Runs, but slowly from the server', { runs: 'slowly' }); pair('Not recommended from the server', { runs: 'no' });
const better = (q, o) => llm([M('a/Bad-14B', 14, Object.assign({ quality: q }, o)), M('a/Good-13B', 13, { quality: 60 })])[0].m.name === 'a/Bad-14B';
check(better(70, { run: 'moe_offload' }) && !better(75, { run: 'cpu_offload' }) && !better(70, { fit: 'marginal' }) && better(95, { run: 'cpu_offload' }) && !better(95, { runs: 'no' }), 'how much each one costs: steady little, tight more, slow a lot, Not recommended the most');

// A guess is not a rating: with no score from llmfit nothing is called stronger or rated.
r = llm([M('org/Fresh-9B', 9), M('org/Huge-70B', 70, { run: 'cpu_offload' }), M('org/Small-3B', 3)]);
check(r.length === 3 && !r.some(p => p.role === 'strong' || /rated/i.test(p.reason)), `two models nobody rated: none is called stronger or rated (${r.map(p => p.role + ': ' + p.reason).join(' | ')})`);
r = llm([M('org/Fresh-9B', 9, { quality: 80 }), M('org/Huge-70B', 70, { run: 'cpu_offload' })]);
check(!r.some(p => p.role === 'strong'), 'nor when only the best one has a rating');
check([M('a/Big-70B', 70, { run: 'cpu_offload', quality: 95 }), M('a/Fresh-8B', 8, { quality: 80 })].sort(compare)[0].name === 'a/Fresh-8B', 'Manage\'s Best for this computer sort uses the same ranking');
check(llm([]).length === 0 && llm([M('a/One-7B', 7)]).length === 1, 'no models, no picks; one model, one pick');
const three = llm([M('a/P-30B', 30, { quality: 88, _family: 'p' }), M('a/Q-27B', 27, { quality: 86, _family: 'q' }), M('a/P-4B', 4, { quality: 70, _family: 'p' }), M('a/P-14B', 14, { quality: 80, _family: 'p' })]);
check(three.map(x => x.role).join() === 'best,lighter,also' && three[2].m.name === 'a/Q-27B', `Also good comes from another family (${three.map(x => x.role + ':' + x.m.name)})`);

// Studio: speed per picture and detail, never a rating.
const FAMS = [{ id: 'z-image-turbo', about: 'Quick, photo-like pictures.' }, { id: 'flux2-klein-4b', about: 'A small, quick model.' },
  { id: 'sdxl', about: 'An older, very popular model.' }];
const P = (id, label, family, quant, need, steps) => ({ id, label, family, quant, need_gb: need, bytes: (need - 1.5) * GB, parts: [], steps, fit: 'fits', disk_ok: true, official: true, feature: 'image' });
const pk = [P('old', 'SDXL', 'sdxl', 'F16', 11, [10, 50, 25]), P('turbo', 'Z-Image Turbo', 'z-image-turbo', 'Q8_0', 10.2, [4, 20, 9]), P('turbo4', 'Z-Image Turbo', 'z-image-turbo', 'Q4_K_M', 6.1, [4, 20, 9]), P('klein', 'FLUX.2 Klein 4B', 'flux2-klein-4b', 'Q4_K_M', 8, [2, 12, 4])];
r = studio(pk, FAMS);
check(r[0].m.id === 'turbo' && r[0].label === 'Best for this computer', `a quick model in full detail comes first, not the one that needs the most GPU memory (${r.map(x => x.m.id)})`);
check(r[0].reason === 'Quick, photo-like pictures. This download keeps full detail.' && studioWhy(r[0].m, 12) === 'Fits in your graphics card\'s memory with about 1.8 GB to spare.', `its line: what it's good at, which version, and why it fits (${r[0].reason} ${studioWhy(r[0].m, 12)})`);
check(r[1].m.id === 'turbo4' && r[1].label === 'Lighter' && /This download is compressed to save space and memory, at a small cost in detail\.$/.test(r[1].reason) && /about 5\.9 GB to spare/.test(studioWhy(r[1].m, 12)), `the lighter version says what it gives up and what it frees (${r[1].reason})`);
check(r.every(p => alone(p.reason) && !pk.some(o => o !== p.m && p.reason.includes(o.label))), 'no Studio line names another model or compares with one');
check(r[2].label === 'Also good' && r[2].m.id === 'klein' && !r.some(p => p.role === 'strong' || /rated/i.test(p.reason)), 'the third is another family, and none is said to be rated higher');
const same = studio([P('small', 'FLUX.2 Klein 4B', 'flux2-klein-4b', 'Q8_0', 9.4, [2, 12, 4]), P('big', 'FLUX.2 Klein 9B', 'flux2-klein-9b', 'Q8_0', 20, [2, 12, 4])], FAMS);
check(same[0].m.id === 'big' && same[1].label === 'Lighter', 'of two that are as quick and as detailed, the bigger model comes first and the smaller is the lighter one');
const tie = nc => studio([Object.assign(P('paid', 'Z-Image Turbo', 'z-image-turbo', 'Q8_0', 11.9, [4, 20, 9]), { parts: [{ bytes: 4.3 * GB }] }), Object.assign(P('nc', 'FLUX.2 Klein 9B', 'flux2-klein-9b', 'Q8_0', 20.2, [2, 12, 4]), { nc })], FAMS);
check(tie(true).map(x => x.m.id).join() === 'paid,nc', 'of two that fit equally well, the one that allows paid use comes first, and the non-commercial one is still offered');
check(tie(false)[0].m.id === 'nc', 'with the same freedom to use both, size decides again');
check(studio([P('paid4', 'Z-Image Turbo', 'z-image-turbo', 'Q4_K_M', 6.1, [4, 20, 9]), Object.assign(P('nc8', 'FLUX.2 Klein 9B', 'flux2-klein-9b', 'Q8_0', 20.2, [2, 12, 4]), { nc: true })], FAMS)[0].m.id === 'nc8', 'the license only breaks a tie: more detail still comes first');
check(studio([P('k4', 'FLUX.2 Klein 9B', 'flux2-klein-9b', 'Q4_0', 14.3, [2, 12, 4]), P('k8', 'FLUX.2 Klein 4B', 'flux2-klein-4b', 'Q8_0', 10.3, [2, 12, 4])], FAMS)[0].m.id === 'k8', 'full detail comes before a bigger model that had to be compressed a lot');
check(studio([P('v', 'Wan', 'wan', 'Q8_0', 11, [])], []) === null && studio([P('m', 'ACE-Step', 'ace-step', '', 9)], []) === null, 'Video, Music and Voice have no step list, so size order is kept (null)');
check(studioWhy(pk[0], 0) === '' && /isn't known/.test(studioWhy(Object.assign({}, pk[0], { fit: 'unknown' }), 0)), 'with the GPU memory unknown it says nothing about fitting');
check(studioWhy(Object.assign({}, pk[0], { fit: 'big', need_gb: 30 }), 12) === 'It needs about 30 GB of graphics memory, and your card has 12 GB.' && /may be slow or stop/.test(studioWhy(Object.assign({}, pk[0], { fit: 'tight', need_gb: 13 }), 12)), 'one that is too big or tight says what it needs and what there is');
// The same family and file, one takes many more steps for each picture: the quick one first, although it needs less memory (which would lose the tie).
const slowP = P('slow', 'Z-Image', 'z-image-turbo', 'Q8_0', 11, [10, 50, 40]), quickP = P('quick', 'Z-Image', 'z-image-turbo', 'Q8_0', 10, [4, 20, 4]), midP = P('mid', 'Z-Image', 'z-image-turbo', 'Q8_0', 10.5, [4, 20, 12]);
const first = (...l) => studio(l, FAMS)[0].m.id;
check(first(slowP, quickP) === 'quick' && first(midP, quickP) === 'quick' && first(slowP, midP) === 'mid', 'a Studio model that takes longer for each picture costs a place, a slow one more than a steady one');
check(first(Object.assign({}, slowP, { steps: [4, 20, 4], runs: 'slowly' }), quickP) === 'quick' && first(Object.assign({}, slowP, { steps: [4, 20, 4], runs: 'no' }), P('sd', 'SDXL', 'sdxl', 'Q8_0', 6, [4, 20, 40])) === 'sd', 'so does one that runs slowly here, and one that isn\'t recommended comes last');
check(studioSpeed(pk[0]) === 'Moderate' && studioSpeed(pk[3]) === 'Quick', 'speed per picture follows model size times its steps');

// Upscale: like every other model. The makers' own files first, a light one beside the best, and every license in the list.
const U = (id, mb, license, o = {}) => ({ id, label: id, family: 'esrgan-4x', repo: 'x/' + id, quant: '', need_gb: 1.1, bytes: mb * 1048576, parts: [], steps: [], fit: 'fits', license, nc: false, feature: 'upscale', ...o });
const UF = [{ id: 'esrgan-4x', about: 'Makes a picture 4 times bigger.' }], GH = { source: 'github' };
const ups = [U('x4plus', 63.9, 'bsd-3-clause', GH), U('mosr', 16.4, 'cc-by', { ...GH, need_gb: 0.7, about: 'For photos. A small, quick file.' }), U('anime', 17.1, 'bsd-3-clause', { ...GH, about: 'For drawings and anime.' }),
  U('sharp', 63.9, 'cc-by-nc-sa-4.0', { nc: true }), U('plain', 63.95, '')];
r = studio(ups, UF);
check(r.map(x => x.label + ':' + x.m.id).join() === 'Best for this computer:x4plus,Lighter:mosr,Also good:anime', `upscalers: the best for this computer, a light one and another good one (${r.map(x => x.label + ':' + x.m.id)})`);
check(r[1].reason === 'For photos. A small, quick file.' && studioWhy(r[1].m, 8) === 'Fits in your graphics card\'s memory with about 7.3 GB to spare.' && /^Makes a picture 4 times bigger\./.test(r[0].reason), `each says what it is for and why it fits (${r[1].reason})`);
check(studio(ups.slice(3), UF).map(x => x.m.id).join() === 'plain,sharp', 'among the rest a non-commercial one comes last, and is still offered');
check(studio(ups.slice(1), UF)[0].m.id === 'mosr', 'where the full one does not fit (picker.js leaves it out), the light one is the best');

// gw\picker-families.json: nobody's scores in it; every about is plain enough to show.
const famText = fs.readFileSync(path.join(__dirname, '..', 'desktop', 'gw', 'picker-families.json'), 'utf8'), fams = JSON.parse(famText).families;
check(!/"score"|"elo"|artificial ?analysis/i.test(famText), 'the model families carry no scores from a ranking site');
const labels = fams.map(f => f.label);
check(fams.filter(f => /^(image|edit)$/.test(f.feature)).every(f => f.about && !/\bGPUs?\b|\bsteps?\b|fine-tunes?|\b(larger|bigger|the small|than most)\b/i.test(f.about) && !labels.some(l => l !== f.label && !f.label.includes(l) && f.about.includes(l))),
  'image and edit descriptions use plain words and name no other model family');

// "Stronger" is a comparison of two measured ratings: with only one of them there is nothing to compare.
const L = (name, q, runs, b) => ({ name, params_b: b, quant: 'Q4_K_M', runs, quality: q, category: 'General', caps: [], date: '2026-10-01', repos: [], fit: 'good', run: 'gpu' });
const cmp = llm([L('a/One-9B', undefined, 'well', 9), L('b/Two-27B', 99, 'slowly', 27)]);
check(!cmp.some(p => p.role === 'strong') && llm([L('a/One-9B', 60, 'well', 9), L('b/Two-27B', 99, 'slowly', 27)]).length === 2, `nothing is called stronger without a rating to compare it with (${cmp.map(p => p.label)})`);

console.log(fails ? `${fails} failed` : 'all ok'); process.exit(fails ? 1 : 0);
