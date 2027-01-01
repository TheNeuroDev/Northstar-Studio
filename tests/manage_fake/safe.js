// "Safety copy and recovery code" on the made-up computer. G.m.safe is what a test may change: { recovery, next, last, places, auto, waits,
// job, notices, short }. The code is made up too, and planted: a test looks for it everywhere else.
const MB = 1e6, GB = 1e9, DAY = 864e5, CODES = [['3K7Q-PLNT-ED00-8XWM-4TRG-C2HV-91ZB', 'K7QF'], ['5M2A-PLNT-ED11-0RGC-7VXE-J9DK-36WN', 'M2AX']];
exports.CODES = CODES;
exports.start = (G, tell) => {
  const at = Date.now() - 3 * DAY, ok = { ok: true }, clone = v => JSON.parse(JSON.stringify(v));
  const s = G.m.safe = { recovery: { is: 'none', made: null, name: '' }, next: 0, shown: null, last: null, auto: { on: false, every: 'week', to: '', next: null, why: '' }, job: null, notices: [], got: [], short: false, slow: 0,
    places: [{ path: 'E:\\', name: 'Backup (E:)', free: 220 * GB, total: 256 * GB, same: false, copies: [] }, { path: 'F:\\', name: 'Stick (F:)', free: 40 * MB, total: 8 * GB, same: null, copies: [] }],
    parts: [{ key: 'chats', n: 120, new: 30, here: 88, gone: 1, beside: 1, bytes: 0, left: [] }, { key: 'memory', n: 12, new: 2, here: 10, gone: 0, beside: 0, bytes: 0, left: [] }, { key: 'settings', n: 3, new: 1, here: 1, gone: 0, beside: 0, bytes: 0, left: ['What opens first: you have chosen something else on this PC, and that stays.'] }] };
  const HOLDS = { chats: 1204, memory: 12, gallery: 310, bytes: 80 * MB };
  s.copyOf = (o = {}) => { const c = s.recovery, made = o.made || Date.now(), d = new Date(made).toISOString().slice(0, 10), x = { folder: 'Northstar safety copy ' + d, made, bytes: HOLDS.bytes, chats: HOLDS.chats, computer: 'TEST-PC', code: c.made, name: c.name, alone: false, ours: true, ...o }; x.path = x.path || `E:\\${x.folder} ${String(s.got.length + s.places[0].copies.length).padStart(4, '0')}`; (s.places.find(p => x.path.startsWith(p.path)) || s.places[0]).copies.unshift(x); return x; };
  s.have = (k = 0) => { s.recovery = { is: 'checked', made: at, name: CODES[k][1] }; s.next = k + 1; };
  s.is = job => { s.job = job; if (job) G.m.works.safe = job.state === 'running' ? { do: job.do, state: job.state, alone: !!job.alone, text: job.text, done: job.done, total: job.total } : { do: job.do, state: job.state }; else delete G.m.works.safe; tell(); };
  s.run = (what, text, done = 0, total = 0, alone = false) => s.is({ do: what, state: 'running', alone, text, done, total });
  s.copied = (o = {}) => { const x = s.copyOf(o); s.last = { path: x.path, place: 'E:', at: x.made, code: x.code, name: x.name, bytes: x.bytes, chats: x.chats }; s.is(x.alone ? null : { do: 'copy', state: 'done', path: x.path, place: 'E:', bytes: x.bytes, chats: x.chats, memory: 12, gallery: 310, lost: 0, code: x.code, name: x.name }); return x; };
  const all = () => clone({ here: G.m.here, ways: { windows: true, chip: true, paper: s.recovery.is === 'checked' }, notices: s.notices, recovery: s.recovery, holds: HOLDS, last: s.last && { ...s.last, older: s.last.code !== s.recovery.made }, job: s.job, auto: s.auto });
  const home = f => (b, post) => !G.m.here ? [403, { error: 'That works only at the computer itself: the code and the copy open everything of yours.' }] : post === false ? [404, { error: 'not found' }] : f(b);
  const free = f => b => s.job && s.job.state === 'running' ? [409, { error: 'A safety copy is being made or read. Wait until that is done, or stop it.' }] : f(b);
  const plain = t => String(t || '').toUpperCase().replace(/[^0-9A-Z]/g, '');
  return {
    safe: all,
    'safe/places': () => G.m.here ? clone({ places: s.places, need: 80 * MB }) : [403, { error: 'no' }],
    'safe/code': home(() => { s.shown = s.next; s.next = (s.next + 1) % CODES.length; if (s.recovery.is !== 'checked') s.recovery = { is: 'unchecked', made: null, name: '' }; const [code, name] = CODES[s.shown]; return { code, name, computer: 'TEST-PC' }; }),
    'safe/confirm': home(b => { const t = plain(b.code); if (t.length !== 28) return [400, { error: `That can't be the code: it has ${t.length}. It has 28 letters and digits, in seven groups of four.` }]; if (s.shown == null || t !== plain(CODES[s.shown][0])) return [403, { error: 'That isn\'t the code that was shown. Compare it with your paper once more, letter by letter.' }]; s.recovery = { is: 'checked', made: Date.now(), name: CODES[s.shown][1] }; s.shown = null; return ok; }),
    'safe/place': home(b => /^[A-Z]:\\|^\\\\/.test(b.path) ? { path: b.path, name: b.path, free: 90 * GB, total: 0, same: null, copies: [] } : [400, { error: 'Write the whole path of the folder. It starts with the drive, for example E:\\, or with \\\\ for another computer.' }]),
    'safe/copy': free(b => { s.got.push(b.to); if (s.recovery.is !== 'checked') return [409, { error: 'Make your recovery code first. On another computer nothing else opens the copy.' }]; s.run('copy', 'Copying your chats'); return ok; }),
    'safe/auto': home(b => { s.set = b; if (b.to === 'F:\\') return [507, { error: 'There is not enough room there: the copy needs about 80 MB, and 40 MB are free.' }]; s.auto = { on: b.on, every: b.every, to: b.to, why: '', next: b.on ? (s.last ? s.last.at : Date.now()) + { day: 1, week: 7, month: 30 }[b.every] * DAY : null }; return all(); }),
    'safe/drop': home(free(b => { for (const p of s.places) p.copies = p.copies.filter(c => c.path !== b.path); if (s.last && s.last.path === b.path) s.last = null; return ok; })),
    'safe/look': home(free(b => { const c = s.places.flatMap(p => p.copies).find(c => c.path === b.path), i = CODES.findIndex(([code]) => plain(code) === plain(b.code)); if (!c) return [404, { error: 'There is no safety copy in that folder.' }]; if (i < 0 || CODES[i][1] !== c.name) return [403, { error: `This code doesn't open that copy. It opens with the recovery code named ${c.name} that you made on 2026-12-28.` }]; s.run('back', 'Opening the copy'); s.is({ do: 'back', state: 'looked', path: c.path, made: c.made, computer: 'TEST-PC', name: c.name, parts: s.parts, news: s.parts.some(p => p.new + p.beside) }); return ok; })),
    'safe/back': home(() => { s.run('back', 'Bringing back your chats', 10, 120); return ok; }),
    'safe/stop': () => { const j = s.job; if (j) { if (j.alone) { s.auto.why = 'You stopped the last one. Northstar tries again in a day.'; s.is(null); } else s.is({ do: j.do, state: 'stopped', text: j.do === 'copy' ? 'Stopped. Your data is as it was, and no half copy counts.' : 'Stopped. What has come back so far is whole, and what was here before is as it was.' }); } return ok; },
    'safe/close': () => { s.is(null); return ok; },
  };
};
