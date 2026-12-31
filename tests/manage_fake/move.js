// "Move to another PC" on the made-up computer: a file is made, one is looked at and taken in, step by step as the test says.
// G.m.move is what a test may change: { job, last, counting, password, found, show }.
const GB = 1e9, MB = 1e6;
exports.start = (G, tell) => {
  const K = [['chats', 'Chats', 1204, 78 * MB], ['memory', 'Memory notes', 12, 2000], ['settings', 'Settings', 3, 0], ['voices', 'Your voices', 2, 3 * MB], ['gallery', 'Gallery', 310, 1.1 * GB], ['code', 'Code projects', 2, 40 * MB], ['models', 'Models', 3, 22 * GB]];
  const s = G.m.move = { job: null, last: null, counting: false, password: '', show: true, got: null,
    kinds: K.map(([key, name, n, bytes]) => ({ key, name, n, bytes })), models: [{ id: 'llm/a.gguf', name: 'a.gguf', bytes: 9 * GB }, { id: 'llm/b.gguf', name: 'b.gguf', bytes: 8 * GB }, { id: 'image/c.safetensors', name: 'c.safetensors', bytes: 5 * GB }], code: [{ id: 'demo', name: 'demo', bytes: 30 * MB }, { id: 'game', name: 'game', bytes: 10 * MB }],
    to: [{ path: 'C:\\Users\\You\\Downloads', free: 300 * GB }], found: [{ path: 'C:\\Users\\You\\Downloads\\Northstar 2026-12-30.northstar', name: 'Northstar 2026-12-30.northstar', bytes: 1.2 * GB, at: 1798600000000 }], left: ['Sign-ins and keys: you enter them again on the other PC.', 'The chats inside Code.'],
    parts: [{ key: 'chats', name: 'Chats', n: 40, new: 30, here: 8, gone: 1, beside: 1, bytes: 20 * MB, left: [] }, { key: 'settings', name: 'Settings', n: 3, new: 2, here: 0, gone: 0, beside: 0, bytes: 0, left: ['What opens first: you have chosen something else on this PC, and that stays.'] }, { key: 'models', name: 'Models', n: 1, new: 1, here: 0, gone: 0, beside: 0, bytes: 9 * GB, left: [] }] };
  s.is = job => { if (job && s.job && job.state === s.job.state && job.state !== 'running') { G.m.works.move = { do: job.do, state: 'running', text: '' }; tell(); }   // as in life: between two ends something ran
    s.job = job; if (job) G.m.works.move = job.state === 'running' ? job : { do: job.do, state: job.state }; else delete G.m.works.move; tell(); };
  const run = (what, text, done = 0, total = 0) => s.is({ do: what, state: 'running', text, done, total }), ok = { ok: true };
  s.run = run; s.looked = (o = {}) => s.is({ do: 'in', state: 'looked', name: 'Northstar 2026-12-30.northstar', bytes: 1.2 * GB, locked: false, made: 1798600000000, version: '1.0.0', parts: s.parts, short: null, left: s.left, ...o });
  const busy = f => (...a) => s.job && s.job.state === 'running' ? [409, { error: 'An export is running. Wait until it is done, or stop it.' }] : f(...a);
  return {
    move: () => ({ kinds: s.counting ? [] : s.kinds, models: s.models, code: s.code, to: s.to, counting: s.counting, left: s.left, job: s.job, last: s.last, found: G.m.here ? s.found : [], show: G.m.here && s.show }),
    'move/out': busy(b => { s.got = b; run('out', 'Adding your chats'); return ok; }),
    'move/look': busy(b => { s.got = b; if (b.path === 'D:\\nope') return [404, { error: 'There is no such file. Check the path: it starts with the drive, for example D:\\.' }]; if (s.password && b.password !== s.password) { s.is({ do: 'in', state: 'password', name: 'Northstar 2026-12-30.northstar' }); return b.password ? [403, { error: 'That password doesn\'t open this file.' }] : ok; } s.looked(); return ok; }),
    'move/upload': () => { s.looked({ name: 'mine.northstar' }); return ok; },
    'move/in': busy(b => { s.got = b; run('in', 'Taking in your chats', 5 * MB, 9 * GB); return ok; }),
    'move/stop': () => { const j = s.job; if (j) s.is({ do: j.do, state: 'stopped', text: j.do === 'in' ? 'Stopped. What has come in so far is whole, and what was here before is as it was.' : 'Stopped. Nothing of yours was changed.', ...(j.do === 'in' ? { parts: s.parts } : {}) }); return ok; },
    'move/close': () => { s.is(null); return ok; },
    'move/show': () => { s.shown = true; return ok; },
  };
};
