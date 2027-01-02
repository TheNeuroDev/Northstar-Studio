// Settings: the network mode (Connected or Offline first), a row in About Northstar, and the two switches for the internet that stand in
// Advanced. Changing the mode shows first what would change, line by line, as the program reads it from the real switches; nothing changes
// before Proceed. Program: engine-room\src\network.rs, GET and POST /api/v1/network. Map: AGENTS.md "Code map".
import { el, button, sheet } from 'kit';
import { live } from 'live';
import { ask, post, row, toggle, note, reveal, wrong } from 'manage-kit';
import { choice } from 'manage-power';

const API = '/api/v1/network', NAME = { connected: 'Connected', offline: 'Offline first' };
const SAID = { on: 'On', off: 'Off', available: 'Available', unavailable: 'Unavailable', files: 'Files only', running: 'Running', paused: 'Paused' };
// The mode, and who wants to hear of it: null while it isn't known, or on a computer without it.
export const net = { mode: null, hear: new Set(), set(v) { net.mode = v && NAME[v.mode] ? v.mode : null; for (const f of net.hear) f(net.mode); } };
export const offline = () => net.mode === 'offline';
live.on(kind => { const v = live.network; if (kind === 'network' && v && net.mode && v.mode !== net.mode) net.set(v); });   // changed on another device

// Code reads its rules when its workspace starts. running: it runs now, so a change counts only after a restart, which ends a response in progress.
const running = () => ask('/gw/code/settings').then(s => !!s.workspace, () => false), restart = () => post('/gw/code/settings/apply', {});

let win = null;
// What is about to change, in words. True when it was done.
function sure(v, to, code, go) {
  win = win || sheet('network', '', 'small-sheet'); const off = to === 'offline', l = v.changes || [], on = l.some(c => c.to === 'on');
  win.title.textContent = `Switch to ${NAME[to]}`;
  const list = el('ul', 'net-list'); for (const c of l) { const li = el('li'); li.append(el('b', null, c.name), el('span', null, `${SAID[c.from] || c.from} \u2192 ${SAID[c.to] || c.to}`)); list.append(li); }
  const text = off ? l.length ? 'The following settings change. They are remembered for a later switch to Connected.' : 'No setting changes.'
    : on ? 'The settings that were on before Offline first are restored.' : 'Online features become available. No setting is turned on: web search is in Chat, automatic checks are in Updates, and the other network settings are in Advanced.';
  const no = button('btn', 'Go Back', () => win.close()), yes = button('btn main', 'Proceed', async () => { no.disabled = yes.disabled = true; try { await go(); done = true; win.close(); } catch (e) { wrong(e); no.disabled = yes.disabled = false; } }), acts = el('div', 'sheet-row'); let done = false;
  acts.append(no, yes); win.body.replaceChildren(note(text), ...(l.length ? [list] : []), ...(code ? [note('Code restarts to apply its settings. A response in progress is stopped.')] : []), ...(off ? [note('Remote access is not affected. All other settings keep their values.')] : []), acts);
  return new Promise(ok => { win.d.addEventListener('close', () => ok(done), { once: true }); win.open(); no.focus(); });
}

// The row for About Northstar. It is there only on a computer that knows the mode.
export function mode(m) {
  const box = el('div', 'pad net-mode'), pick = choice('Network mode', Object.entries(NAME), async to => {
    const v = await ask(API); net.set(v); pick.set(v.mode); if (v.mode === to) return;   // read anew: another window can have changed it
    const code = (v.changes || []).some(c => /^code_/.test(c.key)) && await running();
    if (await sure(v, to, code, async () => { net.set(await post(API, { mode: to })); if (code) restart().catch(wrong); })) pick.set(to);
  }), says = note(''); box.append(pick, says); box.hidden = true;
  const show = is => { if (!is) return; pick.set(is); m.info.offline = is === 'offline'; says.textContent = is === 'offline' ? 'Nothing connects to the internet unless you request it. Individual network settings can still be turned on.' : 'Online features are available. Each has a setting of its own.'; for (const b of pick.querySelectorAll('button')) b.disabled = !m.info.own; reveal(box); };
  net.hear.add(show);
  return { box, async load() { try { net.set(await ask(API)); } catch (e) { if (e.status !== 404) console.error(e); } } };
}

// Web access in Code, and the weekly list of models: each where its own program keeps it. One that this computer doesn't have isn't there.
export function switches(m) {
  const late = el('div', 'mg-acts'), again = button('small', 'Restart Code', async () => { again.disabled = true; try { await restart(); late.hidden = true; } catch (e) { wrong(e); } again.disabled = false; });
  late.append(note('Code applies this after a restart. A response in progress is stopped.'), again); late.hidden = true; late.setAttribute('role', 'status');
  const card = el('div', 'card'), l = [
    ['Web access in Code', 'Web search and page reading by the Code agent', () => ask('/gw/code/settings').then(s => !!(s.websearch || s.webfetch)), on => post('/gw/code/settings', { websearch: on, webfetch: on }).then(s => { if (s.workspace) reveal(late); })],
    ['Model recommendations', 'Weekly refresh of the list behind "Runs well" and "Recommended"', () => ask('/gw/models/fit/weekly').then(s => typeof s.weekly === 'boolean' ? s.weekly : null), on => post('/gw/models/fit/weekly', { on })],
  ].map(([name, text, get, put]) => { const t = toggle(name, text, false, put); t.hidden = true; t.disabled = !m.info.own; card.append(t); return { t, get }; }), head = el('h3', null, 'Network');
  const part = el('div', 'mg-body'); part.append(head, card, late); part.hidden = true;
  const load = () => Promise.all(l.map(async ({ t, get }) => { try { const on = await get(); if (on == null) return; if (m.info.own) t.set(on); else t.setAttribute('aria-checked', on); t.hidden = false; reveal(part); } catch (e) { if (e.status !== 404) console.error(e); } }));
  net.hear.add(() => { if (!part.hidden) load(); });   // the mode turns them off and on
  return { part, load };
}
