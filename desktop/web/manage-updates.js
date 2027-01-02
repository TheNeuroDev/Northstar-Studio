// Manage > Updates: Northstar itself and every project it uses. It looks only when you press the button, or once a day with the switch on.
// Each update keeps the version before and goes back by itself when it doesn't work here. Program: engine-room\src\manage\updates.rs.
import { el, button } from 'kit';
import { live } from 'live';
import { say } from 'say';
import { D, size, many, dot, row, list, toggle, bar, words, reveal, note, ask, post, wrong, gap } from 'manage-kit';
import { net } from 'manage-network';

const NAMES = {};
const day = t => new Date(t).toLocaleDateString(undefined, { day: 'numeric', month: 'long' }), clock = t => new Date(t).toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' });
const when = t => { const d = new Date(t).toDateString(), n = Date.now(); return (d === new Date(n).toDateString() ? 'today' : d === new Date(n - 864e5).toDateString() ? 'yesterday' : day(t)) + ' at ' + clock(t); };
const plain = v => v.replace(/^v(?=\d)/, '');
const ENDED = ['done', 'back', 'failed', 'stopped'];
export const TESTED = 'Tested with Northstar', NEW = 'New, not tested on Northstar yet';

function make(body, m) {
  let now = null, on = [], checking = false, asks = 0; const sent = new Set(), none = gap(body, 'Updates');
  const can = m.info.own !== false;
  const head = el('div', 'card'), look = row({ name: 'Check for updates', note: 'Northstar releases and bundled components. Connects only when pressed.' });
  const check = button('small main', 'Check for updates', () => { checking = true; draw(); send({ do: 'check' }); }), all = button('small', 'Update all', () => send({ do: 'all' }), D.get);
  look.row.classList.add('wide'); look.press(check); look.side.setAttribute('role', 'status'); head.append(look.row);
  const auto = toggle('Automatic checks', 'Checks once a day and reports available updates. Nothing is installed automatically.', false, async to => take(await post('updates', { do: 'auto', on: to })));
  head.append(auto);
  const bulk = el('div', 'mg-acts'), skipped = note(''); bulk.append(all, skipped); bulk.hidden = true;
  const box = el('div', 'card'), rows = list(box, i => i.key, item), past = el('div', 'upd-past'), pastHead = el('h3', null, 'Update history'), pastBox = el('div', 'card'), pastRows = list(pastBox, h => h.key + h.at, story);
  past.append(pastHead, pastBox); past.hidden = true; box.hidden = true;
  body.append(head, bulk, box, past);
  if (!can) for (const b of [check, all, auto]) b.disabled = true;

  // An answer that comes late must not undo what is newer.
  // The same thing pressed twice is asked for once.
  async function send(what) { const k = what.do + (what.key || ''); if (sent.has(k)) return; sent.add(k); const n = ++asks; try { const v = await post('updates', what); if (n === asks) take(v); } catch (e) { if (what.do === 'check') checking = false; wrong(e); draw(); } finally { sent.delete(k); } }
  async function fresh() { const n = ++asks; try { const v = await ask('updates'); if (n === asks) take(v); } catch (e) { if (n !== asks) return; if (now) draw(); else none.fail(e, fresh); } }
  function take(v) { if (!v || !v.items) return; none.over(); now = v; on = v.on || []; checking = v.checking; draw(); }

  const show = (n, is) => { if (is) reveal(n); else n.hidden = true; };
  // Nobody can say whether these are up to date: the look at them failed, or their own version can't be told and nothing newer was found to offer.
  const unknown = i => !!i.trouble || !i.now && !i.offers.length;
  function draw() {
    const busy = on.some(o => !ENDED.includes(o.state));
    check.disabled = !can || checking; words(check.lastChild, checking ? 'Checking' : 'Check for updates');
    if (!now) return;
    auto.set(now.auto); for (const i of now.items) NAMES[i.key] = i.name;
    const free = i => i.offers.length && !on.some(o => o.key === i.key && !ENDED.includes(o.state));
    const good = now.items.filter(i => free(i) && i.offers.some(o => o.tested && !o.bad)), un = now.items.filter(i => free(i) && !i.offers.some(o => o.tested && !o.bad));
    const n = good.length + un.length + now.items.filter(i => i.key === 'northstar' && i.newer && i.hold).length;   // one that only the install line can put in is there too
    const blind = now.items.filter(unknown), not = blind.length ? `${blind.length} of ${now.items.length} components could not be checked: ${blind.map(i => i.name).join(', ')}.` : '';
    look.say('note', now.trouble ? `${now.trouble}${now.checked ? ` Last checked ${when(now.checked)}.` : ''}` : now.checked ? `Last checked ${when(now.checked)}. ${[n ? many(n, 'update') + ' available.' : not ? '' : 'Everything is up to date.', not].filter(Boolean).join(' ')}` : 'Official Northstar releases and new versions of bundled components.');
    show(bulk, good.length > 0 && good.length + un.length > 1); all.disabled = !can;
    if (un.length) words(skipped, `Update all skips untested versions${un.some(i => i.offers.some(o => o.bad)) ? ' and versions that failed on this PC' : ''} (${un.map(i => i.name).join(', ')}). ${un.length === 1 ? 'It' : 'Each'} can be updated individually.`); skipped.hidden = !un.length;
    show(box, true); rows.set(now.items);
    show(past, now.history.length > 0); pastRows.set(now.history.slice(0, 6));
  }

  // One project: its version, what there is, and what goes on with it.
  function item(first) {
    const r = row({ name: first.name }), more = el('div', 'upd-more'), key = first.key; r.row.classList.add('upd'); r.t.append(more);
    const what = el('p', 'upd-now'), meter = bar(0), offers = el('div', 'upd-offers'), foot = el('div', 'mg-acts'), lines = list(offers, o => o.version, offer);
    what.setAttribute('role', 'status'); meter.hidden = true; what.hidden = true; more.append(what, meter, offers, foot);
    const page = el('a', 'upd-link', 'Project page'); page.target = '_blank'; page.rel = 'noreferrer';
    const stop = button('small', 'Stop', () => send({ do: 'stop', key })), back = button('small', '', () => send({ do: 'back', key })), details = button('small', 'Show details', () => wrong({ message: why.details, data: { error: why.why, details: why.details }, status: 1 }));
    back.append(el('span')); foot.append(details, back, page, stop); let it = first, why = {};
    function offer(o) {
      const l = el('div', 'upd-offer'), t = el('div', 'upd-offer-t'), b = el('b'), tag = el('span', 'tag'), s = el('small'), a = el('a', 'upd-link', 'Release notes'); a.target = '_blank'; a.rel = 'noreferrer';
      const go = button('small main', 'Update', () => send({ do: 'update', key, version: o.version })); t.append(b, tag, s, a); l.append(t, go);
      return { row: l, set(n) { o = n; b.textContent = plain(o.version); tag.textContent = o.tested ? TESTED : NEW; tag.className = 'tag ' + (o.tested ? 'good' : 'soso'); s.textContent = dot(o.bad && 'Failed on this PC last time', o.date && day(o.date), o.bytes ? size(o.bytes) : ''); s.hidden = !s.textContent; a.href = o.page; go.setAttribute('aria-label', `Update ${it.name} to ${plain(o.version)}`); go.disabled = !can; } };
    }
    return { row: r.row, set(i) {
      it = i; const o = on.find(o => o.key === key), works = o && !ENDED.includes(o.state), ended = o && !works ? o : null, last = now.history.find(h => h.key === key);
      why = ended && ended.why ? ended : {};
      r.say('name', i.name); r.say('note', dot(i.by && 'Powered by ' + i.by, i.now ? 'Version ' + plain(i.now) : 'Version unknown'));
      const text = works ? dot(o.text, o.state === 'getting' && o.total ? `${size(o.done)} of ${size(o.total)}` : '') : ended ? { done: o.back ? 'Previous version restored.' : 'Update installed.', back: o.why, failed: o.why, stopped: 'Stopped. Nothing was changed.' }[ended.state] : i.trouble ? i.trouble : i.hold && (i.newer || key === 'code') ? i.hold : now.checked && !i.offers.length ? i.now ? 'Up to date' : 'Available updates can\'t be determined without the installed version.' : '';
      if (text) words(what, text); what.hidden = !text; what.classList.toggle('bad', !!ended && ['back', 'failed'].includes(ended.state));
      meter.hidden = !works; if (works) meter.set(o.state === 'getting' && o.total ? o.done / o.total : o.state === 'waiting' ? 0 : null); meter.setAttribute('aria-label', 'Update of ' + i.name);
      lines.set(works ? [] : i.offers);
      stop.hidden = !works || !['waiting', 'getting'].includes(o.state); details.hidden = !why.details;
      back.hidden = works || !i.before || !can; if (i.before) words(back.lastChild, i.before === '?' ? 'Restore previous version' : `Restore ${plain(i.before)}`); back.title = last && last.how === 'done' ? `Replaced ${when(last.at)}` : '';
      page.hidden = works || !!i.offers.length || !now.checked; page.href = i.page; page.setAttribute('aria-label', `Project page of ${i.by || i.name}`);
      foot.hidden = [...foot.children].every(c => c.hidden);
    } };
  }
  function story(h) {
    const r = row(), d = button('small', 'Details', () => h.how === 'done' ? say(h.details, { seconds: 15 }) : wrong({ message: h.details, data: { error: h.why || 'Output', details: h.details }, status: 1 }));
    return { row: r.row, set(n) { h = n; const to = h.to ? plain(h.to) : 'the previous version';
      r.say('name', { done: `${NAMES[h.key] || h.key}: updated to ${to}`, back: `${NAMES[h.key] || h.key}: ${to} failed on this PC`, failed: `${NAMES[h.key] || h.key}: update to ${to} failed` }[h.how]); r.say('note', dot(h.why, when(h.at))); r.press(...(h.details ? [d] : [])); } };
  }

  net.hear.add(() => { if (now) fresh(); });   // the network mode turns the automatic checks off and on
  return {
    show: fresh,
    live(kind) {
      const l = kind === 'manage' && live.manage && live.manage.updates;
      if (!l || !l.on) return;
      const was = checking || on.some(o => !ENDED.includes(o.state)), were = JSON.stringify(on.map(o => [o.key, o.state])); checking = l.checking; on = l.on;
      const is = checking || on.some(o => !ENDED.includes(o.state));
      // One that has just ended is drawn with what there is now, or its old offers would be back for a moment.
      if (now && !on.some(o => ENDED.includes(o.state) && !were.includes(JSON.stringify([o.key, o.state])))) draw(); if ((was && !is) || were !== JSON.stringify(on.map(o => [o.key, o.state]))) fresh();   // what is there and what happened has changed
    },
  };
}
export default { id: 'updates', title: 'Updates', make };
