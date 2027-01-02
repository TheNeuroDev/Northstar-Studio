// A made-up phone and push service. G.pings is what Northstar says; G.pingsGo(what) = what happens to the notifications meanwhile.
exports.start = (G, tell) => {
  const N = { on: false, server: 'https://ntfy.sh', topic: 'northstar-test', details: false, quiet: { on: false, from: '22:00', to: '07:00' }, types: { studio: true, codeDone: true, codeAsk: true, agent: true }, labels: { studio: 'Studio jobs finish or fail', codeDone: 'Code finishes a reply', codeAsk: 'Code needs your OK', agent: 'The Code agent sends you a ping' }, coming: [], error: '' };
  const P = G.pings = { key: 'BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8', address: 'https://test-pc.example.ts.net/', devices: [], trial: null, notify: N };
  let turn = 0; const news = (ask = 0) => { G.m.works = { ...G.m.works, pings: { turn: ++turn, ask } }; tell(); }, id = e => require('crypto').createHash('sha256').update(e).digest('hex').slice(0, 12), now = Date.now();
  G.device = o => ({ id: 'aaaaaaaaaaaa', name: 'iPhone', by: 'Apple', added: now - 864e5, ok: 0, came: 0, trouble: '', test: null, ...o });
  const trial = o => ({ device: 'iPhone', of: 50, sent: 0, came: 0, missing: [], slowest: null, state: 'runs', from: now, to: now + 2.9 * 864e5, next: now + 36e5, ...o });
  G.pingsGo = what => {
    if (what === 'arrives') P.devices[0].test.ms = 2100; if (what === 'fails') P.devices[0].test.why = 'Apple\'s service was too busy to take it.'; if (what === 'asks') return news(Date.now());
    if (P.trial) Object.assign(P.trial, { some: { sent: 38, came: 37, slowest: 4200, missing: [{ n: 12, at: now, why: '' }] }, all: { sent: 50, came: 50, slowest: 4200, missing: [], state: 'all', next: null }, missing: { sent: 50, came: 47, slowest: 4200, state: 'missing', next: null, missing: [{ n: 12, at: now, why: '' }, { n: 13, at: now, why: '' }, { n: 40, at: now, why: 'Apple\'s service was too busy to take it.' }] } }[what]);
    news();
  };
  return {
    pings(b, post) {
      if (post) {
        const d = P.devices.find(d => d.id === b.id);
        if (b.do === 'on') P.devices = [...P.devices.filter(d => d.id !== id(b.endpoint)), G.device({ id: id(b.endpoint), name: b.name, added: Date.now() })];
        if (b.do === 'off') P.devices = P.devices.filter(d => d.id !== b.id);
        if (b.do === 'test') d.test = { sent: Date.now(), ms: null, why: '' };
        if (b.do === 'trial') P.trial = trial({ device: d.name }); if (b.do === 'stop') P.trial.state = 'stopped';
        if (['came', 'front'].includes(b.do)) return { ok: true }; news();
      }
      const { notify, ...o } = P; return G.m.own ? { own: true, ...o } : { own: false };
    },
    '/gw/notify'(b, post) { if (post) { const { quiet, types, ...o } = b; Object.assign(N, o); Object.assign(N.quiet, quiet); Object.assign(N.types, types); } return N; },
  };
};
