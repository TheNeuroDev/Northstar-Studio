// Model picks (desktop/web/fit.js) without a browser: setup's three picks and which file is downloaded.
//   node tests\fit_picks_test.js
// Checks: the picks come from rules (web/rank.js: quality and how well it runs here), not names; what isn't recommended,
// tight fits, Q1/Q2 files, code-only models and remixes of one model are left out; when nothing else is there the one that
// comes closest is still offered; the file chosen is the real model at llmfit's
// quality, never a helper file (draft heads such as dflash-*/mtp-*, vision files) or a full-size BF16 copy.
'use strict';
const fs = require('fs'), path = require('path'), vm = require('vm');
const SRC = fs.readFileSync(path.join(__dirname, '..', 'desktop', 'web', 'fit.js'), 'utf8'), RANK = fs.readFileSync(path.join(__dirname, '..', 'desktop', 'web', 'rank.js'), 'utf8');
const ctx = {}; vm.createContext(ctx); vm.runInContext(RANK + '\n' + SRC + '\nthis.Fit = Fit; this.Rank = Rank;', ctx);
const { picks, choose, mains } = ctx.Fit;
let fails = 0;
const check = (ok, what) => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); if (!ok) fails++; };
const today = new Date().toISOString().slice(0, 10), GB = 1073741824;
const M = (name, params_b, o = {}) => Object.assign({ name, params: params_b + 'B', params_b, fit: 'good', run: 'gpu', score: 50, date: today, category: 'General', caps: [], repos: ['r/' + name.split('/').pop() + '-GGUF'], quant: 'Q4_K_M' }, o);

const models = [
  M('org/Big-35B-A3B', 35, { moe: true, run: 'moe_offload', category: 'Multimodal', caps: ['vision'], repos: ['a/x', 'b/x', 'c/x'] }),
  M('fan/Big-35B-A3B-Heretic', 35, { moe: true, run: 'moe_offload', repos: ['d/x'] }),
  M('org/Huge-80B-A3B', 80, { moe: true, run: 'moe_offload', quant: 'Q2_K' }),
  M('org/Dense-70B', 70, { run: 'cpu_offload', fit: 'marginal' }),
  M('org/Coder-24B', 24, { category: 'Coding' }),
  M('org/Mid-14B', 14),
  M('org/Little-4B', 4, { repos: ['a/x', 'b/x'] }),
  M('org/Old-8B', 8, { date: '2020-01-01' }),
  M('org/Embed-1B', 1, { category: 'Embedding' })];
const top = picks(models);
check(top.map(p => p.role).join() === 'best,lighter,also', `picks: best for this PC, a lighter one, another good one (${top.map(p => p.role)})`);
check(top[0].m.name === 'org/Big-35B-A3B' && top[0].label === 'Best for this computer', `best is the strongest all-rounder that runs well, the original not the remix (${top[0].m.name})`);
check(top[1].m.name === 'org/Mid-14B', `lighter is at most 60% of its size, a code-only model is left out (${top[1] && top[1].m.name})`);
check(top[2].m.name === 'org/Little-4B', `the small one is next (${top[2] && top[2].m.name})`);
check(top.every(p => p.reason && /\.$/.test(p.reason)), 'every pick says why, in a sentence');
// Bigger is not better by itself: a newer 9B on the GPU beats an older dense 32B that spills into RAM.
const by = picks([M('org/Old-32B', 32, { run: 'cpu_offload', quality: 90, date: new Date(Date.now() - 200 * 864e5).toISOString().slice(0, 10) }), M('org/Fresh-9B', 9, { quality: 84 })]);
check(by[0].m.name === 'org/Fresh-9B' && ctx.Rank.runs(by[0].m) === 'well' && !/32B|than/.test(by[0].reason), `a newer 9B that fits comes before an older 32B that doesn't (${by[0].m.name}: ${by[0].reason})`);
check(!top.some(p => /Huge|Dense|Embed/.test(p.m.name)), 'a Q2 file, a tight fit and an embedding model are never picked');
check(picks([M('org/Only-7B', 7)]).length === 1, 'a PC with one choice gets one pick');
check(picks([]).length === 0, 'an empty list means no picks');
// Nothing fits well: never an empty result.
const tight = picks([M('org/A-30B', 30, { fit: 'marginal' }), M('org/B-14B', 14, { fit: 'marginal' })]);
check(tight.length === 2 && tight[0].label === 'Best for this computer' && tight.every(p => ctx.Rank.runs(p.m) === 'slowly'), 'only tight fits: they are offered, as Runs, but slowly');
const no = picks([M('org/A-70B', 70, { fit: 'marginal', run: 'cpu_offload' }), M('org/B-32B', 32, { fit: 'marginal', run: 'cpu_offload' }), M('org/Embed-1B', 1, { category: 'Embedding' })]);
check(no.length === 1 && no[0].m.name === 'org/B-32B' && no[0].label === 'Closest fit' && ctx.Rank.runs(no[0].m) === 'no', `nothing is recommended: the one that asks the least, and it says so (${no.map(p => p.label + ' ' + p.m.name)})`);
// The server's own label counts more than the older fit fields.
const own = picks([M('org/A-30B', 30, { runs: 'no', quality: 95 }), M('org/B-14B', 14, { runs: 'well', fit: 'marginal', quality: 80 }), M('org/C-9B', 9, { runs: 'slowly', quality: 84 })]);
check(own.map(p => p.m.name).join() === 'org/B-14B,org/C-9B', `the server's label decides: not recommended is left out, what runs well comes first (${own.map(p => p.m.name)})`);

check(!/tok\/s|\bFast\b/.test(SRC.replace(/\/\/.*$/gm, '')), 'no speed that nobody measured is shown anywhere');

// The repo from the bug: a full-size copy and draft-head helper files sort before the real model files.
const repo = [{ path: 'Big-35B-A3B-BF16.gguf', bytes: 105 * GB }, { path: 'dflash-Big-35B-A3B-Q4_K_M.gguf', bytes: GB / 5 }, { path: 'dflash-Big-35B-A3B-Q8_0.gguf', bytes: GB / 2 },
  { path: 'mtp-Big-35B-A3B-BF16.gguf', bytes: 3.5 * GB }, { path: 'mtp-Big-35B-A3B-Q4_K.gguf', bytes: 1.5 * GB }, { path: 'mmproj-F16.gguf', bytes: GB },
  { path: 'Big-35B-A3B-Q4_K_M.gguf', bytes: 21 * GB }, { path: 'Big-35B-A3B-Q6_K.gguf', bytes: 28 * GB }, { path: 'Big-35B-A3B-Q8_0.gguf', bytes: 36 * GB }];
check((choose(repo, 'Q4_K_M') || {}).path === 'Big-35B-A3B-Q4_K_M.gguf', `the real Q4_K_M file is chosen, not the 0.2 GB dflash file (${(choose(repo, 'Q4_K_M') || {}).path})`);
check(!mains(repo).some(f => /^(dflash|mtp|mmproj)-/.test(f.path)), 'helper files never show as a model file');
check(mains([{ path: 'Model-MTP-Q4_K_M.gguf', bytes: GB }]).length === 1, 'a model that only has MTP in its own name is still a model');
check((choose(repo, 'Q5_K_M') || {}).path === 'Big-35B-A3B-Q4_K_M.gguf', 'a quality that is missing falls back to Q4_K_M');
check(choose([{ path: 'X-BF16.gguf', bytes: 60 * GB }, { path: 'dflash-X-Q4_K_M.gguf', bytes: GB }], 'Q4_K_M') === null, 'only a full-size copy and helpers: nothing is chosen');
const split = [{ path: 'Q6_K/Big-Q6_K-00001-of-00002.gguf', bytes: 15 * GB }, { path: 'Q6_K/Big-Q6_K-00002-of-00002.gguf', bytes: 13 * GB }, { path: 'Big-Q6_K_L.gguf', bytes: 29 * GB }];
check((choose(split, 'Q6_K') || {}).path === 'Q6_K/Big-Q6_K-00001-of-00002.gguf', 'a split file is chosen by its first part, Q6_K not Q6_K_L');

console.log(fails ? `${fails} failed` : 'all ok'); process.exit(fails ? 1 : 0);
