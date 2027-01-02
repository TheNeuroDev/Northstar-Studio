// The made-up computer's side of the new Chat, for tests\frame_fake.js. It answers as engine-room\src\chat\routes.rs does (fields, codes, what Stop
// stops, what Find finds): what differs here, the page's tests can't see. tests\chats_real_e2e.js runs the page with the real one. It keeps chats as the engine room does (messages as a tree, each send once),
// writes made-up answers word by word and tells every page that has the chat open. What a test wants of it is in G.talk:
//   fail (every POST is refused with these words), failAfter (so many sends are kept and answered with an error all the same), mute (sends get no answer),
//   words (ms per word), say(text) -> what it answers, model: {name, vision, ...}, load (ms), hold (nothing is written), cut, steps, notes, sources
const LOREM = 'Quiet lakes warm up early in June, and most small towns beside them have a public beach. Bring a towel, water and something to read.';
module.exports = (G, now) => {
  const T = G.talk = { words: 12, load: 0, hold: false, set: { net: 0, open: 'last', memory: 'show', web: true, web_ready: true, web_show: false, think: false, persona: '', creativity: .7, longest: 0, frames: 8, sound_secs: 120, aloud: false, voice: true, online: true, model: { name: 'Test Model 35B Instruct', vision: true, audio: false, ctx: 32768 } },
    models: [{ file: 'model-0.gguf', name: 'Test Model 35B Instruct', bytes: 20e9, ctx: 32768, sees: false, hears: false, current: true, ready: true, runs: 'well' }, { file: 'model-1.gguf', name: 'Test Vision 12B', bytes: 8e9, sees: true, hears: true, ctx: 65536, current: false, ready: true, runs: 'well' }, { file: 'model-2.gguf', name: 'Test Large 120B', bytes: 70e9, sees: false, hears: false, current: false, ready: true, runs: 'slowly' }],
    memory: [{ id: 'm_1', text: 'Lives near a lake', topic: 'about', at: now, from: 'you' }, { id: 'm_2', text: 'Likes short answers', topic: 'prefs', at: now, from: 'auto' }], say: () => LOREM, extra: {}, file: {}, fail: null, sends: 0, web: { enabled: true, route: 'tor', proxy: '', preview: false, fetch: true, installed: true, engines: ['duckduckgo', 'brave'], allEngines: ['duckduckgo', 'brave', 'bing', 'google', 'qwant'] } };
  const chats = new Map(), asks = new Map(), pages = new Set(); let n = 100, sync = 1, id = 0;
  const day = 864e5, chat = (id, title, at, more = {}) => { const c = { id, title, at, pinned: false, web: true, think: false, msgs: new Map(), shown: 0, sync: 1, ...more }; chats.set(id, c); return c; };
  const add = (c, role, text, parent = c.shown, more = {}) => { const m = { n: ++n, role, text, at: Date.now(), parent, ...more }; c.msgs.set(m.n, m); c.shown = m.n; return m; };
  const talk = (c, l) => { for (const [r, t, more] of l) add(c, r, t, c.shown, more); return c; };
  talk(chat('c_trip01', 'Plan a weekend trip', now - 6e5), [['user', 'Where should I go for a quiet weekend by the water?'], ['assistant', 'A lake is usually calmer than the coast.\n\n1. **Pick a small town** with a public beach.\n2. **Go midweek** if you can.\n3. **Book a room with a kitchen**, so you eat when you like.\n\nWant a packing list too?', { stats: '52 tok/s, 3.1 s' }], ['user', 'Yes, for two days.'], ['assistant', 'Two shirts, one warm layer, swimwear, a towel, sandals, sunscreen, a book and a charger.', { stats: '54 tok/s, 1.2 s' }]]);
  talk(chat('c_noon01', 'Why the sky is blue at noon', now - 7e6), [['user', 'Why is the sky blue at noon?'], ['assistant', 'Air scatters short waves of light more than long ones.']]);
  talk(chat('c_loop01', 'Fix a loop in a Python script', now - day * 1.0), [['user', 'My loop never ends.'], ['assistant', 'The counter is never raised:\n\n```python\nwhile i < 10:\n    print(i)\n    i += 1\n```']]);
  talk(chat('c_dinner1', 'Dinner ideas for six people who all eat something different', now - day * 4, { pinned: true }), [['user', 'Dinner for six?'], ['assistant', 'Build your own tacos.']]);
  talk(chat('c_oldone1', 'Names for a boat', now - day * 40), [['user', 'Names for a small boat?'], ['assistant', 'Second Wind.']]);
  const path = c => { const l = []; for (let m = c.msgs.get(c.shown); m; m = c.msgs.get(m.parent)) l.unshift(m); return l; };
  const sib = (c, m) => [...c.msgs.values()].filter(x => x.parent === m.parent && x.role === m.role);
  const seen = (c, m) => { const { parent, soFar, ask, ...o } = m, s = sib(c, m); if (s.length > 1) o.at_of = [s.indexOf(m) + 1, s.length]; if (m.state) { delete o.text; delete o.think; } return o; };
  const LAST = 60;
  const put = (r, k, o) => r.write(`event: ${k}\ndata: ${JSON.stringify(o)}\n\n`);
  function tellOne(p) {
    const c = chats.get(p.id); if (!p.id) return; if (!c || c.gone) return put(p.r, 'chat', { id: p.id, gone: true });
    const all = path(c), first = Math.max(0, all.length - LAST), l = all.slice(first), out = [];
    for (const m of l) { const t = JSON.stringify(seen(c, m)); if (p.sent.get(m.n) !== t) { p.sent.set(m.n, t); out.push(seen(c, m)); } }
    put(p.r, 'chat', { id: c.id, title: c.title, named: !!c.named, pinned: c.pinned, web: c.web, think: c.think, total: all.length, first, order: l.map(m => m.n), messages: out, sync: c.sync, ctx: { used: 5200, all: 32768 }, private: c.id.startsWith('p_'), ...(c.persona ? { persona: c.persona } : {}), ...(c.creativity != null ? { creativity: c.creativity } : {}), ...(p.was ? {} : c.draft ? { draft: c.draft } : {}) }); p.was = true;
    for (const m of l) if (m.state) { p.at.delete(m.n); piece(p, c, m); }
  }
  function piece(p, c, m) { const f = p.at.get(m.n) || { text: 0, think: 0 }, o = { id: c.id, n: m.n, step: m.step || '' }; for (const k of ['text', 'think']) { const v = k === 'text' ? m.soFar || '' : m.think || ''; if (v.length > f[k] || !p.at.has(m.n)) o[k] = { at: f[k], more: v.slice(f[k]) }; f[k] = v.length; } p.at.set(m.n, f); put(p.r, 'piece', o); }
  const writing = () => [...chats.values()].filter(c => !c.id.startsWith('p_') && [...c.msgs.values()].some(m => m.state)).map(c => c.id);
  const tell = c => { c.sync++; sync++; for (const p of pages) { if (p.id === c.id) tellOne(p); put(p.r, 'chats', { sync, net: T.set.net, writing: writing() }); } };
  T.news = () => { for (const c of chats.values()) tell(c); };
  const pieces = (c, m) => { for (const p of pages) if (p.id === c.id && p.sent.has(m.n)) piece(p, c, m); };
  const wait = ms => new Promise(r => setTimeout(r, ms));
  async function write(c) {
    if (c.busy) return; c.busy = true;
    for (let m; (m = [...c.msgs.values()].find(m => m.state === 'waiting'));) {
      const x = T.extra; while (T.hold && m.state) await wait(20); if (!m.state) continue;
      if (T.load) { m.step = 'Waiting for the model'; pieces(c, m); await wait(T.load); m.step = ''; }
      m.state = 'writing'; if (x.step) { m.step = x.step; pieces(c, m); await wait(300); m.step = ''; } if (x.asks) { m.asks = x.asks; tell(c); while (m.asks && m.state) await wait(20); } tell(c);
      for (const w of (x.think || '').split(/(?<= )/)) if (w && m.state) { m.think = (m.think || '') + w; pieces(c, m); await wait(T.words); }
      const u = c.msgs.get(m.parent), all = m.rest || T.say(u ? u.text : ''); m.soFar = m.soFar || '';
      for (const w of all.split(/(?<=\s)/)) { if (!m.state) break; if (x.cutAt && m.soFar.length > x.cutAt) { m.cut = { why: 'full', say: 'The maximum response length was reached.' }; m.rest = all.slice(m.soFar.length); break; } m.soFar += w; pieces(c, m); await wait(T.words); }
      m.text = m.soFar; delete m.soFar; delete m.state; m.stats = '52 tok/s, 2.4 s'; if (m.think) m.think_ms = 4000; if (x.after && !m.cut) Object.assign(m, JSON.parse(JSON.stringify(x.after))); if (!c.title) c.title = (u.text || 'A picture').split(' ').slice(0, 5).join(' '); c.at = Date.now(); tell(c);
    } c.busy = false;
  }
  const no = (error, code = 400, word = code === 404 ? 'gone' : code === 500 ? 'store' : 'bad') => ({ code, body: { error, code: word } }), ok = o => ({ body: { ok: true, ...o } });
  const say = (c, b, parent, key) => { if (asks.has(b.ask)) return asks.get(b.ask); const u = key === 'again' ? c.msgs.get(parent) : add(c, 'user', b.text || '', parent, { images: (b.images || []).length || b.keepPics ? [...(b.keepPics || []), ...(b.images || []).map((_, i) => `/api/v1/chat/file/ab/${'x'.repeat(i + 3)}.jpg`)] : undefined, files: [...(b.keepFiles || []), ...(b.files || []).map(f => T.files.get(f)).filter(Boolean)] }), a = add(c, 'assistant', '', u.n, { state: 'waiting' }), r = ok({ n: u.n, answer: a.n }); asks.set(b.ask, r); c.at = Date.now(); tell(c); write(c); return r; };
  T.files = new Map(); T.over = new Set(); T.chats = chats; T.long = (id, k) => { const c = chat(id, 'A very long chat', now - 1000); for (let i = 1; i <= k / 2; i++) talk(c, [['user', `Question number ${i}?`], ['assistant', `Answer number ${i}. ${LOREM.slice(0, 40 + i * 37 % 90)}`]]); return c; }; T.tell = tell; T.path = path;
  return {
    connect(r, id) { const p = { r, id, sent: new Map(), at: new Map() }; pages.add(p); r.on('close', () => pages.delete(p)); put(r, 'chats', { sync, net: T.set.net, writing: writing() }); tellOne(p); },
    answer(p, u, post, b) {
      if (p === '/gw/memory' && !post) return { body: { enabled: T.set.memory !== 'off', auto: true, items: T.memory } };
      if (p === '/gw/memory/add') { T.memory.push({ id: 'm_' + ++id + 'x', text: b.text, topic: b.topic, at: Date.now(), from: 'you' }); return ok(); } if (p === '/gw/memory/edit') { T.memory.find(m => m.id === b.id).text = b.text; return ok(); } if (p === '/gw/memory/delete') { T.memory = T.memory.filter(m => !b.ids.includes(m.id)); return ok(); } if (p === '/gw/memory/restore') { T.memory.push(...b.items); return ok(); }
      if (p === '/gw/search') { if (post) Object.assign(T.web, b); return { body: T.web }; } if (p === '/gw/talk/start') { G.st = { ...G.st, speech: 'ready' }; G.tell('status'); return ok(); } if (p === '/gw/talk/stt') return { body: { text: 'words from the microphone' } }; if (p === '/gw/talk/say') { T.said = [...(T.said || []), b.text]; const w = Buffer.alloc(44 + 1600); w.write('RIFF', 0); w.writeUInt32LE(1636, 4); w.write('WAVEfmt ', 8); w.writeUInt32LE(16, 16); w.writeUInt16LE(1, 20); w.writeUInt16LE(1, 22); w.writeUInt32LE(8000, 24); w.writeUInt32LE(16000, 28); w.writeUInt16LE(2, 32); w.writeUInt16LE(16, 34); w.write('data', 36); w.writeUInt32LE(1600, 40); return { body: { wav: w.toString('base64') } }; }
      if (p === '/api/v1/deleted/restore') { for (const i of b.ids) { const c = chats.get(i); if (c) { c.gone = false; tell(c); } } return ok(); }
      if (p === '/gw/models/use') { for (const m of T.models) m.current = m.file === b.path; const m = T.models.find(m => m.current); T.set.model = { ...T.set.model, name: m.name, vision: m.sees }; G.st = { ...G.st, chat_model: m.name }; G.tell('status'); return ok({ name: m.name }); }
      if (!p.startsWith('/api/v1/chat/')) return null; const what = p.slice(13), c = chats.get(b.chat || u.searchParams.get('chat')); if (T.fail && post) return no(T.fail, 500);
      if (what === 'list') return { body: { sync, chats: [...chats.values()].filter(c => !c.gone && !c.id.startsWith('p_')).sort((a, b) => b.pinned - a.pinned || b.at - a.at).map(c => ({ id: c.id, title: c.title, at: c.at, pinned: c.pinned, count: c.msgs.size, writing: writing().includes(c.id) })) } };
      if (what === 'before') { const l = path(c), i = l.findIndex(m => m.n === +u.searchParams.get('n')), first = Math.max(0, i - LAST); T.befores = (T.befores || 0) + 1; return { body: { first, messages: l.slice(first, i).map(m => seen(c, m)) } }; }
      if (c === undefined && T.over.has(b.chat) && what !== 'delete' && what !== 'draft') return no('This private chat has ended. Nothing was saved.', 410, 'gone');
      // Whole words, the last one as it begins. A name that fits is a hit without a number; of one chat three at most.
      if (what === 'look') { const f = c && ((c.msgs.get(+u.searchParams.get('n')) || {}).files || [])[+u.searchParams.get('i')]; return f && f.look ? { body: { pages: [], more: false, pictures: [], times: null, sound: null, ...(T.looks || {})[f.name] } } : no('This file no longer exists.', 404, 'gone'); }
      if (what === 'find') {
        const w = (u.searchParams.get('q').toLowerCase().match(/[\p{L}\p{N}]+/gu) || []), hit = t => { const l = (t || '').toLowerCase().match(/[\p{L}\p{N}]+/gu) || []; return w.length && w.every((x, i) => l.some(y => i === w.length - 1 ? y.startsWith(x) : y === x)); }, l = [];
        const bit = t => { const i = t.toLowerCase().indexOf(w[0]), e = Math.max(...w.map(x => t.toLowerCase().indexOf(x, i) + x.length)); return (i > 24 ? '...' : '') + t.slice(Math.max(0, i - 24), i) + '\u00ab' + t.slice(i, e) + '\u00bb' + t.slice(e, e + 30); }, here = [...chats.values()].filter(c => !c.gone && !c.id.startsWith('p_'));
        for (const c of here) if (hit(c.title)) l.push({ chat: c.id, title: c.title, n: null, role: 'title', bit: bit(c.title) }); for (const c of here) l.push(...[...c.msgs.values()].filter(m => hit(m.text)).slice(0, 3).map(m => ({ chat: c.id, title: c.title, n: m.n, role: m.role, bit: bit(m.text) }))); return { body: { found: l.slice(0, 40) } };
      }
      if (what === 'settings') { if (post) { const k = Object.keys(b).find(k => !['open', 'memory', 'web', 'web_show', 'think', 'persona', 'creativity', 'longest', 'frames', 'sound_secs', 'aloud'].includes(k)); if (k) return no(`${k} is not a valid Chat setting or value.`); Object.assign(T.set, b); } return { body: { ...T.set, ...(T.draft ? { draft: T.draft } : {}) } }; } if (what === 'draft') { T.drafts = [...(T.drafts || []), b]; const d = b.text || b.files.length ? { text: b.text, files: b.files } : null; if (c) c.draft = d; else if (!b.chat) T.draft = d; return ok(); } if (what === 'models') return { body: { models: T.models, coming: false } };
      if (what === 'file' && post) { T.lastFile = b; T.uploads = [...(T.uploads || []), b]; const i = 'f_' + String(++id).padStart(8, '0'); T.files.set(i, { kind: b.kind, name: b.name, pages: (b.pages || []).length, chars: (b.pages || []).join('').length, bytes: b.bytes, open: null }); return wait(T.file.ms || 0).then(() => ({ body: { id: i, kind: b.kind, name: b.name, pages: (b.pages || []).length, chars: 10, tokens: 10, room: 20000, scans: false, fits: true, longer: null, ...T.file.says } })); }
      if (what === 'send') { T.sends++; T.sent = b; if (T.mute) return new Promise(() => {}); if (!(b.text || '').trim() && !(b.images || []).length && !(b.files || []).length) return no('The message is empty.', 400, 'empty'); if ((b.files || []).some(f => !T.files.has(f))) return no('An attached file is no longer available. Attach it again.', 410, 'file'); if (c) c.draft = null; else T.draft = null; if (T.lose) { T.lose--; if (T.lost !== false) { const c = chats.get(b.chat) || chat(b.chat, '', Date.now()); say(c, b, c.shown); } return { lost: true }; } const c2 = c || chat(b.chat, b.chat.startsWith('p_') ? 'Private chat' : '', Date.now(), { web: b.web, think: b.think }); const r = say(c2, b, c2.shown); if (T.failAfter) { T.failAfter--; return no('Northstar could not save or read this. Previously saved data is intact. Details are in front-door.log.', 500); } return r; }
      if (what === 'delete' && b.chat.startsWith('p_')) { T.ended = b.chat; T.over.add(b.chat); if (c) { c.gone = true; chats.delete(c.id); } return ok(); } if (!c && what !== 'longer') return no('This chat no longer exists. It may have been deleted on another device.', 404); const m = c && c.msgs.get(b.n);
      if (what === 'edit') { b.keepPics = b.keep.filter(k => typeof k === 'string'); b.keepFiles = b.keep.filter(k => typeof k === 'number').map(i => m.files[i]); return say(c, b, m.parent); } if (what === 'again') return say(c, b, m.parent, 'again');
      if (what === 'go-on') { m.soFar = m.text; delete m.cut; m.state = 'waiting'; T.extra = {}; tell(c); write(c); return ok(); }
      if (what === 'stop') { T.stops = [...(T.stops || []), b.n]; for (const m of c.msgs.values()) if (m.state && (b.n ? b.n === m.n : m.state === 'writing')) {   // without a number: what is being written, never what waits
        m.text = m.soFar || ''; m.rest = LOREM.slice(m.text.length); delete m.state; delete m.asks; m.cut = { why: 'stopped', say: 'Stopped.' }; if (!b.n) break; } tell(c); return ok(); }
      if (what === 'show') { let to = m; if (!m) return no('This message no longer exists.', 404); if (!b.step && path(c).includes(m)) return ok(); if (b.step) { const s = sib(c, m); to = s[s.indexOf(m) + b.step]; } if (!to) return ok(); for (let k; (k = [...c.msgs.values()].filter(x => x.parent === to.n).at(-1));) to = k; c.shown = to.n; tell(c); return ok(); }
      if (what === 'set') { for (const k of ['title', 'pinned', 'web', 'think', 'persona', 'creativity']) if (k in b) c[k] = b[k]; if (b.title) c.named = true; tell(c); return ok(); }
      if (what === 'delete') { c.gone = true; tell(c); return ok(); } if (what === 'export') return { text: `# ${c.title}\n` };
      if (what === 'note') { const x = m.notes.find(x => x.i === b.i); x.state = { undo: 'undone', keep: 'saved', no: 'undone' }[b.do]; tell(c); return ok(); }
      if (what === 'preview') { if (!m.asks) return no('This search is no longer waiting for approval.', 409, 'late'); delete m.asks; T.asked = b.q; tell(c); return ok(); } if (what === 'longer') { T.set.model.ctx = b.ctx; return ok(); }
      return no('not found', 404);
    },
  };
};
