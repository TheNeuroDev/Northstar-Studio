// Manage > Power and cost: what your graphics card says it used, and what that costs at your price. Nothing here is guessed: a card that
// reports nothing has no such section. Program: engine-room\src\manage\power.rs. Map: AGENTS.md "Code map".
import { el, arrows, cash } from 'kit';
import { live } from 'live';
import { ask, post, row, words, list, note, there, wrong } from 'manage-kit';

const NAME = { chat: 'Chat', code: 'Code', image: 'Pictures', video: 'Videos', voice: 'Voice', music: 'Music', clip: 'Clips', cad: '3D models', load: 'Loading models', other: 'Other', idle: 'Northstar open, nothing made' };
const SPANS = [['today', 'Today'], ['week', '7 days'], ['month', '30 days'], ['year', '12 months']];
export const power = wh => wh >= 1000 ? (wh / 1000).toLocaleString(undefined, { maximumFractionDigits: 1 }) + ' kWh' : (wh >= 10 || !wh ? Math.round(wh) : wh.toFixed(1)) + ' Wh';
const dated = (d, long) => new Date(d + 'T12:00').toLocaleDateString(undefined, long ? { weekday: 'long', day: 'numeric', month: 'long' } : { day: 'numeric', month: 'short' });

// Two or more words, one of which counts. The arrow keys move, and a press that the computer refuses goes back.
export function choice(name, all, pick) {
  const f = el('fieldset', 'choice'), r = el('div', 'choice-row'); f.append(el('legend', null, name), r);
  const set = v => { for (const b of r.children) b.setAttribute('aria-pressed', b.dataset.k === v); }; let is = '';
  for (const [k, l] of all) { const b = el('button', null, l); b.type = 'button'; b.dataset.k = k; b.onclick = async () => { if (k === is) return; const was = is; f.set(k); try { await pick(k); } catch (e) { f.set(was); wrong(e); } }; r.append(b); }
  arrows(r, () => [...r.children]); f.set = v => { is = v; set(v); }; return f;
}

export default { id: 'power', title: 'Power and cost', make(body, m, sec) {
  let p = null, span = 'month', at = 0, day = 29, seen = false; sec.show(false);
  const see = is => { if (is !== seen) sec.show(seen = is); };
  const money = wh => cash(wh / 1000 * p.price, p.currency), all = () => p.count === 'all';
  const sum = o => Object.entries(o).reduce((n, [k, wh]) => n + (k !== 'idle' || all() ? wh : 0), 0);
  const save = async o => { p = await post('power', o); draw(); live.soon(); };

  const what = choice('Count the power of', [['off', 'Off'], ['gpu', 'GPU only']], k => save({ on: k === 'gpu' }));
  const when = choice('When', [['work', 'While Northstar works'], ['all', 'Whenever Northstar is open']], k => save({ count: k }));
  const switches = el('div', 'card pad'), about = note(''); switches.append(what, when, about); body.append(switches);

  const rest = el('div', 'mg-body'), price = el('input'), cur = el('select'), priceSays = note('');
  // The price, as it stands on a bill: 0.17, or 0,17.
  price.inputMode = 'decimal'; price.autocomplete = 'off'; price.id = 'pwPrice'; cur.setAttribute('aria-label', 'Currency'); price.setAttribute('aria-describedby', priceSays.id = 'pwSays');
  const put = async o => { try { await save(o); words(priceSays, 'Saved. It counts for everything measured so far, too.'); } catch (e) { draw(true); wrong(e); } };
  price.onchange = () => { const t = price.value.trim().replace(',', '.'), n = Number(t); if (!t || !(n >= 0)) { words(priceSays, 'That is no price. Write it like 0.17.'); price.setAttribute('aria-invalid', 'true'); return; } price.removeAttribute('aria-invalid'); if (n !== p.price || !p.own) put({ price: n }); };
  price.onkeydown = e => { if (e.key === 'Enter') price.blur(); };
  cur.onchange = () => put({ currency: cur.value });
  const label = el('label', null, 'Price per kWh'); label.htmlFor = price.id;
  const line = el('div', 'pw-price'); line.append(label, price, cur); const bill = el('div', 'card pad'); bill.append(line, priceSays);

  // Each total once; the one you press is what the list below is about.
  const tiles = el('div', 'pw-spans'), shown = {}; tiles.setAttribute('role', 'group'); tiles.setAttribute('aria-label', 'Cost');
  for (const [k, l] of SPANS) { const b = el('button'), n = el('b'), e = el('small'); b.type = 'button'; b.append(el('span', null, l), n, e); b.onclick = () => { span = k; draw(); }; shown[k] = { b, n, e }; tiles.append(b); }
  arrows(tiles, () => [...tiles.children]);

  // One bar a day. The slider over them is the browser's own: arrow keys, a finger, the mouse and a screen reader all read the days with it.
  const chart = el('div', 'pw-chart'), bars = el('div', 'pw-bars'), pick = el('input'), read = el('p', 'pw-read'), ends = el('div', 'pw-ends'); bars.setAttribute('aria-hidden', 'true'); read.setAttribute('aria-hidden', 'true');
  Object.assign(pick, { type: 'range', min: 0, max: 29, step: 1, value: 29 }); pick.setAttribute('aria-label', 'Cost by day, the last 30 days');
  for (let i = 0; i < 30; i++) bars.append(el('i')); ends.append(el('span'), el('span', null, 'Today')); ends.setAttribute('aria-hidden', 'true');
  pick.oninput = () => { day = +pick.value; drawDay(); };
  pick.onpointerdown = pick.onpointermove = e => { const b = pick.getBoundingClientRect(), n = Math.max(0, Math.min(29, Math.floor((e.clientX - b.left) / b.width * 30))); if (n !== day) { pick.value = day = n; drawDay(); } };   // an iPhone's own slider only moves when its knob is held
  const plot = el('div', 'pw-plot'); plot.append(bars, pick); chart.append(read, plot, ends);
  const card = el('div', 'card pad'); card.append(chart);
  const head = el('h3'), by = el('div', 'card'), none = note('Nothing was measured in this time.'), since = note('');
  const rows = list(by, x => x.k, x => { const r = row({ name: NAME[x.k] || NAME.other }); return { row: r.row, set(x) { r.say('note', power(x.wh)); r.say('side', money(x.wh)); } }; });
  rest.append(tiles, card, head, by, none, since, bill);

  function drawDay() {
    const d = p.days[day]; if (!d) return; const wh = sum(d.wh), t = `${day === 29 ? 'Today' : dated(d.day, true)}: ${money(wh)}, ${power(wh)}`;
    pick.setAttribute('aria-valuetext', t); read.textContent = t; [...bars.children].forEach((b, i) => b.classList.toggle('at', i === day));
  }
  function currencies() {
    if (cur.options.length) return; let l = []; try { l = Intl.supportedValuesOf('currency'); } catch {} if (!l.includes(p.currency)) l.push(p.currency);
    const is = {}; let names = null; try { names = new Intl.DisplayNames(undefined, { type: 'currency' }); } catch {} for (const c of l) is[c] = names ? names.of(c) : c;
    const say = c => { let s = c; try { s = new Intl.NumberFormat(undefined, { style: 'currency', currency: c, currencyDisplay: 'narrowSymbol' }).formatToParts(1).find(x => x.type === 'currency').value; } catch {} return `${is[c] === c ? c : `${is[c]} (${c})`}${s === c ? '' : ', ' + s}`; };
    cur.append(...l.sort((a, b) => is[a].localeCompare(is[b])).map(c => { const o = el('option', null, say(c)); o.value = c; return o; }));
  }
  function draw(anew) {
    see(p.available); if (!p.available) return;
    what.set(p.on ? 'gpu' : 'off'); when.set(p.count === 'all' ? 'all' : 'work');
    there(when, p.on, () => switches.insertBefore(when, about)); now(); if (!p.on) return there(rest, false);
    currencies(); cur.value = p.currency; if (anew || document.activeElement !== price) price.value = p.price.toLocaleString(undefined, { useGrouping: false, maximumFractionDigits: 6 });
    if (!priceSays.textContent) priceSays.textContent = p.own ? 'On your bill: the whole amount divided by the kWh you used.' : 'This is only an example. Yours is on your bill: the whole amount divided by the kWh you used.';
    for (const [k] of SPANS) { const wh = sum(p.sums[k]); words(shown[k].n, money(wh)); words(shown[k].e, power(wh)); shown[k].b.setAttribute('aria-pressed', k === span); }
    const most = Math.max(...p.days.map(d => sum(d.wh)), 1e-9), first = { today: 29, week: 23 }[span] || 0;
    [...bars.children].forEach((b, i) => { const wh = p.days[i] ? sum(p.days[i].wh) : 0; b.style.height = wh ? Math.max(3, wh / most * 100) + '%' : '2px'; b.classList.toggle('none', !wh); b.classList.toggle('out', i < first); });
    card.hidden = most <= 1e-9; ends.firstChild.textContent = dated(p.days[0].day); drawDay();
    words(head, 'What it was for: ' + SPANS.find(s => s[0] === span)[1].toLowerCase());
    const l = Object.entries(p.sums[span]).filter(([k, wh]) => wh > 0 && (k !== 'idle' || all())).sort((a, b) => b[1] - a[1]).map(([k, wh]) => ({ k, wh })); rows.set(l); by.hidden = !l.length; none.hidden = !!l.length;
    words(since, p.since ? `Measured since ${dated(p.since, true)}.${p.guessed ? ' What an earlier Northstar counted was partly guessed, so it isn\'t shown here.' : ''}` : 'The first numbers come once Northstar works.');
    there(rest, true, () => body.append(rest));
  }
  function now() {
    const w = p.on && live.status && live.status.cost && live.status.cost.w;
    words(about, p.on ? `Your graphics card says itself what it uses${w ? `: ${Math.round(w)} W right now` : ''}. The rest of the computer isn't counted, so your bill is higher than this.` : 'Nothing is measured, and Status shows no cost. What was measured before is kept.');
  }
  async function load() { at = performance.now(); try { p = await ask('power'); draw(); } catch (e) { console.error(e); } }
  return { show: load, live(kind) { if (kind !== 'status' || !p || !p.available) return; now(); if (p.on && performance.now() - at > 30000) load(); } };
} };
