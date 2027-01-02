// Northstar page: Chat: markdown renderer md() and the chat view.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
/* ---------------- markdown (escaped first, so model output can't inject HTML) ---------------- */
function mdInline(s) {
  const codes = [];
  s = s.replace(/`([^`\n]+)`/g, (_, c) => { codes.push(c); return '\u0000' + (codes.length - 1) + '\u0000'; });
  s = esc(s);
  s = s.replace(/\[([^\]\n]+)\]\((https?:\/\/[^\s)]+)\)/g, (_, t, u) => `<a href="${u}" target="_blank" rel="noopener noreferrer">${t}</a>`);
  s = s.replace(/(^|[\s(])(https?:\/\/[^\s<)]+[^\s<).,;:!?])/g, (_, p, u) => `${p}<a href="${u}" target="_blank" rel="noopener noreferrer">${u}</a>`);
  s = s.replace(/\*\*([^*\n]+)\*\*/g, '<strong>$1</strong>').replace(/__([^_\n]+)__/g, '<strong>$1</strong>');
  s = s.replace(/(^|[^*\w])\*([^*\n]+)\*(?!\w)/g, '$1<em>$2</em>').replace(/(^|[^_\w])_([^_\n]+)_(?!\w)/g, '$1<em>$2</em>');
  s = s.replace(/~~([^~\n]+)~~/g, '<del>$1</del>');
  return s.replace(/\u0000(\d+)\u0000/g, (_, i) => '<code>' + esc(codes[+i]) + '</code>');
}
function md(src) {
  // U+2028/U+2029 count as line ends for \s but not for '.', which once made a list line match the outer
  // test and fail the inner one: no progress, an endless loop, and a frozen page. Treat them as newlines.
  const lines = String(src || '').replace(/\r\n?|[\u2028\u2029]/g, '\n').split('\n');
  let out = '', i = 0, last = -1;
  const isTableSep = l => /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?\s*$/.test(l);
  const cells = l => l.trim().replace(/^\||\|$/g, '').split('|').map(c => mdInline(c.trim()));
  while (i < lines.length) {
    // safety net: if a branch ever fails to consume its line, print it as text instead of looping forever
    if (i === last) { out += '<p>' + mdInline(lines[i]) + '</p>'; i++; continue; }
    last = i;
    const l = lines[i];
    const fence = l.match(/^\s*(```+|~~~+)\s*([\w+#.-]*)/);
    if (fence) {
      const close = fence[1]; const lang = fence[2] || ''; const body = []; i++;
      while (i < lines.length && !lines[i].trim().startsWith(close)) body.push(lines[i++]);
      i++;
      out += `<div class="code"><div class="code-head"><span>${esc(lang || 'text')}</span><button type="button" data-code>${IC.copy}Copy</button></div><pre><code>${esc(body.join('\n'))}</code></pre></div>`;
      continue;
    }
    if (!l.trim()) { i++; continue; }
    let m;
    if ((m = l.match(/^(#{1,6})\s+(.*)$/))) { const n = Math.min(4, m[1].length); out += `<h${n}>${mdInline(m[2])}</h${n}>`; i++; continue; }
    if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(l)) { out += '<hr>'; i++; continue; }
    if (l.includes('|') && i + 1 < lines.length && isTableSep(lines[i + 1])) {
      const head = cells(l); i += 2; let rows = '';
      while (i < lines.length && lines[i].includes('|') && lines[i].trim()) { rows += '<tr>' + cells(lines[i]).map(c => `<td>${c}</td>`).join('') + '</tr>'; i++; }
      out += `<div class="tbl"><table><thead><tr>${head.map(c => `<th>${c}</th>`).join('')}</tr></thead><tbody>${rows}</tbody></table></div>`;
      continue;
    }
    if (/^\s*>/.test(l)) {
      const q = []; while (i < lines.length && /^\s*>/.test(lines[i])) q.push(lines[i++].replace(/^\s*>\s?/, ''));
      out += '<blockquote>' + md(q.join('\n')) + '</blockquote>'; continue;
    }
    if ((m = l.match(/^(\s*)([-*+]|\d+[.)])\s+/))) {
      const ordered = /\d/.test(m[2]); const items = []; let cur = null;
      while (i < lines.length) {
        const x = lines[i], mm = x.match(/^(\s*)([-*+]|\d+[.)])\s+(.*)$/);
        if (mm && mm[1].length <= m[1].length + 1) { cur = [mm[3]]; items.push(cur); i++; continue; }
        if (x.trim() && cur && (/^\s{2,}/.test(x) || !/^\S/.test(x))) { cur.push(x.replace(/^\s{2,4}/, '')); i++; continue; }
        if (!x.trim() && cur && i + 1 < lines.length && /^\s+([-*+]|\d+[.)])\s+|^\s{2,}\S/.test(lines[i + 1])) { cur.push(''); i++; continue; }
        break;
      }
      const tag = ordered ? 'ol' : 'ul', start = ordered ? parseInt(m[2], 10) : 1;
      out += `<${tag}${ordered && start !== 1 ? ` start="${start}"` : ''}>` + items.map(it => '<li>' + (it.length > 1 ? md(it.join('\n')) : mdInline(it[0])) + '</li>').join('') + `</${tag}>`;
      continue;
    }
    const para = [];
    while (i < lines.length && lines[i].trim() && !/^(#{1,6}\s|\s*```|\s*~~~|\s*>|\s*([-*+]|\d+[.)])\s+)/.test(lines[i]) && !(lines[i].includes('|') && i + 1 < lines.length && isTableSep(lines[i + 1]))) para.push(lines[i++]);
    if (!para.length) { para.push(lines[i++]); }
    out += '<p>' + para.map(mdInline).join('<br>') + '</p>';
  }
  return out;
}
document.addEventListener('click', e => {
  const b = e.target.closest('[data-code]'); if (!b) return;
  const code = b.closest('.code')?.querySelector('pre code')?.textContent; if (code == null) return;   // read from the block itself: no copy kept per render
  navigator.clipboard?.writeText(code).then(() => { b.innerHTML = IC.copy + 'Copied'; setTimeout(() => { b.innerHTML = IC.copy + 'Copy'; }, 1400); }, () => toast('Could not copy', 'error'));
});

/* ---------------- chat ---------------- */
const PRESETS = [
  ['general', 'General', 'A candid, capable assistant.', "You are " + BRAND.appName + ", a capable, candid assistant running privately on the user's own computer. Answer directly and completely. Use Markdown when it helps (headings, lists, tables, code blocks)."],
  ['prompts', 'Prompt writer', 'Writes prompts for Studio. "Use in Studio" picks them up.', "You write prompts for " + BRAND.appName + " Studio's generators: images, image edits, voice and music (style tags plus lyrics with [verse]/[chorus] sections). When asked for a prompt, reply with the prompt alone in one fenced code block labelled prompt, then at most one short line of notes. Be vivid and concrete: subject, setting, light, lens, mood, style."],
  ['coder', 'Coder', 'Working code first, short explanations.', 'You are a senior software engineer. Give correct, complete, runnable code first, then a brief explanation. Prefer minimal diffs when changing existing code. Say when you are unsure.'],
  ['custom', 'Custom', 'Your own instructions below.', '']
];
const CHAT_IDEAS = [
  'Write a cinematic image prompt for a rainy neon night market',
  'Explain how mixture-of-experts language models work',
  'Draft lyrics for a melancholy synth-pop song about leaving a city',
  'Give me a weekly workout plan with no equipment',
  'What should I look for when buying a used electric car?',
  'Write a short horror story that takes place in a lighthouse',
  'Help me name a small coffee roastery',
  'Summarise the trade-offs between Rust and Go for a CLI tool'
];
const Chat = (() => {
  const C = { list: [], cur: null, streaming: null, propsAt: 0, nctx: 0, vision: null, audio: null, attach: [], editFrom: null, loaded: false, saveT: null, modelWait: null, queued: null, tap: null };
  // Talk mode (talk.js): the answer is read aloud, so ask for speech, not a document.
  const TALK_PROMPT = 'The user is talking to you out loud and your reply is spoken by a voice. Answer in short, natural spoken sentences. No Markdown, lists, tables, emoji or code unless the user asks for them; say numbers and symbols the way a person would.';
  const newId = () => 'c_' + Date.now().toString(36) + Math.random().toString(36).slice(2, 8);
  const mid = () => 'm' + Math.random().toString(36).slice(2, 10);
  const pref = store.get('chatPrefs', { think: false, preset: 'general', temp: 0.7 });
  // Long-term memory: notes kept on the host PC (/gw/memory) and given to the model at the start of every answer.
  const Mem = { enabled: true, auto: true, items: [], q: '' };
  // Topics, in the order the memory sheet shows them. Same keys as gw\memory.ps1 $MemoryTopics.
  const MEM_TOPICS = [['about', 'About you'], ['prefs', 'Preferences'], ['projects', 'Projects'], ['other', 'Other']];
  const MEM_TOPIC_KEYS = MEM_TOPICS.map(t => t[0]);
  const MEM_FROM = { you: 'added by you', auto: 'saved by Chat', code: 'saved by Code', chat: 'saved in Chat' };   // chat: notes from before Dec 2026
  // Saving by itself (memory "auto", shared with Code): the model ends a reply with [remember: …]; the page saves it and hides the tag.
  // The tag may name a topic: [remember prefs: …]. No topic, or one we don't know, files the note under Other.
  const MEM_TAG = /^[ \t]*\[remember(?:[ \t]+([a-z]+))?:\s*([^\]\n]{1,1000})\][ \t]*$/gim;
  const memTags = t => { const notes = []; const text = (t || '').replace(MEM_TAG, (_, k, n) => { notes.push({ text: n.trim(), topic: MEM_TOPIC_KEYS.includes((k || '').toLowerCase()) ? k.toLowerCase() : 'other' }); return ''; }).replace(/\n?[ \t]*\[remember[^\]\n]*$/i, '').trimEnd(); return { text, notes }; };
  const REMEMBER_RE = /^\s*(?:please\s+remember(?:\s+that)?|remember\s+(?:that|this)|remember|don'?t\s+forget(?:\s+that)?)\s*[:,\-]\s*([\s\S]+)$|^\s*(?:please\s+remember|remember\s+that|don'?t\s+forget\s+that)\s+([\s\S]+)$/i;   // "Remember that …", "Remember: …", "Please remember …"; not "Remember when …" or a question
  async function memLoad() {
    try { const r = await req('/gw/memory'); Mem.enabled = r.enabled !== false; Mem.auto = r.auto !== false; Mem.items = r.items || []; } catch { /* older gateway: chat works without memory */ }
    renderMem();
  }
  function memPrompt() {
    if (!Mem.enabled) return '';
    const out = [];
    if (Mem.items.length) {
      const parts = MEM_TOPICS.map(([k, label]) => { const its = Mem.items.filter(x => (x.topic || 'other') === k); return its.length ? label + ':\n' + its.map(x => '- ' + x.text).join('\n') : ''; }).filter(Boolean);
      out.push('Things to remember about the user (saved from earlier chats, shared with Northstar Code). Use them when they are relevant; do not list them unless asked.\n' + parts.join('\n'));
    }
    if (Mem.auto) out.push('When the user tells you something worth keeping for future chats (a preference, a decision, a fact about them or their projects), end your reply with one line: [remember TOPIC: one short sentence], where TOPIC is about (who they are), prefs (how they like things), projects (what they work on) or other (anything else, or when unsure). At most one per reply, only for things they would want remembered, never secrets or passwords.');
    return out.join('\n\n');
  }
  const memSet = r => { Mem.enabled = r.enabled !== false; if ('auto' in r) Mem.auto = r.auto !== false; Mem.items = r.items || []; renderMem(); };
  async function memAdd(text, topic, from = 'you') {
    text = (text || '').trim(); if (!text) return null;
    if (text.length > 1000) { toast('That is too long to remember (1000 characters at most).', 'error'); return null; }
    try { const r = await post('/gw/memory/add', { text, from, topic: MEM_TOPIC_KEYS.includes(topic) ? topic : 'other' }); memSet(r); return r.item; }
    catch (e) { toast('Could not save to memory: ' + e.message, 'error'); return null; }
  }
  // Forget one note or all of them, with Undo: the gateway puts the same notes back, with their dates and topics.
  async function memDel(items) {
    try { memSet(await post('/gw/memory/delete', { ids: items.map(x => x.id) })); } catch (e) { toast(e.message, 'error'); return; }
    toast(items.length === 1 ? 'Forgotten.' : `Forgot ${items.length} notes.`, 'ok', 6000, { label: 'Undo', fn: () => post('/gw/memory/restore', { items }).then(memSet, e => toast(e.message, 'error')) });
  }
  async function memEdit(id, change) {
    try { memSet(await post('/gw/memory/edit', { id, ...change })); } catch (e) { toast(e.message, 'error'); renderMem(); }
  }
  const memDay = ms => ms ? new Date(ms).toLocaleDateString(undefined, { month: 'short', day: 'numeric', year: new Date(ms).getFullYear() === new Date().getFullYear() ? undefined : 'numeric' }) : '';
  function memRow(it) {
    const r = el('div', 'mem-item'), body = el('div', 'mem-b'), t = el('button', 't', it.text), meta = el('small', 'mem-meta', [memDay(it.at), MEM_FROM[it.from] || ''].filter(Boolean).join(' · '));
    t.type = 'button'; t.title = 'Edit'; t.setAttribute('aria-label', 'Edit: ' + it.text);
    // Tap the text to change it: Enter or leaving the box saves, Esc puts it back.
    t.onclick = () => {
      const i = el('textarea', 'text-input mem-edit'); i.value = it.text; i.maxLength = 1000; i.rows = Math.min(6, Math.ceil(it.text.length / 60) + 1);
      let done = false; const finish = save => { if (done) return; done = true; const v = i.value.trim().replace(/\s+/g, ' ');
        if (save && v && v !== it.text) memEdit(it.id, { text: v }); else renderMem(); };
      i.onkeydown = e => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); finish(true); } else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); finish(false); } };
      i.onblur = () => finish(true);
      t.replaceWith(i); i.focus(); i.setSelectionRange(i.value.length, i.value.length);
    };
    body.append(t, meta);
    // Move it to another topic: pick one, and it's moved at once.
    const mv = el('select', 'mem-topic'); mv.setAttribute('aria-label', 'Topic');
    for (const [k, label] of MEM_TOPICS) { const o = new Option(label, k); mv.append(o); }
    mv.value = it.topic || 'other'; mv.onchange = () => memEdit(it.id, { topic: mv.value });
    const x = el('button', 'icon-btn'); x.type = 'button'; x.innerHTML = IC.trash; x.title = 'Forget this'; x.setAttribute('aria-label', 'Forget this'); x.onclick = () => memDel([it]);
    const acts = el('div', 'mem-acts'); acts.append(mv, x);
    r.append(body, acts); return r;
  }
  function renderMem() {
    const n = Mem.items.length, count = n + (n === 1 ? ' note' : ' notes');
    const sum = $('#memSummary'); if (sum) sum.textContent = !Mem.enabled ? 'off' : n ? count : 'every chat';
    const box = $('#memList'); if (!box) return;
    $('#memOn').checked = Mem.enabled; $('#memAuto').checked = Mem.auto;
    // Memory off: only the switch shows (the notes are kept, not used). Saving by itself means nothing then.
    $('#memAuto').closest('.toggle').hidden = $('#memMain').hidden = !Mem.enabled;
    $('#memOff').hidden = Mem.enabled; $('#memOff').textContent = n ? `Memory is off. Your ${count} stay on your computer, and no chat is given them.` : 'Memory is off.';
    const q = Mem.q.trim().toLowerCase(), shown = q ? Mem.items.filter(x => x.text.toLowerCase().includes(q)) : Mem.items;
    $('#memCount').textContent = q ? `${shown.length} of ${count}` : n ? count : '';
    $('#memClear').hidden = !n; $('#memClear').classList.remove('armed'); $('#memClear').textContent = 'Clear all';
    box.innerHTML = '';
    if (!n) { box.append(el('div', 'mem-empty', 'Nothing saved yet. Start a message with "Remember that…", tap Remember under a message, add one above, or let the model save things itself.')); return; }
    if (!shown.length) { box.append(el('div', 'mem-empty', 'No note matches that.')); return; }
    for (const [k, label] of MEM_TOPICS) {
      const its = shown.filter(x => (x.topic || 'other') === k).sort((a, b) => (b.at || 0) - (a.at || 0));   // newest first
      if (!its.length) continue;
      const g = el('section', 'mem-group'), h = el('h4'); h.append(label, el('span', null, String(its.length)));
      g.append(h); for (const it of its) g.append(memRow(it)); box.append(g);
    }
  }
  function openMem() { renderMem(); memLoad(); $('#memSheet').showModal(); }
  function blank() { const p = PRESETS.find(x => x[0] === pref.preset) || PRESETS[0]; return { id: newId(), title: '', created: Date.now(), updated: Date.now(), preset: p[0], system: p[3], temp: pref.temp, messages: [] }; }
  const thread = $('#thread'), msgs = $('#msgs'), input = $('#chatInput');

  async function loadList() {
    try { const r = await req('/gw/chats'); C.list = r.chats || []; } catch { C.list = C.list || []; }
    C.loaded = true; renderList();
  }
  function groupOf(ms) {
    const d = new Date(ms), now = new Date(); const day = 864e5;
    const start = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
    if (ms >= start) return 'Today'; if (ms >= start - day) return 'Yesterday'; if (ms >= start - 6 * day) return 'Previous 7 days';
    return d.toLocaleDateString(undefined, { month: 'long', year: 'numeric' });
  }
  let armed = null, armT;
  function renderRecent() {
    const box = $('#chatRecent'); if (!box) return; box.innerHTML = '';
    const items = C.list.slice(0, 3); if (!items.length) return;
    box.append(el('div', 'chat-recent-h', 'Recent'));
    for (const c of items) { const b = el('button', 'chat-recent-i', c.title || c.preview || 'New chat'); b.type = 'button'; b.onclick = () => open(c.id); box.append(b); }
  }
  function renderList() {
    renderRecent();
    const box = $('#chatList'); box.innerHTML = '';
    const q = $('#chatSearch').value.trim().toLowerCase();
    const items = C.list.filter(c => !q || (c.title + ' ' + (c.preview || '')).toLowerCase().includes(q));
    if (!items.length) { box.append(el('div', 'chat-empty', q ? 'No chats match.' : 'Your chats will appear here.')); return; }
    let g = null;
    for (const c of items) {
      const gg = groupOf(+c.updated || 0); if (gg !== g) { g = gg; box.append(el('div', 'chat-group', g)); }
      const b = el('div', 'chat-item' + (C.cur && C.cur.id === c.id ? ' on' : '')); b.tabIndex = 0; b.setAttribute('role', 'button');
      b.append(el('span', 't', c.title || c.preview || 'New chat'));
      const x = el('span', 'x' + (armed === c.id ? ' armed' : '')); x.innerHTML = IC.trash; x.title = armed === c.id ? 'Click again to delete' : 'Delete'; x.setAttribute('role', 'button');
      x.onclick = ev => { ev.stopPropagation(); del(c.id); };
      b.append(x);
      b.onclick = () => { open(c.id); closeRail(); };
      b.onkeydown = ev => { if (ev.key === 'Enter') b.click(); };
      box.append(b);
    }
  }
  async function del(id) {
    if (armed !== id) { armed = id; clearTimeout(armT); armT = setTimeout(() => { armed = null; renderList(); }, 3000); renderList(); return; }
    armed = null;
    try { await post('/gw/chats/delete', { ids: [id] }); } catch (e) { toast(e.message, 'error'); return; }
    C.list = C.list.filter(c => c.id !== id);
    if (C.cur && C.cur.id === id) startNew(); else renderList();
    toast('Chat deleted. It is kept in C:\\Northstar\\Chats\\.trash.', 'info', 2600);
  }
  async function open(id) {
    if (C.streaming) stop();
    try { C.cur = await req('/gw/chats/' + encodeURIComponent(id)); } catch (e) { toast(e.message, 'error'); return; }
    C.cur.messages = C.cur.messages || [];
    C.editFrom = null; $('#editChip').hidden = true;
    store.set('chatOpen', id);
    render(true); renderList();
    const lm = C.cur.messages[C.cur.messages.length - 1];   // left mid-answer: pick it up again
    if (lm && lm.role === 'assistant' && (lm.pending || lm.stream)) {
      if (lm.stream) { lm.pending = true; delete lm.error; follow(C.cur, lm, true); }
      else { delete lm.pending; render(true); }
    }
  }
  function startNew() {
    if (C.streaming) stop();
    C.cur = blank(); C.editFrom = null; $('#editChip').hidden = true; C.attach = []; renderAttach();
    store.set('chatOpen', null);
    render(true); renderList(); input.focus({ preventScroll: true });
  }
  function save() {
    const c = C.cur; if (!c || !c.messages.length) return;
    c.updated = Date.now();
    clearTimeout(C.saveT);
    C.saveT = setTimeout(async () => {
      for (let k = 0; ; k++) {
        try { await post('/gw/chats/save', c); break; }
        catch (e) {
          Dbg.log(`save failed #${k} ${e.name}: ${errorKind(e.message)}`);
          if (e.status || k >= 5) { toast('Could not save the chat: ' + e.message, 'error'); return; }
          await visibleSoon(1000 * (k + 1));   // phone asleep or between networks: try again when it's back
        }
      }
      const meta = { id: c.id, title: c.title, created: c.created, updated: c.updated, count: c.messages.length, preview: (c.messages.find(m => m.role === 'user') || {}).text || '' };
      C.list = [meta, ...C.list.filter(x => x.id !== c.id)]; renderList();
      store.set('chatOpen', c.id);
    }, 150);
  }

  /* ----- rendering ----- */
  function msgNode(m, i, last) {
    const n = el('div', 'msg ' + m.role + (last ? ' last' : '')); n.dataset.id = m.id;
    if (m.role === 'user') {
      if (m.images && m.images.length) { const im = el('div', 'imgs'); for (const s of m.images) { const g = el('img'); g.src = s; g.alt = 'Attached image'; im.append(g); } n.append(im); }
      if (m.files && m.files.length) { const fl = el('div', 'files'); for (const f of m.files) fl.append(fileChip(f)); n.append(fl); }
      n.append(el('div', 'bubble', m.text));
      if (m.search && m.search.results) n.append(PrivateSearch.chip(m));
      if (m.remembered && Mem.items.some(x => x.id === m.remembered)) { const ch = el('div', 'mem-chip'); ch.innerHTML = IC.memory + 'Saved to memory'; n.append(ch); }
    } else {
      if (m.reasoning) {
        const d = el('details', 'think'); const s = el('summary', null, m.thinking ? 'Thinking…' : m.thinkMs ? `Thought for ${Math.max(1, Math.round(m.thinkMs / 1000))}s` : 'Thoughts');
        d.append(s, el('div', 'tt', m.reasoning)); if (m.thinking) d.open = true; n.append(d);
      }
      const body = el('div', 'body md' + (m.error ? ' err' : ''));
      if (m.error) body.textContent = m.error;
      else if (!m.text && m.pending) body.innerHTML = m.reasoning ? '' : '<span class="typing"><i></i><i></i><i></i></span>';
      else { const t = m.pending ? memTags(m.text).text : m.text; let h; try { h = md(t); } catch { h = '<p>' + esc(t) + '</p>'; } body.innerHTML = h + (m.pending ? '<span class="caret"></span>' : ''); }
      n.append(body);
      if (m.remembered && Mem.items.some(x => x.id === m.remembered)) { const ch = el('div', 'mem-chip'); ch.innerHTML = IC.memory + 'Saved to memory'; n.append(ch); }
      if (m.reconn && m.pending) n.append(el('div', 'stats', 'Connection dropped. Reconnecting…'));
    }
    if (!m.pending) n.append(actions(m, i, last));
    return n;
  }
  function actions(m, i, last) {
    const a = el('div', 'acts');
    const b = (icon, label, fn) => { const x = el('button'); x.type = 'button'; x.innerHTML = icon + label; x.onclick = fn; a.append(x); return x; };
    b(IC.copy, 'Copy', () => copyText(m.text));
    if (m.role === 'user') b(IC.edit, 'Edit', () => editAt(i));
    if (m.text && !m.error) b(IC.memory, 'Remember', async () => { const it = await memAdd(m.text); if (it) toast('Saved to memory. Every chat will know it from now on.', 'info', 2600); }).title = 'Save this to long-term memory';
    if (m.role !== 'user') {
      if (last) b(IC.reroll, 'Regenerate', () => regenerate());
      if (m.text && !m.error) b(IC.image, 'To Studio', () => useInStudio(m.text)).title = 'Use this as the image prompt in Studio';
      if (m.stats) a.append(el('span', 'stats', m.stats));
    }
    return a;
  }
  let renderGen = 0;   // counts render() calls, so a late skim() of an older render does nothing
  function render(toBottom) {
    const c = C.cur; if (!c) return;
    $('#chatTitle').textContent = c.title || 'New chat';
    $('#chatHero').hidden = c.messages.length > 0;
    const g = ++renderGen; msgs.classList.remove('skim'); msgs.innerHTML = '';
    c.messages.forEach((m, i) => msgs.append(msgNode(m, i, i === c.messages.length - 1)));
    $('#thinkBtn').setAttribute('aria-pressed', !!pref.think);
    renderCtx(); syncSend();
    if (toBottom) { if (c.messages.length) requestAnimationFrame(() => toEnd(false)); else { endRun++; thread.scrollTop = 0; } }   // the start screen opens at its top
    requestAnimationFrame(() => requestAnimationFrame(() => skim(g)));
  }
  // Lay every message out once, give each its measured height as its stand-in size, then let the browser skip the
  // ones off screen (.msgs.skim in app.css). Skipping keeps typing and streaming fast in long chats; the measured
  // heights keep scrolling steady and the end of the chat where it really is. Measured here rather than left to the
  // browser's remembered size ('auto'), which some Chromium builds (Edge on Windows) don't record before the first skip.
  function skim(g) {
    if (g !== renderGen) return;   // a newer render() took over
    if (!msgs.offsetWidth) { setTimeout(() => skim(g), 400); return; }   // chat not on screen yet: measure once it is
    const ns = [...msgs.children], hs = ns.map(n => n.offsetHeight);   // one layout for all
    ns.forEach((n, k) => { n.style.containIntrinsicSize = `auto ${hs[k]}px`; });
    msgs.classList.add('skim');
  }
  function renderLast() {
    const c = C.cur, i = c.messages.length - 1, m = c.messages[i];
    const old = msgs.lastElementChild; const n = msgNode(m, i, true);
    // keep the reasoning panel the way the user left it
    const od = old && old.querySelector('details.think'), nd = n.querySelector('details.think');
    // While it streams, grow the open reasoning box in place: replacing it would throw its scroll position (and
    // the finger scrolling it) back to the top on every token. It follows the end only when already there.
    if (od && nd && m.pending && old.dataset.id === m.id) {
      const tt = od.querySelector('.tt'), tn = tt.firstChild, stick = tt.scrollHeight - tt.scrollTop - tt.clientHeight < 40;
      od.querySelector('summary').textContent = nd.querySelector('summary').textContent;
      if (tn && m.reasoning.startsWith(tn.data)) { if (m.reasoning.length > tn.data.length) tn.appendData(m.reasoning.slice(tn.data.length)); } else tt.textContent = m.reasoning;
      if (stick) tt.scrollTop = tt.scrollHeight;
      while (od.nextSibling) od.nextSibling.remove();
      while (nd.nextSibling) old.append(nd.nextSibling);
      return;
    }
    if (od && nd && !m.thinking) nd.open = od.open;
    if (old && old.dataset.id === m.id) old.replaceWith(n); else msgs.append(n);
  }
  // While an answer streams, every redraw parses the whole message again: at most 5 a second keeps phones smooth.
  let drawTimer = 0, drawnAt = 0;
  function renderSoon() {
    if (drawTimer) return;
    drawTimer = setTimeout(() => { drawTimer = 0; drawnAt = performance.now(); const stick = nearBottom(); renderLast(); if (stick) thread.scrollTop = thread.scrollHeight; }, Math.max(0, drawnAt + 200 - performance.now()));
  }
  const nearBottom = () => thread.scrollHeight - thread.scrollTop - thread.clientHeight < 120;
  // Scroll to the end of the chat. From far up, jump to one screen above the end first, then glide the rest. If the
  // end moves on the way (a message taking its real height), follow it for up to a second; stop if the user scrolls.
  let endRun = 0;
  function toEnd(smooth) {
    const run = ++endRun, t0 = performance.now(); let h = thread.scrollHeight;
    if (smooth && h - thread.scrollTop - thread.clientHeight > 2 * thread.clientHeight) thread.scrollTop = h - 2 * thread.clientHeight;
    thread.scrollTo({ top: h, behavior: smooth ? 'smooth' : 'auto' });
    const chase = () => {
      if (run !== endRun || performance.now() - t0 > 1000) return;
      if (thread.scrollHeight !== h) { h = thread.scrollHeight; thread.scrollTo({ top: h, behavior: smooth ? 'smooth' : 'auto' }); }
      requestAnimationFrame(chase);
    };
    requestAnimationFrame(chase);
  }
  for (const e of ['wheel', 'touchstart']) thread.addEventListener(e, () => { endRun++; }, { passive: true });
  thread.addEventListener('scroll', () => $('#jumpBtn').classList.toggle('on', !nearBottom() && C.cur && C.cur.messages.length > 1), { passive: true });
  $('#jumpBtn').onclick = () => toEnd(true);
  function renderCtx() {
    const c = C.cur, u = c && c.usage;
    const w = $('#ctxWrap'), N = C.nctx; w.hidden = !N; if (!N) return;
    const used = Math.min(u || 0, N), pct = used / N * 100, f = n => n.toLocaleString();
    const shown = used && pct < 1 ? '<1' : String(Math.round(pct));
    w.dataset.lvl = pct >= 90 ? 'bad' : pct >= 70 ? 'warn' : '';
    $('#ctxArc').setAttribute('stroke-dasharray', (used ? Math.max(pct, 2) : 0) + ' 100');
    $('#ctxBar').style.width = pct + '%';
    $('#ctxPct').textContent = shown + '%';
    $('#ctxUsed').textContent = f(used); $('#ctxLeft').textContent = f(N - used); $('#ctxTotal').textContent = f(N);
    $('#ctxNote').textContent = pct >= 90 ? 'Almost full. Start a new chat soon to keep replies working.' : pct >= 70 ? 'Getting full. Long chats slow down near the limit.' : 'Tokens in this chat, counted after each reply.';
    $('#ctxMeter').setAttribute('aria-label', `Context ${shown}% used: ${f(used)} of ${f(N)} tokens, ${f(N - used)} left`);
  }
  { const w = $('#ctxWrap'), b = $('#ctxMeter');
    const set = on => { w.classList.toggle('open', on); b.setAttribute('aria-expanded', on); };
    b.addEventListener('click', e => { e.stopPropagation(); set(!w.classList.contains('open')); });
    document.addEventListener('pointerdown', e => { if (!w.contains(e.target)) set(false); });
    document.addEventListener('keydown', e => { if (e.key === 'Escape') set(false); });
    w.addEventListener('mouseleave', () => set(false)); }
  function syncSend() {
    const s = $('#sendBtn');
    $('#modelBtnName').textContent = chatModelName();
    // A model switch started from the picker: say when it lands (or fails). syncSend runs after every status refresh.
    const w = C.modelWait;
    if (w && switching()) w.seen = true;   // an older status still says "ready" for the model that is about to stop
    else if (w && w.seen) {
      const st = S.st;
      if (st && st.switching && st.switching.stage === 'error') { toast('Model switch failed: ' + (st.switching.error || 'the model did not load'), 'error'); C.modelWait = null; }
      else if (llmUp() && (st.chat_model || '') === w.name) { C.propsAt = 0; /* context size and vision can differ: read them again */ toast(`Now using ${w.name}.`, 'ok', 3200); C.modelWait = null; }
    }
    if (C.streaming) { s.disabled = false; s.innerHTML = IC.stop; s.setAttribute('aria-label', 'Stop'); return; }
    s.innerHTML = IC.send; s.setAttribute('aria-label', 'Send');
    // Send or Regenerate pressed before the model was loaded: do it now that it is.
    if (C.queued && llmUp()) { const q = C.queued; C.queued = null; if (C.cur === q.chat) { q.run(); return; } }
    s.disabled = !S.reachable || !!C.queued || !(input.value.trim() || C.attach.length);
  }

  /* ----- composer ----- */
  // Grow the box with its text up to its CSS max-height (smaller on phones, so the answer above stays in view);
  // past that the text scrolls inside the box. If the chat was at its end, keep it there while the box grows.
  function autosizeIn() {
    const stick = nearBottom(), before = input.offsetHeight;
    input.style.height = 'auto';
    const max = parseFloat(getComputedStyle(input).maxHeight) || 260;
    input.style.height = Math.min(max, Math.max(parseFloat(getComputedStyle(input).minHeight) || 54, input.scrollHeight)) + 'px';
    if (stick && input.offsetHeight !== before) thread.scrollTop = thread.scrollHeight;
  }
  input.addEventListener('input', () => { autosizeIn(); syncSend(); store.set('chatDraft', input.value); });
  input.addEventListener('keydown', e => {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing && matchMedia('(hover: hover) and (pointer: fine)').matches) { e.preventDefault(); if (!C.streaming) send(); }
  });
  input.addEventListener('paste', e => { const f = [...(e.clipboardData?.files || [])]; if (f.length) { e.preventDefault(); addFiles(f); } });
  $('#chatView').addEventListener('dragover', e => { if ([...e.dataTransfer.items].some(i => i.kind === 'file')) e.preventDefault(); });
  $('#chatView').addEventListener('drop', e => { const f = [...e.dataTransfer.files]; if (f.length) { e.preventDefault(); addFiles(f); } });
  $('#sendBtn').onclick = () => C.streaming ? stop() : send();
  $('#thinkBtn').onclick = () => { pref.think = !pref.think; store.set('chatPrefs', pref); $('#thinkBtn').setAttribute('aria-pressed', pref.think); };
  /* ----- model switcher: every downloaded model, switchable mid-chat (the model reloads while you wait) ----- */
  const modelBtn = $('#modelBtn'), modelPop = $('#modelPop');
  const modelOpen = on => { modelPop.hidden = !on; modelBtn.setAttribute('aria-expanded', on); };
  modelBtn.onclick = async e => {
    e.stopPropagation();
    const open = modelPop.hidden; modelOpen(open);
    if (!open) return;
    const list = $('#modelList'); list.innerHTML = '';
    if (S.st && S.st.llm_engine === 'magnitude') {   // Magnitude runs a model from its own list, picked in Manage (models.js)
      const b = el('button', 'model-item', 'Change it in Manage'); b.type = 'button'; b.onclick = () => { modelOpen(false); Models.open(); };
      list.append(el('div', 'model-empty', 'Magnitude runs Chat and Code. Its model is chosen in Manage > Chat & Code models.'), b); return;
    }
    let d; try { d = await req('/gw/code/models'); } catch (er) { list.append(el('div', 'model-empty', er.message)); return; }
    const items = d.models || [];
    if (!items.length) { list.append(el('div', 'model-empty', 'No models downloaded yet. Add one in Code > Manage > Models & files.')); return; }
    for (const m of items) {
      const cur = m.file === d.chat;
      const b = el('button', 'model-item' + (cur ? ' cur' : '')); b.type = 'button'; b.setAttribute('role', 'option'); b.setAttribute('aria-selected', cur);
      b.innerHTML = `<span class="m-name">${esc(m.name)}</span><span class="m-meta">${(m.bytes / 1073741824).toFixed(1)} GB${m.file === d.current && !cur ? ' · Code' : ''}${m.complete ? '' : ' · downloading'}</span>` + (cur ? IC.check : '');
      b.disabled = !m.complete; b.onclick = () => pickModel(m, d);
      list.append(b);
    }
  };
  async function pickModel(m, d) {
    modelOpen(false);
    if (m.file === d.chat) return;   // already running
    await refreshStatus();   // the reload would cut off an answer, also one being written for another device
    if (C.streaming || (S.st && S.st.answering)) { toast('An answer is still being written. Stop it or let it finish, then switch models.', 'error'); return; }
    let set = false;
    try {
      const r = await post('/gw/models/use', { role: 'chat', path: m.file }); set = true;
      const u = await post('/gw/use', { engine: 'llm', profile: '', force: false });
      if (u.ready) toast(`Now using ${r.name}.`, 'ok', 3200); else C.modelWait = { name: r.name, seen: false };
    } catch (e) {
      if (set) await post('/gw/models/use', { role: 'chat', path: d.chat }).catch(() => {});   // not switched: name the model that still runs
      toast(e.message, 'error');
    }
    await refreshStatus(); pollStatusSoon();
  }
  document.addEventListener('pointerdown', e => { if (!modelPop.hidden && !e.target.closest('#modelPick')) modelOpen(false); });
  document.addEventListener('keydown', e => { if (e.key === 'Escape' && !modelPop.hidden) modelOpen(false); });
  $('#attachBtn').onclick = () => $('#chatFile').click();
  $('#chatFile').onchange = e => { addFiles([...e.target.files]); e.target.value = ''; };
  $('#newChat').onclick = () => { startNew(); closeRail(); };
  $('#chatNewBtn').onclick = () => startNew();
  $('#chatSearch').oninput = renderList;
  $('#editCancel').onclick = () => { C.editFrom = null; $('#editChip').hidden = true; input.value = ''; autosizeIn(); syncSend(); };
  const openRail = () => { $('#chatRail').classList.add('open'); $('#railScrim').classList.add('on'); };
  const closeRail = () => { $('#chatRail').classList.remove('open'); $('#railScrim').classList.remove('on'); };
  $('#railBtn').onclick = openRail; $('#railClose').onclick = closeRail; $('#railScrim').onclick = closeRail;

  const shrink = f => ChatAttach.shrink(f);
  // What the open model takes (llama-server's /props), and the limits from Chat settings.
  const caps = () => ({ vision: C.vision, audio: C.audio, nctx: C.nctx, frames: pref.frames || 8, audioSecs: pref.audioSecs || 120 });
  function syncAttach() { const k = caps(); $('#chatFile').accept = ChatAttach.accept(k); const b = $('#attachBtn'); b.title = ChatAttach.title(k); b.setAttribute('aria-label', b.title); }
  syncAttach();
  // Up to four attachments a message; each says why when the model can't take it.
  async function addFiles(files) {
    if (C.attach.length + files.length > 4) toast('Up to four attachments a message. The rest were left out.', 'info', 3600);
    for (const f of files.slice(0, Math.max(0, 4 - C.attach.length))) {
      try { const a = await ChatAttach.read(f, caps()); C.attach.push(a); if (a.cut) toast(a.kind === 'audio' ? `Only the first ${fmtDur(a.secs)} of ${a.name} goes to the model (set in Chat settings).` : `${a.name} is long, so the first part goes to the model (as much as fits half its context).`, 'info', 5200); }
      catch (e) { toast(e.message, 'error', 6000); }
    }
    renderAttach(); syncSend();
  }
  const DOC_IC = svg('<path d="M14 3H7a2 2 0 00-2 2v14a2 2 0 002 2h10a2 2 0 002-2V8z"/><path d="M14 3v5h5M9 13h6M9 17h4"/>');
  const FILE_IC = { text: DOC_IC, pdf: DOC_IC, video: IC.video, audio: IC.music };
  function fileChip(a) {
    const ch = el('div', 'file-chip'); ch.innerHTML = FILE_IC[a.kind] || '';
    const meta = a.kind === 'video' ? `${a.frames.length} frames · ${a.dur}` : a.kind === 'audio' ? fmtDur(a.secs) : a.kind === 'pdf' ? 'PDF' : 'text';
    ch.append(el('span', 'fn', a.name), el('span', 'fm', meta)); ch.title = a.name; return ch;
  }
  function renderAttach() {
    const row = $('#attachRow'); row.innerHTML = '';
    C.attach.forEach((a, i) => {
      const x = el('button'); x.type = 'button'; x.innerHTML = IC.x; x.setAttribute('aria-label', 'Remove ' + (a.kind === 'image' ? 'image' : a.name)); x.onclick = () => { C.attach.splice(i, 1); renderAttach(); syncSend(); };
      if (a.kind === 'image') { const d = el('div', 'att'); const g = el('img'); g.src = a.url; g.alt = ''; d.append(g, x); row.append(d); }
      else { const ch = fileChip(a); ch.classList.add('att-file'); ch.append(x); row.append(ch); }
    });
  }
  // Audio stays in this page (it's large) and goes with the turn it was attached to; the saved chat keeps its name.
  const AUDIO = new Map();   // message id -> [{ data }]
  function editAt(i) {
    const m = C.cur.messages[i]; if (!m || C.streaming) return;
    const au = AUDIO.get(m.id) || [];
    C.editFrom = i; input.value = m.text; C.attach = [...(m.images || []).map(url => ({ kind: 'image', url })), ...(m.files || []).map((f, k) => f.kind === 'audio' ? Object.assign({}, f, au[k] || {}) : f).filter(f => f.kind !== 'audio' || f.data)]; renderAttach();
    if ((m.files || []).some(f => f.kind === 'audio') && !au.length) toast('Audio isn\u2019t kept with the chat. Attach it again to send it.', 'info', 4200);
    $('#editChip').hidden = false; autosizeIn(); syncSend(); input.focus();
  }

  /* ----- talking to the model ----- */
  // A message with attachments: files as text in the message, images and video frames as pictures (only when the model
  // can see), audio as input_audio (only when it can hear, and only with the newest message: it's large).
  function userContent(m, newest) {
    const files = m.files || [], pics = C.vision === false ? [] : [...(m.images || [])], au = newest && C.audio ? (AUDIO.get(m.id) || []) : [];
    let text = m.text || '';
    files.forEach((f, k) => {
      if (f.kind === 'text' || f.kind === 'pdf') text += `\n\n<file name="${f.name}">\n${f.text}\n</file>` + (f.cut ? `\n(Only the first ${f.text.length} of ${f.cut} characters of ${f.name} are included.)` : '');
      else if (f.kind === 'video') { if (C.vision !== false) { pics.push(...f.frames); text += `\n\n[Video ${f.name}, ${f.dur} long: the ${f.frames.length} pictures${m.images && m.images.length ? ' after the images' : ''} are frames from it, at ${f.times.join(', ')}.]`; } else text += `\n\n[Video ${f.name}: this model can't see, so its frames were left out.]`; }
      else if (f.kind === 'audio') text += au[k] && au[k].data ? `\n\n[Audio ${f.name}, ${fmtDur(f.secs)}, is attached.]` : `\n\n[Audio ${f.name} was attached earlier.]`;
    });
    if (!text.trim()) text = pics.length ? 'Describe this image.' : 'See the attached file.';
    if (m.searchText) text += '\n\n' + m.searchText;   // Private web search's results for this message (search.js)
    const parts = [{ type: 'text', text: text.trim() }, ...pics.map(u => ({ type: 'image_url', image_url: { url: u } }))];
    files.forEach((f, k) => { if (f.kind === 'audio' && au[k] && au[k].data) parts.push({ type: 'input_audio', input_audio: { data: au[k].data, format: 'wav' } }); });
    return parts.length === 1 ? parts[0].text : parts;
  }
  function apiMessages(list, talk) {
    const c = C.cur, out = [];
    const sys = [memPrompt(), (c.system || '').trim(), talk ? TALK_PROMPT : ''].filter(Boolean).join('\n\n');
    if (sys) out.push({ role: 'system', content: sys });
    const lastUser = [...list].reverse().find(m => m.role === 'user');
    for (const m of list) {
      if (m.error || (m.role === 'assistant' && !m.text)) continue;
      if (m.role !== 'user' || (!(m.images && m.images.length) && !(m.files && m.files.length))) { out.push({ role: m.role, content: (m.text || '') + (m.role === 'user' && m.searchText ? '\n\n' + m.searchText : '') }); continue; }
      out.push({ role: 'user', content: userContent(m, m === lastUser) });
    }
    return out;
  }
  // Runs it now, or loads Chat's model first (the load bar shows that, and can call it off; the text stays in the box).
  function whenUp(run) {
    if (llmUp()) return true;
    if (S.reachable && !C.queued) { C.queued = { run, chat: C.cur }; syncSend(); startLoad('chat', false); }
    return false;
  }
  async function send() {
    const text = input.value.trim(); if ((!text && !C.attach.length) || C.streaming || PrivateSearch.busy || !whenUp(send)) return;
    const c = C.cur;
    // Private web search (search.js): searched first, with the words shown before they go out when preview is on.
    // Cancelled: the message stays in the box. Failed: nothing else is tried, and the message stays too.
    let web = null;
    if (text && PrivateSearch.armed()) {
      const label = $('#searchBtnText'), stage = t => { label.textContent = t || 'Search'; label.classList.toggle('pill-t', !t); syncSend(); };   // phones: the word shows only while it says what is happening
      try { web = await PrivateSearch.forMessage(text, c.id, stage); }
      catch (e) { toast(e.message || 'The private search failed. Nothing was sent.', 'error', 6000); return; }
      if (!web) return;
      if (C.cur !== c || C.streaming) return;   // another chat opened, or a reply started, meanwhile
      PrivateSearch.disarm();
    }
    if (C.editFrom != null) { c.messages.splice(C.editFrom); C.editFrom = null; $('#editChip').hidden = true; }
    const imgs = C.attach.filter(a => a.kind === 'image').map(a => a.url), files = C.attach.filter(a => a.kind !== 'image');
    const um = { id: mid(), role: 'user', text, images: imgs.length ? imgs : undefined, files: files.length ? files.map(({ data, ...f }) => f) : undefined, at: Date.now() };
    if (web) { um.search = { q: web.q, route: web.route, results: web.results }; um.searchText = web.text; }
    if (files.some(f => f.kind === 'audio')) AUDIO.set(um.id, files.map(f => ({ data: f.kind === 'audio' ? f.data : null })));
    c.messages.push(um);
    input.value = ''; store.set('chatDraft', ''); C.attach = []; renderAttach(); autosizeIn();
    const rm = /\?\s*$/.test(text) ? null : REMEMBER_RE.exec(text);
    if (rm) { const it = await memAdd(rm[1] || rm[2]); if (it) um.remembered = it.id; }   // saved first, so this answer already knows it
    render(true);
    await reply();
  }
  async function regenerate() {
    const c = C.cur; if (C.streaming || !whenUp(regenerate)) return;
    while (c.messages.length && c.messages[c.messages.length - 1].role === 'assistant') c.messages.pop();
    render(true); await reply();
  }
  const pageId = Math.random().toString(36).slice(2, 12);
  // Waits ms, then until the page is on screen (a sleeping phone can't reconnect).
  const visibleSoon = async ms => { await sleep(ms); while (document.hidden) await sleep(300); };
  async function reply(talk) {
    const c = C.cur;
    const history = c.messages.slice();
    const m = { id: mid(), role: 'assistant', text: '', reasoning: '', pending: true, at: Date.now() };
    c.messages.push(m); render(true);
    const think = !!pref.think && !talk;   // Talk answers at once: reasoning first would leave a long silence
    const body = JSON.stringify({ model: 'northstar-chat', messages: apiMessages(history, talk), stream: true, stream_options: { include_usage: true },
      temperature: +c.temp || 0.7, top_p: think ? 0.95 : 0.8, top_k: 20, chat_template_kwargs: { enable_thinking: think } });
    await follow(c, m, false, body);
    return m;
  }
  // Talk mode: one spoken turn in the open chat. tap(text) gets the answer so far while it is written; the turn is
  // saved like any other. Returns the finished answer message, or null if Chat can't take a message now.
  async function talk(text, tap) {
    text = (text || '').trim(); if (!text || !llmUp() || C.streaming) return null;
    const c = C.cur;
    if (C.editFrom != null) { C.editFrom = null; $('#editChip').hidden = true; }
    c.messages.push({ id: mid(), role: 'user', text, spoken: true, at: Date.now() });
    render(true);
    C.tap = tap;
    try { return await reply(true); } finally { C.tap = null; }
  }
  // The answer is produced and kept on the desktop (gw/llmstream.ps1). This reads it, reconnecting from the last
  // line it has when the phone sleeps, switches apps or loses the network. resumed = replay it from the start.
  async function follow(c, m, resumed, body) {
    const ctrl = new AbortController(); C.streaming = ctrl; syncSend();
    const t0 = performance.now(); let timings = null, usage = null, n = 0, ended = false, bad = 0, badSince = 0, keep = false;
    if (resumed) { m.text = ''; m.reasoning = ''; ctrl.sid = m.stream; }
    const onLine = data => {
      n++;
      if (data === '[DONE]') { ended = true; return; }
      let j; try { j = JSON.parse(data); } catch { return; }
      if (j.error) { ended = true; m.error = j.error.message || String(j.error); return; }
      if (j.timings) timings = j.timings; if (j.usage) usage = j.usage;
      const d = j.choices && j.choices[0] && j.choices[0].delta; if (!d) return;
      if (d.reasoning_content) { m.reasoning += d.reasoning_content; m.thinking = true; }
      if (d.content) { if (m.thinking) { m.thinking = false; if (!resumed) m.thinkMs = performance.now() - t0; } m.text += d.content; if (C.tap) C.tap(m.text); }
    };
    const dbg = x => Dbg.log(`answer ${ctrl.sid || '-'} +${((performance.now() - t0) / 1000).toFixed(1)}s ${x} online=${navigator.onLine} hidden=${document.hidden}`);
    dbg(resumed ? 'resume' : `begin think=${!!pref.think}`);
    const final = msg => Object.assign(new Error(msg), { final: true });
    try {
      if (!resumed) {
        for (;;) {
          m.stream = ctrl.sid = 's_' + Date.now().toString(36) + Math.random().toString(36).slice(2, 12);
          let r;
          try { r = await fetch('/gw/llm/start?id=' + m.stream, { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-Northstar-Chat': c.id }, signal: ctrl.signal, body }); }
          catch (e) {
            dbg(`start failed ${e.name}: ${e.message}`);
            if (ctrl.signal.aborted || ++bad > 5) throw e;
            await visibleSoon(1000 * bad);
            if (ctrl.signal.aborted) throw e;
            continue;
          }
          if (!r.ok) { let d = null; try { d = await r.json(); } catch {} throw final((d && d.error) || `Your computer answered HTTP ${r.status}`); }
          break;
        }
        bad = 0; if (C.cur === c) save();
      }
      while (!ended) {
        const one = new AbortController(), cut = () => one.abort(); ctrl.signal.addEventListener('abort', cut);
        let wd = 0; const kick = () => { clearTimeout(wd); wd = setTimeout(cut, 30000); };   // pings come every 8 s
        try {
          kick();
          const res = await fetch(`/gw/llm/stream/${m.stream}?from=${n}&c=${pageId}`, { signal: one.signal, cache: 'no-store' });
          if (res.status === 404) throw final('That answer is no longer on your computer. Press Regenerate.');
          if (!res.ok) throw new Error(`HTTP ${res.status}`);
          dbg(`connected from=${n}`);
          const rd = res.body.getReader(), dec = new TextDecoder(); let buf = '';
          while (!ended) {
            const { value, done } = await rd.read(); if (done) { if (!ended) dbg(`closed early lines=${n}`); break; }
            kick(); bad = 0; badSince = 0; m.reconn = false;
            buf += dec.decode(value, { stream: true });
            let nl;
            while ((nl = buf.indexOf('\n')) >= 0) {
              const line = buf.slice(0, nl).trim(); buf = buf.slice(nl + 1);
              if (line.startsWith('data:')) onLine(line.slice(5).trim());
            }
            if (C.cur === c) renderSoon();
          }
        } catch (e) {
          dbg(`dropped ${e.name}: ${e.message} lines=${n} silent=${one.signal.aborted}`);
          if (ctrl.signal.aborted || e.final) throw e;
        } finally { clearTimeout(wd); ctrl.signal.removeEventListener('abort', cut); one.abort(); }
        if (ended) break;
        const away = document.hidden;
        badSince = badSince || Date.now(); bad++;
        if (!away && bad > 8 && Date.now() - badSince > 120000) { keep = true; throw final('Lost the connection to your computer. Reopen this chat to pick the answer up again.'); }
        m.reconn = true; if (C.cur === c) renderSoon();
        await visibleSoon(Math.min(4000, 250 * bad));
        if (away) { bad = 0; badSince = 0; }
        if (ctrl.signal.aborted) throw new DOMException('stopped', 'AbortError');
      }
    } catch (e) {
      if (ctrl.signal.aborted) { if (!m.text && !m.reasoning) m.error = 'Stopped.'; }
      else m.error = e.final ? e.message : 'Lost the connection to your computer.';
    }
    if (m.thinking) { m.thinking = false; if (!resumed) m.thinkMs = performance.now() - t0; }
    m.text = m.text.replace(/^\s+/, '');
    { const g = memTags(m.text); if (g.notes.length) { m.text = g.text; if (Mem.enabled && Mem.auto) for (const t of g.notes.slice(0, 3)) { const it = await memAdd(t.text, t.topic, 'auto'); if (it && !m.remembered) m.remembered = it.id; } } }
    delete m.reconn; delete m.pending;
    if (!keep) delete m.stream;
    if (timings && timings.predicted_per_second) m.stats = `${Math.round(timings.predicted_per_second)} tok/s` + (resumed ? '' : ` · ${fmtMs(performance.now() - t0)}`);
    if (usage && usage.total_tokens) c.usage = usage.total_tokens; else if (timings) c.usage = (timings.prompt_n || 0) + (timings.cache_n || 0) + (timings.predicted_n || 0);
    dbg(`end ended=${ended} aborted=${ctrl.signal.aborted} lines=${n} text=${m.text.length} think=${m.reasoning.length} ${m.error ? 'err=' + errorKind(m.error) : 'ok'}`);
    if (C.streaming === ctrl) C.streaming = null;
    if (C.cur !== c) { syncSend(); return; }   // another chat is open now; the saved copy picks this up when reopened
    if (drawTimer) { clearTimeout(drawTimer); drawTimer = 0; }
    { const q = () => { const l = msgs.lastElementChild; return l && l.querySelector('details.think'); }, a = q(), keepOpen = a && a.open, top = a ? a.querySelector('.tt').scrollTop : 0;
      render(nearBottom()); const b = q(); if (b && keepOpen) { b.open = true; b.querySelector('.tt').scrollTop = top; } }
    save();
    if (!c.title && m.text && !m.error) nameChat(c);
  }
  function stop() { const s = C.streaming; if (!s) return; s.abort(); if (s.sid) post('/gw/llm/stop', { id: s.sid }).catch(() => {}); }
  async function nameChat(c) {
    const first = (c.messages.find(x => x.role === 'user') || {}).text || '';
    const fallback = first.split(/\s+/).slice(0, 6).join(' ').replace(/[.,:;!?]+$/, '') || 'Image chat';
    try {
      const r = await post('/llm/v1/chat/completions', { model: 'northstar-chat', max_tokens: 24, temperature: 0.3, chat_template_kwargs: { enable_thinking: false },
        messages: [{ role: 'user', content: `Write a short title (2 to 6 words) for a conversation that starts with this message. Reply with the title only, no quotes.\n\n${first.slice(0, 600)}` }] }, { 'X-Northstar-Chat': c.id });
      let t = ((r.choices && r.choices[0] && r.choices[0].message && r.choices[0].message.content) || '').replace(/<think>[\s\S]*?<\/think>/g, '').trim().split('\n')[0].replace(/^["'*#\s]+|["'*.\s]+$/g, '');
      c.title = t && t.length <= 60 ? t : fallback;
    } catch { c.title = fallback; }
    if (C.cur === c) $('#chatTitle').textContent = c.title;
    save();
  }
  async function props() {
    if (Date.now() - C.propsAt < 60000) return; C.propsAt = Date.now();
    try {
      const p = await req('/llm/props');
      C.nctx = (p.default_generation_settings && (p.default_generation_settings.n_ctx || (p.default_generation_settings.params && p.default_generation_settings.params.n_ctx))) || p.n_ctx || 0;
      C.vision = p.modalities ? !!p.modalities.vision : null;
      C.audio = p.modalities ? !!p.modalities.audio : null;   // llama-server with an audio projector (unverified here)
      syncAttach();
      renderCtx();
    } catch {}
  }
  function useInStudio(text) {
    const block = text.match(/```(?:prompt|text)?\s*\n([\s\S]*?)```/);
    const prompt = (block ? block[1] : text.replace(/```[\s\S]*?```/g, '')).trim().slice(0, 1500);
    cfg.image.prompt = prompt; save(); T.image.value = prompt; T.image.dispatchEvent(new Event('input'));
    setMode('image');
    goView('studio', { user: true });
    toast('Prompt sent to Studio. Press Generate when the model is ready.', 'info', 3200);
  }
  function askAbout(src) {
    goView('chat', { user: true });
    if (C.cur && C.cur.messages.length) startNew();
    C.attach = [{ kind: 'image', url: src }]; renderAttach();
    input.value = input.value || 'Describe this image in detail, then suggest three ways to make it better.'; autosizeIn(); syncSend();
  }

  /* ----- settings sheet ----- */
  $('#chatSetBtn').onclick = () => {
    const c = C.cur; const seg = $('#presetSeg'); seg.innerHTML = '';
    const sync = () => { for (const b of seg.children) b.setAttribute('aria-pressed', b.dataset.k === c.preset); $('#presetNote').textContent = (PRESETS.find(p => p[0] === c.preset) || PRESETS[3])[2]; };
    for (const [k, label, , sys] of PRESETS) {
      const b = el('button', null, label); b.type = 'button'; b.dataset.k = k;
      // Custom starts empty (only the box's grey hint shows), or with the custom instructions you wrote last; a
      // preset's own prompt is never carried over into it.
      b.onclick = () => {
        if (k === 'custom' && c.preset !== 'custom') c.system = PRESETS.some(p => p[3] && p[3] === c.system) || !c.system ? (pref.custom || '') : c.system;
        else if (k !== 'custom') c.system = sys;
        c.preset = k; $('#sysPrompt').value = c.system || ''; pref.preset = k; store.set('chatPrefs', pref); sync(); save();
      };
      seg.append(b);
    }
    $('#sysPrompt').value = c.system || ''; const tv = +c.temp || 0.7; $('#tempRange').value = tv; $('#tempVal').textContent = tv.toFixed(2); $('#tempRange').style.setProperty('--p', (tv / 1.5 * 100) + '%');
    $('#attFrames').value = pref.frames || 8; $('#attAudio').value = pref.audioSecs || 120;
    sync(); renderMem(); memLoad(); PrivateSearch.load(); $('#chatSheet').showModal();
  };
  $('#sysPrompt').oninput = e => { const c = C.cur; c.system = e.target.value; if (c.preset === 'custom' || !PRESETS.some(p => p[3] && p[3] === c.system)) { pref.custom = c.system; store.set('chatPrefs', pref); } const p = PRESETS.find(x => x[0] === c.preset); if (p && p[0] !== 'custom' && p[3] !== c.system) { c.preset = 'custom'; for (const b of $('#presetSeg').children) b.setAttribute('aria-pressed', b.dataset.k === 'custom'); } save(); };
  const setNum = (key, lo, hi, def) => e => { const v = Math.max(lo, Math.min(hi, Math.round(+e.target.value || def))); e.target.value = v; pref[key] = v; store.set('chatPrefs', pref); };
  $('#attFrames').onchange = setNum('frames', 2, 16, 8);
  $('#attAudio').onchange = setNum('audioSecs', 10, 600, 120);
  $('#memOn').onchange = e => post('/gw/memory/enabled', { on: e.target.checked }).then(memSet, x => { toast(x.message, 'error'); renderMem(); });
  $('#memAuto').onchange = e => post('/gw/memory/auto', { on: e.target.checked }).then(memSet, x => { toast(x.message, 'error'); renderMem(); });
  for (const [k, label] of MEM_TOPICS) $('#memNewTopic').append(new Option(label, k));
  $('#memNewTopic').value = 'other';
  const memAddBox = async () => { const i = $('#memNew'); if (await memAdd(i.value, $('#memNewTopic').value)) i.value = ''; };
  $('#memAddBtn').onclick = memAddBox;
  $('#memNew').onkeydown = e => { if (e.key === 'Enter') { e.preventDefault(); memAddBox(); } };
  $('#memSearch').oninput = e => { Mem.q = e.target.value; renderMem(); };
  // Clear all: the first tap asks, the second (within 5 s) forgets every note, with Undo.
  { let t = 0; $('#memClear').onclick = () => { const b = $('#memClear');
    if (!b.classList.contains('armed')) { b.classList.add('armed'); b.textContent = Mem.items.length === 1 ? 'Forget your 1 note?' : `Forget all ${Mem.items.length} notes?`; clearTimeout(t); t = setTimeout(renderMem, 5000); return; }
    clearTimeout(t); memDel(Mem.items.slice()); }; }
  $('#memOpen').onclick = openMem;
  $('#tempRange').oninput = e => { C.cur.temp = +e.target.value; pref.temp = C.cur.temp; store.set('chatPrefs', pref); $('#tempVal').textContent = C.cur.temp.toFixed(2); e.target.style.setProperty('--p', (C.cur.temp / 1.5 * 100) + '%'); save(); };

  function ideas() {
    const box = $('#chatIdeas'); box.innerHTML = '';
    for (const p of [...CHAT_IDEAS].sort(() => Math.random() - .5).slice(0, 3)) { const b = el('button', 'idea', p); b.type = 'button'; b.onclick = () => { input.value = p; autosizeIn(); syncSend(); input.focus(); }; box.append(b); }
  }
  let shown = false;
  async function resumeIfWriting(id) {
    let c; try { c = await req('/gw/chats/' + encodeURIComponent(id)); } catch { return; }
    const lm = (c.messages || [])[(c.messages || []).length - 1];
    if (lm && lm.role === 'assistant' && lm.stream && !C.cur.messages.length) open(id); else store.set('chatOpen', null);
  }
  async function show() {
    if (!shown) {
      shown = true; ideas();
      input.value = store.get('chatDraft', '') || ''; autosizeIn();
      if (!C.cur) C.cur = blank();
      render(true);
      memLoad();
      await loadList();
      // Chat opens on a new chat; older ones are in the list. The one exception: a reload while an
      // answer is still being written opens that chat, so it picks the answer up again (chat_resume_e2e.js).
      const last = store.get('chatOpen', null);
      if (last && C.list.some(c => c.id === last) && !C.cur.messages.length) resumeIfWriting(last);
    } else if (C.cur && C.cur.messages.length && !C.streaming && !C.queued) startNew();   // back from Studio or Code: a new chat
    else renderList();
    if (llmUp()) props();
    syncSend();
  }
  async function askAboutUrl(url) {
    try { const b = await (await fetch(url)).blob(); askAbout(await shrink(b)); } catch (e) { toast('Could not load that image: ' + e.message, 'error'); }
  }
  return { show, openMemory: openMem, syncSend, props, askAboutUrl, talk, stop, get streaming() { return !!C.streaming; }, get queued() { return !!C.queued; }, unqueue: () => { C.queued = null; syncSend(); } };
})();
