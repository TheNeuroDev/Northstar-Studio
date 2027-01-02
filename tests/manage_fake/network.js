// The network mode of the made-up computer, in the shape of engine-room\src\network.rs. G.net: the switches as they are, for a test to change. late: so many ms its answer takes.
exports.start = (G, say = () => {}) => {
  G.net = { mode: 'connected', on: { chat_search: true, code_web: true, code_pages: true, updates: true, picks: false, phone: true }, was: null, downloads: [] };
  const NAMES = { chat_search: 'Web search in Chat', code_web: 'Web search in Code', code_pages: 'Web page reading in Code', updates: 'Automatic update checks', picks: 'Weekly refresh of model recommendations', phone: 'Phone notifications' };
  const changes = () => {
    const n = G.net, off = n.mode === 'connected', l = [];
    for (const [key, name] of Object.entries(NAMES)) { const gone = key === 'phone' ? 'unavailable' : 'off'; if (off ? n.on[key] : (n.was || []).includes(key) && !n.on[key]) l.push({ key, name, from: off ? 'on' : gone, to: off ? gone : 'on' }); }
    l.push({ key: 'links', name: 'Model links', from: off ? 'available' : 'files', to: off ? 'files' : 'available' });
    for (const d of n.downloads) l.push({ key: 'download', name: d, from: off ? 'running' : 'paused', to: off ? 'paused' : 'running' });
    return l;
  };
  const told = () => G.net.mode ? { mode: G.net.mode, ...(G.m.own ? { remembered: !!G.net.was, changes: changes() } : {}) } : [404, { error: 'not found' }];
  return {
    async '/api/v1/network'(b, post) { if (G.net.late) await new Promise(r => setTimeout(r, G.net.late));
      const n = G.net; if (!post) return told(); if (!G.m.own) return [403, { error: 'Only the owner of this PC can change this.' }]; if (n.down) return [500, { error: 'The network mode could not be saved. Nothing was changed.' }];
      if (b.mode !== n.mode) { if (b.mode === 'offline') { n.was = Object.keys(n.on).filter(k => n.on[k]); for (const k of n.was) n.on[k] = false; } else { for (const k of n.was || []) n.on[k] = true; n.was = null; } n.mode = b.mode; say('network'); } return told();
    },
    '/gw/code/settings'(b, post) { if (post && 'websearch' in b) G.net.on.code_web = !!b.websearch; if (post && 'webfetch' in b) G.net.on.code_pages = !!b.webfetch; return { ...require('../mock').codeSettings(), websearch: G.net.on.code_web, webfetch: G.net.on.code_pages, workspace: !!G.net.runs }; },
    '/gw/code/settings/apply'(b, post) { if (post) G.net.restarts = (G.net.restarts || 0) + 1; return [202, { ok: true, applying: true }]; },
    '/gw/models/fit/weekly'(b, post) { if (post) G.net.on.picks = !!b.on; return { weekly: G.net.on.picks }; },
  };
};
