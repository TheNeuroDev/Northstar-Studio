// A made-up graphics card that reports what it uses. G.power is what a test may change.
exports.start = G => {
  const day = n => { const d = new Date(); d.setHours(12, 0, 0, 0); d.setDate(d.getDate() - n); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`; };
  const P = G.power = { available: true, on: true, count: 'work', currency: 'USD', price: 0.25, own: false, guessed: true };
  const of = n => n % 7 === 3 ? {} : { chat: 40 + n * 3, image: 120 - n * 2, cad: n % 5 ? 0.02 : 12, load: 6, idle: 200 };   // days ago
  const sum = (n, k) => { const o = {}; for (let i = 0; i < n; i++) for (const [x, wh] of Object.entries(of(i))) o[x] = (o[x] || 0) + wh; return o; };
  const monday = (new Date().getDay() + 6) % 7, first = new Date().getDate() - 1;
  return { power(b, post) {
    if (post) {
      if ('price' in b && !(b.price >= 0)) return [400, { error: 'The price for a kWh must be a number, like 0.17.' }];
      for (const k of ['on', 'count', 'currency']) if (k in b) P[k] = b[k]; if ('price' in b) Object.assign(P, { price: b.price, own: true });
      G.st = { ...G.st, cost: P.on ? { today_c: 19.8, idle_c: 3.4, all_c: 23.2, count: P.count, currency: P.currency, w: 80 } : null };
    }
    return { ...P, card: 'A test card', w: P.on ? 80 : null, since: day(200), from: { today: day(0), week: day(monday), month: day(first) }, sums: { today: sum(1), week: sum(monday + 1), month: sum(first + 1), all: sum(200) }, days: Array.from({ length: 31 }, (_, i) => ({ day: day(30 - i), wh: of(30 - i) })) };
  } };
};
