// Northstar page: which model to suggest first, for Chat & Code (llmfit's list, fit.js) and for Studio (the live search,
// picker.js). Bigger is not better by itself: a newer, smaller model often scores higher, and one that fits on the GPU
// answers far faster than a bigger one that spills into RAM. So picks are ranked by quality first, then by how fast the
// model runs on this computer and how well it fits; size only breaks a tie. Pure functions, no page: tests\rank_test.js.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
//
// Where the quality comes from:
// - Chat & Code: llmfit's own quality score (score_components.quality, 0-100). llmfit keeps it current with each model
//   list: size tier, a per-family table of public benchmark results, a bonus for newer generations and for models out
//   in the last 9 months, and a cost for heavy quantization. One fix here: llmfit rates a mixture-of-experts model (the
//   "A3B" in "35B-A3B") by its active part alone, as if a 35B-A3B were a 3B. It scores more like a dense model of about
//   sqrt(total x active) (about 10B there), so that tier is used instead. With no llmfit score (an older llmfit), the
//   same tiers, recency and quantization rules are applied here.
// - Studio: STUDIO below, one line per model family in gw\picker-families.json. Scores are Elo points from Artificial
//   Analysis's open-weights arenas (artificialanalysis.ai/image/leaderboard, text-to-image and editing; FLUX.2 dev = 1000),
//   checked 2026-12-24. A family the arena doesn't list has an estimate, marked est. A family missing here (a new entry
//   in picker-families.json) is ranked by speed and size alone, and Music, Voice and upscalers keep size order. Update
//   this table when you add a family or when the arena moves.
'use strict';
const Rank = (() => {
  const DAY = 864e5;
  const STUDIO = {
    // feature image
    'z-image-turbo': { elo: 935, date: '2025-12' },
    'flux2-klein-9b': { elo: 929, date: '2026-01' },
    'flux2-klein-4b': { elo: 835, date: '2026-01' },
    'z-image': { elo: 925, date: '2026-01', est: true },
    'chroma': { elo: 800, date: '2025-07', est: true },
    'sdxl': { elo: 700, date: '2023-07', est: true },
    // feature edit
    'flux2-klein-9b-edit': { elo: 1009, date: '2026-01' },
    'flux2-klein-4b-edit': { elo: 935, date: '2026-01' },
    'qwen-image-edit-2511': { elo: 990, date: '2025-11', est: true },
    'flux1-kontext': { elo: 900, date: '2025-06', est: true },
    // feature video (no open-weights video arena scores these yet: all estimates, newer and bigger Wan first)
    'wan22-t2v-a14b': { elo: 1000, date: '2025-07', est: true },
    'wan22-i2v-a14b': { elo: 1000, date: '2025-07', est: true },
    'wan22-ti2v-5b': { elo: 900, date: '2025-07', est: true },
    'wan21-t2v-1-3b': { elo: 800, date: '2025-02', est: true }
  };

  // llmfit's quality tiers by parameter count and its quantization costs (llmfit-core fit.rs quality_score and
  // models.rs quant_quality_penalty), for the mixture-of-experts fix and for an llmfit that sends no quality score.
  const tier = b => b < 1 ? 30 : b < 3 ? 45 : b < 7 ? 60 : b < 10 ? 75 : b < 20 ? 82 : b < 40 ? 89 : 95;
  const QUANT = [[/(^|[^A-Z0-9])(F32|F16|BF16|Q8|MXFP|FP8)/i, 0], [/Q6/i, -1], [/Q5/i, -2], [/Q4|NVFP4|4bit/i, -5], [/Q3/i, -8], [/Q2|Q1|2bit/i, -12]];
  const quantLoss = q => { for (const [re, v] of QUANT) if (re.test(q || '')) return v; return 0; };
  const active = m => { const a = /[-_ ]A(\d+(?:\.\d+)?)B(?![a-z])/i.exec(m.name || ''); return a ? +a[1] : null; };
  const age = d => { const t = Date.parse(d || ''); return isNaN(t) ? Infinity : (Date.now() - t) / (30.44 * DAY); };   // months
  const squeezed = m => /^I?Q[12]/i.test(m.quant || '');

  // Speed in plain words, from where the model runs, not from llmfit's tok/s guess: that is a formula, and it said 8 tok/s
  // for a 35B MoE model that a 12 GB card really ran at over 30. A MoE model reads only its active part for each word, so a
  // small active part stays quick even with the rest in RAM. A dense model that spills into RAM, or a big one on the CPU
  // alone, is slow. A speed you measured (llmfit bench, measured) wins over all of that.
  function speed(m) {
    if (m.measured > 0) return m.measured >= 20 ? 'Fast' : m.measured >= 7 ? 'Moderate' : 'Slow';
    if (m.run === 'gpu' || m.run === 'tensor_parallel') return 'Fast';
    if (m.run === 'moe_offload') { const a = active(m); return a !== null && a <= 5 ? 'Fast' : 'Moderate'; }
    if (m.run === 'cpu_only') return (active(m) || m.params_b) <= 4 ? 'Moderate' : 'Slow';
    return 'Slow';
  }
  const STEP = { Fast: 0, Quick: 0, Moderate: 1, Slow: 2 };
  const llmQuality = m => {
    const a = active(m);
    if (typeof m.quality === 'number') return m.quality + (m.moe && a && m.params_b > a ? tier(Math.sqrt(m.params_b * a)) - tier(a) : 0);
    const mo = age(m.date), size = m.moe && a ? Math.sqrt(m.params_b * a) : m.params_b;
    return tier(size) + (mo < 3 ? 3 : mo < 9 ? 1.5 : 0) + quantLoss(m.quant);
  };
  // What a slower speed or a tight fit costs, in quality points: a Slow model has to be far better to come first.
  const LLM_COST = { Fast: 0, Moderate: 8, Slow: 30 };
  const llmScore = m => llmQuality(m) - LLM_COST[speed(m)] - (m.fit === 'marginal' ? 15 : 0) - (squeezed(m) ? 10 : 0);
  const llmItem = m => ({ x: m, q: llmQuality(m), s: llmScore(m), size: m.params_b || 0, speed: speed(m), date: m.date || '',
    short: m.params || (m.params_b + 'B'), why: slowLlm(m) });
  function slowLlm(m) {
    if (m.fit === 'marginal') return 'only just fits in memory';
    if (m.run === 'cpu_offload') return 'spills into RAM here, so it answers slowly';
    if (m.run === 'cpu_only') return 'runs on the processor alone here, so it answers slowly';
    if (m.run === 'moe_offload') return 'keeps part of itself in RAM here, so it answers slower';
    return 'answers slower here';
  }
  const byRank = (a, b) => b.s - a.s || b.date.localeCompare(a.date) || b.size - a.size;
  // Manage > Add a model's "Best for this computer" sort.
  const compare = (a, b) => byRank(llmItem(a), llmItem(b));

  // Up to three picks with a role and a reason in plain words:
  //   best    the top of the ranking.
  //   lighter the best-ranked one at most 60% of best's size: less to download, quicker, room to spare.
  //   strong  one that scores higher than best but runs slower here (so you can still choose it), else
  //   also    the next best of another family.
  // items: [{x, q (quality or null), s (rank score), size, speed, date, short, family, why (why it's slower)}].
  const LABEL = { best: 'Best for this computer', lighter: 'Lighter', strong: 'Stronger, slower', also: 'Also good' };
  function roles(items, kind) {
    if (!items.length) return [];
    const list = items.slice().sort(byRank), best = list[0], used = new Set([best]);
    const take = f => { const it = list.find(i => !used.has(i) && f(i)); if (it) used.add(it); return it; };
    const lighter = take(i => i.size <= best.size * 0.6);
    const strong = best.q !== null ? list.filter(i => !used.has(i) && i.q !== null && i.q > best.q + 1).sort((a, b) => b.q - a.q)[0] : null;
    if (strong) used.add(strong);
    const fams = new Set([...used].map(i => i.family));
    const also = take(i => i.family === undefined || !fams.has(i.family)) || take(() => true);
    const out = [['best', best], ['lighter', lighter], ['strong', strong], ['also', also]].filter(r => r[1]).slice(0, 3);
    return out.map(([role, it]) => ({ role, label: LABEL[role], m: it.x, speed: it.speed, reason: reason(role, it, best, list, kind) }));
  }
  const cap = s => s.charAt(0).toUpperCase() + s.slice(1);
  function reason(role, it, best, list, kind) {
    const llm = kind === 'llm';
    if (role === 'best') {
      // Against the biggest one it beat: why a smaller model comes first.
      const big = list.filter(i => i !== it && i.size > it.size * 1.05).sort((a, b) => b.size - a.size)[0];
      if (!big) return llm ? 'The strongest model that runs well on this computer.' : 'The best-rated model that fits this computer.';
      const parts = [];
      if (it.date && big.date && (Date.parse(it.date) - Date.parse(big.date)) / DAY >= 90) parts.push('newer');
      if (STEP[it.speed] < STEP[big.speed]) parts.push('faster here');
      const known = it.q !== null && big.q !== null, q = known && it.q >= big.q ? (it.q > big.q + 1 ? 'scores higher' : 'scores about as high') : '';
      if (q) return parts.length ? `${cap(parts.join(' and '))} than the ${big.short}, and it ${q}.` : `${cap(q)} than the ${big.short}, and it's smaller.`;
      if (parts.length) return `${cap(parts.join(' and '))} than the ${big.short}${known ? `, which scores a little higher but ${big.why}` : ''}.`;
      return llm ? 'The best balance of quality and speed on this computer.' : 'The best balance of quality and speed for this computer.';
    }
    if (role === 'lighter') {
      const pct = Math.round(it.size / best.size * 100), close = it.q !== null && best.q !== null && it.q >= best.q - 2;
      return `About ${pct}% of the size of the best pick, so it downloads quicker${llm ? ' and answers faster' : ' and leaves more room on the GPU'}.${close ? ' Scores nearly as high.' : ''}`;
    }
    if (role === 'strong') return `Scores higher than the best pick, but it ${it.why}.`;
    return llm ? 'Another good choice from a different model family.' : 'Another good choice of a different kind.';
  }

  // Chat & Code: setup's picks from llmfit's list (fit.js filters out tight fits, Q1/Q2 files, embedders and remixes).
  const llm = models => roles(models.map(llmItem).map((it, i) => Object.assign(it, { family: models[i]._family })), 'llm');

  // Studio: picks from gw\picker.ps1. Speed: the diffusion model runs once per step, so its size times its default steps is
  // a rough cost per picture; the text encoder runs once. Video families have no step list: 20 is assumed.
  function studioSpeed(p) {
    const main = Math.max(0, (p.bytes || 0) - (p.parts || []).reduce((a, x) => a + (x.bytes || 0), 0)) / 1073741824;
    const steps = (p.steps && p.steps[2]) || 20, cost = main * steps;
    return cost <= 80 ? 'Quick' : cost <= 250 ? 'Moderate' : 'Slow';
  }
  const STUDIO_COST = { Quick: 0, Moderate: 25, Slow: 60 };
  const studioWhy = { Quick: 'needs more GPU memory', Moderate: 'takes longer for each one', Slow: 'takes much longer for each one' };
  // null when no pick's family is in STUDIO (Music, Voice, upscalers, a family not rated yet): picker.js keeps size order.
  function studio(picks) {
    if (!picks.some(p => STUDIO[p.family])) return null;
    const known = picks.map(p => STUDIO[p.family]).filter(Boolean).map(r => r.elo).sort((a, b) => a - b), mid = known[Math.floor(known.length / 2)];
    return roles(picks.map(p => {
      const r = STUDIO[p.family], sp = studioSpeed(p), q = r ? r.elo + quantLoss(p.quant) * 4 : null;
      return { x: p, q, s: (q === null ? mid : q) - STUDIO_COST[sp], size: p.need_gb || 0, speed: sp, date: r ? r.date : '', family: p.family,
        short: p.label + (p.quant ? ' ' + p.quant : ''), why: studioWhy[sp] };
    }), 'studio');
  }

  return { speed, compare, llm, studio, studioSpeed, llmQuality, STUDIO };
})();
