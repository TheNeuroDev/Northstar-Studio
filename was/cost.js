// Northstar page: Power & cost tracker.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
/* ---------------- power & cost tracker ---------------- */

const Cost = (() => {
  const KIND = {
    image: ['Images', '#ffb46b'], video: ['Video', '#ff8a5c'], voice: ['Voice', '#ff5d8f'], music: ['Music', '#d46bff'],
    chat: ['Chat', '#8d6bff'], code: ['Code', '#5b8cff'], cad: ['3D models', '#3fb8a8'], llm: [`Not ${BRAND.appName} (games, other apps)`, '#8a8f98'], load: ['Model loads', '#67636f'], other: ['Other', '#4f5560']
  };
  const ICON = {
    image: '<path d="M4 5h16v14H4z"/><path d="M4 16l5-5 4 4 3-3 4 4"/>', video: '<path d="M4 6h11v12H4z"/><path d="M15 10l5-3v10l-5-3"/>',
    voice: '<path d="M12 3a3 3 0 0 1 3 3v6a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3z"/><path d="M5 11a7 7 0 0 0 14 0M12 18v3"/>',
    music: '<path d="M9 18V5l11-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="17" cy="16" r="3"/>',
    chat: '<path d="M4 5h16v11H8l-4 4z"/>', code: '<path d="M9 8l-4 4 4 4M15 8l4 4-4 4"/>', llm: '<path d="M7 8h10a4 4 0 0 1 0 8l-2-2H9l-2 2a4 4 0 0 1 0-8z"/><path d="M8.5 10.5v3M7 12h3"/>',
    cad: '<path d="M12 3l8 4.5v9L12 21l-8-4.5v-9z"/><path d="M4 7.5l8 4.5 8-4.5M12 12v9"/>',
    load: '<path d="M12 4v10M8 10l4 4 4-4M5 20h14"/>', idle: '<circle cx="12" cy="12" r="8"/><path d="M12 8v4l3 2"/>'
  };
  const SUB = { create: 'Image', edit: 'Edit', upscale: 'Upscale', animate: 'Video', video: 'Video', voice: 'Voice', music: 'Song', clip: 'Clip', cad: '3D model', mesh: '3D model' };
  let range = 'today', tab = 'studio', sum = null, det = null, detRange = null;
  // Cents, as the price file has them. Another currency than the dollar is written as that country writes it.
  let cur = 'USD';
  const money = c => { c = +c || 0; if (cur !== 'USD') try { return new Intl.NumberFormat(undefined, { style: 'currency', currency: cur, maximumFractionDigits: c > 0 && c < 1 ? 4 : undefined }).format(c / 100); } catch {} if (c >= 100) return '$' + (c / 100).toFixed(2); if (c >= 10) return c.toFixed(1) + '¢'; if (c >= 0.01) return c.toFixed(2) + '¢'; return c > 0 ? '<0.01¢' : '0¢'; };
  const energy = wh => { wh = +wh || 0; return wh >= 1000 ? (wh / 1000).toFixed(2) + ' kWh' : wh >= 10 ? Math.round(wh) + ' Wh' : wh.toFixed(1) + ' Wh'; };
  const svg = k => `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICON[k] || ICON.idle}</svg>`;
  const secs = s => s >= 3600 ? (s / 3600).toFixed(1) + ' h' : s >= 60 ? Math.round(s / 60) + ' min' : Math.max(1, s) + ' s';
  const when = ms => { if (!ms) return ''; const d = new Date(ms), now = new Date(); return d.toDateString() === now.toDateString() ? d.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' }) : d.toLocaleDateString([], { month: 'short', day: 'numeric' }); };

  // What the desktop is doing right now, from the status the page already polls: working on something, a model
  // loaded and waiting, loading one, or idle with nothing loaded. Shown at the top of the sheet.
  const WORK = { img_gen: 'Making an image', vid_gen: 'Making a video', voice: 'Reading text aloud', music: 'Making a song', clip: 'Cutting clips',
    cad: 'Designing a 3D part', upscale: 'Upscaling an image' };
  const ENGINE = { image: 'Studio image model', llm: 'Chat model', code: 'Code model', freefall: 'Voice Control model', voice: 'Voice model', music: 'Music model' };
  // The title puts the state first: "Idle: Chat and Voice - <model>", "Loading Model: <model>", "Running: <job> - <model>".
  const USE = { image: 'Studio images', llm: 'Chat', code: 'Code', voice: 'Voice', music: 'Music' };
  const engName = e => (UI.engines || {})[e] || ENGINE[e] || e;   // the voice and music engines' own names, when the desktop gives them
  function now(st) {
    if (!st) return { state: 'off', head: "Can't reach your computer", sub: 'Nothing is known about what it is doing.' };
    const model = st.engine === 'image' ? st.profile_label || ENGINE.image : st.engine === 'llm' ? st.chat_model || ENGINE.llm
      : st.engine === 'code' ? st.code_model || ENGINE.code : st.engine && st.engine !== 'off' ? engName(st.engine) : '';
    const use = st.engine === 'llm' && st.talk ? 'Chat and Voice' : USE[st.engine] || '';
    const line = st.waiting || 0, jobs = [...new Set((st.running || []).filter(w => w.state !== 'waiting').map(w => WORK[w.kind]).filter(Boolean))];   // what waits uses nothing
    if (st.answering) jobs.unshift(st.engine === 'code' ? 'Code is answering' : 'Answering in Chat');
    if (st.agent_job) jobs.push('Code is making something in Studio');
    if (jobs.length || st.busy > line) return { state: 'working', head: `Running: ${jobs.length ? jobs.join(' · ') : 'Working'}${model ? ' - ' + model : ''}`, sub: 'It uses the GPU until this is done.' };
    const sw = st.switching;
    if (sw && !['done', 'error'].includes(sw.stage)) return { state: 'loading', head: `Loading Model: ${engName(sw.engine)}`, sub: 'Nothing is being made yet.' };
    if (st.engine && st.engine !== 'off') return st.ready
      ? { state: 'loaded', head: `Idle: ${use || 'Loaded'}${model ? ' - ' + model : ''}`, sub: 'Waiting for you, not working on anything. It holds GPU memory until you free it (the power button at the top).' }
      : { state: 'loading', head: `Loading Model: ${model || 'a model'}`, sub: 'Nothing is being made yet.' };
    return { state: 'idle', head: 'Idle: nothing loaded', sub: st.parked ? `The GPU was freed. ${line ? `${line} in line, paused until you go on.` : 'The computer itself is still on.'}` : 'Nothing loaded and nothing running. The computer itself is still on.' };
  }
  function live(st) {
    const box = $('#costLive'); if (!box) return;
    const n = now(st); box.dataset.state = n.state; $('#costLiveHead').textContent = n.head; $('#costLiveSub').textContent = n.sub;
  }
  function onStatus(st) {
    live(st);
    const c = st && st.cost, pill = $('#costPill'); if (!pill) return;
    pill.hidden = !c; if (!c) return; cur = c.currency || 'USD';
    const all = c.count === 'all';
    $('#costPillVal').textContent = money(all ? c.all_c : c.today_c);
    pill.classList.toggle('live', !!(st.busy > (st.waiting || 0) || (st.switching && st.switching.stage !== 'done')));
    pill.title = (all ? `Today ${money(c.all_c)} in all · ${BRAND.appName} work ${money(c.today_c)}` : `${BRAND.appName} work today ${money(c.today_c)} · idle ${money(c.idle_c)}`) + (c.w ? ` · ${Math.round(c.w)} W now` : '');
  }
  async function load() {
    try { sum = await req('/gw/energy'); } catch { sum = null; }
    render();
  }
  function render() {
    for (const b of $$('#costRange button')) b.setAttribute('aria-pressed', b.dataset.r === range);
    if (!sum) { $('#costBig').textContent = '–'; $('#costSub').textContent = "Couldn't reach your computer."; return; }
    const t = sum[range] || {}, p = sum.power || {}, r = sum.rate || {}, all = r.count === 'all'; cur = r.currency || 'USD';
    for (const b of $$('#costCount button')) b.setAttribute('aria-pressed', b.dataset.c === (all ? 'all' : 'work'));
    $('#costOn').checked = r.enabled !== false;
    // The engine room counts what the graphics card itself reports, and nothing else. The old way guesses the rest of the computer too.
    const card = p.available !== undefined, older = card && t.old_c > 0 ? ` ${money(t.old_c)} of it is older and partly estimated.` : '';
    $('#costWattsOf').textContent = card ? 'the graphics card now' : 'at the wall now';
    if (card) {
      $('#costBig').innerHTML = esc(money(all ? t.cents : t.jobs_c)) + '<small>' + (all ? 'while ' + esc(BRAND.appName) + ' is on' : esc(BRAND.appName) + ' work') + '</small>';
      $('#costSub').textContent = (all ? `${money(t.jobs_c)} of it was ${BRAND.appName} work, ${energy(t.wh)} in all.` : `${energy(t.jobs_wh)} by the graphics card.`) + older;
    } else if (all) {
      $('#costBig').innerHTML = esc(money(t.cents)) + '<small>while ' + esc(BRAND.appName) + ' runs</small>';
      $('#costSub').innerHTML = `<b>${esc(money(t.jobs_c))}</b> of it was ${esc(BRAND.appName)} work and <b>${esc(money(t.idle_c))}</b> was your computer on with ${esc(BRAND.appName)} idle, ${esc(energy(t.wh))} in all.`;
    } else {
      $('#costBig').innerHTML = esc(money(t.jobs_c)) + '<small>' + esc(BRAND.appName) + ' work</small>';
      $('#costSub').innerHTML = `Plus <b>${esc(money(t.idle_c))}</b> while your computer sat on with ${esc(BRAND.appName)} idle. Together <b>${esc(money(t.cents))}</b> for ${esc(energy(t.wh))}.`;
    }
    $('#costWatts').textContent = p.w ? Math.round(p.w) + ' W' : '– W';
    const by = t.by_kind || {}, total = Object.values(by).reduce((a, b) => a + b, 0);
    const keys = Object.keys(KIND).filter(k => by[k] > 0);
    $('#costSplit').innerHTML = total ? keys.map(k => `<i style="width:${(by[k] / total * 100).toFixed(2)}%;background:${KIND[k][1]}"></i>`).join('') : '';
    $('#costLegend').innerHTML = keys.length ? keys.map(k => `<li><i style="background:${KIND[k][1]}"></i>${esc(KIND[k][0])} <b>${esc(money(by[k]))}</b></li>`).join('') : '<li>Nothing made yet in this period.</li>';
    const since = sum.since ? new Date(sum.since + 'T00:00').toLocaleDateString([], { month: 'short', day: 'numeric' }) : '';
    $('#costStats').innerHTML = [['Today', sum.today], ['7 days', sum.week], ['Month', sum.month]]
      .map(([l, x]) => card && !all ? `<div><span>${l}</span><b>${esc(money(x.jobs_c))}</b><small>${esc(energy(x.jobs_wh))}</small></div>` : all ? `<div><span>${l}</span><b>${esc(money(x.cents))}</b><small>${esc(money(x.jobs_c))} work</small></div>`
        : `<div><span>${l}</span><b>${esc(money(x.jobs_c))}</b><small>${esc(money(x.cents))} with idle</small></div>`).join('');
    $('#costUtil').textContent = (r.utility || 'Rate').split(',')[0];
    $('#costRateVal').textContent = cur === 'USD' ? (+r.total_c).toFixed(3) + '¢/kWh' : money(r.total_c) + '/kWh'; $('#ratePrice').parentNode.firstChild.data = cur === 'USD' ? 'Price ¢/kWh' : `Price ${cur}/kWh`;
    const inP = $('#ratePrice'); if (document.activeElement !== inP) inP.value = cur === 'USD' ? r.price_c : r.price_c / 100;
    const src = (r.sources || []).map((u, i) => `<a href="${esc(u)}" target="_blank" rel="noopener">source ${i + 1}</a>`).join(', ');
    $('#rateNote').innerHTML = `${esc([r.town, r.utility].filter(Boolean).join(': '))}. ${esc(cur === 'USD' ? r.price_c + '¢' : money(r.price_c))} per kWh: everything your bill charges per kWh, supply and delivery together. ` +
      `Not sure? Your bill's total divided by the kWh you used, ${cur === 'USD' ? 'times 100 (for example $120 for 500 kWh is 24¢)' : 'for example 120 for 500 kWh is 0.24'}. ${+r.customer_charge ? `The $${esc(r.customer_charge)} monthly customer charge isn't counted. ` : ''}${src ? 'From ' + src + '. ' : ''}Changing the price re-prices all history. Tracking since ${esc(since)}.`;
    $('#powerNote').textContent = card ? `How it's measured: your graphics card${p.card ? ' (' + p.card + ')' : ''} reports its own power${p.w == null && p.doing ? ' (it reports nothing right now, so nothing is counted)' : ''}. ` +
      `The processor, the rest of the computer and the monitor aren't counted, so your computer costs more than this. What was counted before this change was partly estimated.`
      : `How it's measured: the GPU reports its own draw${p.gpu_measured ? '' : ' (not reading right now, using an estimate)'}` +
      `${p.gpu_w != null ? ` (${Math.round(p.gpu_w)} W now)` : ''}. CPU is estimated from its load (${p.cpu_w != null ? Math.round(p.cpu_w) + ' W now' : 'n/a'}), plus ${esc(r.rest_w)} W for the rest of the computer, ` +
      `divided by ${Math.round((r.psu_eff || .88) * 100)}% power-supply efficiency. The monitor isn't included. Expect roughly ±15–20%; a smart plug would make it exact.`;
  }
  async function loadDetails() {
    $('#costRows').innerHTML = '<li class="cost-empty" style="display:block">Loading…</li>';
    try { det = await req('/gw/energy/details?range=' + range); detRange = range; } catch { det = null; }
    renderDetails();
  }
  function renderDetails() {
    for (const b of $$('#costTab button')) b.setAttribute('aria-pressed', b.dataset.t === tab);
    const box = $('#costRows');
    if (!det) { box.innerHTML = `<li class="cost-empty" style="display:block">Couldn't load the details.</li>`; return; }
    let rows = [];
    if (tab === 'studio') rows = det.studio.map(x => {
      const kind = x.kind || 'image', sub = SUB[x.sub] || SUB[kind] || kind;
      const th = x.thumb ? `<span class="th" style="background-image:url('${esc(fileUrl(x.thumb))}')"></span>` : `<span class="th">${svg(kind)}</span>`;
      const extra = x.status && x.status !== 'done' ? ` · <span class="tag">${esc(x.status === 'deleted' ? 'deleted' : x.status)}</span>` : '';
      const batch = x.batch > 1 ? ` · 1 of ${x.batch}` : '';
      return `<li>${th}<div class="t"><p>${esc(x.label || sub)}</p><span>${esc(sub)} · ${esc(secs(x.secs))}${batch} · ${esc(when(x.at))}${extra}</span></div><div class="c">${esc(money(x.cents))}<small>${esc(energy(x.wh))}</small></div></li>`;
    });
    else if (tab === 'chats') rows = det.chats.map(x =>
      `<li><span class="th">${svg('chat')}</span><div class="t"><p>${esc(x.label || (x.exists ? 'New chat' : 'Deleted chat'))}</p><span>${x.exists ? esc(x.messages + ' messages') : 'deleted'} · last ${esc(when(x.at))}</span></div><div class="c">${esc(money(x.cents))}<small>${esc(energy(x.wh))}</small></div></li>`);
    else {
      rows = det.other.map(x => `<li><span class="th">${svg(x.kind)}</span><div class="t"><p>${esc((KIND[x.kind] || [x.label])[0] === 'Code' ? 'Code workspace' : (KIND[x.kind] || [x.label])[0])}</p><span>${esc(x.days + (x.days === 1 ? ' day' : ' days'))} · last ${esc(when(x.at))}</span></div><div class="c">${esc(money(x.cents))}<small>${esc(energy(x.wh))}</small></div></li>`);
      const t = det.total;
      if (!sum || (sum.power || {}).available === undefined || t.idle_c > 0) rows.push(`<li><span class="th">${svg('idle')}</span><div class="t"><p>Computer on, ${esc(BRAND.appName)} idle</p><span>Not counted as ${esc(BRAND.appName)} work. Includes anything else the computer does.</span></div><div class="c">${esc(money(t.idle_c))}<small>${esc(energy(t.idle_wh))}</small></div></li>`);
    }
    const label = { today: 'today', week: 'in the last 7 days', month: 'this month', all: 'yet' }[detRange] || '';
    box.innerHTML = rows.length ? rows.join('') : `<li class="cost-empty" style="display:block">Nothing here ${esc(label)}.</li>`;
  }
  function showDetail(on) {
    $('#costBody').hidden = on; $('#costDetail').hidden = !on;
    if (on) loadDetails();
  }
  function open() { showDetail(false); render(); live(S.reachable ? S.st : null); load(); $('#costSheet').showModal(); }
  function init() {
    applyUiLabels();
    if (!$('#costPill')) return;
    $('#costPill').addEventListener('click', open);
    $('#costRange').addEventListener('click', e => { const b = e.target.closest('button'); if (!b) return; range = b.dataset.r; render(); });
    $('#costTab').addEventListener('click', e => { const b = e.target.closest('button'); if (!b) return; tab = b.dataset.t; renderDetails(); });
    $('#costDetailsBtn').addEventListener('click', () => showDetail(true));
    $('#costBack').addEventListener('click', () => showDetail(false));
    $('#costCount').addEventListener('click', async e => {
      const b = e.target.closest('button'); if (!b) return;
      try { sum = await post('/gw/energy/rate', { count: b.dataset.c }); render(); refreshStatus(); } catch (x) { toast(x.message, 'error', 4000); }
    });
    $('#costOn').addEventListener('change', async e => {
      const on = e.target.checked;
      try { sum = await post('/gw/energy/rate', { on }); } catch (x) { e.target.checked = !on; toast(x.message, 'error', 4000); return; }
      refreshStatus();
      if (!on) { $('#costSheet').close(); toast('Cost tracking is off. Turn it back on in Settings > Run setup again.', 'ok', 5000); }
    });
    $('#rateSave').addEventListener('click', async () => {
      const s = parseFloat($('#ratePrice').value), btn = $('#rateSave');
      if (!(s >= 0 && (s <= 200 || cur !== 'USD'))) { btn.textContent = 'Check the number'; setTimeout(() => btn.textContent = 'Save', 1800); return; }
      try { sum = await post('/gw/energy/rate', cur === 'USD' ? { price_c: s } : { price: s }); btn.textContent = 'Saved'; render(); refreshStatus(); }
      catch (e) { btn.textContent = 'Not saved'; }
      setTimeout(() => btn.textContent = 'Save', 1800);
    });
    setInterval(() => { if ($('#costSheet').open && !$('#costBody').hidden) load(); }, 5000);
  }
  return { init, onStatus, now };
})();
