// The made-up computer behind the new Manage (frame_fake.js asks it for everything under /api/v1/manage). Each section has a file of its
// own in tests\manage_fake\: exports.start = (G, tell) -> { '<path>': (body, post, url) => value or [code, value] }. G.m is what a test may
// change, down which addresses fail, works what the page hears as "manage" while something goes on. A path with its first / is one of another address (/gw/models).
const fs = require('fs'), path = require('path'), DIR = path.join(__dirname, 'manage_fake');
exports.start = (G, tell) => {
  G.m = { here: true, own: true, works: {}, down: [] }; const all = { '': () => ({ version: '1.0.0-test', commit: 'abc1234', name: 'TEST-PC', here: G.m.here, own: G.m.own }) };
  for (const f of fs.readdirSync(DIR).filter(f => f.endsWith('.js')).sort()) Object.assign(all, require(path.join(DIR, f)).start(G, tell));
  const at = p => p[0] !== '/' ? '' : all[p] ? p : Object.keys(all).find(k => k.endsWith('/*') && p.startsWith(k.slice(0, -1)));   // "/api/v1/downloads/*": all below it
  return {
    get works() { return G.m.works; },
    // Another account's device looks at models and downloads, and changes none of them: as with everything under /api/v1/manage.
    async other(p, b, post, u) { if (post && !G.m.own && /^\/(gw\/(models|picker)|api\/v1\/(models|downloads))\//.test(p) && !/\/look$/.test(p)) return [403, { error: 'Only the owner of this PC can change this, on the PC or on a device with the same Tailscale account.' }]; const r = await all[at(p)](b, post, u); return Array.isArray(r) && typeof r[0] === 'number' ? r : [200, r]; }, has: p => !!at(p),
    async answer(p, b, post, u) {
      if (post && !G.m.own) return [403, { error: 'Only the owner of this PC can change this, on the PC or on a device with the same Tailscale account.' }];
      const k = p.replace(/^\//, ''), f = all[k]; if (!f) return [404, { error: 'not found' }];
      if (!post && G.m.down.includes(k)) return [500, { error: 'You cannot call a method on a null-valued expression.' }];
      const r = await f(b, post, u); return Array.isArray(r) && typeof r[0] === 'number' ? r : [200, r];
    },
  };
};
