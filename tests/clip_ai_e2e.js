// Clip > Instructions for AI: the page files are served, the old campaign files are gone, the length/first-person
// checks and the trim work offline, and (when the Chat model is loaded) clip-ai.js's own write() gets text back for
// the newest clip that is under the Max characters limit.
//   node tests\clip_ai_e2e.js [baseUrl]      (default: publicUrl from northstar.config.json)
const fs = require('fs'), path = require('path'), vm = require('vm');
const cfg = JSON.parse(fs.readFileSync(path.join(__dirname, '..', 'northstar.config.json'), 'utf8').replace(/^﻿/, ''));
const base = (process.argv[2] || process.env.NORTHSTAR_URL || cfg.publicUrl).replace(/\/$/, '');
const ok = (c, m) => { console.log((c ? 'ok   ' : 'FAIL ') + m); if (!c) process.exitCode = 1; };
const src = fs.readFileSync(path.join(__dirname, '..', 'desktop', 'web', 'clip-ai.js'), 'utf8');
// Load clip-ai.js with a tiny stand-in for the page's NorthstarKit (main.js). post() goes to the live gateway.
function load(kit) {
  const window = { NorthstarKit: kit };
  vm.runInNewContext(src, { window, localStorage: { removeItem() {} }, console });
  return window.clipAiFit;
}
(async () => {
  // ---- offline: fit() and problems() ----
  const { fit, problems, len } = load(undefined);
  const long = 'Nobody expected the quiet kid to stand up and say this in front of the whole school. Watch till the end. #school #speech #viral #motivation #shorts';
  for (const m of [100, 60, 30, 12]) {
    const f = fit(long, m);
    ok(len(f) <= m, `fit ${m}: ${len(f)} chars: ${JSON.stringify(f)}`);
    ok(long.includes(f.replace(/…$/, '').split(/\s+/).pop()) || f.endsWith('…'), `fit ${m}: no word cut in half`);
  }
  ok(fit(long, 100) === 'Nobody expected the quiet kid to stand up and say this in front of the whole school. #school #speech', 'fit 100 keeps a whole sentence + whole hashtags');
  ok(fit('Short one. #a #b', 100) === 'Short one. #a #b', 'under the limit: unchanged');
  ok(fit('A tale.\n#one #two #three', 14) === 'A tale.\n#one', 'keeps the newline before hashtags');
  ok(problems('I love my dog #me', 0, true).words.join() === 'I,my', 'first person found (hashtags ignored)');
  ok(!problems('Iceland trip memories #mine', 0, true).words, 'no false hits inside words or hashtags');
  ok(problems('x'.repeat(105), 100, false).over === 5, 'over by 5');
  const { tagRule, keepTags } = load(undefined);
  const tr = (a, w) => JSON.stringify(tagRule(a, w));
  ok(tr('an intriguing description with 5 relevant hashtags', 'yt') === '{"min":5,"max":5}', '"5 relevant hashtags" = exactly 5');
  ok(tr('add up to 3 hashtags', 'yt') === '{"min":0,"max":3}' && tr('add hashtags', 'yt') === '{"min":0,"max":0}', '"up to 3" = at most 3; no number = no rule');
  ok(tr('caption with 8 hashtags', 'ig') === '{"min":5,"max":5}' && tr('a caption', 'ig') === '{"min":0,"max":5}', 'Instagram caps hashtags at 5');
  ok(problems('Nice. #a #b', 0, false, { min: 5, max: 5 }).few.join() === '2,5', 'too few hashtags found');
  ok(problems('Nice. #a #b #c', 0, false, { min: 0, max: 2 }).many.join() === '3,2', 'too many hashtags found');
  ok(keepTags('Nice. #a #b #c #d #e #f', 5) === 'Nice. #a #b #c #d #e', 'extra hashtags dropped');

  // ---- live page files ----
  for (const f of ['/clip-ai.js', '/clip-ai.css']) ok((await fetch(base + f)).status === 200, f + ' served');
  ok((await fetch(base + '/campaign.js')).status !== 200, '/campaign.js no longer served');
  const html = await (await fetch(base + '/')).text();
  ok(html.includes('id="clipAsk"') && html.includes('id="clipAskMax"') && !html.includes('campBox'), 'Instructions box + Max characters on the page');
  const live = await (await fetch(base + '/clip-ai.js')).text();
  ok(live.includes('clipAskMax'), 'live clip-ai.js has the Max characters code');

  // ---- live AI: clip-ai.js's write() with the real Chat model ----
  const st = await (await fetch(base + '/gw/status')).json();
  if (!(st.engine === 'llm' && st.ready)) { console.log(`skip AI call: the Chat model isn't loaded (engine=${st.engine})`); return; }
  const g = await (await fetch(base + '/gw/gallery')).json();
  const c = (g.items || []).find(x => x.mode === 'clip');
  if (!c) { console.log('skip AI call: no clips yet'); return; }
  const MAX = 100;
  const ask = 'Write an intriguing description with 5 relevant hashtags. The whole description must strictly be under 100 characters including the hashtags. Don’t use first person pronouns, I, my, me';
  const mem = { clipAsk: ask, clipAskMax: MAX, clipAskOut: {} };
  const post = async (u, body) => (await fetch(base + u, { method: 'POST', headers: { 'Content-Type': 'application/json', Origin: base }, body: JSON.stringify(body) })).json();
  const noop = () => {};
  const api = load({ $: () => null, el: noop, svg: noop, IC: {}, toast: noop, copyText: noop, renderClips: noop, ensure: noop,
    isReady: () => true, needFor: noop, itemTitle: x => x.prompt, fmtDur: s => s + 's', post,
    store: { get: (k, d) => (k in mem ? mem[k] : d), set: (k, v) => { mem[k] = v; } } });
  const runs = [{ ask, max: MAX, w: 'yt' }, { ask: 'Write a curiosity-driving title. No first person (I, my, me).', max: MAX, w: 'yt' },
    { ask: 'Write an intriguing caption with up to 5 relevant hashtags. Hook in the first line. No first person.', max: 0, w: 'ig' }];
  for (let i = 1; i <= runs.length; i++) {
    const s = runs[i - 1], MAX = s.max || Infinity;
    const t0 = Date.now();
    const r = await api.write(c, s);
    if (s.w === 'ig') ok((r.text.match(/#[\p{L}\p{N}_]+/gu) || []).length <= 5, 'Instagram: 5 hashtags or fewer');
    ok(len(r.text) <= MAX, `run ${i}: ${len(r.text)}/${MAX} in ${((Date.now() - t0) / 1000).toFixed(1)}s, ${r.tries} ask(s)${r.trimmed ? ', trimmed' : ''}: ${JSON.stringify(r.text)}`);
    const w = problems(r.text, 0, true).words, tg = (r.text.match(/#[\p{L}\p{N}_]+/gu) || []).length;
    console.log(`     ${w ? 'note: first-person words left: ' + w.join(', ') : 'no first-person words'}; ${tg} hashtags`);
  }
})().catch(e => { console.log('FAIL ' + e.message); process.exitCode = 1; });
