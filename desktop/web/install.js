// Northstar page: what is still being installed (gw\install.ps1, in /gw/status install). A strip with the turning star says
// what is downloaded and how far it is, on every view and in setup; the features step (setup.js) shows every part.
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
  // The strip's inside, for the page and for setup's card.
  function strip(inSetup) {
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
    if (!inSetup) {
      const b = el('button', 'btn sm', left ? 'Show' : 'Look'); b.type = 'button'; b.onclick = open;
      const x = el('button', 'icon-btn inst-x'); x.type = 'button'; x.setAttribute('aria-label', 'Hide'); x.innerHTML = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18"/></svg>';
      x.onclick = () => { hidden = key(); render(); };
      box.append(b, x);
    }
    return box;
  }
  // Hidden until something else happens: nothing left but failures, or a failure more.
  const key = () => { const i = now(); return i ? (i.parts.some(p => p.state !== 'failed') ? 'going' : 'bad') + i.parts.filter(p => p.state === 'failed').map(p => p.key) : ''; };
  function render() {
    const b = $('#instBar'), s = strip(false), show = !!s && hidden !== key();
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
  return { part, wait, how, bar, act, gb, size, strip, onStatus, going: () => !!(busy && busy.length) };
})();
