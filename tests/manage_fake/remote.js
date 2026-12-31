// A made-up Tailscale. G.remote is what it says; a test ends the steps that wait for a person with G.remoteGoes(what).
exports.start = (G, tell) => {
  const ON = { address: 'https://test-pc.example.ts.net/', code: 'on', step: 'on' }, R = G.remote = { step: 'install', name: 'TEST-PC', host: 'test-pc.example.ts.net', address: '', code: 'off', taken: '', funnel: false, devices: [{ name: 'my-phone', kind: 'iPhone or iPad', online: true, at: null }, { name: 'laptop', kind: 'Windows computer', online: false, at: null }, { name: 'laptop', kind: 'Mac', online: false, at: null }], phone: null, waits: false, busy: '', link: '', error: '', details: '' };
  let n = 0; const news = () => { G.m.works = { ...G.m.works, remote: R.busy || R.waits ? { n: ++n, busy: R.busy, waits: R.waits } : undefined }; tell(); }, set = o => { Object.assign(R, o); news(); };
  G.remoteGoes = what => set({ installed: { step: 'sign-in', busy: '' }, link: { link: 'https://login.tailscale.com/a/0123456789ab' }, signed: { step: 'share', busy: '', link: '' }, consent: { link: 'https://login.tailscale.com/f/serve?node=n0123' }, shared: { ...ON, busy: '', link: '', waits: true, phone: null }, phone: { waits: false, phone: { kind: 'iPhone', name: 'my-phone', at: Date.now() } }, taken: { step: 'taken', busy: '', taken: 'http://127.0.0.1:8096' }, off: { step: 'share', busy: '', address: '', code: 'off', waits: false, phone: null }, fails: { busy: '', link: '', error: 'Tailscale isn\'t running on this computer. Start it, then try again.', details: 'made-up words of its own' } }[what]);
  return { remote(b, post) {
    if (post) {
      if (b.do !== 'check' && !G.m.here) return [403, { error: 'Do this at the computer that runs Northstar.' }];
      if (b.do === 'check') set({ waits: true, phone: null }); else set({ busy: b.do === 'stop' && R.step !== 'on' ? '' : b.do, link: '', error: '', details: '' });
    }
    return G.m.own ? { own: true, here: G.m.here, ...R } : { own: false };
  } };
};
