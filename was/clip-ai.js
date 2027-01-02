/* Studio > Clip > Instructions: a YouTube / Instagram switch, each with its own free-text instructions
 * ("write a curiosity-driving title") and its own Max characters. Northstar sends the instructions to your Chat model
 * together with each clip's details (video title, clip title, hook, why it was picked and what is said in it) and
 * shows the answer under the clip with a Copy button. Answers are kept per platform.
 * Models can't count, so Northstar checks the result itself (length, first-person words when the instructions forbid
 * them, hashtag count; Instagram allows at most 5 hashtags), re-asks the model up to 3 times with the exact numbers,
 * and as a last resort trims whole sentences / hashtags / words so the text always fits.
 * Everything stays in this browser (localStorage). Loaded after main.js (window.NorthstarKit). */
(() => {
'use strict';

/* ----- pure helpers (no page needed: tests load them with window.clipAiFit) ----- */
// Length as most sites count it: UTF-16 units, so an emoji counts as 2. Never under-counts.
const len = s => String(s).length;
const FOR = {
  yt: { name: 'YouTube', post: 'YouTube Shorts', ph: 'e.g. Write a curiosity-driving title. No first person (I, my, me).', tagCap: 0 },
  ig: { name: 'Instagram', post: 'Instagram Reels (caption)', ph: 'e.g. Write an intriguing caption with up to 5 relevant hashtags. Hook in the first line.', tagCap: 5 }
};
// "Don't use first person" in the instructions turns on the first-person check.
const NO_I = /first[- ]?person|pronoun/i;
const FIRST = /(?:^|[^#\p{L}\p{N}_'’])(I|I['’](?:m|ve|ll|d)|[Mm]e|[Mm]y|[Mm]ine|[Mm]yself|[Ww]e|[Ww]e['’](?:re|ve|ll|d)|[Oo]urs?|[Oo]urselves)(?![\p{L}\p{N}_'’])/gu;
function firstPerson(text) {
  const found = new Set();
  for (const m of String(text).matchAll(FIRST)) found.add(m[1]);
  return [...found];
}
// Hashtag rule from the instructions: "5 hashtags" -> exactly 5, "up to 5 hashtags" -> 0..5. Platform cap on top.
const NUMS = { one: 1, two: 2, three: 3, four: 4, five: 5, six: 6, seven: 7, eight: 8, nine: 9, ten: 10 };
function tagRule(ask, w) {
  const m = String(ask).match(/(?:\b(up to|at most|max(?:imum)?(?: of)?|no more than|under)\s+)?\b(\d{1,2}|one|two|three|four|five|six|seven|eight|nine|ten)\s+(?:[\w-]+\s+){0,2}hashtags?\b/i);
  const n = m ? (+m[2] || NUMS[m[2].toLowerCase()] || 0) : 0;
  let r = { min: m && !m[1] ? n : 0, max: n };
  const cap = FOR[w] ? FOR[w].tagCap : 0;
  if (cap) r = { min: Math.min(r.min, cap), max: Math.min(r.max || cap, cap) };
  return r;
}
const tagCount = text => (String(text).match(/#[\p{L}\p{N}_]+/gu) || []).length;
// Keep only the first n hashtags.
const keepTags = (text, n) => { let i = 0; return String(text).replace(/\s*#[\p{L}\p{N}_]+/gu, t => (++i > n ? '' : t)).trim(); };
// What's wrong with an answer: { over: chars too many, words: first-person words, few: [have, min], many: [have, max] }.
function problems(text, max, noI, tags) {
  const p = {}, n = tagCount(text);
  if (max && len(text) > max) p.over = len(text) - max;
  if (noI) { const w = firstPerson(text); if (w.length) p.words = w; }
  if (tags && tags.min && n < tags.min) p.few = [n, tags.min];
  if (tags && tags.max && n > tags.max) p.many = [n, tags.max];
  return p;
}
// Make text fit `max` characters without cutting mid-word: keep the longest mix of whole sentences + trailing
// hashtags that fits; if even one sentence is too long, drop words from its end and add "…".
function fit(text, max) {
  text = String(text).trim();
  if (!max || len(text) <= max) return text;
  const m = text.match(/^([\s\S]*?)((?:\s*#[^\s#]+)+)\s*$/);
  const body = (m ? m[1] : text).trim();
  const tagBlock = m ? m[2] : '';
  const sep = /\n/.test(tagBlock.match(/^\s*/)[0]) ? '\n' : ' ';
  const tags = tagBlock.trim() ? tagBlock.trim().split(/\s+/) : [];
  const join = (b, t) => [b, t.join(' ')].filter(Boolean).join(b && t.length ? sep : '').trim();
  const sents = (body.match(/[^.!?…]+(?:[.!?…]+["'”’)\]]*|$)/g) || []).map(s => s.trim()).filter(Boolean);
  let best = '';
  for (let s = sents.length; s >= (sents.length ? 1 : 0); s--) {
    for (let t = tags.length; t >= 0; t--) {
      const c = join(sents.slice(0, s).join(' '), tags.slice(0, t));
      if (c && len(c) <= max && len(c) > len(best)) best = c;
    }
  }
  if (best) return best;
  // Even the first sentence is too long: cut it at a word, keep as many hashtags as still fit.
  for (let t = tags.length; t >= 0; t--) {
    const words = body.split(/\s+/);
    while (words.length > 3 && len(join(words.join(' ').replace(/[\s,;:–—-]+$/, '') + '…', tags.slice(0, t))) > max) words.pop();
    const b = words.join(' ').replace(/[\s,;:–—-]+$/, '') + '…', c = join(b, tags.slice(0, t));
    // Keep at least half the room for the words: drop hashtags before squeezing the sentence to a stub.
    if (len(c) <= max && (len(b) >= max / 2 || t === 0)) return c;
  }
  // One giant word: hard cut (still never over the limit).
  const cut = text.slice(0, Math.max(1, max - 1)).replace(/\s+\S*$/, '').trim();
  return (cut || text.slice(0, max - 1)) + '…';
}
window.clipAiFit = { fit, problems, len, tagRule, keepTags };

const K = window.NorthstarKit;
if (!K) return;
const { $, el, svg, IC, store, toast, copyText, itemTitle, fmtDur, renderClips, post, ensure, isReady, needFor } = K;

const IC_SPARK = svg('<path d="M12 3l1.8 4.9L19 9.7l-5.2 1.8L12 16.4l-1.8-4.9L5 9.7l5.2-1.8z"/><path d="M19 15l.8 2.2L22 18l-2.2.8L19 21l-.8-2.2L16 18l2.2-.8z"/>');
const IC_REDO = svg('<path d="M20 11a8 8 0 10-2.3 5.7"/><path d="M20 4v7h-7"/>');
const KEEP = 300;   // answers kept (newest first)
const RETRIES = 3;  // extra asks when the answer breaks a rule

// Instructions + limit per platform. The first version had one box: it becomes the YouTube one.
let sets = store.get('clipAskSets', null);
if (!sets || !sets.yt || !sets.ig) {
  sets = { yt: { ask: store.get('clipAsk', ''), max: +store.get('clipAskMax', 0) || 0 }, ig: { ask: '', max: 0 } };
  store.set('clipAskSets', sets);
}
let who = FOR[store.get('clipAskFor', 'yt')] ? store.get('clipAskFor', 'yt') : 'yt';
let ask = sets[who].ask || '', max = sets[who].max || 0;
const saveSet = () => { sets[who] = { ask, max }; store.set('clipAskSets', sets); };

// Answers: "<platform>:<clip id>" -> { text, ask, max, tries, trimmed, at } or { error }. Old answers were YouTube.
let outs = store.get('clipAskOut', {});
if (Object.keys(outs).some(k => !k.includes(':'))) {
  const o2 = {};
  for (const [k, v] of Object.entries(outs)) o2[k.includes(':') ? k : 'yt:' + k] = v;
  outs = o2; store.set('clipAskOut', outs);
}
const key = (c, w = who) => w + ':' + c.id;
const busy = new Set();                     // keys being written now
const saveOuts = () => {
  const ids = Object.keys(outs).sort((a, b) => (outs[b].at || 0) - (outs[a].at || 0));
  for (const id of ids.slice(KEEP)) delete outs[id];
  store.set('clipAskOut', outs);
};
// The old campaign brief helper kept these: drop them so they don't sit in storage forever.
try { for (const k of ['campaign', 'campaignPosted', 'campaignCaps']) localStorage.removeItem('northstar.' + k); } catch {}

/* ----- the platform switch, Instructions box and Max characters (above "Your clips") ----- */
function renderBox() {
  const ta = $('#clipAsk'); if (!ta) return;
  const mx = $('#clipAskMax'), seg = $('#clipAskFor');
  const show = () => {
    ta.value = ask; ta.placeholder = FOR[who].ph;
    if (mx) mx.value = max || '';
    if (seg) for (const b of seg.children) b.setAttribute('aria-pressed', String(b.dataset.k === who));
  };
  if (seg) {
    seg.textContent = '';
    for (const k of Object.keys(FOR)) {
      const b = el('button', null, FOR[k].name); b.type = 'button'; b.dataset.k = k;
      b.onclick = () => {
        if (k === who) return;
        clearTimeout(t); clearTimeout(t2); saveSet();
        who = k; store.set('clipAskFor', who);
        ask = sets[who].ask || ''; max = sets[who].max || 0;
        show(); renderClips();
      };
      seg.append(b);
    }
  }
  let t, t2;
  ta.oninput = () => {
    ask = ta.value; clearTimeout(t);
    t = setTimeout(() => { saveSet(); renderClips(); }, 400);
  };
  ta.onchange = () => { clearTimeout(t); ask = ta.value; saveSet(); renderClips(); };
  if (mx) {
    const setMax = () => {
      const n = Math.floor(+mx.value);
      max = n >= 10 ? Math.min(n, 5000) : 0;
      saveSet(); renderClips();
    };
    mx.oninput = () => { clearTimeout(t2); t2 = setTimeout(setMax, 400); };
    mx.onchange = () => { clearTimeout(t2); setMax(); mx.value = max || ''; };
  }
  show();
}

/* ----- one clip: build the message, ask the Chat model, check it, keep the answer ----- */
const target = m => Math.max(10, Math.floor(m * 0.85));   // ask for less than the limit: models overshoot
function message(c, s) {
  const lines = [
    `Instructions: ${s.ask.trim()}`,
    `Posting on: ${FOR[s.w].post}`,
    s.max && `HARD LIMIT: the whole reply must be ${s.max} characters or fewer, counting every letter, space, emoji and hashtag. Aim for about ${target(s.max)} characters. Keep hashtags short.`,
    FOR[s.w].tagCap && `${FOR[s.w].name} allows at most ${FOR[s.w].tagCap} hashtags.`,
    '',
    'The clip:',
    c.source && `- From the video: ${c.source}`,
    `- Clip title: ${itemTitle(c)}`,
    c.hook && `- Hook: ${c.hook}`,
    c.why && `- Why it was picked: ${c.why}`,
    c.duration && `- Length: ${fmtDur(c.duration)}`,
    c.said ? `- What is said in it:\n"""\n${String(c.said).slice(0, 6000)}\n"""` : '- (No transcript saved for this clip: work from the titles and hook.)'
  ];
  return lines.filter(x => x || x === '').join('\n');
}
function fixMessage(text, p, m) {
  const out = [];
  if (p.over) out.push(`That reply is ${len(text)} characters, which is ${p.over} over the hard limit of ${m}. Rewrite it to about ${target(m)} characters in total (spaces, emoji and hashtags count). Shorten the sentence first, and keep as many hashtags as the instructions ask for, using short one-word hashtags.`);
  if (p.words) out.push(`It also uses first-person words (${p.words.join(', ')}). Rewrite it with no I, me, my, we or our.`);
  if (p.few) out.push(`It has ${p.few[0]} hashtag${p.few[0] === 1 ? '' : 's'} but the instructions ask for ${p.few[1]}: use ${p.few[1]} short one-word hashtags.`);
  if (p.many) out.push(`It has ${p.many[0]} hashtags but at most ${p.many[1]} are allowed: use ${p.many[1]} or fewer.`);
  out.push('Reply with only the new text.');
  return out.join(' ');
}
async function chat(messages) {
  const r = await post('/llm/v1/chat/completions', {
    model: 'northstar-chat', max_tokens: 700, temperature: 0.7, top_p: 0.9, chat_template_kwargs: { enable_thinking: false }, messages
  });
  const raw = (r && r.choices && r.choices[0] && r.choices[0].message && r.choices[0].message.content) || '';
  const text = raw.replace(/<think>[\s\S]*?<\/think>/g, '').replace(/^\s*["“]|["”]\s*$/g, '').trim();
  if (!text) throw new Error('The Chat model sent back nothing. Try again.');
  return text;
}
// s = { ask, max, w } captured when the run starts, so switching platform mid-run doesn't mix them up.
async function write(c, s) {
  const m = s.max, noI = NO_I.test(s.ask), tags = tagRule(s.ask, s.w);
  const msgs = [
    { role: 'system', content: 'You write text for short social media video clips. Follow the instructions exactly, including any length limit. Reply with only the finished text, ready to paste: no intro, no quotes around it, no notes, no character count.' },
    { role: 'user', content: message(c, s) }
  ];
  let best = null, tries = 0;
  // Better = fits the limit, then no first-person words, then closer to the hashtag rule, then shorter.
  const off = p => (p.few ? p.few[1] - p.few[0] : 0) + (p.many ? p.many[0] - p.many[1] : 0);
  const worse = (a, b) => (!!a.p.over - !!b.p.over) || (!!a.p.words - !!b.p.words) || (off(a.p) - off(b.p)) || (len(a.text) - len(b.text));
  for (let i = 0; i <= RETRIES; i++) {
    let text;
    try { text = await chat(msgs); } catch (e) { if (!best) throw e; break; }
    tries++;
    const p = problems(text, m, noI, tags);
    const cand = { text, p };
    if (!p.over && !p.words && !p.few && !p.many) return { text, tries, trimmed: false };
    if (!best || worse(cand, best) < 0) best = cand;
    msgs.push({ role: 'assistant', content: text }, { role: 'user', content: fixMessage(text, p, m) });
  }
  const text = fit(tags.max ? keepTags(best.text, tags.max) : best.text, m);
  return { text, tries, trimmed: text !== best.text };
}
window.clipAiFit.write = write;   // for tests\clip_ai_e2e.js
async function runAll(list) {
  const s = { ask: ask.trim(), max, w: who };
  list = list.filter(c => !busy.has(key(c, s.w)));
  if (!list.length) return;
  if (!s.ask) { toast('Type your instructions first.', 'info', 2200); $('#clipAsk') && $('#clipAsk').focus(); return; }
  for (const c of list) busy.add(key(c, s.w));
  renderClips();
  const go = async () => {
    for (const c of list) {
      const k = key(c, s.w);
      try { outs[k] = { ...(await write(c, s)), ask: s.ask, max: s.max, at: Date.now() }; }
      catch (e) { outs[k] = { error: e.message || 'Something went wrong.', at: Date.now() }; }
      busy.delete(k); saveOuts(); renderClips();
    }
  };
  const need = needFor('clip');
  if (isReady(need)) return go();
  // The Chat model isn't loaded: switch the GPU to it first (the usual "Loading…" bar shows), then write.
  ensure(need, 'your Chat model', go);
}

/* ----- per clip: added under each clip by renderClips() in archive.js ----- */
window.clipAi = clip => {
  const wrap = el('div', 'cai');
  const o = outs[key(clip)];
  if (!ask.trim() && !o) return wrap;
  const on = busy.has(key(clip));
  if (o && o.text && !on) {
    const box = el('div', 'cai-out');
    box.append(el('pre', null, o.text));
    const row = el('div', 'cai-btns');
    const cp = el('button', 'tool'); cp.type = 'button'; cp.innerHTML = IC.copy + 'Copy'; cp.onclick = () => copyText(o.text);
    const re = el('button', 'tool'); re.type = 'button'; re.innerHTML = IC_REDO + 'Redo'; re.onclick = () => runAll([clip]);
    re.disabled = !ask.trim();
    row.append(cp, re);
    if (ask.trim() && o.ask && o.ask !== ask.trim()) row.append(el('small', 'cai-stale', 'Old instructions: tap Redo for the new ones'));
    else if (max && len(o.text) > max) row.append(el('small', 'cai-stale', 'Over the new limit: tap Redo'));
    else if (o.trimmed) row.append(el('small', 'cai-note', 'Trimmed to fit'));
    const n = len(o.text), over = max && n > max;
    const cnt = el('small', 'cai-n' + (over ? ' over' : ''), max ? `${n}/${max}` : `${n} chars`);
    cnt.title = 'Characters (spaces, emoji and hashtags count)';
    row.append(cnt);
    box.append(row);
    wrap.append(box);
    return wrap;
  }
  const b = el('button', 'cai-go'); b.type = 'button'; b.disabled = on;
  b.innerHTML = IC_SPARK + `<span>${on ? 'Writing…' : `Write ${FOR[who].name} text`}</span>`;
  b.onclick = () => runAll([clip]);
  wrap.append(b);
  if (o && o.error && !on) wrap.append(el('small', 'cai-err', o.error));
  return wrap;
};
// "All clips" button on each video's group of clips.
window.clipAiAll = list => {
  if (!ask.trim()) return null;
  const b = el('button', 'tool cai-all'); b.type = 'button';
  const n = list.filter(c => busy.has(key(c))).length;
  b.disabled = n > 0;
  b.innerHTML = IC_SPARK + (n ? `Writing ${n}…` : `Write ${FOR[who].name} text for all ${list.length}`);
  b.onclick = () => runAll(list);
  return b;
};

renderBox();
renderClips();
})();
