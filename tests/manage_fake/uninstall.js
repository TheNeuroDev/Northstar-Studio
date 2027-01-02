// What the made-up computer would lose and keep, and its uninstaller. G.un.now is what the window shows (null: none is open).
exports.start = (G, tell) => {
  const H = 'C:\\Northstar', U = G.un = { sizes: true, can: true, admin: true, started: true, asked: [], opened: 0, now: null };
  U.set = now => { U.now = now; if (now) G.m.works.uninstall = now; else delete G.m.works.uninstall; tell(); };
  const line = (key, text, more = '', bytes) => ({ key, text, more, ...(bytes === undefined ? {} : { bytes: U.sizes ? bytes : null }) });
  const refuse = () => !G.m.here && [403, { error: 'Northstar can only be uninstalled at the computer it is on, signed in as the person it belongs to.' }];
  return {
    uninstall(b, post) {
      if (!post) return {
        removed: [line('app', 'Northstar itself: the program, its pages, your settings and its logs', '', 214e6), line('engines', 'The engines it downloaded for Chat, Code, Image and video and Voice', '', 18.4e9), line('keys', 'The passwords and keys it saved, such as the one for Code'), line('window', 'The profile of Northstar\'s own window', 'Its cache and its sign-in on this PC. Your everyday browser is not touched.'), line('start', 'Its start with Windows, and its shortcuts on the desktop and in the Start menu'), line('remote', 'Its address for your phone and your other devices', 'Tailscale itself stays.')],
        stays: [line('studio', 'Your pictures, videos, speech and music from Studio'), line('chats', 'Your chats, and what Northstar remembers for you'), line('code', 'Your 3 Code projects'), line('voices', '2 voices you cloned')],
        keep: [{ name: 'Pictures, videos, speech and music', path: 'D:\\My pictures\\Studio' }, { name: 'Your chats', path: H + '\\Chats' }, { name: 'The voices you cloned', path: H + '\\voices-kept' }],
        models: { any: true, bytes: U.sizes ? 61.2e9 : null, count: 5, keep: [{ name: 'Your models', path: H + '\\models-kept' }] },
        home: H, can: U.can, needs_admin: U.admin, command: `powershell -ExecutionPolicy Bypass -File "${H}\\Engine\\tools\\uninstall.ps1"`, now: U.now };
      if (refuse()) return refuse(); if (U.now) return [409, { error: 'Its window is open on this computer already. Go on there, or close it first.' }];
      U.asked.push(b); if (!U.started) return { started: false, why: 'code 5', command: `powershell -ExecutionPolicy Bypass -File "${H}\\Engine\\tools\\uninstall.ps1" -Yes` };
      U.set({ state: 'asking' }); return { started: true };
    },
    'uninstall/open'(b, post) { if (!post) return [404, { error: 'not found' }]; if (refuse()) return refuse(); U.opened++; return { ok: true }; },
  };
};
