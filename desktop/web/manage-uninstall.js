// Manage > Uninstall Northstar: what gets removed, what stays, where that is, and the button. It works only at the computer itself: there
// a window opens (tools\uninstall-window.ps1) that asks Windows for permission, shows how it goes, and is still there when this page has
// nobody left to answer it. Program: engine-room\src\manage\uninstall.rs. Map: AGENTS.md "Code map".
import { el, icon, button } from 'kit';
import { live } from 'live';
import { D, ask, post, twice, list, copy, words, come, leave, size, wrong, note, gap } from 'manage-kit';

const TICK = '<path d="M5 12.5l4.5 4.5L19 7.5"/>', FOLDER = '<path d="M3.5 7.5a2 2 0 012-2h3.6l2 2.4h7.4a2 2 0 012 2v7.6a2 2 0 01-2 2h-13a2 2 0 01-2-2v-10z"/>';
// A bulleted list whose lines stay while it changes.
function bullets(name) {
  const h = el('h3', null, name), ul = el('ul', 'un-list'); h.id = 'un-' + name.replace(/\W+/g, '-').toLowerCase(); ul.setAttribute('aria-labelledby', h.id);
  const l = list(ul, i => i.key, () => { const row = el('li'), t = el('span'), b = el('small', 'un-size'), more = el('small'); row.append(t, ' ', b, more);
    return { row, set(i) { words(t, i.text + '.'); b.textContent = i.bytes ? size(i.bytes) : ''; words(more, i.more || ''); more.hidden = !i.more; } }; });
  return { h, ul, set: i => l.set(i) };
}
function make(body, m) {
  const none = gap(body, 'What gets removed'), here = m.info.here, gone = bullets('What gets removed'), stay = bullets('What stays on your PC'), where = el('div', 'un-where'), act = el('div', 'un-act'), says = el('div', 'un-says'); says.setAttribute('role', 'status');
  let data = null, models = false, at = '', poll = 0, seen = false, asked = false;
  body.classList.add('un');

  // The box for the models, with what they take. Only where the button is.
  const box = button('tick-row', '', () => { models = !models; box.setAttribute('aria-checked', models); draw(); }), tick = el('i', 'tick'), bt = el('span'), bs = el('small'); tick.append(icon(TICK)); bt.append(el('b', null, 'Also delete my models'), bs); box.append(tick, bt); box.setAttribute('role', 'checkbox'); box.setAttribute('aria-checked', 'false');
  const card = el('div', 'card'); card.append(box);
  // Where your things are: one folder for all that lies in it, and a line for each that doesn't.
  const home = copy(''), more = el('div', 'un-more'), others = list(more, k => k.path, k => { const row = el('div'), t = el('small', null, k.name); row.append(t, copy(k.path)); return { row }; });
  const show = button('btn', 'Open my files', async () => { show.disabled = true; try { await post('uninstall/open'); } catch (e) { wrong(e); } show.disabled = false; }, FOLDER);
  where.append(el('h3', null, 'Where your files are'), home, more);

  const before = note(''), go = twice('Uninstall Northstar', D.trash, start, { again: 'Press again to uninstall', cls: 'btn', busy: 'Opening its window' }), row = el('div', 'mg-acts'); row.append(go); if (here) row.prepend(show);
  if (here) act.append(before, row); else act.append(note('You can only do this at the computer Northstar is on. Open Northstar there, go to Settings, and the button is in this place.'));
  body.append(gone.h, gone.ul, stay.h, stay.ul, ...(here ? [card] : []), where, act, says);

  async function start() {
    let r; asked = true; try { r = await post('uninstall', { models }, { ms: 70000 }); } finally { asked = false; }
    if (r.started) setTimeout(() => follow(live.manage.uninstall || { state: 'asking' })); else byHand(r.command);   // once the button is itself again
  }
  function say(...l) { const was = [...says.children]; for (const w of was) leave(w); for (const n of l) { says.append(n); come(n); } }
  // Windows gave no window: the way without one.
  function byHand(line) {
    const b = el('div', 'card pad'), ol = el('ol', 'un-steps'); for (const t of ['Press the Windows key and type: PowerShell', 'Press the right mouse button on Windows PowerShell and choose "Run as administrator".', 'Press Yes, paste this line, and press Enter.']) ol.append(el('li', null, t));
    b.append(el('b', null, 'The uninstaller\'s window could not be opened from here. You can start it yourself:'), ol, copy(line), note('Nothing has been removed yet.')); say(b); at = 'hand';
  }
  // What the window shows, for as long as somebody answers here.
  let line = null;
  const goes = () => { const steps = el('ul', 'un-done'); line = list(steps, p => p.key, () => { const row = el('li'), i = el('i'), t = el('span'), s = el('span', 'sr-only'); i.append(icon(TICK)); row.append(i, t, s); return { row, set(p) { row.dataset.is = p.is || ''; t.textContent = p.text; s.textContent = { now: ': going on', done: ': done', part: ': not all of it' }[p.is] || ''; } }; }); return steps; };
  function follow(now) {
    const to = now ? now.state : ''; if (to === 'end') return;
    if (to === 'running' && at === to) line.set(now.parts || []);
    if (to === at || (!to && at === 'hand')) return; const was = at; at = to;
    go.disabled = box.disabled = !!to && to !== 'no'; root(to === 'running');
    if (to === 'asking') say(note('A window has opened on this computer, and Windows asks for your permission. If you don\'t see the question, look for a flashing shield in the taskbar.'));
    else if (to === 'running') say(el('b', null, 'Northstar is being removed. A window on this computer shows how it goes.'), goes());
    else if (to === 'no') say(note('Nothing was changed: Windows did not get your permission. In its window you can try again.'));
    else if (was === 'running') say(note('The uninstaller has stopped before it was done. Its window says why.')); else if (was === 'asking') say(note('Its window was closed. Nothing was changed.'));
    if (to === 'running') line.set(now.parts || []);
  }
  // From here on a page that gets no answer is as it should be (frame-say.js), and this browser keeps no copy of the page to open.
  function root(is) {
    if (!is) return void delete document.documentElement.dataset.removing; document.documentElement.dataset.removing = '1';
    navigator.serviceWorker?.getRegistrations().then(l => l.forEach(r => r.unregister())).catch(() => {}); globalThis.caches?.keys().then(l => l.filter(k => k.startsWith('northstar')).forEach(k => caches.delete(k))).catch(() => {});
  }
  function draw() {
    if (!data) return; const mo = data.models, n = { key: 'models', text: 'Your models', bytes: mo.bytes, more: '' }, del = models && mo.any, base = data.home + (/^\w:/.test(data.home) ? '\\' : '/');
    gone.set([...data.removed, ...(del ? [n] : [])]); stay.set([...data.stays, ...(mo.any && !del ? [n] : [])]);
    card.hidden = !mo.any; words(bs, del ? 'They are deleted for good. You would have to download them again.' : mo.bytes == null ? 'They stay unless you tick this.' : `${size(mo.bytes)}. They stay unless you tick this.`);
    home.set(data.home); others.set([...data.keep, ...(del ? [] : mo.keep)].filter(k => k.path !== data.home && !k.path.startsWith(base)));
    if (!data.can) { row.hidden = true; words(before, 'The uninstaller is missing from Northstar\'s folder. Use the install line again, then come back here.'); }
    else { row.hidden = false; words(before, data.needs_admin ? 'A window opens that shows how it goes. Before it starts, Windows asks for your permission and calls the program "Windows PowerShell", because that is what the uninstaller runs in. Press Yes there.' : 'A window opens that shows how it goes, and says when it is done.'); }
  }
  async function load() {
    clearTimeout(poll); let d; try { d = await ask('uninstall'); } catch (e) { if (!data) { for (const n of [...body.children]) n.hidden = true; none.fail(e, load); } return; }
    if (!data) { none.over(); for (const n of [...body.children]) n.hidden = false; }
    data = d; draw(); follow(d.now); if (seen && data.models.bytes == null) poll = setTimeout(load, 1500);   // still being counted
  }
  return { show() { seen = true; return load(); }, hide() { seen = false; clearTimeout(poll); }, live(kind) { if (kind === 'manage' && data && !asked) follow(live.manage.uninstall || null); } };
}
export default { id: 'uninstall', title: 'Uninstall Northstar', make };
