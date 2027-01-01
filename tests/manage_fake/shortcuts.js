// This computer's icons, as desktop\gw\setup.ps1 tells of them (GET, POST /gw/shortcuts). G.m.icons is what a test may change; noIcon: Windows refuses.
exports.start = G => {
  G.m.icons = { asked: true, desktop: true, start: false, taken: false };
  return { '/gw/shortcuts': (b, post) => { if (post && !G.m.here) return [403, { error: 'Icons can only be added at the computer that runs Northstar, by the Windows user it runs as.' }]; if (post && G.m.noIcon) return [409, { error: 'The icon could not be changed: test' }]; if (post) Object.assign(G.m.icons, b); return G.m.here ? { here: true, ...G.m.icons } : { here: false, asked: true, desktop: false, start: false, taken: false }; } };
};
