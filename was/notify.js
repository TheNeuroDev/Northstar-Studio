// Northstar page: Phone pings (ntfy, /gw/notify).
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
/* ---------------- phone pings (ntfy, /gw/notify) ---------------- */
const Notify = (() => {
  let N = null;
  // No bell only where the gateway has no pings. A lost request says so in the sheet, and the next one clears it.
  async function load() {
    let d = null, e = {}; try { d = await req('/gw/notify'); } catch (x) { e = x; }
    if (d && d.quiet) N = d;
    $('#notifyBtn').hidden = d ? !d.quiet : e.status === 404;
    $('#ntDown').textContent = d ? '' : e.status ? plainError(e.message) : "Can't reach your computer. What you see here may be old.";
    render();
  }
  async function save(patch) { try { N = await post('/gw/notify', patch); } catch (e) { toast(e.message, 'error'); } render(); }
  const host = () => (N.server || '').replace(/^https?:\/\//, '');
  // The sheet is looked at again every 5 seconds: only what changed is drawn, and never the field someone is in.
  const put = (f, v) => { if (document.activeElement !== f && f.value !== v) f.value = v; };
  const drawn = {}, changed = (k, v) => { const s = JSON.stringify(v), was = drawn[k]; drawn[k] = s; return s !== was; };
  function render() {
    $('#ntOn').disabled = !N; if (!N) return;
    $('#notifyBtn').classList.toggle('on', !!N.on);
    $('#ntOn').checked = N.on; $('#ntSetup').hidden = !N.on;
    $('#ntTopic').textContent = N.topic; // ntfy's subscribe box wants the bare topic; the server is a separate field there
    // The same subscribe link as a QR code (qr.js): ntfy://host/topic opens the ntfy app on the topic.
    const link = `ntfy://${host().replace(/\/+$/, '')}/${N.topic}?display=${encodeURIComponent(BRAND.appName)}${/^http:/.test(N.server) ? '&secure=false' : ''}`;
    if ($('#ntLink').getAttribute('href') !== link) { $('#ntLink').href = link; try { $('#ntQr').replaceChildren(QR.svg(link)); } catch { $('#ntQr').replaceChildren(); } }
    const own = !/^https:\/\/ntfy\.sh\/?$/.test(N.server);
    $('#ntSrvNote').hidden = !own; $('#ntSrvNote').textContent = own ? `In ntfy, turn on "Use another server" and enter ${N.server}` : '';
    $('#ntDetails').checked = N.details;
    $('#ntQuiet').checked = N.quiet.on; put($('#ntFrom'), N.quiet.from); put($('#ntTo'), N.quiet.to); $('#ntQuietTimes').hidden = !N.quiet.on;
    put($('#ntServer'), N.server);
    $('#ntErr').textContent = N.error ? 'Last ping not sent: ' + N.error + '.' : '';
    const tb = $('#ntTypes'), types = changed('labels', N.labels);
    if (types) tb.innerHTML = ''; else for (const i of $$('input', tb)) i.checked = !!N.types[i.name];
    for (const [k, label] of types ? Object.entries(N.labels || {}) : []) {
      const l = el('label', 'toggle'); const sp = el('span'); sp.append(el('b', null, label)); l.append(sp);
      const i = el('input'); i.type = 'checkbox'; i.name = k; i.checked = !!N.types[k]; i.onchange = () => save({ types: { [k]: i.checked } });
      l.append(i, el('span', 'switch')); tb.append(l);
    }
    if (!changed('coming', N.coming)) return;
    const cb = $('#ntComing'); cb.innerHTML = '';
    if (!(N.coming || []).length) cb.append(el('div', 'mem-empty', 'Nothing running right now.'));
    for (const c of N.coming || []) { const r = el('div', 'mem-item'); r.append(el('span', 't', c.what), el('small', 'nt-ping', c.ping ? 'pings when done' : 'no ping')); cb.append(r); }
  }
  $('#ntOn').onchange = async e => {
    const on = e.target.checked; // the sheet refreshes behind the question and puts the switch back to what is saved
    if (on && !await askOutside('Phone pings', `the ntfy server (${host()}), which passes them to your phone`)) { e.target.checked = false; return; }
    save({ on });
  };
  $('#ntDetails').onchange = e => save({ details: e.target.checked });
  $('#ntQuiet').onchange = e => save({ quiet: { on: e.target.checked } });
  $('#ntFrom').onchange = e => save({ quiet: { from: e.target.value } });
  $('#ntTo').onchange = e => save({ quiet: { to: e.target.value } });
  $('#ntServer').onchange = e => save({ server: e.target.value });
  $('#ntCopy').onclick = async () => { try { await navigator.clipboard.writeText(N.topic); toast('Topic copied.'); } catch { toast('Copy failed: select the topic and copy it.', 'error'); } };
  $('#ntNew').onclick = async () => {
    const b = $('#ntNew');
    if (!b.classList.contains('armed')) { b.classList.add('armed'); b.textContent = 'Tap again'; toast('A new topic means your phone stops getting pings until you subscribe to the new one.'); setTimeout(() => { b.classList.remove('armed'); b.textContent = 'New topic'; }, 4000); return; }
    b.classList.remove('armed'); b.textContent = 'New topic';
    try { N = await post('/gw/notify/newtopic', {}); render(); } catch (e) { toast(e.message, 'error'); }
  };
  $('#ntTest').onclick = async () => {
    const b = $('#ntTest'); b.disabled = true; $('#ntTestNote').textContent = 'Sending…';
    try { N = await post('/gw/notify/test', {}); $('#ntTestNote').textContent = 'Sent. It should be on your phone in a few seconds.'; }
    catch (e) { $('#ntTestNote').textContent = e.message; }
    b.disabled = false; render();
  };
  $('#notifyBtn').onclick = () => { render(); load(); $('#notifySheet').showModal(); };
  setInterval(() => { if ($('#notifySheet').open) load(); }, 5000);
  load();
  return { load };
})();
