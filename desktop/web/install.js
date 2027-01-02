// Northstar page: what is still being installed (gw\install.ps1, in /gw/status install). A strip with a glowing star says
// what is downloaded and how far it is, on every view. Setup has an Activity button for it instead (activity below); its
// features step (setup.js) says which part is in, waits or failed.
// Only real numbers: where a download gives no size, the bar moves without a percentage.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
const Install = (() => {
  const STAR = '<svg class="inst-star" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 1.5l2.1 7.4 7.4 2.1-7.4 2.1-2.1 7.4-2.1-7.4L2.5 11l7.4-2.1z"/></svg>';
  const now = () => (S.st && S.st.install) || null;
  const part = key => { const i = now(); return (i && i.parts.find(p => p.key === key)) || null; };
  const pct = p => p.total > 0 ? Math.min(100, Math.floor(100 * p.done / p.total)) : null;
  const gb = b => b >= 1e9 ? (b / 1e9).toFixed(1) + ' GB' : Math.round(b / 1e6) + ' MB';
  // "torch · 1.2 of 2.5 GB", "Whisper… · 640 MB so far", "unpacking llama.cpp"
  const how = p => p.text + (p.total > 0 ? ` · ${p.total >= 1e9 ? (p.done / 1e9).toFixed(1) : gb(p.done)} of ${gb(p.total)}` : p.done > 0 ? ` · ${gb(p.done)} so far` : '');
  // What adding a part downloads (/gw/setup get, measured): ' · 3.4 GB'. '' where that isn't known.
  const size = key => { const b = UI.parts && UI.parts[key]; return b ? ' · ' + gb(b) : ''; };
  let hidden = '', busy = null;

  // The bar under a part's name. null = no size known: it moves, and says no number.
  function bar(p) {
    const b = el('div', 'inst-bar'), i = el('i'), n = pct(p); b.append(i);
    b.setAttribute('role', 'progressbar'); b.setAttribute('aria-label', `Installing ${p.label}`);
    if (n === null) b.classList.add('any'); else { i.style.width = n + '%'; b.setAttribute('aria-valuenow', n); b.setAttribute('aria-valuemin', 0); b.setAttribute('aria-valuemax', 100); }
    return b;
  }
  // One line for a part that something waits for: why it isn't there yet. '' when it is.
  function wait(key) {
    const p = part(key); if (!p) return '';
    if (p.state === 'failed') return p.again === 'line' ? p.error : `${p.label} could not be installed.`;
    return p.state === 'running' ? `${p.label} is being installed: ${how(p)}${pct(p) === null ? '' : ` (${pct(p)}%)`}.` : `${p.label} is installed soon: other parts are first.`;
  }
  // true = done; false = it said why not.
  async function act(key, what) {
    let ok = true;
    try { const r = await post('/gw/install', { key, do: what }); if (S.st) S.st.install = r.install; } catch (e) { ok = false; toast(e.message, 'error', 6000); }
    render(); pollStatusSoon(); return ok;
  }
  const open = () => Setup.open({ again: true, step: 'pc' });
  // The strip's inside.
  function strip() {
    const i = now(); if (!i) return null;
    const run = i.parts.filter(p => p.state === 'running'), bad = i.parts.filter(p => p.state === 'failed'), left = i.parts.length - bad.length;
    const p = run.find(x => x.key !== 'code') || run[0], box = document.createDocumentFragment(), t = el('div', 'inst-t');
    if (!left && !bad.length) return null;
    const star = el('span'); star.innerHTML = STAR; box.append(star.firstChild);
    if (left) {
      t.append(el('b', null, p ? `Installing ${p.label}` : 'Installing the rest'), el('small', null, p ? how(p) : 'starting'));
      if (p) t.append(bar(p));
      box.append(t); if (i.ready + i.parts.length > 1) box.append(el('span', 'inst-n', `${i.ready} of ${i.ready + i.parts.length} ready`));
    } else {
      t.append(el('b', null, bad.length === 1 ? `${bad[0].label} could not be installed` : `${bad.length} parts could not be installed`), el('small', null, bad[0].error));
      box.append(t);
    }
    const b = el('button', 'btn sm', left ? 'Show' : 'Look'); b.type = 'button'; b.onclick = open;
    const x = el('button', 'icon-btn inst-x'); x.type = 'button'; x.setAttribute('aria-label', 'Hide'); x.innerHTML = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18"/></svg>';
    x.onclick = () => { hidden = key(); render(); };
    box.append(b, x);
    return box;
  }
  // Hidden until something else happens: nothing left but failures, or a failure more.
  const key = () => { const i = now(); return i ? (i.parts.some(p => p.state !== 'failed') ? 'going' : 'bad') + i.parts.filter(p => p.state === 'failed').map(p => p.key) : ''; };
  function render() {
    const b = $('#instBar'), s = strip(), show = !!s && hidden !== key();
    if (show) {
      b.dataset.bad = !now().parts.some(p => p.state !== 'failed'); b.replaceChildren(s);
      if (b.hidden) { b.hidden = false; $('#top').classList.add('has-inst'); void b.offsetHeight; }   // laid out closed first, then it slides open
      b.classList.add('on');
    } else if (b.classList.contains('on')) {
      b.classList.remove('on');
      setTimeout(() => { if (!b.classList.contains('on')) { b.hidden = true; $('#top').classList.remove('has-inst'); } }, 460);
    }
  }
  // After every /gw/status: 'installed' is told to whoever waits for a part (picker.js, setup.js).
  function onStatus() {
    const i = now(), keys = i ? i.parts.filter(p => p.state !== 'failed').map(p => p.key) : [];
    const came = busy ? busy.filter(k => !part(k)) : [];
    if (busy && busy.length && !keys.length && !(i && i.parts.length)) toast('Everything is installed.', 'ok', 4200);
    busy = keys; render();
    document.dispatchEvent(new CustomEvent('northstar-install', { detail: { came } }));
  }
  // Activity, as in the new frame (frame-activity.js there): a button with a ring that fills, and under it the list of what is
  // being installed and downloaded. Always there, so nothing comes in by itself; the list opens when you ask for it. Setup puts
  // it at its top right, and makes a new one for every step.
  const ICON = '<svg class="act-ring" viewBox="0 0 36 36" aria-hidden="true"><circle cx="18" cy="18" r="15.5"/><circle class="done" cx="18" cy="18" r="15.5" pathLength="100"/></svg>'
    + '<svg class="act-i" viewBox="0 0 24 24" aria-hidden="true"><path d="M3 12h4l3-7.5 4 15 3-7.5h4"/></svg>';
  let downs = [];   // models being downloaded (/gw/models)
  function activity() {
    const box = el('div', 'act'), b = el('button', 'act-btn'), list = el('div', 'act-list'); let on = false, timer = null;
    b.type = 'button'; b.innerHTML = ICON; b.setAttribute('aria-expanded', false); list.id = 'actList'; b.setAttribute('aria-controls', list.id); list.setAttribute('role', 'region'); list.setAttribute('aria-label', 'Activity'); list.inert = true;
    const row = (name, line, p, bad) => { const r = el('div', 'act-row'); r.append(el('b', null, name), el('small', bad ? 'bad' : null, line)); if (p) r.append(bar(p)); return r; };
    function draw() {
      const i = now(), parts = i ? i.parts : [], run = parts.filter(p => p.state === 'running'), wait = parts.filter(p => p.state === 'waiting'), bad = parts.filter(p => p.state === 'failed');
      const get = downs.filter(d => d.status === 'running').map(d => ({ label: d.name, text: d.stage || 'downloading', total: d.progress > 0 ? 100 : 0, done: d.progress || 0 }));
      const first = run.find(p => p.key !== 'code') || run[0] || get[0], n = first ? pct(first) : null, going = run.length + wait.length + get.length > 0;
      b.dataset.state = going ? (n === null ? 'turns' : 'fills') : bad.length ? 'wrong' : 'rests'; $('.done', b).style.strokeDasharray = `${n === null ? 28 : Math.max(3, n)} 100`;
      const says = [first && `${first.label}${n === null ? '' : ` ${n}%`}`, bad.length && `${bad.length} could not be installed`].filter(Boolean).join(', ');
      b.setAttribute('aria-label', 'Activity' + (says ? ': ' + says : '')); b.title = says || 'Activity';
      if (!on) return;
      const had = list.contains(document.activeElement) && document.activeElement.dataset.key, rows = [el('h3', null, 'Activity')];
      if (going && i && i.ready + parts.length > 1) rows[0].append(el('span', null, `${i.ready} of ${i.ready + parts.length} features ready`));
      for (const p of run) rows.push(row(p.label, how(p), p));
      for (const d of get) rows.push(row(d.label, d.text, d));
      for (const p of wait) rows.push(row(p.label, 'Waiting'));
      for (const p of bad) { const r = row(p.label, p.error, null, true); if (p.again === 'page') { const t = el('button', 'btn sm', 'Try again'); t.type = 'button'; t.dataset.key = p.key; t.setAttribute('aria-label', 'Try again: ' + p.label); t.onclick = () => act(p.key, 'add').then(draw); r.append(t); } rows.push(r); }
      if (rows.length < 2) rows.push(el('p', null, 'Nothing is being installed or downloaded. What you start shows here, and it goes on when you close the page.'));
      list.replaceChildren(...rows); const f = had && list.querySelector(`[data-key="${had}"]`); if (f) f.focus();
    }
    async function look() {
      clearTimeout(timer); try { downs = (await req('/gw/models')).downloads || []; } catch {}
      if (box.isConnected) { draw(); timer = setTimeout(look, on ? 2000 : 5000); }
    }
    function show(v) { on = v; box.classList.toggle('on', v); list.inert = !v; b.setAttribute('aria-expanded', v); if (v) { draw(); look(); } }
    b.onclick = () => show(!on);
    box.addEventListener('keydown', e => { if (e.key === 'Escape' && on) { e.stopPropagation(); show(false); b.focus(); } });
    const out = e => { if (!box.isConnected) document.removeEventListener('pointerdown', out); else if (on && !box.contains(e.target)) show(false); }; document.addEventListener('pointerdown', out);
    const tick = () => { if (!box.isConnected) document.removeEventListener('northstar-install', tick); else draw(); }; setTimeout(() => { document.addEventListener('northstar-install', tick); look(); });   // once it is on the page
    box.append(b, list); draw(); return box;
  }
  return { part, wait, act, gb, size, activity, onStatus, going: () => !!(busy && busy.length) };
})();
