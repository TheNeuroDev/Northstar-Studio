// The made-up updates: what is here, what there is, and an update that goes through its steps when a test says so (G.m.updates).
exports.start = (G, tell) => {
  const it = (key, name, by, now, offers = [], more = {}) => ({ key, name, by, page: 'https://example.test/' + key, now, offers, newest: offers.at(-1)?.version || now, newer: offers.length > 0, hold: '', trouble: '', before: '', ...more });
  const of = (version, tested, bytes = 0) => ({ version, tested, page: 'https://example.test/' + version, date: '2026-12-20', bytes });
  const u = G.m.updates = {
    v: { items: [it('northstar', 'Northstar', '', 'v1.0.0-test'), it('llm', 'Chat', 'llama.cpp', 'b100'), it('code', 'Code', 'OpenCode', '2.5.1'), it('image', 'Image and video', 'stable-diffusion.cpp', 'master-1117-0d71f96'), it('voice', 'Voice', 'Chatterbox', '')], auto: false, checked: null, trouble: '', history: [] },
    on: [], checking: false, asks: 0,
    // What a look finds.
    there: { northstar: [of('v1.0.1', true, 21e6)], llm: [of('b200', true, 795e6), of('b230', false, 799e6)], voice: [of('0.1.8', false)] },
    news() { return this.v.items.filter(i => i.offers.some(o => o.tested) || (i.key === 'northstar' && i.hold)).length; },
    say() { G.m.works = { ...G.m.works, updates: { on: this.on, checking: this.checking, news: this.news() } }; tell(); },
    set(key, o) { const i = this.on.find(i => i.key === key) || (this.on.push({ key, back: false, state: 'waiting', text: '', done: 0, total: 0, why: '', details: '' }), this.on.at(-1)); Object.assign(i, o); this.say(); },
    line: '',   // a version of Northstar that only the install line can put in, because no key is built in
    found() { this.checking = false; this.v.checked = Date.now(); for (const i of this.v.items) { i.offers = this.there[i.key] || []; if (i.key === 'northstar' && this.line) Object.assign(i, { offers: [], newer: true, newest: this.line, hold: `Version ${this.line.slice(1)} is there, but it can't be put in from here yet: paste the install line from Northstar's page on GitHub once more, and everything of yours stays.` }); if (i.key === 'image') { i.newer = true; i.newest = 'master-1300-aaaaaaa'; i.hold = 'Newer versions leave out something that Northstar needs.'; } } this.say(); },
    end(key, how, o = {}) { const i = this.v.items.find(i => i.key === key), to = o.to || i.offers[0]?.version || ''; this.v.history.unshift({ key, from: i.now, to, how, why: o.why || '', details: o.details || '', at: Date.now() }); if (how === 'done') { i.before = i.now; i.now = to; i.offers = i.offers.filter(x => x.version !== to && !x.tested); } this.set(key, { state: how, text: '', why: o.why || '', details: o.details || '' }); },
  };
  const all = () => ({ ...u.v, on: u.on, checking: u.checking, news: u.news() });
  return { updates(b, post) {
    if (!post) { u.asks++; return all(); }
    if (b.do === 'check') { u.checking = true; if (!u.slow) setTimeout(() => u.found(), 50); }
    else if (b.do === 'auto') u.v.auto = b.on;
    else if (b.do === 'all') for (const i of u.v.items) { const o = i.offers.find(o => o.tested); if (o) u.set(i.key, { state: 'waiting', text: 'Waiting its turn' }); }
    else if (b.do === 'update' || b.do === 'back') u.set(b.key, { back: b.do === 'back', state: 'waiting', text: 'Waiting its turn', why: '', details: '' });
    else if (b.do === 'stop') u.set(b.key, { state: 'stopped', text: '' });
    else return [400, { error: 'What?' }];
    u.say(); return all();
  } };
};
