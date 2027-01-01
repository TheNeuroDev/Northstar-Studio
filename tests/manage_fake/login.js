// The sign-in of the made-up computer (engine-room\src\login\settings.rs). G.login is what a test may change: word (the password, '' = none),
// keys, devices, recovery, files. It checks a proof as the real one does, but takes any answer of a passkey that is known here.
exports.start = G => {
  const now = Date.now(), L = G.login = { on: false, word: '', recovery: 'none', files: { on: false, can: false, why: 'Make a recovery code first, and type it in once. Without it a forgotten password would mean that your chats are gone.' }, keys: [], devices: [], address: { name: 'localhost', open: '' }, tries: 0, after: 0, invite: null };
  const me = how => ({ id: 'aaaa000011112222', name: 'Windows, Edge', where: 'At this computer', how, made: now, used: now, this: true });
  const stands = () => ({ on: L.on, own: true, here: true, password: !!L.word, recovery: L.recovery, address: L.address, files: L.files, after: L.after, invite: L.invite, passkeys: L.on ? L.keys : [], devices: L.on ? L.devices : [] });
  // What a changed thing answers: how it stands now, or a no.
  const proven = (b, f) => { const p = b.proof || {}; if (L.on && !(p.passkey ? L.keys.some(k => k.id === p.passkey.id) : p.password && p.password === L.word)) { L.tries++; return [403, L.tries > 4 ? { error: 'That password isn\'t right. Try again in 5 seconds.', wait: 5 } : { error: 'That password isn\'t right.' }]; } L.tries = 0; return f() || stands(); };
  const post = f => (b, is) => is ? f(b) : [404, { error: 'not found' }];
  return {
    login: stands,
    'login/password': post(b => String(b.password || '').length < 8 ? [400, { error: 'Your password needs at least 8 characters.' }] : proven(b, () => { L.word = b.password; L.on = true; L.devices = [me('password')]; })),
    'login/ask': post(b => b.for === 'new' ? { challenge: 'AAAAAAAAAAAAAAAAAAAAAA', rp: { id: L.address.name, name: 'Northstar' }, user: { id: 'AQ', name: 'Northstar', displayName: 'Northstar' }, pubKeyCredParams: [{ type: 'public-key', alg: -7 }], authenticatorSelection: { residentKey: 'preferred', userVerification: 'required' }, attestation: 'none', excludeCredentials: [], timeout: 300000 } : { challenge: 'AAAAAAAAAAAAAAAAAAAAAA', rpId: L.address.name, allowCredentials: L.keys.map(k => ({ type: 'public-key', id: k.id })), userVerification: 'required', timeout: 300000 }),
    'login/add': post(b => proven(b, () => { if (!L.on && L.recovery !== 'checked') return [409, { error: 'Set a password first, or make a recovery code. Otherwise a lost passkey would lock you out.' }]; L.keys.push({ id: b.passkey.id, name: 'Windows, Edge', at: L.address.name, here: true, made: now, used: now }); if (!L.on) L.devices = [me('passkey')]; L.on = true; })),
    'login/remove': post(b => proven(b, () => { if (L.keys.length === 1 && !L.word) return [409, { error: 'That is your only way to sign in. Set a password first, or turn the sign-in off.' }]; L.keys = L.keys.filter(k => k.id !== b.id); })),
    'login/off': post(b => proven(b, () => { Object.assign(L, { on: false, word: '', after: 0, keys: [], devices: [] }); L.files = { ...L.files, on: false }; })),
    'login/files': post(b => proven(b, () => { L.files = { ...L.files, on: !!b.on }; })),
    'login/after': post(b => [0, 5, 15, 60, 240].includes(b.minutes) ? (L.after = b.minutes, stands()) : [400, { error: 'Pick one of the times on the page.' }]),
    'login/invite': post(b => proven(b, () => { L.invite = Date.now() + 300000; return { code: 'K7QF-2MHX', ends: L.invite }; })),
    'login/lock': post(b => { L.locked = b.all ? 'all' : 'this'; return { ok: true, out: 1 }; }),
    'login/device': post(b => { L.devices = L.devices.filter(d => d.id !== b.id); return stands(); }),
  };
};
