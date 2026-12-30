// Northstar page: which model to suggest first, for Chat & Code (llmfit's list, fit.js) and for Studio (the live search,
// picker.js). Bigger is not better by itself: a newer, smaller model often scores higher, and one that fits on the GPU
// answers far faster than a bigger one that spills into RAM. So picks are ranked by quality first, then by how fast the
// model runs on this computer and how well it fits; size only breaks a tie. Pure functions, no page: tests\rank_test.js.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
//
// Where the quality comes from:
// - Chat & Code: llmfit's own quality score (score_components.quality, 0-100). It follows llmfit's model list, which the
//   gateway refreshes from llmfit's GitHub once a week when it can (gw\fit.ps1): size tier, a per-family table of
//   public benchmark results, a bonus for newer generations and for models out in the last 9 months, and a cost for
//   heavy quantization. A model too new for that table still gets the size, generation and recency parts. One fix
//   here: llmfit rates a mixture-of-experts model (the "A3B" in "35B-A3B") by its active part alone, as if a 35B-A3B
//   were a 3B. It scores more like a dense model of about sqrt(total x active) (about 10B there), so that tier is used
//   instead. With no llmfit score (an older llmfit), the same tiers, recency and quantization rules are applied here.
// - Studio: nobody's rating. Image and Edit go by speed per picture and by how much detail the file keeps. Of two that are
//   equal there, one whose license allows paid use comes first, then the bigger model. No pick is said to be better than
//   another. For Upscale the makers' own releases come first, in
//   the order of gw\picker-families.json, with a small, quick one beside the best. The rest (Video, Music,
//   Voice) have no steps to work out a speed from, so picker.js keeps size order.
//
// The line under each pick stands on its own: what the model is good at (llmfit's category and capabilities, or the
// family's "about" in picker-families.json) and why it suits this computer (where it runs, how much of the graphics
// card's memory it uses). It never names a model that isn't on screen and claims no score that wasn't measured.
'use strict';
const Rank = (() => {
  const DAY = 864e5;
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
  const llmQuality = m => {
    const a = active(m);
    if (typeof m.quality === 'number') return m.quality + (m.moe && a && m.params_b > a ? tier(Math.sqrt(m.params_b * a)) - tier(a) : 0);
    const mo = age(m.date), size = m.moe && a ? Math.sqrt(m.params_b * a) : m.params_b;
    return tier(size) + (mo < 3 ? 3 : mo < 9 ? 1.5 : 0) + quantLoss(m.quant);
  };
  // What a slower speed or a tight fit costs, in quality points: a Slow model has to be far better to come first.
  const LLM_COST = { Fast: 0, Moderate: 8, Slow: 30 };
  const llmScore = m => llmQuality(m) - LLM_COST[speed(m)] - (m.fit === 'marginal' ? 15 : 0) - (squeezed(m) ? 10 : 0);
  const byRank = (a, b) => b.s - a.s || (a.paid || 0) - (b.paid || 0) || b.date.localeCompare(a.date) || b.size - a.size;
  const llmItem = m => ({ x: m, q: llmQuality(m), s: llmScore(m), size: m.params_b || 0, speed: speed(m), date: m.date || '' });
  // Manage > Add a model's "Best for this computer" sort.
  const compare = (a, b) => byRank(llmItem(a), llmItem(b));

  // Up to three picks with a role and a line in plain words:
  //   best    the top of the ranking.
  //   lighter the best-ranked one at most 60% of best's size: less to download, quicker, room to spare.
  //   strong  one rated higher than best (a measured rating) that runs slower here, so you can still choose it, else
  //   also    the next best of another family.
  // items: [{x, q (quality, or null when nothing measured it), s (rank score), size, speed, date, family, say(role)}].
  const LABEL = { best: 'Best for this computer', lighter: 'Lighter', strong: 'Stronger, slower', also: 'Also good' };
  function roles(items) {
    if (!items.length) return [];
    const list = items.slice().sort(byRank), best = list[0], used = new Set([best]);
    const take = f => { const it = list.find(i => !used.has(i) && f(i)); if (it) used.add(it); return it; };
    const lighter = take(i => i.size <= best.size * 0.6);
    const strong = best.q !== null ? list.filter(i => !used.has(i) && i.q !== null && i.q > best.q + 1).sort((a, b) => b.q - a.q)[0] : null;
    if (strong) used.add(strong);
    const fams = new Set([...used].map(i => i.family));
    const also = take(i => i.family === undefined || !fams.has(i.family)) || take(() => true);
    const out = [['best', best], ['lighter', lighter], ['strong', strong], ['also', also]].filter(r => r[1]).slice(0, 3);
    return out.map(([role, it]) => ({ role, label: LABEL[role], m: it.x, speed: it.speed, reason: it.say(role) }));
  }
  const n = x => x >= 10 ? Math.round(x) : Math.round(x * 10) / 10;
  const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];

  // Chat & Code, one model in plain words. What it's good at: llmfit's category and capabilities.
  function llmGood(m) {
    const c = (m.category || '').toLowerCase(), sees = (m.caps || []).includes('vision');
    if (c === 'coding') return 'Made for writing and fixing code.';
    if (c === 'reasoning') return 'Made for step-by-step thinking, like math, logic and planning.';
    if (sees) return 'Chats, helps with code, and can look at pictures you attach.';
    return 'An all-rounder for chat, writing and code.';
  }
  // Why it suits this computer: where it runs and how much of the graphics card it takes.
  function llmFits(m, sys) {
    const sp = speed(m), vram = +(sys && sys.vram_gb) || 0, mem = +m.mem || 0;
    if (m.measured > 0) return `Measured on this computer: replies come ${sp === 'Fast' ? 'quickly' : sp === 'Moderate' ? 'at a steady pace' : 'slowly'}.`;
    if (m.run === 'gpu' || m.run === 'tensor_parallel')
      return vram && mem ? `Fits fully on your graphics card (about ${n(mem)} of its ${n(vram)} GB), so replies come quickly.` : 'Fits fully on your graphics card, so replies come quickly.';
    if (m.run === 'moe_offload') return sp === 'Fast' ? 'Only a small part of it works on each word, so it stays quick even with some of it in regular memory.' : 'Part of it sits in regular memory, so replies come a little slower.';
    if (m.run === 'cpu_only') return sp === 'Moderate' ? 'Runs on the processor, which is fine for a model this small.' : 'Runs on the processor alone, so replies come slowly.';
    return 'It doesn\'t fit on your graphics card alone, so part of it runs from regular memory and replies come slowly.';
  }
  function released(d) {
    const t = Date.parse(d || ''); if (isNaN(t) || age(d) > 12) return '';
    const x = new Date(t); return `Released ${MONTHS[x.getUTCMonth()]} ${x.getUTCFullYear()}.`;
  }
  // Chat & Code: setup's picks from llmfit's list (fit.js filters out tight fits, Q1/Q2 files, embedders and remixes).
  const llm = (models, sys) => roles(models.map(m => Object.assign(llmItem(m), { family: m._family,
    say: role => [llmGood(m), released(m.date), role === 'strong' ? 'Rated more capable for harder tasks.' : '', llmFits(m, sys)].filter(Boolean).join(' ') })));

  // Studio: picks from gw\picker.ps1. Speed: the diffusion model runs once per step, so its size times its default steps is
  // a rough cost per picture; the text encoder runs once. Video families have no step list: 20 is assumed.
  function studioSpeed(p) {
    const main = Math.max(0, (p.bytes || 0) - (p.parts || []).reduce((a, x) => a + (x.bytes || 0), 0)) / 1073741824;
    const steps = (p.steps && p.steps[2]) || 20, cost = main * steps;
    return cost <= 80 ? 'Quick' : cost <= 250 ? 'Moderate' : 'Slow';
  }
  const STUDIO_COST = { Quick: 0, Moderate: 25, Slow: 60 };
  // The file in plain words: how much it was compressed to fit (Q8 and up keeps full detail). Each row says it on its own.
  function fileWords(q) {
    const l = quantLoss(q);
    if (!q) return '';
    if (l === 0) return 'This download keeps full detail.';
    if (l >= -2) return 'This download is compressed a little, with almost no loss of detail.';
    if (l >= -5) return 'This download is compressed to save space and memory, at a small cost in detail.';
    return 'This download is compressed a lot to save space and memory, so results lose some detail.';
  }
  function studioFits(p, vram) {
    if (!vram || !p.need_gb) return '';
    const spare = vram - p.need_gb;
    return spare >= 1 ? `Fits in your graphics card's memory with about ${n(spare)} GB to spare.` : 'Just fits in your graphics card\'s memory.';
  }
  // picks, the GPU memory in GB, and the families from the same search (each with about).
  // null when no pick has a step list: picker.js keeps size order.
  function studio(picks, vram, families) {
    const fam = new Map((families || []).map(f => [f.id, f]));
    const paid = p => p.nc ? 2 : p.license ? 0 : 1;   // may it be used in paid work: yes, not said, no
    if (picks.length && picks.every(p => p.feature === 'upscale')) return roles(picks.map((p, i) => ({ x: p, q: null, s: p.source === 'github' ? picks.length - i : 0, size: p.bytes || 0, speed: '', date: '', paid: paid(p),
      say: () => [p.about || (fam.get(p.family) || {}).about || '', studioFits(p, vram)].filter(Boolean).join(' ') })));
    if (!picks.some(p => (p.steps || []).length)) return null;
    return roles(picks.map(p => {
      const sp = studioSpeed(p), f = fam.get(p.family) || {};
      return { x: p, q: null, s: quantLoss(p.quant) * 4 - STUDIO_COST[sp], size: p.need_gb || 0, speed: sp, date: '', family: p.family, paid: paid(p),
        say: () => [f.about || '', fileWords(p.quant), studioFits(p, vram)].filter(Boolean).join(' ') };
    }));
  }

  return { speed, compare, llm, studio, studioSpeed, llmQuality };
})();
