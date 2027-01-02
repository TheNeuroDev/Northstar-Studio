// What the made-up computer would lose and keep, and its uninstaller. G.un.now is what the window shows (null: none is open).
exports.start = (G, tell) => {
  const H = 'C:\\Northstar', U = G.un = { sizes: true, can: true, admin: true, started: true, asked: [], opened: 0, now: null, word: '', words: 0 };
  U.set = now => { U.now = now; if (now) G.m.works.uninstall = now; else delete G.m.works.uninstall; tell(); };
  const line = (key, text, more = '', bytes) => ({ key, text, more, ...(bytes === undefined ? {} : { bytes: U.sizes ? bytes : null }) });
  const refuse = () => !G.m.here && [403, { error: 'Northstar can be uninstalled only on its own PC, from the Windows account that owns it.' }];
  return {
    uninstall(b, post) {
      if (!post) return { ...(G.m.here ? { word: U.word = 'w' + ++U.words } : {}),
        removed: [line('app', 'Northstar: program, interface, settings and logs', '', 214e6), line('engines', 'The engines it downloaded for Chat, Code, Image and video and Voice', '', 18.4e9), line('keys', 'Stored passwords and keys, such as the one for Code'), line('window', 'The profile of the Northstar window', 'Its cache and sign-in on this PC. Other browsers are not affected.'), line('start', 'Start with Windows, and the desktop and Start menu shortcuts'), line('remote', 'The remote access address', 'Tailscale remains installed.')],
        stays: [line('studio', 'Your pictures, videos, speech and music from Studio'), line('chats', 'Your chats and memory'), line('code', 'Your 3 Code projects'), line('voices', '2 voices you cloned')],
        keep: [{ name: 'Pictures, videos, speech and music', path: 'D:\\My pictures\\Studio' }, { name: 'Your chats', path: H + '\\Chats' }, { name: 'The voices you cloned', path: H + '\\voices-kept' }],
        models: { any: true, bytes: U.sizes ? 61.2e9 : null, count: 5, keep: [{ name: 'Your models', path: H + '\\models-kept' }] },
        home: H, can: U.can, needs_admin: U.admin, command: `powershell -ExecutionPolicy Bypass -File "${H}\\Engine\\tools\\uninstall.ps1"`, now: U.now };
      if (refuse()) return refuse(); if (U.now) return [409, { error: 'The uninstaller is already open on this PC. Continue there, or close it first.' }];
      if (!U.word || b.word !== U.word) return [409, { error: 'This request has expired. Select Uninstall Northstar again.' }]; U.word = '';
      U.asked.push(b); if (!U.started) return { started: false, why: 'code 5', command: `powershell -ExecutionPolicy Bypass -File "${H}\\Engine\\tools\\uninstall.ps1" -Yes` };
      U.set({ state: 'waiting' }); return { started: true };
    },
    'uninstall/open'(b, post) { if (!post) return [404, { error: 'not found' }]; if (refuse()) return refuse(); U.opened++; return { ok: true }; },
  };
};
